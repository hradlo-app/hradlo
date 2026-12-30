//! XpressNet over the interfaces of Lenz: 23151 (LAN and USB), LI-USB, LI101F.
//! The Z21 uses the same messages, packed differently.

use crate::tr;
use std::time::{Duration, Instant};

use super::{LocoState, Outbox, Packet, Programmed, Report, Request, Station, ANSWER};
use crate::loconet::{F13_F20, F21_F28, HIGHER};

/// Leaves programming when nothing has been asked for this long.
const END_OF_PROGRAMMING: Duration = Duration::from_secs(3);
const ASK: Duration = Duration::from_secs(3);
const RESULT: Duration = Duration::from_millis(300);

/// Meaning of `Packet::tag`.
const LOCO: u32 = 0x1_0000;
const PROGRAM: u32 = 0x2_0000;
/// Together with `LOCO`: question about F13-F28.
const HIGH: u32 = 0x4_0000;

pub struct XpressNet {
    outbox: Outbox,
    /// The interface marks messages with FF FE and FF FD.
    marked: bool,
    rest: Vec<u8>,
    asked: Option<Instant>,
    /// Feedback modules used in the plan.
    modules: Vec<u8>,
    task: Option<Task>,
    /// Last use of the programming track; the station stays in that mode.
    service: Option<Instant>,
    /// Locomotive whose F13-F28 the station has been asked for. An answer that comes after
    /// they were changed is not valid any more.
    high_asked: Option<u16>,
    /// Power before programming.
    power: Option<bool>,
}

struct Task {
    cv: u16,
    write: Option<u8>,
    ask_at: Instant,
}

/// Address of a locomotive; long ones are marked. Lenz starts them at 100.
pub(super) fn address(loco: u16, long_from: u16) -> [u8; 2] {
    let a = if loco >= long_from {
        loco | 0xC000
    } else {
        loco
    };
    a.to_be_bytes()
}

/// Bits of functions as in XpressNet: F0 is bit 4, F1-F4 bits 0-3.
pub(super) fn group1(on: u32) -> u8 {
    (on as u8 & 1) << 4 | (on >> 1) as u8 & 0x0F
}

pub(super) fn from_group1(b: u8) -> u32 {
    u32::from(b >> 4 & 1 | (b & 0x0F) << 1)
}

pub(super) fn drive(loco: [u8; 2], speed: u8, forward: bool) -> Vec<u8> {
    let direction = if forward { 0x80 } else { 0 };
    vec![0xE4, 0x13, loco[0], loco[1], speed & 0x7F | direction]
}

/// Programming on the main track.
pub(super) fn write_main(loco: [u8; 2], cv: u16, value: u8) -> Vec<u8> {
    let n = cv - 1;
    let high = 0xEC | (n >> 8) as u8 & 3;
    vec![0xE6, 0x30, loco[0], loco[1], high, n as u8, value]
}

pub(super) fn with_xor(mut b: Vec<u8>) -> Vec<u8> {
    b.push(b.iter().fold(0, |a, x| a ^ x));
    b
}

impl XpressNet {
    pub fn new(marked: bool) -> XpressNet {
        XpressNet {
            outbox: Outbox::default(),
            marked,
            rest: vec![],
            asked: None,
            modules: vec![],
            task: None,
            service: None,
            high_asked: None,
            power: None,
        }
    }

    fn pack(&self, b: Vec<u8>) -> Vec<u8> {
        let b = with_xor(b);
        match self.marked {
            true => [&[0xFF, 0xFE][..], &b].concat(),
            false => b,
        }
    }

    fn push(&mut self, b: Vec<u8>, tag: u32) {
        let b = self.pack(b);
        self.outbox.push(b, Some(ANSWER), tag);
    }

    fn take(&mut self) -> Option<Vec<u8>> {
        loop {
            if self.marked {
                let mark = |w: &[u8]| w[0] == 0xFF && matches!(w[1], 0xFE | 0xFD);
                let start = self.rest.windows(2).position(mark);
                let torn = self.rest.last() == Some(&0xFF);
                let Some(start) = start else {
                    let keep = usize::from(torn);
                    self.rest.drain(..self.rest.len() - keep);
                    return None;
                };
                self.rest.drain(..start);
            }
            let skip = if self.marked { 2 } else { 0 };
            let header = *self.rest.get(skip)?;
            let end = skip + usize::from(header & 0x0F) + 2;
            if self.rest.len() < end {
                return None;
            }
            let message = &self.rest[skip..end];
            if message.iter().fold(0, |a, x| a ^ x) == 0 {
                let message = message.to_vec();
                self.rest.drain(..end);
                return Some(message);
            }
            self.rest.drain(..skip.max(1));
        }
    }

