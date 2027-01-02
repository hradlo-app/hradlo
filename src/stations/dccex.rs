//! DCC-EX and the older DCC++: messages like `<t 3 50 1>`.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use super::{LocoState, Outbox, Programmed, Report, Request, Station};
use crate::encode::{Inner, Moves};
use crate::loconet::{ALL_FUNCTIONS, F13_F20, F21_F28, F9_F12, LAST_FUNCTION};
use crate::tr;

const ASK: Duration = Duration::from_secs(3);
/// Marks our requests in the older form of programming.
const CALLBACK: &str = "8421 1";

/// What an output of the command station is for.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Main,
    /// Analog, but DCC-EX drives it by the address of a locomotive too.
    Dc,
    Other,
}

/// One output (`A` to `H`), as far as it is known.
#[derive(Clone, Copy, Default)]
struct Track {
    mode: Option<Mode>,
    on: Option<bool>,
}

pub struct DccEx {
    outbox: Outbox,
    rest: Vec<u8>,
    asked: Option<Instant>,
    /// Major version of DCC-EX; 0 = the original DCC++.
    version: u32,
    named: bool,
    task: Option<(u16, Option<u8>)>,
    /// Outputs that report their power one by one, since DCC-EX 5.2.
    tracks: BTreeMap<char, Track>,
    /// The last power that was reported from here.
    power: Option<bool>,
    /// Ask for the power again: DCC-EX says nothing when a command changes nothing, and nothing
    /// when an output has recovered from an overload.
    check_power: bool,
    /// Turntables that are only accessory decoders, so nobody knows when they stop.
    silent: BTreeSet<u16>,
    /// Turntables that are moving now.
    moving: BTreeSet<u16>,
}

impl Default for DccEx {
    fn default() -> Self {
        DccEx {
            outbox: Outbox::default(),
            rest: vec![],
            asked: None,
            version: 5,
            named: false,
            task: None,
            tracks: BTreeMap::new(),
            power: None,
            check_power: false,
            silent: BTreeSet::new(),
            moving: BTreeSet::new(),
        }
    }
}

impl DccEx {
    fn send(&mut self, text: &str) {
        self.outbox.send(format!("<{text}>\n").into_bytes());
    }

    fn message(&mut self, text: &str, out: &mut Vec<Report>) -> bool {
        // the opcode may stick to the first value
        let opcode = text.chars().next().unwrap_or(' ');
        let words: Vec<&str> = text[opcode.len_utf8()..].split_whitespace().collect();
        let number = |i: usize| words.get(i).and_then(|w: &&str| w.parse::<i64>().ok());
        match opcode {
            'p' => {
                let on = match words.first() {
                    Some(&"1") => true,
                    Some(&"0") => false,
                    _ => return false,
                };
                self.power(on, words.get(1).copied(), out);
            }
            // `= track mode`, sometimes with more words behind it
            '=' => {
                let (Some(track), Some(mode)) = (words.first().and_then(letter), words.get(1))
                else {
                    return true;
                };
                self.tracks.entry(track).or_default().mode = Some(match mode {
                    m if m.starts_with("MAIN") => Mode::Main,
                    m if m.starts_with("DC") => Mode::Dc,
                    _ => Mode::Other,
                });
                if let Some(on) = self.trains_have_power() {
                    self.report_power(on, out);
                }
            }
            'Q' | 'q' => {
                // a definition has three numbers, a state only one
                let (Some(n), 1) = (number(0), words.len()) else {
                    return true;
                };
                if let Ok(address @ 1..=4096) = u16::try_from(n) {
                    out.push(Report::Sensor {
                        address,
                        occupied: opcode == 'Q',
                    });
                }
            }
            'l' => {
                let (Some(loco), Some(speed), Some(on)) = (number(0), number(2), number(3)) else {
                    return false;
                };
                out.push(Report::Loco(LocoState {
                    loco: loco as u16,
                    speed: Some(speed as u8 & 0x7F),
                    forward: Some(speed & 0x80 != 0),
                    functions: Some((ALL_FUNCTIONS, on as u32 & ALL_FUNCTIONS)),
                    foreign: None,
                }));
            }
            'r' => self.programmed(&words, out),
            'i' => {
                let version = text
                    .split_once("V-")
                    .and_then(|v| v.1.split('.').next()?.parse().ok());
                self.version = match (text.starts_with("iDCC-EX"), version) {
                    (true, Some(v)) => v,
                    (true, None) => 5,
                    _ => 0,
                };
                if !self.named {
                    self.named = true;
                    let name: Vec<&str> = text[1..].split_whitespace().take(2).collect();
                    out.push(Report::Name(name.join(" ").replace("V-", "")));
                }
            }
            // `I number position moving`; the lists have only two values
            'I' => {
                let (Some(table), Some(position), Some(moves)) = (number(0), number(1), number(2))
                else {
                    return true;
                };
                self.table(table, position, moves != 0, out);
            }
            // `jO number type position count "name"`, or `jO number X`
            'j' if words.first() == Some(&"O") => {
                let Some(table) = number(1).and_then(|n| u16::try_from(n).ok()) else {
                    return true;
                };
                if words.get(2) == Some(&"X") {
                    out.push(Report::Notice(tr!(
                        "DCC-EX does not list turntable {table}",
                        "DCC-EX točnu {table} neuvádí",
                        "DCC-EX führt die Drehscheibe {table} nicht auf"
                    )));
                } else if let (Some(kind), Some(position)) = (number(2), number(3)) {
                    match kind {
                        0 => self.silent.insert(table),
                        _ => self.silent.remove(&table),
                    };
                    // it says where the bridge is going to, but not that it is still moving
                    if !self.moving.contains(&table) {
                        out.push(Report::Turntable {
                            table,
                            position: position as u8,
                            moves: Moves::Stands,
                        });
                    }
                }
            }
            // sizes, switches, outputs, currents, displays and answers to unknown commands
            '#' | 'H' | 'Y' | 'X' | 'O' | 'c' | 'j' | '@' | '*' | 'N' | 'e' | 'a' | 'T' => {}
            _ => return false,
        }
        true
    }

