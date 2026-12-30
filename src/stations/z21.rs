//! The LAN protocol of the Z21, which many other command stations offer as well.
//! It carries messages of XpressNet with several additions of its own.
//! Written according to the Z21 LAN Protocol Specification 1.13 and JMRI.

use std::collections::{BTreeSet, VecDeque};
use std::time::{Duration, Instant};

use super::xpressnet::{address, drive, from_group1, group1, with_xor, write_main};
use super::{LocoState, Outbox, Programmed, Report, Request, Station};
use crate::loconet::{self, Message, F0_F4, F13_F20, F21_F28, F5_F8, F9_F12, LAST_FUNCTION};

/// The Z21 forgets clients that are silent for a minute.
const ASK: Duration = Duration::from_secs(3);
const END_OF_PROGRAMMING: Duration = Duration::from_secs(3);
/// Driving and switches, R-Bus, state of the system, all locomotives, LocoNet.
const SUBSCRIBE: u32 = 0x1 | 0x2 | 0x100 | 0x1_0000 | 0x100_0000;
/// The command station may switch only one output at a time and we do the timing.
const PULSE: Duration = Duration::from_millis(100);
const PAUSE: Duration = Duration::from_millis(50);
const X_BUS: u16 = 0x40;
const LONG_FROM: u16 = 128;

#[derive(Default)]
pub struct Z21 {
    outbox: Outbox,
    asked: Option<Instant>,
    asked_rarely: Option<Instant>,
    /// Occupied inputs. The same number may come from both; occupied wins.
    r_bus: BTreeSet<u16>,
    loconet: BTreeSet<u16>,
    /// Switches to be set, the one being set and when its phase ends.
    pulses: VecDeque<(u16, bool)>,
    pulse: Option<(u16, bool)>,
    pulse_ends: Option<Instant>,
    /// CV being programmed and since when.
    task: Option<(u16, Instant)>,
    service: Option<Instant>,
    /// Power was off before programming.
    dark: bool,
}

fn packet(header: u16, data: &[u8]) -> Vec<u8> {
    let mut b = ((data.len() + 4) as u16).to_le_bytes().to_vec();
    b.extend(header.to_le_bytes());
    b.extend(data);
    b
}

fn x_bus(b: Vec<u8>) -> Vec<u8> {
    packet(X_BUS, &with_xor(b))
}

impl Z21 {
    fn send(&mut self, b: Vec<u8>) {
        self.outbox.send(x_bus(b));
    }

    fn ask_sensors(&mut self) {
        for group in [0, 1] {
            self.outbox.send(packet(0x81, &[group]));
        }
        // LocoNet detectors: all of Digitrax and those of Uhlenbrock in the usual setting
        self.outbox.send(packet(0xA4, &[0x80, 0, 0]));
        self.outbox.send(packet(0xA4, &[0x81, 0xF8, 0x03]));
    }

    fn output(&mut self, (address, straight): (u16, bool), active: bool) {
        let [high, low] = (address - 1).to_be_bytes();
        let b = 0x80 | if active { 8 } else { 0 } | if straight { 0 } else { 1 };
        self.send(vec![0x53, high, low, b]);
    }

    fn switch_pulses(&mut self, now: Instant) {
        if self.pulse_ends.is_some_and(|t| now < t) {
            return;
        }
        if let Some(pulse) = self.pulse.take() {
            self.output(pulse, false);
            self.pulse_ends = Some(now + PAUSE);
            // the answer confirms the position even if the broadcast gets lost
            let [high, low] = (pulse.0 - 1).to_be_bytes();
            self.send(vec![0x43, high, low]);
        } else if let Some(next) = self.pulses.pop_front() {
            self.output(next, true);
            self.pulse = Some(next);
            self.pulse_ends = Some(now + PULSE);
        }
    }

    fn sensor(&mut self, address: u16, out: &mut Vec<Report>) {
        let occupied = self.r_bus.contains(&address) || self.loconet.contains(&address);
        out.push(Report::Sensor { address, occupied });
    }

    fn loconet_sensor(&mut self, address: u16, occupied: bool, out: &mut Vec<Report>) {
        match occupied {
            true => self.loconet.insert(address),
            false => self.loconet.remove(&address),
        };
        self.sensor(address, out);
    }

    fn power(&mut self, on: bool, out: &mut Vec<Report>) {
        if self.task.is_none() && self.service.is_none() {
            self.dark = !on;
        }
        out.push(Report::Power(on));
    }