    fn finish(&mut self, now: Instant, result: Programmed, out: &mut Vec<Report>) {
        self.service = Some(now);
        if let Some(t) = self.task.take() {
            out.push(Report::Cv { cv: t.cv, result });
        }
    }

    // a condition moved into the pattern would let the message fall through to the
    // next one, which repeats the command
    #[allow(clippy::collapsible_match)]
    fn message(&mut self, now: Instant, b: &[u8], out: &mut Vec<Report>) {
        let tag = self.outbox.asked().map(|p| p.tag);
        match (b[0], b.get(1).copied().unwrap_or(0)) {
            // the interface has passed the command on
            (0x01, 0x04) => {
                if tag.is_some_and(|t| t & LOCO == 0) {
                    self.outbox.answered();
                }
            }
            // busy or a damaged transfer: once more
            (0x01, _) | (0x61, 0x80 | 0x81) => self.outbox.again(),
            (0x61, 0x00) => self.set_power(false, out),
            (0x61, 0x01) => self.set_power(true, out),
            // programming mode, answers the first request for a CV
            (0x61, 0x02) => drop(self.outbox.answered()),
            (0x61, 0x11 | 0x1F) => drop(self.outbox.answered()),
            (0x61, 0x12) => {
                self.outbox.answered();
                self.finish(now, Programmed::NoDecoder, out);
            }
            (0x61, 0x13) => {
                self.outbox.answered();
                self.finish(now, Programmed::Silence, out);
            }
            (0x61, 0x82) => {
                let Some(p) = self.outbox.answered() else {
                    return;
                };
                if p.tag & PROGRAM != 0 {
                    self.finish(now, Programmed::Unsupported, out);
                }
                let command = &p.bytes[if self.marked { 2 } else { 0 }..];
                if matches!(command, [0xE4, 0x23 | 0x28, ..]) {
                    out.push(Report::Notice(tr!(
                        "the command station does not know functions F13 to F28",
                        "centrála neumí funkce F13 až F28",
                        "die Zentrale kennt die Funktionen F13 bis F28 nicht"
                    )));
                }
            }
            (0x81, 0x00) => out.push(Report::EmergencyStop),
            (0x62, 0x22) if b.len() == 4 => {
                self.outbox.answered();
                self.set_power(b[2] & 1 == 0, out);
            }
            (0x63, 0x21) if b.len() == 5 => {
                self.outbox.answered();
                let name = match b[3] {
                    0 => "Lenz LZ100",
                    1 => "Lenz LH200",
                    2 => "Lenz Compact",
                    0x10 => "Roco multiMAUS",
                    _ => "XpressNet",
                };
                out.push(Report::Name(format!(
                    "{name} {}.{}",
                    b[2] >> 4,
                    b[2] & 0x0F
                )));
            }
            // result of programming: register mode, then CV 1-256 and higher
            (0x63, 0x10 | 0x14..=0x17) if b.len() == 5 => {
                self.outbox.answered();
                let cv = b[2];
                if self.task.as_ref().is_some_and(|t| t.cv as u8 == cv) {
                    let written = self.task.as_ref().and_then(|t| t.write);
                    let result = match written.is_none_or(|w| w == b[3]) {
                        true => Programmed::Done(b[3]),
                        false => Programmed::Silence,
                    };
                    self.finish(now, result, out);
                }
            }
            (0xE4, ident) if b.len() == 6 && ident & 0xF0 == 0 => {
                if tag.is_some_and(|t| t & (LOCO | HIGH) == LOCO) {
                    let loco = self.outbox.answered().map_or(0, |p| p.tag as u16);
                    let speed = match ident & 7 {
                        4 => b[2] & 0x7F,
                        // 14, 27 and 28 steps: only whether it stands matters here
                        _ => (b[2] & 0x0F) * 8,
                    };
                    let on = from_group1(b[3]) | u32::from(b[4]) << 5;
                    out.push(Report::Loco(LocoState {
                        loco,
                        speed: Some(speed),
                        forward: Some(b[2] & 0x80 != 0),
                        functions: Some((0x1FFF, on)),
                        foreign: Some(ident & 8 != 0),
                    }));
                }
            }
            (0xE3, 0x52) if b.len() == 5 => {
                if tag.is_some_and(|t| t & HIGH != 0) {
                    let loco = self.outbox.answered().map_or(0, |p| p.tag as u16);
                    if self.high_asked.take() == Some(loco) {
                        let on = u32::from(b[2]) << 13 | u32::from(b[3]) << 21;
                        out.push(Report::Loco(LocoState {
                            loco,
                            functions: Some((F13_F20 | F21_F28, on)),
                            ..LocoState::default()
                        }));
                    }
                }
            }
            (0x40..=0x4F, _) => {
                if self.outbox.asked().is_some_and(|p| p.tag == 0) {
                    let asked = self.outbox.asked().map(|p| p.bytes.clone());
                    let query = asked.unwrap_or_default();
                    let first = if self.marked { 2 } else { 0 };
                    if query.get(first) == Some(&0x42) {
                        self.outbox.answered();
                    }
                }
                for pair in b[1..b.len() - 1].chunks_exact(2) {
                    feedback(pair[0], pair[1], out);
                }
            }
            _ => {}
        }
    }

