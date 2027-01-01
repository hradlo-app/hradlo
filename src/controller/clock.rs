//! Model time, departures by the clock, and the departure board.
//!
//! Model time runs faster than the real one and only while the trains can move:
//! a pause or a power cut makes nobody late. It is stored together with the
//! places of the trains, so it goes on after the program is started again.
//!
//! A timetable repeats regularly. A stop with a departure at 6:20 in a timetable
//! repeated every 60 minutes therefore means 6:20, 7:20, 8:20 and so on.

use crate::tr;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use super::automation::{Run, Stage};
use super::{json_list, text_json, Controller};
use crate::encode::{self, Inner};
use crate::plan::{Stop, Train};
use crate::trips::Node;

const DAY: f64 = 24.0 * 3600.0;
/// A train in the station that leaves within this time blinks on the board, in seconds of
/// the model time.
const SOON: f64 = 120.0;
/// Rows of one train on the board with departures by the clock.
const ROWS: usize = 4;
/// Seconds in one section, for a ride that has not been measured yet.
const SECTION_RIDE: f64 = 5.0;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Clock {
    /// Seconds since the midnight of the first day; grows over the days.
    pub time: f64,
    /// How many times faster than the real time.
    pub rate: u16,
    /// Not stopped by the user.
    pub running: bool,
}

/// The fastest model time.
pub(super) const MAX_RATE: u16 = 10;

impl Default for Clock {
    fn default() -> Self {
        Clock {
            time: 6.0 * 3600.0,
            rate: 6,
            running: true,
        }
    }
}

impl Clock {
    /// Stored values may be damaged, and older versions allowed a faster clock.
    pub(super) fn checked(self) -> Self {
        if self.time.is_finite() && self.time >= 0.0 && self.rate >= 1 {
            Clock {
                rate: self.rate.min(MAX_RATE),
                ..self
            }
        } else {
            Clock::default()
        }
    }

    /// Passes real seconds in which the trains could move.
    pub(super) fn advance(&mut self, seconds: f64) {
        if self.running {
            self.time += seconds * f64::from(self.rate);
        }
    }
}

/// Minute of the day.
fn minute(time: f64) -> u32 {
    (time.rem_euclid(DAY) / 60.0) as u32
}

pub(super) fn time_text(time: f64) -> String {
    let m = minute(time);
    format!("{}:{:02}", m / 60, m % 60)
}

/// The first departure after the `last` one, or from now on. A train late by a
/// whole period takes over the next departure instead of being late forever.
fn next_departure(departs: u16, every: u16, last: Option<f64>, now: f64) -> f64 {
    let (first, period) = (f64::from(departs) * 60.0, f64::from(every) * 60.0);
    let after = last.map_or(now, |l| l + 1.0);
    let time = first + ((after - first) / period).ceil() * period;
    time + ((now - time) / period).floor().max(0.0) * period
}

