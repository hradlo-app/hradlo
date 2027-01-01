//! What happens on the layout, counted for the window "Statistics": trains through the
//! sections, lost contacts and movements of switches. It only counts, nothing relies on it.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use super::{json_list, Controller};
use crate::service::Usage;

/// Without power the sensors say nothing about trains, and when it comes back they report again.
const AFTER_POWER: Duration = Duration::from_secs(5);
/// What was counted is saved at the latest after this time.
const SAVE_AFTER: Duration = Duration::from_secs(60);

pub(super) struct Statistics {
    /// Counters of `State` at the last look: arrivals and lost contacts.
    sensors: BTreeMap<u16, (u32, u32)>,
    switches: BTreeMap<u16, u32>,
    looked: Instant,
    /// Nothing counts before this time.
    quiet_until: Option<Instant>,
    unsaved: Option<Instant>,
}

impl Statistics {
    pub(super) fn new(now: Instant) -> Self {
        Statistics {
            sensors: BTreeMap::new(),
            switches: BTreeMap::new(),
            looked: now,
            quiet_until: None,
            unsaved: None,
        }
    }
}

impl Controller {
    pub(super) fn count_usage(&mut self, now: Instant) {
        let passed = now.saturating_duration_since(self.statistics.looked);
        self.statistics.looked = now;
        // the computer was asleep
        let seconds = passed.min(Duration::from_secs(2)).as_secs_f64();
        if self.state.power == Some(false) {
            self.statistics.quiet_until = Some(now + AFTER_POWER);
        }
        let quiet = self.statistics.quiet_until.is_some_and(|t| now < t);
        let wall = self.wall_ms(now);
        let usage = &mut self.upkeep.service.usage;
        let mut news = false;
        for s in &self.plan.sections {
            let Some((a, sensor)) = s
                .sensor
                .and_then(|a| Some((a, self.state.sensors.get(&a)?)))
            else {
                continue;
            };
            let current = (sensor.arrivals, sensor.dropouts);
            let last = self.statistics.sensors.insert(a, current);
            // a divided track has one sensor, so the second part finds nothing new
            // one that has just been added to the plan begins now
            let (arrivals, losses) = last.unwrap_or(current);
            let (arrived, lost) = (current.0 - arrivals, current.1 - losses);
            if !quiet && arrived + lost > 0 {
                let u = usage.sections.entry(a).or_default();
                u.trains += arrived;
                u.losses += lost;
                news = true;
            }
        }
        for v in &self.plan.switches {
            let moves = self.state.moves.get(&v.address).copied().unwrap_or(0);
            let last = self.statistics.switches.insert(v.address, moves);
            let moved = moves - last.unwrap_or(moves);
            if moved > 0 {
                *usage.switches.entry(v.address).or_default() += moved;
                news = true;
            }
        }
        if self.state.connected && !quiet {
            let own = |a: &&u16| self.statistics.sensors.contains_key(a);
            let all = self.state.sensors.iter();
            let occupied = all.filter(|(a, s)| own(a) && s.occupied == Some(true));
            for (&a, _) in occupied {
                usage.sections.entry(a).or_default().occupied += seconds;
            }
        }
        if usage.since == 0 && !usage.is_empty() {
            usage.since = wall;
        }
        // a standing train alone is no reason to write the file every minute
        if news {
            self.statistics.unsaved.get_or_insert(now);
        }
        let waits = self.statistics.unsaved;
        if waits.is_some_and(|t| now.saturating_duration_since(t) >= SAVE_AFTER) {
            self.service_changed();
        }
    }

    /// Everything that was counted is in the next file.
    pub(super) fn usage_saved(&mut self) {
        self.statistics.unsaved = None;
    }

    /// Counts again from zero, for example after the rails were cleaned.
    pub(super) fn forget_usage(&mut self, now: Instant) {
        self.upkeep.service.usage = Usage {
            since: self.wall_ms(now),
            ..Usage::default()
        };
    }

    /// For the page: `[trains, seconds occupied, lost contacts]` of a section, movements of a switch.
    pub fn statistics_json(&self) -> String {
        let u = &self.upkeep.service.usage;
        let sections = u
            .sections
            .iter()
            .map(|(a, s)| format!("\"{a}\":[{},{:.0},{}]", s.trains, s.occupied, s.losses));
        let switches = u.switches.iter().map(|(a, n)| format!("\"{a}\":{n}"));
        format!(
            "{{\"since\":{},\"sections\":{{{}}},\"switches\":{{{}}}}}",
            u.since,
            json_list(sections),
            json_list(switches)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{line, Bench};
    use serde_json::{json, Value};

    /// A report of the sensor 32, where no train of the test plan stands.
    fn report(z: &mut Bench, occupied: bool) {
        let bytes: &[u8] = match occupied {
            true => &[0xB2, 0x0F, 0x70, 0x32],
            false => &[0xB2, 0x0F, 0x60, 0x22],
        };
        let (wall, t) = (z.wall(), z.t);
        z.r.handle_event(wall, t, &line(bytes));
    }

    fn counted(z: &Bench) -> Value {
        serde_json::from_str(&z.r.statistics_json()).unwrap()
    }

    #[test]
    fn trains_and_lost_contacts() {
        let mut z = Bench::settled();
        report(&mut z, true);
        z.run(10.0);
        report(&mut z, false);
        z.run(1.0);
        report(&mut z, true); // only a bad contact
        z.run(9.0);
        report(&mut z, false);
        z.run(30.0);
        report(&mut z, true);
        z.run(5.0);
        report(&mut z, false);
        z.run(1.0);
        let s = counted(&z)["sections"]["32"].clone();
        assert_eq!((&s[0], &s[2]), (&json!(2), &json!(1)));
        assert!((23..=26).contains(&s[1].as_u64().unwrap()), "{s}");
        assert!(counted(&z)["since"].as_u64().unwrap() > 0);
        // it gets into the file by itself
        let version = z.r.service_version();
        z.run(60.0);
        assert_eq!(z.r.service_version(), version + 1);
        z.run(120.0);
        assert_eq!(z.r.service_version(), version + 1);
    }

    #[test]
    fn power_makes_no_trains() {
        let mut z = Bench::settled();
        z.command("power 0").unwrap();
        z.run(1.0);
        report(&mut z, true);
        z.run(6.0);
        report(&mut z, false);
        z.command("power 1").unwrap();
        z.run(1.0);
        report(&mut z, true);
        z.run(10.0);
        assert_eq!(counted(&z)["sections"]["32"][0], 0);
    }

    #[test]
    fn switches_count_only_real_movements() {
        let mut z = Bench::settled();
        let address = z.r.plan.switches[0].address;
        // where it was before is not known
        for position in [1, 0, 0, 1] {
            z.command(&format!("switch {address} {position}")).unwrap();
            z.run(1.0);
        }
        assert_eq!(counted(&z)["switches"], json!({address.to_string(): 2}));
        z.command("count-again").unwrap();
        z.run(1.0);
        assert_eq!(counted(&z)["switches"], json!({}));
        z.command(&format!("switch {address} 0")).unwrap();
        z.run(1.0);
        assert_eq!(counted(&z)["switches"][address.to_string()], 1);
    }
}
