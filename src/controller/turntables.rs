//! Turntables and traversers: moves the bridge and knows where it stands. The place follows
//! from the commands that pass through the command station, also from other throttles. Only
//! DCC-EX reports it for the turntables that it has under their own numbers.

use crate::lang::pick;
use crate::tr;
use std::time::{Duration, Instant};

use super::{json_list, Controller};
use crate::encode::{self, Inner, Moves};
use crate::stations::System;
use crate::turntables::{Place, TableTrack};

/// The command station answers a command for its turntable at once.
const ANSWER: Duration = Duration::from_secs(3);

/// The bridge of one table.
#[derive(Clone, Copy, Default)]
pub(super) struct Bridge {
    /// Where it stands or is going to; None = nobody knows.
    place: Option<Place>,
    /// It is moving until then.
    until: Option<Instant>,
    /// The command station will say when it stops; `until` is then only the last moment.
    reports: bool,
    /// The command that the command station has not answered yet has to be answered by then.
    answer: Option<Instant>,
}

impl Bridge {
    fn moves(&self, now: Instant) -> bool {
        self.until.is_some_and(|t| now < t)
    }
}

impl Controller {
    pub(super) fn forget_bridges(&mut self) {
        let all = self.plan.turntables.iter();
        self.bridges = all.map(|_| Bridge::default()).collect();
        self.ask_bridges = true;
    }

    /// Turntables with a number of their own are known only to DCC-EX, and the simulator
    /// plays them. Nobody else may get these messages, above all no real LocoNet.
    fn has_own_tables(&self) -> bool {
        self.simulator || self.has_time()
    }

    /// The command station passes the model time on.
    pub(super) fn has_time(&self) -> bool {
        matches!(self.system, System::DccExTcp | System::DccExSerial)
    }

    /// The command station says where a bridge is.
    pub(super) fn bridge_reported(&mut self, now: Instant, number: u16, position: u8, m: Moves) {
        let mut all = self.plan.turntables.iter().zip(&mut self.bridges);
        let Some((t, b)) = all.find(|(t, _)| t.dcc_ex == Some(number)) else {
            return;
        };
        let end = now + Duration::from_secs_f64(t.time);
        *b = Bridge {
            place: t.place_at(position),
            until: (m != Moves::Stands).then_some(end),
            reports: m == Moves::UntilReport,
            answer: None,
        };
    }

    /// A command for an output has gone through the command station.
    pub(super) fn bridge_heard(&mut self, now: Instant, command: (u16, bool)) {
        let all = self.plan.turntables.iter().zip(&mut self.bridges);
        for (t, b) in all.filter(|(t, _)| t.dcc_ex.is_none()) {
            // the command station may repeat it, that is no other half a turn
            if t.half_turn == Some(command) && b.moves(now) {
                continue;
            }
            let Some(place) = t.place_by(command, b.place) else {
                continue;
            };
            if b.place != Some(place) {
                b.place = Some(place);
                b.until = Some(now + Duration::from_secs_f64(t.time));
            }
        }
    }

    /// Why a train may stand on the edge of the bridge; None = it surely does not.
    fn over_the_edge(&self, now: Instant, table: usize) -> Option<String> {
        let t = &self.plan.turntables[table];
        if t.sensor.is_some_and(|s| self.not_free(now, s).is_none()) {
            return None;
        }
        if self.bridges[table].place.is_none() {
            return Some(
                pick(
                    "nobody knows where the bridge stands",
                    "není známo, kde most stojí",
                    "es ist nicht bekannt, wo die Brücke steht",
                )
                .into(),
            );
        }
        self.bridge_ends(table).find_map(|k| {
            let section = self.plan.section_ending_at(k.x, k.y)?;
            let section = self.tracks.section(section)?;
            if let Some(a) = self.owned_by_other(section, None) {
                return Some(tr!(
                    "{} is on track {}",
                    "{} je na koleji {}",
                    "{} steht auf Gleis {}",
                    self.train_name(a),
                    k.name
                ));
            }
            let why = self.not_free(now, self.sensor(section)?)?;
            Some(tr!(
                "track {} {why}",
                "úsek koleje {} {why}",
                "der Abschnitt von Gleis {} {why}",
                k.name
            ))
        })
    }

