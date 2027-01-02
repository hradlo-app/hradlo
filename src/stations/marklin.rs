//! Märklin Central Station 2 and 3: frames of the CAN bus in UDP packets of 13 bytes.
//! Written according to the CS2 CAN protocol 2.0, which JMRI follows only partly.
//!
//! The number of a device on the bus (Loc-ID) says its protocol as well, see `loco_id`.
//! Everything was tried only with an imitation.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use super::{Listed, LocoState, Outbox, Packet, Programmed, Report, Request, Station, ANSWER};
use crate::encode::Inner;
use crate::loconet::LAST_FUNCTION;
use crate::vehicle_address::{self, Protocol};

const ASK: Duration = Duration::from_secs(3);
const ASK_INPUTS: Duration = Duration::from_secs(15);
const PROGRAMMING: Duration = Duration::from_secs(15);
const FRAME: usize = 13;
/// Identifies us on the bus.
const HASH: [u8; 2] = [0x03, 0x00];

const SYSTEM: u8 = 0x00;
const SPEED: u8 = 0x04;
const DIRECTION: u8 = 0x05;
const FUNCTION: u8 = 0x06;
const READ_CV: u8 = 0x07;
const WRITE_CV: u8 = 0x08;
const ACCESSORY: u8 = 0x0B;
const INPUT: u8 = 0x11;
const PING: u8 = 0x18;
const ASK_FILE: u8 = 0x20;
const FILE: u8 = 0x21;

/// Program on the main track.
const ON_MAIN: u8 = 0x80;

const MOTOROLA_LOCO: u32 = 0;
const MFX_LOCO: u32 = 0x4000;
const DCC_LOCO: u32 = 0xC000;
const MOTOROLA_ACCESSORY: u32 = 0x3000;
const DCC_ACCESSORY: u32 = 0x3800;
/// Motorola decoders of locomotives have only F0-F4.
const LAST_MOTOROLA_FUNCTION: u8 = 4;

/// Compressed file with all locomotives of the station.
const LOCOMOTIVES: &[u8; 8] = b"loks\0\0\0\0";
/// The next part of the file comes within this time.
const NEXT_PART: Duration = Duration::from_secs(2);
const ATTEMPTS: u8 = 3;
/// More is no list of locomotives.
const LARGEST_FILE: usize = 4_000_000;

/// `Packet::tag` of the ping; the others carry the expected command.
const PINGED: u32 = 0x100;

#[derive(Default)]
pub struct Marklin {
    outbox: Outbox,
    asked: Option<Instant>,
    asked_inputs: Option<Instant>,
    /// Contacts used in the plan.
    used: Vec<u16>,
    /// Devices with contacts; the station itself has the number 0.
    devices: BTreeSet<u16>,
    /// Occupied contacts: device and number.
    occupied: BTreeSet<(u16, u16)>,
    named: bool,
    /// Accessories have Motorola decoders.
    motorola: bool,
    file: Option<File>,
}

/// List of locomotives that is being read.
struct File {
    /// Attempts left, and when the last part came.
    left: u8,
    heard: Instant,
    /// How many bytes will come; None = the head of the file has not come yet.
    length: Option<usize>,
    data: Vec<u8>,
}

fn loco_id(loco: u16) -> u32 {
    let (first, n) = match vehicle_address::split(loco) {
        Some((Protocol::Motorola, n)) => (MOTOROLA_LOCO, n),
        Some((Protocol::Mfx, n)) => (MFX_LOCO, n),
        _ => (DCC_LOCO, loco),
    };
    first + u32::from(n)
}

fn from_loco_id(id: u32) -> Option<u16> {
    let (protocol, first) = match id {
        0..=0x03FF => (Protocol::Motorola, MOTOROLA_LOCO),
        0x4000..=0x7FFF => (Protocol::Mfx, MFX_LOCO),
        0xC000..=0xFFFF => (Protocol::Dcc, DCC_LOCO),
        _ => return None,
    };
    vehicle_address::join(protocol, (id - first) as u16)
}

/// The file is packed by zlib, after four bytes with its length.
fn unpack(data: &[u8]) -> Option<String> {
    let unpacked = [4, 0].into_iter().find_map(|start| {
        let packed = data.get(start..)?;
        miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(packed, LARGEST_FILE).ok()
    })?;
    Some(match String::from_utf8(unpacked) {
        Ok(text) => text,
        // older stations write it in Latin-1
        Err(e) => e.as_bytes().iter().map(|&b| char::from(b)).collect(),
    })
}

