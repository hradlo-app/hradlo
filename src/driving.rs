//! Speeds and stopping times of a locomotive. They belong to the locomotive, its timetable
//! and its journeys take them from there.
//!
//! A timetable in the file has a copy of them. Plans of older versions have only this copy,
//! so the locomotive takes over what it does not know yet, and those versions can still open
//! the new plans. Where both know something, the locomotive is right.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::plan::{Plan, Side, Train};
use crate::routes::{Route, Tracks};
use crate::trips::Trip;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Drive {
    /// Percent of full speed in stations and on the open line.
    pub station_speed: u8,
    pub line_speed: u8,
    /// At the station speed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stops: Vec<Stopping>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Stopping {
    pub sensor: u16,
    /// The side from which the train comes, as seen on the plan.
    pub from: Side,
    /// Seconds from entering the track until the train has to stand.
    pub time: f64,
    /// An older timetable had two times for this. The shorter one counts until the user
    /// chooses, a train that stops too soon is safer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other: Option<f64>,
}

/// The speed and the stopping times at it: sensor, side, seconds.
pub type Times = (u8, Vec<(u16, Side, f64)>);
/// A stop of a timetable, the sensor of its track and the sides from which the train comes.
pub type Arrivals = BTreeMap<(usize, u16), BTreeSet<Side>>;

impl Drive {
    pub fn time(&self, sensor: u16, from: Side) -> Option<f64> {
        let mut all = self.stops.iter();
        let stop = all.find(|s| (s.sensor, s.from) == (sensor, from))?;
        Some(stop.time)
    }

    /// The shortest time of those from both sides.
    pub fn shortest(&self, sensor: u16) -> Option<f64> {
        let all = self.stops.iter().filter(|s| s.sensor == sensor);
        all.map(|s| s.time).min_by(f64::total_cmp)
    }

    pub fn is_valid(&self) -> bool {
        let speed = 1..=100;
        let time = |t: f64| (0.0..=300.0).contains(&t);
        let keys: BTreeSet<_> = self.stops.iter().map(|s| (s.sensor, s.from)).collect();
        speed.contains(&self.station_speed)
            && speed.contains(&self.line_speed)
            && keys.len() == self.stops.len()
            && self
                .stops
                .iter()
                .all(|s| s.from != Side::Any && time(s.time) && s.other.is_none_or(time))
    }

    /// Takes over the times of the timetable that are not known yet.
    fn adopt(&mut self, train: &Train, arrivals: &Arrivals) {
        let known = self.stops.len();
        for (i, track) in tracks(train) {
            for &from in arrivals.get(&(i, track.0)).into_iter().flatten() {
                let same = |s: &Stopping| (s.sensor, s.from) == (track.0, from);
                match self.stops.iter().position(same) {
                    None => self.stops.push(Stopping {
                        sensor: track.0,
                        from,
                        time: track.1,
                        other: None,
                    }),
                    // the timetable itself has two times
                    Some(k) if k >= known && (self.stops[k].time - track.1).abs() > 0.05 => {
                        let s = &mut self.stops[k];
                        let longest = s.other.unwrap_or(s.time).max(track.1);
                        (s.time, s.other) = (s.time.min(track.1), Some(longest));
                    }
                    Some(_) => {}
                }
            }
        }
    }

    fn give(&self, train: &mut Train, arrivals: &Arrivals) {
        (train.station_speed, train.line_speed) = (self.station_speed, self.line_speed);
        for (i, stop) in train.stops.iter_mut().enumerate() {
            for t in &mut stop.tracks {
                let from = arrivals.get(&(i, t.sensor)).into_iter().flatten();
                let times = from.filter_map(|&from| self.time(t.sensor, from));
                t.time = times.min_by(f64::total_cmp).unwrap_or(t.time);
            }
        }
    }
}

/// Stops with sensors and times of their tracks.
fn tracks(train: &Train) -> impl Iterator<Item = (usize, (u16, f64))> + '_ {
    let stops = train.stops.iter().enumerate();
    stops.flat_map(|(i, s)| s.tracks.iter().map(move |t| (i, (t.sensor, t.time))))
}

