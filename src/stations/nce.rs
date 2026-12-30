//! NCE Power Pro, Power Cab and the USB interface: binary commands, each with an answer.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use super::{LocoState, Outbox, Packet, Programmed, Report, Request, Station, ANSWER};
use crate::loconet::HIGHER;

const OK: u8 = b'!';
/// Pause between two questions on the state of the inputs.
const NEXT_INPUTS: Duration = Duration::from_millis(100);
const ASK: Duration = Duration::from_secs(3);
/// Reading of a CV in the direct mode takes several seconds.
const PROGRAMMING: Duration = Duration::from_secs(15);
const END_OF_PROGRAMMING: Duration = Duration::from_secs(3);

/// Meaning of `Packet::tag`: kind in the upper half, a number in the lower one.
const COMMAND: u32 = 0;
const VERSION: u32 = 0x1_0000;
const INPUTS: u32 = 0x2_0000;
const READ: u32 = 0x3_0000;
const WRITE: u32 = 0x4_0000;
const POWER_ON: u32 = 0x5_0000;
const POWER_OFF: u32 = 0x6_0000;

#[derive(Default)]
pub struct Nce {
    outbox: Outbox,
    rest: Vec<u8>,
    named: bool,
    asked: Option<Instant>,
    /// Input units used in the plan and the one to ask next.
    units: Vec<u8>,
    next_unit: usize,
    programming: Option<Instant>,
    /// Answers to urgent commands that nobody waits for, and whether the answer to
    /// an older question comes before them.
    unattended: usize,
    older_first: bool,
    /// Locomotives driven by us, to stop them at once.
    driven: BTreeMap<u16, bool>,
}

fn address(loco: u16) -> [u8; 2] {
    let a = if loco >= 128 { loco | 0xC000 } else { loco };
    a.to_be_bytes()
}

/// How many bytes the answer has.
fn answer_length(tag: u32) -> usize {
    match tag & 0xFFFF_0000 {
        VERSION => 3,
        INPUTS | READ => 2,
        _ => 1,
    }
}

impl Nce {
    fn loco_command(loco: u16, command: u8, data: u8) -> Vec<u8> {
        let a = address(loco);
        vec![0xA2, a[0], a[1], command, data]
    }

    fn answer(&mut self, now: Instant, p: Packet, b: &[u8], out: &mut Vec<Report>) {
        let number = p.tag as u16;
        match p.tag & 0xFFFF_0000 {
            VERSION if !self.named => {
                self.named = true;
                out.push(Report::Name(format!("NCE {}.{}.{}", b[0], b[1], b[2])));
            }
            INPUTS => {
                let bits = u16::from_be_bytes([b[0], b[1]]);
                // an occupied section pulls its input down
                out.extend((0..14).map(|i| Report::Sensor {
                    address: (number - 1) * 16 + i + 1,
                    occupied: bits >> i & 1 == 0,
                }));
            }
            READ | WRITE => {
                self.programming = Some(now);
                let status = b[b.len() - 1];
                let result = match status {
                    OK if b.len() == 2 => Programmed::Done(b[0]),
                    OK => Programmed::Done(p.bytes[3]),
                    b'0' => Programmed::Unsupported,
                    _ => Programmed::Silence,
                };
                out.push(Report::Cv { cv: number, result });
            }
            POWER_ON if b[0] == OK => out.push(Report::Power(true)),
            POWER_OFF if b[0] == OK => out.push(Report::Power(false)),
            _ => {}
        }
    }
}

impl Station for Nce {
    fn outbox(&mut self) -> &mut Outbox {
        &mut self.outbox
    }

    fn start(&mut self, now: Instant) {
        self.rest.clear();
        self.unattended = 0;
        self.named = false;
        self.programming = None;
        self.asked = Some(now);
        self.outbox.push(vec![0xAA], Some(ANSWER), VERSION);
    }

    fn poll(&mut self, now: Instant) {
        if !self.outbox.idle() {
            return;
        }
        let passed = |t: Option<Instant>, d| t.is_none_or(|t| now.duration_since(t) > d);
        if self.programming.is_some() {
            if passed(self.programming, END_OF_PROGRAMMING) {
                self.programming = None;
                self.outbox.push(vec![0x9F], Some(ANSWER), COMMAND);
            }
        } else if self.named && !self.units.is_empty() {
            if passed(self.asked, NEXT_INPUTS) {
                self.asked = Some(now);
                self.next_unit = (self.next_unit + 1) % self.units.len();
                let unit = self.units[self.next_unit];
                let tag = INPUTS | u32::from(unit);
                self.outbox.push(vec![0x9B, unit], Some(ANSWER), tag);
            }
        } else if passed(self.asked, ASK) {
            self.asked = Some(now);
            self.outbox.push(vec![0xAA], Some(ANSWER), VERSION);
        }
    }

