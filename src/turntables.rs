//! Turntables and traversers (transfer tables) of the plan. This is only what the plan
//! stores, `controller/turntables.rs` moves them.
//!
//! The decoder of the table gets one command of an accessory for every track. Trains are
//! driven over the bridge by hand: train routes end at the last track before it.
//!
//! DCC-EX can have turntables of its own (EX-Turntable). It knows them by a number, moves
//! the bridge to numbered positions and says where it is.

use std::collections::BTreeSet;

use crate::tr;
use serde::{Deserialize, Serialize};

use crate::plan::{Plan, MAX_NAME};

/// A track that ends this close to its mark at the edge of the table belongs to it.
const REACH: f64 = 3.0;
const MAX_TRACKS: usize = 60;
/// The last position that DCC-EX can have; 0 is where the bridge finds its place after the start.
const MAX_POSITION: u16 = 48;

type Command = (u16, bool);

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Turntable {
    pub name: String,
    /// The middle of the table.
    pub x: f64,
    pub y: f64,
    /// Half of the length of the bridge in the drawing.
    pub radius: f64,
    /// A traverser: how far from the middle the bridge gets, in the drawing. It does not
    /// turn, so it has no second end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub travel: Option<f64>,
    /// The sensor of the track on the bridge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sensor: Option<u16>,
    /// Seconds in which it surely gets to any track.
    pub time: f64,
    /// Command (address, straight) that turns it by 180 degrees from wherever it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub half_turn: Option<Command>,
    /// Number of the turntable in DCC-EX. The numbers in the commands of its tracks are
    /// then positions, not addresses, and there is no half a turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dcc_ex: Option<u16>,
    pub tracks: Vec<TableTrack>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct TableTrack {
    pub name: String,
    /// Where the track ends at the edge of the table.
    pub x: f64,
    pub y: f64,
    /// Command that brings the marked end of the bridge here.
    pub command: Command,
    /// The same for its other end, when the decoder has a command for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other_end: Option<Command>,
}

/// Where the bridge stands: a track and whether its other end is there.
pub type Place = (usize, bool);

impl Turntable {
    pub fn is_traverser(&self) -> bool {
        self.travel.is_some()
    }

    pub fn commands(&self) -> impl Iterator<Item = Command> + '_ {
        let tracks = self.tracks.iter();
        let tracks = tracks.flat_map(|t| std::iter::once(t.command).chain(t.other_end));
        tracks.chain(self.half_turn)
    }

    /// The place where DCC-EX says that the bridge is.
    pub fn place_at(&self, position: u8) -> Option<Place> {
        self.place_by((position.into(), true), None)
    }

    /// The place to which the command brings the bridge from the present one.
    pub fn place_by(&self, command: Command, now: Option<Place>) -> Option<Place> {
        let to = |(i, t): (usize, &TableTrack)| match command {
            c if c == t.command => Some((i, false)),
            c if Some(c) == t.other_end => Some((i, true)),
            _ => None,
        };
        let turned = || now.filter(|_| self.half_turn == Some(command));
        let found = self.tracks.iter().enumerate().find_map(to);
        found.or_else(|| turned().map(|(i, other)| (i, !other)))
    }

    /// The command that brings the bridge to the place.
    pub fn command_to(&self, (track, other): Place, now: Option<Place>) -> Option<Command> {
        let t = self.tracks.get(track)?;
        if !other {
            return Some(t.command);
        }
        let turns = now.is_some_and(|n| n.0 == track && !n.1);
        t.other_end.or(self.half_turn.filter(|_| turns))
    }

    /// The track at the other end of the bridge that stands at the given one.
    pub fn opposite(&self, track: usize) -> Option<usize> {
        let t = self.tracks.get(track)?;
        let at = match self.travel {
            Some(_) => [2.0 * self.x - t.x, t.y],
            None => [2.0 * self.x - t.x, 2.0 * self.y - t.y],
        };
        let near = |o: &TableTrack| (o.x - at[0]).hypot(o.y - at[1]);
        let others = (0..self.tracks.len()).filter(|&i| i != track);
        let best = others.min_by(|&a, &b| near(&self.tracks[a]).total_cmp(&near(&self.tracks[b])));
        best.filter(|&i| near(&self.tracks[i]) < 0.25 * self.radius)
    }

    pub fn validate(&self) -> Result<(), String> {
        let named = |t: &str| !t.trim().is_empty() && t.chars().count() <= MAX_NAME;
        if !named(&self.name) {
            return Err(tr!(
                "fill in the name of the turntable (at most 60 characters)",
                "vyplňte název točny (nejvýš 60 znaků)",
                "geben Sie den Namen der Drehscheibe ein (höchstens 60 Zeichen)"
            ));
        }
        let name = &self.name;
        let point = |x: f64| x.abs() <= 10_000.0;
        let places = self.tracks.iter().all(|t| point(t.x) && point(t.y));
        let size = |r: f64| (20.0..=1000.0).contains(&r);
        if !point(self.x)
            || !point(self.y)
            || !places
            || !size(self.radius)
            || !self.travel.is_none_or(size)
        {
            return Err(tr!(
                "{name}: wrong place or size",
                "{name}: chybné umístění nebo velikost",
                "{name}: falscher Platz oder falsche Größe"
            ));
        }
        if self.tracks.len() > MAX_TRACKS || !self.tracks.iter().all(|t| named(&t.name)) {
            return Err(tr!(
                "{name}: fill in the names of all tracks (at most 60 characters)",
                "{name}: vyplňte názvy všech kolejí (nejvýš 60 znaků)",
                "{name}: Geben Sie die Namen aller Gleise ein (höchstens 60 Zeichen)"
            ));
        }
        if !(1.0..=300.0).contains(&self.time) {
            return Err(tr!(
                "{name}: the time of a turn must be 1 to 300 s",
                "{name}: doba otáčení musí být 1 až 300 s",
                "{name}: Die Drehzeit muss 1 bis 300 s sein"
            ));
        }
        if self.sensor.is_some_and(|s| !(1..=4096).contains(&s)) {
            return Err(tr!(
                "the sensor number must be 1 to 4096",
                "číslo snímače musí být 1 až 4096",
                "die Meldernummer muss 1 bis 4096 sein"
            ));
        }
        let ends = self.tracks.iter().any(|t| t.other_end.is_some());
        if self.is_traverser() && (ends || self.half_turn.is_some()) {
            return Err(tr!(
                "{name}: a traverser does not turn round",
                "{name}: přesuvna se neotáčí",
                "{name}: Eine Schiebebühne dreht sich nicht"
            ));
        }
        if self.dcc_ex.is_some_and(|n| !(1..=9999).contains(&n)) {
            return Err(tr!(
                "{name}: the number of the turntable in DCC-EX must be 1 to 9999",
                "{name}: číslo točny v DCC-EX musí být 1 až 9999",
                "{name}: Die Nummer der Drehscheibe in DCC-EX muss 1 bis 9999 sein"
            ));
        }
        let mut seen = vec![];
        for c in self.commands() {
            if self.dcc_ex.is_some() {
                if !(1..=MAX_POSITION).contains(&c.0) || !c.1 || self.half_turn.is_some() {
                    return Err(tr!(
                        "{name}: the positions must be 1 to {MAX_POSITION}",
                        "{name}: polohy musí být 1 až {MAX_POSITION}",
                        "{name}: Die Positionen müssen 1 bis {MAX_POSITION} sein"
                    ));
                }
                if seen.contains(&c) {
                    return Err(tr!(
                        "{name}: two tracks have the same position {}",
                        "{name}: dvě koleje mají stejnou polohu {}",
                        "{name}: Zwei Gleise haben dieselbe Position {}",
                        c.0
                    ));
                }
                seen.push(c);
                continue;
            }
            if !(1..=2048).contains(&c.0) || (1017..=1020).contains(&c.0) {
                return Err(tr!(
                    "{name}: the addresses must be 1 to 2048 (except 1017–1020)",
                    "{name}: adresy musí být 1 až 2048 (kromě 1017–1020)",
                    "{name}: Die Adressen müssen 1 bis 2048 sein (außer 1017–1020)"
                ));
            }
            if seen.contains(&c) {
                return Err(tr!(
                    "{name}: two tracks have the same command, address {}",
                    "{name}: dvě koleje mají stejný povel, adresa {}",
                    "{name}: Zwei Gleise haben denselben Befehl, Adresse {}",
                    c.0
                ));
            }
            seen.push(c);
        }
        Ok(())
    }
}