    fn finish(&mut self, now: Instant, result: Programmed, out: &mut Vec<Report>) {
        if let Some((cv, _)) = self.task.take() {
            self.service = Some(now);
            out.push(Report::Cv { cv, result });
        }
    }

    fn message(&mut self, now: Instant, header: u16, d: &[u8], out: &mut Vec<Report>) {
        match header {
            X_BUS if d.len() > 1 && d.iter().fold(0, |a, x| a ^ x) == 0 => {
                self.x_message(now, &d[..d.len() - 1], out)
            }
            // name of the hardware
            0x1A if d.len() >= 8 => {
                let kind = u32::from_le_bytes([d[0], d[1], d[2], d[3]]);
                let name = match kind {
                    0x200 | 0x201 => "Z21",
                    0x202 => "SmartRail",
                    0x203 | 0x204 => "z21 start",
                    0x211 => "Z21 XL",
                    _ => "Z21",
                };
                // the version is coded as decimal digits
                out.push(Report::Name(format!("{name} {:X}.{:02X}", d[5], d[4])));
            }
            // state of the system: currents, temperature, voltages, central state
            0x84 if d.len() >= 13 => self.power(d[12] & 0x02 == 0, out),
            0x80 if d.len() == 11 => {
                for (i, byte) in d[1..].iter().enumerate() {
                    for bit in 0..8 {
                        let address = u16::from(d[0]) * 80 + i as u16 * 8 + bit + 1;
                        match byte >> bit & 1 != 0 {
                            true => self.r_bus.insert(address),
                            false => self.r_bus.remove(&address),
                        };
                        self.sensor(address, out);
                    }
                }
            }
            // messages of LocoNet: received, sent, from another client
            0xA0..=0xA2 => {
                if let Ok(Message::Sensor { address, occupied }) = loconet::decode(d) {
                    self.loconet_sensor(address, occupied, out);
                }
            }
            _ => {}
        }
    }

    fn x_message(&mut self, now: Instant, b: &[u8], out: &mut Vec<Report>) {
        match (b[0], b.get(1).copied().unwrap_or(0)) {
            // also after a short circuit
            (0x61, 0x00 | 0x08) => self.power(false, out),
            (0x61, 0x01) => self.power(true, out),
            (0x61, 0x12) => self.finish(now, Programmed::NoDecoder, out),
            (0x61, 0x13) => self.finish(now, Programmed::Silence, out),
            (0x61, 0x82) => self.finish(now, Programmed::Unsupported, out),
            (0x81, 0x00) => out.push(Report::EmergencyStop),
            (0x62, 0x22) if b.len() == 3 => self.power(b[2] & 0x02 == 0, out),
            (0x64, 0x14) if b.len() == 5 => {
                let cv = u16::from_be_bytes([b[2], b[3]]) + 1;
                if self.task.is_some_and(|t| t.0 == cv) {
                    self.finish(now, Programmed::Done(b[4]), out);
                }
            }
            (0x43, _) if b.len() == 4 => {
                let address = u16::from_be_bytes([b[1], b[2]]) + 1;
                match b[3] & 3 {
                    1 => out.push(Report::Switch {
                        address,
                        straight: true,
                    }),
                    2 => out.push(Report::Switch {
                        address,
                        straight: false,
                    }),
                    _ => {}
                }
            }
            (0xEF, _) if b.len() >= 7 => {
                let steps = match b[3] & 7 {
                    4 => b[4] & 0x7F,
                    // fewer steps of speed: only whether it stands matters here
                    _ => (b[4] & 0x0F) * 8,
                };
                let mut on = from_group1(b[5]) | u32::from(b[6]) << 5;
                let mut known = F0_F4 | F5_F8 | F9_F12;
                if let [f13, f21, ..] = b[7..] {
                    on |= u32::from(f13) << 13 | u32::from(f21) << 21;
                    known |= F13_F20 | F21_F28;
                }
                out.push(Report::Loco(LocoState {
                    loco: u16::from_be_bytes([b[1] & 0x3F, b[2]]),
                    speed: Some(steps),
                    forward: Some(b[4] & 0x80 != 0),
                    functions: Some((known, on)),
                    foreign: Some(b[3] & 8 != 0),
                }));
            }
            _ => {}
        }
    }
}

