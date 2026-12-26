//! Measuring how fast a locomotive really goes: the program sends it to a track and back
//! at several speeds. In every section of a known length it takes the time between the
//! front reaching the section and reaching the next one. Best is a section in which the speed
//! did not change and which it did not change shortly before. Above the speed in stations a line
//! often has none, because the locomotive speeds up right at its beginning. A section that takes
//! long is used then, although the speeding up makes the result a few percent lower.
//!
//! The rides are ordinary journeys, so routes and all safeguards stay the same. Near
//! stations and on switches the locomotive never goes faster than it usually does.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use serde::Deserialize;

use super::automation::Stage;
use super::{json_list, Controller};
use crate::journey::{Journey, Way};
use crate::service::Braking;
use crate::tr;

/// The decoder needs a while to reach a new speed.
const STEADY: Duration = Duration::from_secs(3);
/// The speeding up at the beginning does not matter much in a section that takes so long.
const LONG: Duration = Duration::from_secs(10);
/// The speed changes at the beginning of a section, not later in it.
const BEGINNING: Duration = Duration::from_millis(1500);
const RETRY: Duration = Duration::from_secs(1);
/// How long the next ride may be impossible, for example because of another train.
const PATIENCE: Duration = Duration::from_secs(180);
const MAX_SPEEDS: usize = 8;

#[derive(Default)]
pub(super) struct Measuring {
    now: Option<Measurement>,
    /// Address -> the last stop after a measurement: sensor, percent, seconds.
    stops: BTreeMap<u16, (u16, u8, f64)>,
}

struct Measurement {
    address: u16,
    /// As the user has seen it; the way back leads over the same tracks.
    there: Journey,
    speeds: Vec<u8>,
    /// Two for every speed.
    ride: usize,
    phase: Phase,
    /// Percent of full speed -> centimetres and seconds.
    found: BTreeMap<u8, (f64, f64)>,
    /// The same from sections at whose beginning the speed changed.
    rough: BTreeMap<u8, (f64, f64)>,
}

enum Phase {
    Waiting {
        since: Instant,
        next_try: Instant,
    },
    Going {
        /// Sections with their lengths, None = not suitable.
        way: Vec<(usize, Option<u32>)>,
        reached: usize,
        entered: Instant,
        speed: u8,
        /// Since when it has had this speed.
        steady: Instant,
        /// It had the speed long enough when it reached the section.
        valid: bool,
        /// It has had the speed at least since the beginning of the section.
        usable: bool,
    },
}

#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
enum Request {
    Start {
        journey: Journey,
        speeds: Vec<u8>,
    },
    Stop,
    /// Where the front stands now, in centimetres from the beginning of the track.
    Stands {
        address: u16,
        cm: f64,
    },
    /// Stopping times that would leave the front so many centimetres from the end.
    Times {
        address: u16,
        left: f64,
    },
}

fn percent(speed: u8) -> u8 {
    (f64::from(speed.saturating_sub(1)) / 1.26).round() as u8
}

impl Controller {
    pub(super) fn measures(&self, address: u16) -> bool {
        let m = self.measuring.now.as_ref();
        m.is_some_and(|m| m.address == address)
    }

    /// The answer is JSON.
    pub fn measure(&mut self, now: Instant, json: &str) -> Result<String, String> {
        let request: Request = serde_json::from_str(json).map_err(|e| {
            tr!(
                "not understood: {e}",
                "nerozumím: {e}",
                "nicht verstanden: {e}"
            )
        })?;
        match request {
            Request::Start { journey, speeds } => self.start_measuring(now, journey, speeds)?,
            Request::Stop => {
                if let Some(m) = self.measuring.now.take() {
                    self.finish_measuring(m, Some(tr!("cancelled", "zrušeno", "abgebrochen")));
                }
            }
            Request::Stands { address, cm } => self.stands_at(address, cm)?,
            Request::Times { address, left } => return self.stopping_times(address, left),
        }
        Ok(String::new())
    }

