//! Locomotives in the list of the command station. Only the Central Station 2 and 3 of
//! Märklin send it so far: an mfx locomotive has its number only from them.

use crate::lang::pick;
use crate::tr;
use std::time::{Duration, Instant};

use super::{text_json, Controller};
use crate::encode::{self, Inner};
use crate::stations::{Listed, System};
use crate::vehicle_address as address;

/// The driver asks three times within this time, see `stations/marklin.rs`.
const PATIENCE: Duration = Duration::from_secs(15);

#[derive(Debug, Default)]
pub(super) struct Listing {
    asked: Option<Instant>,
    /// Counts the ends of questions, so that a page knows when its own one is over.
    ends: u32,
    /// None = the command station has not answered.
    known: Option<Vec<Listed>>,
}

impl Controller {
    /// The command station makes a difference between DCC, Motorola and mfx.
    pub(super) fn has_protocols(&self) -> bool {
        self.system == System::Marklin
    }

    /// Other command stations would take an mfx or Motorola locomotive for a DCC one.
    pub(super) fn can_address(&self, a: u16) -> Result<(), String> {
        let other = |a: &u16| !address::is_dcc(*a);
        match self.members(a).into_iter().find(other) {
            Some(a) if !self.has_protocols() && !self.simulator => Err(tr!(
                "{} has the address {}, only the Central Station 2 and 3 can drive it",
                "{} má adresu {}, umí ji řídit jen Central Station 2 a 3",
                "{} hat die Adresse {}, nur die Central Station 2 und 3 kann sie steuern",
                self.plan.loco_name(a),
                address::shown(a)
            )),
            _ => Ok(()),
        }
    }

    pub(super) fn ask_locomotives(&mut self, now: Instant) -> Result<(), String> {
        self.may_control()?;
        if !self.has_protocols() {
            return Err(pick(
                "this command station does not send a list of locomotives",
                "tahle centrála seznam lokomotiv neposílá",
                "diese Zentrale sendet keine Lokliste",
            )
            .into());
        }
        if !self.state.connected {
            return Err(pick(
                "there is no connection to the command station",
                "není spojení s centrálou",
                "keine Verbindung zur Zentrale",
            )
            .into());
        }
        if self.listing.asked.is_none() {
            self.listing.asked = Some(now);
            self.enqueue(now, encode::inner(Inner::AskLocomotives));
        }
        Ok(())
    }

    pub(super) fn locomotives_listed(&mut self, json: &str) {
        if let Ok(all) = serde_json::from_str(json) {
            self.end_listing(Some(all));
        }
    }

    pub(super) fn end_listing(&mut self, known: Option<Vec<Listed>>) {
        let ends = self.listing.ends + 1;
        self.listing = Listing {
            asked: None,
            ends,
            known,
        };
    }

    /// The list may never come.
    pub(super) fn watch_listing(&mut self, now: Instant) {
        let late = |t: Instant| now.saturating_duration_since(t) >= PATIENCE;
        if self.listing.asked.is_some_and(late) {
            self.end_listing(None);
            self.notify(tr!(
                "The command station has not sent its list of locomotives",
                "Centrála neposlala svůj seznam lokomotiv",
                "Die Zentrale hat ihre Lokliste nicht gesendet"
            ));
        }
    }

    /// `all` has `[address, name]`, null when there is no list.
    pub(super) fn listing_json(&self) -> String {
        let one = |l: &Listed| format!("[{},{}]", l.address, text_json(&l.name));
        let all = self.listing.known.as_ref();
        let all = all.map(|all| format!("[{}]", super::json_list(all.iter().map(one))));
        let all = all.unwrap_or_else(|| "null".into());
        format!("{{\"ends\":{},\"all\":{all}}}", self.listing.ends)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Bench;
    use super::*;
    use crate::plan::Plan;
    use serde_json::json;

    const MOTOROLA: u16 = 10_024;
    const MFX: u16 = 11_005;

    /// Locomotives 11 and 17 of the plan have a Motorola and an mfx decoder.
    fn bench() -> Bench {
        let mut plan = Plan::test();
        for (old, new) in [(11, MOTOROLA), (17, MFX)] {
            for l in plan.locomotives.iter_mut().filter(|l| l.address == old) {
                l.address = new;
            }
            for t in plan.trains.iter_mut().filter(|t| t.address == old) {
                t.address = new;
            }
        }
        plan.motorola_accessories = true;
        Bench::on(plan, Some((System::Marklin, false)))
    }

    #[test]
    fn locomotives_and_switches_of_marklin() {
        let mut z = bench();
        for a in [MOTOROLA, MFX] {
            z.command(&format!("acquire {a}")).unwrap();
            z.run(4.0);
            z.command(&format!("speed {a} 40")).unwrap();
            z.command(&format!("function {a} 3 1")).unwrap();
            z.run(2.0);
            let train = z.s.trains.iter().find(|t| t.address == a).unwrap();
            assert!(train.mm_s > 1.0, "{a}: {}", train.place());
            let state = z.state();
            let all = state["throttles"].as_array().unwrap();
            let t = all.iter().find(|t| t["address"] == a).unwrap();
            assert_eq!((&t["speed"], &t["functions"]), (&json!(40), &json!(8)));
            z.command(&format!("speed {a} 0")).unwrap();
            z.run(2.0);
        }
        z.command("switch 200 0").unwrap();
        z.run(2.0);
        assert_eq!(z.state()["switches"]["200"], json!(false));
    }

    #[test]
    fn list_of_locomotives() {
        let mut z = bench();
        assert_eq!(z.state()["protocols"], json!(true));
        assert_eq!(z.state()["listed"], json!({"ends": 0, "all": null}));
        z.r.command(z.t, "ask-locomotives").unwrap();
        assert_eq!(z.state()["listed"]["ends"], json!(0));
        z.run(2.0);
        let expected = json!([
            [3, "V 200"],
            [MOTOROLA, "BR 24 \"alt\""],
            [MFX, "Ae 6/6 Zürich"]
        ]);
        assert_eq!(z.state()["listed"], json!({"ends": 1, "all": expected}));
        // the answer never comes
        z.other = None;
        z.command("ask-locomotives").unwrap();
        z.run(20.0);
        assert_eq!(z.state()["listed"], json!({"ends": 2, "all": null}));
        assert!(z.said("has not sent its list"));
    }

    #[test]
    fn other_systems_refuse_them() {
        let mut z = bench();
        z.r.set_system(System::Z21);
        z.r.simulator = false;
        let e = z.command(&format!("acquire {MFX}")).unwrap_err();
        assert!(e.contains("mfx 5"), "{e}");
        let e = z.command("ask-locomotives").unwrap_err();
        assert!(e.contains("does not send"), "{e}");
        let order = format!("{{\"action\":\"read\",\"address\":{MFX},\"cvs\":[\"1\"]}}");
        let e = z.r.program(z.t, &order).unwrap_err();
        assert!(e.contains("only DCC"), "{e}");
    }
}
