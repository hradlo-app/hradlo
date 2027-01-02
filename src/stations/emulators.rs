//! Command stations of other systems over the simulated layout, only for tests: they
//! understand the bytes of the drivers and answer like the real ones.

use std::collections::{BTreeMap, BTreeSet};

use super::System;
use crate::encode::{self, Inner, Moves};
use crate::loconet::{decode, Message};
use crate::simulator::World;

pub trait Emulator {
    fn hear(&mut self, w: &mut World, data: &[u8]) -> Vec<Vec<u8>>;
    /// Something has happened on the layout.
    fn event(&mut self, w: &mut World, m: &Message) -> Vec<Vec<u8>>;
    /// The last model time that it was given.
    fn time(&self) -> Option<(i32, i32)> {
        None
    }
}

/// A locomotive with a long address for the tests.
pub const LONG: u16 = 3632;

/// All systems with an emulator; the Z21 twice, once with detectors on LocoNet.
pub const EMULATED: [(System, bool); 7] = [
    (System::Z21, false),
    (System::Z21, true),
    (System::XpressNetTcp, false),
    (System::DccExTcp, false),
    (System::NceSerial, false),
    (System::Ecos, false),
    (System::Marklin, false),
];

pub fn emulator(system: System, loconet: bool) -> Box<dyn Emulator> {
    match system {
        System::Z21 => Box::new(Z21 {
            loconet,
            ..Z21::default()
        }),
        System::XpressNetTcp => Box::new(Lenz::default()),
        System::DccExTcp => Box::new(DccEx::default()),
        System::NceSerial => Box::new(Nce::default()),
        System::Ecos => Box::new(Ecos::default()),
        System::Marklin => Box::new(Marklin::default()),
        _ => panic!("no emulator for {system:?}"),
    }
}

#[derive(Clone, Copy)]
struct Loco {
    slot: u8,
    speed: u8,
    forward: bool,
    functions: u32,
}

fn loco(w: &mut World, address: u16) -> Loco {
    let higher = w.higher.get(&address).copied().unwrap_or_default();
    for m in w.receive(&encode::request_locomotive(address)) {
        if let Ok(Message::Slot {
            slot,
            speed,
            forward,
            functions,
            ..
        }) = decode(&m)
        {
            return Loco {
                slot,
                speed,
                forward,
                functions: u32::from(functions) | higher,
            };
        }
    }
    panic!("no slot for {address}");
}

fn drive(w: &mut World, address: u16, speed: u8, forward: bool) {
    let l = loco(w, address);
    if l.forward != forward {
        w.receive(&encode::direction_f0_f4(l.slot, forward, l.functions));
    }
    w.receive(&encode::speed(l.slot, speed));
}

fn functions(w: &mut World, address: u16, mask: u32, on: u32) {
    let l = loco(w, address);
    let f = l.functions & !mask | on & mask;
    for z in encode::functions(l.slot, address, l.forward, f, mask) {
        w.receive(&z);
    }
}

fn switch(w: &mut World, address: u16, straight: bool) {
    w.receive(&encode::switch(address, straight, true));
}

fn power(w: &mut World) -> bool {
    w.receive(&encode::read_slot(0))[0][7] & 1 != 0
}

fn occupied(w: &mut World) -> BTreeSet<u16> {
    let all = w.receive(&encode::query_sensors()[0]);
    all.iter()
        .filter_map(|m| match decode(m) {
            Ok(Message::Sensor {
                address,
                occupied: true,
            }) => Some(address),
            _ => None,
        })
        .collect()
}

fn bits(all: &BTreeSet<u16>, first: u16, count: u16) -> u32 {
    (0..count).fold(0, |b, i| b | u32::from(all.contains(&(first + i))) << i)
}

fn program(w: &mut World, cv: u16, value: Option<u8>) {
    w.receive(&encode::program(None, cv, value));
}

fn program_main(w: &mut World, loco: u16, cv: u16, value: u8) {
    w.receive(&encode::program(Some(loco), cv, Some(value)));
}

fn xor(mut b: Vec<u8>) -> Vec<u8> {
    b.push(b.iter().fold(0, |a, x| a ^ x));
    b
}

fn group1(f: u32) -> u8 {
    (f as u8 & 1) << 4 | (f >> 1) as u8 & 0x0F
}

fn from_group1(b: u8) -> u32 {
    u32::from(b >> 4 & 1 | (b & 0x0F) << 1)
}

fn be(high: u8, low: u8) -> u16 {
    u16::from_be_bytes([high, low])
}

// ---------------------------------------------------------------- Z21

