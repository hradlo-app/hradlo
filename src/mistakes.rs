//! What keeps trains from riding on a drawn plan: tracks that do not meet, switches without a
//! track, missing numbers. The editor lists it before the plan is saved and repairs a part of it.

use std::collections::BTreeSet;

use serde::Serialize;

use crate::lang::pick;
use crate::plan::{Plan, Switch, SwitchSymbol};
use crate::routes::{lies_on, Point, Route, Tracks};
use crate::tr;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Mistake {
    pub text: String,
    /// Where it is on the plan.
    pub at: Option<Point>,
    /// List of the plan and the index of what has to be changed.
    pub item: Option<(&'static str, usize)>,
    /// What the editor can do about it after one click.
    pub repair: Option<Repair>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Repair {
    /// Turn this symbol of the switch as the tracks under it lead.
    Turn(usize, SwitchSymbol),
    /// Put a new switch there.
    AddSwitch(SwitchSymbol),
    /// The track ends there on purpose.
    DeadEnd,
    /// Remove these decisions from `Plan::route_table`.
    ForgetRoutes(Vec<usize>),
}

/// All mistakes of the plan, those that are only not filled in yet at the end.
pub fn mistakes(plan: &Plan) -> Vec<Mistake> {
    let tracks = Tracks::new(plan);
    let mut found = tracks.problems.clone();
    if tracks.is_empty() {
        return found;
    }
    let track = |i: usize, text: String| Mistake {
        text,
        at: Some(middle(&plan.sections[i].lines)),
        item: Some(("sections", i)),
        repair: None,
    };
    for i in 0..plan.sections.len() {
        if let Some(other) = apart(plan, &tracks, i) {
            let sensor = plan.sections[i].sensor.unwrap_or_default();
            let mut text = tr!(
                "two separate tracks have the same sensor {sensor}, Hradlo takes them for one",
                "dvě oddělené koleje mají stejný snímač {sensor}, Hradlo je bere jako jednu",
                "zwei getrennte Gleise haben denselben Melder {sensor}, Hradlo hält sie für eines"
            );
            let names = [other, i].map(|s| plan.sections[s].name.as_str());
            if names.iter().all(|n| !n.is_empty()) {
                text += &format!(" ({})", names.join(", "));
            }
            found.push(track(i, text));
        }
    }
    found.extend(foreign_sensors(plan));
    found.extend(blocked_switches(plan, &tracks));
    found.extend(crate::route_table::mistakes(plan, &tracks));
    let at_table = |p: &Point| {
        let away = |t: &crate::turntables::Turntable| (p[0] - t.x).hypot(p[1] - t.y) - t.radius;
        plan.turntables.iter().any(|t| away(t).abs() <= 6.0)
    };
    let mut ends = tracks.loose_ends(plan);
    // a line drawn in two places goes on from one edge of the plan to the other
    ends.retain(|e| !at_table(&e.1) && tracks.pieces(plan, e.0).len() < 2);
    for (i, u) in plan.sections.iter().enumerate() {
        let name = name(plan, i);
        let known = || tracks.lacks_switch(i) || u.lines.iter().flatten().any(at_table);
        if !tracks.is_joined(i) && !known() {
            found.push(track(
                i,
                tr!(
                    "{name} is not connected to any other track",
                    "{name} není spojená s žádnou další kolejí",
                    "{name} ist mit keinem anderen Gleis verbunden"
                ),
            ));
        } else if let Some(end) = ends.iter().find(|e| e.0 == i) {
            found.push(Mistake {
                at: Some(end.1),
                repair: Some(Repair::DeadEnd),
                ..track(
                    i,
                    tr!(
                        "{name} has an end that is not connected to anything",
                        "{name} má konec, který na nic nenavazuje",
                        "{name} hat ein Ende, das mit nichts verbunden ist"
                    ),
                )
            });
        }
    }
    for (i, u) in plan.sections.iter().enumerate() {
        if u.sensor.is_none() {
            let name = name(plan, i);
            found.push(track(
                i,
                tr!(
                    "{name} has no sensor number",
                    "{name} nemá číslo snímače",
                    "{name} hat keine Meldernummer"
                ),
            ));
        }
    }
    found
}

fn name(plan: &Plan, section: usize) -> String {
    let u = &plan.sections[section];
    match (u.name.as_str(), u.sensor) {
        ("", Some(s)) => tr!(
            "a track with sensor {s}",
            "kolej se snímačem {s}",
            "ein Gleis mit Melder {s}"
        ),
        ("", None) => pick("a track", "kolej", "ein Gleis").into(),
        (name, _) => name.into(),
    }
}

fn switch_name(v: &Switch) -> String {
    let address = v.address;
    if v.name.is_empty() {
        tr!("switch {address}", "výhybka {address}", "Weiche {address}")
    } else {
        v.title()
    }
}

/// Hradlo knows nothing about a sensor without a track, so it does not move the switch for trains.
fn foreign_sensors(plan: &Plan) -> Vec<Mistake> {
    let known: BTreeSet<u16> = plan.sections.iter().filter_map(|u| u.sensor).collect();
    let all = plan.switches.iter().enumerate();
    let wrong = all.filter(|(_, v)| !v.undriven).filter_map(|(i, v)| {
        let sensor = v.sensors.iter().find(|s| !known.contains(s))?;
        Some(Mistake {
            text: tr!(
                "{} has sensor {sensor}, which no track has. Hradlo does not move the switch for trains",
                "{} má snímač {sensor}, který nemá žádná kolej. Hradlo výhybku vlakům nepřestaví",
                "{} hat Melder {sensor}, den kein Gleis hat. Hradlo stellt die Weiche für Züge nicht",
                switch_name(v)
            ),
            at: v.symbols.first().map(|m| [m.x, m.y]),
            item: Some(("switches", i)),
            repair: None,
        })
    });
    wrong.collect()
}

/// A switch behind a signal that has the sensor of the track in front of it. Hradlo does not move
/// it while the end of the waiting train reaches into the section before, because the train may
/// stand on it, and the train then waits for ever. A time to stop at the signal gets the train in,
/// and on a track where a timetable stops it always fits. A crossover with one address may have
/// its other end in the section, then the sensor is right.
fn blocked_switches(plan: &Plan, tracks: &Tracks) -> Vec<Mistake> {
    let stops = plan.trains.iter().flat_map(|t| &t.stops);
    let stations: BTreeSet<u16> = stops.flat_map(|s| &s.tracks).map(|t| t.sensor).collect();
    let both_ways = |address: u16| {
        let all = tracks.routes.iter().flat_map(|r| &r.parts);
        let used = all.flat_map(|p| &p.switches).filter(|s| s.0 == address);
        used.map(|s| s.1).collect::<BTreeSet<bool>>().len() == 2
    };
    let mut found: Vec<Mistake> = vec![];
    // the section straight ahead is the likely one for the switch, so those routes go first
    let ordinary = |r: &&Route| !r.shunting && !r.from_afar;
    let mut routes: Vec<&Route> = tracks.routes.iter().filter(ordinary).collect();
    routes.sort_by_key(|r| r.diverging());
    for r in routes {
        let signal = &plan.signals[r.signal];
        let Some(here) = plan.sections[r.start].sensor else {
            continue;
        };
        let arrives =
            |c: &Route| !c.shunting && c.target == r.start && c.end_signal == Some(r.signal);
        if signal.stops_after > 0.0
            || stations.contains(&here)
            || !tracks.routes.iter().any(arrives)
        {
            continue;
        }
        for p in r.parts.iter().skip(r.approach.into()) {
            for &(address, _) in &p.switches {
                let Some(i) = plan.switches.iter().position(|v| v.address == address) else {
                    continue;
                };
                let (switch, item) = (&plan.switches[i], Some(("switches", i)));
                let known = found.iter().any(|m| m.item == item);
                let other_end = switch
                    .symbols
                    .iter()
                    .map(|m| [m.x, m.y])
                    .any(|m| lies_on(m, &plan.sections[r.start].lines) && !p.passes(m));
                let right = !switch.sensors.contains(&here) || other_end;
                if known || right || switch.undriven || !both_ways(address) {
                    continue;
                }
                let name = switch_name(switch);
                let mut text = tr!(
                    "{name} has sensor {here}, on which trains wait in front of it. A train that does not fit in there never goes on",
                    "{name} má snímač {here}, na kterém před ní čekají vlaky. Vlak, který se tam nevejde celý, už se nerozjede",
                    "{name} hat Melder {here}, auf dem Züge vor ihr warten. Ein Zug, der dort nicht ganz hineinpasst, fährt nie weiter"
                );
                if let Some(next) = plan.sections[p.section].sensor.filter(|&s| s != here) {
                    text += &tr!(
                        ". If the switch belongs to sensor {next}, change it",
                        ". Když výhybka patří ke snímači {next}, změňte ho",
                        ". Gehört die Weiche zu Melder {next}, ändern Sie ihn"
                    );
                }
                if !signal.implied && !signal.shunting {
                    text += &tr!(
                        ". Otherwise set \"At stop, trains halt after\" for the signal \"{}\"",
                        ". Jinak nastavte „Na Stůj zastavit po“ u návěstidla „{}“",
                        ". Sonst stellen Sie „Bei Halt anhalten nach“ beim Signal „{}“ ein",
                        signal.name
                    );
                }
                let symbols = switch.symbols.iter().map(|m| [m.x, m.y]);
                found.push(Mistake {
                    text,
                    at: symbols.into_iter().next(),
                    item,
                    repair: None,
                });
            }
        }
    }
    found
}

/// An earlier section with the same sensor, when no track of that sensor joins them. Those that
/// touch each other are one section, which is fine.
fn apart(plan: &Plan, tracks: &Tracks, section: usize) -> Option<usize> {
    let first = tracks.section(section).filter(|&f| f < section)?;
    let same = |s: &usize| tracks.section(*s) == Some(first);
    let before: Vec<usize> = (first..section).filter(same).collect();
    let pieces = |s: usize| tracks.pieces(plan, s);
    let known: BTreeSet<usize> = before.iter().flat_map(|&s| pieces(s)).collect();
    let own = pieces(section);
    (!own.is_empty() && own.is_disjoint(&known)).then_some(first)
}

/// Middle of the longest straight piece.
fn middle(lines: &[Vec<Point>]) -> Point {
    let long = |w: &&[Point]| (w[0][0] - w[1][0]).hypot(w[0][1] - w[1][1]);
    let all = lines.iter().flat_map(|l| l.windows(2));
    let longest = all.max_by(|a, b| long(a).total_cmp(&long(b)));
    longest.map_or([0.0, 0.0], |w| {
        [(w[0][0] + w[1][0]) / 2.0, (w[0][1] + w[1][1]) / 2.0]
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{Section, Signal};

    fn track(sensor: Option<u16>, line: &[Point]) -> Section {
        Section {
            sensor,
            name: String::new(),
            lines: vec![line.to_vec()],
            dead_end: false,
            slow: false,
            max_speed: None,
            length: None,
            free_delay: 0.0,
            station: String::new(),
        }
    }

    /// A station with two tracks, closed by a buffer stop on both sides.
    fn station() -> Plan {
        let symbol = |x: f64, right: bool| SwitchSymbol {
            x,
            y: 100.0,
            right,
            down: true,
            slanted: false,
        };
        let switch = |address: u16, x: f64, right: bool| Switch {
            address,
            name: format!("{address}"),
            symbols: vec![symbol(x, right)],
            ..Switch::default()
        };
        let mut p = Plan {
            sections: vec![
                track(Some(1), &[[0.0, 100.0], [140.0, 100.0]]),
                track(Some(2), &[[140.0, 100.0], [360.0, 100.0]]),
                track(
                    Some(3),
                    &[
                        [100.0, 100.0],
                        [120.0, 140.0],
                        [380.0, 140.0],
                        [400.0, 100.0],
                    ],
                ),
                track(Some(4), &[[360.0, 100.0], [500.0, 100.0]]),
            ],
            switches: vec![switch(1, 100.0, true), switch(2, 400.0, false)],
            by_sections: true,
            ..Plan::default()
        };
        p.sections[0].dead_end = true;
        p.sections[3].dead_end = true;
        p
    }

    fn texts(p: &Plan) -> Vec<String> {
        let found = mistakes(&p.clone().with_track_ends());
        found.into_iter().map(|m| m.text).collect()
    }

    #[test]
    fn finished_plans_have_none() {
        for p in [station(), Plan::test(), crate::profiles::example()] {
            assert_eq!(texts(&p), Vec::<String>::new());
        }
        assert_eq!(texts(&Plan::default()), Vec::<String>::new());
    }

    /// The editor divides a track where a switch is put on it. While both parts have the same
    /// sensor, trains must go exactly as before.
    #[test]
    fn divided_track_is_one_section() {
        let ways = |p: &Plan| {
            let p = p.clone().with_track_ends();
            let sensor = |i: usize| p.sections[i].sensor;
            let routes = Tracks::new(&p).routes;
            let ends = routes.iter().map(|r| (sensor(r.start), sensor(r.target)));
            ends.collect::<BTreeSet<_>>()
        };
        let whole = station();
        let mut p = station();
        p.sections[0].lines = vec![vec![[0.0, 100.0], [100.0, 100.0]]];
        let mut rest = track(Some(1), &[[100.0, 100.0], [140.0, 100.0]]);
        p.sections.push(rest.clone());
        assert_eq!(texts(&p), Vec::<String>::new());
        assert!(!ways(&whole).is_empty());
        assert_eq!(ways(&p), ways(&whole));
        // with a sensor of its own it is another section
        rest.sensor = Some(5);
        p.sections[4] = rest;
        assert_eq!(texts(&p), Vec::<String>::new());
        assert!(ways(&p).contains(&(Some(5), Some(2))));
    }

    /// A train that does not fit in front of a switch with the sensor of its track.
    #[test]
    fn switch_of_a_waiting_train() {
        let mut p = station();
        // a line of two sections in front of the station, the switch belongs to the first track
        p.sections[0] = track(Some(1), &[[-300.0, 100.0], [-150.0, 100.0]]);
        p.sections[0].dead_end = true;
        p.sections
            .push(track(Some(5), &[[-150.0, 100.0], [90.0, 100.0]]));
        p.sections[1].lines[0][0] = [110.0, 100.0];
        for (i, sensor) in [(0, 2), (1, 4)] {
            p.switches[i].sensors = vec![sensor];
        }
        let signal = |name: &str, x: f64, left: bool| Signal {
            name: name.into(),
            x,
            y: 100.0,
            left,
            ..Signal::default()
        };
        p.by_sections = false;
        p.signals = vec![
            signal("A", -170.0, false),
            signal("B", 70.0, false),
            signal("C", 130.0, true),
        ];
        assert_eq!(texts(&p), Vec::<String>::new());

        p.switches[0].sensors = vec![5];
        let found = mistakes(&p);
        assert_eq!(found.len(), 1, "{found:#?}");
        assert_eq!(found[0].item, Some(("switches", 0)));
        assert_eq!(found[0].at, Some([100.0, 100.0]));
        for text in ["has sensor 5", "belongs to sensor 2", "signal \"B\""] {
            assert!(found[0].text.contains(text), "{text}: {}", found[0].text);
        }
        // the other end of a crossover really lies there
        let other = p.switches[0].symbols[0].clone();
        p.switches[0]
            .symbols
            .push(SwitchSymbol { x: -50.0, ..other });
        let blocked = |p: &Plan| blocked_switches(p, &Tracks::new(p)).len();
        assert_eq!(blocked(&p), 0);
        p.switches[0].symbols.pop();
        assert_eq!(blocked(&p), 1);
        // the train goes on until it is in
        p.signals[1].stops_after = 6.0;
        assert_eq!(blocked(&p), 0);

        p.switches[0].sensors = vec![39];
        let found = texts(&p);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("has sensor 39, which no track has"));
    }

    /// What people do wrong when they draw their first plan.
    #[test]
    fn beginner() {
        let only = |p: &Plan, text: &str| {
            let found = mistakes(&p.clone().with_track_ends());
            assert_eq!(found.len(), 1, "{text}: {found:#?}");
            assert!(found[0].text.contains(text), "{:?}", found[0]);
            assert!(found[0].at.is_some());
            found[0].clone()
        };
        // both tracks of the station have the number of the station
        let mut p = station();
        p.sections[2].sensor = Some(2);
        assert_eq!(only(&p, "the same sensor 2").item, Some(("sections", 2)));
        // two pieces of one line may share it
        let mut p = station();
        p.sections[3].lines = vec![vec![[360.0, 100.0], [450.0, 100.0]]];
        p.sections[3].dead_end = false;
        p.sections
            .push(track(Some(4), &[[450.0, 100.0], [500.0, 100.0]]));
        p.sections[4].dead_end = true;
        assert_eq!(texts(&p), Vec::<String>::new());

        let mut p = station();
        p.sections[1].sensor = None;
        only(&p, "has no sensor number");

        let mut p = station();
        p.sections[3].dead_end = false;
        let found = only(&p, "is not connected to anything");
        assert_eq!(
            (found.at, found.repair),
            (Some([500.0, 100.0]), Some(Repair::DeadEnd))
        );

        let mut p = station();
        p.sections
            .push(track(Some(9), &[[0.0, 300.0], [200.0, 300.0]]));
        assert_eq!(
            only(&p, "not connected to any other").item,
            Some(("sections", 4))
        );

        // the second track ends in the middle of the first one, and nobody has added a switch
        let mut p = station();
        let gone = p.switches.remove(1);
        let found = only(&p, "but there is no switch");
        assert_eq!(
            found.repair,
            Some(Repair::AddSwitch(gone.symbols[0].clone()))
        );

        let mut p = station();
        let right = p.switches[0].symbols[0].clone();
        for (to_right, down) in [(true, false), (false, true), (false, false)] {
            let m = &mut p.switches[0].symbols[0];
            (m.right, m.down) = (to_right, down);
            let found = only(&p, "is turned otherwise");
            assert_eq!(found.repair, Some(Repair::Turn(0, right.clone())));
        }

        // a switch with nothing at its branch
        let mut p = station();
        p.sections[1].lines[0].push([360.0, 100.0]);
        let mut extra = p.switches[0].clone();
        (extra.address, extra.symbols[0].x) = (3, 250.0);
        p.switches.push(extra);
        assert_eq!(
            only(&p, "does not have a track at every leg").at,
            Some([260.0, 120.0])
        );
    }
}