    /// The tracks to which the bridge leads.
    fn bridge_ends(&self, table: usize) -> impl Iterator<Item = &TableTrack> {
        let t = &self.plan.turntables[table];
        let place = self.bridges[table].place.map(|(track, _)| track);
        let ends = place.into_iter().chain(place.and_then(|k| t.opposite(k)));
        ends.map(|i| &t.tracks[i])
    }

    /// Sections from which a train can get onto the bridge now. When nobody knows where it
    /// stands, all that end at the table.
    pub(super) fn at_bridge(&self, now: Instant, table: usize) -> Vec<usize> {
        let b = &self.bridges[table];
        let section = |k: &TableTrack| {
            let section = self.plan.section_ending_at(k.x, k.y)?;
            self.tracks.section(section)
        };
        match b.place {
            _ if b.moves(now) => vec![],
            Some(_) => self.bridge_ends(table).filter_map(section).collect(),
            None => {
                let all = self.plan.turntables[table].tracks.iter();
                all.filter_map(section).collect()
            }
        }
    }

    pub(super) fn move_bridge(
        &mut self,
        now: Instant,
        table: usize,
        to: Place,
        force: bool,
    ) -> Result<(), String> {
        let t = self.plan.turntables.get(table);
        let Some(t) = t.filter(|t| to.0 < t.tracks.len()) else {
            return Err(tr!(
                "the track of the turntable is not in the plan",
                "kolej točny není v plánu",
                "das Gleis der Drehscheibe ist nicht im Gleisplan"
            ));
        };
        let (name, bridge) = (&t.name, self.bridges[table]);
        if t.dcc_ex.is_some() && !self.has_own_tables() {
            return Err(tr!(
                "{name}: only the command station DCC-EX can move this turntable",
                "{name}: tuhle točnu umí otočit jen centrála DCC-EX",
                "{name}: Nur die Zentrale DCC-EX kann diese Drehscheibe bewegen"
            ));
        }
        if bridge.moves(now) || bridge.answer.is_some() {
            return Err(tr!(
                "{name} is still moving, wait until it stops",
                "{name} se ještě pohybuje, počkejte, až se zastaví",
                "{name} bewegt sich noch, warten Sie, bis sie steht"
            ));
        }
        if bridge.place == Some(to) {
            return Ok(());
        }
        let command = t.command_to(to, bridge.place);
        if command.is_none() && t.dcc_ex.is_some() {
            return Err(tr!(
                "{name}: track {} has no position for the other end of the bridge",
                "{name}: kolej {} nemá polohu pro druhý konec mostu",
                "{name}: Gleis {} hat keine Position für das andere Ende der Brücke",
                t.tracks[to.0].name
            ));
        }
        let Some((address, straight)) = command else {
            return Err(tr!(
                "{name}: the other end can come here only after the bridge stands at this track",
                "{name}: druhým koncem sem může, až když most u téhle koleje stojí",
                "{name}: Das andere Ende kann erst hierher, wenn die Brücke an diesem Gleis steht"
            ));
        };
        if let (Some(why), false) = (self.over_the_edge(now, table), force) {
            return Err(tr!(
                "OCCUPIED: {name}: {why}. The whole train has to be on the bridge or off it",
                "OCCUPIED: {name}: {why}. Vlak musí být celý na mostě, nebo celý mimo něj",
                "OCCUPIED: {name}: {why}. Der Zug muss ganz auf der Brücke oder ganz daneben stehen"
            ));
        }
        if let Some(number) = t.dcc_ex {
            let turn = Inner::Turn {
                table: number,
                position: address as u8,
            };
            self.enqueue(now, encode::inner(turn));
            self.bridges[table].answer = Some(now + ANSWER);
        } else {
            self.set_switch(now, address, straight);
        }
        Ok(())
    }