    fn set_power(&mut self, on: bool, out: &mut Vec<Report>) {
        self.power = Some(on);
        out.push(Report::Power(on));
    }
}

/// Feedback of a switch decoder or of an occupancy module.
fn feedback(module: u8, data: u8, out: &mut Vec<Report>) {
    let upper = data & 0x10 != 0;
    if data & 0x60 == 0x40 {
        let first = u16::from(module) * 8 + if upper { 5 } else { 1 };
        out.extend((0..4).map(|i| Report::Sensor {
            address: first + i,
            occupied: data >> i & 1 != 0,
        }));
        return;
    }
    if data & 0x60 > 0x20 {
        return;
    }
    let first = u16::from(module) * 4 + if upper { 3 } else { 1 };
    for i in 0..2 {
        // 01 = the first output, 10 = the second one, otherwise not known
        match data >> (2 * i) & 3 {
            1 => out.push(Report::Switch {
                address: first + i,
                straight: true,
            }),
            2 => out.push(Report::Switch {
                address: first + i,
                straight: false,
            }),
            _ => {}
        }
    }
}

impl Station for XpressNet {
    fn outbox(&mut self) -> &mut Outbox {
        &mut self.outbox
    }

    fn start(&mut self, now: Instant) {
        self.rest.clear();
        self.task = None;
        self.service = None;
        self.high_asked = None;
        self.asked = Some(now);
        self.push(vec![0x21, 0x21], 0);
        self.push(vec![0x21, 0x24], 0);
        self.ask_modules();
    }

    fn poll(&mut self, now: Instant) {
        let since = |t: Instant| now.saturating_duration_since(t);
        if let Some(t) = &mut self.task {
            if now >= t.ask_at && self.outbox.idle() {
                // the result has to be asked for
                t.ask_at = now + RESULT;
                self.push(vec![0x21, 0x10], PROGRAM);
            }
        } else if self.service.is_some_and(|s| since(s) > END_OF_PROGRAMMING) {
            // back to normal operation, otherwise no train would move
            self.service = None;
            let on = self.power != Some(false);
            self.push(vec![0x21, if on { 0x81 } else { 0x80 }], 0);
        } else if self.asked.is_none_or(|a| since(a) > ASK) && self.outbox.idle() {
            self.asked = Some(now);
            self.push(vec![0x21, 0x24], 0);
        }
    }

