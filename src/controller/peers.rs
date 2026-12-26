//! Only one Hradlo may control the layout, because none knows the train routes of another.
//!
//! After connecting it asks on LocoNet whether another one is there. The one in control
//! answers and the new one only watches, until it is started again: it never takes the
//! control over by itself. The question is a message between two devices (`E5`), which
//! command stations only pass on. Older versions and other programs do not answer. Other
//! systems than LocoNet have no such messages, so nobody is looked for there. The program
//! that runs the simulator takes no part, another one can control its layout.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::time::{Duration, Instant};

use super::{Controller, Queued};
use crate::encode;
use crate::lang::pick;

/// How long an answer is waited for, and when the question is repeated.
const WAIT: Duration = Duration::from_millis(900);
const REPEAT: Duration = Duration::from_millis(400);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Role {
    /// Since when, and whether the question has been repeated.
    Asking(Instant, bool),
    Control,
    /// Another one controls the layout.
    Watch,
}

pub(super) struct Peers {
    id: u64,
    role: Role,
    /// It has already been in control since its start.
    held: bool,
}

impl Peers {
    pub(super) fn new() -> Self {
        // the hasher has random keys
        let id = RandomState::new().build_hasher().finish();
        Peers {
            id: id & encode::PEER_IDS,
            role: Role::Control,
            held: false,
        }
    }
}

impl Controller {
    /// Another Hradlo controls the layout, this one may change nothing on it.
    pub(super) fn watches(&self) -> bool {
        self.peers.role == Role::Watch
    }

    /// Hradlo may act by itself: it knows that nobody else does.
    pub(super) fn in_control(&self) -> bool {
        self.peers.role == Role::Control
    }

    /// Why the user can not change anything on the layout now.
    pub(super) fn may_control(&self) -> Result<(), String> {
        match self.peers.role {
            Role::Watch => Err(pick(
                "another Hradlo controls the layout, here you can only watch it",
                "kolejiště řídí jiné Hradlo, tady ho jde jen sledovat", "ein anderes Hradlo steuert die Anlage, hier können Sie nur zusehen",
            )
            .into()),
            // after a short loss of the connection the trains have to be under control at once
            Role::Asking(..) if !self.peers.held => Err(pick(
                "Hradlo is finding out whether another one controls the layout, try again in a second",
                "Hradlo zjišťuje, jestli kolejiště neřídí jiné, zkuste to za sekundu", "Hradlo stellt gerade fest, ob ein anderes Hradlo die Anlage steuert, versuchen Sie es in einer Sekunde erneut",
            )
            .into()),
            _ => Ok(()),
        }
    }

