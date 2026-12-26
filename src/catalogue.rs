//! Definitions of decoders converted from JMRI by `tools/export_decoders.py`.
//!
//! They are separate data under the GNU GPL, so they are not compiled in: the program
//! looks for them when it runs. The parts of the file are already compressed and go to
//! the panel as they are; the panel understands them (`web/definitions.js`).

use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const NAME: &str = "definitions.bin";
const MARK: &str = "HRADLO1";

pub struct Catalogue {
    file: PathBuf,
    /// Start and length of every part: the index, common pages, families.
    parts: Vec<(u64, u64)>,
}

impl Catalogue {
    /// In the application bundle, next to the program or in the project folder.
    pub fn find() -> Option<Self> {
        let program = std::env::current_exe().ok()?;
        let candidates = program.ancestors().skip(1).flat_map(|folder| {
            ["Resources/decoders", "decoders", "data/decoders"].map(|f| folder.join(f).join(NAME))
        });
        candidates.take(18).find_map(|f| Self::open(&f).ok())
    }

    pub fn open(file: &Path) -> io::Result<Self> {
        let invalid = |why: &str| io::Error::new(io::ErrorKind::InvalidData, why.to_string());
        let opened = File::open(file)?;
        let size = opened.metadata()?.len();
        let mut line = String::new();
        BufReader::new(opened)
            .take(64 * 1024)
            .read_line(&mut line)?;
        let mut words = line.split_whitespace();
        if words.next() != Some(MARK) {
            return Err(invalid("not a file with definitions"));
        }
        let mut start = line.len() as u64;
        let mut parts = vec![];
        for w in words {
            let length: u64 = w.parse().map_err(|_| invalid("length"))?;
            parts.push((start, length));
            start = start.checked_add(length).ok_or_else(|| invalid("length"))?;
        }
        if parts.len() < 3 || start != size {
            return Err(invalid("the file is damaged"));
        }
        let file = file.to_path_buf();
        Ok(Catalogue { file, parts })
    }

    /// One part compressed by gzip. None = there is no such part.
    pub fn part(&self, n: usize) -> io::Result<Option<Vec<u8>>> {
        let Some(&(start, length)) = self.parts.get(n) else {
            return Ok(None);
        };
        let mut f = File::open(&self.file)?;
        f.seek(SeekFrom::Start(start))?;
        let mut data = vec![0; length as usize];
        f.read_exact(&mut data)?;
        Ok(Some(data))
    }

    #[cfg(test)]
    fn families(&self) -> usize {
        self.parts.len() - 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_of_the_project() {
        let c = Catalogue::find().expect("tests run from the project folder");
        assert!(c.families() > 800);
        for n in [0, 1, 2, c.families() + 1] {
            let part = c.part(n).unwrap().unwrap();
            assert_eq!(part[..2], [0x1F, 0x8B], "gzip");
        }
        assert!(c.part(c.families() + 2).unwrap().is_none());
    }

    #[test]
    fn damaged_file() {
        let file = std::env::temp_dir().join(format!("tt-catalogue-{}", std::process::id()));
        for text in ["", "{}", "HRADLO1 1 1 1\nab", "HRADLO1 1 x 1\nabc"] {
            std::fs::write(&file, text).unwrap();
            assert!(Catalogue::open(&file).is_err(), "{text}");
        }
        std::fs::write(&file, "HRADLO1 1 1 1\nabc").unwrap();
        let c = Catalogue::open(&file).unwrap();
        assert_eq!(c.part(2).unwrap().unwrap(), b"c");
        std::fs::remove_file(file).unwrap();
    }
}
