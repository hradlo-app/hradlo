//! What the command station has not taken. A message that it refuses, or that it neither
//! repeats nor confirms, is sent again as long as it still says what the program wants:
//! above all a stop must not get lost, the train would go on while the panel shows zero.
//!
//! Commands that set a switch in motion are not repeated. Their position is known only
//! once the command station has reported it, so no train relies on them before that.

use crate::tr;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::{same_command, Controller, Queued, ACK_TIMEOUT, REFRESH};
use crate::encode;
use crate::journal::Kind;
use crate::lang::pick;
use crate::loconet::{decode, Message};

/// How many times a message is sent again in a row.
const ATTEMPTS: u8 = 10;
/// After so many failures the user is told that a train does not stop.
const TOLD: u8 = 3;
/// The pause before another attempt grows up to this.
const LONGEST: Duration = Duration::from_millis(300);
/// A stop that has failed all the time is tried again after this.
const LATER: Duration = Duration::from_secs(5);

/// A message on its way to the command station.
pub(super) struct Unconfirmed {
    pub sent: Instant,
    pub data: Vec<u8>,
    /// The command station has repeated it, so it has got there.
    heard: bool,
}

/// Failures are counted for each key. Those of a command to go do not count for a stop.
fn key(data: &[u8]) -> Vec<u8> {
    match data[0] {
        0xA0 => vec![data[0], data[1], u8::from(data[2] < 2)],
        0xA1 | 0xA2 => data[..2].to_vec(),
        _ => data.to_vec(),
    }
}

/// The slot of a locomotive that the message drives.
fn slot(data: &[u8]) -> Option<u8> {
    matches!(data[0], 0xA0..=0xA2 | 0xB5).then(|| data[1])
}

/// The end of a pulse for the drive of a switch; the question about sensors is similar.
pub(super) fn ends_pulse(b: &[u8]) -> bool {
    b[0] == 0xB0 && b[2] & 0x10 == 0 && !(b[1] >= 0x78 && b[2] & 0x0F == 7)
}

impl Controller {
    /// The first message that may go now. What waits for another attempt holds back only
    /// newer messages for the same locomotive, so that it can not start before it has
    /// taken its direction. Nothing holds back a stop.
    pub(super) fn next_ready(&self, now: Instant) -> Option<usize> {
        let held = |i: usize| {
            let p = &self.queue[i];
            let mut before = self.queue.iter().take(i);
            let same = |q: &Queued| slot(&q.data).is_some() && slot(&q.data) == slot(&p.data);
            !p.urgent && before.any(|q| q.not_before > now && same(q))
        };
        (0..self.queue.len()).find(|&i| self.queue[i].not_before <= now && !held(i))
    }

    pub(super) fn on_its_way(&mut self, now: Instant, data: &[u8]) {
        self.unconfirmed.push_back(Unconfirmed {
            sent: now,
            data: data.to_vec(),
            heard: false,
        });
    }

    pub(super) fn echo_heard(&mut self, data: &[u8]) {
        let mut all = self.unconfirmed.iter_mut();
        if let Some(u) = all.find(|u| !u.heard && u.data == data) {
            u.heard = true;
        }
    }

    /// The answer of the server to a message: `SENT OK` or `SENT ERROR`.
    pub(super) fn answered(&mut self, now: Instant, answer: &str) {
        self.unanswered = 0;
        let refused = answer.split_whitespace().nth(1) == Some("ERROR");
        // answers come in the order of the messages, only drivers of other systems may
        // finish them in another one, and they repeat the message first
        let its = self.unconfirmed.iter().position(|u| u.heard != refused);
        let Some(u) = self.unconfirmed.remove(its.unwrap_or(0)) else {
            return;
        };
        if refused {
            let bytes: Vec<String> = u.data.iter().map(|b| format!("{b:02X}")).collect();
            let bytes = bytes.join(" ");
            self.record(
                Kind::Received,
                tr!(
                    "the command station has refused the message [{bytes}]",
                    "centrála odmítla zprávu [{bytes}]",
                    "die Zentrale hat die Meldung abgelehnt [{bytes}]"
                ),
            );
            self.not_taken(now, &u.data);
        } else {
            self.taken(&u.data);
        }
    }

