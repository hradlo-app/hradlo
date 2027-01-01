//! What the operation tells about locomotives: how long they have run, when their wheels
//! were cleaned, how fast they really go and how far they roll on. Also what has happened in
//! the sections and on the switches. Stored next to the plan. The simulator has a file of its own, its trains need no cleaning.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::plan::{self, Plan};

/// Hours of running after which the wheels should be cleaned.
const CLEAN_AFTER: u16 = 10;
/// So many latest rides through a section count, and so many are needed to believe them.
const PASSES: usize = 5;
const ENOUGH_PASSES: usize = 2;
/// And so many sections, before they say something about another one.
const ENOUGH_SECTIONS: usize = 2;
/// One centimetre in a second in km/h.
const KMH: f64 = 0.036;
/// Characters of an entry about maintenance.
const MAX_WORK: usize = 200;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Service {
    /// Where older versions kept the scale, it counts until the plan has its own, see `Plan::scale`.
    #[serde(default)]
    pub scale: u16,
    /// Hours of running between two cleanings of the wheels; 0 = no reminder.
    pub clean_after: u16,
    /// The page may offer the first steps by itself.
    #[serde(default = "yes")]
    pub guide: bool,
    /// By the address.
    pub locomotives: BTreeMap<u16, Record>,
    #[serde(default, skip_serializing_if = "Usage::is_empty")]
    pub usage: Usage,
}

/// What has happened on the layout, see `controller/statistics.rs`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Usage {
    /// Milliseconds since 1970, when the counting began.
    pub since: u64,
    /// By the sensor.
    pub sections: BTreeMap<u16, SectionUsage>,
    /// Movements by the address.
    pub switches: BTreeMap<u16, u32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct SectionUsage {
    pub trains: u32,
    /// Seconds.
    pub occupied: f64,
    /// Short losses of contact.
    pub losses: u32,
}

impl Usage {
    pub fn is_empty(&self) -> bool {
        self.sections.is_empty() && self.switches.is_empty()
    }
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Record {
    /// Seconds of running, all and since the last cleaning.
    pub run: f64,
    pub since_cleaning: f64,
    /// Milliseconds since 1970; 0 = not cleaned yet.
    #[serde(default)]
    pub cleaned: u64,
    /// Percent of full speed and centimetres in a second, the slowest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub speeds: Vec<(u8, f64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub braking: Option<Braking>,
    /// How long it took to pass whole sections, noted during usual rides.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passes: Vec<Pass>,
    /// What the user has done on it, the oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub works: Vec<Work>,
}

/// One entry about maintenance, such as new traction tires.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Work {
    /// Milliseconds since 1970. No two entries of a locomotive have the same.
    pub date: u64,
    /// Seconds that the locomotive had run by then.
    pub run: f64,
    pub text: String,
}

/// Rides through one section at the same speed.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Pass {
    pub sensor: u16,
    pub percent: u8,
    /// The latest ones, the oldest first.
    pub seconds: Vec<f64>,
}

/// How far the locomotive gets after the time when it should stand, at the given speed.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Braking {
    pub percent: u8,
    pub cm: f64,
}

impl Default for Service {
    fn default() -> Self {
        Service {
            scale: 0,
            clean_after: CLEAN_AFTER,
            guide: true,
            locomotives: BTreeMap::new(),
            usage: Usage::default(),
        }
    }
}

impl Record {
    /// Centimetres in a second at this percentage of full speed, if it has been measured.
    pub fn speed(&self, percent: u8) -> Option<f64> {
        let p = f64::from(percent);
        let after = self.speeds.iter().position(|s| s.0 >= percent);
        let last = self.speeds.last()?;
        Some(match after {
            // slower or faster than anything measured: in proportion
            Some(0) | None => {
                let s = if after.is_some() {
                    &self.speeds[0]
                } else {
                    last
                };
                s.1 * p / f64::from(s.0)
            }
            Some(i) => {
                let (a, b) = (self.speeds[i - 1], self.speeds[i]);
                let share = (p - f64::from(a.0)) / f64::from(b.0 - a.0);
                a.1 + (b.1 - a.1) * share
            }
        })
    }

    /// The highest percentage from `least` to `most` at which the real train would not go faster
    /// than this. An unknown speed or scale means the lowest one.
    pub fn percent_within(&self, kmh: u16, scale: u16, least: u8, most: u8) -> u8 {
        // half a km/h is not seen on the throttle
        let limit = f64::from(kmh) + 0.5;
        let known = scale > 0 && !self.speeds.is_empty();
        let keeps = |p: &u8| {
            let speed = self.speed(*p).map(|cm| cm * f64::from(scale) * KMH);
            speed.is_some_and(|v| v < limit)
        };
        let mut all = (least..=most).rev().filter(|_| known);
        all.find(keeps).unwrap_or(least)
    }

