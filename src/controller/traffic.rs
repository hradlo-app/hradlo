//! Messages exchanged with the command station, in words the user understands.

use crate::lang::pick;
use crate::tr;
use std::collections::VecDeque;
use std::time::{SystemTime, UNIX_EPOCH};

use super::aspects::Lamps;
use super::{json_list, text_json, Controller};
use crate::encode::{self, Inner, Moves};
use crate::journal::Kind;
use crate::loconet::{decode, Message, PROGRAMMER};

const KEPT: usize = 300;

struct Entry {
    id: u64,
    ms: u128,
    sent: bool,
    bytes: String,
    text: String,
    /// Our message that these bytes come from, when another system is connected.
    about: String,
}

fn hex(data: &[u8]) -> String {
    let bytes: Vec<String> = data.iter().map(|b| format!("{b:02X}")).collect();
    bytes.join(" ")
}

/// For the record of the day; messages without a meaning already consist of bytes.
fn with_bytes(text: &str, bytes: &str) -> String {
    match text.contains(bytes) {
        true => text.into(),
        false => format!("{text} [{bytes}]"),
    }
}

#[derive(Default)]
pub(super) struct Traffic {
    entries: VecDeque<Entry>,
    last: u64,
    version: u64,
    /// Bytes from a command station of another system and what they mean.
    incoming: Option<(String, Vec<String>)>,
    /// The command station repeats what we send; that is not its answer.
    echoes: VecDeque<Vec<u8>>,
}

impl Controller {
    pub(super) fn expect_echo(&mut self, data: &[u8]) {
        self.traffic.echoes.push_back(data.to_vec());
        if self.traffic.echoes.len() > 16 {
            self.traffic.echoes.pop_front();
        }
    }

    pub(super) fn message_sent(&mut self, data: &[u8]) {
        self.expect_echo(data);
        // the driver of another system tells what it has really sent
        if !self.state.bridged {
            let (bytes, text) = (hex(data), self.describe(data));
            self.record(Kind::Sent, with_bytes(&text, &bytes));
            self.log(true, bytes, text, String::new());
        }
    }

    pub(super) fn message_received(&mut self, data: &[u8]) {
        let echo = self.traffic.echoes.iter().position(|e| e == data);
        match echo {
            Some(i) => drop(self.traffic.echoes.remove(i)),
            // the answer to repeated functions; a refusal is worth knowing about
            None if self.repeating && data.starts_with(&[0xB4, 0x6D]) && data[2] != 0 => {}
            None if self.state.bridged => {
                let text = self.describe(data);
                if let Some((_, texts)) = &mut self.traffic.incoming {
                    texts.push(text);
                }
            }
            None => {
                let (bytes, text) = (hex(data), self.describe(data));
                self.record(Kind::Received, with_bytes(&text, &bytes));
                self.log(false, bytes, text, String::new());
            }
        }
    }

    /// Messages in the language of another system: `> our message|bytes`, then
    /// `< bytes`, what they mean as LocoNet messages, and `.`
    pub(super) fn wire(&mut self, line: &str) {
        if let Some((about, bytes)) = line.strip_prefix("> ").and_then(|l| l.split_once('|')) {
            let message: Result<Vec<u8>, _> = about
                .split(' ')
                .map(|h| u8::from_str_radix(h, 16))
                .collect();
            let message = message.unwrap_or_default();
            // the model time goes out every minute, it would push everything else away
            if matches!(encode::read_inner(&message), Some(Inner::Time { .. })) {
                return;
            }
            let text = self.describe(&message);
            self.record(Kind::Sent, with_bytes(&text, bytes));
            self.log(true, bytes.into(), text, about.into());
        } else if let Some(bytes) = line.strip_prefix("< ") {
            self.traffic.incoming = Some((bytes.into(), vec![]));
        } else if let Some((bytes, texts)) = self.traffic.incoming.take() {
            let more = texts.len().saturating_sub(3);
            let mut text = texts.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
            if more > 0 {
                text.push_str(&tr!(
                    " and others ({more})",
                    " a další ({more})",
                    " und weitere ({more})"
                ));
            }
            if !texts.is_empty() {
                self.record(Kind::Received, with_bytes(&texts.join(", "), &bytes));
                self.log(false, bytes, text, String::new());
            }
        }
    }

    fn log(&mut self, sent: bool, bytes: String, text: String, about: String) {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let ms = since.map_or(0, |d| d.as_millis());
        self.traffic.version += 1;
        // one message of ours may need several of theirs
        if let Some(e) = self.traffic.entries.back_mut() {
            if e.sent && !about.is_empty() && e.about == about && ms.abs_diff(e.ms) < 1000 {
                return e.bytes.push_str(&format!(" · {bytes}"));
            }
        }
        let entry = Entry {
            id: self.traffic.last + 1,
            ms,
            sent,
            bytes,
            text,
            about,
        };
        self.traffic.last += 1;
        self.traffic.entries.push_back(entry);
        if self.traffic.entries.len() > KEPT {
            self.traffic.entries.pop_front();
        }
    }

