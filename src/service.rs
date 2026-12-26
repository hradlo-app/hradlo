//! What the operation tells about locomotives: how long they have run, when their wheels
//! were cleaned, how fast they really go and how far they roll on. Stored next to the
//! plan. The simulator has a file of its own, its trains need no cleaning.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::plan::{self, Plan};

/// Hours of running after which the wheels should be cleaned.
const CLEAN_AFTER: u16 = 10;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Service {
    /// 120 = the model is 120 times smaller; 0 = the user has not said it.
    #[serde(default)]
    pub scale: u16,
    /// Hours of running between two cleanings of the wheels; 0 = no reminder.
    pub clean_after: u16,
    /// The page may offer the first steps by itself.
    #[serde(default = "yes")]
    pub guide: bool,
    /// By the address.
    pub locomotives: BTreeMap<u16, Record>,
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
