//! LocoNet in its own binary form: LocoBuffer, PR3 and others over USB, or raw over TCP.
//! The messages of the program pass unchanged.

use std::time::{Duration, Instant};

use super::{hex, Out, Protocol};
use crate::loconet;

#[derive(Default)]
pub struct Binary {
    rest: Vec<u8>,
    /// Sent, but not yet seen on the bus.
    sent: Vec<Vec<u8>>,
}

impl Protocol for Binary {
    fn start(&mut self, _now: Instant, o: &mut Out) {
        self.rest.clear();
        self.sent.clear();
        // nothing has to be said on a quiet bus, so the open port has to be enough
        o.heard = true;
    }

    fn command(&mut self, _now: Instant, message: &[u8], o: &mut Out) {
        self.sent.push(message.to_vec());
        if self.sent.len() > 8 {
            self.sent.remove(0);
        }
        o.wire.push(message.to_vec());
    }

    fn receive(&mut self, _now: Instant, data: &[u8], o: &mut Out) {
        self.rest.extend(data);
        while let Some(message) = take(&mut self.rest) {
            o.heard = true;
            o.lines.push(format!("RECEIVE {}", hex(&message)));
            // the interface repeats what really went to the bus
            if let Some(i) = self.sent.iter().position(|s| *s == message) {
                self.sent.drain(..=i);
                o.lines.push("SENT OK".into());
            }
        }
    }

    fn tick(&mut self, _now: Instant, _o: &mut Out) {}

    fn closed(&mut self) {
        self.sent.clear();
    }

    fn patience(&self) -> Option<Duration> {
        None
    }
}

/// Takes the first whole message; damaged data are skipped up to the next opcode.
pub(super) fn take(rest: &mut Vec<u8>) -> Option<Vec<u8>> {
    loop {
        let start = rest
            .iter()
            .position(|b| b & 0x80 != 0)
            .unwrap_or(rest.len());
        rest.drain(..start);
        let expected = loconet::length(rest.get(..)?)?;
        let next = rest.iter().skip(1).position(|b| b & 0x80 != 0);
        if let Some(n) = next.map(|n| n + 1).filter(|n| *n < expected) {
            rest.drain(..n);
            continue;
        }
        if rest.len() < expected {
            return None;
        }
        let message: Vec<u8> = rest.drain(..expected).collect();
        if loconet::decode(&message).is_ok() {
            return Some(message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_from_a_stream() {
        let mut p = Binary::default();
        let (now, mut o) = (Instant::now(), Out::default());
        p.command(now, &[0xB0, 0x47, 0x31, 0x39], &mut o);
        assert_eq!(o.wire, [[0xB0, 0x47, 0x31, 0x39]]);
        // rubbish, a message in two pieces, a torn one and our echo
        p.receive(now, &[0x12, 0x83, 0x7C, 0xB2, 0x0F], &mut o);
        p.receive(
            now,
            &[0x70, 0x32, 0xB2, 0x0F, 0xB0, 0x47, 0x31, 0x39],
            &mut o,
        );
        assert_eq!(
            o.lines,
            [
                "RECEIVE 83 7C",
                "RECEIVE B2 0F 70 32",
                "RECEIVE B0 47 31 39",
                "SENT OK"
            ]
        );
        p.receive(now, &[0x83, 0x00, 0x82, 0x7D], &mut o);
        assert_eq!(o.lines.last().unwrap(), "RECEIVE 82 7D");
    }
}
