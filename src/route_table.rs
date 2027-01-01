//! What the user has decided about single train routes. Hradlo finds all routes in the drawing by
//! itself and nobody has to enter them, but not every possible one is wanted. A refused route does
//! not exist for anything else in the program: neither by hand nor for automatic trains.
//!
//! Routes have no numbers that would survive a change of the plan, so a decision remembers where the
//! route leads and over which switches. The editor changes it together with the names and addresses.

use serde::{Deserialize, Serialize};

use crate::lang::pick;
use crate::mistakes::{Mistake, Repair};
use crate::plan::Plan;
use crate::routes::{Route, Tracks};
use crate::tr;

/// A signal or a track, as the user knows it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    Signal(String),
    Sensor(u16),
    Track(String),
    /// It has no name, or something else has the same one.
    At([i32; 2]),
}

impl Place {
    pub fn of_section(plan: &Plan, i: usize) -> Self {
        let u = &plan.sections[i];
        let same = |name: &str| plan.sections.iter().filter(|o| o.name == name).count() > 1;
        match (u.sensor, u.name.as_str()) {
            (Some(s), _) => Place::Sensor(s),
            (None, name) if !name.is_empty() && !same(name) => Place::Track(name.into()),
            _ => Place::at(u.lines.iter().flatten().next().copied().unwrap_or_default()),
        }
    }

    /// The section that it means on the plan, unless it is a signal.
    pub fn section(&self, plan: &Plan) -> Option<usize> {
        match self {
            Place::Signal(_) => None,
            _ => (0..plan.sections.len()).find(|&i| Place::of_section(plan, i) == *self),
        }
    }

    fn at(p: [f64; 2]) -> Self {
        Place::At(p.map(|x| x.round() as i32))
    }

    pub fn name(&self, plan: &Plan) -> String {
        match self {
            Place::Signal(name) | Place::Track(name) => name.clone(),
            Place::Sensor(s) => match plan.section_with(*s) {
                Some(i) => plan.section_name(i),
                None => tr!("sensor {s}", "snímač {s}", "Melder {s}"),
            },
            Place::At([x, y]) => format!("({x}, {y})"),
        }
    }
}

/// What tells a route from all the others.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RouteKey {
    pub from: Place,
    /// Direction in which the train leaves.
    pub left: bool,
    pub to: Place,
    /// Positions of its switches, by the address.
    pub switches: Vec<(u16, bool)>,
    /// See `Route::shunting` and `Route::early`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shunting: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub early: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Decision {
    pub route: RouteKey,
    pub allowed: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<Condition>,
}

/// What else the route needs besides its own tracks and switches.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    /// The switch is moved into the position and locked there with the route.
    Switch(u16, bool),
    /// Nobody may be in the section or get there while the route is set.
    Free(u16),
    /// A train has to stand in the section when the route is being set.
    Occupied(u16),
    /// The line has the consent for its direction already, the route does not turn it by itself.
    Consent,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RouteTable {
    /// Only routes that the user has approved are used. Otherwise all except the refused ones.
    #[serde(default)]
    pub approved_only: bool,
    #[serde(default)]
    pub decisions: Vec<Decision>,
}

impl RouteTable {
    pub fn is_default(&self) -> bool {
        *self == RouteTable::default()
    }

    pub fn allows(&self, route: &RouteKey) -> bool {
        let mut own = self.decisions.iter().filter(|d| d.route == *route);
        match own.next() {
            Some(d) => d.allowed && own.all(|d| d.allowed),
            None => !self.approved_only,
        }
    }

