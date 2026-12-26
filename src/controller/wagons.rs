//! Wagons with a decoder, such as one for their lights. They have only functions and nobody
//! drives them. Most command stations can switch functions only in a slot, so a wagon takes
//! one by itself when something is on and gives it back when everything is off. It never
//! has any influence on the train.

use crate::tr;
use std::collections::BTreeMap;
use std::time::Instant;

use super::{json_list, Controller};

/// F0-F28
const ALL: u32 = (1 << 29) - 1;

/// A wagon on which something is on, or is going to be switched.
#[derive(Default)]
struct Lit {
    /// Functions that wait for the slot.
    waiting: u32,
    /// What is on, or should be.
    on: u32,
    /// The slot has been asked for.
    asked: bool,
}

#[derive(Default)]
pub(super) struct Wagons {
    lit: BTreeMap<u16, Lit>,
    /// Wagons whose locomotive was being driven the last time.
    driven: BTreeMap<u16, bool>,
}

impl Controller {
    /// The button of a function on the panel, or a step of a rule.
    pub(super) fn wagon_function(&mut self, a: u16, function: u16, on: bool) -> Result<(), String> {
        if self.plan.wagon(a).is_none() {
            return Err(tr!(
                "wagon {a} is not in the plan",
                "vagon {a} není v plánu",
                "Wagen {a} ist nicht im Gleisplan"
            ));
        }
        self.switch_wagon(a, 1 << function, u32::from(on) << function);
        Ok(())
    }

    fn switch_wagon(&mut self, address: u16, mask: u32, on: u32) {
        let w = self.wagons.lit.entry(address).or_default();
        w.waiting |= mask;
        w.on = w.on & !mask | on & mask;
    }

    /// Some functions are on while the locomotive of the wagon is being driven.
    fn follow_locomotives(&mut self) {
        let with = self.plan.wagons.iter().filter_map(|w| {
            let mask = w.automatic.iter().fold(0, |x, f| x | 1 << f);
            Some((w.address, w.locomotive?, mask))
        });
        for (address, locomotive, mask) in with.collect::<Vec<_>>() {
            let driven = self.throttles.get(&locomotive).is_some_and(|t| t.owned);
            let before = self.wagons.driven.insert(address, driven);
            if mask != 0 && before.unwrap_or(false) != driven {
                self.switch_wagon(address, mask, if driven { mask } else { 0 });
            }
        }
    }

    pub(super) fn wagons_step(&mut self, now: Instant) {
        if !self.state.connected || self.may_control().is_err() || self.programming_on_track() {
            return;
        }
        self.follow_locomotives();
        for address in self.wagons.lit.keys().copied().collect::<Vec<_>>() {
            let taken = self.throttles.get(&address);
            let taken = taken.map(|t| (t.owned && t.slot.is_some(), t.functions));
            let listed = self.plan.wagon(address).is_some();
            let Some(w) = self.wagons.lit.get_mut(&address) else {
                continue;
            };
            let ends = match taken {
                _ if !listed => true,
                Some((false, _)) => false,
                Some((true, functions)) => {
                    let (mask, on) = (std::mem::take(&mut w.waiting), w.on);
                    // another throttle may have switched something
                    w.on = functions & !mask | on & mask;
                    w.asked = false;
                    let nothing = w.on == 0;
                    if mask != 0 {
                        // it is owned, see above
                        let _ = self.set_functions(now, address, mask, on);
                    }
                    nothing
                }
                // the command station has not provided it, there is a notice about that
                None if w.asked => true,
                None => {
                    // lost with the connection, so everything has to be sent again
                    if w.waiting == 0 {
                        w.waiting = ALL;
                    }
                    w.asked = true;
                    self.acquire_one(now, address, true);
                    false
                }
            };
            if ends {
                self.wagons.lit.remove(&address);
                self.release_one(now, address);
            }
        }
    }