    pub fn note_pass(&mut self, sensor: u16, percent: u8, seconds: f64) {
        let same = |p: &&mut Pass| (p.sensor, p.percent) == (sensor, percent);
        // tenths are enough and keep the file readable
        let seconds = (seconds * 10.0).round() / 10.0;
        match self.passes.iter_mut().find(same) {
            Some(p) => {
                p.seconds.push(seconds);
                let old = p.seconds.len().saturating_sub(PASSES);
                p.seconds.drain(..old);
            }
            None => self.passes.push(Pass {
                sensor,
                percent,
                seconds: vec![seconds],
            }),
        }
    }

    /// Seconds to pass the whole section: the slowest of the latest rides there. Otherwise
    /// from its length in cm, by the measured speed or the slowest ride through others.
    pub fn passing(
        &self,
        sensor: u16,
        percent: u8,
        length: impl Fn(u16) -> Option<u32>,
    ) -> Option<f64> {
        let noted = self.passes.iter().filter(|p| p.percent == percent);
        let noted = noted.filter(|p| p.seconds.len() >= ENOUGH_PASSES);
        let slowest = |p: &Pass| p.seconds.iter().copied().fold(0.0, f64::max);
        if let Some(p) = noted.clone().find(|p| p.sensor == sensor) {
            return Some(slowest(p));
        }
        let rides = || {
            let all = noted.filter_map(|p| Some(f64::from(length(p.sensor)?) / slowest(p)));
            let all: Vec<f64> = all.collect();
            // the length of one of them may be wrong
            let enough = all.len() >= ENOUGH_SECTIONS;
            all.into_iter().reduce(f64::min).filter(|_| enough)
        };
        let speed = self.speed(percent).or_else(rides)?;
        Some(f64::from(length(sensor)?) / speed).filter(|t| t.is_finite() && *t > 0.0)
    }

    pub fn add_work(&mut self, mut date: u64, text: &str) {
        while self.works.iter().any(|w| w.date == date) {
            date += 1;
        }
        self.works.push(Work {
            date,
            run: self.run,
            text: text.chars().take(MAX_WORK).collect(),
        });
    }

    /// A new measurement replaces the one of the same speed.
    pub fn measured(&mut self, percent: u8, speed: f64) {
        self.speeds.retain(|s| s.0 != percent);
        self.speeds.push((percent, speed));
        self.speeds.sort_by_key(|s| s.0);
    }

    /// The time in which it covers the same way at another speed. Without a measurement
    /// the speed is taken as proportional to its percentage.
    pub fn time_at(&self, time: f64, before: u8, now: u8) -> f64 {
        let (Some(v), Some(w)) = (self.speed(before), self.speed(now)) else {
            return time * f64::from(before) / f64::from(now.max(1));
        };
        // the way of braking grows with the square of the speed
        let rolls = |speed: f64| {
            let b = self.braking?;
            Some(b.cm * (speed / self.speed(b.percent)?).powi(2))
        };
        let way = v * time + rolls(v).unwrap_or(0.0);
        ((way - rolls(w).unwrap_or(0.0)) / w).max(0.0)
    }
}

impl Service {
    /// The locomotives have changed their addresses, or are not in the plan any more.
    pub fn follow(&mut self, old: &Plan, new: &Plan) -> bool {
        let moved = old.moved_locomotives(new).into_iter();
        // first all of them out, the new address of one may be the old one of another
        let records: Vec<_> = moved
            .filter_map(|(address, now)| Some((now, self.locomotives.remove(&address)?)))
            .collect();
        let changed = !records.is_empty();
        let stay = records.into_iter().filter_map(|(now, r)| Some((now?, r)));
        self.locomotives.extend(stay);
        changed
    }

    pub fn needs_cleaning(&self, r: &Record) -> bool {
        self.clean_after > 0 && r.since_cleaning >= f64::from(self.clean_after) * 3600.0
    }

    pub fn json(&self) -> String {
        serde_json::to_string_pretty(self).expect("it can always be serialized")
    }
}

/// The file belonging to a plan: layout.json -> layout.locomotives.json
pub fn file_for(plan: &Path, simulator: bool) -> PathBuf {
    plan.with_extension(if simulator {
        "simulated-locomotives.json"
    } else {
        "locomotives.json"
    })
}

/// A damaged file is an error, so that the next save does not overwrite it.
pub fn load(file: &Path) -> Result<Service, String> {
    match std::fs::read_to_string(file) {
        Ok(t) => serde_json::from_str(&t).map_err(|e| format!("{}: {e}", file.display())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Service::default()),
        Err(e) => Err(format!("{}: {e}", file.display())),
    }
}