    /// Grows with every message.
    pub fn traffic_version(&self) -> u64 {
        self.traffic.version
    }

    /// `[[id, milliseconds, sent, bytes, text], ...]`, the oldest first.
    pub fn traffic_json(&self) -> String {
        let entries = self.traffic.entries.iter().map(|e| {
            let (bytes, text) = (text_json(&e.bytes), text_json(&e.text));
            format!("[{},{},{},{bytes},{text}]", e.id, e.ms, e.sent)
        });
        format!("[{}]", json_list(entries))
    }

    pub(super) fn describe(&self, b: &[u8]) -> String {
        let Ok(message) = decode(b) else {
            return tr!(
                "unreadable message",
                "nečitelná zpráva",
                "unlesbare Meldung"
            );
        };
        if let Some(what) = encode::read_inner(b) {
            return self.describe_inner(what);
        }
        let in_slot = |slot: u8| {
            let own = self.throttles.iter().find(|t| t.1.slot == Some(slot));
            let other = || self.state.slots.get(&slot).and_then(|s| s.address);
            match own.map(|t| *t.0).or_else(other).filter(|a| *a > 0) {
                Some(a) => self.plan.loco_name(a),
                None => format!("slot {slot}"),
            }
        };
        let functions = |f: u32, range: std::ops::RangeInclusive<u32>| {
            let on: Vec<String> = range
                .filter(|n| f >> n & 1 != 0)
                .map(|n| format!("F{n}"))
                .collect();
            match on.is_empty() {
                true => tr!("functions off", "funkce vypnuté", "Funktionen aus"),
                false => tr!("on: {}", "zapnuté {}", "ein: {}", on.join(", ")),
            }
        };
        match message {
            Message::Speed { slot, speed } => match speed {
                0 => tr!("{}: stop", "{}: stát", "{}: anhalten", in_slot(slot)),
                1 => tr!(
                    "{}: stop at once",
                    "{}: okamžitě stát",
                    "{}: sofort anhalten",
                    in_slot(slot)
                ),
                n => {
                    let percent = (f64::from(n - 1) / 1.26).round();
                    tr!(
                        "{}: speed {percent} %",
                        "{}: rychlost {percent} %",
                        "{}: Geschwindigkeit {percent} %",
                        in_slot(slot)
                    )
                }
            },
            Message::DirectionFunctions {
                slot,
                forward,
                functions: f,
            } => tr!(
                "{}: direction {}, {}",
                "{}: směr {}, {}",
                "{}: Richtung {}, {}",
                in_slot(slot),
                if forward {
                    pick("forward", "vpřed", "vorwärts")
                } else {
                    pick("backward", "vzad", "rückwärts")
                },
                functions(f.into(), 0..=4)
            ),
            Message::Functions5To8 { slot, functions: f } => {
                format!("{}: {}", in_slot(slot), functions(u32::from(f) << 5, 5..=8))
            }
            Message::HigherFunctions {
                locomotive,
                mask,
                functions: f,
            } => {
                let first = mask.trailing_zeros();
                let range = first..=first + mask.count_ones() - 1;
                let name = self.plan.loco_name(locomotive);
                format!("{name}: {}", functions(f, range))
            }
            Message::Switch { address, .. } if (1017..=1020).contains(&address) => {
                tr!(
                    "question about occupied sections",
                    "dotaz na obsazení úseků",
                    "Anfrage nach besetzten Abschnitten"
                )
            }
            Message::Switch {
                address,
                straight,
                active,
            } => self.describe_switch(address, straight, active),
            Message::Slot {
                slot, locomotive, ..
            } if locomotive > 0 => {
                let name = self.plan.loco_name(locomotive);
                match self.state.bridged {
                    true => tr!(
                        "{name}: state of the locomotive",
                        "{name}: stav lokomotivy",
                        "{name}: Zustand der Lok"
                    ),
                    false => tr!(
                        "{name}: state of slot {slot}",
                        "{name}: stav slotu {slot}",
                        "{name}: Zustand von Slot {slot}"
                    ),
                }
            }
            _ => match b[0] {
                0xBF => {
                    let address = u16::from(b[1]) << 7 | u16::from(b[2]);
                    tr!(
                        "{}: request for control",
                        "{}: žádost o řízení",
                        "{}: Anforderung der Steuerung",
                        self.plan.loco_name(address)
                    )
                }
                0xBA => tr!(
                    "{}: control taken over",
                    "{}: převzetí řízení",
                    "{}: Steuerung übernommen",
                    in_slot(b[1])
                ),
                0xB5 => tr!(
                    "{}: released",
                    "{}: uvolnění",
                    "{}: abgegeben",
                    in_slot(b[1])
                ),
                0xBB => tr!(
                    "question about the state of the command station",
                    "dotaz na stav centrály",
                    "Anfrage nach dem Zustand der Zentrale"
                ),
                0xEF if b.len() == 14 && b[2] == PROGRAMMER => self.describe_programming(b),
                _ => message.to_string(),
            },
        }
    }