    fn request(&mut self, now: Instant, r: Request, out: &mut Vec<Report>) {
        match r {
            Request::Inner(_) => {}
            Request::Power(on) => self.push(vec![0x21, if on { 0x81 } else { 0x80 }], 0),
            Request::EmergencyStop => {
                let b = self.pack(vec![0x80]);
                self.outbox.urgent(b);
            }
            Request::Drive {
                loco,
                speed: 1,
                forward: _,
            } => {
                let a = address(loco, 100);
                self.push(vec![0x92, a[0], a[1]], 0);
            }
            Request::Drive {
                loco,
                speed,
                forward,
            } => self.push(drive(address(loco, 100), speed, forward), 0),
            Request::Functions { loco, on, changed } => {
                let a = address(loco, 100);
                if changed & 0x1F != 0 || changed == 0 {
                    self.push(vec![0xE4, 0x20, a[0], a[1], group1(on)], 0);
                }
                if changed & 0x1E0 != 0 {
                    self.push(vec![0xE4, 0x21, a[0], a[1], (on >> 5) as u8 & 0x0F], 0);
                }
                for (mask, command) in HIGHER.into_iter().zip([0x22, 0x23, 0x28]) {
                    if changed & mask != 0 {
                        let group = ((on & mask) >> mask.trailing_zeros()) as u8;
                        self.push(vec![0xE4, command, a[0], a[1], group], 0);
                    }
                }
                if changed & (F13_F20 | F21_F28) != 0 {
                    self.high_asked = None;
                }
            }
            Request::Switch {
                address,
                straight,
                active,
            } => {
                let n = address - 1;
                let mut b = 0x80 | ((n % 4) as u8 * 2);
                b |= if active { 8 } else { 0 } | if straight { 0 } else { 1 };
                if n / 4 < 256 {
                    self.push(vec![0x52, (n / 4) as u8, b], 0);
                } else {
                    out.push(Report::Notice(tr!(
                        "XpressNet has switches only up to address 1024, {address} can not be moved", "XpressNet má výhybky jen do adresy 1024, {address} nejde přestavit", "XpressNet hat Weichen nur bis Adresse 1024, {address} lässt sich nicht stellen"
                    )));
                }
            }
            Request::Acquire(loco) => {
                let a = address(loco, 100);
                self.push(vec![0xE3, 0x00, a[0], a[1]], LOCO | u32::from(loco));
                self.push(vec![0xE3, 0x09, a[0], a[1]], LOCO | HIGH | u32::from(loco));
                self.high_asked = Some(loco);
            }
            Request::Release(_) => {}
            Request::ReadCv(cv) | Request::WriteCv(cv, _) => {
                let write = match r {
                    Request::WriteCv(_, value) => Some(value),
                    _ => None,
                };
                // CV 1-255 have the old request, 256 is coded as 0
                let (high, low) = ((cv >> 8) as u8, cv as u8);
                let b = match (write, cv) {
                    (None, ..=256) => vec![0x22, 0x15, low],
                    (None, _) => vec![0x22, 0x18 | high, low],
                    (Some(v), ..=256) => vec![0x23, 0x16, low, v],
                    (Some(v), _) => vec![0x23, 0x1C | high, low, v],
                };
                self.push(b, PROGRAM);
                self.task = Some(Task {
                    cv,
                    write,
                    ask_at: now + RESULT,
                });
            }
            Request::WriteMain { loco, cv, value } => {
                self.push(write_main(address(loco, 100), cv, value), 0);
            }
            Request::QuerySensors => self.ask_modules(),
            Request::QueryPower => self.push(vec![0x21, 0x24], 0),
        }
    }

    fn receive(&mut self, now: Instant, data: &[u8], out: &mut Vec<Report>) -> bool {
        self.rest.extend(data);
        let mut heard = false;
        while let Some(b) = self.take() {
            heard = true;
            self.message(now, &b, out);
        }
        heard
    }

    fn lost(&mut self, p: &Packet, _out: &mut Vec<Report>) {
        // a request for the result is simply repeated
        if p.tag & PROGRAM != 0 {
            self.outbox.lost.clear();
        }
    }

    fn sensors(&mut self, used: &[u16]) {
        let mut modules: Vec<u8> = used
            .iter()
            .filter(|s| (1..=1024).contains(*s))
            .map(|s| ((s - 1) / 8) as u8)
            .collect();
        modules.sort_unstable();
        modules.dedup();
        if modules != self.modules {
            self.modules = modules;
            self.ask_modules();
        }
    }
}

impl XpressNet {
    fn ask_modules(&mut self) {
        for m in self.modules.clone() {
            self.push(vec![0x42, m, 0x80], 0);
            self.push(vec![0x42, m, 0x81], 0);
        }
    }
}
