//! Turntables and traversers: moves the bridge and knows where it stands. The place follows
//! from the commands that pass through the command station, also from other throttles.

use crate::lang::pick;
use crate::tr;
use std::time::{Duration, Instant};

use super::{json_list, Controller};
use crate::turntables::Place;

/// The bridge of one table.
#[derive(Clone, Copy, Default)]
pub(super) struct Bridge {
    /// Where it stands or is going to; None = nobody knows.
    place: Option<Place>,
    /// It is moving until then.
    until: Option<Instant>,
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
    }

    /// A command for an output has gone through the command station.
    pub(super) fn bridge_heard(&mut self, now: Instant, command: (u16, bool)) {
        for (t, b) in self.plan.turntables.iter().zip(&mut self.bridges) {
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
        let Some((track, _)) = self.bridges[table].place else {
            return Some(
                pick(
                    "nobody knows where the bridge stands",
                    "není známo, kde most stojí",
                    "es ist nicht bekannt, wo die Brücke steht",
                )
                .into(),
            );
        };
        let ends = std::iter::once(track).chain(t.opposite(track));
        ends.map(|i| &t.tracks[i]).find_map(|k| {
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
        if bridge.moves(now) {
            return Err(tr!(
                "{name} is still moving, wait until it stops",
                "{name} se ještě pohybuje, počkejte, až se zastaví",
                "{name} bewegt sich noch, warten Sie, bis sie steht"
            ));
        }
        if bridge.place == Some(to) {
            return Ok(());
        }
        let Some((address, straight)) = t.command_to(to, bridge.place) else {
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
        self.set_switch(now, address, straight);
        Ok(())
    }

    pub(super) fn bridges_step(&mut self, now: Instant) {
        for b in self.bridges.iter_mut().filter(|b| !b.moves(now)) {
            b.until = None;
        }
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
        // the bridge is elsewhere, so the locomotive falls into the pit
        z.s.receive(&crate::encode::switch(11, true, true));
        z.command(&format!("acquire {a}")).unwrap();
        z.run(6.0);
        z.command(&format!("speed {a} 60")).unwrap();
        z.run(20.0);
        assert!(z.s.trains[0].crashed);
    }
}
