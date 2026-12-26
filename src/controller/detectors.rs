//! Asks the occupancy detectors about their state after connecting.
//!
//! A detector says nothing until something changes, and while it is answering it can
//! miss another question. So the eight questions go one by one and wait for quiet, as
//! in JMRI (`LnSensorManager`), and again until every sensor of the plan has answered.
//!
//! Some detectors answer only for occupied sections and say nothing about the free ones,
//! but report everything about two seconds after the message that turns the track power on,
//! even when it is on already. The program therefore sends it right after connecting. If
//! that does not help and nothing runs, the power is really turned off for a moment, once
//! after every connecting.

use crate::lang::pick;
use crate::tr;
use std::time::{Duration, Instant};

use super::{json_list, Controller};
use crate::encode;

/// How long no detector has said anything before the next question, as in JMRI.
const QUIET: Duration = Duration::from_millis(1250);
/// Trains keep some detectors talking all the time, that must not stop the questions.
const LONGEST: Duration = Duration::from_secs(5);
/// After so many rounds the user is told and the next ones come slowly.
const ROUNDS: u32 = 3;
const PAUSE: Duration = Duration::from_secs(60);
/// How long the track power is off, so that the detectors notice it.
const POWER_OFF: Duration = Duration::from_secs(3);

/// Turning the track power off and on because of silent detectors.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum PowerCycle {
    #[default]
    NotYet,
    /// Off, and turned on again at the given time.
    Off(Instant),
    Done,
}

#[derive(Default)]
pub struct Asking {
    /// Questions of this round that have been sent.
    sent: usize,
    /// Finished rounds.
    rounds: u32,
    /// The last question.
    asked: Option<Instant>,
    /// The last report of any detector.
    heard: Option<Instant>,
    /// The first questions after connecting, not those after a change of the plan.
    starting: bool,
    /// The power has been turned on again for the detectors.
    woken: bool,
}

impl Asking {
    fn is_starting(&self) -> bool {
        self.starting && self.rounds < ROUNDS
    }
}

impl Controller {
    /// Starts asking; it ends by itself as soon as all sensors are known.
    pub(super) fn ask_detectors(&mut self) {
        let before = self.asking.as_ref();
        let (starting, woken) = before.map_or((false, false), |a| (a.is_starting(), a.woken));
        self.asking = Some(Asking {
            starting,
            woken,
            ..Asking::default()
        });
    }

    pub(super) fn ask_after_connecting(&mut self) {
        self.asking = Some(Asking {
            starting: true,
            ..Asking::default()
        });
    }

    pub(super) fn detector_heard(&mut self, now: Instant) {
        if let Some(a) = &mut self.asking {
            a.heard = Some(now);
        }
    }

    /// Only when the tracks have the power, so that nothing changes on them. After an
    /// emergency stop the message would let the trains go again.
    pub(super) fn may_wake_detectors(&self, now: Instant) -> bool {
        self.state.power == Some(true)
            && !self.state.halted
            && !self.state.bridged
            && !self.programmer_busy(now)
    }

    /// Turning the power off must not surprise anybody: only when the tracks have it and
    /// nothing moves or is about to. The other systems tell about their sensors themselves.
    fn may_cycle_power(&self, now: Instant) -> bool {
        self.power_cycle == PowerCycle::NotYet
            && self.in_control()
            && self.may_wake_detectors(now)
            && !self.has_routes()
            && !self.automation_runs()
            && self.throttles.values().all(|l| l.speed == 0)
            && self.state.slots.values().all(|l| l.speed < 2)
    }

    fn cycle_power(&mut self, now: Instant, asking: Asking) {
        self.notify(tr!(
            "sensors that do not answer: {}. The track power goes off for {} s, \
             detectors report their state when it comes back",
            "neodpovídají snímače: {}. Napájení kolejí se na {} s vypne, po zapnutí \
             detektory ohlásí svůj stav", "Melder ohne Antwort: {}. Die Gleisspannung wird für {} s abgeschaltet, beim Einschalten melden die Rückmelder ihren Zustand",
            list(&self.silent_sensors()),
            POWER_OFF.as_secs()
        ));
        self.set_power(now, false);
        self.power_cycle = PowerCycle::Off(now + POWER_OFF);
        // the answers come after the power, the next question waits for them
        self.asking = Some(Asking {
            sent: 0,
            asked: Some(now + POWER_OFF),
            ..asking
        });
    }

