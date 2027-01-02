//! Where each locomotive is, only for its name on the plan. Sensors tell that a section is
//! occupied, not by whom. The program therefore starts from a place that it knows, and follows
//! which locomotive was moving next to a section that has just been occupied.
//!
//! It may be wrong, for example when somebody lifts a locomotive off the track. Routes, the
//! interlocking and automatic operation must never use it.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use super::automation::Stage;
use super::positions::Facing;
use super::{json_list, Controller};
use crate::lang::pick;
use crate::plan::Plan;
use crate::simulator::World;
use crate::tr;

/// A shorter "free" may be only a bad contact.
const GONE: Duration = Duration::from_secs(4);
/// A locomotive rolls on for a while after the command to stop.
const ROLLS: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Trust {
    /// By the user, by automatic operation, or followed from there.
    Told,
    /// Something stands on the home track of its timetable, so it is probably this train.
    Guessed,
    /// From the last run of the program.
    Old,
    /// It may have been another one.
    Doubted,
}

struct Place {
    sensor: u16,
    /// Since when the sensor has not seen anything there.
    free: Option<Instant>,
}

struct Known {
    /// The latest one is the last. Empty = the user has said that it is not on the layout.
    places: Vec<Place>,
    trust: Trust,
    /// Nothing is seen in the only place left.
    lost: bool,
}

impl Known {
    fn new(sensors: impl IntoIterator<Item = u16>, trust: Trust) -> Self {
        let sensors = sensors.into_iter();
        Known {
            places: sensors.map(|sensor| Place { sensor, free: None }).collect(),
            trust,
            lost: false,
        }
    }

    fn is_in(&self, sensor: u16) -> bool {
        self.places.iter().any(|p| p.sensor == sensor)
    }

    /// The section with its front, as far as it is known.
    fn front(&self) -> Option<u16> {
        let seen = self.places.iter().rev().find(|p| p.free.is_none());
        seen.or(self.places.last()).map(|p| p.sensor)
    }
}

#[derive(Default)]
pub(super) struct Whereabouts {
    known: BTreeMap<u16, Known>,
    /// Sensors as they were in the last step.
    before: BTreeMap<u16, bool>,
    moved: BTreeMap<u16, Instant>,
}

impl Controller {
    /// Automatic operation knows where this train is.
    fn is_followed(&self, address: u16) -> bool {
        let run = self.auto.runs.get(&address);
        run.is_some_and(|r| !matches!(r.stage, Stage::Faulty(_)) && self.known_section(r).is_some())
    }

    fn moves(&self, address: u16) -> bool {
        let ours = self.throttles.get(&address).is_some_and(|l| l.speed > 0);
        let mut slots = self.state.slots.values();
        ours || slots.any(|l| l.address == Some(address) && l.speed > 1)
    }

    /// Sensors of the sections next to this one, also over a turntable as it stands now.
    fn next_to(&self, now: Instant, sensor: u16) -> BTreeSet<u16> {
        let tables = || self.plan.turntables.iter().enumerate();
        let with = |s: &usize| self.sensor(*s) == Some(sensor);
        let all = 0..self.plan.sections.len();
        let mut open: Vec<usize> = all.filter(with).collect();
        let mut found = BTreeSet::new();
        for (i, _) in tables().filter(|(_, t)| t.sensor == Some(sensor)) {
            for s in self.at_bridge(now, i) {
                match self.sensor(s) {
                    Some(x) => drop(found.insert(x)),
                    None => open.push(s),
                }
            }
        }
        let mut seen: BTreeSet<usize> = open.iter().copied().collect();
        while let Some(s) = open.pop() {
            for (i, t) in tables() {
                if self.at_bridge(now, i).contains(&s) {
                    found.extend(t.sensor);
                }
            }
            for n in self.tracks.next_sections(s) {
                match self.sensor(n) {
                    Some(x) => drop(found.insert(x)),
                    // nobody sees a train there, it turns up only behind it
                    None if seen.insert(n) => open.push(n),
                    None => {}
                }
            }
        }
        found.remove(&sensor);
        found
    }