    pub(super) fn control_json(&self) -> &'static str {
        match self.may_control() {
            Ok(()) => "own",
            Err(_) if self.watches() => "watch",
            Err(_) => "asking",
        }
    }

    pub(super) fn look_for_peers(&mut self, now: Instant) {
        if self.watches() {
            return;
        }
        if self.state.bridged || self.simulator {
            self.peers.role = Role::Control;
            self.peers.held = true;
            return;
        }
        self.peers.role = Role::Asking(now, false);
        self.tell_peers(now, false);
    }

    fn tell_peers(&mut self, now: Instant, controls: bool) {
        self.queue.push_front(Queued {
            not_before: now,
            data: encode::peer(controls, self.peers.held, self.peers.id),
            urgent: true,
            repeat: false,
        });
    }

    pub(super) fn peers_step(&mut self, now: Instant) {
        let Role::Asking(since, repeated) = self.peers.role else {
            return;
        };
        let waits = now.saturating_duration_since(since);
        if waits >= WAIT {
            self.peers.role = Role::Control;
            self.peers.held = true;
        } else if waits >= REPEAT && !repeated {
            self.peers.role = Role::Asking(since, true);
            self.tell_peers(now, false);
        }
    }

    pub(super) fn peer_heard(&mut self, now: Instant, message: &[u8]) {
        let Some((controls, held, id)) = encode::read_peer(message) else {
            return;
        };
        // our own message comes back too
        if id == self.peers.id || self.state.bridged || self.simulator {
            return;
        }
        // who has been in control before, then anybody, but both have to choose the same one
        let we_win = (!self.peers.held, self.peers.id) < (!held, id);
        match (self.peers.role, controls) {
            (Role::Watch, _) => {}
            (Role::Control, false) => self.tell_peers(now, true),
            (Role::Control, true) if we_win => self.tell_peers(now, true),
            // it may not have heard our question; only the one in control says that it is
            (Role::Asking(..), false) if we_win => self.tell_peers(now, false),
            _ => self.only_watch(now),
        }
    }

    fn only_watch(&mut self, now: Instant) {
        // what we have set in motion must not go on without control
        self.stop_own(now);
        self.end_automation();
        self.throttles.clear();
        self.locks.clear();
        self.peers.role = Role::Watch;
        self.notify(pick(
            "Another Hradlo controls the layout, here you can only watch it",
            "Kolejiště řídí jiné Hradlo, tady ho jde jen sledovat",
            "Ein anderes Hradlo steuert die Anlage, hier können Sie nur zusehen",
        ));
    }

    /// May the message be sent? While watching only questions, answers to them and stops of
    /// what has been ours.
    pub(super) fn may_send(&self, now: Instant, data: &[u8]) -> bool {
        !self.watches()
            || match data[0] {
                0xBB | 0xE5 => true,
                0xA0 => data[2] < 2,
                0x83 => self.may_wake_detectors(now),
                _ => encode::query_sensors().iter().any(|q| q == data),
            }
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::*;
    use crate::controller::tests::line;
    use crate::lbserver::Event;
    use crate::plan::Plan;
    use crate::simulator::World;

    /// Several programs at one command station; each hears everything, itself included.
    struct Shared {
        all: Vec<Controller>,
        world: World,
        now: Instant,
        sent: Vec<(usize, Vec<u8>)>,
    }

    impl Shared {
        fn new() -> Self {
            Shared {
                all: vec![],
                world: World::new(&Plan::test()),
                now: Instant::now(),
                sent: vec![],
            }
        }

        fn add(&mut self) -> usize {
            let mut c = Controller::new("test".into(), false, self.now);
            c.set_plan(Plan::test());
            c.handle_event(SystemTime::now(), self.now, &Event::Connected);
            self.all.push(c);
            self.all.len() - 1
        }

        fn run(&mut self, seconds: f64) {
            for _ in 0..(seconds / 0.02) as usize {
                self.now += Duration::from_millis(20);
                let mut wire = self.world.step(0.02);
                for (i, c) in self.all.iter_mut().enumerate() {
                    let _ = c.command(self.now, "alive");
                    c.tick(self.now);
                    while let Some(b) = c.next_to_send(self.now) {
                        c.handle_event(SystemTime::now(), self.now, &Event::Line("SENT OK".into()));
                        self.sent.push((i, b.clone()));
                        wire.push(b.clone());
                        wire.extend(self.world.receive(&b));
                    }
                }
                for b in wire {
                    for c in &mut self.all {
                        c.handle_event(SystemTime::now(), self.now, &line(&b));
                    }
                }
            }
        }

        fn command(&mut self, i: usize, text: &str) -> Result<(), String> {
            let result = self.all[i].command(self.now, text);
            self.run(0.5);
            result
        }
    }

    #[test]
    fn the_second_one_only_watches() {
        let mut z = Shared::new();
        let a = z.add();
        assert!(z.all[a].command(z.now, "power 1").is_err(), "not known yet");
        z.run(1.0);
        assert!(z.all[a].in_control());
        z.command(a, "acquire 11").unwrap();
        z.command(a, "speed 11 40").unwrap();
        z.command(a, "switch 200 1 1").unwrap();
        z.sent.clear();

        let b = z.add();
        z.run(15.0);
        assert!(z.all[b].watches() && z.all[a].in_control());
        for text in [
            "stop",
            "power 0",
            "acquire 2",
            "switch 200 0 1",
            "route 0 0",
            "train 5 1",
            "light 221 1",
            "signal 0 1",
        ] {
            let e = z.command(b, text).unwrap_err();
            assert!(e.contains("another Hradlo"), "{text}: {e}");
        }
        assert!(z.all[b].send_journey(z.now, "{}").is_err());
        z.all[b].shut_down(z.now);
        assert!(z.all[b].last_messages().is_empty());
        z.run(1.0);
        // it has only asked, but knows the same
        let questions = encode::query_sensors();
        let harmless =
            |m: &[u8]| matches!(m[0], 0xBB | 0xE5 | 0x83) || questions.iter().any(|q| q == m);
        let changes: Vec<_> = z
            .sent
            .iter()
            .filter(|m| m.0 == b && !harmless(&m.1))
            .collect();
        assert!(changes.is_empty(), "{changes:X?}");
        assert_eq!(z.all[a].throttles[&11].speed, 41);
        assert_eq!(z.all[b].state.sensors.len(), 40);

        // it never takes the control over, not even when the first one has ended
        z.all.remove(a);
        z.run(5.0);
        let left = &mut z.all[0];
        assert!(left.watches());
        left.handle_event(SystemTime::now(), z.now, &Event::Disconnected("x".into()));
        left.handle_event(SystemTime::now(), z.now, &Event::Connected);
        z.run(3.0);
        assert!(z.all[0].watches());
        let new = z.add();
        z.run(1.0);
        assert!(z.all[new].in_control());
    }

    #[test]
    fn one_of_those_started_together() {
        for _ in 0..20 {
            let mut z = Shared::new();
            for _ in 0..3 {
                z.add();
            }
            z.run(2.0);
            let control = z.all.iter().filter(|c| c.in_control()).count();
            let watch = z.all.iter().filter(|c| c.watches()).count();
            assert_eq!((control, watch), (1, 2));
        }
    }

    /// The one in control does not lose it by a short loss of the connection.
    #[test]
    fn reconnecting() {
        for _ in 0..10 {
            let mut z = Shared::new();
            let a = z.add();
            z.run(1.0);
            for c in &mut z.all {
                c.handle_event(SystemTime::now(), z.now, &Event::Disconnected("x".into()));
                c.handle_event(SystemTime::now(), z.now, &Event::Connected);
            }
            // Stop has to work at once
            z.all[a].command(z.now, "stop").unwrap();
            let b = z.add();
            z.run(2.0);
            assert!(z.all[a].in_control() && z.all[b].watches());
        }
    }
}