impl Plan {
    /// Section whose track ends at this place at the edge of a turntable.
    pub fn section_ending_at(&self, x: f64, y: f64) -> Option<usize> {
        let near = |p: &[f64; 2]| (p[0] - x).hypot(p[1] - y) <= REACH;
        self.sections.iter().position(|s| {
            let ends = s.lines.iter().flat_map(|l| [l.first(), l.last()]);
            ends.flatten().any(near)
        })
    }

    pub(crate) fn validate_turntables(&self, used: &BTreeSet<u16>) -> Result<(), String> {
        let mut addresses = used.clone();
        for (i, t) in self.turntables.iter().enumerate() {
            t.validate()?;
            let name = &t.name;
            if self.turntables[..i].iter().any(|o| o.name == *name) {
                return Err(tr!(
                    "two turntables have the name {name}",
                    "název {name} mají dvě točny",
                    "zwei Drehscheiben haben den Namen {name}"
                ));
            }
            let sensors = self.turntables[..i].iter().filter_map(|o| o.sensor);
            let taken = |s: u16| self.section_with(s).is_some() || sensors.clone().any(|o| o == s);
            if let Some(s) = t.sensor.filter(|&s| taken(s)) {
                return Err(tr!(
                    "{name}: something else has the sensor {s}",
                    "{name}: snímač {s} už má něco jiného",
                    "{name}: Der Melder {s} gehört bereits etwas anderem"
                ));
            }
            if let Some(n) = t.dcc_ex {
                if self.turntables[..i].iter().any(|o| o.dcc_ex == Some(n)) {
                    return Err(tr!(
                        "{name}: another turntable has the number {n} in DCC-EX",
                        "{name}: číslo {n} v DCC-EX už má jiná točna",
                        "{name}: Die Nummer {n} in DCC-EX hat bereits eine andere Drehscheibe"
                    ));
                }
                continue;
            }
            let own: BTreeSet<u16> = t.commands().map(|c| c.0).collect();
            if let Some(a) = own.intersection(&addresses).next() {
                return Err(tr!(
                    "{name}: something else has the address {a}",
                    "{name}: adresu {a} už má něco jiného",
                    "{name}: Die Adresse {a} gehört bereits etwas anderem"
                ));
            }
            addresses.extend(own);
        }
        Ok(())
    }

