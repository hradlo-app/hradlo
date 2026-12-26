//! Record of what happened on the layout, for finding the cause of a fault later: a text
//! file for every day next to the plan. It stays on this computer.
//!
//! ```text
//! layout.logs/2026-12-24.txt             a day of the real layout
//! layout.logs/2026-12-24-simulator.txt   and of the simulator
//! layout.logs/reports/2026-12-24-181502.txt   what the user saves for a bug report
//! ```

use crate::{plan::Plan, tr};
use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::{DateTime, Days, Local, NaiveDate};

/// Older files are deleted.
const DAYS: u64 = 14;
/// A full file gets only notices, messages would fill the disk.
const MAX_DAY: u64 = 20 * 1024 * 1024;
/// The end of the record that is enough for a report.
const MAX_REPORT: u64 = 2 * 1024 * 1024;
const MAX_TEXT: usize = 600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Notice,
    /// Asked by the user.
    User,
    Sent,
    Received,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub time: SystemTime,
    pub kind: Kind,
    pub text: String,
}

struct Day {
    date: NaiveDate,
    file: File,
    size: u64,
    full: bool,
}

pub struct Journal {
    folder: PathBuf,
    simulator: bool,
    /// Which program with which command station, at the beginning of every file.
    about: String,
    day: Option<Day>,
}

/// layout.json -> layout.logs
pub fn folder_for(plan: &Path) -> PathBuf {
    plan.with_extension("logs")
}

fn line(r: &Record) -> String {
    let mark = match r.kind {
        Kind::Notice => "*",
        Kind::User => "$",
        Kind::Sent => ">",
        Kind::Received => "<",
    };
    let time = DateTime::<Local>::from(r.time).format("%H:%M:%S%.3f");
    // one record is one line
    let mut text: String = r.text.chars().take(MAX_TEXT).collect();
    if text.len() < r.text.len() {
        text.push('…');
    }
    let text = text.replace(['\r', '\n'], " ");
    format!("{time} {mark} {text}\n")
}

impl Journal {
    pub fn new(plan: &Path, simulator: bool, about: String) -> Self {
        Journal {
            folder: folder_for(plan),
            simulator,
            about,
            day: None,
        }
    }