impl Plan {
    pub fn drive(&self, address: u16) -> Option<&Drive> {
        let l = self.locomotives.iter().find(|l| l.address == address)?;
        l.drive.as_ref()
    }

    /// Locomotives take over what only their timetables know, and timetables get the values
    /// of their locomotives.
    pub fn with_drives(mut self) -> Plan {
        if self.trains.is_empty() {
            return self;
        }
        let whole = self.clone().with_track_ends();
        let tracks = Tracks::new(&whole);
        for train in &mut self.trains {
            let mut all = self.locomotives.iter_mut();
            let Some(l) = all.find(|l| l.address == train.address) else {
                continue;
            };
            // without a way nobody knows from where it comes, its times stay as they are
            let trip = Trip::new(train, &whole, &tracks).unwrap_or_default();
            let arrivals = trip.arrivals(&whole, &tracks);
            let drive = l.drive.get_or_insert_with(|| Drive {
                station_speed: train.station_speed,
                line_speed: train.line_speed,
                stops: vec![],
            });
            drive.adopt(train, &arrivals);
            drive.give(train, &arrivals);
        }
        self
    }

    /// Without its own values the ones in the timetable of the locomotive.
    pub fn stopping_times(&self, address: u16) -> Option<Times> {
        if let Some(d) = self.drive(address) {
            let all = d.stops.iter().map(|s| (s.sensor, s.from, s.time));
            return Some((d.station_speed, all.collect()));
        }
        let train = self.trains.iter().find(|t| t.address == address)?;
        let all = tracks(train).map(|(_, (sensor, time))| (sensor, Side::Any, time));
        Some((train.station_speed, all.collect()))
    }
}

impl Trip {
    pub fn arrivals(&self, plan: &Plan, tracks: &Tracks) -> Arrivals {
        let mut out = Arrivals::new();
        for m in self.nodes.iter().flat_map(|n| &n.moves) {
            let to = &self.nodes[m.to];
            let sensor = plan.sections[to.section].sensor.filter(|_| to.standing);
            if let Some(sensor) = sensor {
                let from = tracks.comes_from(&tracks.routes[m.route], plan);
                out.entry((to.stop, sensor)).or_default().insert(from);
            }
        }
        out
    }
}

impl Tracks {
    /// The side from which a train comes to the end of the route. A return loop turns it.
    pub fn comes_from(&self, route: &Route, plan: &Plan) -> Side {
        let back = || self.routes.iter().find(|r| r.start == route.target);
        let left = match route.end_signal {
            Some(s) => plan.signals[s].left,
            // a dead end, all routes lead back
            None => match back() {
                Some(r) => !plan.signals[r.signal].left,
                None => plan.signals[route.signal].left,
            },
        };
        if left {
            Side::Right
        } else {
            Side::Left
        }
    }