    fn start_measuring(
        &mut self,
        now: Instant,
        mut there: Journey,
        mut speeds: Vec<u8>,
    ) -> Result<(), String> {
        self.may_control()?;
        self.panel = now;
        if let Some(m) = &self.measuring.now {
            return Err(tr!(
                "the speed of {} is being measured",
                "{} si právě měří rychlost",
                "die Geschwindigkeit von {} wird gerade gemessen",
                self.train_name(m.address)
            ));
        }
        let mut seen = BTreeSet::new();
        speeds.retain(|v| seen.insert(*v));
        if !(1..=MAX_SPEEDS).contains(&speeds.len())
            || !speeds.iter().all(|v| (5..=100).contains(v))
        {
            return Err(tr!(
                "choose 1 to {MAX_SPEEDS} speeds from 5 to 100 %",
                "zvolte 1 až {MAX_SPEEDS} rychlostí od 5 do 100 %",
                "wählen Sie 1 bis {MAX_SPEEDS} Geschwindigkeiten von 5 bis 100 %"
            ));
        }
        for p in &mut there.points {
            p.wait = None;
        }
        // where it turns, the time would mean nothing
        there.shunting = false;
        let (way, _) = self.plan_journey(&mut there)?;
        if (0..there.points.len() - 1).any(|i| way.turns_at(i)) {
            return Err(tr!(
                "choose a track that the locomotive reaches without changing direction",
                "vyberte kolej, kam lokomotiva dojede bez změny směru",
                "wählen Sie ein Gleis, das die Lok ohne Fahrtrichtungswechsel erreicht"
            ));
        }
        if !self.measured_way(&way).iter().any(|s| s.1.is_some()) {
            return Err(tr!(
                "no section on the way has its length filled in",
                "v cestě není žádný úsek s vyplněnou délkou",
                "für keinen Abschnitt auf dem Weg ist die Länge eingetragen"
            ));
        }
        let mut m = Measurement {
            address: there.address,
            there,
            speeds,
            ride: 0,
            phase: Phase::Waiting {
                since: now,
                next_try: now,
            },
            found: BTreeMap::new(),
            rough: BTreeMap::new(),
        };
        // the way back has to exist, too
        self.plan_journey(&mut self.ride_of(&m, 1))?;
        self.next_ride(now, &mut m)?;
        self.notify(tr!(
            "{}: measuring of the speed has started",
            "{}: začalo měření rychlosti",
            "{}: Die Geschwindigkeitsmessung hat begonnen",
            self.train_name(m.address)
        ));
        self.measuring.stops.remove(&m.address);
        self.measuring.now = Some(m);
        Ok(())
    }

    /// Inner sections of the way. Over switches there are more ways of different lengths.
    fn measured_way(&self, way: &Way) -> Vec<(usize, Option<u32>)> {
        let mut sections = way.sections(&self.tracks);
        sections.dedup();
        let has_switch = |s: usize| {
            let sensor = self.plan.sections[s].sensor;
            let mut all = self.plan.switches.iter();
            sensor.is_none() || all.any(|v| v.sensors.contains(&sensor.unwrap_or(0)))
        };
        let last = sections.len() - 1;
        let all = sections.iter().enumerate();
        all.map(|(i, &s)| {
            let known = self.plan.sections[s].length.filter(|l| *l > 0);
            (s, known.filter(|_| i < last && !has_switch(s)))
        })
        .collect()
    }

    /// The journey for this ride: there, back, and again faster.
    fn ride_of(&self, m: &Measurement, ride: usize) -> Journey {
        let mut j = m.there.clone();
        let speed = m.speeds[ride / 2];
        j.line_speed = speed;
        j.station_speed = j.station_speed.min(speed);
        if ride % 2 == 1 {
            let mut points = j.points;
            let from = points.last().map_or(0, |p| p.sensor);
            points.reverse();
            points.rotate_left(1);
            let last = points.len() - 1;
            points[last].sensor = j.from;
            (j.from, j.points) = (from, points);
            j.departure = Default::default();
            j.faces_left = None;
        }
        // they depend on the speed
        for p in &mut j.points {
            p.time = Some(self.usual_time(j.address, p.sensor, j.station_speed));
        }
        j
    }

    fn next_ride(&mut self, now: Instant, m: &mut Measurement) -> Result<(), String> {
        let mut j = self.ride_of(m, m.ride);
        let (way, _) = self.plan_journey(&mut j)?;
        let way = self.measured_way(&way);
        self.start_journey(now, j)?;
        m.phase = Phase::Going {
            way,
            reached: 0,
            entered: now,
            speed: 0,
            steady: now,
            valid: false,
            usable: false,
        };
        Ok(())
    }