    pub(super) fn whereabouts_step(&mut self, now: Instant) {
        let mut w = std::mem::take(&mut self.whereabouts);
        let before = std::mem::take(&mut w.before);
        if !self.detection_valid(now) {
            let places = w.known.values_mut().flat_map(|k| &mut k.places);
            places.for_each(|p| p.free = None);
            self.whereabouts = w;
            return;
        }
        let sensors = self.state.sensors.iter();
        w.before = sensors
            .filter_map(|(a, s)| Some((*a, s.occupied?)))
            .collect();
        for &a in w.known.keys().filter(|a| self.moves(**a)) {
            w.moved.insert(a, now);
        }
        for r in self
            .auto
            .runs
            .values()
            .filter(|r| self.is_followed(r.address))
        {
            let here = self.known_section(r).and_then(|s| self.sensor(s));
            let behind = r.leaving.iter().filter_map(|&s| self.sensor(s));
            let behind = behind.filter(|&s| Some(s) != here && w.before.get(&s) == Some(&true));
            let places: Vec<u16> = behind.chain(here).collect();
            w.known.insert(r.address, Known::new(places, Trust::Told));
        }
        let entered = w
            .before
            .iter()
            .filter(|(a, o)| **o && before.get(a) == Some(&false));
        let mut entered: Vec<u16> = entered.map(|x| *x.0).collect();
        // one that entered two sections at once is found next to the second one later
        for _ in 0..2 {
            entered.retain(|&s| !self.entered(now, &mut w, s));
        }
        self.left(now, &mut w);
        self.guess_homes(&mut w);
        self.whereabouts = w;
    }

    /// Who has come there? False = nobody known.
    fn entered(&self, now: Instant, w: &mut Whereabouts, sensor: u16) -> bool {
        // only a bad contact
        if w.known.values().any(|k| k.is_in(sensor) && !k.lost) {
            return true;
        }
        let section = self.plan.section_with(sensor);
        let section = section.and_then(|s| self.tracks.section(s));
        let owner = section.and_then(|s| self.owned_by_other(s, None).or(self.route_train(s)));
        if owner.is_some_and(|a| self.automated(a)) {
            w.known.retain(|_, k| !k.is_in(sensor));
            return true;
        }
        let near = self.next_to(now, sensor);
        let lately = |a: &u16| w.moved.get(a).is_some_and(|&t| now - t < ROLLS);
        let who: Vec<u16> = w
            .known
            .iter()
            .filter(|(a, k)| {
                !self.is_followed(**a) && lately(a) && near.iter().any(|&s| k.is_in(s))
            })
            .map(|x| *x.0)
            .collect();
        match who[..] {
            [] => return false,
            [a] => {
                // whoever was thought to be there has been taken away
                w.known.retain(|&x, k| x == a || !k.is_in(sensor));
                let place = Place { sensor, free: None };
                w.known.entry(a).and_modify(|k| {
                    k.places.retain(|p| p.sensor != sensor);
                    k.places.push(place);
                    k.lost = false;
                });
            }
            _ => {
                for a in who {
                    w.known.entry(a).and_modify(|k| k.trust = Trust::Doubted);
                }
            }
        }
        true
    }

    /// Leaves out the sections that locomotives have left.
    fn left(&self, now: Instant, w: &mut Whereabouts) {
        let mut forgotten = vec![];
        for (&a, k) in w.known.iter_mut().filter(|(a, _)| !self.is_followed(**a)) {
            for p in &mut k.places {
                match w.before.get(&p.sensor) {
                    Some(false) => drop(p.free.get_or_insert(now)),
                    _ => p.free = None,
                }
            }
            let gone = |p: &Place| p.free.is_some_and(|t| now - t >= GONE);
            if k.places.is_empty() || !k.places.iter().all(gone) {
                k.places.retain(|p| !gone(p));
                k.lost = false;
                continue;
            }
            if k.lost {
                continue;
            }
            // Did it join something that stands next to it? Then no sensor has changed there.
            let last = k.places.pop().expect("it was somewhere");
            let moved = w.moved.get(&a).zip(last.free);
            let moved = moved.is_some_and(|(&m, free)| m + ROLLS > free);
            let near = self.next_to(now, last.sensor);
            let near: Vec<u16> = near
                .into_iter()
                .filter(|s| w.before.get(s) == Some(&true))
                .collect();
            match near[..] {
                [s] if moved => *k = Known::new([s], Trust::Doubted),
                _ if k.trust == Trust::Told => {
                    k.places = vec![last];
                    k.lost = true;
                }
                _ => forgotten.push(a),
            }
        }
        w.known.retain(|a, _| !forgotten.contains(a));
    }