#[derive(Default)]
struct Z21 {
    /// Detectors are on LocoNet, otherwise on R-Bus.
    loconet: bool,
    subscribed: u32,
    service: bool,
    turnouts: BTreeMap<u16, bool>,
    active: Option<u16>,
}

fn z21(header: u16, data: &[u8]) -> Vec<u8> {
    let mut b = (data.len() as u16 + 4).to_le_bytes().to_vec();
    b.extend(header.to_le_bytes());
    b.extend(data);
    b
}

impl Z21 {
    fn x(&mut self, w: &mut World, b: &[u8]) -> Vec<Vec<u8>> {
        let x = |b: Vec<u8>| z21(0x40, &xor(b));
        let info = |w: &mut World, a: u16| {
            let l = loco(w, a);
            let direction = if l.forward { 0x80 } else { 0 };
            let [h, n] = a.to_be_bytes();
            let f = l.functions;
            vec![x(vec![
                0xEF,
                h,
                n,
                4,
                l.speed | direction,
                group1(f),
                (f >> 5) as u8,
                (f >> 13) as u8,
                (f >> 21) as u8,
            ])]
        };
        match b {
            [0x21, 0x24] => {
                let state = if power(w) { 0 } else { 2 } | if self.service { 0x20 } else { 0 };
                vec![x(vec![0x62, 0x22, state])]
            }
            [0x21, on @ (0x80 | 0x81)] => {
                let on = *on == 0x81;
                self.service = false;
                w.receive(&encode::power(on));
                vec![x(vec![0x61, on.into()])]
            }
            [0x80] => {
                w.receive(&encode::emergency_stop());
                vec![x(vec![0x81, 0])]
            }
            [0xE3, 0xF0, h, l] => info(w, be(h & 0x3F, *l)),
            [0xE4, 0x13, h, l, v] => {
                let a = be(h & 0x3F, *l);
                assert_eq!(a >= 128, h & 0xC0 == 0xC0);
                if !self.service {
                    drive(w, a, v & 0x7F, v & 0x80 != 0);
                }
                info(w, a)
            }
            [0xE4, 0x20, h, l, f] => {
                let a = be(h & 0x3F, *l);
                functions(w, a, 0x1F, from_group1(*f));
                info(w, a)
            }
            [0xE4, 0xF8, h, l, f] => {
                let (a, n) = (be(h & 0x3F, *l), f & 0x3F);
                functions(w, a, 1 << n, u32::from(f & 0x40 != 0) << n);
                info(w, a)
            }
            [0x53, h, l, v] => {
                let (a, straight) = (be(*h, *l) + 1, v & 1 == 0);
                if v & 8 == 0 {
                    // UDP may lose the start of a pulse, then there is nothing to end
                    assert!(self.active.take().is_none_or(|on| on == a));
                    return vec![];
                }
                assert_eq!(self.active.replace(a), None, "one output at a time");
                switch(w, a, straight);
                self.turnouts.insert(a, straight);
                vec![]
            }
            [0x43, h, l] => {
                let state = match self.turnouts.get(&(be(*h, *l) + 1)) {
                    None => 0,
                    Some(true) => 1,
                    Some(false) => 2,
                };
                vec![x(vec![0x43, *h, *l, state])]
            }
            [0x23, 0x11, h, l] => {
                self.service = true;
                program(w, be(*h, *l) + 1, None);
                vec![x(vec![0x61, 2])]
            }
            [0x24, 0x12, h, l, v] => {
                self.service = true;
                program(w, be(*h, *l) + 1, Some(*v));
                vec![x(vec![0x61, 2])]
            }
            [0xE6, 0x30, h, l, n, cv, v] => {
                let cv = be(n & 3, *cv) + 1;
                program_main(w, be(h & 0x3F, *l), cv, *v);
                vec![]
            }
            _ => panic!("unknown {b:02X?}"),
        }
    }

    fn sensors(&self, w: &mut World) -> Vec<Vec<u8>> {
        let all = occupied(w);
        if self.loconet {
            let one = |a: u16| z21(0xA0, &super::sensor(a, all.contains(&a)));
            return w.sensors().into_iter().map(one).collect();
        }
        let mut b = vec![0];
        b.extend((0..10).map(|i| bits(&all, i * 8 + 1, 8) as u8));
        vec![z21(0x80, &b)]
    }
}