impl Station for Z21 {
    fn outbox(&mut self) -> &mut Outbox {
        &mut self.outbox
    }

    fn start(&mut self, now: Instant) {
        self.r_bus.clear();
        self.loconet.clear();
        self.pulses.clear();
        self.pulse_ends = None;
        self.task = None;
        self.service = None;
        self.asked = Some(now);
        self.asked_rarely = Some(now);
        self.outbox.send(packet(0x10, &[]));
        self.outbox.send(packet(0x1A, &[]));
        self.outbox.send(packet(0x50, &SUBSCRIBE.to_le_bytes()));
        self.send(vec![0x21, 0x24]);
        self.ask_sensors();
        // the connection was lost before the end of a pulse
        if let Some(pulse) = self.pulse.take() {
            self.output(pulse, false);
        }
    }

    fn poll(&mut self, now: Instant) {
        self.switch_pulses(now);
        let passed = |t: Option<Instant>, d| t.is_none_or(|t| now.duration_since(t) > d);
        if passed(self.asked, ASK) {
            self.asked = Some(now);
            // UDP does not say that the other side has gone, only silence does
            self.send(vec![0x21, 0x24]);
            // it may have been restarted meanwhile and would not report anything
            self.outbox.send(packet(0x50, &SUBSCRIBE.to_le_bytes()));
        }
        if passed(self.asked_rarely, Duration::from_secs(15)) {
            // a lost packet must not leave a section free for ever
            self.asked_rarely = Some(now);
            self.ask_sensors();
        }
        if self.task.is_none() && self.service.is_some() && passed(self.service, END_OF_PROGRAMMING)
        {
            self.service = None;
            self.send(vec![0x21, if self.dark { 0x80 } else { 0x81 }]);
        }
    }

    fn request(&mut self, now: Instant, r: Request, _out: &mut Vec<Report>) {
        match r {
            Request::Inner(_) => {}
            Request::Power(on) => self.send(vec![0x21, if on { 0x81 } else { 0x80 }]),
            Request::EmergencyStop => self.outbox.urgent(x_bus(vec![0x80])),
            Request::Drive {
                loco,
                speed,
                forward,
            } => self.send(drive(address(loco, LONG_FROM), speed, forward)),
            Request::Functions { loco, on, changed } => {
                let a = address(loco, LONG_FROM);
                if changed == 0 {
                    self.send(vec![0xE4, 0x20, a[0], a[1], group1(on)]);
                }
                for f in (0..=LAST_FUNCTION).filter(|f| changed >> f & 1 != 0) {
                    let state = if on >> f & 1 != 0 { 0x40 } else { 0 };
                    self.send(vec![0xE4, 0xF8, a[0], a[1], state | f]);
                }
            }
            Request::Switch {
                address,
                straight,
                active,
            } => {
                if active {
                    self.pulses.push_back((address, straight));
                    self.switch_pulses(now);
                }
            }
            Request::Acquire(loco) => {
                let a = address(loco, LONG_FROM);
                self.send(vec![0xE3, 0xF0, a[0], a[1]]);
            }
            Request::Release(_) => {}
            Request::ReadCv(cv) | Request::WriteCv(cv, _) => {
                let [high, low] = (cv - 1).to_be_bytes();
                self.send(match r {
                    Request::WriteCv(_, value) => vec![0x24, 0x12, high, low, value],
                    _ => vec![0x23, 0x11, high, low],
                });
                self.task = Some((cv, now));
            }
            Request::WriteMain { loco, cv, value } => {
                self.send(write_main(address(loco, LONG_FROM), cv, value));
            }
            Request::QuerySensors => {
                self.ask_sensors();
            }
            Request::QueryPower => self.send(vec![0x21, 0x24]),
        }
    }

    fn receive(&mut self, now: Instant, data: &[u8], out: &mut Vec<Report>) -> bool {
        // one datagram may carry several messages
        let mut rest = data;
        let mut heard = false;
        while rest.len() >= 4 {
            let length = usize::from(u16::from_le_bytes([rest[0], rest[1]]));
            if length < 4 || length > rest.len() {
                break;
            }
            heard = true;
            let header = u16::from_le_bytes([rest[2], rest[3]]);
            self.message(now, header, &rest[4..length], out);
            rest = &rest[length..];
        }
        heard
    }

    fn confirms_switches(&self) -> bool {
        true
    }
}