    /// Sides from which a train can come to the tracks, by their sensors.
    pub fn sides(&self, plan: &Plan) -> BTreeMap<u16, BTreeSet<Side>> {
        let mut out: BTreeMap<u16, BTreeSet<Side>> = BTreeMap::new();
        for r in self.routes.iter().filter(|r| !r.early) {
            if let Some(sensor) = plan.sections[r.target].sensor {
                let sides = out.entry(sensor).or_default();
                sides.insert(self.comes_from(r, plan));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loco(plan: &mut Plan, address: u16) -> &mut Drive {
        let mut all = plan.locomotives.iter_mut();
        let l = all.find(|l| l.address == address).unwrap();
        l.drive.as_mut().unwrap()
    }

    fn train(plan: &mut Plan, address: u16) -> &mut Train {
        let mut all = plan.trains.iter_mut();
        all.find(|t| t.address == address).unwrap()
    }

    /// Nothing may change for the trains of an older plan, and every time has to be found.
    #[test]
    fn locomotives_take_over_their_timetables() {
        for mut old in [Plan::test(), crate::profiles::example()] {
            old.locomotives.iter_mut().for_each(|l| l.drive = None);
            let new = old.clone().with_drives();
            assert_eq!(new.validate_all(), Ok(()));
            assert_eq!(new.clone().with_drives(), new);
            assert_eq!(Plan::from_json(&new.json()).unwrap(), new);
            for (a, b) in old.trains.iter().zip(&new.trains) {
                let d = new.drive(a.address).unwrap();
                assert_eq!(a.station_speed, d.station_speed);
                assert_eq!(a.line_speed, b.line_speed);
                for ((_, a), (_, b)) in tracks(a).zip(tracks(b)) {
                    let doubt = d.stops.iter().any(|s| s.sensor == a.0 && s.other.is_some());
                    assert!(a == b || doubt && b.1 < a.1, "{a:?} {b:?}");
                    assert!(d.shortest(a.0).is_some());
                }
            }
        }
    }

    #[test]
    fn times_differ_by_the_side() {
        let plan = Plan::test().with_drives();
        // Dubová from both sides
        let d = plan.drive(1).unwrap();
        let both = |sensor| [Side::Left, Side::Right].map(|from| d.time(sensor, from));
        let mut times = both(14);
        times.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(times, [Some(2.2), Some(3.0)]);
        // a dead end only from one
        assert_eq!(both(39).iter().flatten().count(), 1);
    }

    #[test]
    fn the_locomotive_is_right() {
        let mut plan = Plan::test().with_drives();
        let d = loco(&mut plan, 11);
        (d.station_speed, d.stops[0].time) = (55, 9.5);
        let sensor = d.stops[0].sensor;
        // a timetable changed by an older version does not count
        train(&mut plan, 11).line_speed = 5;
        let mut plan = plan.with_drives();
        let t = train(&mut plan, 11);
        assert_eq!((t.station_speed, t.line_speed), (55, 65));
        assert!(tracks(t).any(|(_, k)| k == (sensor, 9.5)));
        // a track that is new in the timetable
        loco(&mut plan, 11).stops.remove(0);
        let plan = plan.with_drives();
        assert_eq!(plan.drive(11).unwrap().shortest(sensor), Some(9.5));
    }

    #[test]
    fn two_times_in_one_timetable() {
        let mut plan = Plan::test();
        let t = train(&mut plan, 11);
        let mut again = t.stops.clone();
        again.iter_mut().for_each(|s| s.tracks[0].time += 2.0);
        let time = t.stops[1].tracks[0].time;
        t.stops.extend(again);
        let plan = plan.with_drives();
        let d = plan.drive(11).unwrap();
        let sensor =
            plan.trains.iter().find(|t| t.address == 11).unwrap().stops[1].tracks[0].sensor;
        let s = d.stops.iter().find(|s| s.sensor == sensor).unwrap();
        assert_eq!((s.time, s.other), (time, Some(time + 2.0)));
        assert_eq!(plan.clone().with_drives(), plan);
    }

    #[test]
    fn timetable_without_a_way_keeps_its_times() {
        let mut plan = Plan::test();
        train(&mut plan, 11).stops[1].tracks[0].sensor = 999;
        let mut new = plan.clone().with_drives();
        let stops = |p: &mut Plan| train(p, 11).stops.clone();
        assert_eq!(stops(&mut new), stops(&mut plan));
        assert_eq!(new.drive(11).unwrap().stops, []);
    }

    #[test]
    fn wrong_values() {
        let good = Plan::test().with_drives().drive(11).unwrap().clone();
        assert!(good.is_valid());
        for change in [
            |d: &mut Drive| d.station_speed = 0,
            |d: &mut Drive| d.line_speed = 101,
            |d: &mut Drive| d.stops[0].time = -1.0,
            |d: &mut Drive| d.stops[0].other = Some(f64::NAN),
            |d: &mut Drive| d.stops[0].from = Side::Any,
            |d: &mut Drive| d.stops.push(d.stops[0].clone()),
        ] {
            let mut d = good.clone();
            change(&mut d);
            assert!(!d.is_valid(), "{d:?}");
        }
    }
}