    fn taken(&mut self, data: &[u8]) {
        let same = &data[..2];
        match data[0] {
            0xA0..=0xA2 => self.failures.retain(|k, _| !k.starts_with(same)),
            _ => drop(self.failures.remove(data)),
        }
    }

    /// Stops waiting for confirmations that have not come in time.
    pub(super) fn expire_unconfirmed(&mut self, now: Instant) {
        let late = |u: &Unconfirmed| now.saturating_duration_since(u.sent) >= ACK_TIMEOUT;
        let all = std::mem::take(&mut self.unconfirmed);
        let (late, rest): (VecDeque<_>, VecDeque<_>) = all.into_iter().partition(late);
        self.unconfirmed = rest;
        if late.is_empty() {
            return;
        }
        self.unanswered += 1;
        if self.unanswered == 3 {
            self.notify(pick(
                "the command station does not confirm commands",
                "centrála nepotvrzuje povely",
                "die Zentrale bestätigt keine Befehle",
            ));
        }
        // every one goes to the front of the queue, so the last one comes first
        for u in late.into_iter().rev() {
            if u.heard {
                self.taken(&u.data);
            } else {
                self.not_taken(now, &u.data);
            }
        }
    }

    /// Sends it again when it is still needed.
    fn not_taken(&mut self, now: Instant, data: &[u8]) {
        let Some((again, urgent)) = self.still_wanted(data) else {
            return;
        };
        let count = self.failures.entry(key(&again)).or_default();
        *count = count.saturating_add(1);
        let count = *count;
        let stops = urgent && !ends_pulse(data);
        // when nothing is confirmed, the user knows already
        if self.unanswered < 3 && count == if stops { TOLD } else { ATTEMPTS } {
            self.tell_refusal(data, stops);
        }
        if count >= ATTEMPTS {
            let its = |l: &&mut super::Throttle| data[0] == 0xA0 && l.slot == Some(data[1]);
            if let Some(l) = self.throttles.values_mut().find(its).filter(|_| stops) {
                l.refreshed = now.checked_sub(REFRESH - LATER).unwrap_or(now);
            }
            return;
        }
        // the first one at once, the command station might have been busy only for a moment
        let pause = Duration::from_millis(100) * u32::from(count - 1);
        self.queue.push_front(Queued {
            not_before: now + pause.min(LONGEST),
            data: again,
            urgent,
            repeat: false,
        });
    }

    /// The message with what the program wants now, and whether it overtakes the others.
    fn still_wanted(&self, data: &[u8]) -> Option<(Vec<u8>, bool)> {
        // a newer one is waiting
        if self.queue.iter().any(|p| same_command(&p.data, data)) {
            return None;
        }
        let throttle = || self.throttles.values().find(|l| l.slot == Some(data[1]));
        match data[0] {
            0x82 | 0x85 => {
                let on = self.queue.iter().any(|p| p.data[0] == 0x83);
                (!on).then(|| (data.to_vec(), true))
            }
            0xA0 => {
                let stop = data[2] < 2;
                match throttle() {
                    Some(l) if l.speed > 1 => Some((encode::speed(data[1], l.speed), false)),
                    Some(_) if !stop => Some((encode::speed(data[1], 0), true)),
                    // nobody drives it from here, but it had to stop
                    _ => stop.then(|| (data.to_vec(), true)),
                }
            }
            0xA1 => {
                let l = throttle()?;
                let z = encode::direction_f0_f4(data[1], l.forward, l.functions);
                Some((z, false))
            }
            0xA2 => Some((encode::f5_f8(data[1], throttle()?.functions), false)),
            _ => ends_pulse(data).then(|| (data.to_vec(), true)),
        }
    }

