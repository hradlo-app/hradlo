//! Märklin Central Station 2 and 3: frames of the CAN bus in UDP packets of 13 bytes.
//! Written according to the CS2 CAN protocol 2.0, which JMRI follows only partly.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use super::{LocoState, Outbox, Packet, Programmed, Report, Request, Station, ANSWER};
use crate::loconet::LAST_FUNCTION;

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

/// Program on the main track.
const ON_MAIN: u8 = 0x80;

const DCC_LOCO: u32 = 0xC000;
const DCC_ACCESSORY: u32 = 0x3800;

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

    fn message(&mut self, b: &[u8], out: &mut Vec<Report>) {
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
            let loco = id.checked_sub(DCC_LOCO).filter(|l| *l <= 0x3FFF)?;
            Some(LocoState {
                loco: loco as u16,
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
                if let Some(n) = id(d).checked_sub(DCC_ACCESSORY).filter(|n| *n < 2048) {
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
    }

    fn request(&mut self, _now: Instant, r: Request, _out: &mut Vec<Report>) {
        let loco_id = |loco: u16| DCC_LOCO + u32::from(loco);
        match r {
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
                let id = DCC_ACCESSORY + u32::from(address - 1);
                let data = [u8::from(straight), u8::from(active)];
                self.push(ACCESSORY, &about(id, &data));
            }
            Request::Acquire(loco) => {
                self.push(DIRECTION, &about(loco_id(loco), &[]));
                for f in 0..=8 {
                    self.push(FUNCTION, &about(loco_id(loco), &[f]));
                }
                // most locomotives do not have them all, so nothing waits for these answers
                for f in 9..=LAST_FUNCTION {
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

    fn receive(&mut self, _now: Instant, data: &[u8], out: &mut Vec<Report>) -> bool {
        for b in data.chunks_exact(FRAME) {
            self.message(b, out);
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
}