    pub(super) fn bridges_step(&mut self, now: Instant) {
        if self.ask_bridges && self.in_control() {
            self.ask_bridges = false;
            if self.has_own_tables() {
                let numbers = self.plan.turntables.iter().filter_map(|t| t.dcc_ex);
                for table in numbers.collect::<Vec<_>>() {
                    self.enqueue(now, encode::inner(Inner::AskTable(table)));
                }
            }
        }
        let mut news = vec![];
        for (t, b) in self.plan.turntables.iter().zip(&mut self.bridges) {
            let name = &t.name;
            if b.until.is_some() && !b.moves(now) {
                b.until = None;
                if std::mem::take(&mut b.reports) {
                    b.place = None;
                    news.push(tr!(
                        "{name} has not reported that it stopped, check where the bridge stands",
                        "{name} neohlásila, že zastavila, zkontrolujte, kde most stojí",
                        "{name} hat nicht gemeldet, dass sie steht, prüfen Sie, wo die Brücke steht"
                    ));
                }
            }
            if b.answer.is_some_and(|t| now >= t) {
                b.answer = None;
                news.push(tr!(
                    "{name}: DCC-EX has not accepted the command",
                    "{name}: DCC-EX povel nepřijalo",
                    "{name}: DCC-EX hat den Befehl nicht angenommen"
                ));
            }
        }
        news.into_iter().for_each(|t| self.notify(t));
    }