    fn tell_refusal(&mut self, data: &[u8], stops: bool) {
        let slot = match decode(data) {
            Ok(Message::Speed { slot, .. } | Message::DirectionFunctions { slot, .. }) => {
                Some(slot)
            }
            Ok(Message::Functions5To8 { slot, .. }) => Some(slot),
            _ => None,
        };
        let name = slot.map(|s| {
            let own = self.throttles.iter().find(|l| l.1.slot == Some(s));
            let known = || self.state.slots.get(&s).and_then(|l| l.address);
            let address = own.map(|l| *l.0).or_else(known);
            address.map_or_else(|| format!("slot {s}"), |a| self.plan.loco_name(a))
        });
        self.notify(match (name, stops) {
            (Some(name), true) => tr!(
                "Attention, {name}: the command station does not take the command to stop, stop the train by the button on it",
                "Pozor, {name}: centrála nepřijímá povel k zastavení, zastavte vlak tlačítkem na centrále",
                "Achtung, {name}: Die Zentrale nimmt den Haltbefehl nicht an, halten Sie den Zug mit der Taste an der Zentrale an"
            ),
            (None, true) => tr!(
                "Attention: the command station does not take the stop of all trains, stop them by the button on it",
                "Pozor: centrála nepřijímá zastavení všech vlaků, zastavte je tlačítkem na centrále",
                "Achtung: Die Zentrale nimmt den Halt aller Züge nicht an, halten Sie sie mit der Taste an der Zentrale an"
            ),
            (Some(name), false) => tr!(
                "{name}: the command station does not take commands for it",
                "{name}: centrála pro ni nepřijímá povely",
                "{name}: Die Zentrale nimmt keine Befehle für sie an"
            ),
            (None, false) => tr!(
                "the command station does not take the end of a command for a switch",
                "centrála nepřijímá ukončení povelu pro výhybku",
                "die Zentrale nimmt das Ende eines Weichenbefehls nicht an"
            ),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Bench, Decide, Fate};

    fn driving(trains: &[u16]) -> Bench {
        let mut z = Bench::settled();
        for a in trains {
            z.command(&format!("acquire {a}")).unwrap();
            z.command(&format!("speed {a} 40")).unwrap();
        }
        z.run(1.0);
        z.sent.clear();
        z
    }

    /// What the decoder has been told.
    fn driven(z: &Bench, address: u16) -> u8 {
        let mut all = z.s.slots.values();
        all.find(|s| s.address == address).unwrap().speed
    }

    /// The first `count` messages that fit do not get through.
    fn fails(fate: Fate, mut count: usize, fits: fn(&[u8]) -> bool) -> Decide {
        Box::new(move |b| {
            if count == 0 || !fits(b) {
                return Fate::Taken;
            }
            count -= 1;
            fate
        })
    }

    fn is_stop(b: &[u8]) -> bool {
        b[0] == 0xA0 && b[2] < 2
    }

    #[test]
    fn a_stop_that_was_not_taken_is_repeated() {
        for fate in [Fate::Refused, Fate::Lost] {
            for count in [1, 2, 4] {
                let mut z = driving(&[11]);
                z.fate = fails(fate, count, is_stop);
                z.command("speed 11 0").unwrap();
                z.run(4.0);
                assert_eq!(driven(&z, 11), 0, "{fate:?} {count}");
                let stops = z.sent.iter().filter(|b| is_stop(b)).count();
                assert_eq!(stops, count + 1, "{fate:?} {count}");
                assert!(z.r.queue_empty() && z.r.failures.is_empty());
            }
        }
    }

    #[test]
    fn stop_of_all_trains_gets_through() {
        for fate in [Fate::Refused, Fate::Lost] {
            for count in 0..24 {
                let mut z = driving(&[11, 1]);
                z.fate = fails(fate, count, |_| true);
                z.command("stop").unwrap();
                z.run(5.0);
                for a in [11, 1] {
                    assert!(driven(&z, a) < 2, "{fate:?} {count}: {a}");
                }
            }
        }
    }

    #[test]
    fn power_off_gets_through() {
        let mut z = driving(&[11]);
        z.fate = fails(Fate::Refused, 3, |_| true);
        z.command("power 0").unwrap();
        z.run(2.0);
        assert!(!z.s.power);
    }

    #[test]
    fn a_train_never_starts_before_its_direction() {
        let mut z = driving(&[11]);
        z.command("speed 11 0").unwrap();
        z.fate = fails(Fate::Refused, 6, |b| b[0] == 0xA1);
        z.command("direction 11 0").unwrap();
        z.command("speed 11 40").unwrap();
        for _ in 0..200 {
            z.run(0.02);
            let s = z.s.slots.values().find(|s| s.address == 11).unwrap();
            assert!(s.speed == 0 || s.dirf & 0x20 != 0);
        }
        assert_eq!(driven(&z, 11), 41);
    }

    /// What has been waiting for another attempt must not start a train after Stop.
    #[test]
    fn no_start_after_stop() {
        let mut z = driving(&[11]);
        z.command("speed 11 0").unwrap();
        z.fate = fails(Fate::Refused, 4, |b| b[0] == 0xA0 && b[2] > 1);
        z.command("speed 11 40").unwrap();
        z.command("stop").unwrap();
        for _ in 0..100 {
            z.run(0.1);
            assert!(driven(&z, 11) < 2);
        }
        assert_eq!(z.speed(11), 0);
    }

    #[test]
    fn the_user_learns_that_a_train_does_not_stop() {
        let mut z = driving(&[11]);
        // failures of another command do not count
        z.fate = Box::new(|b| match b[0] {
            0xA0 => Fate::Refused,
            _ => Fate::Taken,
        });
        z.command("speed 11 60").unwrap();
        z.run(0.5);
        z.sent.clear();
        z.command("speed 11 0").unwrap();
        z.run(60.0);
        let told = z.r.notices.iter();
        let told = told.filter(|n| n.2.contains("does not take the command to stop"));
        assert_eq!(told.count(), 1, "{:?}", z.r.notices);
        // then only from time to time
        let stops = z.sent.iter().filter(|b| is_stop(b)).count();
        assert!((15..30).contains(&stops), "{stops}");
        z.fate = Box::new(|_| Fate::Taken);
        z.run(6.0);
        assert_eq!(driven(&z, 11), 0);
    }

    /// The command station has repeated the message, so there is no need to send it again.
    #[test]
    fn heard_but_not_confirmed() {
        let mut z = driving(&[11]);
        z.fate = Box::new(|_| Fate::Unconfirmed);
        z.command("speed 11 0").unwrap();
        z.run(3.0);
        assert_eq!(z.sent.iter().filter(|b| is_stop(b)).count(), 1);
    }

    #[test]
    fn the_program_waits_for_the_last_stop() {
        let mut z = driving(&[11]);
        z.r.shut_down(z.t);
        z.fate = fails(Fate::Refused, 2, is_stop);
        while !z.r.queue_empty() {
            z.run(0.02);
        }
        assert_eq!(driven(&z, 11), 0);
    }

    /// Automatic trains keep to their tracks although the command station refuses or loses
    /// some of the messages for locomotives.
    #[test]
    fn traffic_with_refused_messages() {
        for (seed, fate) in [(1, Fate::Refused), (2, Fate::Refused), (3, Fate::Lost)] {
            let trains = [11, 14, 1, 10];
            let mut z = Bench::with(&trains);
            for a in trains {
                z.command(&format!("train {a} 1")).unwrap();
            }
            let mut x = 0x9E37_79B9_7F4A_7C15_u64.wrapping_mul(seed);
            z.fate = Box::new(move |b| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                match matches!(b[0], 0xA0..=0xA2) && x % 4 == 0 {
                    true => fate,
                    false => Fate::Taken,
                }
            });
            for _ in 0..600 {
                z.run(1.0);
                z.no_accident();
            }
        }
    }
}