impl Emulator for Z21 {
    fn hear(&mut self, w: &mut World, data: &[u8]) -> Vec<Vec<u8>> {
        let length = usize::from(u16::from_le_bytes([data[0], data[1]]));
        assert_eq!(length, data.len());
        let d = &data[4..];
        match u16::from_le_bytes([data[2], data[3]]) {
            0x10 => vec![z21(0x10, &[1, 2, 3, 4])],
            0x1A => vec![z21(0x1A, &[1, 2, 0, 0, 0x43, 1, 0, 0])],
            0x50 => {
                self.subscribed = u32::from_le_bytes([d[0], d[1], d[2], d[3]]);
                vec![]
            }
            0x81 if d[0] == 0 && !self.loconet => self.sensors(w),
            0x81 => vec![z21(0x80, &[&[d[0]][..], &[0; 10]].concat())],
            0xA4 if d[0] == 0x80 && self.loconet => self.sensors(w),
            0xA4 => vec![],
            0x40 => {
                assert_eq!(d.iter().fold(0, |a, x| a ^ x), 0);
                self.x(w, &d[..d.len() - 1])
            }
            h => panic!("unknown header {h:X}"),
        }
    }

    fn event(&mut self, w: &mut World, m: &Message) -> Vec<Vec<u8>> {
        assert_eq!(self.subscribed & 0x100_0003, 0x100_0003);
        match *m {
            Message::Sensor { address, occupied } if self.loconet => {
                vec![z21(0xA0, &super::sensor(address, occupied))]
            }
            Message::Sensor { .. } => self.sensors(w),
            Message::Programming { cv, value, status } => {
                let [h, l] = (cv - 1).to_be_bytes();
                vec![z21(
                    0x40,
                    &xor(match status {
                        0 => vec![0x64, 0x14, h, l, value],
                        _ => vec![0x61, 0x13],
                    }),
                )]
            }
            _ => vec![],
        }
    }
}

// ---------------------------------------------------------------- XpressNet

#[derive(Default)]
struct Lenz {
    service: bool,
    result: Option<Vec<u8>>,
}

fn lenz(b: Vec<u8>) -> Vec<u8> {
    [&[0xFF, 0xFE][..], &xor(b)].concat()
}

fn module(all: &BTreeSet<u16>, m: u8, upper: u8) -> Vec<u8> {
    let first = u16::from(m) * 8 + u16::from(upper) * 4 + 1;
    lenz(vec![0x42, m, 0x40 | upper << 4 | bits(all, first, 4) as u8])
}

impl Emulator for Lenz {
    fn hear(&mut self, w: &mut World, data: &[u8]) -> Vec<Vec<u8>> {
        assert_eq!(data[..2], [0xFF, 0xFE]);
        let b = &data[2..];
        assert_eq!(b.iter().fold(0, |a, x| a ^ x), 0);
        assert_eq!(b.len(), usize::from(b[0] & 0x0F) + 2);
        let ok = || vec![lenz(vec![0x01, 0x04])];
        match &b[..b.len() - 1] {
            [0x21, 0x21] => vec![lenz(vec![0x63, 0x21, 0x36, 0])],
            [0x21, 0x24] => vec![lenz(vec![0x62, 0x22, if power(w) { 0 } else { 1 }])],
            [0x21, 0x10] => match self.result.take() {
                Some(r) => vec![r],
                None => vec![lenz(vec![0x61, 0x1F])],
            },
            [0x21, on @ (0x80 | 0x81)] => {
                let on = *on == 0x81;
                self.service = false;
                w.receive(&encode::power(on));
                vec![lenz(vec![0x01, 0x04]), lenz(vec![0x61, on.into()])]
            }
            [0x80] => {
                w.receive(&encode::emergency_stop());
                vec![lenz(vec![0x81, 0])]
            }
            [0x42, m, half] => vec![module(&occupied(w), *m, half & 1)],
            [0x92, h, l] => {
                let a = be(h & 0x3F, *l);
                let forward = loco(w, a).forward;
                drive(w, a, 1, forward);
                ok()
            }
            [0xE3, 0x00, h, l] => {
                let s = loco(w, be(h & 0x3F, *l));
                let direction = if s.forward { 0x80 } else { 0 };
                let f = s.functions;
                let v = s.speed | direction;
                vec![lenz(vec![0xE4, 4, v, group1(f), (f >> 5) as u8])]
            }
            [0xE3, 0x09, h, l] => {
                let f = loco(w, be(h & 0x3F, *l)).functions;
                vec![lenz(vec![0xE3, 0x52, (f >> 13) as u8, (f >> 21) as u8])]
            }
            [0xE4, kind, h, l, v] => {
                let a = be(h & 0x3F, *l);
                assert_eq!(a >= 100, h & 0xC0 == 0xC0);
                match kind {
                    0x13 if self.service => {}
                    0x13 => drive(w, a, v & 0x7F, v & 0x80 != 0),
                    0x20 => functions(w, a, 0x1F, from_group1(*v)),
                    0x21 => functions(w, a, 0x1E0, u32::from(*v) << 5),
                    0x22 => functions(w, a, 0x1E00, u32::from(*v) << 9),
                    0x23 => functions(w, a, 0xFF << 13, u32::from(*v) << 13),
                    0x28 => functions(w, a, 0xFF << 21, u32::from(*v) << 21),
                    _ => panic!("unknown {b:02X?}"),
                }
                ok()
            }
            [0x52, a, v] => {
                if v & 8 != 0 {
                    let address = u16::from(*a) * 4 + u16::from(v >> 1 & 3) + 1;
                    switch(w, address, v & 1 == 0);
                }
                ok()
            }
            [0x22, 0x15, cv] => {
                self.service = true;
                program(w, (*cv).into(), None);
                vec![lenz(vec![0x01, 0x04]), lenz(vec![0x61, 0x02])]
            }
            [0x23, 0x16, cv, v] => {
                self.service = true;
                program(w, (*cv).into(), Some(*v));
                vec![lenz(vec![0x01, 0x04]), lenz(vec![0x61, 0x02])]
            }
            [0xE6, 0x30, h, l, n, cv, v] => {
                let cv = be(n & 3, *cv) + 1;
                program_main(w, be(h & 0x3F, *l), cv, *v);
                ok()
            }
            b => panic!("unknown {b:02X?}"),
        }
    }