    pub(super) fn measure_step(&mut self, now: Instant) {
        let Some(mut m) = self.measuring.now.take() else {
            return;
        };
        match self.watch_ride(now, &mut m) {
            Ok(false) => self.measuring.now = Some(m),
            Ok(true) => self.finish_measuring(m, None),
            Err(why) => self.finish_measuring(m, Some(why)),
        }
    }

    /// True = everything has been measured.
    fn watch_ride(&mut self, now: Instant, m: &mut Measurement) -> Result<bool, String> {
        if let Phase::Waiting { since, next_try } = &mut m.phase {
            if now < *next_try {
                return Ok(false);
            }
            *next_try = now + RETRY;
            let since = *since;
            return match self.next_ride(now, m) {
                Err(e) if now.duration_since(since) > PATIENCE => Err(e),
                _ => Ok(false),
            };
        }
        let taken = || {
            tr!(
                "it was taken over",
                "převzal ji někdo jiný",
                "der Zug wurde übernommen"
            )
        };
        let run = self.auto.runs.get(&m.address).ok_or_else(taken)?;
        let journey = run.journey.as_ref().ok_or_else(taken)?;
        match &run.stage {
            Stage::Faulty(_) => {
                return Err(tr!(
                    "it did not get there",
                    "nedojela tam",
                    "der Zug ist nicht angekommen"
                ))
            }
            // turned back by the user before it left
            Stage::Parked if journey.points.is_empty() => return Err(taken()),
            Stage::Parked => {
                let sensor = journey.points.last().map_or(0, |p| p.sensor);
                let speed = run.train.station_speed;
                let time = self.usual_time(m.address, sensor, speed);
                self.measuring
                    .stops
                    .insert(m.address, (sensor, speed, time));
                m.ride += 1;
                m.phase = Phase::Waiting {
                    since: now,
                    next_try: now + RETRY,
                };
                return Ok(m.ride == 2 * m.speeds.len());
            }
            _ => {}
        }
        let current = self.throttles.get(&m.address).map_or(0, |t| t.speed);
        let Phase::Going {
            way,
            reached,
            entered,
            speed,
            steady,
            valid,
            usable,
        } = &mut m.phase
        else {
            return Ok(false);
        };
        let next = way.get(*reached + 1).map(|s| s.0);
        // it may change in the same moment, because the train has got there
        if next.is_some_and(|s| self.occupied(s)) {
            let took = now.duration_since(*entered);
            let found = match (*valid, *usable && took >= LONG) {
                (true, _) => Some(&mut m.found),
                (false, true) => Some(&mut m.rough),
                _ => None,
            };
            if let (Some(cm), Some(found)) = (way[*reached].1, found) {
                let sum = found.entry(percent(*speed)).or_default();
                sum.0 += f64::from(cm);
                sum.1 += took.as_secs_f64();
            }
            *reached += 1;
            *entered = now;
            *valid = *speed > 1 && now.duration_since(*steady) >= STEADY;
            *usable = *speed > 1;
        }
        if current != *speed {
            (*speed, *steady, *valid) = (current, now, false);
            *usable = current > 1 && now.duration_since(*entered) <= BEGINNING;
        }
        Ok(false)
    }

    /// What has been measured counts even when it did not get to the end.
    fn finish_measuring(&mut self, mut m: Measurement, why: Option<String>) {
        for (percent, sum) in std::mem::take(&mut m.rough) {
            m.found.entry(percent).or_insert(sum);
        }
        let name = self.train_name(m.address);
        let missing = m.speeds.iter().filter(|v| !m.found.contains_key(v));
        let missing: Vec<String> = missing.map(|v| format!("{v} %")).collect();
        let measured = m.found.len();
        let record = self
            .upkeep
            .service
            .locomotives
            .entry(m.address)
            .or_default();
        for (percent, (cm, seconds)) in m.found {
            record.measured(percent, cm / seconds);
        }
        self.service_changed();
        self.notify(match why {
            Some(why) => tr!(
                "{name}: measuring has ended early, {why}. Measured speeds: {measured}",
                "{name}: měření skončilo předčasně, {why}. Změřené rychlosti: {measured}", "{name}: Die Messung wurde vorzeitig beendet, {why}. Gemessene Geschwindigkeiten: {measured}"
            ),
            None if missing.is_empty() => tr!(
                "{name}: the speed is measured",
                "{name}: rychlost je změřená", "{name}: Die Geschwindigkeit ist gemessen"
            ),
            None => tr!(
                "{name}: the measuring has ended without {}. The locomotive did not go long \
                 enough at that speed, choose a longer way",
                "{name}: měření skončilo, chybí {}. Lokomotiva tou rychlostí nejela dost \
                 dlouho, vyberte delší cestu", "{name}: Die Messung ist ohne {} beendet. Die Lok fuhr mit dieser Geschwindigkeit nicht lange genug, wählen Sie einen längeren Weg",
                missing.join(", ")
            ),
        });
    }