    /// `p1 A` is about one output, `p1 PROG` about the programming track and `p1` about all of them.
    fn power(&mut self, on: bool, what: Option<&str>, out: &mut Vec<Report>) {
        if let Some(track) = what.as_ref().and_then(letter) {
            // only their modes say which ones are for trains
            if self.tracks.is_empty() {
                self.send("=");
            }
            self.tracks.entry(track).or_default().on = Some(on);
        }
        let one_by_one = self.tracks.values().any(|t| t.on.is_some());
        let power = match self.trains_have_power() {
            Some(power) => power,
            // the modes are not known yet, what is said about all outputs is enough until then
            None if one_by_one => match what {
                None | Some("MAIN" | "JOIN") => on,
                _ => return,
            },
            // older versions say it by one message: only the programming track is on
            None => match (on, what) {
                (true, Some("PROG")) => false,
                (false, Some("PROG")) => return,
                _ => on,
            },
        };
        self.report_power(power, out);
    }

    /// Every main track has to be on, as in DCC-EX itself. Without a main track the analog ones count.
    fn trains_have_power(&self) -> Option<bool> {
        let reported = self.tracks.values().filter_map(|t| Some((t.on?, t.mode)));
        let known: Vec<(bool, Mode)> = reported
            .map(|(on, m)| Some((on, m?)))
            .collect::<Option<_>>()?;
        if known.is_empty() {
            return None;
        }
        let all_on = |mode| {
            let mut tracks = known.iter().filter(|t| t.1 == mode).peekable();
            tracks.peek().is_some().then(|| tracks.all(|t| t.0))
        };
        Some(
            all_on(Mode::Main)
                .or_else(|| all_on(Mode::Dc))
                .unwrap_or(false),
        )
    }

    fn report_power(&mut self, on: bool, out: &mut Vec<Report>) {
        if self.power.replace(on) != Some(on) && !on {
            self.check_power = true;
        }
        out.push(Report::Power(on));
    }

    fn table(&mut self, table: i64, position: i64, moves: bool, out: &mut Vec<Report>) {
        let (Ok(table), Ok(position)) = (u16::try_from(table), u8::try_from(position)) else {
            return;
        };
        match moves {
            true => self.moving.insert(table),
            false => self.moving.remove(&table),
        };
        let moves = match moves {
            true => Moves::UntilReport,
            // that is the beginning of the move, the end is never reported
            false if self.silent.contains(&table) => Moves::Silently,
            false => Moves::Stands,
        };
        out.push(Report::Turntable {
            table,
            position,
            moves,
        });
    }