    fn event(&mut self, w: &mut World, m: &Message) -> Vec<Vec<u8>> {
        match *m {
            Message::Sensor { address, .. } => {
                let n = address - 1;
                vec![module(&occupied(w), (n / 8) as u8, (n / 4 % 2) as u8)]
            }
            Message::Programming { cv, value, status } => {
                self.result = Some(lenz(match status {
                    0 => vec![0x63, 0x14, cv as u8, value],
                    _ => vec![0x61, 0x13],
                }));
                vec![]
            }
            _ => vec![],
        }
    }
}

// ---------------------------------------------------------------- DCC-EX

#[derive(Default)]
struct DccEx {
    /// The last model time: minute and speed.
    time: Option<(i32, i32)>,
}

fn ex(text: String) -> Vec<u8> {
    format!("<{text}>\r\n").into_bytes()
}

/// The main track is A, the programming track B, as version 5.4 reports them.
fn ex_power(on: bool) -> Vec<Vec<u8>> {
    let texts: &[&str] = match on {
        true => &["p1 A", "p1 B", "p1 MAIN", "p1 PROG", "p1"],
        false => &["p0 A", "p0 B", "p0"],
    };
    texts.iter().map(|t| ex(t.to_string())).collect()
}

/// The bridge of a turntable starts or stops.
fn table_text(b: &[u8]) -> Option<Vec<u8>> {
    let Some(Inner::Table {
        table,
        position,
        moves,
    }) = encode::read_inner(b)
    else {
        return None;
    };
    let moves = u8::from(moves != Moves::Stands);
    Some(ex(format!("I {table} {position} {moves}")))
}

impl Emulator for DccEx {
    fn time(&self) -> Option<(i32, i32)> {
        self.time
    }

