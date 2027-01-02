//! Several locomotives in one train. The leading one is driven as if it was alone, and the
//! ones coupled to it (`plan::Helper`) do the same, every one with messages of its own. It
//! therefore works with all command stations.
//!
//! The whole train is acquired and released together. It never goes on when one of them is
//! missing, because that one would brake it.

use crate::tr;
use std::time::Instant;

use super::Controller;
use crate::encode;
use crate::plan::{Helper, Plan};

/// Speed of a coupled locomotive, both as coded in LocoNet.
fn adjusted(speed: u8, percent: u8) -> u8 {
    if speed < 2 {
        return 0;
    }
    let step = f64::from(speed - 1) * f64::from(percent) / 100.0;
    step.round().clamp(1.0, 126.0) as u8 + 1
}

impl Controller {
    /// The locomotive and those coupled to it.
    pub(super) fn members(&self, address: u16) -> Vec<u16> {
        let others = self.plan.helpers(address).iter().map(|h| h.address);
        std::iter::once(address).chain(others).collect()
    }

    /// None of the train has been lost, though the command station may not have answered yet.
    pub(super) fn has_whole(&self, address: u16) -> bool {
        let mut all = self.members(address).into_iter();
        all.all(|a| self.throttles.contains_key(&a))
    }

    /// The whole train can be driven.
    pub(super) fn owns_whole(&self, address: u16) -> bool {
        let owned = |a: u16| self.throttles.get(&a).is_some_and(|t| t.owned);
        self.members(address).into_iter().all(owned)
    }

    /// A coupled locomotive does only what the leading one does, and a wagon does not drive.
    pub(super) fn can_drive(&self, address: u16) -> Result<(), String> {
        if let Some(w) = self.plan.wagon(address) {
            return Err(tr!(
                "{} is a wagon, it can not be driven",
                "{} je vagon, nejde řídit",
                "{} ist ein Wagen und kann nicht gesteuert werden",
                w.name
            ));
        }
        self.can_address(address)?;
        let Some(leader) = self.plan.leader_of(address) else {
            return Ok(());
        };
        let (name, leader) = (self.plan.loco_name(address), self.plan.loco_name(leader));
        Err(tr!(
            "{name} is coupled to {leader}, drive that one",
            "{name} je přivěšená k {leader}, řiďte tu",
            "{name} ist an {leader} gekuppelt, steuern Sie diese"
        ))
    }

    /// Sets the speed of the whole train.
    pub(super) fn speed(&mut self, now: Instant, address: u16, r: u8) {
        self.speed_of_one(now, address, r);
        for h in self.plan.helpers(address).to_vec() {
            self.speed_of_one(now, h.address, adjusted(r, h.speed));
        }
    }

    fn speed_of_one(&mut self, now: Instant, address: u16, r: u8) {
        if let Some(l) = self.throttles.get_mut(&address) {
            l.speed = r;
            l.refreshed = now;
            if let Some(slot) = l.slot {
                self.replace_queued(now, encode::speed(slot, r), r == 0);
            }
        }
    }

    /// Sets the direction of the whole train.
    pub(super) fn turn(&mut self, now: Instant, address: u16, forward: bool) {
        self.turn_one(now, address, forward);
        for h in self.plan.helpers(address).to_vec() {
            self.turn_one(now, h.address, forward != h.reversed);
        }
    }

    fn turn_one(&mut self, now: Instant, address: u16, forward: bool) {
        if let Some(l) = self.throttles.get_mut(&address) {
            l.forward = forward;
            if let Some(slot) = l.slot {
                let z = encode::direction_f0_f4(slot, forward, l.functions);
                self.replace_queued(now, z, false);
            }
        }
    }

    /// Sets the functions in the mask of one locomotive.
    pub(super) fn set_functions(
        &mut self,
        now: Instant,
        address: u16,
        mask: u32,
        on: u32,
    ) -> Result<(), String> {
        let (slot, l) = self.own(address)?;
        l.functions = l.functions & !mask | on & mask;
        for z in encode::functions(slot, address, l.forward, l.functions, mask) {
            self.replace_queued(now, z, false);
        }
        Ok(())
    }