    /// `r cv value`, or `r n|n|cv value` from the older ones; -1 = failure.
    fn programmed(&mut self, words: &[&str], out: &mut Vec<Report>) {
        let Some((cv, written)) = self.task else {
            return;
        };
        let (Some(first), Some(value)) = (words.first(), words.get(1)) else {
            return;
        };
        let of = first.rsplit('|').next().and_then(|c| c.parse::<u16>().ok());
        let Ok(value) = value.parse::<i32>() else {
            return;
        };
        if of != Some(cv) {
            return;
        }
        self.task = None;
        let result = match u8::try_from(value) {
            Ok(v) if written.is_none_or(|w| w == v) => Programmed::Done(v),
            _ => Programmed::Silence,
        };
        out.push(Report::Cv { cv, result });
    }
}

/// The letter of an output.
fn letter(word: &&str) -> Option<char> {
    match word.as_bytes() {
        [c @ b'A'..=b'H'] => Some(char::from(*c)),
        _ => None,
    }
}

impl Station for DccEx {
    fn outbox(&mut self) -> &mut Outbox {
        &mut self.outbox
    }

    fn start(&mut self, now: Instant) {
        self.rest.clear();
        self.task = None;
        self.named = false;
        self.moving.clear();
        self.tracks.clear();
        self.power = None;
        self.check_power = false;
        self.asked = Some(now);
        self.send("s");
        self.send("Q");
    }

    fn poll(&mut self, now: Instant) {
        if self
            .asked
            .is_none_or(|t| now.saturating_duration_since(t) > ASK)
        {
            self.asked = Some(now);
            if self.named {
                let check = std::mem::take(&mut self.check_power);
                self.send(if check { "s" } else { "#" });
            } else {
                // opening of the port restarts an Arduino, the first question got lost
                self.send("s");
                self.send("Q");
            }
        }
    }

    fn request(&mut self, _now: Instant, r: Request, _out: &mut Vec<Report>) {
        match r {
            Request::Power(on) => {
                self.check_power = true;
                self.send(if on { "1" } else { "0" });
            }
            Request::EmergencyStop => self.outbox.urgent(b"<!>\n".to_vec()),
            Request::Drive {
                loco,
                speed,
                forward,
            } => {
                // 0-126, -1 = emergency stop
                let steps = match speed {
                    0 => 0,
                    1 => -1,
                    n => i32::from(n) - 1,
                };
                let direction = u8::from(forward);
                self.send(&match self.version {
                    0 => format!("t 1 {loco} {steps} {direction}"),
                    _ => format!("t {loco} {steps} {direction}"),
                });
            }
            Request::Functions { loco, on, changed } => {
                if self.version == 0 {
                    // DCC++ sends whole groups of functions
                    let low = 128 | (on & 1) << 4 | on >> 1 & 0x0F;
                    self.send(&format!("f {loco} {low}"));
                    self.send(&format!("f {loco} {}", 176 | on >> 5 & 0x0F));
                    if changed & F9_F12 != 0 {
                        self.send(&format!("f {loco} {}", 160 | on >> 9 & 0x0F));
                    }
                    if changed & F13_F20 != 0 {
                        self.send(&format!("f {loco} 222 {}", on >> 13 & 0xFF));
                    }
                    if changed & F21_F28 != 0 {
                        self.send(&format!("f {loco} 223 {}", on >> 21 & 0xFF));
                    }
                    return;
                }
                for f in (0..=LAST_FUNCTION).filter(|f| changed >> f & 1 != 0) {
                    self.send(&format!("F {loco} {f} {}", on >> f & 1));
                }
            }
            Request::Switch {
                address,
                straight,
                active,
            } => {
                // the station makes the pulse by itself
                if active {
                    let (decoder, output) = ((address - 1) / 4 + 1, (address - 1) % 4);
                    let thrown = u8::from(!straight);
                    self.send(&format!("a {decoder} {output} {thrown}"));
                }
            }
            Request::Acquire(loco) => {
                if self.version > 0 {
                    self.send(&format!("t {loco}"));
                }
            }
            Request::Release(_) => {}
            Request::ReadCv(cv) => {
                self.task = Some((cv, None));
                self.send(&match self.version {
                    0..=3 => format!("R {cv} {CALLBACK}"),
                    _ => format!("R {cv}"),
                });
            }
            Request::WriteCv(cv, value) => {
                self.task = Some((cv, Some(value)));
                self.send(&match self.version {
                    0..=3 => format!("W {cv} {value} {CALLBACK}"),
                    _ => format!("W {cv} {value}"),
                });
            }
            Request::WriteMain { loco, cv, value } => self.send(&format!("w {loco} {cv} {value}")),
            Request::QuerySensors => self.send("Q"),
            Request::QueryPower => self.send("s"),
            // the original DCC++ has neither turntables nor time
            Request::Inner(what) if self.version > 0 => match what {
                Inner::Turn { table, position } => {
                    self.send(&match self.silent.contains(&table) {
                        true => format!("I {table} {position}"),
                        // 0 = keep the polarity as EX-Turntable has it for the position
                        false => format!("I {table} {position} 0"),
                    });
                }
                Inner::AskTable(table) => self.send(&format!("JO {table}")),
                Inner::Time { minute, rate } => self.send(&format!("JC {minute} {rate}")),
                Inner::Table { .. } | Inner::AskLocomotives => {}
            },
            Request::Inner(_) => {}
        }
    }