/// `Lipová 5bK` -> station and track.
fn split_name(name: &str) -> (&str, &str) {
    match name.rsplit_once(' ') {
        Some((station, track)) if track.contains(|c: char| c.is_ascii_digit()) => (station, track),
        _ => (name, ""),
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Departure {
    address: u16,
    /// The stop in the timetable of the train.
    stop: usize,
    station: String,
    /// None = not known yet, the train may use more of them.
    track: Option<String>,
    to: String,
    via: Vec<String>,
    time: f64,
    delay: u32,
    /// The train stands there already.
    here: bool,
    /// The stop has no departure by the clock, the time is only an estimate.
    about: bool,
}

impl Controller {
    // ------------------------------------------------------------ user commands

    pub(super) fn set_time(&mut self, hour: u16, minute: u16) {
        let midnight = (self.clock.time / DAY).floor() * DAY;
        self.clock.time = midnight + f64::from(hour) * 3600.0 + f64::from(minute) * 60.0;
        // nobody is late because of that
        self.change_runs(|z, run| z.reschedule(run));
    }

    // ------------------------------------------------------------ for the automatic operation

    /// The stop has a departure by the clock.
    fn by_clock(train: &Train, node: &Node) -> bool {
        node.standing && train.stops[node.stop].departs.is_some()
    }

    /// The train has come to a stop: finds the departure for which it waits.
    pub(super) fn set_due(&self, run: &mut Run) {
        let stop = &run.train.stops[run.place().stop];
        if let Some(departs) = stop.departs.filter(|_| run.place().standing) {
            let every = run.train.every;
            run.due = Some(next_departure(departs, every, run.due, self.clock.time));
        }
    }

    /// Forgets the departures planned so far; the time or the timetable has changed.
    pub(super) fn reschedule(&self, run: &mut Run) {
        run.due = None;
        run.delay = 0;
        let waits = matches!(run.stage, Stage::Standing { .. } | Stage::Asking { .. });
        if waits && Self::by_clock(&run.train, run.place()) {
            self.set_due(run);
            if let Stage::Asking { .. } = run.stage {
                let until = self.auto_clock();
                run.stage = Stage::Standing { until };
            }
        }
    }

    /// Real seconds until the departure from the node; zero if nothing prevents it.
    pub(super) fn until_due(&self, run: &Run, node: &Node) -> f64 {
        match run.due.filter(|_| Self::by_clock(&run.train, node)) {
            Some(due) if due > self.clock.time => {
                if self.clock.running {
                    (due - self.clock.time) / f64::from(self.clock.rate)
                } else {
                    f64::INFINITY
                }
            }
            _ => 0.0,
        }
    }

    fn late(&self, due: f64) -> u32 {
        ((self.clock.time - due) / 60.0).max(0.0) as u32
    }

    /// The train is just leaving its last node.
    pub(super) fn note_delay(&self, run: &mut Run) {
        if Self::by_clock(&run.train, run.origin()) {
            run.delay = run.due.map_or(0, |due| self.late(due));
        }
    }

    /// The train has just come to its next stop: remembers how long the ride took.
    pub(super) fn note_ride(&mut self, run: &mut Run) {
        let Some(left) = run.left.take().filter(|_| run.journey.is_none()) else {
            return;
        };
        let took = self.auto_clock() - left;
        let ride = Self::ride_key(&run.train, run.origin().stop);
        let known = self.auto.rides.entry(ride).or_insert(took);
        *known = (*known + took) / 2.0;
    }

    fn ride_key(train: &Train, stop: usize) -> (u16, u16, u16) {
        let sensor = |k: usize| train.stops[k % train.stops.len()].tracks[0].sensor;
        (train.address, sensor(stop), sensor(stop + 1))
    }

    /// Seconds from leaving the stop to the arrival at the next one.
    fn usual_ride(&self, run: &Run, stop: usize) -> f64 {
        if let Some(&known) = self.auto.rides.get(&Self::ride_key(&run.train, stop)) {
            return known;
        }
        let nodes = &run.trip.nodes;
        let mut node = nodes.iter().find(|n| n.standing && n.stop == stop);
        let mut sections = 0;
        for _ in 0..nodes.len() {
            let Some(m) = node.and_then(|n| n.moves.first()) else {
                break;
            };
            sections += m.sections.len();
            node = Some(&nodes[m.to]).filter(|n| !n.standing);
        }
        sections as f64 * SECTION_RIDE
    }

    /// Node where the train stands and from which it has not started yet.
    fn standing_at<'a>(&self, run: &'a Run) -> Option<&'a Node> {
        let node = match run.stage {
            Stage::Standing { .. } | Stage::Asking { .. } | Stage::Acquiring => run.place(),
            Stage::Setting { .. } => run.origin(),
            _ => return None,
        };
        Some(node).filter(|n| n.standing)
    }

    /// Minutes of model time.
    pub(super) fn delay(&self, run: &Run) -> u32 {
        match self.standing_at(run) {
            Some(n) if Self::by_clock(&run.train, n) => run.due.map_or(0, |due| self.late(due)),
            _ => run.delay,
        }
    }

    /// Minutes of its planned departure by the clock and of the real one, when it has left already.
    pub(super) fn departure(&self, address: u16) -> Option<(u32, Option<u32>)> {
        let run = self.auto.runs.get(&address)?;
        let due = run.due?;
        match self.standing_at(run) {
            Some(n) => Self::by_clock(&run.train, n).then(|| (minute(due), None)),
            None if Self::by_clock(&run.train, run.origin()) => {
                let real = due + f64::from(run.delay) * 60.0;
                Some((minute(due), Some(minute(real))))
            }
            None => None,
        }
    }

    /// The departure for which a standing train waits, if it is still to come.
    pub(super) fn waits_until(&self, run: &Run) -> Option<String> {
        let due = run
            .due
            .filter(|_| Self::by_clock(&run.train, run.place()))?;
        (due > self.clock.time).then(|| time_text(due))
    }

    // ------------------------------------------------------------ lights

    /// Tells the model time to a command station that passes it on to throttles and clocks.
    pub(super) fn tell_time(&mut self, now: Instant) {
        let minute = self.minute();
        let may = self.has_time() && self.in_control() && !self.programming_on_track();
        if may && self.told_minute != Some(minute) {
            self.told_minute = Some(minute);
            let rate = self.clock.rate as u8;
            self.enqueue(now, encode::inner(Inner::Time { minute, rate }));
        }
    }

    /// Turns lights with times on and off. Without the track power the modules may not
    /// hear it, so it waits.
    /// The minute of the day in model time.
    pub(super) fn minute(&self) -> u16 {
        minute(self.clock.time) as u16
    }

    pub(super) fn lights_by_clock(&mut self, now: Instant) {
        if self.state.power != Some(true) || self.programming_on_track() || !self.in_control() {
            return;
        }
        let minute = self.minute();
        let lights = self.plan.lights.iter();
        let wanted: BTreeMap<u16, bool> = lights
            .filter_map(|l| Some((l.address, l.shines_at(minute)?)))
            .collect();
        for (&address, &on) in &wanted {
            if self.lit.get(&address) != Some(&on) {
                self.set_light(now, address, on);
            }
        }
        self.lit = wanted;
    }

    // ------------------------------------------------------------ departure board

    fn station(&self, sensor: u16) -> String {
        let section = self.plan.section_with(sensor);
        let name = section.map_or("", |s| self.plan.sections[s].name.as_str());
        match split_name(name).0 {
            "" => tr!(
                "track without a name (sensor {sensor})",
                "kolej bez názvu (snímač {sensor})",
                "Gleis ohne Namen (Melder {sensor})"
            ),
            n => n.into(),
        }
    }

    /// Where a train goes from its stop: the last station before it would come to
    /// one for the second time, and the stations on the way.
    fn destination(&self, train: &Train, stop: usize, last_round: bool) -> (String, Vec<String>) {
        let station = |k: usize| self.station(train.stops[k].tracks[0].sensor);
        let from = station(stop);
        let mut way: Vec<String> = vec![];
        let n = train.stops.len();
        for k in (stop + 1..=stop + n).map(|k| k % n) {
            let s = station(k);
            let shunting = train.stops[k].shunting() && k > 0;
            if s == from && !way.is_empty() || way.contains(&s) && way.last() != Some(&s) {
                break;
            }
            if !shunting && s != from && way.last() != Some(&s) {
                way.push(s);
            }
            if k == 0 && last_round {
                break;
            }
        }
        let to = way.pop().unwrap_or(from);
        (to, way)
    }

    /// The board shows the stop: it has a departure by the clock, or the train goes from
    /// there to another station.
    fn on_board(&self, train: &Train, stop: usize) -> bool {
        let station = |s: &Stop| self.station(s.tracks[0].sensor);
        let from = &train.stops[stop];
        let mut after = train.stops[stop + 1..].iter().chain(&train.stops);
        from.departs.is_some()
            || !from.shunting()
                && after
                    .find(|s| !s.shunting())
                    .is_some_and(|s| station(s) != station(from))
    }

    fn departures_of(&self, run: &Run) -> Vec<Departure> {
        let train = &run.train;
        if train.stops.iter().all(|s| s.departs.is_none()) {
            return vec![];
        }
        let n = train.stops.len();
        let rate = f64::from(self.clock.rate);
        let shown: Vec<bool> = (0..n).map(|k| self.on_board(train, k)).collect();
        let here = self.standing_at(run);
        // the nearest stop: where the train stands, or where it is going
        let next = |node: &Node| match node.standing {
            true => node.stop,
            false => (node.stop + 1) % n,
        };
        let first = here.map_or_else(|| next(run.place()), |node| node.stop);
        let mut last = run.due;
        let mut out: Vec<Departure> = vec![];
        let mut timed = 0;
        // when the train can leave the stop, as far as it is known
        let ahead = match (&run.stage, here) {
            (Stage::Standing { until }, Some(_)) => until - self.auto_clock(),
            (_, Some(_)) => 0.0,
            _ => {
                let gone = run.left.map_or(0.0, |left| self.auto_clock() - left);
                let ride = self.usual_ride(run, (first + n - 1) % n);
                (ride - gone).max(0.0) + train.stops[first].wait
            }
        };
        let mut ready = self.clock.time + ahead.max(0.0) * rate;
        for i in 0..n * ROWS {
            let k = (first + i) % n;
            if k == 0 && !run.on {
                break;
            }
            let stop = &train.stops[k];
            if i > 0 {
                ready += (self.usual_ride(run, (k + n - 1) % n) + stop.wait) * rate;
            }
            let here = here.filter(|_| i == 0);
            let by_clock = stop.departs.map(|departs| match (here, run.due) {
                (Some(_), Some(due)) => due,
                _ => next_departure(departs, train.every, last, self.clock.time),
            });
            if let Some(time) = by_clock {
                last = Some(time);
                ready = ready.max(time);
            }
            if !shown[k] {
                continue;
            }
            let time = by_clock.unwrap_or(ready);
            let known = here.or(Some(run.place()).filter(|p| i == 0 && p.standing));
            let section = known.map(|p| p.section).or_else(|| match &stop.tracks[..] {
                [only] => self.plan.section_with(only.sensor),
                _ => None,
            });
            let track = section.map(|s| split_name(&self.plan.sections[s].name).1.to_string());
            let (to, via) = self.destination(train, k, !run.on);
            // the estimate has the delay in it already
            let delay = if by_clock.is_none() || timed > 0 {
                0
            } else if here.is_some() {
                self.delay(run)
            } else {
                self.delay(run).max(self.late(time))
            };
            out.push(Departure {
                address: run.address,
                stop: k,
                station: self.station(stop.tracks[0].sensor),
                track: track.filter(|t| !t.is_empty()),
                to,
                via,
                time,
                delay,
                here: here.is_some(),
                about: by_clock.is_none(),
            });
            timed += usize::from(by_clock.is_some());
            if timed == ROWS {
                break;
            }
        }
        out
    }

    /// When the train leaves the station that the user operates, for the row of the train
    /// there. Nothing for a train without departures by the clock, or one that only
    /// passes through.
    pub(super) fn departure_from(&self, run: &Run, station: usize) -> String {
        let of = |d: &Departure| {
            let sensor = run.train.stops[d.stop].tracks[0].sensor;
            let section = self.plan.section_with(sensor);
            section.and_then(|s| self.section_station(s)) == Some(station)
        };
        // a train that is only offered still stands in the station before
        let all = self.departures_of(run);
        let next = all.iter().find(|d| of(d) || !d.here);
        next.filter(|d| of(d)).map_or("null".into(), |d| {
            format!(
                "{{\"time\":{},\"delay\":{},\"about\":{}}}",
                minute(d.time),
                d.delay,
                d.about
            )
        })
    }

    /// Departures of the trains in traffic from all stations, the nearest first.
    fn departures(&self) -> Vec<Departure> {
        let runs = self.active_runs();
        let mut all: Vec<Departure> = runs.flat_map(|r| self.departures_of(r)).collect();
        all.sort_by(|a, b| a.time.total_cmp(&b.time).then(a.address.cmp(&b.address)));
        all
    }

    /// Everything the departure board shows.
    pub fn departures_json(&self) -> String {
        let timed = |t: &&Train| t.stops.iter().any(|s| s.departs.is_some());
        let mut stations = BTreeSet::new();
        for t in self.plan.trains.iter().filter(timed) {
            let shown = (0..t.stops.len()).filter(|&k| self.on_board(t, k));
            stations.extend(shown.map(|k| self.station(t.stops[k].tracks[0].sensor)));
        }
        // nobody leaves while the time stands
        let runs = self.clock.running && !self.time_held();
        let rows = self.departures().into_iter().map(|d| {
            let left = d.time + f64::from(d.delay) * 60.0 - self.clock.time;
            format!(
                "{{\"station\":{},\"time\":{},\"train\":{},\"to\":{},\"via\":[{}],\"track\":{},\
                 \"delay\":{},\"here\":{},\"about\":{},\"soon\":{}}}",
                text_json(&d.station),
                minute(d.time),
                text_json(&self.plan.train_label(d.address)),
                text_json(&d.to),
                json_list(d.via.iter().map(|s| text_json(s))),
                d.track.as_deref().map_or("null".into(), text_json),
                d.delay,
                d.here,
                d.about,
                runs && d.here && left <= SOON
            )
        });
        format!(
            "{{\"language\":\"{}\",\"clock\":{},\"stations\":[{}],\"rows\":[{}]}}",
            crate::lang::get().id(),
            self.clock_json(),
            json_list(stations.iter().map(|s| text_json(s))),
            json_list(rows)
        )
    }

    pub(super) fn clock_json(&self) -> String {
        format!(
            "{{\"minute\":{},\"rate\":{},\"running\":{},\"held\":{}}}",
            minute(self.clock.time),
            self.clock.rate,
            self.clock.running,
            self.time_held()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Bench;
    use super::*;
    use crate::plan::{Light, Plan};

    fn at(hour: u32, minute: u32) -> f64 {
        f64::from(hour * 3600 + minute * 60)
    }

    #[test]
    fn departures_repeat() {
        let next = |last, now| next_departure(380, 60, last, now); // 6:20
        assert_eq!(next(None, at(6, 0)), at(6, 20));
        assert_eq!(next(None, at(6, 20)), at(6, 20));
        assert_eq!(next(None, at(6, 21)), at(7, 20));
        assert_eq!(next(None, at(0, 0)), at(0, 20), "since midnight");
        // on time, a bit late and very late
        assert_eq!(next(Some(at(6, 20)), at(6, 50)), at(7, 20));
        assert_eq!(next(Some(at(6, 20)), at(7, 50)), at(7, 20));
        assert_eq!(next(Some(at(6, 20)), at(9, 30)), at(9, 20));
        // once a day, over midnight
        let day = next_departure(380, 1440, Some(at(6, 20)), at(23, 0));
        assert_eq!(day, at(30, 20));
        assert_eq!((minute(day), time_text(day)), (380, "6:20".into()));
    }

    /// Train 11 from Lipova 1 at 6:05 and from Bukova 1 at `back`, every hour.
    fn train_11(back: u16) -> Bench {
        let mut z = Bench::with(&[11]);
        let mut plan = z.r.plan().clone();
        let t = plan.trains.iter_mut().find(|t| t.address == 11).unwrap();
        assert_eq!((t.stops.len(), t.every), (2, 60));
        t.stops[0].departs = Some(365);
        t.stops[1].departs = Some(back);
        z.r.set_plan(plan);
        z.command("clock 6 0").unwrap();
        z.command("train 11 1").unwrap();
        z
    }

    impl Bench {
        fn train(&self) -> serde_json::Value {
            let state: serde_json::Value = serde_json::from_str(&self.r.json(self.wall())).unwrap();
            state["automation"]["trains"][0].clone()
        }

        fn board(&self) -> serde_json::Value {
            serde_json::from_str(&self.r.departures_json()).unwrap()
        }

        fn moving(&self) -> bool {
            self.r.throttles.get(&11).is_some_and(|t| t.speed > 0)
        }

        /// Runs until the train starts and returns the model time of it.
        fn starts(&mut self) -> f64 {
            for moving in [false, true] {
                let mut steps = 0;
                while self.moving() != moving {
                    self.run(self.dt);
                    steps += 1;
                    assert!(steps < 20_000, "{:#}", self.train());
                }
            }
            self.r.clock.time
        }
    }

    /// The train beside the arrow of a line with a consent, with its departures.
    #[test]
    fn departure_at_the_arrow() {
        let mut z = train_11(390);
        z.command("train 11 0").unwrap();
        let mut plan = z.r.plan().clone();
        plan.arrows = vec![crate::plan::Arrow {
            x: 700.0,
            y: 454.0,
            consent: true,
            ..Default::default()
        }];
        z.r.set_plan(plan);
        z.command("train 11 1").unwrap();
        let mut seen: Vec<serde_json::Value> = Vec::new();
        for _ in 0..4000 {
            z.run(z.dt * 4.0);
            let now = z.state()["arrows"]["0"][3].clone();
            if seen.last() != Some(&now) {
                seen.push(now);
            }
        }
        let trains: Vec<_> = seen.iter().filter(|t| !t.is_null()).collect();
        assert!(seen[0].is_null() && !trains.is_empty(), "{seen:?}");
        for t in trains {
            let (planned, real) = (t[1].as_u64(), t[2].as_u64());
            // without times while its end leaves the line and the train already stands at the next stop
            let hourly = planned.is_none_or(|m| m % 60 == 5);
            assert!(
                t[0] == 11 && hourly && (real.is_none() || real >= planned),
                "{seen:?}"
            );
        }
        assert!(seen.iter().any(|t| t[2].is_u64()), "{seen:?}");
    }

    #[test]
    fn leaves_on_time() {
        let mut z = train_11(390);
        z.run(2.0);
        let text = z.train()["text"].as_str().unwrap().to_string();
        assert!(text.contains("departs at 6:05"), "{text}");
        while !z.moving() {
            let text = z.train()["text"].as_str().unwrap().to_string();
            assert!(!text.starts_with("moving"), "{text}");
            z.run(0.05);
        }
        z.run(1.0);
        for (hour, minute) in [(6, 30), (7, 5), (7, 30)] {
            let (started, due) = (z.starts(), at(hour, minute));
            assert!((due..due + 20.0).contains(&started), "{started} {due}");
            assert_eq!(z.train()["delay"], 0);
        }
        z.no_accident();
    }

    #[test]
    fn blinks_before_it_leaves() {
        let mut z = train_11(390);
        z.run(2.0);
        let soon = |z: &Bench| z.board()["rows"][0]["soon"] == true;
        assert!(!soon(&z), "five minutes are left");
        while !soon(&z) {
            assert!(z.r.clock.time < at(6, 4));
            z.run(0.05);
        }
        assert_eq!(minute(z.r.clock.time), 363);
        assert!(!z.moving());
        z.command("clock-run 0").unwrap();
        assert!(!soon(&z), "nobody leaves while the time stands");
        z.command("clock-run 1").unwrap();
        assert!(soon(&z));
    }

    /// A train that is only coming has nothing to blink for, also when it is late.
    #[test]
    fn blinks_only_in_the_station() {
        let mut z = train_11(366);
        let mut coming = false;
        for _ in 0..2400 {
            z.run(0.05);
            for r in z.board()["rows"].as_array().unwrap() {
                assert!(r["soon"] == false || r["here"] == true, "{r}");
                coming |= r["here"] == false && r["delay"].as_u64() > Some(0);
            }
        }
        assert!(coming, "it was never late on the way");
    }

    #[test]
    fn late_train_leaves_at_once() {
        // it can not be in Bukova a minute after it left Lipova
        let mut z = train_11(366);
        assert_eq!(minute(z.starts()), 365);
        let started = z.starts();
        assert!(started > at(6, 8), "{started}");
        let delay = z.train()["delay"].as_u64().unwrap() as u32;
        assert_eq!(delay, minute(started) - 366);
        // on the board until it leaves the next station on time
        assert_eq!(z.board()["rows"][0]["delay"], delay);
        assert_eq!(minute(z.starts()), 7 * 60 + 5);
        assert_eq!(z.train()["delay"], 0);
        z.no_accident();
    }

    #[test]
    fn time_can_be_stopped_and_changed() {
        let mut z = train_11(390);
        z.command("clock-run 0").unwrap();
        z.run(60.0);
        assert_eq!(minute(z.r.clock.time), 360);
        assert!(!z.moving());
        z.command("clock-run 1").unwrap();
        z.r.clock.rate = 60;
        z.run(2.0);
        assert_eq!(minute(z.r.clock.time), 362);
        // nobody is late after the change, the train waits for the next departure
        z.command("clock 14 6").unwrap();
        assert_eq!(z.train()["delay"], 0);
        assert_eq!(minute(z.starts()), 15 * 60 + 5);
        assert!(z.command("clock 24 0").is_err() && z.command("clock-rate 0").is_err());
        assert!(z.command("clock-rate 11").is_err());
        let old = Clock {
            rate: 60,
            ..z.r.clock
        };
        assert_eq!(old.checked().rate, MAX_RATE);
        // time does not run while the trains can not move
        z.command("pause").unwrap();
        let before = z.r.clock.time;
        z.run(10.0);
        assert_eq!(z.r.clock.time, before);
        assert_eq!(z.board()["clock"]["held"], true);
    }

    #[test]
    fn lights_by_the_clock() {
        let mut plan = Plan::test();
        (plan.lights[0].on, plan.lights[0].off) = (Some(18 * 60), Some(6 * 60 + 5));
        (plan.lights[1].on, plan.lights[1].off) = (Some(6 * 60 + 10), Some(20 * 60));
        let mut z = Bench::on(plan.clone(), None);
        let light = |z: &Bench, a: u16| z.r.state.switches.get(&a).copied();
        let sent = |z: &Bench| z.sent.iter().filter(|b| b[0] == 0xB0).count();
        z.run(1.0);
        // what belongs to the time now, others are left alone
        assert_eq!(minute(z.r.clock.time), 360);
        assert_eq!(
            [221, 222, 223].map(|a| light(&z, a)),
            [Some(true), Some(false), None]
        );
        z.r.clock.rate = 60;
        z.run(6.0);
        assert_eq!([221, 222].map(|a| light(&z, a)), [Some(false), Some(false)]);
        z.run(5.0);
        assert_eq!([221, 222].map(|a| light(&z, a)), [Some(false), Some(true)]);
        // by hand it stays until the next time
        z.command("light 222 0").unwrap();
        let before = sent(&z);
        z.run(5.0);
        assert_eq!((light(&z, 222), sent(&z)), (Some(false), before));
        z.command("clock 23 0").unwrap();
        z.run(1.0);
        assert_eq!([221, 222].map(|a| light(&z, a)), [Some(true), Some(false)]);
        // without the power it waits
        z.command("power 0").unwrap();
        z.run(1.0);
        z.command("clock 12 0").unwrap();
        z.run(1.0);
        assert_eq!(light(&z, 221), Some(true));
        z.command("power 1").unwrap();
        z.run(1.0);
        assert_eq!([221, 222].map(|a| light(&z, a)), [Some(false), Some(true)]);
        // new times count at once
        plan.lights[0].on = Some(11 * 60);
        z.r.set_plan(plan.clone());
        z.run(1.0);
        assert_eq!(light(&z, 221), Some(true));
        // no times, no messages
        (plan.lights[0].on, plan.lights[0].off) = (None, None);
        z.r.set_plan(plan);
        z.command("clock 3 0").unwrap();
        z.run(1.0);
        assert_eq!(light(&z, 221), Some(true));
    }

    #[test]
    fn light_over_midnight() {
        let mut l = Light::default();
        assert_eq!(l.shines_at(0), None);
        (l.on, l.off) = (Some(1080), Some(360));
        assert_eq!(
            [0, 359, 360, 1079, 1080, 1439].map(|m| l.shines_at(m).unwrap()),
            [true, true, false, false, true, true]
        );
        (l.on, l.off) = (Some(360), Some(1080));
        assert_eq!(
            [0, 359, 360, 1079, 1080, 1439].map(|m| l.shines_at(m).unwrap()),
            [false, false, true, true, false, false]
        );
    }

    #[test]
    fn timetable_changed_while_waiting() {
        let mut z = train_11(390);
        z.run(2.0);
        let mut plan = z.r.plan().clone();
        let t = plan.trains.iter_mut().find(|t| t.address == 11).unwrap();
        (t.stops[0].departs, t.every) = (Some(7), 30);
        z.r.can_change_plan(&plan).unwrap();
        z.r.set_plan(plan);
        assert_eq!(minute(z.starts()), 367);
    }

    #[test]
    fn departure_is_remembered() {
        let mut z = train_11(390);
        z.starts();
        z.run(30.0);
        while !z.train()["text"].as_str().unwrap().contains("6:30") {
            z.run(0.5);
        }
        z.command("clock-rate 7").unwrap();
        let before = z.r.clock.time;
        assert_eq!(z.restart(), [11]);
        assert!((z.r.clock.time - before).abs() < 30.0 && z.r.clock.rate == 7);
        z.restore(&[11]);
        assert_eq!(minute(z.starts()), 390);
        assert_eq!(z.train()["delay"], 0);
        z.no_accident();
    }

    #[test]
    fn board() {
        let mut z = train_11(390);
        z.run(2.0);
        let b = z.board();
        assert_eq!(b["stations"], serde_json::json!(["Buková", "Lipová"]));
        let row = |b: &serde_json::Value, i: usize| {
            let r = &b["rows"][i];
            format!(
                "{} {} {} -> {} {} {}",
                r["time"], r["station"], r["track"], r["to"], r["train"], r["here"]
            )
        };
        assert_eq!(b["rows"].as_array().unwrap().len(), ROWS);
        assert_eq!(
            row(&b, 0),
            r#"365 "Lipová" "1" -> "Buková" "Train 11" true"#
        );
        assert_eq!(
            row(&b, 1),
            r#"390 "Buková" "1" -> "Lipová" "Train 11" false"#
        );
        assert_eq!(b["rows"][2]["time"], 425);
        // switched off, it only comes home
        z.starts();
        z.command("train 11 0").unwrap();
        let b = z.board();
        assert_eq!(b["rows"].as_array().unwrap().len(), 1, "{b}");
        assert_eq!(b["rows"][0]["time"], 390);
        while z.moving() || !z.board()["rows"].as_array().unwrap().is_empty() {
            z.run(1.0);
        }
        z.no_accident();
    }

    /// The railcar 18 leaves Lipova and Javorova by the clock. In Dubová it only waits for
    /// a while and at the end of the round it goes from Lipova to its siding.
    #[test]
    fn stops_without_departure() {
        let mut plan = Plan::test();
        let t = plan.trains.iter_mut().find(|t| t.address == 18).unwrap();
        (t.stops[1].departs, t.stops[3].departs) = (Some(368), Some(402));
        let mut z = Bench::with(&[18]);
        z.r.set_plan(plan);
        z.command("clock 6 0").unwrap();
        z.command("train 18 1").unwrap();
        z.run(2.0);
        let rows = |z: &Bench| z.board()["rows"].as_array().unwrap().clone();
        let short = |r: &serde_json::Value| {
            let name = |key: &str| r[key].as_str().unwrap().to_string();
            (name("station"), name("to"), r["about"].as_bool().unwrap())
        };
        let round = [
            ("Lipová", "Javorová", false),
            ("Dubová", "Javorová", true),
            ("Javorová", "Lipová", false),
            ("Dubová", "Lipová", true),
        ];
        let round = round.map(|(from, to, about)| (from.to_string(), to.to_string(), about));
        // four departures by the clock and what is between them
        let expected = [&round[..], &round[..3]].concat();
        assert_eq!(rows(&z).iter().map(short).collect::<Vec<_>>(), expected);
        let stations = serde_json::json!(["Dubová", "Javorová", "Lipová"]);
        assert_eq!(z.board()["stations"], stations);
        // the first estimate comes from the number of sections, the next from the ride
        for allowed in [3.0, 1.0] {
            while rows(&z)[0]["station"] != "Dubová" {
                z.run(1.0);
            }
            let guess = rows(&z)[0]["time"].as_f64().unwrap();
            while rows(&z)[0]["station"] == "Dubová" {
                assert_eq!(rows(&z)[0]["delay"], 0);
                z.run(1.0);
            }
            let left = f64::from(minute(z.r.clock.time));
            assert!((left - guess).abs() <= allowed, "{left} {guess}");
            // the way back, then the whole round again
            while rows(&z)[0]["station"] != "Lipová" {
                z.run(1.0);
            }
        }
        z.no_accident();
        // nobody goes by the clock
        let mut plan = z.r.plan().clone();
        let t = plan.trains.iter_mut().find(|t| t.address == 18).unwrap();
        t.stops.iter_mut().for_each(|s| s.departs = None);
        z.r.set_plan(plan);
        assert!(rows(&z).is_empty());
        assert_eq!(z.board()["stations"], serde_json::json!([]));
    }

    #[test]
    fn destinations() {
        let z = Bench::new();
        let stations = |t: &Train| -> Vec<String> {
            let last = |s: &crate::plan::Stop| z.r.station(s.tracks[0].sensor);
            t.stops.iter().map(last).collect()
        };
        for t in &z.r.plan().trains {
            for k in (0..t.stops.len()).filter(|&k| k == 0 || !t.stops[k].shunting()) {
                let (to, via) = z.r.destination(t, k, false);
                let all = stations(t);
                assert!(all.contains(&to) && !via.contains(&to), "{all:?} {k} {to}");
                assert!(!via.contains(&all[k]), "{all:?} {k} {via:?}");
                assert_ne!(to, all[k], "{all:?} {k}");
            }
        }
        assert_eq!(split_name("Lipová 5bK"), ("Lipová", "5bK"));
        assert_eq!(split_name("Line A"), ("Line A", ""));
    }
}