    fn stands_at(&mut self, address: u16, cm: f64) -> Result<(), String> {
        let stop = self.measuring.stops.get(&address).copied();
        let record = self.upkeep.service.locomotives.get_mut(&address);
        let (Some((_, percent, time)), Some(record), true) =
            (stop, record, (0.0..=2000.0).contains(&cm))
        else {
            return Err(tr!(
                "measure the speed first",
                "nejdřív změřte rychlost",
                "messen Sie zuerst die Geschwindigkeit"
            ));
        };
        let speed = record.speed(percent).ok_or(tr!(
            "measure the speed first",
            "nejdřív změřte rychlost",
            "messen Sie zuerst die Geschwindigkeit"
        ))?;
        record.braking = Some(Braking {
            percent,
            cm: cm - speed * time,
        });
        self.service_changed();
        Ok(())
    }

    /// For the tracks of its timetable: stop, sensor, the time now and the new one.
    fn stopping_times(&self, address: u16, left: f64) -> Result<String, String> {
        let record = self.service().locomotives.get(&address);
        let train = self.plan.trains.iter().find(|t| t.address == address);
        let known = record.and_then(|r| Some((r.speed(train?.station_speed)?, r)));
        let (Some((speed, record)), Some(train)) = (known, train) else {
            return Err(tr!(
                "the speed or the timetable is missing",
                "chybí změřená rychlost nebo jízdní řád",
                "die Geschwindigkeit oder der Fahrplan fehlt"
            ));
        };
        let braking = record.braking.ok_or(tr!(
            "say where the locomotive stopped first",
            "nejdřív zadejte, kde lokomotiva zastavila",
            "geben Sie zuerst an, wo die Lok angehalten hat"
        ))?;
        let usual = record.speed(braking.percent).unwrap_or(speed);
        let rolls = braking.cm * (speed / usual).powi(2);
        let stops = train.stops.iter().enumerate();
        let all = stops.flat_map(|(i, s)| s.tracks.iter().map(move |t| (i, t)));
        let all = all.filter_map(|(i, t)| {
            let section = self.plan.section_with(t.sensor)?;
            let length = f64::from(self.plan.sections[section].length?);
            let time = ((length - left - rolls) / speed).clamp(0.0, 300.0);
            Some(format!("[{i},{},{},{time:.1}]", t.sensor, t.time))
        });
        Ok(format!("[{}]", json_list(all)))
    }