    /// Something stands on the home track of a train about which nothing is known yet.
    fn guess_homes(&self, w: &mut Whereabouts) {
        let mut homes: BTreeMap<u16, Vec<u16>> = BTreeMap::new();
        for t in &self.plan.trains {
            let unknown = !w.known.contains_key(&t.address)
                && !self.auto.runs.contains_key(&t.address)
                && !self.is_offered(t.address);
            if let (true, Some(home)) = (unknown, home_of(&self.plan, t.address)) {
                homes.entry(home).or_default().push(t.address);
            }
        }
        for (home, trains) in homes {
            let taken = w.known.values().any(|k| k.is_in(home) && !k.lost);
            if let ([a], false, Some(true)) = (&trains[..], taken, w.before.get(&home)) {
                w.known.insert(*a, Known::new([home], Trust::Guessed));
            }
        }
    }

    // ------------------------------------------------------------ what the user says

    /// The user says where a locomotive stands, see `put_at`. In the simulator it is really taken off
    /// the layout or put on the track. None = it is another command.
    pub fn put_simulated(&mut self, world: &mut World, text: &str) -> Option<Result<(), String>> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let ["stands", a, sensor] = words[..] else {
            return None;
        };
        let (a, sensor) = (a.parse().ok()?, sensor.parse().ok()?);
        Some(self.put_in(world, a, sensor))
    }

    fn put_in(&mut self, world: &mut World, a: u16, sensor: u16) -> Result<(), String> {
        self.may_control()?;
        self.can_put(a, sensor)?;
        if self.moves(a) {
            return Err(tr!(
                "{} is moving, stop it first",
                "{} jede, nejdřív vlak zastavte",
                "{} fährt, halten Sie den Zug zuerst an",
                self.train_name(a)
            ));
        }
        world.put(a, sensor)?;
        self.know(a, sensor);
        let places = world.places().into_iter();
        self.trains_placed(places.filter(|p| p.0 == a).collect());
        Ok(())
    }

    fn can_put(&self, a: u16, sensor: u16) -> Result<(), String> {
        self.can_drive(a)?;
        let name = self.train_name(a);
        if !self.plan.locomotives.iter().any(|l| l.address == a) {
            return Err(tr!(
                "{name} is not among the locomotives",
                "{name} není mezi lokomotivami",
                "{name} ist nicht unter den Loks"
            ));
        }
        if self.is_followed(a) || self.is_offered(a) {
            return Err(tr!(
                "automatic operation keeps the place of {name}",
                "polohu {name} si pamatuje automatický provoz",
                "den Standort von {name} merkt sich der Automatikbetrieb"
            ));
        }
        if sensor != 0 && !has_sensor(&self.plan, sensor) {
            return Err(tr!(
                "sensor {sensor} is not in the plan",
                "snímač {sensor} není v plánu",
                "Melder {sensor} ist nicht im Gleisplan"
            ));
        }
        Ok(())
    }

    /// The user says where a locomotive stands; 0 = it is not on the layout.
    pub(super) fn put_at(&mut self, now: Instant, a: u16, sensor: u16) -> Result<(), String> {
        self.can_put(a, sensor)?;
        let seen = self.state.sensors.get(&sensor).and_then(|s| s.occupied);
        if seen == Some(false) && self.detection_valid(now) {
            return Err(pick(
                "the sensor of this track does not see anything there",
                "snímač téhle koleje tam nic nevidí",
                "der Melder dieses Gleises sieht dort nichts",
            )
            .into());
        }
        self.know(a, sensor);
        Ok(())
    }

    fn know(&mut self, a: u16, sensor: u16) {
        self.forget_arrival(a);
        let known = &mut self.whereabouts.known;
        if sensor == 0 {
            known.insert(a, Known::new([], Trust::Told));
            // it may come back turned round
            self.memory.facing.remove(&a);
            return;
        }
        // two may stand on one track, but the user knows better than a guess
        known.retain(|_, k| !k.is_in(sensor) || k.trust == Trust::Told && !k.lost);
        known.insert(a, Known::new([sensor], Trust::Told));
    }

    /// The simulator has put its trains there: address, sensor and whether the front points left.
    pub fn trains_placed(&mut self, places: Vec<(u16, u16, bool)>) {
        for (a, sensor, left) in places {
            if !self.is_followed(a) {
                self.memory.facing.insert(a, Facing { sensor, left });
                let place = Known::new([sensor], Trust::Told);
                self.whereabouts.known.insert(a, place);
            }
        }
    }

    pub(super) fn forget_whereabouts(&mut self, only: Option<u16>) {
        let other = |a: &u16| only.is_some_and(|x| x != *a);
        self.whereabouts.known.retain(|a, _| other(a));
    }

    // ------------------------------------------------------------ storing

    pub(super) fn whereabouts_to_store(&self) -> BTreeMap<u16, Vec<u16>> {
        let known = self.whereabouts.known.iter();
        let known = known.filter(|(_, k)| k.trust != Trust::Guessed);
        known
            .map(|(a, k)| (*a, k.places.iter().map(|p| p.sensor).collect()))
            .collect()
    }

    pub(super) fn restore_whereabouts(&mut self, stored: &BTreeMap<u16, Vec<u16>>) {
        for (&a, places) in stored {
            // a train at home is recognized again
            if places.len() == 1 && home_of(&self.plan, a) == Some(places[0]) {
                continue;
            }
            let trust = if places.is_empty() {
                Trust::Told
            } else {
                Trust::Old
            };
            let place = Known::new(places.iter().copied(), trust);
            self.whereabouts.known.insert(a, place);
        }
        self.whereabouts_follow();
    }

    /// Leaves out what the plan does not have.
    pub(super) fn whereabouts_follow(&mut self) {
        let plan = &self.plan;
        self.whereabouts.known.retain(|&a, k| {
            let known = k.places.is_empty();
            k.places.retain(|p| has_sensor(plan, p.sensor));
            let exists = plan.locomotives.iter().any(|l| l.address == a)
                || plan.trains.iter().any(|t| t.address == a);
            exists && plan.leader_of(a).is_none() && (known || !k.places.is_empty())
        });
    }

    /// Those that automatic operation does not follow: address, sensor, whether it is sure.
    pub(super) fn whereabouts_json(&self) -> String {
        let known = self.whereabouts.known.iter();
        let shown = known.filter(|(a, _)| !self.is_followed(**a) && !self.is_offered(**a));
        json_list(shown.filter_map(|(a, k)| {
            let sure = matches!(k.trust, Trust::Told | Trust::Guessed) && !k.lost;
            Some(format!("[{a},{},{sure}]", k.front()?))
        }))
    }
}

