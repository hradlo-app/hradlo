//! Feedback of switches: contacts tell where the blades really lie. `State::switches` then
//! has this position instead of the last command, so routes, rules and the plan work with it.
//! Here is what happens when a switch does not get where it should.

use super::interlocking::Phase;
use super::*;

/// A drive that has not finished in this time gets its command once more.
const LONGEST_MOVE: Duration = Duration::from_secs(3);
/// Contacts may tremble under a train, so a shorter loss of the position does not count.
pub(super) const LOST: Duration = Duration::from_secs(1);

/// A switch that has got our command and has not confirmed it yet.
pub(super) struct Awaited {
    straight: bool,
    since: Instant,
    repeated: bool,
    /// It has not moved even after the second command.
    failed: bool,
}

impl Controller {
    /// The switch has just got a command from us.
    pub(super) fn await_switch(&mut self, now: Instant, address: u16, straight: bool) {
        if self.state.has_contacts(address) {
            let awaited = Awaited {
                straight,
                since: now,
                repeated: false,
                failed: false,
            };
            self.awaited.insert(address, awaited);
        }
    }

    pub(super) fn contacts_step(&mut self, now: Instant) {
        let valid = self.detection_valid(now);
        let mut all = std::mem::take(&mut self.awaited);
        all.retain(|&address, a| {
            if !self.state.has_contacts(address)
                || self.state.switches.get(&address) == Some(&a.straight)
            {
                return false;
            }
            // without power nothing moves
            if !valid || self.command_waits(address, a.straight) {
                a.since = now;
            }
            if a.failed || now.saturating_duration_since(a.since) < LONGEST_MOVE {
                return true;
            }
            if !a.repeated && self.may_repeat(now, address) {
                (a.repeated, a.since) = (true, now);
                self.send_switch(now, address, a.straight);
                return true;
            }
            a.failed = true;
            // otherwise the route says it
            if self.locked_by(address).is_none() {
                self.notify(tr!(
                    "Attention, {}",
                    "Pozor, {}",
                    "Achtung, {}",
                    self.not_moved(address)
                ));
            }
            true
        });
        self.awaited = all;
    }

    /// No train may be on it. The sections of a route that is just being set are free, although
    /// they already belong to its train.
    fn may_repeat(&self, now: Instant, address: u16) -> bool {
        let v = self.plan.switches.iter().find(|v| v.address == address);
        let free = v.is_some_and(|v| v.sensors.iter().all(|&s| self.not_free(now, s).is_none()));
        free && self.in_control()
            && self.rolled_over(address).is_none()
            && (self.is_being_set(address) || self.under_train(now, address, None).is_none())
    }

    fn is_being_set(&self, address: u16) -> bool {
        let mut own = self.locks.iter().filter(|l| l.phase == Phase::Setting);
        own.any(|l| l.holds_switch(address).is_some())
    }

    pub(super) fn switch_failed(&self, address: u16) -> bool {
        self.awaited.get(&address).is_some_and(|a| a.failed)
    }

    pub(super) fn not_moved(&self, address: u16) -> String {
        tr!(
            "{} has not moved, its contacts do not confirm the position",
            "{} se nepřestavila, její kontakty polohu nepotvrdily",
            "{} hat sich nicht gestellt, ihre Kontakte bestätigen die Lage nicht",
            self.switch_name(address)
        )
    }

