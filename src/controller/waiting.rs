//! Routes set by hand that wait until they can be set.
//!
//! They wait in the order in which the user has entered them. A later one may go first only when it
//! needs nothing of those before it. A waiting route is never set by force: whatever would need
//! a confirmation makes it wait too. Everything that stops the trains empties the queue, so that
//! no signal clears unexpectedly.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use super::{json_list, text_json, Controller};
use crate::lang::pick;
use crate::tr;

const PERIOD: Duration = Duration::from_millis(500);
const MOST: usize = 20;

pub(super) struct WaitingRoute {
    id: u16,
    signal: usize,
    section: usize,
    shunting: bool,
    /// Why it has not been set yet.
    why: String,
}

/// Sections and switches that a route needs.
#[derive(Default)]
struct Needs(BTreeSet<usize>, BTreeSet<u16>);

impl Needs {
    fn meet(&self, other: &Needs) -> bool {
        !self.0.is_disjoint(&other.0) || !self.1.is_disjoint(&other.1)
    }
}

#[derive(Default)]
pub(super) struct Waiting {
    routes: Vec<WaitingRoute>,
    last: u16,
    tried: Option<Instant>,
    /// One of them is being set. The user has read the notes on its way before.
    pub(super) setting: bool,
}

impl Controller {
    pub(super) fn queue_route(
        &mut self,
        signal: usize,
        section: usize,
        shunting: bool,
        force: bool,
    ) -> Result<(), String> {
        let section = self.tracks.section(section).ok_or(pick(
            "this section is not in the plan",
            "tenhle úsek není v plánu",
            "dieser Abschnitt ist nicht im Gleisplan",
        ))?;
        let found = self.tracks.find(signal, section, shunting)?;
        let mut notes = found.iter().map(|&i| self.notes_on(&self.tracks.routes[i]));
        // one way without any notes is enough
        if let (Some(first), false) = (notes.next().filter(|n| !n.is_empty()), force) {
            if notes.all(|n| !n.is_empty()) {
                return Err(format!("CONFIRM: {}", first.join("; ")));
            }
        }
        let all = &self.waiting.routes;
        let same =
            |w: &WaitingRoute| (w.signal, w.section, w.shunting) == (signal, section, shunting);
        if all.iter().any(same) {
            return Err(tr!(
                "this route is waiting already",
                "tahle cesta už čeká",
                "diese Fahrstraße wartet bereits"
            ));
        }
        if all.len() >= MOST {
            return Err(tr!(
                "too many routes are waiting",
                "čeká už příliš mnoho cest",
                "es warten bereits zu viele Fahrstraßen"
            ));
        }
        self.waiting.last = self.waiting.last.wrapping_add(1);
        let id = self.waiting.last;
        self.waiting.routes.push(WaitingRoute {
            id,
            signal,
            section,
            shunting,
            why: String::new(),
        });
        self.waiting.tried = None;
        Ok(())
    }

    /// The user does not want it any more.
    pub(super) fn leave_queue(&mut self, id: u16) {
        self.waiting.routes.retain(|w| w.id != id);
    }

    /// The trains have been stopped, or nobody knows where they are.
    pub(super) fn empty_queue(&mut self) {
        if self.waiting.routes.is_empty() {
            return;
        }
        self.waiting.routes.clear();
        self.notify(pick(
            "the waiting train routes were cancelled",
            "čekající jízdní cesty se zrušily",
            "die wartenden Fahrstraßen wurden gelöscht",
        ));
    }

    pub(super) fn queue_step(&mut self, now: Instant) {
        let recent = |t: Instant| now.saturating_duration_since(t) < PERIOD;
        if self.waiting.routes.is_empty()
            || self.waiting.tried.is_some_and(recent)
            || self.may_control().is_err()
        {
            return;
        }
        self.waiting.tried = Some(now);
        self.waiting.setting = true;
        let mut before: Vec<(Needs, String)> = vec![];
        for mut w in std::mem::take(&mut self.waiting.routes) {
            let needs = self.needs_of(&w);
            let result = match before.iter().find(|b| b.0.meet(&needs)) {
                Some((_, name)) => Err(tr!(
                    "after the route to {name}",
                    "až po cestě na {name}",
                    "nach der Fahrstraße nach {name}"
                )),
                None => self.set_route(now, w.signal, w.section, w.shunting, false),
            };
            if let Err(why) = result {
                w.why = why.trim_start_matches("CONFIRM: ").into();
                before.push((needs, self.section_name(w.section)));
                self.waiting.routes.push(w);
            }
        }
        self.waiting.setting = false;
    }