fn has_sensor(plan: &Plan, sensor: u16) -> bool {
    let mut tables = plan.turntables.iter();
    plan.section_with(sensor).is_some() || tables.any(|t| t.sensor == Some(sensor))
}

/// Sensor of the track where the timetable of the train begins.
fn home_of(plan: &Plan, address: u16) -> Option<u16> {
    let train = plan.trains.iter().find(|t| t.address == address)?;
    Some(train.stops.first()?.tracks.first()?.sensor)
}

#[cfg(test)]
mod tests {
    use super::super::tests::Bench;
    use super::*;

    impl Bench {
        fn shown(&self) -> String {
            self.r.whereabouts_json()
        }

        fn drive(&mut self, a: u16, speed: u8) {
            self.command(&format!("acquire {a}")).unwrap();
            self.run(1.0);
            self.command(&format!("speed {a} {speed}")).unwrap();
        }
    }

    /// A line of sections 1 to 5 with two locomotives and nothing that reports by itself.
    fn line() -> Bench {
        use crate::plan::{Locomotive, Section};
        let sections = (1..=5u16).map(|i| {
            let x = f64::from(i) * 100.0;
            Section {
                sensor: Some(i),
                name: i.to_string(),
                lines: vec![vec![[x, 100.0], [x + 100.0, 100.0]]],
                ..Section::default()
            }
        });
        let locomotives = [(3, "A"), (4, "B")].map(|(address, name)| Locomotive {
            address,
            name: name.into(),
            train_number: String::new(),
            functions: vec![String::new(); 9],
            helpers: vec![],
            details: Default::default(),
            drive: None,
        });
        let plan = Plan {
            sections: sections.collect(),
            locomotives: locomotives.into(),
            ..Plan::default()
        };
        let mut z = Bench::on(plan, None);
        z.s.trains.clear();
        z.run(3.0);
        for i in 1..=5 {
            z.report(i, false);
        }
        z.run(5.0);
        z
    }