pub fn save(file: &Path, service: &Service) -> io::Result<()> {
    plan::write(file, &service.json())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speeds_between_the_measured_ones() {
        let mut r = Record::default();
        assert_eq!(r.speed(40), None);
        // without a measurement in proportion to the percentage
        assert_eq!(r.time_at(2.0, 40, 80), 1.0);
        r.measured(60, 30.0);
        r.measured(20, 5.0);
        r.measured(60, 25.0);
        assert_eq!(r.speeds, [(20, 5.0), (60, 25.0)]);
        for (percent, speed) in [(10, 2.5), (20, 5.0), (40, 15.0), (60, 25.0), (90, 37.5)] {
            assert_eq!(r.speed(percent), Some(speed));
        }
        // the same way of 30 cm
        assert_eq!(r.time_at(2.0, 40, 20), 6.0);
        r.braking = Some(Braking {
            percent: 40,
            cm: 9.0,
        });
        // 39 cm with braking, at 5 cm/s only 1 cm of it is braking
        assert!((r.time_at(2.0, 40, 20) - 7.6).abs() < 1e-9);
        assert_eq!(r.time_at(0.1, 20, 90), 0.0);
    }

    #[test]
    fn percentage_for_a_limit() {
        let mut r = Record::default();
        // nobody knows how fast it is
        assert_eq!(r.percent_within(50, 120, 30, 70), 30);
        r.measured(20, 5.0);
        r.measured(60, 25.0);
        // 15 cm/s is 64.8 km/h in 1:120
        for (kmh, percent) in [(65, 40), (64, 39), (300, 70), (10, 30)] {
            assert_eq!(r.percent_within(kmh, 120, 30, 70), percent, "{kmh}");
        }
        assert_eq!(r.percent_within(50, 0, 30, 70), 30);
        // the line speed may be lower than the one in stations
        assert_eq!(r.percent_within(300, 120, 50, 40), 50);
    }

    #[test]
    fn times_through_sections() {
        let mut r = Record::default();
        let length = |sensor| (sensor != 9).then_some(u32::from(sensor) * 100);
        r.note_pass(1, 40, 10.04);
        assert_eq!(r.passing(1, 40, length), None);
        // the slowest ride counts
        r.note_pass(1, 40, 12.0);
        assert_eq!(r.passes[0].seconds, [10.0, 12.0]);
        assert_eq!(r.passing(1, 40, length), Some(12.0));
        assert_eq!(r.passing(1, 60, length), None);
        // one section says nothing about another one, its length may be wrong
        assert_eq!(r.passing(3, 40, length), None);
        r.note_pass(2, 40, 20.0);
        r.note_pass(2, 40, 25.0);
        assert_eq!(r.passing(3, 40, length), Some(37.5));
        assert_eq!(r.passing(9, 40, length), None);
        // old rides are forgotten
        for _ in 0..PASSES {
            r.note_pass(1, 40, 8.0);
        }
        assert_eq!(r.passing(1, 40, length), Some(8.0));
        // a measured speed is enough
        let mut r = Record::default();
        r.measured(40, 10.0);
        assert_eq!(r.passing(3, 40, length), Some(30.0));
    }

    #[test]
    fn it_follows_the_plan_and_reminds() {
        let old = Plan::test();
        let mut s = Service::default();
        let address = old.locomotives[0].address;
        s.locomotives.entry(address).or_default().since_cleaning = 36_000.0;
        assert!(s.needs_cleaning(&s.locomotives[&address]));
        assert_eq!(serde_json::from_str::<Service>(&s.json()).unwrap(), s);
        let mut new = old.clone();
        new.locomotives[0].address = 9000;
        assert!(s.follow(&old, &new));
        assert!(!s.follow(&new, &new));
        // exchanged addresses
        let other = new.locomotives[1].address;
        s.locomotives.entry(other).or_default().since_cleaning = 1.0;
        let mut swapped = new.clone();
        swapped.locomotives[0].address = other;
        swapped.locomotives[1].address = 9000;
        assert!(s.follow(&new, &swapped));
        assert_eq!(s.locomotives[&9000].since_cleaning, 1.0);
        assert_eq!(s.locomotives[&other].since_cleaning, 36_000.0);
        assert!(s.follow(&swapped, &new));
        s.clean_after = 0;
        assert!(!s.needs_cleaning(&s.locomotives[&9000]));
        new.locomotives.clear();
        assert!(s.follow(&old, &new) || s.locomotives.contains_key(&9000));
    }
}