    /// Returns false when a condition can not be met on this plan, such a route is not used.
    pub fn add_conditions(
        &self,
        key: &RouteKey,
        r: &mut Route,
        plan: &Plan,
        tracks: &Tracks,
    ) -> bool {
        let own = self.decisions.iter().filter(|d| d.route == *key);
        for c in own.flat_map(|d| &d.conditions) {
            let passes = |s: usize| r.start == s || r.parts.iter().any(|p| p.section == s);
            let section = |sensor: u16| plan.section_with(sensor).and_then(|s| tracks.section(s));
            match *c {
                Condition::Consent => r.needs_consent = true,
                Condition::Switch(address, position) => {
                    let mut own = plan.switches.iter().filter(|v| !v.undriven);
                    let known = own.any(|v| v.address == address);
                    if !known || r.all_switches().any(|s| *s == (address, !position)) {
                        return false;
                    }
                    if !r.all_switches().any(|s| s.0 == address) {
                        r.flank.push((address, position));
                    }
                }
                Condition::Free(sensor) => {
                    let Some(s) = section(sensor) else {
                        return false;
                    };
                    // its own sections have to be free anyway, except the target
                    if !passes(s) {
                        let first = usize::from(r.approach).min(r.parts.len() - 1);
                        r.parts[first].crossings.insert(s);
                        r.kept_free.push(s);
                    }
                }
                Condition::Occupied(sensor) => {
                    let Some(s) = section(sensor) else {
                        return false;
                    };
                    // the way itself can not be free and occupied at once
                    let first = usize::from(r.approach);
                    let way = &r.parts[first..r.parts.len() - 1];
                    if way
                        .iter()
                        .any(|p| p.section == s || p.crossings.contains(&s))
                    {
                        return false;
                    }
                    r.occupied.push(s);
                }
            }
        }
        true
    }
}

impl RouteKey {
    pub fn new(plan: &Plan, tracks: &Tracks, r: &Route) -> Self {
        let signal = &plan.signals[r.signal];
        let track = |i: usize| Place::of_section(plan, i);
        let same = |n: &&crate::plan::Signal| !n.implied && n.name == signal.name;
        let from = if signal.implied {
            // a train that comes back from shunting starts one section farther by the same route
            let own = tracks.at_signal(r.signal);
            track(own.map_or(r.start, |s| tracks.section_at(s.0)))
        } else if signal.name.is_empty() || plan.signals.iter().filter(same).count() > 1 {
            Place::at([signal.x, signal.y])
        } else {
            Place::Signal(signal.name.clone())
        };
        let mut switches: Vec<(u16, bool)> =
            r.parts.iter().flat_map(|p| p.switches.clone()).collect();
        switches.sort_unstable();
        switches.dedup();
        RouteKey {
            from,
            left: signal.left,
            to: track(r.target),
            switches,
            shunting: r.shunting,
            early: r.early,
        }
    }

    fn name(&self, plan: &Plan) -> String {
        format!("{} → {}", self.from.name(plan), self.to.name(plan))
    }
}