    /// Track, whether the other end is there, and whether it is still moving.
    pub(super) fn bridges_json(&self) -> String {
        json_list(self.bridges.iter().map(|b| match b.place {
            Some((track, other)) => format!("[{track},{other},{}]", b.until.is_some()),
            None => "null".into(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Bench;
    use super::*;
    use crate::plan::Plan;

    fn bridge(z: &Bench) -> serde_json::Value {
        z.state()["turntables"][0].clone()
    }

    fn at(z: &Bench, a: u16) -> Vec<u16> {
        z.s.sensors_under(a)
    }

    /// A locomotive goes from the line to the shed over the bridge, which turns it round.
    #[test]
    fn over_the_bridge() {
        let mut z = Bench::on(Plan::with_turntable(), None);
        let a = z.r.plan.locomotives[0].address;
        assert_eq!(at(&z, a), [1]);
        assert!(bridge(&z).is_null());
        // it stands on the line, but the bridge itself is free
        z.command("turntable 0 0 0").unwrap();
        z.run(1.0);
        assert_eq!(bridge(&z), serde_json::json!([0, false, true]));
        let e = z.command("turntable 0 1 0").unwrap_err();
        assert!(e.contains("still moving"), "{e}");
        z.run(5.0);
        assert_eq!(bridge(&z), serde_json::json!([0, false, false]));
        z.command(&format!("acquire {a}")).unwrap();
        z.run(1.0);
        z.command(&format!("speed {a} 40")).unwrap();
        while !at(&z, a).contains(&4) {
            z.run(0.1);
        }
        // half of it is still on the line
        z.command(&format!("speed {a} 0")).unwrap();
        z.run(1.0);
        assert_eq!(at(&z, a), [1, 4]);
        let e = z.command("turntable 0 2 0").unwrap_err();
        assert!(e.starts_with("OCCUPIED:"), "{e}");
        z.command(&format!("speed {a} 40")).unwrap();
        while at(&z, a).contains(&1) {
            z.run(0.05);
        }
        z.command(&format!("speed {a} 0")).unwrap();
        z.run(6.0);
        assert_eq!(at(&z, a), [4]);
        // now it turns round, and drives back to the shed
        let e = z.command("turntable 0 2 1").unwrap_err();
        assert!(e.contains("only after the bridge stands"), "{e}");
        z.command("turntable 0 2 0").unwrap();
        z.run(6.0);
        z.command("turntable 0 2 1").unwrap();
        z.run(6.0);
        assert_eq!(bridge(&z), serde_json::json!([2, true, false]));
        z.command(&format!("speed {a} 40")).unwrap();
        while !at(&z, a).contains(&3) {
            z.run(0.1);
        }
        z.no_accident();
    }

    #[test]
    fn another_throttle_and_accidents() {
        let mut z = Bench::on(Plan::with_turntable(), None);
        let a = z.r.plan.locomotives[0].address;
        z.receive(&crate::encode::switch(10, false, true));
        z.receive(&crate::encode::switch(13, true, true));
        assert_eq!(bridge(&z)[1], false, "it has not finished the first turn");
        z.run(6.0);
        z.receive(&crate::encode::switch(13, true, true));
        z.run(6.0);
        assert_eq!(bridge(&z), serde_json::json!([1, true, false]));
        // the bridge is elsewhere, so the locomotive stops in front of the pit
        z.s.receive(&crate::encode::switch(11, true, true));
        z.command(&format!("acquire {a}")).unwrap();
        z.run(6.0);
        z.command(&format!("speed {a} 60")).unwrap();
        z.run(20.0);
        assert_eq!(z.s.trains[0].stuck, Some(true));
    }

    /// DCC-EX moves its turntable by itself and says where it is.
    #[test]
    fn turntable_of_dcc_ex() {
        let mut z = Bench::on(Plan::with_ex_turntable(), Some((System::DccExTcp, false)));
        assert!(bridge(&z).is_null(), "it stands where no track is");
        z.command("turntable 0 1 0").unwrap();
        assert_eq!(bridge(&z), serde_json::json!([1, false, true]));
        let e = z.command("turntable 0 0 0").unwrap_err();
        assert!(e.contains("still moving"), "{e}");
        z.run(5.0);
        assert_eq!(bridge(&z), serde_json::json!([1, false, false]));
        let e = z.command("turntable 0 1 1").unwrap_err();
        assert!(e.contains("no position for the other end"), "{e}");
        z.command("turntable 0 2 1").unwrap();
        z.run(5.0);
        assert_eq!(bridge(&z), serde_json::json!([2, true, false]));
        // the place is known also after the plan has changed
        let mut plan = z.r.plan.clone();
        plan.turntables[0].time = 30.0;
        z.r.set_plan(plan);
        assert!(bridge(&z).is_null());
        z.run(1.0);
        assert_eq!(bridge(&z), serde_json::json!([2, true, false]));
        z.no_accident();
    }

    fn reported(z: &mut Bench, position: u8, moves: Moves) {
        let table = Inner::Table {
            table: 600,
            position,
            moves,
        };
        z.receive(&encode::inner(table));
    }

    #[test]
    fn missing_reports() {
        let mut z = Bench::on(Plan::with_ex_turntable(), None);
        // a real LocoNet must never get these messages
        z.r.simulator = false;
        z.r.forget_bridges();
        z.sent.clear();
        let e = z.command("turntable 0 1 0").unwrap_err();
        assert!(e.contains("only the command station DCC-EX"), "{e}");
        z.run(5.0);
        assert!(z.sent.iter().all(|b| encode::read_inner(b).is_none()));

        // somebody else moves it, and the end of the move does not come
        reported(&mut z, 2, Moves::UntilReport);
        assert_eq!(bridge(&z), serde_json::json!([1, false, true]));
        z.run(5.5);
        assert!(bridge(&z).is_null());
        assert!(z.state()["notices"]
            .to_string()
            .contains("has not reported"));
        // an accessory decoder never says it, there the time decides
        reported(&mut z, 3, Moves::Silently);
        z.run(5.5);
        assert_eq!(bridge(&z), serde_json::json!([2, false, false]));
        reported(&mut z, 0, Moves::Stands);
        assert!(bridge(&z).is_null());
    }

    /// The command station refuses a position that it does not have.
    #[test]
    fn refused_position() {
        let mut plan = Plan::with_ex_turntable();
        let mut z = Bench::on(plan.clone(), Some((System::DccExTcp, false)));
        plan.turntables[0].tracks[1].command.0 = 40;
        z.r.set_plan(plan);
        z.run(1.0);
        z.command("turntable 0 1 0").unwrap();
        z.run(3.5);
        assert!(z.state()["notices"]
            .to_string()
            .contains("has not accepted"));
        z.command("turntable 0 0 0").unwrap();
    }

    #[test]
    fn model_time_for_dcc_ex() {
        let mut z = Bench::on(Plan::test(), Some((System::DccExTcp, false)));
        let time = |z: &Bench| z.other.as_ref().unwrap().1.time();
        assert_eq!(time(&z), Some((360, 6)));
        z.command("clock 14 30").unwrap();
        assert_eq!(time(&z), Some((870, 6)));
        z.command("clock-rate 10").unwrap();
        z.run(6.5);
        assert_eq!(time(&z), Some((871, 10)));
        // it is not a thing for the list of messages
        assert!(!z.r.traffic_json().contains("JC"), "{}", z.r.traffic_json());
        for system in [None, Some((System::Z21, false))] {
            let mut z = Bench::on(Plan::test(), system);
            z.run(12.0);
            assert!(z.sent.iter().all(|b| encode::read_inner(b).is_none()));
        }
    }
}