    pub(super) fn measuring_json(&self) -> String {
        let now = self.measuring.now.as_ref().map(|m| {
            format!(
                "{{\"address\":{},\"ride\":{},\"rides\":{},\"percent\":{}}}",
                m.address,
                m.ride + 1,
                2 * m.speeds.len(),
                m.speeds[(m.ride / 2).min(m.speeds.len() - 1)]
            )
        });
        let stops = self.measuring.stops.iter();
        let stops = stops.map(|(a, (s, p, t))| format!("\"{a}\":[{s},{p},{t}]"));
        format!(
            "{{\"now\":{},\"stops\":{{{}}}}}",
            now.unwrap_or("null".into()),
            json_list(stops)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Bench;
    use crate::plan::Plan;
    use serde_json::json;

    fn request(to: u16, speeds: &[u8]) -> String {
        json!({"do": "start", "speeds": speeds, "journey": {"address": 11, "from": 5,
            "points": [{"sensor": to}], "station_speed": 40, "line_speed": 60, "functions": []}})
        .to_string()
    }

    fn bench() -> Bench {
        let mut z = Bench::on(Plan::measured(), None);
        z.s.trains.retain(|v| v.address == 11);
        z.run(5.0);
        z
    }

    /// Lets it go until the measuring ends.
    fn finish(z: &mut Bench) {
        for _ in 0..4000 {
            if z.r.measuring.now.is_none() {
                return;
            }
            z.run(0.5);
            z.no_accident();
        }
        panic!("{:#?}", z.r.notices);
    }

    #[test]
    fn speeds_of_the_simulated_locomotive() {
        let mut z = bench();
        z.r.measure(z.t, &request(12, &[15, 40, 60])).unwrap();
        assert!(z.r.measure(z.t, &request(12, &[20])).is_err());
        z.run(5.0);
        assert_eq!(z.state()["upkeep"]["measuring"]["now"]["rides"], 6);
        finish(&mut z);
        assert!(z.said("the speed is measured"), "{:#?}", z.r.notices);
        let real = z.s.trains[0].mm_s / 10.0;
        let r = z.r.service().locomotives[&11].clone();
        for percent in [15, 40, 60] {
            let (v, wanted) = (r.speed(percent).unwrap(), real * f64::from(percent) / 100.0);
            assert!((v / wanted - 1.0).abs() < 0.04, "{percent} %: {v} {wanted}");
        }
        // it is back where it was
        assert_eq!(z.at(11), [5]);

        let stop = z.r.measuring.stops[&11];
        assert_eq!((stop.0, stop.1), (5, 40));
        let ask = |z: &mut Bench, r: serde_json::Value| z.r.measure(z.t, &r.to_string());
        let times = json!({"do": "times", "address": 11, "left": 20});
        assert!(ask(&mut z, times.clone()).is_err());
        let cm = r.speed(40).unwrap() * stop.2 + 6.0;
        ask(&mut z, json!({"do": "stands", "address": 11, "cm": cm})).unwrap();
        let all: Vec<(usize, u16, f64, f64)> =
            serde_json::from_str(&ask(&mut z, times).unwrap()).unwrap();
        let train = z.r.plan.trains.iter().find(|t| t.address == 11).unwrap();
        let tracks: usize = train.stops.iter().map(|s| s.tracks.len()).sum();
        assert_eq!(all.len(), tracks);
        let speed = r.speed(train.station_speed).unwrap();
        for (_, sensor, _, time) in all {
            let i = z.r.plan.section_with(sensor).unwrap();
            let length = f64::from(z.r.plan.sections[i].length.unwrap());
            assert!((length - 20.0 - 6.0 - time * speed).abs() < 2.0, "{sensor}");
        }
    }

    /// Both sections of the line begin with a change of the speed.
    #[test]
    fn speed_reached_only_on_the_line() {
        let mut z = bench();
        z.r.measure(z.t, &request(11, &[100])).unwrap();
        finish(&mut z);
        assert!(z.said("the speed is measured"), "{:#?}", z.r.notices);
        let real = z.s.trains[0].mm_s / 10.0;
        let v = z.r.service().locomotives[&11].speed(100).unwrap();
        assert!((0.9..1.03).contains(&(v / real)), "{v} {real}");
    }

    #[test]
    fn measuring_can_be_ended() {
        let mut z = bench();
        for wrong in [request(12, &[]), request(12, &[3]), request(99, &[20])] {
            assert!(z.r.measure(z.t, &wrong).is_err(), "{wrong}");
        }
        assert!(z.r.measuring.now.is_none());
        z.r.measure(z.t, &request(12, &[20, 40])).unwrap();
        z.run(8.0);
        // it only finishes its ride
        z.r.measure(z.t, r#"{"do":"stop"}"#).unwrap();
        assert!(z.r.automated(11));
        assert!(z.said("cancelled"));
        // slowly, at the first speed
        for _ in 0..60 {
            z.run(if z.parked(11) { 0.1 } else { 10.0 });
        }
        assert_eq!(z.at(11), [12]);

        // taken over by the user
        let mut z = bench();
        z.r.measure(z.t, &request(12, &[20])).unwrap();
        z.run(12.0);
        z.command("train-take 11").unwrap();
        z.run(1.0);
        assert!(z.r.measuring.now.is_none());
        assert_eq!(z.speed(11), 0);
    }

    #[test]
    fn sections_without_a_length_can_not_be_used() {
        let mut z = Bench::new();
        z.s.trains.retain(|v| v.address == 11);
        z.run(5.0);
        let e = z.r.measure(z.t, &request(12, &[20])).unwrap_err();
        assert!(e.contains("has its length"), "{e}");
    }
}