    fn describe_inner(&self, what: Inner) -> String {
        let table = |n: u16| {
            let t = self.plan.turntables.iter().find(|t| t.dcc_ex == Some(n));
            t.map_or_else(
                || tr!("turntable {n}", "točna {n}", "Drehscheibe {n}"),
                |t| t.name.clone(),
            )
        };
        match what {
            Inner::Turn { table: n, position } => tr!(
                "{}: move to position {position}",
                "{}: přejet do polohy {position}",
                "{}: zur Position {position} fahren",
                table(n)
            ),
            Inner::AskTable(n) => tr!(
                "{}: question about its position",
                "{}: dotaz na polohu",
                "{}: Anfrage nach der Position",
                table(n)
            ),
            Inner::Table {
                table: n,
                position,
                moves: Moves::Stands,
            } => tr!(
                "{}: stands in position {position}",
                "{}: stojí v poloze {position}",
                "{}: steht in Position {position}",
                table(n)
            ),
            Inner::Table {
                table: n, position, ..
            } => tr!(
                "{}: moving to position {position}",
                "{}: přejíždí do polohy {position}",
                "{}: fährt zur Position {position}",
                table(n)
            ),
            Inner::Time { .. } => pick("model time", "modelový čas", "Modellzeit").into(),
            Inner::AskLocomotives => {
                pick("list of locomotives", "seznam lokomotiv", "Lokliste").into()
            }
        }
    }

    fn describe_switch(&self, address: u16, straight: bool, active: bool) -> String {
        let straight_or_not = |straight| match straight {
            true => pick("straight", "přímo", "gerade"),
            false => pick("diverging", "odbočkou", "abzweigend"),
        };
        let signal = self.owner_of((address, straight)).map(|(lamps, aspect)| {
            let system = self.plan.signal_system;
            let mut what: Vec<String> = vec![];
            let command = aspect.and_then(|a| match lamps {
                Lamps::Main(i) => {
                    let n = &self.plan.signals[i];
                    what.push(n.name_of(system, a));
                    n.command(system, a)
                }
                Lamps::Distant(i) => {
                    let d = &self.plan.distant_signals[i];
                    what.push(d.name_of(system, a));
                    d.commands.get(&a).cloned()
                }
            });
            if command.is_none_or(|c| c.outputs().len() > 1) {
                what.push(format!("{address} {}", straight_or_not(straight)));
            }
            let what = what.join(", ");
            match lamps {
                Lamps::Main(i) => tr!(
                    "signal {}: {what}",
                    "návěstidlo {}: {what}",
                    "Signal {}: {what}",
                    self.plan.signals[i].name
                ),
                Lamps::Distant(i) => {
                    let main = self.tracks.main_signal(i);
                    tr!(
                        "distant signal {}: {what}",
                        "předvěst {}: {what}",
                        "Vorsignal {}: {what}",
                        main.map_or("", |m| &self.plan.signals[m].name)
                    )
                }
            }
        });
        let light = self.plan.lights.iter().find(|l| l.address == address);
        let light = light.map(|l| {
            let state = if straight != l.inverted {
                pick("on", "zapnout", "ein")
            } else {
                pick("off", "vypnout", "aus")
            };
            tr!(
                "light {}: {state}",
                "světlo {}: {state}",
                "Licht {}: {state}",
                l.name
            )
        });
        let text = signal.or(light).unwrap_or_else(|| {
            let switch = self.plan.switches.iter().find(|v| v.address == address);
            let straight = straight != switch.is_some_and(|v| v.inverted);
            let unknown = || pick("switch", "výhybka", "Weiche").into();
            let name = switch.map_or_else(unknown, |v| v.title());
            format!("{name}: {}", straight_or_not(straight))
        });
        let end = if active {
            ""
        } else {
            pick(
                ", end of the pulse",
                ", konec impulzu",
                ", Ende des Impulses",
            )
        };
        format!("{text} (LT{address}){end}")
    }