    /// Turns the power on again when it is time. True = it is still off.
    fn power_is_cycled(&mut self, now: Instant) -> bool {
        match self.power_cycle {
            PowerCycle::Off(until) if now < until => true,
            PowerCycle::Off(_) => {
                self.power_cycle = PowerCycle::Done;
                self.set_power(now, true);
                // the modules of lights may have lost theirs
                self.lit.clear();
                false
            }
            _ => false,
        }
    }

    /// The user or somebody else has decided about the power or stopped everything.
    pub(super) fn leave_power(&mut self) {
        if matches!(self.power_cycle, PowerCycle::Off(_)) {
            self.power_cycle = PowerCycle::Done;
        }
    }

    /// Why nothing is known about a sensor.
    pub(super) fn why_unknown(&self) -> &'static str {
        match &self.asking {
            Some(a) if a.rounds < ROUNDS => pick(
                "has not reported its state yet, Hradlo is asking it right now, try again in a \
                 few seconds",
                "zatím neohlásil svůj stav, Hradlo se na něj právě ptá, zkuste to za pár sekund", "hat den Zustand noch nicht gemeldet, Hradlo fragt gerade danach, versuchen Sie es in einigen Sekunden erneut",
            ),
            Some(_) => pick(
                "has not reported its state even after repeated questions",
                "ani po opakovaných dotazech neohlásil svůj stav", "hat den Zustand auch nach wiederholten Anfragen nicht gemeldet",
            ),
            None => pick(
                "has not reported its state yet",
                "zatím neohlásil svůj stav", "hat den Zustand noch nicht gemeldet",
            ),
        }
    }

    pub(super) fn ask_step(&mut self, now: Instant) {
        if self.power_is_cycled(now) {
            return;
        }
        let Some(mut a) = self.asking.take() else {
            return;
        };
        let since = |t: Option<Instant>| t.map(|t| now.saturating_duration_since(t));
        let within = |t, limit| since(t).is_some_and(|d| d < limit);
        if a.starting && !a.woken && self.may_wake_detectors(now) {
            a.woken = true;
            self.enqueue(now, encode::power(true));
        }
        let busy = within(a.asked, QUIET) || within(a.heard, QUIET) && within(a.asked, LONGEST);
        if busy {
            self.asking = Some(a);
            return;
        }
        let silent = self.silent_sensors();
        if silent.is_empty() {
            if a.asked.is_some() {
                let all = self.plan.settings().sensors;
                let occupied = all.iter().filter(|s| {
                    let sensor = self.state.sensors.get(s);
                    sensor.is_some_and(|s| s.occupied == Some(true))
                });
                self.notify(tr!(
                    "all sensors have reported their state: {}, occupied {}",
                    "všechny snímače už ohlásily svůj stav: {}, obsazených {}",
                    "alle Melder haben ihren Zustand gemeldet: {}, besetzt {}",
                    all.len(),
                    occupied.count()
                ));
            }
            return;
        }
        let questions = encode::query_sensors();
        if a.sent == questions.len() {
            a.sent = 0;
            a.rounds += 1;
            let free = |s: &crate::state::Sensor| s.occupied == Some(false);
            let deaf = !self.state.sensors.values().any(free);
            if a.rounds == 1 && deaf && self.may_cycle_power(now) {
                self.cycle_power(now, a);
                return;
            }
            if a.rounds == ROUNDS {
                self.notify(tr!(
                    "these sensors have not reported their state even after repeated questions: {}. \
                     Their sections count as occupied until they answer", "ani po opakovaných dotazech neohlásily svůj stav snímače: {}. \
                     Jejich úseky se berou jako obsazené, dokud se neozvou", "diese Melder haben ihren Zustand auch nach wiederholten Anfragen nicht gemeldet: {}. Ihre Abschnitte gelten als besetzt, bis sie antworten",
                    list(&silent)
                ));
            }
        }
        if a.sent > 0 || a.rounds < ROUNDS || !within(a.asked, PAUSE) {
            self.enqueue(now, questions[a.sent].clone());
            a.sent += 1;
            a.asked = Some(now);
        }
        self.asking = Some(a);
    }

    /// How far it is, for the panel: `asking` is false when there is nothing to wait
    /// for any more, or when nobody may ask. While it is `starting`, the state of the
    /// layout is not known yet.
    pub(super) fn detectors_json(&self) -> String {
        let asking = self.asking.as_ref().is_some_and(|a| a.rounds < ROUNDS);
        let starting = self.asking.as_ref().is_some_and(Asking::is_starting);
        let power_off = matches!(self.power_cycle, PowerCycle::Off(_));
        format!(
            "{{\"all\":{},\"silent\":[{}],\"asking\":{asking},\"starting\":{starting},\"powerOff\":{power_off}}}",
            self.plan.settings().sensors.len(),
            json_list(self.silent_sensors().iter().map(u16::to_string)),
        )
    }

    fn silent_sensors(&self) -> Vec<u16> {
        let known = |a: &u16| {
            let sensor = self.state.sensors.get(a);
            sensor.is_some_and(|s| s.occupied.is_some())
        };
        let mut all = self.plan.settings().sensors;
        all.retain(|a| !known(a));
        all
    }
}