    fn receive(&mut self, _now: Instant, data: &[u8], out: &mut Vec<Report>) -> bool {
        let mut heard = false;
        for &b in data {
            match b {
                b'<' => self.rest = vec![b'<'],
                b'>' if self.rest.first() == Some(&b'<') => {
                    let text = String::from_utf8_lossy(&self.rest[1..]).trim().to_string();
                    self.rest.clear();
                    if !text.is_empty() {
                        heard |= self.message(&text, out);
                    }
                }
                _ if !self.rest.is_empty() && self.rest.len() < 512 => self.rest.push(b),
                _ => {}
            }
        }
        heard
    }

    fn is_text(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(d: &mut DccEx, text: &str) -> Vec<Report> {
        let mut out = vec![];
        d.receive(Instant::now(), text.as_bytes(), &mut out);
        out
    }

    fn sent(d: &mut DccEx, r: Request) -> Vec<String> {
        let now = Instant::now();
        d.outbox.clear();
        d.request(now, r, &mut vec![]);
        let all = std::iter::from_fn(|| d.outbox.next(now));
        all.map(|p| String::from_utf8(p.bytes).unwrap().trim().into())
            .collect()
    }

    /// Power after a message, `None` = nothing new was said
    fn power(d: &mut DccEx, text: &str) -> Option<bool> {
        let all = heard(d, text).into_iter();
        let mut all = all.map(|r| match r {
            Report::Power(on) => on,
            r => panic!("{r:?}"),
        });
        let first = all.next()?;
        assert!(all.all(|on| on == first), "{text} goes there and back");
        Some(first)
    }

    #[test]
    fn power_of_single_tracks() {
        let mut d = DccEx::default();
        // the modes are asked for by the first report, until then only the summary counts
        d.outbox.clear();
        let all_on = "<p1 A><p1 B><p1><p1 MAIN><p1 PROG>";
        assert_eq!(power(&mut d, all_on), Some(true));
        let ask = d.outbox.next(Instant::now()).unwrap();
        assert_eq!(ask.bytes, b"<=>\n");
        assert_eq!(power(&mut d, "<= A MAIN><= B PROG>"), Some(true));
        // a programming track without power is no failure
        assert_eq!(power(&mut d, "<p1 A><p0 B><p1 MAIN>"), Some(true));
        // and with power it does not feed trains
        assert_eq!(power(&mut d, "<p0 A><p1 B><p1 PROG>"), Some(false));
        assert_eq!(power(&mut d, "<p1 A><p1 B><p1  JOIN><p1>"), Some(true));
        assert_eq!(power(&mut d, "<p0 A><p0 B><p0>"), Some(false));

        // two main tracks, an unused one and a booster
        let modes = "<= A MAIN><= B MAIN I><= C NONE><= D BOOST>";
        power(&mut d, modes);
        assert_eq!(power(&mut d, "<p0 A><p0 B><p0 C><p0 D><p0>"), Some(false));
        assert_eq!(power(&mut d, "<p1 A>"), Some(false), "B is still off");
        assert_eq!(power(&mut d, "<p1 B><p0 C><p0 D><p1 MAIN>"), Some(true));
        assert_eq!(power(&mut d, "<p1 A>"), Some(true));
        assert_eq!(power(&mut d, "<p0 B><p0 C><p0 D>"), Some(false));

        // only analog tracks
        power(&mut d, "<= A DC 3><= B DCX 4><= D NONE>");
        assert_eq!(power(&mut d, "<p1 B>"), Some(true));
        assert_eq!(power(&mut d, "<p0 A>"), Some(false));
        // no track for trains at all
        assert_eq!(power(&mut d, "<= B NONE><= A PROG>"), Some(false));
    }

    #[test]
    fn power_in_older_versions() {
        let mut d = DccEx::default();
        for (text, expected) in [
            ("<p1>", Some(true)),
            ("<p0>", Some(false)),
            ("<p1 MAIN>", Some(true)),
            ("<p1 PROG>", Some(false)),
            ("<p1 JOIN>", Some(true)),
            ("<p0 PROG>", None),
            ("<p0 MAIN>", Some(false)),
        ] {
            assert_eq!(power(&mut d, text), expected, "{text}");
        }
        assert!(
            d.outbox.next(Instant::now()).is_none(),
            "they know no modes"
        );
    }

    #[test]
    fn power_is_asked_for_again() {
        let mut d = DccEx::default();
        let mut now = Instant::now();
        d.start(now);
        heard(&mut d, "<iDCC-EX V-5.4.0 / MEGA / X G-1><p1>");
        let mut asks = |d: &mut DccEx| {
            d.outbox.clear();
            now += ASK * 2;
            d.poll(now);
            String::from_utf8(d.outbox.next(now).unwrap().bytes).unwrap()
        };
        assert_eq!(asks(&mut d), "<#>\n");
        heard(&mut d, "<p0>");
        assert_eq!([asks(&mut d), asks(&mut d)], ["<s>\n", "<#>\n"]);
        heard(&mut d, "<p0>");
        assert_eq!(asks(&mut d), "<#>\n", "that is nothing new");
        // the output has recovered by itself, so DCC-EX does not answer the command
        assert_eq!(sent(&mut d, Request::Power(true)), ["<1>"]);
        assert_eq!([asks(&mut d), asks(&mut d)], ["<s>\n", "<#>\n"]);
    }

    #[test]
    fn turntables_and_time() {
        let mut d = DccEx::default();
        let table = |position, moves| {
            [Report::Turntable {
                table: 600,
                position,
                moves,
            }]
        };
        let turn = Request::Inner(Inner::Turn {
            table: 600,
            position: 5,
        });
        // EX-Turntable says when it starts and stops
        let ex = r#"<jO 600 1 0 8 "Depot">"#;
        assert_eq!(heard(&mut d, ex), table(0, Moves::Stands));
        assert_eq!(sent(&mut d, turn), ["<I 600 5 0>"]);
        assert_eq!(heard(&mut d, "<I 600 5 1>"), table(5, Moves::UntilReport));
        assert_eq!(heard(&mut d, r#"<jO 600 1 5 8 "">"#), [], "it still moves");
        assert_eq!(heard(&mut d, "<I 600 5 0>"), table(5, Moves::Stands));
        // lists and definitions say nothing about a move
        assert_eq!(heard(&mut d, "<I 600 5>\n<I>\n<jO 600 601>"), []);
        // an accessory decoder only gets the command
        heard(&mut d, r#"<jO 600 0 5 8 "">"#);
        assert_eq!(sent(&mut d, turn), ["<I 600 5>"]);
        assert_eq!(heard(&mut d, "<I 600 5 0>"), table(5, Moves::Silently));
        assert!(matches!(heard(&mut d, "<jO 7 X>")[..], [Report::Notice(_)]));

        let time = Request::Inner(Inner::Time {
            minute: 380,
            rate: 6,
        });
        assert_eq!(sent(&mut d, time), ["<JC 380 6>"]);
        heard(&mut d, "<iDCC++ BASE STATION FOR ARDUINO MEGA>");
        assert!(sent(&mut d, time).is_empty() && sent(&mut d, turn).is_empty());
    }
}