    fn needs_of(&self, w: &WaitingRoute) -> Needs {
        let mut all = Needs::default();
        let found = self.tracks.find(w.signal, w.section, w.shunting);
        for i in found.unwrap_or_default() {
            let r = &self.tracks.routes[i];
            all.0.insert(r.start);
            for p in &r.parts {
                all.0.insert(p.section);
                all.0.extend(&p.crossings);
            }
            all.1.extend(r.all_switches().map(|s| s.0));
        }
        all
    }

    pub(super) fn queue_json(&self) -> String {
        json_list(self.waiting.routes.iter().map(|w| {
            format!(
                "{{\"id\":{},\"signal\":{},\"section\":{},\"shunting\":{},\"why\":{}}}",
                w.id,
                w.signal,
                w.section,
                w.shunting,
                text_json(&w.why)
            )
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::super::may_start;
    use super::super::tests::Bench;

    impl Bench {
        fn queue(&mut self, from: &str, to: u16) -> Result<(), String> {
            let p = format!("queue {} {} 0", self.signal(from), self.section(to));
            self.command(&p)
        }

        fn queued(&self) -> usize {
            self.r.waiting.routes.len()
        }
    }

    #[test]
    fn routes_wait_in_their_order() {
        let mut z = Bench::settled();
        // the track is occupied, so the route would need a confirmation
        z.report(29, true);
        z.queue("Sig-1-C", 29).unwrap();
        assert!(z.queue("Sig-1-C", 29).is_err(), "only once");
        z.run(3.0);
        assert_eq!((z.queued(), z.r.locks.len()), (1, 0));
        assert!(
            z.r.queue_json().contains("is occupied"),
            "{}",
            z.r.queue_json()
        );
        // from the same track, so it has to wait for the first one
        let other =
            z.r.tracks.routes.iter().find(|r| {
                r.signal == z.signal("Sig-1-C") && r.target != z.section(29) && !r.shunting
            });
        if let Some(to) = other.and_then(|r| z.r.plan.sections[r.target].sensor) {
            z.queue("Sig-1-C", to).unwrap();
            z.run(1.0);
            assert_eq!(z.queued(), 2);
            assert!(z.r.queue_json().contains("after the route to"));
            let id = z.r.waiting.routes[1].id;
            z.command(&format!("unqueue {id}")).unwrap();
        }
        z.report(29, false);
        z.run(8.0);
        assert_eq!(z.queued(), 0);
        assert!(z.clear("Sig-1-C"));
        z.cancel_from("Sig-1-C");
        z.run(1.0);

        // a note is confirmed at once, the route does not wait for it
        let target = z.section(29);
        z.command(&format!("mark section {target} 0 dirty"))
            .unwrap();
        let e = z.queue("Sig-1-C", 29).unwrap_err();
        assert!(e.starts_with("CONFIRM") && e.contains("dirty"), "{e}");
        let p = format!("queue {} {target} 0 1", z.signal("Sig-1-C"));
        z.command(&p).unwrap();
        z.run(5.0);
        assert!(z.queued() == 0 && z.clear("Sig-1-C"));
        z.cancel_from("Sig-1-C");
        z.command(&format!("mark section {target} 0")).unwrap();
        z.run(1.0);

        for stop in ["stop", "power 0", "connection", "panel"] {
            z.command("power 1").unwrap();
            z.run(5.0);
            z.report(29, true);
            z.queue("Sig-1-C", 29).unwrap();
            z.run(1.0);
            assert_eq!(z.queued(), 1, "{stop}");
            match stop {
                "connection" => {
                    let lost = crate::lbserver::Event::Disconnected("test".into());
                    z.r.handle_event(z.wall(), z.t, &lost);
                    assert_eq!(z.queued(), 0);
                    let back = crate::lbserver::Event::Connected;
                    z.r.handle_event(z.wall(), z.t, &back);
                    z.run(3.0);
                }
                "panel" => {
                    z.panel = false;
                    z.run(7.0);
                    z.panel = true;
                }
                _ => z.command(stop).unwrap(),
            }
            assert_eq!(z.queued(), 0, "{stop}");
        }
        assert!(may_start("queue 1 2 0"));
        assert!(z.command("queue 9999 2 0").is_err());
    }
}