    fn hear(&mut self, w: &mut World, data: &[u8]) -> Vec<Vec<u8>> {
        let text = std::str::from_utf8(data).unwrap().trim();
        let text = text.strip_prefix('<').and_then(|t| t.strip_suffix('>'));
        let words: Vec<&str> = text.unwrap().split(' ').collect();
        let n = |i: usize| words[i].parse::<i32>().unwrap();
        let state = |w: &mut World, a: u16| {
            let l = loco(w, a);
            let v = l.speed | if l.forward { 0x80 } else { 0 };
            ex(format!("l {a} 0 {v} {}", l.functions))
        };
        match (words[0], words.len()) {
            ("s", 1) => {
                let name = "iDCC-EX V-5.4.0 / MEGA / STANDARD_MOTOR_SHIELD G-75ab2ab";
                let mut all = vec![ex(name.into())];
                all.extend(ex_power(power(w)));
                all.push(ex("H 1 0".into()));
                all
            }
            ("=", 1) => vec![ex("= A MAIN".into()), ex("= B PROG".into())],
            ("#", 1) => vec![ex("# 50".into())],
            ("Q", 1) => {
                let all = occupied(w);
                let one = |a| ex(format!("{} {a}", if all.contains(&a) { "Q" } else { "q" }));
                w.sensors().into_iter().map(one).collect()
            }
            ("0" | "1", 1) => {
                let (before, on) = (power(w), words[0] == "1");
                w.receive(&encode::power(on));
                // nothing is said when nothing changes
                if before == on {
                    vec![]
                } else {
                    ex_power(on)
                }
            }
            ("!", 1) => {
                w.receive(&encode::emergency_stop());
                vec![]
            }
            ("t", 2) => vec![state(w, n(1) as u16)],
            ("t", 4) => {
                let speed = match n(2) {
                    -1 => 1,
                    0 => 0,
                    v => v as u8 + 1,
                };
                drive(w, n(1) as u16, speed, n(3) == 1);
                vec![state(w, n(1) as u16)]
            }
            ("F", 4) => {
                functions(w, n(1) as u16, 1 << n(2), (n(3) << n(2)) as u32);
                vec![state(w, n(1) as u16)]
            }
            // the turntable has the numbers of the plan
            ("JO", 2) => {
                let table = n(1) as u16;
                let all = w.receive(&encode::inner(Inner::AskTable(table)));
                match all.first().and_then(|b| encode::read_inner(b)) {
                    Some(Inner::Table { position, .. }) => {
                        vec![ex(format!("jO {table} 1 {position} 3 \"\""))]
                    }
                    _ => vec![ex(format!("jO {table} X"))],
                }
            }
            ("I", 4) => {
                let (table, position) = (n(1) as u16, n(2) as u8);
                let all = w.receive(&encode::inner(Inner::Turn { table, position }));
                match all.first().and_then(|b| table_text(b)) {
                    Some(t) => vec![t],
                    None => vec![ex("X".into())],
                }
            }
            ("JC", 3) => {
                self.time = Some((n(1), n(2)));
                vec![ex(format!("jC {} {}", n(1), n(2)))]
            }
            ("a", 4) => {
                switch(w, ((n(1) - 1) * 4 + n(2) + 1) as u16, n(3) == 0);
                vec![]
            }
            ("R", 2) => {
                program(w, n(1) as u16, None);
                vec![]
            }
            ("W", 3) => {
                program(w, n(1) as u16, Some(n(2) as u8));
                vec![]
            }
            ("w", 4) => {
                program_main(w, n(1) as u16, n(2) as u16, n(3) as u8);
                vec![]
            }
            _ => panic!("unknown {words:?}"),
        }
    }

    fn event(&mut self, _w: &mut World, m: &Message) -> Vec<Vec<u8>> {
        match *m {
            Message::Sensor { address, occupied } => {
                vec![ex(format!(
                    "{} {address}",
                    if occupied { "Q" } else { "q" }
                ))]
            }
            Message::Programming { cv, value, status } => {
                let value = if status == 0 { value.into() } else { -1 };
                vec![ex(format!("r {cv} {value}"))]
            }
            Message::Other { ref bytes, .. } => table_text(bytes).into_iter().collect(),
            _ => vec![],
        }
    }
}

// ---------------------------------------------------------------- NCE

/// A unit has only 14 inputs, so sections 15, 16, 31.. have to be connected elsewhere.
pub fn nce_input(section: u16) -> u16 {
    (section - 1) / 14 * 16 + (section - 1) % 14 + 1
}

#[derive(Default)]
struct Nce {
    service: bool,
    writes: bool,
}

impl Emulator for Nce {
    fn hear(&mut self, w: &mut World, b: &[u8]) -> Vec<Vec<u8>> {
        let ok = || vec![vec![b'!']];
        match b {
            [0xAA] => vec![vec![7, 3], vec![1]],
            [0x9B, unit] => {
                let all = occupied(w);
                // a free input is high
                let state = (0..14).filter(|i| {
                    let input = (u16::from(*unit) - 1) * 16 + i + 1;
                    !all.iter().any(|&a| nce_input(a) == input)
                });
                let state = state.fold(0u16, |b, i| b | 1 << i);
                vec![state.to_be_bytes().to_vec()]
            }
            [0x89] | [0x8B] => {
                w.receive(&encode::power(b[0] == 0x89));
                ok()
            }
            [0x9E] | [0x9F] => {
                self.service = b[0] == 0x9E;
                ok()
            }
            [0xA2, h, l, command, v] => {
                let a = be(h & 0x3F, *l);
                match command {
                    3 | 4 => drive(w, a, if *v == 0 { 0 } else { v + 1 }, *command == 4),
                    5 | 6 => drive(w, a, 1, *command == 6),
                    7 => functions(w, a, 0x1F, from_group1(*v)),
                    8 => functions(w, a, 0x1E0, u32::from(*v) << 5),
                    9 => functions(w, a, 0x1E00, u32::from(*v) << 9),
                    0x15 => functions(w, a, 0xFF << 13, u32::from(*v) << 13),
                    0x16 => functions(w, a, 0xFF << 21, u32::from(*v) << 21),
                    _ => panic!("unknown {b:02X?}"),
                }
                ok()
            }
            [0xAD, h, l, command @ (3 | 4), 0] => {
                switch(w, be(*h, *l), *command == 3);
                ok()
            }
            [0xA9, h, l] => {
                assert!(self.service);
                self.writes = false;
                program(w, be(*h, *l), None);
                vec![]
            }
            [0xA8, h, l, v] => {
                assert!(self.service);
                self.writes = true;
                program(w, be(*h, *l), Some(*v));
                vec![]
            }
            [0xAE, h, l, n, cv, v] => {
                program_main(w, be(h & 0x3F, *l), be(*n, *cv), *v);
                ok()
            }
            _ => panic!("unknown {b:02X?}"),
        }
    }