    /// A small plan with a turntable: a line from the left, two tracks of a shed on the
    /// right and one above.
    #[cfg(test)]
    pub fn with_turntable() -> Plan {
        use crate::plan::Section;
        let section = |sensor: u16, name: &str, line: [[f64; 2]; 2]| Section {
            sensor: Some(sensor),
            name: name.into(),
            lines: vec![line.to_vec()],
            dead_end: true,
            ..Section::default()
        };
        let track = |name: &str, x: f64, y: f64, command: Command| TableTrack {
            name: name.into(),
            x,
            y,
            command,
            other_end: None,
        };
        let mut plan = Plan {
            sections: vec![
                section(1, "Line", [[100.0, 200.0], [240.0, 200.0]]),
                section(2, "Shed 1", [[360.0, 200.0], [500.0, 200.0]]),
                section(3, "Shed 2", [[348.0, 236.0], [460.0, 320.0]]),
            ],
            turntables: vec![Turntable {
                name: "Depot".into(),
                x: 300.0,
                y: 200.0,
                radius: 60.0,
                travel: None,
                sensor: Some(4),
                time: 5.0,
                half_turn: Some((13, true)),
                dcc_ex: None,
                tracks: vec![
                    track("Line", 240.0, 200.0, (10, true)),
                    track("Shed 1", 360.0, 200.0, (10, false)),
                    track("Shed 2", 348.0, 236.0, (11, true)),
                ],
            }],
            ..Plan::default()
        };
        plan.locomotives = Plan::test().locomotives.into_iter().take(1).collect();
        plan
    }