    #[test]
    fn follows_a_locomotive_driven_by_hand() {
        let mut z = line();
        assert_eq!(z.shown(), "");
        let e = z.command("stands 3 1").unwrap_err();
        assert!(e.contains("does not see"), "{e}");
        assert!(z
            .command("stands 3 9")
            .unwrap_err()
            .contains("not in the plan"));
        assert!(z.command("stands 7 1").unwrap_err().contains("not among"));
        z.report(1, true);
        z.command("stands 3 1").unwrap();
        assert_eq!(z.shown(), "[3,1,true]");
        // standing, so it is somebody else who has come next to it
        z.report(2, true);
        z.run(0.1);
        assert_eq!(z.shown(), "[3,1,true]");
        z.report(2, false);
        z.run(5.0);

        z.drive(3, 40);
        z.report(2, true);
        z.run(0.1);
        assert_eq!(z.shown(), "[3,2,true]");
        z.report(1, false);
        z.run(5.0);
        // a bad contact in the only section
        z.report(2, false);
        z.run(2.0);
        z.report(2, true);
        z.run(5.0);
        assert_eq!(z.shown(), "[3,2,true]");
        // not next to it
        z.report(4, true);
        z.run(0.1);
        assert_eq!(z.shown(), "[3,2,true]");
        z.command("speed 3 0").unwrap();
        z.run(5.0);
        // taken away; it is not known where
        z.report(2, false);
        z.run(3.0);
        assert_eq!(z.shown(), "[3,2,true]");
        z.run(2.0);
        assert_eq!(z.shown(), "[3,2,false]");
        z.command("stands 3 0").unwrap();
        assert_eq!(z.shown(), "");
    }

    #[test]
    fn doubts() {
        let mut z = line();
        z.report(1, true);
        z.report(3, true);
        z.command("stands 3 1").unwrap();
        z.command("stands 4 3").unwrap();
        z.drive(3, 40);
        z.drive(4, 40);
        z.report(2, true);
        z.run(0.1);
        assert_eq!(z.shown(), "[3,1,false],[4,3,false]");
        // the first one was it, now it stands with nothing else in its section
        z.report(1, false);
        z.run(5.0);
        assert_eq!(z.shown(), "[3,2,false],[4,3,false]");
        z.command("stands 3 2").unwrap();
        z.command("stands 4 3").unwrap();
        assert_eq!(z.shown(), "[3,2,true],[4,3,true]");
        // it comes to the other one, where no sensor changes
        z.command("speed 4 0").unwrap();
        z.report(2, false);
        z.run(5.0);
        assert_eq!(z.shown(), "[3,3,false],[4,3,true]");
    }

    #[test]
    fn without_power_nobody_moves() {
        let mut z = line();
        z.report(1, true);
        z.command("stands 3 1").unwrap();
        z.drive(3, 40);
        z.command("power 0").unwrap();
        z.report(1, false);
        z.run(10.0);
        assert_eq!(z.shown(), "[3,1,true]");
    }

    #[test]
    fn over_a_turntable() {
        let mut plan = Plan::with_turntable();
        plan.locomotives = line().r.plan().locomotives.clone();
        let mut z = Bench::on(plan, None);
        z.s.trains.clear();
        z.run(3.0);
        for i in 1..=4 {
            z.report(i, false);
        }
        z.run(5.0);
        z.report(1, true);
        z.command("stands 3 1").unwrap();
        z.command("turntable 0 0 0 1").unwrap();
        z.run(7.0);
        z.drive(3, 30);
        z.report(4, true);
        z.run(0.1);
        assert_eq!(z.shown(), "[3,4,true]");
        z.report(1, false);
        z.command("speed 3 0").unwrap();
        z.run(5.0);
        z.command("turntable 0 2 0").unwrap();
        z.run(7.0);
        z.command("speed 3 30").unwrap();
        // the bridge does not lead there
        z.report(2, true);
        z.run(0.1);
        assert_eq!(z.shown(), "[3,4,true]");
        z.report(3, true);
        z.run(0.1);
        assert_eq!(z.shown(), "[3,3,true]");
    }