/// Decisions that say nothing about the plan as it is now, and routes without a decision.
pub fn mistakes(plan: &Plan, tracks: &Tracks) -> Vec<Mistake> {
    let table = &plan.route_table;
    if table.is_default() {
        return vec![];
    }
    let keys = tracks.keys(plan);
    let known: Vec<&RouteKey> = keys.iter().flatten().collect();
    let mut found = vec![];
    // an approval of a route that is gone does no harm, but a refused one may lead elsewhere now
    let gone = |d: &Decision| !d.allowed && !known.contains(&&d.route);
    let lost: Vec<usize> = (0..table.decisions.len())
        .filter(|&i| gone(&table.decisions[i]))
        .collect();
    if let (Some(&first), false) = (lost.first(), table.approved_only) {
        let mut name = table.decisions[first].route.name(plan);
        if lost.len() > 1 {
            name += &format!(" (+{})", lost.len() - 1);
        }
        found.push(Mistake {
            text: tr!(
                "a refused route is no longer in the plan: {name}. Look into \"Train routes\" whether another one should be refused instead",
                "zakázaná cesta už v plánu není: {name}. Podívejte se do „Jízdní cesty“, jestli místo ní nemá být zakázaná jiná",
                "eine gesperrte Fahrstraße ist nicht mehr im Gleisplan: {name}. Sehen Sie unter „Fahrstraßen“ nach, ob stattdessen eine andere gesperrt werden soll"
            ),
            repair: Some(Repair::ForgetRoutes(lost)),
            ..Mistake::default()
        });
    }
    let impossible = table.decisions.iter().filter(|d| {
        let refused = tracks.refused.iter().zip(&keys[1]);
        let mut own = refused.filter(|(_, k)| **k == d.route);
        table.allows(&d.route) && !d.conditions.is_empty() && own.next().is_some()
    });
    for d in impossible {
        let name = d.route.name(plan);
        found.push(Mistake {
            text: tr!(
                "{name} is not used: one of its conditions in \"Train routes\" can not be met. It needs a switch or a section that is not in the plan, or contradicts the route",
                "{name} se nepoužívá: některou podmínku v „Jízdní cesty“ nejde splnit. Chybí pro ni v plánu výhybka nebo úsek, nebo odporuje cestě",
                "{name} wird nicht verwendet: Eine Bedingung unter „Fahrstraßen“ ist nicht erfüllbar. Ihr fehlt eine Weiche oder ein Abschnitt im Gleisplan, oder sie widerspricht der Fahrstraße"
            ),
            ..Mistake::default()
        });
    }
    let waits = |k: &&RouteKey| !table.decisions.iter().any(|d| d.route == **k);
    let mut waiting: Vec<&RouteKey> = vec![];
    for &k in known.iter().filter(|k| table.approved_only && waits(k)) {
        if !waiting.contains(&k) {
            waiting.push(k);
        }
    }
    if let Some(first) = waiting.first() {
        let (count, name) = (waiting.len(), first.name(plan));
        found.push(Mistake {
            text: tr!(
                "routes that wait for your approval in \"Train routes\": {count}, for example {name}",
                "cesty, které čekají na schválení v „Jízdní cesty“: {count}, například {name}",
                "Fahrstraßen, die unter „Fahrstraßen“ auf Ihre Freigabe warten: {count}, zum Beispiel {name}"
            ),
            ..Mistake::default()
        });
    }
    found
}

/// All routes of a plan that is just being edited, as JSON for the table.
pub fn published(plan: &Plan) -> String {
    let tracks = Tracks::new(plan);
    // the page compares keys with those in the plan as texts, so their fields keep the same order
    format!(
        "{{\"routes\":{},\"refused\":{},\"keys\":{}}}",
        serde_json::to_string(&tracks.routes).expect("plain data"),
        serde_json::to_string(&tracks.refused).expect("plain data"),
        serde_json::to_string(&tracks.keys(plan)).expect("plain data")
    )
}