    /// The same one, but DCC-EX has the turntable under the number 600.
    #[cfg(test)]
    pub fn with_ex_turntable() -> Plan {
        let mut plan = Plan::with_turntable();
        let t = &mut plan.turntables[0];
        (t.dcc_ex, t.half_turn) = (Some(600), None);
        for (k, position) in t.tracks.iter_mut().zip(1..) {
            k.command = (position, true);
        }
        t.tracks[2].other_end = Some((4, true));
        plan
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_the_commands_lead() {
        let plan = Plan::with_turntable();
        assert_eq!(Plan::from_json(&plan.json()), Ok(plan.clone()));
        let t = &plan.turntables[0];
        assert_eq!(t.place_by((10, false), None), Some((1, false)));
        assert_eq!(t.place_by((13, true), Some((1, false))), Some((1, true)));
        assert_eq!(t.place_by((13, true), None), None, "from an unknown place");
        assert_eq!(t.place_by((12, true), Some((1, false))), None);
        // the other end only where the bridge already is
        assert_eq!(t.command_to((1, true), Some((1, false))), Some((13, true)));
        assert_eq!(t.command_to((1, true), Some((0, false))), None);
        assert_eq!((t.opposite(0), t.opposite(2)), (Some(1), None));
        assert_eq!(plan.section_ending_at(348.0, 236.0), Some(2));
    }

    #[test]
    fn positions_in_dcc_ex() {
        let plan = Plan::with_ex_turntable();
        assert_eq!(Plan::from_json(&plan.json()), Ok(plan.clone()));
        let t = &plan.turntables[0];
        assert_eq!(t.place_at(0), None);
        assert_eq!(
            (t.place_at(2), t.place_at(4)),
            (Some((1, false)), Some((2, true)))
        );
        let refused = |change: &dyn Fn(&mut Plan), why: &str| {
            let mut plan = Plan::with_ex_turntable();
            change(&mut plan);
            let e = Plan::from_json(&plan.json()).unwrap_err();
            assert!(e.contains(why), "{e}");
        };
        refused(&|p| p.turntables[0].dcc_ex = Some(0), "1 to 9999");
        refused(&|p| p.turntables[0].tracks[0].command.0 = 49, "1 to 48");
        refused(
            &|p| p.turntables[0].tracks[0].command.0 = 2,
            "same position",
        );
        refused(&|p| p.turntables[0].half_turn = Some((13, true)), "1 to 48");
        // positions are not addresses, others may have the same number
        let mut plan = Plan::with_ex_turntable();
        plan.lights.push(crate::plan::Light {
            address: 1,
            name: "Lamp".into(),
            ..Default::default()
        });
        assert!(Plan::from_json(&plan.json()).is_ok());
    }

    #[test]
    fn mistakes() {
        let refused = |change: &dyn Fn(&mut Plan), why: &str| {
            let mut plan = Plan::with_turntable();
            change(&mut plan);
            let e = Plan::from_json(&plan.json()).unwrap_err();
            assert!(e.contains(why), "{e}");
        };
        refused(&|p| p.turntables[0].name.clear(), "name of the turntable");
        refused(&|p| p.turntables[0].radius = 2.0, "size");
        refused(&|p| p.turntables[0].time = 0.0, "time");
        refused(&|p| p.turntables[0].sensor = Some(2), "sensor 2");
        refused(
            &|p| p.turntables[0].tracks[1].command = (10, true),
            "same command",
        );
        refused(&|p| p.turntables[0].tracks[1].command.0 = 1018, "1017");
        refused(&|p| p.turntables[0].travel = Some(80.0), "traverser");
        refused(
            &|p| {
                p.lights.push(crate::plan::Light {
                    address: 11,
                    name: "Lamp".into(),
                    ..Default::default()
                })
            },
            "address 11",
        );
    }
}