    fn suffix(&self) -> &'static str {
        match self.simulator {
            true => "-simulator.txt",
            false => ".txt",
        }
    }

    /// Records of this kind of operation, the oldest first.
    fn files(&self) -> Vec<(NaiveDate, PathBuf)> {
        let all = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let mut files: Vec<_> = all
            .filter_map(|f| {
                let name = f.file_name().into_string().ok()?;
                let date = name.strip_suffix(self.suffix())?;
                Some((date.parse().ok()?, f.path()))
            })
            .collect();
        files.sort();
        files
    }

    fn open(&mut self, date: NaiveDate) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        let oldest = date.checked_sub_days(Days::new(DAYS)).unwrap_or(date);
        for (_, old) in self.files().into_iter().filter(|f| f.0 <= oldest) {
            let _ = fs::remove_file(old);
        }
        let name = format!("{date}{}", self.suffix());
        let path = self.folder.join(name);
        let mut file = OpenOptions::new().create(true).append(true).open(path)?;
        let head = format!("--- {} ---\n", self.about);
        file.write_all(head.as_bytes())?;
        let size = file.metadata()?.len();
        self.day = Some(Day {
            date,
            file,
            size,
            full: false,
        });
        Ok(())
    }

    /// All in one write, so that nothing is missing when the program fails.
    pub fn write(&mut self, records: &[Record]) -> io::Result<()> {
        let date = |r: &Record| DateTime::<Local>::from(r.time).date_naive();
        for same_day in records.chunk_by(|a, b| date(a) == date(b)) {
            let today = date(&same_day[0]);
            if self.day.as_ref().is_none_or(|d| d.date != today) {
                self.open(today)?;
            }
            let Some(day) = &mut self.day else { continue };
            let mut text = String::new();
            for r in same_day {
                let full = day.size + text.len() as u64 > MAX_DAY;
                if full && !day.full {
                    day.full = true;
                    text.push_str(&tr!(
                        "--- the file is full, from here on only notices ---\n",
                        "--- soubor je plný, odtud jen hlášení ---\n",
                        "--- die Datei ist voll, ab hier nur noch Meldungen ---\n"
                    ));
                }
                if !full || matches!(r.kind, Kind::Notice | Kind::User) {
                    text.push_str(&line(r));
                }
            }
            day.file.write_all(text.as_bytes())?;
            day.size += text.len() as u64;
        }
        Ok(())
    }

    /// The end of the record, also from the days before when there is little of today.
    fn recent(&self) -> String {
        let mut parts = vec![];
        let mut room = MAX_REPORT;
        for (date, path) in self.files().into_iter().rev() {
            let read = || -> io::Result<Vec<u8>> {
                let mut f = File::open(path)?;
                let length = f.metadata()?.len();
                f.seek(SeekFrom::Start(length.saturating_sub(room)))?;
                let mut b = vec![];
                f.take(room).read_to_end(&mut b)?;
                Ok(b)
            };
            let Ok(b) = read() else { continue };
            room -= b.len() as u64;
            parts.push(format!("=== {date} ===\n{}", String::from_utf8_lossy(&b)));
            if room == 0 {
                break;
            }
        }
        parts.reverse();
        parts.join("\n")
    }

    /// Everything needed to look for a fault in one file; returns where it is.
    pub fn report(&self, now: SystemTime, state: &str, plan: &Plan) -> io::Result<PathBuf> {
        let folder = self.folder.join("reports");
        fs::create_dir_all(&folder)?;
        let now = DateTime::<Local>::from(now);
        let file = folder.join(now.format("%Y-%m-%d-%H%M%S.txt").to_string());
        let mut text = String::new();
        let _ = writeln!(
            text,
            "{}\n{}\n",
            self.about,
            now.format("%Y-%m-%d %H:%M:%S")
        );
        text.push_str("* notice, $ request of the user, > sent, < received\n\n");
        let _ = writeln!(text, "{}\n=== state ===\n{state}\n", self.recent());
        let _ = writeln!(text, "=== plan ===\n{}", plan.json());
        fs::write(&file, text)?;
        Ok(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = format!("hradlo-journal-{name}-{}", std::process::id());
            Folder(std::env::temp_dir().join(folder))
        }

        fn journal(&self, simulator: bool) -> Journal {
            Journal::new(&self.0.join("layout.json"), simulator, "Hradlo".into())
        }

        fn names(&self) -> Vec<String> {
            let all = fs::read_dir(self.0.join("layout.logs")).unwrap();
            let mut all: Vec<String> = all
                .map(|f| f.unwrap().file_name().into_string().unwrap())
                .collect();
            all.sort();
            all
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Noon, so that no time zone and no change of the time moves it to another day.
    fn at(day: u64) -> SystemTime {
        let first = NaiveDate::from_ymd_opt(2026, 3, 1).unwrap() + Days::new(day);
        let noon = first.and_hms_opt(12, 0, 0).unwrap();
        noon.and_local_timezone(Local).unwrap().into()
    }

    fn record(day: u64, kind: Kind, text: &str) -> Record {
        Record {
            time: at(day),
            kind,
            text: text.into(),
        }
    }

    #[test]
    fn a_file_for_every_day() {
        let f = Folder::new("days");
        let mut j = f.journal(false);
        j.write(&[]).unwrap();
        assert!(!f.0.exists());
        j.write(&[
            record(0, Kind::Notice, "Connected"),
            record(0, Kind::Sent, "stop\nA0"),
            record(1, Kind::Received, "answer"),
        ])
        .unwrap();
        f.journal(true)
            .write(&[record(1, Kind::User, "stop")])
            .unwrap();
        fs::write(f.0.join("layout.logs/notes.txt"), "mine").unwrap();
        let read = |name: &str| fs::read_to_string(f.0.join("layout.logs").join(name)).unwrap();
        assert_eq!(
            read("2026-03-01.txt"),
            "--- Hradlo ---\n12:00:00.000 * Connected\n12:00:00.000 > stop A0\n"
        );
        assert!(read("2026-03-02.txt").ends_with("12:00:00.000 < answer\n"));

        // the next start goes on in the same file; two weeks later only new ones stay
        let mut j = f.journal(false);
        j.write(&[record(1, Kind::Notice, "again")]).unwrap();
        assert!(read("2026-03-02.txt").contains("answer\n--- Hradlo ---\n"));
        j.write(&[record(14, Kind::Notice, "later")]).unwrap();
        assert_eq!(
            f.names(),
            [
                "2026-03-02-simulator.txt",
                "2026-03-02.txt",
                "2026-03-15.txt",
                "notes.txt"
            ]
        );
    }

    #[test]
    fn full_file_takes_only_notices() {
        let f = Folder::new("full");
        let mut j = f.journal(false);
        j.write(&[record(0, Kind::Notice, "first")]).unwrap();
        j.day.as_mut().unwrap().size = MAX_DAY + 1;
        for _ in 0..2 {
            j.write(&[
                record(0, Kind::Sent, "message"),
                record(0, Kind::Notice, "fault"),
            ])
            .unwrap();
        }
        let text = fs::read_to_string(f.0.join("layout.logs/2026-03-01.txt")).unwrap();
        assert!(!text.contains("message"));
        assert_eq!(text.matches("fault").count(), 2);
        assert_eq!(text.matches("is full").count(), 1);
    }

    #[test]
    fn report_has_the_end_of_the_record_and_the_plan() {
        let f = Folder::new("report");
        let mut j = f.journal(false);
        j.write(&[
            record(0, Kind::Notice, "yesterday"),
            record(1, Kind::Notice, "today"),
        ])
        .unwrap();
        let later = at(1) + Duration::from_secs(5);
        let file = j.report(later, "{\"power\":true}", &Plan::test()).unwrap();
        assert!(file.ends_with("layout.logs/reports/2026-03-02-120005.txt"));
        let text = fs::read_to_string(file).unwrap();
        let place = |t: &str| text.find(t).unwrap_or_else(|| panic!("no {t}"));
        assert!(place("yesterday") < place("today"));
        assert!(place("today") < place("\"power\":true"));
        assert!(place("\"power\":true") < place("\"sections\""));
        // a report is not a record of a day
        assert_eq!(j.files().len(), 2);
    }

    #[test]
    fn long_texts_are_cut() {
        let r = record(0, Kind::User, &"č".repeat(MAX_TEXT + 1));
        assert_eq!(line(&r).chars().count(), 15 + MAX_TEXT + 2);
    }
}
