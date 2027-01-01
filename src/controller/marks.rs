//! Notes and closures that the user puts on tracks and switches while operating the layout.
//!
//! They belong to the operation, not to the drawing, so they are stored with the places of trains
//! and not in the plan. A note is only shown, and a route set by hand over it asks first. No
//! route leads to a closed track; a train that stands there may leave it. A closed switch
//! stays in its position for everybody.

use serde::{Deserialize, Serialize};

use super::{json_list, text_json, Controller};
use crate::route_table::Place;
use crate::routes::Route;
use crate::tr;

/// The longest text in characters.
const LONGEST: usize = 80;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Marked {
    Track(Place),
    /// By the address.
    Switch(u16),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mark {
    pub on: Marked,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub closed: bool,
    /// In which the switch has been closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<bool>,
}

impl Mark {
    /// The reason given to whoever wants to get there.
    fn why(&self) -> String {
        let word = tr!("closed", "výluka", "gesperrt");
        match (self.closed, self.text.as_str()) {
            (false, text) => text.into(),
            (true, "") => word,
            (true, text) => format!("{word}, {text}"),
        }
    }
}

impl Controller {
    /// The first section with the mark, if it is still in the plan.
    fn marked_section(&self, m: &Mark) -> Option<usize> {
        match &m.on {
            Marked::Track(place) => self.tracks.section(place.section(&self.plan)?),
            Marked::Switch(_) => None,
        }
    }

    fn track_mark(&self, section: usize) -> Option<&Mark> {
        let section = self.tracks.section(section);
        let mut all = self.memory.marks.iter();
        all.find(|m| section.is_some() && self.marked_section(m) == section)
    }

    fn switch_mark(&self, address: u16) -> Option<&Mark> {
        let mut all = self.memory.marks.iter();
        all.find(|m| m.on == Marked::Switch(address))
    }

    /// Why no train may get to the section now.
    pub(super) fn track_closed(&self, section: usize) -> Option<String> {
        let m = self.track_mark(section).filter(|m| m.closed)?;
        Some(format!("{}: {}", self.section_name(section), m.why()))
    }

    /// Why the switch may not get to the position now.
    pub(super) fn switch_closed(&self, address: u16, position: bool) -> Option<String> {
        let m = self.switch_mark(address).filter(|m| m.closed)?;
        (m.position != Some(position))
            .then(|| format!("{}: {}", self.switch_name(address), m.why()))
    }

    /// Why the route leads over something closed.
    pub(super) fn closed_on(&self, r: &Route) -> Option<String> {
        if self.memory.marks.is_empty() {
            return None;
        }
        let way = r.parts.iter().skip(r.approach.into()).map(|p| p.section);
        way.chain(r.beyond())
            .find_map(|s| self.track_closed(s))
            .or_else(|| r.all_switches().find_map(|s| self.switch_closed(s.0, s.1)))
    }

    /// What a person who sets the route should know.
    pub(super) fn notes_on(&self, r: &Route) -> Vec<String> {
        if self.waiting.setting {
            return vec![];
        }
        let tracks = r.parts.iter().filter_map(|p| {
            let m = self.track_mark(p.section).filter(|m| !m.closed)?;
            Some(format!("{}: {}", self.section_name(p.section), m.why()))
        });
        let switches = r.all_switches().filter_map(|s| {
            let m = self.switch_mark(s.0).filter(|m| !m.closed)?;
            Some(format!("{}: {}", self.switch_name(s.0), m.why()))
        });
        let mut all: Vec<String> = tracks.chain(switches).collect();
        all.dedup();
        all
    }

    /// `mark section|switch NUMBER 0|1 TEXT`: 1 = closed, 0 without a text removes the mark.
    pub(super) fn mark_command(&mut self, words: &[&str]) -> Result<(), String> {
        let wrong = || tr!("not understood", "nerozumím", "nicht verstanden");
        let [kind, number, closed @ ("0" | "1"), text @ ..] = words else {
            return Err(wrong());
        };
        let number: u16 = number.parse().map_err(|_| wrong())?;
        let closed = *closed == "1";
        let (on, position) = match *kind {
            "section" => {
                let Some(s) = self.tracks.section(number.into()) else {
                    return Err(tr!(
                        "this section is not in the plan",
                        "tenhle úsek není v plánu",
                        "dieser Abschnitt ist nicht im Gleisplan"
                    ));
                };
                (Marked::Track(Place::of_section(&self.plan, s)), None)
            }
            "switch" => (
                Marked::Switch(number),
                self.position_to_close(number, closed)?,
            ),
            _ => return Err(wrong()),
        };
        let mark = Mark {
            on,
            text: text.join(" ").chars().take(LONGEST).collect(),
            closed,
            position,
        };
        self.memory.marks.retain(|m| m.on != mark.on);
        if closed || !mark.text.is_empty() {
            self.memory.marks.push(mark);
        }
        self.remember_marks();
        Ok(())
    }

    fn position_to_close(&self, address: u16, closed: bool) -> Result<Option<bool>, String> {
        let Some(v) = self.plan.switches.iter().find(|v| v.address == address) else {
            return Err(tr!(
                "switch {address} is not in the plan",
                "výhybka {address} není v plánu",
                "Weiche {address} ist nicht im Gleisplan"
            ));
        };
        if !closed {
            return Ok(None);
        }
        let name = v.title();
        if v.undriven {
            return Err(tr!(
                "{name} has no drive, close the track beside it instead",
                "{name} nemá přestavník, výluku dejte na kolej vedle ní",
                "{name} hat keinen Antrieb, sperren Sie stattdessen das Gleis daneben"
            ));
        }
        // an edit of the text must not change what has been closed
        let before = self.switch_mark(address).and_then(|m| m.position);
        let position = before.or_else(|| self.state.switches.get(&address).copied());
        if position.is_none() {
            return Err(tr!(
                "the position of {name} is not known, move it first",
                "{name} nemá známou polohu, nejdřív ji přestavte",
                "die Stellung von {name} ist nicht bekannt, stellen Sie sie zuerst"
            ));
        }
        Ok(position)
    }

    /// Marks whose track or switch is no longer in the plan. A closure must not disappear silently.
    pub(super) fn marks_follow(&mut self) {
        let (known, lost): (Vec<Mark>, Vec<Mark>) = std::mem::take(&mut self.memory.marks)
            .into_iter()
            .partition(|m| match m.on {
                Marked::Switch(a) => self.plan.switches.iter().any(|v| v.address == a),
                Marked::Track(_) => self.marked_section(m).is_some(),
            });
        self.memory.marks = known;
        for m in lost {
            let what = match &m.on {
                Marked::Track(place) => place.name(&self.plan),
                Marked::Switch(a) => tr!("switch {a}", "výhybka {a}", "Weiche {a}"),
            };
            self.notify(tr!(
                "{what} is no longer in the plan and its note is gone: {}",
                "{what} už v plánu není, její štítek zmizel: {}",
                "{what} ist nicht mehr im Gleisplan, der Hinweis ist entfallen: {}",
                m.why()
            ));
        }
    }

    /// [kind, index of the section or address of the switch, closed, text, position]
    pub(super) fn marks_json(&self) -> String {
        json_list(self.memory.marks.iter().filter_map(|m| {
            let (kind, number) = match m.on {
                Marked::Switch(a) => ("switch", usize::from(a)),
                Marked::Track(_) => ("section", self.marked_section(m)?),
            };
            let position = m.position.map_or("null".into(), |p| p.to_string());
            Some(format!(
                "[\"{kind}\",{number},{},{},{position}]",
                m.closed,
                text_json(&m.text)
            ))
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Bench;
    use super::super::{may_start, positions::Positions};
    use crate::plan::Plan;

    #[test]
    fn closed_track_and_switch() {
        let mut z = Bench::settled();
        let plan = Plan::test();
        let target = plan.section_with(29).unwrap();
        z.command(&format!("mark section {target} 1 broken rail"))
            .unwrap();
        let e = z.route("Sig-1-C", 29, "").unwrap_err();
        assert!(e.contains("closed, broken rail"), "{e}");
        assert!(z.route("Sig-1-C", 29, " 1").is_err(), "not even by force");
        // a note only asks
        z.command(&format!("mark section {target} 0 dirty"))
            .unwrap();
        let e = z.route("Sig-1-C", 29, "").unwrap_err();
        assert!(e.starts_with("CONFIRM") && e.contains("dirty"), "{e}");
        z.command(&format!("mark section {target} 0")).unwrap();
        z.route("Sig-1-C", 29, "").unwrap();
        z.cancel_from("Sig-1-C");
        z.run(1.0);

        // a switch on this route, closed in the other position
        let r = z.r.tracks.routes.iter().find(|r| {
            plan.signals[r.signal].name == "Sig-1-C" && r.target == target && !r.shunting
        });
        let (address, position) = *r.unwrap().all_switches().next().unwrap();
        let word = |p: bool| u8::from(p);
        z.command(&format!("switch {address} {}", word(!position)))
            .unwrap();
        z.command(&format!("mark switch {address} 1")).unwrap();
        for force in ["", " 1"] {
            let p = format!("switch {address} {}{force}", word(position));
            assert!(z.command(&p).unwrap_err().contains("closed"));
        }
        assert!(z.route("Sig-1-C", 29, " 1").is_err());
        z.command(&format!("switch {address} {}", word(!position)))
            .unwrap();

        // it is there again after a restart
        let text = serde_json::to_string(z.r.positions()).unwrap();
        let stored: Positions = serde_json::from_str(&text).unwrap();
        let mut z = Bench::settled();
        z.r.set_positions(stored);
        let e = z.route("Sig-1-C", 29, "").unwrap_err();
        assert!(e.contains("closed"), "{e}");
        assert!(z.r.marks_json().contains(&format!("\"switch\",{address}")));

        // it does not get lost silently
        let mut without = plan.clone();
        without.switches.retain(|v| v.address != address);
        z.r.set_plan(without);
        assert!(z.r.memory.marks.is_empty());
        let told = |n: &(u64, u128, String)| n.2.contains("no longer in the plan");
        assert!(z.r.notices.iter().any(told));
        assert!(may_start("mark section 3 0"), "a waiting train may go on");
    }

    /// Automatic trains wait in front of a closure and the others do not stop because of it.
    #[test]
    fn traffic_with_a_closed_home() {
        let mut z = Bench::with(&[11, 14]);
        z.command("train 11 1").unwrap();
        z.command("train 14 1").unwrap();
        while z.at(11) == [5] || z.at(11).len() != 1 {
            z.run(1.0);
        }
        let home = Plan::test().section_with(5).unwrap();
        z.command(&format!("mark section {home} 1 works")).unwrap();
        z.command("train 11 0").unwrap();
        let mut rides = 0;
        let mut before = z.at(14);
        for _ in 0..600 {
            z.run(1.0);
            assert!(!z.at(11).contains(&5));
            rides += usize::from(z.at(14) != before);
            before = z.at(14);
        }
        assert!(rides > 5, "{rides}");
        let trains = z.state()["automation"]["trains"].clone();
        let mut trains = trains.as_array().unwrap().iter();
        let t = trains.find(|t| t["address"] == 11).unwrap();
        assert!(t.to_string().contains("works"), "{t}");
        z.command(&format!("mark section {home} 0")).unwrap();
        for _ in 0..300 {
            z.run(1.0);
        }
        assert!(z.parked(11));
        z.no_accident();
    }
}
