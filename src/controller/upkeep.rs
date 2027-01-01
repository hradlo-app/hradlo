//! Hours that the locomotives have run and the reminder to clean their wheels.

use std::time::{Duration, Instant, UNIX_EPOCH};

use super::{json_list, Controller};
use crate::plan::Plan;
use crate::service::Service;

pub(super) struct Upkeep {
    pub(super) service: Service,
    /// Grows when there is something to save. Running is saved once a minute.
    version: u32,
    counted: Instant,
    unsaved: f64,
}

impl Upkeep {
    pub(super) fn new(now: Instant) -> Self {
        Upkeep {
            service: Service::default(),
            version: 0,
            counted: now,
            unsaved: 0.0,
        }
    }
}

impl Controller {
    pub fn set_service(&mut self, service: Service) {
        self.upkeep.service = service;
    }

    pub fn service(&self) -> &Service {
        &self.upkeep.service
    }

    /// How many times smaller the model is; 0 = nobody has said it.
    pub(super) fn scale(&self) -> u16 {
        self.plan.scale.unwrap_or(self.upkeep.service.scale)
    }

    /// Grows with every change that is worth saving.
    pub fn service_version(&self) -> u32 {
        self.upkeep.version
    }

    pub(super) fn service_changed(&mut self) {
        self.upkeep.version += 1;
        self.upkeep.unsaved = 0.0;
        self.usage_saved();
    }

    /// Milliseconds since 1970.
    pub(super) fn wall_ms(&self, now: Instant) -> u64 {
        let wall = self.wall_at(now).duration_since(UNIX_EPOCH);
        wall.map_or(0, |d| d.as_millis() as u64)
    }

    pub(super) fn upkeep_follows(&mut self, plan: &Plan) {
        if self.upkeep.service.follow(&self.plan, plan) {
            self.service_changed();
        }
    }

    /// Only locomotives that this program drives: about the others it does not know
    /// whether they really move.
    pub(super) fn count_running(&mut self, now: Instant) {
        let passed = now.saturating_duration_since(self.upkeep.counted);
        self.upkeep.counted = now;
        // the computer was asleep
        let seconds = passed.min(Duration::from_secs(2)).as_secs_f64();
        if !self.state.connected || self.state.power == Some(false) || self.state.halted {
            return;
        }
        for (a, _) in self.throttles.iter().filter(|(_, t)| t.speed > 0) {
            let r = self.upkeep.service.locomotives.entry(*a).or_default();
            r.run += seconds;
            r.since_cleaning += seconds;
            self.upkeep.unsaved += seconds;
        }
        if self.upkeep.unsaved >= 60.0 {
            self.service_changed();
        }
    }

    /// These send nothing to the layout. True = it was one of them.
    pub(super) fn upkeep_command(&mut self, words: &[&str]) -> bool {
        let number = |i: usize| words.get(i).and_then(|w| w.parse::<u16>().ok());
        let wall = self.wall_ms(self.upkeep.counted);
        if words == ["count-again"] {
            self.forget_usage(self.upkeep.counted);
            self.service_changed();
            return true;
        }
        let service = &mut self.upkeep.service;
        match (words[0], number(1), words.len()) {
            ("cleaned", Some(a), 2) => {
                let r = service.locomotives.entry(a).or_default();
                r.since_cleaning = 0.0;
                r.cleaned = wall;
            }
            ("work", Some(a), 3..) => {
                let r = service.locomotives.entry(a).or_default();
                r.add_work(wall, &words[2..].join(" "));
            }
            // by its date, another page may have changed the list in the meantime
            ("forget-work", Some(a), 3) => {
                let Ok(date) = words[2].parse::<u64>() else {
                    return false;
                };
                if let Some(r) = service.locomotives.get_mut(&a) {
                    r.works.retain(|w| w.date != date);
                }
            }
            ("clean-after", Some(hours @ 0..=1000), 2) => service.clean_after = hours,
            ("guide", Some(on @ 0..=1), 2) => service.guide = on == 1,
            _ => return false,
        }
        self.service_changed();
        true
    }

