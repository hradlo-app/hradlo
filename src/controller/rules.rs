//! Carries out the rules of the user (`rules.rs`): watches what happens on the layout and
//! does their steps. Everything goes through the same checks as a command from the panel,
//! only nobody can confirm a doubt here, so such a rule ends.

use crate::lang::pick;
use crate::tr;
use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

use super::{json_list, Controller};
use crate::journal::Kind;
use crate::plan::Plan;
use crate::rules::{Cause, Rule, Step};

/// The same rule does not start again sooner, so that no loop can flood the layout.
const AGAIN: Duration = Duration::from_secs(1);
/// After connecting the command stations tell where the switches are; that is no change.
const FIRST_REPORTS: Duration = Duration::from_secs(5);
/// A longer jump of the model time means that somebody has set it, in minutes.
const JUMP: u16 = 5;
const DAY: u16 = 24 * 60;

struct Running {
    steps: VecDeque<Step>,
    /// The train that started it.
    train: Option<u16>,
    until: Instant,
}

/// Something has just happened.
enum News {
    Section(u16, bool, Option<u16>),
    Switch(u16, bool),
    Time(u16),
}

#[derive(Default)]
pub(super) struct Rules {
    /// Sections: is a train there, and which one.
    sections: BTreeMap<u16, (bool, Option<u16>)>,
    switches: BTreeMap<u16, bool>,
    /// Moves of switches that the rules have asked for themselves.
    own: BTreeMap<u16, bool>,
    minute: Option<u16>,
    since: Option<Instant>,
    /// By the index of the rule.
    running: BTreeMap<usize, Running>,
    started: BTreeMap<usize, Instant>,
}

impl News {
    fn starts(&self, rule: &Rule) -> bool {
        let train = |who: &Option<u16>| rule.train.is_none() || rule.train == *who;
        match (self, &rule.when) {
            (News::Section(s, true, who), Cause::Occupied { sensor }) => s == sensor && train(who),
            (News::Section(s, false, who), Cause::Free { sensor }) => s == sensor && train(who),
            (News::Switch(a, p), Cause::Switch { address, straight }) => {
                a == address && p == straight
            }
            (News::Time(m), Cause::Time { minute }) => m == minute,
            _ => false,
        }
    }
}

impl Controller {
    /// What is running may belong to other rules now.
    pub(super) fn rules_follow(&mut self, plan: &Plan) {
        if self.plan.rules != plan.rules {
            self.stop_rules();
            self.rules.started.clear();
        }
    }

    /// Nothing more is done, until something new happens.
    pub(super) fn stop_rules(&mut self) {
        self.rules.running.clear();
        self.rules.own.clear();
    }

    /// Nobody knows what has happened in the meantime.
    pub(super) fn forget_rules(&mut self) {
        self.rules = Rules::default();
    }

    /// Automatic train in the section.
    fn train_in(&self, sensor: u16) -> Option<u16> {
        let section = self.plan.section_with(sensor)?;
        let owner = self.owned_by_other(section, None);
        owner.or_else(|| self.route_train(section))
    }

    pub(super) fn rules_step(&mut self, now: Instant) {
        if self.plan.rules.is_empty() {
            return;
        }
        let power = self.state.power == Some(true) && self.detection_valid(now);
        if !power || self.programming_on_track() || !self.in_control() {
            return self.forget_rules();
        }
        for news in self.news(now) {
            let rules = self.plan.rules.iter().enumerate();
            let minute = self.minute();
            let all = rules.filter(|(_, r)| !r.off && r.at(minute) && news.starts(r));
            let train = match news {
                News::Section(_, _, who) => who,
                _ => None,
            };
            for i in all.map(|(i, _)| i).collect::<Vec<_>>() {
                self.start_rule(now, i, train);
            }
        }
        for i in self.rules.running.keys().copied().collect::<Vec<_>>() {
            self.run_rule(now, i);
        }
    }

    fn news(&mut self, now: Instant) -> Vec<News> {
        let mut news = vec![];
        let watched = self.plan.rules.iter().filter_map(|r| match r.when {
            Cause::Occupied { sensor } | Cause::Free { sensor } => Some(sensor),
            _ => None,
        });
        for sensor in watched.collect::<std::collections::BTreeSet<_>>() {
            let occupied = match self.state.sensors.get(&sensor).and_then(|s| s.occupied) {
                Some(true) => true,
                // a short loss of contact is no leaving
                _ if self.not_free(now, sensor).is_none() => false,
                _ => continue,
            };
            let here = self.train_in(sensor).filter(|_| occupied);
            let before = self.rules.sections.get(&sensor).copied();
            let who = here.or(before.and_then(|b| b.1));
            let stays = occupied.then_some(who).flatten();
            self.rules.sections.insert(sensor, (occupied, stays));
            if before.is_some_and(|b| b.0 != occupied) {
                news.push(News::Section(sensor, occupied, who));
            }
        }
        let since = *self.rules.since.get_or_insert(now);
        let reported = now.saturating_duration_since(since) >= FIRST_REPORTS;
        for v in &self.plan.switches {
            let Some(&p) = self.state.switches.get(&v.address) else {
                continue;
            };
            // without power the contacts may tell nonsense
            if self.state.has_contacts(v.address) && !self.detection_valid(now) {
                continue;
            }
            let changed = self.rules.switches.insert(v.address, p) != Some(p);
            // a rule does not start another one this way, they could go round forever
            let own = changed && self.rules.own.remove(&v.address) == Some(p);
            if changed && reported && !own {
                news.push(News::Switch(v.address, p));
            }
        }
        let minute = self.minute();
        if let Some(before) = self.rules.minute.replace(minute) {
            let passed = (minute + DAY - before) % DAY;
            if passed <= JUMP {
                news.extend((1..=passed).map(|m| News::Time((before + m) % DAY)));
            }
        }
        news
    }