fn list(sensors: &[u16]) -> String {
    const MOST: usize = 12;
    let all: Vec<String> = sensors.iter().take(MOST).map(u16::to_string).collect();
    let rest = sensors.len().saturating_sub(MOST);
    let more = if rest > 0 {
        tr!(
            " and others ({rest})",
            " a další ({rest})",
            " und weitere ({rest})"
        )
    } else {
        String::new()
    };
    all.join(", ") + &more
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::super::tests::{line, Bench};
    use super::*;
    use crate::lbserver::Event;
    use crate::plan::Plan;
    use crate::simulator::Detectors;

    /// Connects and returns the times of the questions. `answer` gets the number of the
    /// question and says which sensors report, a third of a second later.
    fn connect(
        seconds: f64,
        mut answer: impl FnMut(usize) -> Vec<u16>,
    ) -> (Controller, Vec<(f64, usize)>) {
        let start = Instant::now();
        let mut r = Controller::new(String::new(), false, start);
        r.set_plan(Plan::test());
        let mut coming: Vec<(f64, u16)> = vec![];
        let mut asked = vec![];
        r.handle_event(SystemTime::now(), start, &Event::Connected);
        for i in 0..(seconds / 0.05) as usize {
            let s = i as f64 * 0.05;
            let now = start + Duration::from_secs_f64(s);
            let hear = |r: &mut Controller, e: Event| r.handle_event(SystemTime::now(), now, &e);
            r.command(now, "alive").unwrap();
            r.tick(now);
            while let Some(b) = r.next_to_send(now) {
                if let Some(q) = encode::query_sensors().iter().position(|q| *q == b) {
                    asked.push((s, q));
                    coming.extend(answer(q).into_iter().map(|a| (s + 0.3, a)));
                }
                hear(&mut r, line(&b));
                hear(&mut r, Event::Line("SENT OK".into()));
            }
            for (_, a) in coming.extract_if(.., |c| c.0 <= s) {
                hear(
                    &mut r,
                    Event::Line(crate::stations::sensor_line(a, a == 15)),
                );
            }
        }
        (r, asked)
    }

    #[test]
    fn one_question_at_a_time() {
        // modules with 16 inputs; the first one misses the first question
        let mut missed = false;
        let (r, asked) = connect(60.0, |q| match q {
            0 if !std::mem::replace(&mut missed, true) => vec![],
            0 => (1..=16).collect(),
            1 => (17..=32).collect(),
            2 => (33..=40).collect(),
            _ => vec![],
        });
        assert!(r.silent_sensors().is_empty() && r.asking.is_none());
        assert_eq!(r.not_free(Instant::now(), 15), Some("is not free"));
        // the second round ends with the answer
        let questions: Vec<usize> = asked.iter().map(|a| a.1).collect();
        assert_eq!(questions, [0, 1, 2, 3, 4, 5, 6, 7, 0]);
        for w in asked.windows(2) {
            assert!(w[1].0 - w[0].0 > 1.249, "{asked:?}");
        }
        // and longer after an answer
        assert!(asked[2].0 - asked[1].0 >= 1.5, "{asked:?}");
        let told: Vec<_> = r.notices.iter().map(|n| n.2.as_str()).collect();
        assert!(!told.iter().any(|n| n.contains("repeated questions")));
        let end = "all sensors have reported their state: 40, occupied 1";
        assert_eq!(told.iter().filter(|n| **n == end).count(), 1, "{told:?}");
    }

    #[test]
    fn progress_for_the_panel() {
        let progress = |r: &Controller| -> serde_json::Value {
            serde_json::from_str(&r.detectors_json()).unwrap()
        };
        let answer = |q: usize| match q {
            0 => (1..=16).collect(),
            1 => (17..=38).collect(),
            _ => vec![],
        };
        let (r, _) = connect(1.0, answer);
        let p = progress(&r);
        assert_eq!((&p["all"], &p["asking"]), (&40.into(), &true.into()));
        assert_eq!(p["starting"], true);
        assert_eq!(p["silent"].as_array().unwrap().len(), 24);
        let (mut r, _) = connect(60.0, answer);
        let p = progress(&r);
        assert_eq!(p["silent"], serde_json::json!([39, 40]));
        assert_eq!(p["asking"], false, "it is not worth waiting for them");
        assert_eq!(p["starting"], false);
        // a change of the plan asks again, but the layout is known already
        r.set_plan(Plan::test());
        let p = progress(&r);
        assert_eq!(
            (&p["asking"], &p["starting"]),
            (&true.into(), &false.into())
        );
    }

    #[test]
    fn a_silent_sensor_is_reported_once() {
        let (r, asked) = connect(180.0, |q| match q {
            0 => (1..=40).filter(|a| *a != 15).collect(),
            _ => vec![],
        });
        assert_eq!(r.silent_sensors(), [15]);
        let told: Vec<_> = r
            .notices
            .iter()
            .filter(|n| n.2.contains("questions: 15."))
            .collect();
        assert_eq!(told.len(), 1, "{:?}", r.notices);
        let why = r.not_free(Instant::now(), 15).unwrap();
        assert!(why.contains("after repeated questions"), "{why}");
        // three rounds at once, then one in a minute
        let starts: Vec<f64> = asked.iter().filter(|a| a.1 == 0).map(|a| a.0).collect();
        assert!(starts[2] < 25.0, "{starts:?}");
        assert!(
            starts[3..].windows(2).all(|w| w[1] - w[0] >= 60.0),
            "{starts:?}"
        );
        assert!(starts.len() > 4, "{starts:?}");
    }

    /// Connects to detectors that say nothing about free sections by themselves.
    fn mute(detectors: Detectors) -> Bench {
        let mut z = Bench::new();
        z.s.detectors = detectors;
        z.r.handle_event(z.wall(), z.t, &Event::Disconnected("test".into()));
        z.r.handle_event(z.wall(), z.t, &Event::Connected);
        z.sent.clear();
        z
    }

    fn power_messages(z: &Bench) -> Vec<u8> {
        let all = z.sent.iter().map(|b| b[0]);
        all.filter(|b| matches!(b, 0x82 | 0x83)).collect()
    }

    #[test]
    fn detectors_are_woken_without_a_power_cut() {
        let mut z = mute(Detectors::ReportAfterPowerOn);
        z.run(1.0);
        // what the real ones do: only the occupied sections are known from the answers
        assert_eq!(z.r.silent_sensors().len(), 29);
        z.run(1.5);
        assert!(z.r.silent_sensors().is_empty() && z.s.power);
        assert_eq!(z.r.not_free(z.t, 15), None);
        assert_eq!(z.r.not_free(z.t, 5), Some("is not free"));
        z.run(120.0);
        assert!(z.r.asking.is_none());
        assert_eq!(power_messages(&z), [0x83], "only once");
        let told = z.r.notices.iter().filter(|n| n.2.contains("power"));
        assert_eq!(told.count(), 0, "the power has not changed");
    }

    #[test]
    fn power_off_and_on_when_nothing_else_helps() {
        let mut z = mute(Detectors::ReportAfterPowerCut);
        z.run(9.0);
        assert_eq!(power_messages(&z), [0x83]);
        z.run(3.0);
        assert_eq!((power_messages(&z), z.s.power), (vec![0x83, 0x82], false));
        assert!(z.r.not_free(z.t, 15).unwrap().contains("no power"));
        z.run(5.0);
        assert_eq!(power_messages(&z), [0x83, 0x82, 0x83]);
        assert!(z.r.silent_sensors().is_empty() && z.s.power);
        z.run(120.0);
        assert_eq!(power_messages(&z).len(), 3, "only once");
    }

    #[test]
    fn power_stays_on_when_detectors_answer() {
        let mut z = Bench::new();
        z.run(60.0);
        assert_eq!(power_messages(&z), [0x83]);
        // one broken sensor is not a reason for it either
        let mut z = mute(Detectors::ReportAfterPowerOn);
        let mut plan = z.r.plan().clone();
        plan.sections[0].sensor = Some(99);
        z.r.set_plan(plan);
        z.run(60.0);
        assert_eq!(z.r.silent_sensors(), [99]);
        assert_eq!(power_messages(&z), [0x83]);
    }

    #[test]
    fn power_is_not_touched_under_a_moving_train() {
        // our own train, and a train of another throttle
        for why in ["own", "foreign"] {
            let mut z = mute(Detectors::ReportAfterPowerCut);
            z.run(0.5);
            match why {
                "own" => {
                    z.command("acquire 11").unwrap();
                    z.command("speed 11 20").unwrap();
                }
                _ => z.receive(&encode::speed(9, 40)),
            }
            z.run(60.0);
            assert_eq!(power_messages(&z), [0x83], "{why}");
        }
    }

    #[test]
    fn detectors_do_not_turn_on_what_somebody_stopped() {
        for message in [encode::power(false), encode::emergency_stop()] {
            let mut z = mute(Detectors::ReportAfterPowerOn);
            z.s.receive(&message);
            z.receive(&message);
            z.run(60.0);
            assert!(power_messages(&z).is_empty(), "{message:?}");
        }
    }

    #[test]
    fn the_user_decides_about_the_power() {
        for command in ["power 0", "stop"] {
            let mut z = mute(Detectors::ReportAfterPowerCut);
            z.run(11.0);
            assert_eq!(power_messages(&z), [0x83, 0x82]);
            z.command(command).unwrap();
            z.run(60.0);
            assert_eq!(power_messages(&z).last(), Some(&0x82), "{command}");
        }
        // the program must not end with the power off
        let mut z = mute(Detectors::ReportAfterPowerCut);
        z.run(11.0);
        z.r.shut_down(z.t);
        z.run(0.5);
        assert_eq!(power_messages(&z), [0x83, 0x82, 0x83]);
    }

    #[test]
    fn talking_detectors_do_not_stop_the_questions() {
        // one section keeps reporting all the time
        let (_, asked) = connect(50.0, |_| vec![3; 3]);
        assert!(asked.len() > 8, "{asked:?}");
    }

    #[test]
    fn long_lists() {
        assert_eq!(list(&[3, 15]), "3, 15");
        let all: Vec<u16> = (1..=40).collect();
        assert!(list(&all).ends_with("11, 12 and others (28)"));
    }
}