    fn event(&mut self, _w: &mut World, m: &Message) -> Vec<Vec<u8>> {
        match *m {
            Message::Programming { value, status, .. } => {
                let state = if status == 0 { b'!' } else { b'3' };
                vec![match self.writes {
                    true => vec![state],
                    false => vec![value, state],
                }]
            }
            _ => vec![],
        }
    }
}

// ---------------------------------------------------------------- ECoS

#[derive(Default)]
struct Ecos {
    views: BTreeSet<u32>,
    controlled: BTreeSet<u32>,
}

/// Switches in the list of the command station; the others and signals are not there.
const LISTED: std::ops::RangeInclusive<u16> = 200..=210;

impl Ecos {
    fn block(head: &str, lines: Vec<String>, code: &str) -> Vec<u8> {
        let body: String = lines.iter().map(|l| format!("{l}\r\n")).collect();
        format!("<{head}>\r\n{body}<END {code}>\r\n").into_bytes()
    }

    fn inputs(w: &mut World, id: u32) -> String {
        let first = (id as u16 - 100) * 16 + 1;
        format!("{id} state[0x{:x}]", bits(&occupied(w), first, 16))
    }

    fn command(&mut self, w: &mut World, text: &str) -> Vec<Vec<u8>> {
        let (what, rest) = text.split_once('(').unwrap();
        let rest = rest.strip_suffix(')').unwrap();
        let (id, options) = rest.split_once(',').unwrap();
        let (id, options) = (id.parse::<u32>().unwrap(), options.trim());
        let mut lines = vec![];
        let mut code = "0 (OK)";
        let mut events = vec![];
        let address = id.saturating_sub(1000) as u16;
        let number = |name: &str| super::ecos::value(options, name).map(str::to_string);
        match (what, id) {
            ("request", _) => {
                if options.contains("view") {
                    self.views.insert(id);
                }
                if options.contains("control") {
                    self.controlled.insert(id);
                }
            }
            ("release", _) => {
                if options.contains("control") {
                    self.controlled.remove(&id);
                }
            }
            ("get", 1) if options == "info" => {
                lines.push("1 ECoS2".to_string());
                lines.push("1 ApplicationVersion[4.2.13]".to_string());
            }
            ("get", 1) => {
                let state = if power(w) { "GO" } else { "STOP" };
                lines.push(format!("1 status[{state}]"));
            }
            ("set", 1) => {
                w.receive(&encode::power(options == "go"));
                let state = options.to_uppercase();
                let line = vec![format!("1 status[{state}]")];
                events.push(Self::block("EVENT 1", line, "0 (OK)"));
            }
            ("queryObjects", 10) => {
                let plan = crate::plan::Plan::test();
                let one = |a: u16| format!("{} addr[{a}]", 1000 + a);
                lines.extend(plan.locomotives.iter().map(|l| one(l.address)));
                lines.push(one(LONG));
            }
            ("queryObjects", 11) => lines.extend(LISTED.map(|a| match a % 2 {
                0 => format!("{} addrext[{a}g,{a}r]", 20_000 + u32::from(a)),
                _ => format!("{} addrext[{a}r,{a}g]", 20_000 + u32::from(a)),
            })),
            ("queryObjects", 26) => {
                lines.extend((100..103).map(|m| format!("{m} ports[16]")));
            }
            ("get", 100..=102) => lines.push(Self::inputs(w, id)),
            ("get", 20_000..) => {
                let a = (id - 20_000) as u16;
                let closed = w.switches[&a] != w.inverted(a);
                let state = u8::from(closed != a.is_multiple_of(2));
                lines.push(format!("{id} state[{state}]"));
            }
            ("get", _) => {
                let l = loco(w, address);
                lines.push(match options {
                    "speed" => format!("{id} speed[{}]", l.speed.saturating_sub(1)),
                    "dir" => format!("{id} dir[{}]", u8::from(!l.forward)),
                    _ => {
                        let n: u16 = number("func").unwrap().parse().unwrap();
                        format!("{id} func[{n},{}]", l.functions >> n & 1)
                    }
                });
            }
            ("set", 11) => {
                let s = number("switch").unwrap();
                let a: u16 = s[3..s.len() - 1].parse().unwrap();
                assert!(!LISTED.contains(&a));
                switch(w, a, s.ends_with('g'));
            }
            ("set", 5) => {
                let cv = number("cv").unwrap();
                let mut words = cv.split(',').map(|c| c.parse::<u16>().unwrap());
                let cv = words.next().unwrap();
                program(w, cv, words.next().map(|v| v as u8));
            }
            ("set", 7) => {
                let cv = number("cv").unwrap();
                let (cv, v) = cv.split_once(',').unwrap();
                let a = number("addr").unwrap().parse().unwrap();
                program_main(w, a, cv.parse().unwrap(), v.parse().unwrap());
            }
            ("set", _) if !self.controlled.contains(&id) => code = "25 (NERROR_NOCONTROL)",
            ("set", 20_000..) => {
                let a = (id - 20_000) as u16;
                let first = number("state").unwrap() == "0";
                switch(w, a, first == a.is_multiple_of(2));
            }
            ("set", _) => {
                let l = loco(w, address);
                if options == "stop" {
                    drive(w, address, 1, l.forward);
                } else if let Some(f) = number("func") {
                    let (n, on) = f.split_once(',').unwrap();
                    let n: u16 = n.parse().unwrap();
                    functions(w, address, 1 << n, u32::from(on == "1") << n);
                } else {
                    let speed: u8 = number("speed").unwrap().parse().unwrap();
                    let forward = number("dir").unwrap() == "0";
                    drive(w, address, if speed == 0 { 0 } else { speed + 1 }, forward);
                }
            }
            _ => panic!("unknown {text}"),
        }
        let mut all = vec![Self::block(&format!("REPLY {text}"), lines, code)];
        all.extend(events);
        all
    }
}