    fn start_rule(&mut self, now: Instant, i: usize, train: Option<u16>) {
        let recent = |t: &Instant| now.saturating_duration_since(*t) < AGAIN;
        let rules = &self.rules;
        if rules.running.contains_key(&i) || rules.started.get(&i).is_some_and(recent) {
            return;
        }
        let rule = &self.plan.rules[i];
        let text = tr!("rule {}", "pravidlo {}", "Regel {}", rule.name);
        let running = Running {
            steps: rule.steps.iter().cloned().collect(),
            train,
            until: now,
        };
        self.rules.started.insert(i, now);
        self.rules.running.insert(i, running);
        self.record(Kind::Notice, text);
    }

    /// Does the steps up to the next pause.
    fn run_rule(&mut self, now: Instant, i: usize) {
        while let Some(r) = self.rules.running.get_mut(&i) {
            if now < r.until {
                return;
            }
            let (train, step) = (r.train, r.steps.pop_front());
            let done = match step {
                None => {
                    self.rules.running.remove(&i);
                    return;
                }
                Some(Step::Wait { seconds }) => {
                    r.until = now + Duration::from_secs_f64(seconds);
                    return;
                }
                Some(step) => self.do_step(now, step, train),
            };
            if let Err(why) = done {
                self.rules.running.remove(&i);
                let name = &self.plan.rules[i].name;
                let why = why.strip_prefix("OCCUPIED: ").unwrap_or(&why);
                let text = tr!(
                    "Rule {name} ended: {why}",
                    "Pravidlo {name} skončilo: {why}",
                    "Regel {name} beendet: {why}"
                );
                self.notify(text);
            }
        }
    }

    fn do_step(&mut self, now: Instant, step: Step, train: Option<u16>) -> Result<(), String> {
        match step {
            Step::Light { address, on } => self.turn_light(now, address, on)?,
            Step::Switch { address, straight } => {
                if self.state.switches.get(&address) != Some(&straight) {
                    self.move_switch(now, address, straight, false)?;
                    self.rules.own.insert(address, straight);
                }
            }
            Step::Function {
                address,
                function,
                on,
            } => {
                if let Some(a) = address.filter(|a| self.plan.wagon(*a).is_some()) {
                    return self.wagon_function(a, function.into(), on);
                }
                // a train driven by hand may have come, or somebody else drives it
                let owned = |a: &u16| self.throttles.get(a).is_some_and(|t| t.owned);
                if let Some(a) = address.or(train).filter(owned) {
                    self.set_functions(now, a, 1 << function, u32::from(on) << function)?;
                }
            }
            Step::Notice { text } => self.notify(text),
            Step::Wait { .. } => {}
        }
        Ok(())
    }

    /// The button of the rule. It works also for one that is turned off.
    pub(super) fn rule_by_hand(&mut self, now: Instant, i: usize) -> Result<(), String> {
        if i >= self.plan.rules.len() {
            return Err(tr!(
                "the rule is not in the plan",
                "pravidlo není v plánu",
                "die Regel ist nicht im Gleisplan"
            ));
        }
        if self.state.power != Some(true) || self.programming_on_track() {
            return Err(pick(
                "turn on the track power first",
                "nejdřív zapněte napájení kolejí",
                "schalten Sie zuerst die Gleisspannung ein",
            )
            .into());
        }
        self.start_rule(now, i, None);
        Ok(())
    }