    /// Hours have one decimal place, so that the state does not change all the time.
    pub(super) fn upkeep_json(&self) -> String {
        let s = &self.upkeep.service;
        let hours = |seconds: f64| (seconds / 360.0).floor() / 10.0;
        let all = s.locomotives.iter().map(|(a, r)| {
            let speeds = r.speeds.iter().map(|(p, v)| format!("[{p},{v:.2}]"));
            let braking = r.braking.map_or("null".into(), |b| {
                format!("[{},{:.1}]", b.percent, b.cm)
            });
            let works = r.works.iter().map(|w| {
                let text = serde_json::Value::from(w.text.as_str());
                format!("[{},{},{text}]", w.date, hours(w.run))
            });
            format!(
                "\"{a}\":{{\"hours\":{},\"since\":{},\"cleaned\":{},\"due\":{},\"speeds\":[{}],\"braking\":{braking},\"works\":[{}]}}",
                hours(r.run),
                hours(r.since_cleaning),
                r.cleaned,
                s.needs_cleaning(r),
                json_list(speeds),
                json_list(works),
            )
        });
        let pictures = self.pictures.iter().map(|(a, n)| format!("\"{a}\":{n}"));
        format!(
            "{{\"guide\":{},\"scale\":{},\"cleanAfter\":{},\"pictures\":{{{}}},\"locomotives\":{{{}}},\"measuring\":{}}}",
            s.guide,
            self.scale(),
            s.clean_after,
            json_list(pictures),
            json_list(all),
            self.measuring_json(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Bench;

    #[test]
    fn running_is_counted_and_cleaning_reminded() {
        let mut z = Bench::new();
        z.command("acquire 11").unwrap();
        z.run(30.0);
        assert!(z.r.service().locomotives.is_empty());
        z.command("speed 11 30").unwrap();
        z.run(70.0);
        z.command("speed 11 0").unwrap();
        z.run(20.0);
        let r = &z.r.service().locomotives[&11];
        assert!((r.run - 70.3).abs() < 1.0, "{}", r.run);
        assert_eq!(z.r.service_version(), 1);

        z.r.upkeep
            .service
            .locomotives
            .get_mut(&11)
            .unwrap()
            .since_cleaning = 36_100.0;
        let known = |z: &Bench| z.state()["upkeep"]["locomotives"]["11"].clone();
        assert_eq!(known(&z)["due"], true);
        assert_eq!(known(&z)["since"].as_f64(), Some(10.0));
        z.command("cleaned 11").unwrap();
        assert_eq!(known(&z)["due"], false);
        assert!(known(&z)["cleaned"].as_u64().unwrap() > 0);
        z.command("work 11 new \"tires\",  oil").unwrap();
        z.command("work 11 cleaned contacts").unwrap();
        let works = known(&z)["works"].clone();
        assert_eq!(works[0][2], "new \"tires\", oil");
        assert_eq!(works[0][1].as_f64(), known(&z)["hours"].as_f64());
        assert_ne!(works[0][0], works[1][0]);
        z.command(&format!("forget-work 11 {}", works[0][0]))
            .unwrap();
        assert_eq!(known(&z)["works"].as_array().unwrap().len(), 1);
        assert_eq!(known(&z)["works"][0], works[1]);
        let stored = z.r.service().json();
        let stored: crate::service::Service = serde_json::from_str(&stored).unwrap();
        assert_eq!(stored.locomotives, z.r.service().locomotives);
        // from an older version, until the plan has its own
        z.r.upkeep.service.scale = 87;
        assert_eq!(z.state()["upkeep"]["scale"], 87);
        let mut plan = z.r.plan.clone();
        plan.scale = Some(120);
        z.r.set_plan(plan);
        assert_eq!(z.state()["upkeep"]["scale"], 120);
        for wrong in ["scale 120", "cleaned", "work 11", "forget-work 11 x"] {
            assert!(z.command(wrong).is_err(), "{wrong}");
        }
    }
}