    #[test]
    fn after_a_restart() {
        let mut z = line();
        z.report(1, true);
        z.report(3, true);
        z.command("stands 3 1").unwrap();
        z.command("stands 4 3").unwrap();
        z.run(1.0);
        let stored = z.r.positions().clone();
        assert_eq!(
            stored.whereabouts,
            BTreeMap::from([(3, vec![1]), (4, vec![3])])
        );
        let plan = z.r.plan().clone();
        z.r = Controller::new("test".into(), true, z.t);
        z.r.set_plan(plan);
        z.r.set_positions(stored);
        z.r.handle_event(z.wall(), z.t, &crate::lbserver::Event::Connected);
        z.run(3.0);
        z.report(1, true);
        z.report(3, false);
        z.run(6.0);
        // the other one is not there any more
        assert_eq!(z.shown(), "[3,1,false]");
    }

    /// A locomotive taken off the simulated layout leaves its track free, until it is put back.
    #[test]
    fn taken_off_the_simulated_layout() {
        let mut z = Bench::new();
        let stands = |z: &mut Bench, a: u16, sensor: u16| {
            let text = format!("stands {a} {sensor}");
            let result = z.r.put_simulated(&mut z.s, &text).unwrap();
            z.run(1.0);
            result
        };
        let occupied = |z: &Bench, sensor: u16| z.r.state.sensors[&sensor].occupied;
        assert!(z.r.put_simulated(&mut z.s, "power 1").is_none());
        let home = z.s.places().iter().find(|p| p.0 == 11).unwrap().1;
        let other = z.s.places().iter().find(|p| p.0 != 11).unwrap().1;
        assert_eq!(occupied(&z, home), Some(true));

        z.drive(11, 30);
        let e = stands(&mut z, 11, 0).unwrap_err();
        assert!(e.contains("stop it first"), "{e}");
        z.command("speed 11 0").unwrap();
        z.run(5.0);
        stands(&mut z, 11, 0).unwrap();
        assert!(z.s.sensors_under(11).is_empty());
        assert_eq!(occupied(&z, home), Some(false));
        assert!(!z.shown().contains("[11,"), "{}", z.shown());
        // neither a change of the plan nor a new start brings it back
        let plan = z.r.plan.clone();
        z.s.set_plan(&plan);
        let text = z.s.store();
        z.s.restore(&text).unwrap();
        z.run(1.0);
        assert!(z.s.sensors_under(11).is_empty());
        assert_eq!(occupied(&z, home), Some(false));

        let e = stands(&mut z, 11, other).unwrap_err();
        assert!(e.contains("stands on this track"), "{e}");
        stands(&mut z, 11, 29).unwrap();
        assert_eq!(z.s.sensors_under(11), [29]);
        assert_eq!(occupied(&z, 29), Some(true));
        assert!(z.shown().contains("[11,29,true]"), "{}", z.shown());
        // it can be moved to another track too
        stands(&mut z, 11, home).unwrap();
        assert_eq!(
            (occupied(&z, 29), occupied(&z, home)),
            (Some(false), Some(true))
        );

        stands(&mut z, 11, 0).unwrap();
        z.s.place_home();
        assert_eq!(z.s.sensors_under(11), [home]);
    }

    /// The name of a train stays when the user takes it over.
    #[test]
    fn after_automatic_operation() {
        let mut z = Bench::new();
        assert!(z.shown().contains("[9,"), "{}", z.shown());
        z.command("train 9 1").unwrap();
        z.run(2.0);
        assert!(!z.shown().contains("[9,"), "{}", z.shown());
        assert!(z.command("stands 9 5").unwrap_err().contains("automatic"));
        for _ in 0..600 {
            z.run(1.0);
            if matches!(z.r.auto.runs[&9].stage, Stage::Riding { .. }) && z.speed(9) > 0 {
                break;
            }
        }
        z.run(5.0);
        let here = z.r.known_section(&z.r.auto.runs[&9]).unwrap();
        let sensor = z.r.sensor(here).unwrap();
        z.command("train-take 9").unwrap();
        assert!(
            z.shown().contains(&format!("[9,{sensor},true]")),
            "{}",
            z.shown()
        );
    }
}