    /// Keeps the coupled locomotives the same as the leading one, whoever has changed any of
    /// them, and stops a train that has lost one.
    pub(super) fn couple_step(&mut self, now: Instant) {
        let coupled = self.plan.locomotives.iter();
        let coupled: Vec<(u16, Vec<Helper>)> = coupled
            .filter(|l| !l.helpers.is_empty())
            .map(|l| (l.address, l.helpers.clone()))
            .collect();
        for (leader, helpers) in coupled {
            let Some(t) = self.throttles.get(&leader) else {
                for h in helpers {
                    self.release_one(now, h.address);
                }
                continue;
            };
            let (speed, forward, functions) = (t.speed, t.forward, t.functions);
            if let Some(h) = helpers
                .iter()
                .find(|h| !self.throttles.contains_key(&h.address))
            {
                if speed > 0 {
                    self.speed(now, leader, 0);
                }
                // an automatic train ends with a fault, which keeps its sections
                if !self.automated(leader) {
                    let (name, lost) =
                        (self.plan.loco_name(leader), self.plan.loco_name(h.address));
                    self.release(now, leader);
                    self.notify(tr!(
                        "{name} was stopped and released, because {lost}, which is coupled to it, is not available",
                        "{name} zastavena a puštěna, protože k ní přivěšená {lost} není k dispozici",
                        "{name} wurde angehalten und abgegeben, weil die daran gekuppelte {lost} nicht verfügbar ist"
                    ));
                }
                continue;
            }
            if !self.owns_whole(leader) {
                continue;
            }
            for h in helpers {
                let t = &self.throttles[&h.address];
                let (own_speed, own_way, own) = (t.speed, t.forward, t.functions);
                if own_way != (forward != h.reversed) {
                    self.turn_one(now, h.address, forward != h.reversed);
                }
                if own_speed != adjusted(speed, h.speed) {
                    self.speed_of_one(now, h.address, adjusted(speed, h.speed));
                }
                if h.functions && own != functions {
                    // it is owned, see above
                    let _ = self.set_functions(now, h.address, own ^ functions, functions);
                }
            }
        }
    }

    /// Another throttle has stopped a coupled locomotive, so the whole train has to stand.
    pub(super) fn stopped_elsewhere(&mut self, now: Instant, address: u16) {
        if let Some(leader) = self.plan.leader_of(address) {
            if self.throttles.get(&leader).is_some_and(|t| t.speed > 0) {
                self.speed(now, leader, 0);
            }
        }
    }