/// Locomotives of `lokomotive.cs2`. Those with another protocol are left out.
fn read_locomotives(text: &str) -> Vec<Listed> {
    let mut all: Vec<(Option<u32>, String)> = vec![];
    for line in text.lines().map(str::trim) {
        if line == "lokomotive" {
            all.push((None, String::new()));
        }
        let (Some(last), Some((key, value))) = (all.last_mut(), line.split_once('=')) else {
            continue;
        };
        match key {
            ".uid" => last.0 = u32::from_str_radix(value.trim_start_matches("0x"), 16).ok(),
            ".name" => last.1 = value.split_whitespace().collect::<Vec<_>>().join(" "),
            _ => {}
        }
    }
    let known = |(id, name): (Option<u32>, String)| {
        let address = from_loco_id(id?)?;
        Some(Listed { address, name })
    };
    all.into_iter().filter_map(known).collect()
}

fn frame(command: u8, data: &[u8]) -> Vec<u8> {
    let mut b = vec![
        command >> 7,
        command << 1,
        HASH[0],
        HASH[1],
        data.len() as u8,
    ];
    b.extend(data);
    b.resize(FRAME, 0);
    b
}

fn about(id: u32, data: &[u8]) -> Vec<u8> {
    [&id.to_be_bytes()[..], data].concat()
}

/// LocoNet 2-127 to 8-1000 and back.
fn to_permille(speed: u8) -> u16 {
    match speed {
        0 | 1 => 0,
        n => (u32::from(n - 1) * 1000 / 126) as u16,
    }
}

fn from_permille(v: u16) -> u8 {
    match v {
        0 => 0,
        v => ((u32::from(v.min(1000)) * 126 + 500) / 1000).max(1) as u8 + 1,
    }
}

impl Marklin {
    /// Commands are answered by the same frame with the response bit.
    fn push(&mut self, command: u8, data: &[u8]) {
        let b = frame(command, data);
        self.outbox.push(b, Some(ANSWER), u32::from(command));
    }

    fn ask_inputs(&mut self) {
        for &device in &self.devices {
            for contact in &self.used {
                let data = [device.to_be_bytes(), contact.to_be_bytes()].concat();
                self.outbox.send(frame(INPUT, &data));
            }
        }
    }

    fn ask_file(&mut self, now: Instant) {
        // an older question is answered by the same file
        if let Some(f) = &mut self.file {
            (f.heard, f.length) = (now, None);
            f.data.clear();
        }
        self.push(ASK_FILE, LOCOMOTIVES);
    }

    /// A part of the file with locomotives.
    fn file_part(&mut self, now: Instant, d: &[u8], out: &mut Vec<Report>) {
        let Some(f) = &mut self.file else { return };
        match (d.len(), f.length) {
            (6, _) => {
                let length = u32::from_be_bytes([d[0], d[1], d[2], d[3]]) as usize;
                f.data.clear();
                f.length = Some(length).filter(|l| *l <= LARGEST_FILE);
                f.heard = now;
            }
            (8, Some(length)) => {
                f.heard = now;
                f.data.extend(d);
                if f.data.len() < length {
                    return;
                }
                f.data.truncate(length);
                match unpack(&f.data) {
                    Some(text) => {
                        self.file = None;
                        out.push(Report::Locomotives(read_locomotives(&text)));
                    }
                    // a part was lost or came too late, `poll` asks again
                    None => f.length = None,
                }
            }
            _ => {}
        }
    }

