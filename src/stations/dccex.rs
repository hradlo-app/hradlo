//! DCC-EX and the older DCC++: messages like `<t 3 50 1>`.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use super::{LocoState, Outbox, Programmed, Report, Request, Station};
use crate::encode::{Inner, Moves};
use crate::loconet::{ALL_FUNCTIONS, F13_F20, F21_F28, F9_F12, LAST_FUNCTION};
use crate::tr;

const ASK: Duration = Duration::from_secs(3);
/// Marks our requests in the older form of programming.
const CALLBACK: &str = "8421 1";

pub struct DccEx {
    outbox: Outbox,
    rest: Vec<u8>,
    asked: Option<Instant>,
    /// Major version of DCC-EX; 0 = the original DCC++.
    version: u32,
    named: bool,
    task: Option<(u16, Option<u8>)>,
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
                // power of the programming track alone says nothing about trains
                if words.get(1) != Some(&"PROG") {
                    out.push(Report::Power(on));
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

impl Station for DccEx {
    fn outbox(&mut self) -> &mut Outbox {
        &mut self.outbox
    }

    fn start(&mut self, now: Instant) {
        self.rest.clear();
        self.task = None;
        self.named = false;
        self.moving.clear();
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
                self.send("#");
            } else {
                // opening of the port restarts an Arduino, the first question got lost
                self.send("s");
                self.send("Q");
            }
        }
    }

    fn request(&mut self, _now: Instant, r: Request, _out: &mut Vec<Report>) {
        match r {
            Request::Power(on) => self.send(if on { "1" } else { "0" }),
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
                Inner::Table { .. } => {}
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