    /// Nobody may change the train while it is being driven.
    pub(super) fn can_couple(&self, new: &Plan) -> Result<(), String> {
        for l in self.plan.locomotives.iter().chain(&new.locomotives) {
            let (before, after) = (self.plan.helpers(l.address), new.helpers(l.address));
            if before == after {
                continue;
            }
            let others = before.iter().chain(after).map(|h| h.address);
            let mut all = std::iter::once(l.address).chain(others);
            if let Some(a) = all.find(|a| self.throttles.contains_key(a)) {
                let name = self.plan.loco_name(a);
                return Err(tr!(
                    "{name} is being driven. Release it first, then change what is coupled",
                    "{name} se zrovna řídí. Nejdřív ji pusťte, potom změňte, co je přivěšené",
                    "{name} wird gerade gesteuert. Geben Sie sie zuerst ab, ändern Sie dann die Kupplung"
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Bench;
    use super::*;

    /// 11 leads, 14 is turned the other way and is slower.
    fn double() -> Bench {
        double_over(None)
    }

    fn double_over(system: Option<(crate::stations::System, bool)>) -> Bench {
        let mut plan = Plan::test();
        let l = plan.locomotives.iter_mut().find(|l| l.address == 11);
        l.unwrap().helpers = vec![Helper {
            address: 14,
            reversed: true,
            speed: 80,
            functions: true,
        }];
        Bench::on(Plan::from_json(&plan.json()).unwrap(), system)
    }

    fn state(z: &Bench, a: u16) -> (u8, bool, u32) {
        let t = &z.r.throttles[&a];
        (t.speed.saturating_sub(1), t.forward, t.functions)
    }

    /// What the decoder has really got.
    fn slot(z: &Bench, a: u16) -> (u8, bool) {
        let s = z.s.slots.values().find(|s| s.address == a).unwrap();
        (s.speed, s.dirf & 0x20 == 0)
    }

    #[test]
    fn both_do_the_same() {
        let mut z = double();
        assert!(z.s.trains.iter().all(|v| v.address != 14), "in one train");
        let e = z.command("acquire 14").unwrap_err();
        assert!(e.contains("is coupled to"), "{e}");
        z.command("acquire 11").unwrap();
        z.run(1.0);
        z.command("direction 11 1").unwrap();
        z.command("speed 11 50").unwrap();
        z.command("function 11 0 1").unwrap();
        z.run(1.0);
        assert_eq!(state(&z, 11), (50, true, 1));
        assert_eq!(state(&z, 14), (40, false, 1));
        assert_eq!((slot(&z, 11), slot(&z, 14)), ((51, true), (41, false)));
        for command in ["speed 14 10", "direction 14 1", "release 14", "train 14 1"] {
            assert!(z.command(command).unwrap_err().contains("is coupled to"));
        }
        // nothing may be uncoupled now
        let mut plan = z.r.plan.clone();
        plan.locomotives.iter_mut().for_each(|l| l.helpers.clear());
        assert!(z.r.can_change_plan(&plan).is_err());
        z.command("direction 11 0").unwrap();
        z.command("speed 11 0").unwrap();
        z.run(1.0);
        assert_eq!((slot(&z, 11), slot(&z, 14)), ((0, false), (0, true)));
        z.command("release 11").unwrap();
        z.run(1.0);
        assert!(z.r.throttles.is_empty());
        assert!(z.r.can_change_plan(&plan).is_ok());
    }

    #[test]
    fn over_other_command_stations() {
        for system in [
            crate::stations::System::Z21,
            crate::stations::System::DccExTcp,
        ] {
            let mut z = double_over(Some((system, false)));
            z.command("acquire 11").unwrap();
            z.run(2.0);
            let e = z.command("speed 11 100");
            assert_eq!(e, Ok(()), "{system:?}: {:?}", z.r.notices);
            z.run(2.0);
            assert_eq!(state(&z, 14).0, 80, "{system:?}");
            assert!(slot(&z, 14).0 > 60, "{system:?}: {:?}", slot(&z, 14));
        }
    }

    #[test]
    fn stop_from_another_throttle() {
        let mut z = double();
        z.command("acquire 11").unwrap();
        z.run(1.0);
        let slots = [11, 14].map(|a| z.r.throttles[&a].slot.unwrap());
        // the leading one is slowed down, the other one goes with it
        z.command("speed 11 50").unwrap();
        z.run(1.0);
        z.receive(&encode::speed(slots[0], 21));
        z.run(1.0);
        assert_eq!((state(&z, 11).0, state(&z, 14).0), (20, 16));
        // a speed that does not fit is put right, a stop is a stop
        z.receive(&encode::speed(slots[1], 101));
        z.run(1.0);
        assert_eq!((state(&z, 11).0, state(&z, 14).0), (20, 16));
        z.receive(&encode::speed(slots[1], 0));
        z.run(1.0);
        assert_eq!((slot(&z, 11).0, slot(&z, 14).0), (0, 0));
    }

    #[test]
    fn it_does_not_go_without_one_of_them() {
        // somebody else drives the coupled one
        let mut z = double();
        let taken = z.s.receive(&encode::request_locomotive(14))[0][2];
        z.s.receive(&encode::acquire_slot(taken));
        z.command("acquire 11").unwrap();
        z.run(1.0);
        assert!(z.said("is not available") && z.r.throttles.is_empty());
        z.command("acquire 11 1").unwrap();
        z.run(1.0);
        z.command("speed 11 50").unwrap();
        z.run(1.0);
        // it is lost during the ride
        z.r.throttles.remove(&14);
        z.run(1.0);
        assert!(z.r.throttles.is_empty());
        assert_eq!((slot(&z, 11).0, slot(&z, 14).0), (0, 41));
    }

    #[test]
    fn automatic_train() {
        let mut z = double();
        z.command("train 11 1").unwrap();
        while z.r.throttles.get(&11).is_none_or(|t| t.speed == 0) {
            z.run(0.1);
        }
        z.run(3.0);
        let (leader, other) = (state(&z, 11), state(&z, 14));
        assert_eq!(other.0, (f64::from(leader.0) * 0.8).round() as u8);
        assert_ne!(leader.1, other.1);
        assert_eq!(leader.2, other.2);
        z.r.throttles.remove(&14);
        z.run(1.0);
        assert!(z.said("Fault"));
        assert_eq!(slot(&z, 11).0, 1);
        assert!(!z.r.locks.is_empty(), "its sections stay locked");
    }

    #[test]
    fn stop_everything() {
        let mut z = double();
        z.command("acquire 11").unwrap();
        z.run(1.0);
        z.command("speed 11 50").unwrap();
        z.run(1.0);
        z.command("stop").unwrap();
        z.run(1.0);
        assert!(slot(&z, 11).0 < 2 && slot(&z, 14).0 < 2);
        z.command("speed 11 50").unwrap();
        z.run(1.0);
        z.panel = false;
        z.run(8.0);
        assert!(slot(&z, 11).0 < 2 && slot(&z, 14).0 < 2);
    }
}