    pub(super) fn rules_json(&self) -> String {
        json_list(self.rules.running.keys().map(usize::to_string))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Bench;
    use super::*;

    fn rule(when: Cause, steps: Vec<Step>) -> Rule {
        Rule {
            name: "test".into(),
            off: false,
            when,
            train: None,
            from: None,
            to: None,
            steps,
        }
    }

    fn with(rules: Vec<Rule>) -> Bench {
        let mut plan = Plan::test();
        plan.rules = rules;
        let mut z = Bench::on(Plan::from_json(&plan.json()).unwrap(), None);
        z.run(6.0);
        z
    }

    fn light(on: bool) -> Step {
        Step::Light { address: 221, on }
    }

    fn shines(z: &Bench) -> Option<bool> {
        z.r.state.switches.get(&221).copied()
    }

    fn sensor(z: &mut Bench, sensor: u16, occupied: bool) {
        let line = crate::stations::sensor_line(sensor, occupied);
        let wall = z.wall();
        z.r.handle_event(wall, z.t, &crate::lbserver::Event::Line(line));
    }

    /// Section that nothing stands in.
    const EMPTY: u16 = 20;

    #[test]
    fn a_section_turns_on_a_light() {
        let mut z = with(vec![
            rule(
                Cause::Occupied { sensor: EMPTY },
                vec![light(true), Step::Wait { seconds: 2.0 }, light(false)],
            ),
            rule(
                Cause::Free { sensor: EMPTY },
                vec![Step::Notice {
                    text: "it has left".into(),
                }],
            ),
        ]);
        assert_eq!(shines(&z), None, "the first state is no news");
        sensor(&mut z, EMPTY, true);
        z.run(1.0);
        assert_eq!(shines(&z), Some(true));
        assert_eq!(z.state()["rules"], serde_json::json!([0]));
        z.run(2.0);
        assert_eq!(shines(&z), Some(false));
        // a short loss of contact is neither leaving nor another arrival
        sensor(&mut z, EMPTY, false);
        z.run(2.0);
        sensor(&mut z, EMPTY, true);
        z.run(1.0);
        assert_eq!(shines(&z), Some(false));
        sensor(&mut z, EMPTY, false);
        z.run(3.0);
        assert!(!z.said("it has left"));
        z.run(2.0);
        assert!(z.said("it has left"));
    }

    #[test]
    fn stop_ends_the_steps() {
        let mut z = with(vec![rule(
            Cause::Button,
            vec![light(true), Step::Wait { seconds: 2.0 }, light(false)],
        )]);
        z.command("rule 0").unwrap();
        z.run(1.0);
        z.command("stop").unwrap();
        z.run(5.0);
        assert_eq!(shines(&z), Some(true));
        z.command("power 0").unwrap();
        z.run(1.0);
        assert!(z.command("rule 0").unwrap_err().contains("power"));
        assert!(z.command("rule 1").unwrap_err().contains("not in the plan"));
    }

    #[test]
    fn switches_are_moved_only_safely() {
        let to = |straight| Step::Switch {
            address: 200,
            straight,
        };
        let moved = |straight| Cause::Switch {
            address: 200,
            straight,
        };
        let mut z = with(vec![
            rule(Cause::Button, vec![to(false), light(true)]),
            // these two would move it for ever
            rule(moved(false), vec![to(true)]),
            rule(moved(true), vec![to(false)]),
        ]);
        let block = z.r.plan.switches.iter().find(|v| v.address == 200);
        let block = block.unwrap().sensors[0];
        sensor(&mut z, block, true);
        z.command("rule 0").unwrap();
        z.run(1.0);
        assert!(z.said("Rule test ended") && shines(&z).is_none());
        assert!(!z.said("OCCUPIED"));
        sensor(&mut z, block, false);
        z.run(5.0);
        z.command("rule 0").unwrap();
        z.run(3.0);
        assert_eq!(z.r.state.switches.get(&200), Some(&false));
        // by hand: the answer of the rule starts nothing more
        z.command("switch 200 1").unwrap();
        z.run(5.0);
        assert_eq!(z.r.state.switches.get(&200), Some(&false));
    }

    #[test]
    fn by_model_time() {
        let at = |minute| Cause::Time { minute };
        let mut z = with(vec![
            rule(at(18 * 60), vec![light(true)]),
            Rule {
                from: Some(20 * 60),
                to: Some(21 * 60),
                ..rule(Cause::Button, vec![light(false)])
            },
            Rule {
                off: true,
                ..rule(at(18 * 60 + 1), vec![light(false)])
            },
        ]);
        z.r.clock.rate = 60;
        z.command("clock 18 30").unwrap();
        z.run(1.0);
        assert_eq!(shines(&z), None, "the time was only set");
        z.command("clock 17 59").unwrap();
        z.run(5.0);
        assert_eq!(shines(&z), Some(true), "the other one is turned off");
    }

    /// The horn sounds when the chosen train comes, whoever else has been there before.
    #[test]
    fn functions_of_the_train_that_comes() {
        let horn = |on| Step::Function {
            address: None,
            function: 5,
            on,
        };
        let steps = vec![horn(true), Step::Wait { seconds: 1.0 }, horn(false)];
        let by = |train| Rule {
            train: Some(train),
            ..rule(Cause::Occupied { sensor: 31 }, steps.clone())
        };
        let mut z = with(vec![by(14), by(11)]);
        z.command("train 11 1").unwrap();
        while !z.at(11).contains(&31) {
            z.run(0.1);
        }
        z.run(0.3);
        assert_eq!(z.state()["rules"], serde_json::json!([1]));
        assert!(z.r.throttles[&11].functions & 1 << 5 != 0);
        z.run(1.5);
        assert!(z.r.throttles[&11].functions & 1 << 5 == 0);
        z.no_accident();
    }
}