    fn message(&mut self, now: Instant, b: &[u8], out: &mut Vec<Report>) {
        let command = b[0] << 7 | b[1] >> 1;
        let response = b[1] & 1 != 0;
        let length = usize::from(b[4]).min(8);
        let d = &b[5..5 + length];
        if response {
            let tag = self.outbox.asked().map(|p| p.tag);
            if tag == Some(u32::from(command)) {
                self.outbox.answered();
            }
        }
        let id = |d: &[u8]| u32::from_be_bytes([d[0], d[1], d[2], d[3]]);
        let state = |id: u32| {
            Some(LocoState {
                loco: from_loco_id(id)?,
                ..LocoState::default()
            })
        };
        match command {
            SYSTEM if length >= 5 => match d[4] {
                0 => out.push(Report::Power(false)),
                1 => out.push(Report::Power(true)),
                2 if response => out.push(Report::EmergencyStop),
                _ => {}
            },
            SPEED if length == 6 => {
                if let Some(mut s) = state(id(d)) {
                    s.speed = Some(from_permille(u16::from_be_bytes([d[4], d[5]])));
                    out.push(Report::Loco(s));
                }
            }
            DIRECTION if length == 5 && matches!(d[4], 1 | 2) => {
                if let Some(mut s) = state(id(d)) {
                    s.forward = Some(d[4] == 1);
                    out.push(Report::Loco(s));
                }
            }
            FUNCTION if length == 6 && d[4] <= LAST_FUNCTION => {
                if let Some(mut s) = state(id(d)) {
                    s.functions = Some((1 << d[4], u32::from(d[5] != 0) << d[4]));
                    out.push(Report::Loco(s));
                }
            }
            ACCESSORY if length >= 6 && response => {
                let (first, count) = match self.motorola {
                    true => (MOTOROLA_ACCESSORY, 1024),
                    false => (DCC_ACCESSORY, 2048),
                };
                if let Some(n) = id(d).checked_sub(first).filter(|n| *n < count) {
                    if d[4] < 2 && d[5] != 0 {
                        out.push(Report::Switch {
                            address: n as u16 + 1,
                            straight: d[4] == 1,
                        });
                    }
                }
            }
            INPUT if length == 8 => {
                let device = u16::from_be_bytes([d[0], d[1]]);
                let contact = u16::from_be_bytes([d[2], d[3]]);
                self.devices.insert(device);
                match d[5] != 0 {
                    true => self.occupied.insert((device, contact)),
                    false => self.occupied.remove(&(device, contact)),
                };
                // the same number may be on several devices; occupied wins
                let same = |&(_, c): &(u16, u16)| c == contact;
                out.push(Report::Sensor {
                    address: contact,
                    occupied: self.occupied.iter().any(same),
                });
            }
            READ_CV if response && length >= 6 => out.push(Report::Cv {
                cv: u16::from_be_bytes([d[4] & 3, d[5]]),
                result: match length {
                    7 => Programmed::Done(d[6]),
                    _ => Programmed::Silence,
                },
            }),
            WRITE_CV if response && length == 8 => out.push(Report::Cv {
                cv: u16::from_be_bytes([d[4] & 3, d[5]]),
                result: match d[7] & 0x80 != 0 {
                    true => Programmed::Done(d[6]),
                    false => Programmed::Silence,
                },
            }),
            FILE => self.file_part(now, d, out),
            PING if response => {
                if self.outbox.asked().is_some_and(|p| p.tag == PINGED) {
                    self.outbox.answered();
                }
                if !self.named && length == 8 {
                    self.named = true;
                    out.push(Report::Name(format!("Märklin CS {}.{}", d[4], d[5])));
                }
            }
            _ => {}
        }
    }
}

impl Station for Marklin {
    fn outbox(&mut self) -> &mut Outbox {
        &mut self.outbox
    }

    fn start(&mut self, now: Instant) {
        self.named = false;
        self.file = None;
        self.devices = BTreeSet::from([0]);
        self.occupied.clear();
        self.asked = Some(now);
        self.asked_inputs = Some(now);
        self.outbox.push(frame(PING, &[]), Some(ANSWER), PINGED);
        self.ask_inputs();
    }

    fn poll(&mut self, now: Instant) {
        let passed = |t: Instant| now.saturating_duration_since(t) > ASK;
        if self.asked.is_none_or(passed) && self.outbox.idle() {
            self.asked = Some(now);
            self.outbox.push(frame(PING, &[]), Some(ANSWER), PINGED);
        }
        // a lost packet must not leave a section free for ever
        let passed = |t: Instant| now.saturating_duration_since(t) > ASK_INPUTS;
        if self.asked_inputs.is_none_or(passed) {
            self.asked_inputs = Some(now);
            self.ask_inputs();
        }
        let Some(f) = &mut self.file else { return };
        let silent = |t: Instant| now.saturating_duration_since(t) > NEXT_PART;
        if !silent(f.heard) {
            return;
        }
        if f.left == 0 {
            // the program tells the user after a while
            self.file = None;
            return;
        }
        f.left -= 1;
        self.ask_file(now);
    }