    /// For the panel: the last command and whether the switch has failed.
    pub(super) fn contacts_json(&self) -> String {
        json_list(self.state.with_contacts().map(|(a, commanded)| {
            let commanded = commanded.map_or("null".into(), |c| c.to_string());
            format!("\"{a}\":[{commanded},{}]", self.switch_failed(a))
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Bench;
    use super::*;
    use crate::plan::Feedback;

    const STRAIGHT: u16 = 101;
    const DIVERGING: u16 = 102;

    /// Switch 200 of the test plan with contacts. It lies on the way from its first signal.
    fn bench(straight: Option<u16>, diverging: Option<u16>) -> Bench {
        let mut plan = Plan::test();
        let v = plan.switches.iter_mut().find(|v| v.address == 200).unwrap();
        v.feedback = Feedback {
            straight,
            diverging,
        };
        let mut z = Bench::on(Plan::from_json(&plan.json()).unwrap(), None);
        z.settle();
        z
    }

    fn position(z: &Bench) -> Option<bool> {
        z.r.state.switches.get(&200).copied()
    }

    fn told(z: &Bench, what: &str) -> bool {
        z.r.notices.iter().any(|n| n.2.contains(what))
    }

    /// A command that puts the switch elsewhere, without waiting for the result.
    fn order(z: &mut Bench, straight: bool) {
        z.r.command(z.t, &format!("switch 200 {}", u8::from(straight)))
            .unwrap();
    }

    #[test]
    fn contacts_tell_the_position() {
        for (s, d) in [
            (Some(STRAIGHT), Some(DIVERGING)),
            (Some(STRAIGHT), None),
            (None, Some(DIVERGING)),
        ] {
            let mut z = bench(s, d);
            // known without any command
            assert_eq!(position(&z), Some(true), "{s:?} {d:?}");
            order(&mut z, false);
            z.run(0.2);
            // still moving: two contacts know it, a single one of the straight way can not
            let known = match (s, d) {
                (Some(_), Some(_)) => None,
                (Some(_), None) => Some(false),
                _ => Some(true),
            };
            assert_eq!(position(&z), known, "{s:?} {d:?}");
            z.run(1.0);
            assert_eq!(position(&z), Some(false), "{s:?} {d:?}");
            assert!(z.r.awaited.is_empty());
            // by hand
            z.s.switches.insert(200, true);
            z.run(1.0);
            assert_eq!(position(&z), Some(true), "{s:?} {d:?}");
        }
    }

    #[test]
    fn stuck_switch() {
        let mut z = bench(Some(STRAIGHT), Some(DIVERGING));
        z.s.stuck.insert(200);
        let commands = |z: &Bench| {
            let own = |b: &&Vec<u8>| b[0] == 0xB0 && b[1] == 71 && b[2] & 0x10 != 0;
            z.sent.iter().filter(own).count()
        };
        order(&mut z, false);
        z.run(2.5);
        assert_eq!(commands(&z), 1);
        z.run(2.0);
        assert_eq!(commands(&z), 2, "it is repeated once");
        assert!(!z.r.switch_failed(200));
        z.run(8.0);
        assert_eq!(commands(&z), 2);
        assert!(z.r.switch_failed(200) && told(&z, "has not moved"));
        assert!(z.r.contacts_json().contains("\"200\":[false,true]"));
        assert_eq!(position(&z), Some(true));
        // it lets go and the user tries again
        z.s.stuck.clear();
        order(&mut z, false);
        z.run(2.0);
        assert_eq!(position(&z), Some(false));
        assert!(!z.r.switch_failed(200));
    }

    /// Under a train the command is not repeated.
    #[test]
    fn not_repeated_under_a_train() {
        let mut z = bench(Some(STRAIGHT), Some(DIVERGING));
        z.s.stuck.insert(200);
        let sensor =
            z.r.plan
                .switches
                .iter()
                .find(|v| v.address == 200)
                .unwrap()
                .sensors[0];
        order(&mut z, false);
        z.run(1.0);
        z.sent.clear();
        let occupied = encode_sensor(sensor, true);
        z.receive(&occupied);
        z.run(6.0);
        assert!(!z.sent.iter().any(|b| b[0] == 0xB0 && b[1] == 71));
        assert!(z.r.switch_failed(200));
    }

    fn encode_sensor(sensor: u16, occupied: bool) -> Vec<u8> {
        crate::stations::sensor(sensor, occupied)
    }

    /// A route from a signal at stop that needs the switch in the given position.
    fn route(z: &Bench, straight: bool) -> usize {
        let free = |s: usize| z.r.sensor(s).is_none_or(|s| z.r.not_free(z.t, s).is_none());
        let mut all = z.r.tracks.routes.iter();
        let found = all.position(|r| {
            let mut switches = r.parts.iter().flat_map(|p| &p.switches);
            !r.shunting
                && switches.any(|s| *s == (200, straight))
                && r.parts.iter().all(|p| free(p.section))
                && r.parts.iter().flat_map(|p| &p.crossings).all(|&s| free(s))
        });
        found.unwrap()
    }

    fn set(z: &mut Bench, index: usize) -> usize {
        let c =
            z.r.check(z.t, &z.r.tracks.routes[index].clone(), None)
                .unwrap();
        z.r.lock(z.t, index, c, None);
        z.r.tracks.routes[index].signal
    }

    #[test]
    fn signal_waits_for_the_contacts() {
        let mut z = bench(Some(STRAIGHT), Some(DIVERGING));
        z.s.stuck.insert(200);
        let i = route(&z, false);
        let signal = set(&mut z, i);
        z.run(5.0);
        assert_eq!(z.r.locks[0].phase, Phase::Setting);
        z.run(6.0);
        assert_eq!(z.r.locks[0].phase, Phase::Broken);
        assert!(told(&z, "has not moved"));
        assert_eq!(z.r.aspects[&signal], Aspect::Stop);

        // the same with a good switch
        let mut z = bench(Some(STRAIGHT), Some(DIVERGING));
        let i = route(&z, false);
        let signal = set(&mut z, i);
        z.run(6.0);
        assert_eq!(z.r.locks[0].phase, Phase::Ready);
        assert_ne!(z.r.aspects[&signal], Aspect::Stop);
        // a contact that trembles does not matter
        z.receive(&encode_sensor(DIVERGING, false));
        z.run(0.6);
        z.receive(&encode_sensor(DIVERGING, true));
        z.run(2.0);
        assert_eq!(z.r.locks[0].phase, Phase::Ready);
        // somebody moves it by hand
        z.s.switches.insert(200, true);
        z.run(2.5);
        assert_eq!(z.r.locks[0].phase, Phase::Broken);
        assert_eq!(z.r.aspects[&signal], Aspect::Stop);
        assert!(told(&z, "lost its position"));
    }

    #[test]
    fn wrong_numbers_are_refused() {
        let attempt = |change: &dyn Fn(&mut Plan)| {
            let mut plan = Plan::test();
            change(&mut plan);
            Plan::from_json(&plan.json()).map(|_| ())
        };
        let both = |s, d| Feedback {
            straight: s,
            diverging: d,
        };
        attempt(&|p| p.switches[0].feedback = both(Some(101), Some(102))).unwrap();
        for (s, d) in [(Some(0), None), (Some(5), None), (Some(101), Some(101))] {
            attempt(&|p| p.switches[0].feedback = both(s, d)).unwrap_err();
        }
        attempt(&|p| {
            p.switches[0].feedback = both(Some(101), None);
            p.switches[1].feedback = both(None, Some(101));
        })
        .unwrap_err();
    }

    /// The wiring of the drive has nothing to do with the contacts.
    #[test]
    fn other_wiring() {
        let mut plan = Plan::test();
        let v = plan.switches.iter_mut().find(|v| v.address == 200).unwrap();
        v.inverted = !v.inverted;
        v.feedback.diverging = Some(DIVERGING);
        let mut z = Bench::on(plan, None);
        z.settle();
        for straight in [false, true] {
            order(&mut z, straight);
            z.run(1.5);
            assert_eq!(position(&z), Some(straight));
            assert_eq!(z.s.switches[&200], straight);
        }
    }
}