    fn describe_programming(&self, b: &[u8]) -> String {
        // the request has the same layout as the result
        let mut result = b[..13].to_vec();
        result[0] = 0xE7;
        let Ok(Message::Programming { cv, value, .. }) =
            decode(&crate::encode::with_checksum(&result))
        else {
            return tr!("programming", "programování", "Programmierung");
        };
        let address = u16::from(b[5]) << 7 | u16::from(b[6]);
        match (b[3] & 0x40 != 0, b[3] & 0x04 != 0) {
            (true, true) => tr!(
                "{}: write CV{cv} = {value}",
                "{}: zápis CV{cv} = {value}",
                "{}: CV{cv} = {value} schreiben",
                self.plan.loco_name(address)
            ),
            (true, false) => tr!(
                "programming track: write CV{cv} = {value}",
                "programovací kolej: zápis CV{cv} = {value}",
                "Programmiergleis: CV{cv} = {value} schreiben"
            ),
            _ => tr!(
                "programming track: read CV{cv}",
                "programovací kolej: čtení CV{cv}",
                "Programmiergleis: CV{cv} lesen"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Bench;

    #[test]
    fn messages_of_other_systems() {
        use crate::stations::System;
        let list = |z: &Bench| -> Vec<(u64, u64, bool, String, String)> {
            serde_json::from_str(&z.r.traffic_json()).unwrap()
        };
        let mut z = Bench::over(Some((System::DccExTcp, false)));
        z.command("acquire 11").unwrap();
        z.command("speed 11 63").unwrap();
        z.command("switch 200 0 1").unwrap();
        let name = z.r.plan.loco_name(11);
        let all = list(&z);
        for (sent, bytes, text) in [
            (true, "<t 11>", format!("{name}: request for control")),
            (true, "<t 11 63 1>", format!("{name}: speed 50 %")),
            // wired the other way round, so 0 = closed is the diverging way
            (true, "<a 50 3 0>", "Switch 1: diverging (LT200)".into()),
        ] {
            let e = all.iter().find(|e| e.2 == sent && e.3 == bytes);
            assert_eq!(e.map(|e| &e.4), Some(&text), "{all:?}");
        }
        // sensors come one by one, our own messages are not repeated as answers
        assert!(all.iter().any(|e| !e.2 && e.3 == "<Q 5>"));
        assert!(!all.iter().any(|e| !e.2 && e.4.contains("speed")));

        let mut z = Bench::over(Some((System::Z21, false)));
        z.command("acquire 11").unwrap();
        let before = z.r.traffic_version();
        z.command("speed 11 63").unwrap();
        assert!(z.r.traffic_version() > before);
        let all = list(&z);
        let e = all.iter().find(|e| e.2 && e.4.contains("50 %")).unwrap();
        assert_eq!(e.3, "0A 00 40 00 E4 13 00 0B C0 3C");
        // one packet about eighty sensors is one line
        let sensors = all.iter().filter(|e| e.3.starts_with("0F 00 80 00 00"));
        assert!((1..=2).contains(&sensors.count()));
        // nothing of the LocoNet that is only pretended
        assert!(all
            .iter()
            .all(|e| !e.3.starts_with("A0 ") && !e.3.starts_with("BF ")));
    }

    #[test]
    fn messages_in_words() {
        let mut z = Bench::new();
        z.command("acquire 11").unwrap();
        z.command("speed 11 63").unwrap();
        z.command("switch 200 0 1").unwrap();
        z.command("function 11 10 1").unwrap();
        let read = r#"{"action":"write","address":11,"main":true,"confirmed":true,
            "values":[{"cv":3,"value":200}]}"#;
        z.r.program(z.t, read).unwrap();
        z.run(0.5);
        let list: Vec<(u64, u64, bool, String, String)> =
            serde_json::from_str(&z.r.traffic_json()).unwrap();
        let name = z.r.plan.loco_name(11);
        for (bytes, text) in [
            ("A0 01 40 1E", format!("{name}: speed 50 %")),
            ("BF 00 0B 4B", format!("{name}: request for control")),
            ("ED 0B 7F 23 02 0B 22", format!("{name}: on: F10")),
            (
                "EF 0E 7C 67 00 00 0B 00 02 02 48 7F 7F",
                format!("{name}: write CV3 = 200"),
            ),
        ] {
            let e = list.iter().find(|e| e.2 && e.3.starts_with(bytes));
            assert_eq!(e.map(|e| &e.4), Some(&text), "{bytes}");
        }
        assert!(list
            .iter()
            .any(|e| e.2 && e.4.contains("diverging (LT200)")));
        // echoes of our own messages are left out, answers are there
        let received: Vec<_> = list.iter().filter(|e| !e.2).collect();
        assert!(!received.iter().any(|e| e.3.starts_with("A0 01 40")));
        assert!(received.iter().any(|e| e.3.starts_with("E7 0E 01")));
        assert_eq!(z.sent.len(), list.iter().filter(|e| e.2).count());
        // the result of programming says nothing about the power
        assert_eq!(z.r.state.power, Some(true));
    }
}