    fn request(&mut self, now: Instant, r: Request, out: &mut Vec<Report>) {
        match r {
            Request::Inner(Inner::AskLocomotives) => {
                self.file = Some(File {
                    left: ATTEMPTS - 1,
                    heard: now,
                    length: None,
                    data: vec![],
                });
                self.ask_file(now);
            }
            Request::Inner(_) => {}
            Request::Power(on) => self.push(SYSTEM, &about(0, &[u8::from(on)])),
            Request::EmergencyStop => self.outbox.urgent(frame(SYSTEM, &about(0, &[2]))),
            Request::Drive {
                loco,
                speed: 1,
                forward: _,
            } => self.push(SYSTEM, &about(loco_id(loco), &[3])),
            Request::Drive {
                loco,
                speed,
                forward,
            } => {
                // a change of direction stops the locomotive, so the speed comes last
                let direction = if forward { 1 } else { 2 };
                self.push(DIRECTION, &about(loco_id(loco), &[direction]));
                let speed = to_permille(speed).to_be_bytes();
                self.push(SPEED, &about(loco_id(loco), &speed));
            }
            Request::Functions { loco, on, changed } => {
                for f in (0..=LAST_FUNCTION).filter(|f| changed >> f & 1 != 0) {
                    let state = u8::from(on >> f & 1 != 0);
                    self.push(FUNCTION, &about(loco_id(loco), &[f, state]));
                }
            }
            Request::Switch {
                address,
                straight,
                active,
            } => {
                // the document adds the number itself, but programs tried on a real station
                // (TrainControl, JMRI) send one less
                let first = match self.motorola {
                    true => MOTOROLA_ACCESSORY,
                    false => DCC_ACCESSORY,
                };
                let id = first + u32::from(address - 1);
                let data = [u8::from(straight), u8::from(active)];
                self.push(ACCESSORY, &about(id, &data));
            }
            Request::Acquire(loco) => {
                self.push(DIRECTION, &about(loco_id(loco), &[]));
                let id = loco_id(loco);
                let (sure, last) = match id < MFX_LOCO {
                    true => (LAST_MOTOROLA_FUNCTION, LAST_MOTOROLA_FUNCTION),
                    false => (8, LAST_FUNCTION),
                };
                for f in 0..=sure {
                    self.push(FUNCTION, &about(id, &[f]));
                }
                // most locomotives do not have them all, so nothing waits for these answers
                for f in sure + 1..=last {
                    let b = frame(FUNCTION, &about(loco_id(loco), &[f]));
                    self.outbox.send(b);
                }
                self.push(SPEED, &about(loco_id(loco), &[]));
            }
            Request::Release(_) => {}
            // decoders on the programming track are addressed as number 0
            Request::ReadCv(cv) => {
                let [high, low] = cv.to_be_bytes();
                let b = frame(READ_CV, &about(DCC_LOCO, &[high, low, 1]));
                self.outbox.push(b, Some(PROGRAMMING), READ_CV.into());
            }
            Request::WriteCv(cv, value) => {
                let [high, low] = cv.to_be_bytes();
                let b = frame(WRITE_CV, &about(DCC_LOCO, &[high, low, value, 0]));
                self.outbox.push(b, Some(PROGRAMMING), WRITE_CV.into());
            }
            Request::WriteMain { loco, cv, .. } if !vehicle_address::is_dcc(loco) => {
                let result = Programmed::Unsupported;
                out.push(Report::Cv { cv, result });
            }
            Request::WriteMain { loco, cv, value } => {
                let [high, low] = cv.to_be_bytes();
                let data = [high, low, value, ON_MAIN];
                self.push(WRITE_CV, &about(loco_id(loco), &data));
            }
            Request::QuerySensors => self.ask_inputs(),
            // it tells it only when it changes
            Request::QueryPower => {}
        }
    }

    fn receive(&mut self, now: Instant, data: &[u8], out: &mut Vec<Report>) -> bool {
        for b in data.chunks_exact(FRAME) {
            self.message(now, b, out);
        }
        data.len() >= FRAME
    }

    fn lost(&mut self, p: &Packet, out: &mut Vec<Report>) {
        if p.tag == u32::from(READ_CV) || p.tag == u32::from(WRITE_CV) {
            out.push(Report::Cv {
                cv: u16::from_be_bytes([p.bytes[9] & 3, p.bytes[10]]),
                result: Programmed::Silence,
            });
        }
    }

    fn sensors(&mut self, used: &[u16]) {
        self.used = used.to_vec();
        self.asked_inputs = None;
    }