/// Why a route that the drawing allows can not be set.
pub fn refusal() -> &'static str {
    pick(
        "this route is not allowed in \"Train routes\"",
        "tahle cesta není v „Jízdní cesty“ povolená",
        "diese Fahrstraße ist unter „Fahrstraßen“ nicht zugelassen",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table in the editor gets all routes of a plan that is not stored, also the refused ones.
    #[test]
    fn routes_for_the_editor() {
        let mut plan = Plan::test();
        let tracks = Tracks::new(&plan);
        let count = refuse(&mut plan, &tracks, |r| r.signal == 0);
        let table: serde_json::Value = serde_json::from_str(&published(&plan)).unwrap();
        let long = |v: &serde_json::Value| v.as_array().unwrap().len();
        assert!(count > 0);
        assert_eq!(long(&table["refused"]), count);
        assert_eq!(long(&table["routes"]) + count, tracks.routes.len());
        for (kind, list) in ["routes", "refused"].iter().enumerate() {
            assert_eq!(long(&table["keys"][kind]), long(&table[*list]));
        }
        // the page finds a decision of the stored plan by the text of its key
        let key = serde_json::to_string(&plan.route_table.decisions[0].route).unwrap();
        let stored = serde_json::to_string(&plan).unwrap();
        assert!(stored.contains(&key), "{key}");
        assert!(published(&plan).contains(&key), "{key}");
    }

    fn refuse(plan: &mut Plan, tracks: &Tracks, wanted: impl Fn(&Route) -> bool) -> usize {
        let chosen = tracks.routes.iter().filter(|r| wanted(r));
        let keys: Vec<RouteKey> = chosen.map(|r| RouteKey::new(plan, tracks, r)).collect();
        let count = keys.len();
        let refused = keys.into_iter().map(|route| Decision {
            route,
            allowed: false,
            conditions: vec![],
        });
        plan.route_table.decisions.extend(refused);
        count
    }

    /// Every route can be decided about alone. Only the way back from a section farther belongs
    /// to the ordinary route from the same signal.
    #[test]
    fn keys_are_unique() {
        let bare = |mut p: Plan| {
            p.signals.clear();
            p.with_track_ends()
        };
        for plan in [
            Plan::test(),
            bare(Plan::test()),
            Plan::signal_at_the_switch(8.0),
        ] {
            let t = Tracks::new(&plan);
            let [keys, refused] = t.keys(&plan);
            assert!(refused.is_empty() && keys.len() == t.routes.len());
            for (i, k) in keys.iter().enumerate() {
                let sections = |r: &Route| -> Vec<usize> {
                    let first = usize::from(r.approach);
                    r.parts[first..].iter().map(|p| p.section).collect()
                };
                // a line drawn at both edges of the plan has its end twice, but it is one track
                for j in (0..i).filter(|&j| keys[j] == *k) {
                    let (a, b) = (&t.routes[i], &t.routes[j]);
                    let same = (a.start, sections(a)) == (b.start, sections(b));
                    assert!(same || a.from_afar != b.from_afar, "{k:?}");
                }
            }
        }
    }

    #[test]
    fn refused_routes_are_gone() {
        let mut plan = Plan::test();
        let all = Tracks::new(&plan);
        let from = |plan: &Plan| {
            let mut signals = plan.signals.iter();
            signals.position(|n| n.name == "Sig-3-F").unwrap()
        };
        let signal = from(&plan);
        let target = all
            .routes
            .iter()
            .find(|r| r.signal == signal)
            .unwrap()
            .target;
        let own = |r: &Route| (r.signal, r.target) == (signal, target);
        let count = refuse(&mut plan, &all, own);
        assert!(count > 0);

        // it also survives saving
        let plan = Plan::from_json(&plan.json()).unwrap();
        let t = Tracks::new(&plan);
        assert_eq!(t.routes.len() + count, all.routes.len());
        assert!(!t.routes.iter().any(own));
        let e = t.find(signal, target, false).unwrap_err();
        assert_eq!(e, refusal());
        assert_eq!(mistakes(&plan, &t), []);

        // a renamed signal without its decision is reported
        let mut renamed = plan.clone();
        renamed.signals[signal].name = "Other".into();
        let t = Tracks::new(&renamed);
        assert_eq!(t.routes.len(), all.routes.len());
        let found = mistakes(&renamed, &t);
        assert_eq!(found.len(), 1);
        let lost: Vec<usize> = (0..count).collect();
        assert_eq!(found[0].repair, Some(Repair::ForgetRoutes(lost)));
    }

    #[test]
    fn only_approved_routes() {
        let mut plan = Plan::test();
        let all = Tracks::new(&plan);
        plan.route_table.approved_only = true;
        let t = Tracks::new(&plan);
        assert!(t.routes.is_empty());
        assert_eq!(mistakes(&plan, &t).len(), 1);
        for (i, r) in all.routes.iter().enumerate() {
            plan.route_table.decisions.push(Decision {
                route: RouteKey::new(&plan, &all, r),
                allowed: i > 0,
                conditions: vec![],
            });
        }
        let t = Tracks::new(&plan);
        assert_eq!(t.routes[..], all.routes[1..]);
        assert_eq!(mistakes(&plan, &t), []);
        // two decisions about one route: the stricter one counts
        let first = plan.route_table.decisions[1].route.clone();
        plan.route_table.decisions.push(Decision {
            route: first,
            allowed: false,
            conditions: vec![],
        });
        assert_eq!(Tracks::new(&plan).routes[..], all.routes[2..]);
    }
}