impl Emulator for Ecos {
    fn hear(&mut self, w: &mut World, data: &[u8]) -> Vec<Vec<u8>> {
        let text = std::str::from_utf8(data).unwrap();
        self.command(w, text.strip_suffix('\n').unwrap())
    }

    fn event(&mut self, w: &mut World, m: &Message) -> Vec<Vec<u8>> {
        match *m {
            Message::Sensor { address, .. } => {
                let id = 100 + u32::from(address - 1) / 16;
                if !self.views.contains(&id) {
                    return vec![];
                }
                let line = Self::inputs(w, id);
                vec![Self::block(&format!("EVENT {id}"), vec![line], "0 (OK)")]
            }
            Message::Programming { cv, value, status } => {
                let line = match status {
                    0 => format!("5 cv[{cv},{value},ok]"),
                    _ => format!("5 cv[{cv},error]"),
                };
                vec![Self::block("EVENT 5", vec![line], "0 (OK)")]
            }
            _ => vec![],
        }
    }
}

// ---------------------------------------------------------------- Märklin

#[derive(Default)]
struct Marklin {
    writes: bool,
}

fn can(command: u8, data: &[u8]) -> Vec<u8> {
    let mut b = vec![0, command << 1 | 1, 0x47, 0x11, data.len() as u8];
    b.extend(data);
    b.resize(13, 0);
    b
}

fn contact(address: u16, occupied: bool) -> Vec<u8> {
    let [h, l] = address.to_be_bytes();
    can(
        0x11,
        &[0, 0, h, l, (!occupied).into(), occupied.into(), 0, 5],
    )
}