    /// What is on: address -> bits of functions
    pub(super) fn wagons_json(&self) -> String {
        let all = self.wagons.lit.iter();
        json_list(all.map(|(a, w)| format!("\"{a}\":{}", w.on)))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Bench;
    use crate::plan::{Plan, Wagon};
    use crate::rules::{Cause, Rule, Step};
    use crate::stations::emulators::EMULATED;
    use crate::stations::System;

    const W: u16 = crate::stations::emulators::LONG;

    /// A wagon with lights (F0) that shine while 11 is driven, and F12 only by hand.
    fn over(system: Option<(System, bool)>) -> Bench {
        let mut plan = Plan::test();
        plan.wagons.push(Wagon {
            address: W,
            name: "Coach".into(),
            functions: vec![String::new(); 13],
            locomotive: Some(11),
            automatic: vec![0],
        });
        let plan = Plan::from_json(&plan.json()).unwrap();
        Bench::on(plan, system)
    }

    fn with_wagon() -> Bench {
        over(None)
    }

    fn on(z: &Bench) -> Option<u32> {
        z.r.throttles.get(&W).map(|t| t.functions)
    }

    #[test]
    fn functions_by_hand() {
        let mut z = with_wagon();
        assert!(z.command("wagon 701 0 1").is_err(), "not in the plan");
        assert!(z.command(&format!("wagon {W} 29 1")).is_err());
        z.command(&format!("wagon {W} 0 1")).unwrap();
        z.command(&format!("wagon {W} 12 1")).unwrap();
        z.run(2.0);
        assert_eq!(on(&z), Some(1 | 1 << 12));
        assert_eq!(z.state()["wagons"][W.to_string()], 1 | 1 << 12);
        // nobody drives it, whatever comes
        for c in ["speed W 40", "acquire W", "release W", "train W 1"] {
            let c = c.replace('W', &W.to_string());
            assert!(z.command(&c).is_err(), "{c}");
        }
        z.command(&format!("wagon {W} 12 0")).unwrap();
        z.run(2.0);
        assert_eq!(on(&z), Some(1));
        // the slot is free again when nothing is on
        z.command(&format!("wagon {W} 0 0")).unwrap();
        z.run(2.0);
        assert_eq!(on(&z), None);
        assert!(z.state()["wagons"][W.to_string()].is_null());
    }

    #[test]
    fn lights_with_the_locomotive() {
        let mut z = with_wagon();
        z.run(1.0);
        assert_eq!(on(&z), None);
        z.command("acquire 11").unwrap();
        z.run(3.0);
        assert_eq!(on(&z), Some(1));
        // turned off by hand they stay so
        z.command(&format!("wagon {W} 0 0")).unwrap();
        z.run(3.0);
        assert_eq!(on(&z), None);
        z.command(&format!("wagon {W} 0 1")).unwrap();
        z.command("speed 11 30").unwrap();
        z.run(2.0);
        // the train does not depend on the wagon
        z.r.throttles.remove(&W);
        z.run(3.0);
        assert!(z.r.throttles[&11].speed > 0);
        assert_eq!(on(&z), Some(1), "taken again");
        z.command("speed 11 0").unwrap();
        z.command("release 11").unwrap();
        z.run(3.0);
        assert_eq!(on(&z), None);
    }

    #[test]
    fn removed_from_the_plan() {
        let mut z = with_wagon();
        z.command(&format!("wagon {W} 0 1")).unwrap();
        z.run(2.0);
        z.r.set_plan(Plan::test());
        z.run(1.0);
        assert_eq!(on(&z), None);
    }

    #[test]
    fn over_other_command_stations() {
        for system in EMULATED {
            let mut z = over(Some(system));
            z.run(3.0);
            z.command("acquire 11").unwrap();
            z.run(8.0);
            assert_eq!(on(&z), Some(1), "{system:?}");
            z.command("release 11").unwrap();
            z.run(5.0);
            assert_eq!(on(&z), None, "{system:?}");
        }
    }

    #[test]
    fn switched_by_a_rule() {
        let mut z = with_wagon();
        let mut plan = z.r.plan().clone();
        let step = |on| Step::Function {
            address: Some(W),
            function: 12,
            on,
        };
        plan.rules = vec![Rule {
            name: "Tail light".into(),
            off: false,
            when: Cause::Button,
            train: None,
            from: None,
            to: None,
            steps: vec![step(true), Step::Wait { seconds: 5.0 }, step(false)],
        }];
        z.r.set_plan(Plan::from_json(&plan.json()).unwrap());
        z.command("rule 0").unwrap();
        z.run(3.0);
        assert_eq!(on(&z), Some(1 << 12));
        z.run(4.0);
        assert_eq!(on(&z), None);
    }
}