    fn request(&mut self, now: Instant, r: Request, out: &mut Vec<Report>) {
        let mut push = |b: Vec<u8>, tag| self.outbox.push(b, Some(ANSWER), tag);
        match r {
            Request::Inner(_) => {}
            Request::Power(true) => push(vec![0x89], POWER_ON),
            Request::Power(false) => push(vec![0x8B], POWER_OFF),
            Request::EmergencyStop => {
                // there is no command to stop all trains, only to cut the power
                self.unattended += 1 + self.driven.len();
                self.older_first = self.outbox.asked().is_some();
                self.outbox.urgent(vec![0x8B]);
                for (&loco, &forward) in &self.driven {
                    let stop = if forward { 0x06 } else { 0x05 };
                    self.outbox.urgent(Self::loco_command(loco, stop, 0));
                }
                out.push(Report::Power(false));
            }
            Request::Drive {
                loco,
                speed,
                forward,
            } => {
                let b = match (speed, forward) {
                    (1, true) => Self::loco_command(loco, 0x06, 0),
                    (1, false) => Self::loco_command(loco, 0x05, 0),
                    (n, _) => {
                        let command = if forward { 0x04 } else { 0x03 };
                        Self::loco_command(loco, command, n.saturating_sub(1))
                    }
                };
                push(b, COMMAND);
                self.driven.insert(loco, forward);
            }
            Request::Functions { loco, on, changed } => {
                if changed & 0x1F != 0 || changed == 0 {
                    let group = super::xpressnet::group1(on);
                    push(Self::loco_command(loco, 0x07, group), COMMAND);
                }
                if changed & 0x1E0 != 0 {
                    let group = (on >> 5) as u8 & 0x0F;
                    push(Self::loco_command(loco, 0x08, group), COMMAND);
                }
                for (mask, command) in HIGHER.into_iter().zip([0x09, 0x15, 0x16]) {
                    if changed & mask != 0 {
                        let group = ((on & mask) >> mask.trailing_zeros()) as u8;
                        push(Self::loco_command(loco, command, group), COMMAND);
                    }
                }
            }
            Request::Switch {
                address,
                straight,
                active,
            } => {
                if active {
                    let [high, low] = address.to_be_bytes();
                    let command = if straight { 0x03 } else { 0x04 };
                    push(vec![0xAD, high, low, command, 0], COMMAND);
                }
            }
            // the command station does not tell who drives what
            Request::Acquire(loco) => out.push(Report::Loco(LocoState {
                loco,
                speed: Some(0),
                ..LocoState::default()
            })),
            Request::Release(loco) => drop(self.driven.remove(&loco)),
            Request::ReadCv(cv) | Request::WriteCv(cv, _) => {
                if self.programming.replace(now).is_none() {
                    push(vec![0x9E], COMMAND);
                }
                let [high, low] = cv.to_be_bytes();
                let (b, tag) = match r {
                    Request::WriteCv(_, value) => (vec![0xA8, high, low, value], WRITE),
                    _ => (vec![0xA9, high, low], READ),
                };
                self.outbox.push(b, Some(PROGRAMMING), tag | u32::from(cv));
            }
            Request::WriteMain { loco, cv, value } => {
                let (a, [high, low]) = (address(loco), cv.to_be_bytes());
                push(vec![0xAE, a[0], a[1], high, low, value], COMMAND);
            }
            Request::QuerySensors => self.asked = None,
            // it can not be asked for
            Request::QueryPower => {}
        }
    }

    fn receive(&mut self, now: Instant, data: &[u8], out: &mut Vec<Report>) -> bool {
        self.rest.extend(data);
        let mut heard = false;
        loop {
            if self.unattended > 0 && !self.older_first && !self.rest.is_empty() {
                self.unattended -= 1;
                self.rest.remove(0);
                continue;
            }
            let Some(tag) = self.outbox.asked().map(|p| p.tag) else {
                self.rest.clear();
                return heard;
            };
            let n = answer_length(tag);
            if self.rest.len() < n {
                return heard;
            }
            let b: Vec<u8> = self.rest.drain(..n).collect();
            self.older_first = false;
            if let Some(p) = self.outbox.answered() {
                heard = true;
                self.answer(now, p, &b, out);
            }
        }
    }

    fn lost(&mut self, p: &Packet, out: &mut Vec<Report>) {
        // what has come so far belongs to the lost answer
        self.rest.clear();
        self.older_first = false;
        self.unattended = 0;
        if matches!(p.tag & 0xFFFF_0000, READ | WRITE) {
            out.push(Report::Cv {
                cv: p.tag as u16,
                result: Programmed::Silence,
            });
        }
    }

    fn sensors(&mut self, used: &[u16]) {
        let mut units: Vec<u8> = used
            .iter()
            .filter(|s| (1..=63 * 16).contains(*s))
            .map(|s| ((s - 1) / 16 + 1) as u8)
            .collect();
        units.sort_unstable();
        units.dedup();
        self.units = units;
        self.next_unit = 0;
    }
}