impl Emulator for Marklin {
    fn hear(&mut self, w: &mut World, b: &[u8]) -> Vec<Vec<u8>> {
        assert_eq!((b.len(), b[0], b[1] & 1), (13, 0, 0));
        let (command, length) = (b[1] >> 1, usize::from(b[4]));
        let d = &b[5..5 + length];
        assert!(b[5 + length..].iter().all(|x| *x == 0));
        // a locomotive of the plan: DCC from C000, mfx from 4000, Motorola from 0
        let a = d.get(..4).map_or(0, |d| match be(d[2], d[3]) {
            n @ 0xC000.. => n - 0xC000,
            n @ 0x4000..=0x7FFF => n - 0x4000 + 11_000,
            n => n + 10_000,
        });
        let same = || vec![can(command, d)];
        match (command, length) {
            (0x20, 8) => {
                assert_eq!(d, b"loks\0\0\0\0");
                let text = "[lokomotive]\nlokomotive\n.uid=0xc003\n.name=V 200\n.typ=dcc\n\
                     lokomotive\n.uid=0x18\n.name=BR 24 \"alt\"\n.typ=mm2_prg\n\
                     lokomotive\n.uid=0x4005\n.name=Ae 6/6 Zürich\n.typ=mfx\n";
                let mut file = (text.len() as u32).to_be_bytes().to_vec();
                file.extend(miniz_oxide::deflate::compress_to_vec_zlib(
                    text.as_bytes(),
                    6,
                ));
                let head = [&(file.len() as u32).to_be_bytes()[..], &[0, 0]].concat();
                let mut all = same();
                all.push(can(0x21, &head));
                for part in file.chunks(8) {
                    let mut part = part.to_vec();
                    part.resize(8, 0);
                    all.push(can(0x21, &part));
                }
                all
            }
            (0x18, 0) => vec![can(0x18, &[0x47, 0x43, 1, 2, 4, 3, 0xFF, 0xFF])],
            (0x00, 5) => {
                match d[4] {
                    n @ (0 | 1) => drop(w.receive(&encode::power(n == 1))),
                    2 => drop(w.receive(&encode::emergency_stop())),
                    3 => {
                        let forward = loco(w, a).forward;
                        drive(w, a, 1, forward);
                    }
                    _ => panic!("unknown {b:02X?}"),
                }
                same()
            }
            (0x04, 4) => {
                let v = u16::from(loco(w, a).speed.saturating_sub(1)) * 1000 / 126;
                vec![can(4, &[d, &v.to_be_bytes()].concat())]
            }
            (0x04, 6) => {
                let v = (u32::from(be(d[4], d[5])) * 126).div_ceil(1000);
                let forward = loco(w, a).forward;
                drive(w, a, if v == 0 { 0 } else { v as u8 + 1 }, forward);
                same()
            }
            (0x05, 4) => {
                let direction = if loco(w, a).forward { 1 } else { 2 };
                vec![can(5, &[d, &[direction]].concat())]
            }
            (0x05, 5) => {
                let forward = d[4] == 1;
                if loco(w, a).forward != forward {
                    drive(w, a, 0, forward);
                }
                same()
            }
            (0x06, 5) => {
                let on = loco(w, a).functions >> d[4] & 1;
                vec![can(6, &[d, &[on as u8]].concat())]
            }
            (0x06, 6) => {
                functions(w, a, 1 << d[4], u32::from(d[5]) << d[4]);
                same()
            }
            (0x0B, 6) => {
                assert!(matches!(d[2] & 0xF8, 0x30 | 0x38));
                if d[5] != 0 {
                    switch(w, be(d[2] & 7, d[3]) + 1, d[4] == 1);
                }
                same()
            }
            (0x11, 4) => {
                let a = be(d[2], d[3]);
                vec![contact(a, occupied(w).contains(&a))]
            }
            (0x07, 7) => {
                self.writes = false;
                program(w, be(d[4], d[5]), None);
                vec![]
            }
            (0x08, 8) => {
                if d[7] == 0x80 {
                    program_main(w, a, be(d[4], d[5]), d[6]);
                    return vec![can(8, &[&d[..7], &[0x80]].concat())];
                }
                assert_eq!(d[7], 0);
                self.writes = true;
                program(w, be(d[4], d[5]), Some(d[6]));
                vec![]
            }
            _ => panic!("unknown {b:02X?}"),
        }
    }

    fn event(&mut self, _w: &mut World, m: &Message) -> Vec<Vec<u8>> {
        match *m {
            Message::Sensor { address, occupied } => vec![contact(address, occupied)],
            Message::Programming { cv, value, status } => {
                let [h, l] = cv.to_be_bytes();
                let id = [0, 0, 0xC0, 0, h, l];
                vec![match status {
                    n if self.writes => {
                        let done = if n == 0 { 0xC0 } else { 0 };
                        can(8, &[&id[..], &[value, done]].concat())
                    }
                    0 => can(7, &[&id[..], &[value]].concat()),
                    _ => can(7, &id),
                }]
            }
            _ => vec![],
        }
    }
}