    fn motorola(&mut self, on: bool) {
        self.motorola = on;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The example from the document of Märklin, shortened, with other protocols added.
    const LIST: &str = "[lokomotive]\nversion\n.major=0\n.minor=3\nsession\n.id=24\n\
        lokomotive\n.uid=0xc3e8\n.name=Dcc-2\n.vorname=Dcc-2\n.adresse=0x3e8\n.typ=dcc\n\
        .funktionen\n..nr=0\n..typ=1\n\
        lokomotive\n.name=BR  24\n.uid=0x18\n.typ=mm2_prg\n\
        lokomotive\n.uid=0x4005\n.name=Ae 6/6\n.typ=mfx\n.sid=0x5\n\
        lokomotive\n.uid=0x805\n.name=Selectrix\n.typ=sx1\n\
        lokomotive\n.name=without a number\n";

    fn parts(file: &[u8]) -> Vec<Vec<u8>> {
        let mut head = (file.len() as u32).to_be_bytes().to_vec();
        head.extend([0, 0]);
        let data = file.chunks(8).map(|c| {
            let mut c = c.to_vec();
            c.resize(8, 0);
            c
        });
        let all = std::iter::once(head).chain(data);
        all.map(|d| frame(FILE, &d)).collect()
    }

    fn packed(text: &[u8]) -> Vec<u8> {
        let mut file = (text.len() as u32).to_be_bytes().to_vec();
        file.extend(miniz_oxide::deflate::compress_to_vec_zlib(text, 6));
        file
    }

    fn asked(now: Instant) -> Marklin {
        let mut m = Marklin::default();
        m.start(now);
        m.request(now, Request::Inner(Inner::AskLocomotives), &mut vec![]);
        m
    }

    fn heard(m: &mut Marklin, now: Instant, parts: &[Vec<u8>]) -> Vec<Report> {
        let mut out = vec![];
        for p in parts {
            m.receive(now, p, &mut out);
        }
        out
    }

    /// Questions about the file among everything that waits to be sent.
    fn questions(m: &mut Marklin) -> usize {
        let all = std::mem::take(&mut m.outbox.queue);
        all.iter().filter(|p| p.bytes[1] == ASK_FILE << 1).count()
    }

    #[test]
    fn numbers_of_all_protocols() {
        for (address, id) in [
            (3, 0xC003),
            (9983, 0xE6FF),
            (10_024, 0x18),
            (11_005, 0x4005),
        ] {
            assert_eq!(loco_id(address), id);
            assert_eq!(from_loco_id(id), Some(address));
        }
        // nobody, Selectrix, accessories and numbers that do not fit
        for id in [0, 0x805, 0x3001, 0x3801, 0x4000, 0x7FFF, 0x8001, 0x1_0001] {
            assert_eq!(from_loco_id(id), None, "{id:X}");
        }
    }

    #[test]
    fn reads_the_list_of_locomotives() {
        let now = Instant::now();
        let listed = |address, name: &str| Listed {
            address,
            name: name.into(),
        };
        let expected = vec![
            listed(1000, "Dcc-2"),
            listed(10_024, "BR 24"),
            listed(11_005, "Ae 6/6"),
        ];
        let all = parts(&packed(LIST.as_bytes()));
        let mut m = asked(now);
        assert_eq!(questions(&mut m), 1);
        let out = heard(&mut m, now, &all);
        assert_eq!(out, [Report::Locomotives(expected.clone())]);
        // nobody has asked for this one
        assert!(heard(&mut m, now, &all).is_empty());
        // a lost part: it asks again, and gives up after three attempts
        let mut m = asked(now);
        let mut t = now;
        questions(&mut m);
        for again in [1, 1, 0, 0] {
            assert!(heard(&mut m, t, &all[..all.len() - 1]).is_empty());
            t += NEXT_PART + Duration::from_millis(100);
            m.poll(t);
            assert_eq!(questions(&mut m), again);
        }
        // parts in a wrong order are not understood, the next attempt is
        let mut m = asked(now);
        let mut mixed = all.clone();
        mixed.swap(2, 3);
        assert!(heard(&mut m, now, &mixed).is_empty());
        let out = heard(&mut m, now, &all);
        assert_eq!(out, [Report::Locomotives(expected)]);
    }

    #[test]
    fn names_in_latin_1() {
        let text = b"lokomotive\n.uid=0x4001\n.name=Z\xFCrich\n";
        let text = unpack(&packed(text)).unwrap();
        assert_eq!(read_locomotives(&text)[0].name, "Z\u{FC}rich");
        assert_eq!(unpack(b"nothing packed"), None);
    }

    #[test]
    fn accessories_of_motorola() {
        let now = Instant::now();
        let mut m = Marklin::default();
        m.motorola(true);
        let r = Request::Switch {
            address: 3,
            straight: true,
            active: true,
        };
        m.request(now, r, &mut vec![]);
        let sent = m.outbox.queue.pop_back().unwrap().bytes;
        assert_eq!(sent[5..11], [0, 0, 0x30, 2, 1, 1]);
        let answer = |id: [u8; 2]| {
            let mut b = frame(ACCESSORY, &[0, 0, id[0], id[1], 1, 1]);
            b[1] |= 1;
            vec![b]
        };
        let straight = true;
        let moved = Report::Switch {
            address: 3,
            straight,
        };
        assert_eq!(heard(&mut m, now, &answer([0x30, 2])), [moved]);
        assert!(heard(&mut m, now, &answer([0x38, 2])).is_empty());
    }
}
