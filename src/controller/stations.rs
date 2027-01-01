//! Local operation of a station. The user is its dispatcher and sets all routes from its
//! signals; trains go on by themselves when a route is set for them. Everything else stays
//! automatic.
//!
//! Stations that are next to each other offer their trains: one leaves for a station under
//! local operation only with the consent of its dispatcher. The other way round the user
//! offers the train and the automatic operation accepts it when it can get it further.
//!
//! This decides only who sets a route and when. What may be set is still up to the
//! interlocking, so nobody can set a dangerous route here either.

use super::automation::{Run, Stage};
use super::interlocking::Phase;
use super::{json_list, text_json, Controller};
use crate::deadlock::Witness;
use crate::lang::pick;
use crate::plan::StopTrack;
use crate::tr;
use crate::trips::{Move, Trip};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;

/// A train standing in a station is offered so many seconds before its departure.
const OFFERED_BEFORE: f64 = 20.0;
/// How often an automatic station thinks about a train offered to it.
const RETRY: f64 = 1.0;

struct Station {
    name: String,
    /// The user sets its routes.
    local: bool,
    /// Stations next to it, trains come from them.
    neighbours: BTreeSet<usize>,
    /// Trains come to it also from tracks without a station.
    others: bool,
    /// Under local operation it accepts trains from these stations by itself, as a line with
    /// a given consent does. "" = from tracks without a station.
    accepts: BTreeSet<String>,
}

/// Stations of the plan, by the names that its tracks and signals have.
#[derive(Default)]
pub(super) struct Stations {
    all: Vec<Station>,
    /// Signal or section -> its station; None = it is on the line.
    signals: Vec<Option<usize>>,
    sections: Vec<Option<usize>>,
}

/// What the dispatcher of a station has said to a train.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Answer {
    Offered,
    Refused,
    Given,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Consent {
    pub station: usize,
    pub answer: Answer,
}

/// The move that a train makes when it gets to the signal where it starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Next {
    pub index: usize,
    /// The route set for it. None = an automatic station has only accepted the train and
    /// keeps the way to it free.
    pub lock: Option<u16>,
}

/// Who has to agree with a move.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Need {
    Nobody,
    /// The dispatcher of the station.
    Consent(usize),
    /// The automatic operation.
    Acceptance,
}

/// Has an automatic station accepted the train, and by which way?
#[derive(Clone, Copy, Debug, PartialEq)]
enum Accepted {
    No,
    This,
    Another,
}

/// The timetable gets the tracks chosen by the user again.
fn add_tracks(run: &mut Run) {
    for (stop, track) in &run.extra {
        if let Some(s) = run.train.stops.get_mut(*stop) {
            s.tracks.push(track.clone());
        }
    }
}

impl Stations {
    pub(super) fn is_local(&self, station: Option<usize>) -> bool {
        station.is_some_and(|i| self.all[i].local)
    }

    /// Does the station accept trains from the other one without asking the user?
    fn accepts(&self, station: usize, from: Option<usize>) -> bool {
        self.all[station].accepts.contains(self.name(from))
    }

    fn name(&self, station: Option<usize>) -> &str {
        station.map_or("", |i| &self.all[i].name)
    }
}

impl Controller {
    // ------------------------------------------------------------ stations of the plan

    /// Which station has which signals. Call it after a change of the plan.
    pub(super) fn find_stations(&mut self) {
        let mut all: Vec<Station> = vec![];
        let mut known: BTreeMap<String, usize> = BTreeMap::new();
        let mut station = |name: &str| -> Option<usize> {
            let name = name.trim();
            if name.is_empty() {
                return None;
            }
            Some(*known.entry(name.into()).or_insert_with(|| {
                all.push(Station {
                    name: name.into(),
                    local: false,
                    neighbours: BTreeSet::new(),
                    others: false,
                    accepts: BTreeSet::new(),
                });
                all.len() - 1
            }))
        };
        let plan = &self.plan;
        let mut sections: Vec<Option<usize>> =
            plan.sections.iter().map(|s| station(&s.station)).collect();
        // parts with the same sensor are one section for the trains
        for i in 0..sections.len() {
            if let (Some(k), Some(own)) = (self.tracks.section(i), sections[i]) {
                sections[k].get_or_insert(own);
            }
        }
        let signals: Vec<Option<usize>> = (plan.signals.iter().enumerate())
            .map(|(i, n)| {
                if let Some(own) = &n.station {
                    return station(own);
                }
                if n.automatic {
                    return None;
                }
                let mut own = self.tracks.routes.iter().filter(|r| r.signal == i);
                let route = own.find(|r| !r.from_afar)?;
                let behind = route.parts.get(usize::from(route.approach));
                sections[route.start].or_else(|| sections[behind?.section])
            })
            .collect();
        let stops = plan.trains.iter().flat_map(|t| &t.stops);
        let mut stops = stops.flat_map(|s| &s.tracks);
        let elsewhere = stops.any(|t| {
            let section = plan.section_with(t.sensor);
            section.is_some_and(|s| sections[s].is_none())
        });
        let next_to = self.next_to_each_other(&signals, &sections);
        for (i, s) in all.iter_mut().enumerate() {
            let from = next_to.iter().filter(|(_, to)| *to == i);
            s.neighbours = from.map(|(from, _)| *from).collect();
            s.others = elsewhere || s.neighbours.is_empty();
            if let Some(before) = self.stations.all.iter().find(|b| b.name == s.name) {
                s.local = before.local;
                s.accepts = before.accepts.clone();
            }
        }
        self.stations = Stations {
            all,
            signals,
            sections,
        };
    }

    /// Pairs of stations where a train gets from the first one right to the second one.
    fn next_to_each_other(
        &self,
        signals: &[Option<usize>],
        sections: &[Option<usize>],
    ) -> BTreeSet<(usize, usize)> {
        let mut pairs = BTreeSet::new();
        let ordinary = || {
            let all = self.tracks.routes.iter();
            all.filter(|r| !r.shunting && !r.from_afar)
        };
        for (first, from) in signals.iter().enumerate() {
            let Some(from) = *from else {
                continue;
            };
            let (mut seen, mut ahead) = (BTreeSet::from([first]), vec![first]);
            while let Some(signal) = ahead.pop() {
                for r in ordinary().filter(|r| r.signal == signal) {
                    let there = r.end_signal.and_then(|s| signals[s]);
                    match (there.or(sections[r.target]), r.end_signal) {
                        (Some(to), _) if to != from => drop(pairs.insert((from, to))),
                        // the line has more sections with signals, the first one may still be
                        // a part of the station
                        (_, Some(s)) if there.is_none() && seen.insert(s) => ahead.push(s),
                        _ => {}
                    }
                }
            }
        }
        pairs
    }

    fn signal_station(&self, signal: usize) -> Option<usize> {
        self.stations.signals.get(signal).copied().flatten()
    }

    pub(super) fn section_station(&self, section: usize) -> Option<usize> {
        self.stations.sections.get(section).copied().flatten()
    }

    /// The station from whose signal the move starts.
    fn station_of(&self, m: &Move) -> Option<usize> {
        self.signal_station(self.tracks.routes[m.route].signal)
    }

    /// The station of the place where the train gets by its latest route.
    pub(super) fn station_at(&self, trip: &Trip, node: usize) -> Option<usize> {
        let n = &trip.nodes[node];
        match n.signal {
            Some(s) if !n.standing => self.signal_station(s),
            _ => (self.section_station(n.section))
                .or_else(|| n.signal.and_then(|s| self.signal_station(s)))
                .or_else(|| n.moves.first().and_then(|m| self.station_of(m))),
        }
    }

    /// The next station on the way of the train after the move, and whether the move ends
    /// right in it. None = the train only turns behind the signal and comes back.
    fn next_station(&self, trip: &Trip, m: &Move) -> Option<(Option<usize>, bool)> {
        if self.tracks.routes[m.route].shunting {
            return None;
        }
        let mut node = m.to;
        for step in 0..trip.nodes.len() {
            let there = self.station_at(trip, node);
            let n = &trip.nodes[node];
            match n.moves.first() {
                Some(next) if there.is_none() && !n.standing => node = next.to,
                _ => return Some((there, step == 0)),
            }
        }
        Some((None, false))
    }

    /// Who has to agree before the train makes the move.
    fn need(&self, run: &Run, m: &Move) -> Need {
        let from = self.station_of(m);
        let Some((to, at_once)) = self.next_station(&run.trip, m).filter(|t| t.0 != from) else {
            return Need::Nobody;
        };
        match to {
            // a train that is already on the line can not be refused any more
            Some(t) if self.stations.is_local(to) => {
                match from.is_some() || run.place().standing || at_once {
                    true => Need::Consent(t),
                    false => Need::Nobody,
                }
            }
            _ if self.stations.is_local(from) => Need::Acceptance,
            _ => Need::Nobody,
        }
    }

    /// Has everybody who has to agree with the move already done so?
    fn is_agreed(&self, run: &Run, index: usize) -> bool {
        match self.need(run, &run.place().moves[index]) {
            Need::Nobody => true,
            Need::Consent(station) => run.has_consent(station),
            Need::Acceptance => run.next.is_some_and(|n| n.index == index),
        }
    }

    // ------------------------------------------------------------ for the automatic operation

    /// Why the automatic operation can not make the move by itself: it is up to the user.
    pub(super) fn up_to_the_user(&self, run: &Run, m: &Move) -> Option<String> {
        let from = self.station_of(m);
        if self.stations.is_local(from) {
            let signal = self.tracks.routes[m.route].signal;
            if self.has_route_from(signal) && run.next.is_none() {
                return Some(tr!(
                    "the route from signal {} does not lead where its timetable does",
                    "cesta od návěstidla {} nevede tam, kam jeho jízdní řád",
                    "die Fahrstraße von Signal {} führt nicht dorthin, wohin der Fahrplan führt",
                    self.plan.signals[signal].name
                ));
            }
            return Some(tr!(
                "{}, the route is set by hand",
                "{}, cestu staví výpravčí",
                "{}, die Fahrstraße wird von Hand eingestellt",
                self.stations.name(from)
            ));
        }
        let Need::Consent(station) = self.need(run, m) else {
            return None;
        };
        (!run.has_consent(station)).then(|| {
            tr!(
                "{} has not given its consent yet",
                "{} ještě neudělila souhlas",
                "{} hat noch nicht zugestimmt",
                self.stations.name(Some(station))
            )
        })
    }

    /// The same when the train has no other way. It must not get precedence for such waiting,
    /// the others would stop because of it.
    pub(super) fn waits_for_the_user(&self, run: &Run) -> Option<String> {
        let mut all = run
            .place()
            .moves
            .iter()
            .map(|m| self.up_to_the_user(run, m));
        let first = all.next()??;
        all.all(|w| w.is_some()).then_some(first)
    }

    /// The train has got on a route; `station` whose signal it was.
    pub(super) fn entered_station(&self, run: &mut Run, index: usize) {
        let from = self.station_of(&run.place().moves[index]);
        run.consent = run.consent.filter(|c| Some(c.station) != from);
        run.offered = None;
    }

    /// A train other than `who` for which the way over the section is kept.
    pub(super) fn promised_to(&self, section: usize, who: Option<u16>) -> Option<u16> {
        let promised = |r: &&Run| {
            let next = r
                .next
                .filter(|n| n.lock.is_none() && Some(r.address) != who);
            next.is_some_and(|n| r.place().moves[n.index].sections.contains(&section))
        };
        self.active_runs().find(promised).map(|r| r.address)
    }

    /// The route set for the train in advance, while nothing has entered it.
    pub(super) fn waiting_route(&self, run: &Run) -> Option<u16> {
        let lock = run.next?.lock?;
        let route = &self.tracks.routes[run.place().moves[run.next?.index].route];
        let mut parts = route.parts.iter().skip(route.approach.into());
        parts.all(|p| !self.occupied(p.section)).then_some(lock)
    }

    /// Gives back what has been set or promised in advance.
    pub(super) fn drop_next(&mut self, now: Instant, run: &mut Run) {
        let Some(next) = run.next.take() else {
            return;
        };
        self.auto.guard.undo((run.address, run.node, next.index));
        if let Some(lock) = next.lock {
            let target = run.trip.nodes[run.place().moves[next.index].to].section;
            self.drop_train_routes(now, run.address, Some(lock));
            if target != run.place().section && !run.leaving.contains(&target) {
                self.auto.owners.remove(&target);
            }
        }
    }

    // ------------------------------------------------------------ every moment

    /// Offers of trains and answers to them; trains take routes set for them in advance.
    pub(super) fn stations_step(&mut self, now: Instant) {
        if self.stations.all.is_empty() || self.time_held() {
            return;
        }
        for a in self.active_runs().map(|r| r.address).collect::<Vec<_>>() {
            let before = self.auto.runs[&a].clone();
            let mut run = before.clone();
            if matches!(run.stage, Stage::Acquiring | Stage::Resuming) || run.resumed.is_some() {
                continue;
            }
            let failed = |l: u16| self.route_state(l).is_none_or(|r| r.phase == Phase::Broken);
            if run.next.and_then(|n| n.lock).is_some_and(failed) {
                self.drop_next(now, &mut run);
                self.notify(tr!(
                    "{}: the route set in advance has failed, set it again",
                    "{}: předem postavená cesta selhala, postavte ji znovu",
                    "{}: Die im Voraus eingestellte Fahrstraße ist gestört, stellen Sie sie erneut ein",
                    self.train_name(a)
                ));
            }
            self.offer_to_the_user(&mut run);
            self.take_ready_route(&mut run);
            self.answer_offer(now, &mut run);
            self.forget_tracks(&mut run);
            self.auto.runs.insert(a, run);
        }
    }

    /// Does the train ask for its next route now or in a while?
    fn leaves_soon(&self, run: &Run) -> bool {
        if run.node == 0 && !run.on && !run.needed {
            return false;
        }
        match run.stage {
            Stage::Standing { until } => {
                until - self.auto_clock() <= OFFERED_BEFORE
                    && self.until_due(run, run.place()) <= OFFERED_BEFORE
            }
            Stage::Asking { .. } => self.until_due(run, run.place()) <= OFFERED_BEFORE,
            Stage::Setting { .. } | Stage::Riding { .. } => !run.place().standing,
            _ => false,
        }
    }

    fn offer_to_the_user(&mut self, run: &mut Run) {
        let first = run.place().moves.first();
        let wanted = first.and_then(|m| match self.need(run, m) {
            Need::Consent(station) => Some((station, self.station_of(m))),
            _ => None,
        });
        // it goes elsewhere, or the station is not operated by the user any more
        run.consent = run.consent.filter(|c| {
            self.stations.is_local(Some(c.station))
                && (c.answer == Answer::Given || wanted.is_some_and(|w| w.0 == c.station))
        });
        let Some((station, from)) = wanted.filter(|_| run.consent.is_none()) else {
            return;
        };
        // from a station of the user it goes only when the user offers it
        if self.stations.is_local(from) || !self.leaves_soon(run) {
            return;
        }
        self.offer(run, station, from);
    }

    fn offer(&mut self, run: &mut Run, station: usize, from: Option<usize>) {
        let accepted = self.stations.accepts(station, from);
        run.consent = Some(Consent {
            station,
            answer: if accepted {
                Answer::Given
            } else {
                Answer::Offered
            },
        });
        let (name, to) = (
            self.train_name(run.address),
            self.stations.name(Some(station)),
        );
        let text = match self.stations.name(from) {
            "" if accepted => tr!(
                "{to}: {name} is accepted automatically",
                "{to}: vlak {name} je přijatý samočinně",
                "{to}: {name} wird selbsttätig angenommen"
            ),
            from if accepted => tr!(
                "{to}: {name} from {from} is accepted automatically",
                "{to}: vlak {name} je přijatý samočinně ({from})",
                "{to}: {name} von {from} wird selbsttätig angenommen"
            ),
            "" => tr!(
                "{to}: {name} is offered",
                "{to}: nabídnutý vlak {name}",
                "{to}: {name} wird angeboten"
            ),
            from => tr!(
                "{to}: {from} offers {name}",
                "{to}: {from} nabízí vlak {name}",
                "{to}: {from} bietet {name} an"
            ),
        };
        self.notify(text);
    }

    /// The automatic operation accepts a train when it can go on and nobody gets blocked by it.
    fn answer_offer(&mut self, now: Instant, run: &mut Run) {
        let clock = self.auto_clock();
        let Some(offered) = run.offered.as_ref().filter(|_| run.next.is_none()) else {
            return;
        };
        if clock < offered.next_try {
            return;
        }
        let mut refused: Option<String> = None;
        for (i, m) in run.trip.clone().nodes[run.node].moves.iter().enumerate() {
            if self.need(run, m) != Need::Acceptance || !self.can_prepare(run, m) {
                continue;
            }
            let why = match self.move_possible(now, run, i) {
                Err(e) => e,
                Ok((_, witness)) => {
                    self.auto.guard.accept(witness);
                    (run.offered, run.waiting) = (None, None);
                    run.next = Some(Next {
                        index: i,
                        lock: None,
                    });
                    let to = self.next_station(&run.trip, m).and_then(|t| t.0);
                    let (name, to) = (self.train_name(run.address), self.stations.name(to));
                    let text = match to {
                        "" => tr!(
                            "{name} is accepted, set its route",
                            "{name}: vlak je přijatý, postavte mu cestu",
                            "{name} ist angenommen, stellen Sie die Fahrstraße ein"
                        ),
                        to => tr!(
                            "{to} accepts {name}, set its route",
                            "{to} přijímá vlak {name}, postavte mu cestu",
                            "{to} nimmt {name} an, stellen Sie die Fahrstraße ein"
                        ),
                    };
                    return self.notify(text);
                }
            };
            refused.get_or_insert(why);
        }
        run.offered = Some(Offered {
            next_try: clock + RETRY,
            why: refused.unwrap_or_default(),
        });
    }

    /// The dispatcher has set the route over the section, and no train is on it yet. It waits
    /// for one, so it does not stand in the way of the others for good.
    pub(super) fn set_by_dispatcher(&self, section: usize) -> bool {
        self.waiting_signal(section)
            .is_some_and(|s| self.stations.is_local(self.signal_station(s)))
    }

    /// A route set by hand from the signal in front of the train belongs to the train.
    fn take_ready_route(&mut self, run: &mut Run) {
        if run.next.is_some_and(|n| n.lock.is_some()) || self.can_not_get_route(run).is_some() {
            return;
        }
        let place = run.place();
        let Some(signal) = place
            .signal
            .filter(|&s| !place.standing && self.stations.is_local(self.signal_station(s)))
        else {
            return;
        };
        let Some((id, route)) = self.free_route_from(signal, place.section) else {
            return;
        };
        let mut chosen = run.clone();
        let Ok(index) = self.choose_move(&mut chosen, route) else {
            return;
        };
        if self.need(&chosen, &chosen.place().moves[index]) != Need::Nobody {
            return;
        }
        if chosen.extra.len() != run.extra.len() {
            self.auto.guard.renew(run.address);
        }
        *run = chosen;
        self.give_route(id, run.address);
        self.hold_next(run, index, id);
    }

    fn hold_next(&mut self, run: &mut Run, index: usize, lock: u16) {
        let target = run.trip.nodes[run.place().moves[index].to].section;
        self.auto.owners.insert(target, run.address);
        run.next = Some(Next {
            index,
            lock: Some(lock),
        });
        (run.offered, run.waiting) = (None, None);
    }

    // ------------------------------------------------------------ tracks chosen by the user

    /// Finds the move of the train that uses the route. In a station the train may get
    /// a track that its timetable does not have, if it can go on from there.
    fn choose_move(&self, run: &mut Run, route: usize) -> Result<usize, String> {
        let routes = &self.tracks.routes;
        let r = &routes[route];
        let same = |m: &Move| {
            let own = &routes[m.route];
            m.route == route || own.early && r.shunting && own.signal == r.signal
        };
        if let Some(i) = run.place().moves.iter().position(same) {
            return Ok(i);
        }
        let name = self.train_name(run.address);
        let track = self.section_name(r.target);
        let elsewhere = || {
            tr!(
                "{name} does not go to {track}, its way leads elsewhere",
                "{name} na {track} nejede, jeho cesta vede jinam",
                "{name} fährt nicht nach {track}, der Weg führt woandershin"
            )
        };
        let stop = (run.place().stop + 1) % run.train.stops.len().max(1);
        let here = self.section_station(r.target);
        let stops_here = |t: &StopTrack| {
            let section = self.plan.section_with(t.sensor);
            section.is_some_and(|s| self.section_station(s) == here)
        };
        let tracks = &run.train.stops[stop].tracks;
        // it starts and ends on one track only
        let may = run.journey.is_none()
            && stop > 0
            && here.is_some()
            && !r.shunting
            && tracks.iter().any(stops_here);
        let Some(sensor) = self.sensor(r.target).filter(|_| may) else {
            return Err(elsewhere());
        };
        let from = Some(self.tracks.comes_from(r, &self.plan));
        let time = self.usual_time(run.address, sensor, from, run.train.station_speed);
        let mut wider = run.clone();
        wider.extra.push((stop, StopTrack { sensor, time }));
        wider.train.stops[stop]
            .tracks
            .push(StopTrack { sensor, time });
        let on = |_| {
            tr!(
                "{name} could not go on from {track} by its timetable",
                "{name} by z {track} nemohl podle jízdního řádu pokračovat",
                "{name} könnte von {track} nach dem Fahrplan nicht weiterfahren"
            )
        };
        self.refit(&mut wider).map_err(on)?;
        // not by a detour through a station where the train never goes
        let stations = |trip: &Trip| -> BTreeSet<usize> {
            let all = trip.nodes.iter();
            all.filter_map(|n| self.section_station(n.section))
                .collect()
        };
        if !stations(&wider.trip).is_subset(&stations(&run.trip)) {
            return Err(on(String::new()));
        }
        let index = wider.place().moves.iter().position(same);
        let index = index.ok_or_else(elsewhere)?;
        *run = wider;
        Ok(index)
    }

    /// Finds the place of the train in its changed timetable.
    fn refit(&self, run: &mut Run) -> Result<(), String> {
        let trip = Trip::new(&run.train, &self.plan, &self.tracks)?;
        let lost = String::new;
        let node = |old: usize| -> Option<usize> {
            let n = &run.trip.nodes[old];
            if old == 0 {
                return Some(0);
            }
            let key = |n: &crate::trips::Node| (n.stop, n.standing, n.section, n.signal, n.forward);
            trip.nodes.iter().position(|x| key(x) == key(n))
        };
        let here = node(run.node).ok_or_else(lost)?;
        let moved = |(from, index): (usize, usize)| -> Option<(usize, usize)> {
            let route = run.trip.nodes[from].moves.get(index)?.route;
            let from = node(from)?;
            let mut moves = trip.nodes[from].moves.iter();
            Some((from, moves.position(|m| m.route == route && m.to == here)?))
        };
        let rides = matches!(run.stage, Stage::Setting { .. } | Stage::Riding { .. });
        let last = match moved(run.last_move) {
            Some(last) => last,
            // it is needed only on the way; standing, the train knows its place without it
            None if !rides => (0, usize::MAX),
            None => return Err(lost()),
        };
        run.node = here;
        run.last_move = last;
        run.trip = Arc::new(trip);
        Ok(())
    }

    /// A track added for one ride is not in the timetable any longer when the train has left it.
    fn forget_tracks(&mut self, run: &mut Run) {
        let extra = |s: usize| {
            let sensor = self.sensor(s);
            run.extra.iter().any(|(_, t)| Some(t.sensor) == sensor)
        };
        let still = run.next.is_some()
            || run.extra.is_empty()
            || extra(run.place().section)
            || extra(run.origin().section)
            || matches!(run.stage, Stage::Setting { .. } | Stage::Arriving { .. });
        if still {
            return;
        }
        let mut original = run.clone();
        original.train = run.timetable();
        original.extra.clear();
        if self.refit(&mut original).is_ok() {
            *run = original;
            self.auto.guard.renew(run.address);
        }
    }

    // ------------------------------------------------------------ commands of the user

    pub(super) fn has_station(&self, station: usize) -> bool {
        station < self.stations.all.len()
    }

    /// The user takes over a station, or gives it back to the automatic operation.
    pub(super) fn operate_station(&mut self, now: Instant, station: usize, local: bool) {
        if self.stations.all[station].local == local {
            return;
        }
        self.stations.all[station].local = local;
        let name = self.stations.all[station].name.clone();
        for a in self.active_runs().map(|r| r.address).collect::<Vec<_>>() {
            let mut run = self.auto.runs[&a].clone();
            if local {
                // it is too late to refuse a train that has already left the station before
                let on_line =
                    !run.place().standing && self.station_at(&run.trip, run.node).is_none();
                let first = run.place().moves.first().filter(|_| on_line);
                let to = first.and_then(|m| self.next_station(&run.trip, m));
                if to.is_some_and(|t| t.0 == Some(station)) {
                    run.consent = Some(Consent {
                        station,
                        answer: Answer::Given,
                    });
                }
            } else {
                run.consent = run.consent.filter(|c| c.station != station);
                if self.station_at(&run.trip, run.node) == Some(station) {
                    run.offered = None;
                    if run.next.is_some_and(|n| n.lock.is_none()) {
                        self.drop_next(now, &mut run);
                    }
                }
            }
            self.auto.runs.insert(a, run);
        }
        self.notify(match local {
            true => tr!(
                "{name}: local operation, you set the routes",
                "{name}: místní obsluha, cesty stavíte vy",
                "{name}: örtliche Bedienung, die Fahrstraßen stellen Sie ein"
            ),
            false => tr!(
                "{name}: automatic operation",
                "{name}: automatický provoz",
                "{name}: Automatikbetrieb"
            ),
        });
    }

    /// From now on the station accepts trains from the other one by itself, or not any more.
    /// `from` = the station itself means trains from tracks without a station.
    pub(super) fn accept_from(&mut self, station: usize, from: usize, on: bool) {
        let from = Some(from).filter(|f| *f != station);
        let name = self.stations.name(from).to_string();
        let accepts = &mut self.stations.all[station].accepts;
        if !on {
            accepts.remove(&name);
            return;
        }
        accepts.insert(name);
        // those that already wait for the answer; one refused by the user stays refused
        let offered = Some(Consent {
            station,
            answer: Answer::Offered,
        });
        let waits = |r: &&Run| {
            let first = r.place().moves.first();
            r.consent == offered && first.is_some_and(|m| self.station_of(m) == from)
        };
        let waiting: Vec<u16> = self
            .active_runs()
            .filter(waits)
            .map(|r| r.address)
            .collect();
        for a in waiting {
            self.auto.runs.entry(a).and_modify(|r| {
                r.consent = Some(Consent {
                    station,
                    answer: Answer::Given,
                });
            });
        }
    }

    /// The user gives or refuses the consent to an offered train.
    pub(super) fn answer_train(&mut self, address: u16, given: bool) -> Result<(), String> {
        let name = self.train_name(address);
        let run = self.auto.runs.get(&address).filter(|r| r.active());
        let Some((run, consent)) = run.and_then(|r| Some((r, r.consent?))) else {
            return Err(tr!(
                "{name} is not offered",
                "vlak {name} není nabídnutý",
                "{name} ist nicht angeboten"
            ));
        };
        let mut moves = run.place().moves.iter();
        let mut waits = || moves.any(|m| self.need(run, m) == Need::Consent(consent.station));
        if !given && (run.next.is_some() || !waits()) {
            return Err(tr!(
                "{name} is already on its way",
                "{name} už je na cestě",
                "{name} ist bereits unterwegs"
            ));
        }
        let answer = if given {
            Answer::Given
        } else {
            Answer::Refused
        };
        self.auto
            .runs
            .entry(address)
            .and_modify(|r| r.consent = Some(Consent { answer, ..consent }));
        Ok(())
    }

    /// The user offers a train to the next station, or takes the offer back.
    pub(super) fn offer_train(
        &mut self,
        now: Instant,
        address: u16,
        offered: bool,
    ) -> Result<(), String> {
        let mut run = self.run_in_local_station(address)?;
        if !offered {
            run.offered = None;
            run.consent = None;
            if run.next.is_some_and(|n| n.lock.is_none()) {
                self.drop_next(now, &mut run);
            }
            self.auto.runs.insert(address, run);
            return Ok(());
        }
        let mut needs = run.place().moves.iter().map(|m| {
            let need = (self.need(&run, m), self.station_of(m));
            (need, self.can_prepare(&run, m))
        });
        let found = needs.clone().find(|n| n.0 .0 != Need::Nobody && n.1);
        if found.is_none() && needs.any(|n| n.0 .0 != Need::Nobody) {
            return Err(self.not_stopped(address));
        }
        let Some(((need, from), _)) = found else {
            return Err(tr!(
                "{} does not leave for another station from here",
                "{} odsud do jiné stanice neodjíždí",
                "{} fährt von hier nicht in einen anderen Bahnhof",
                self.train_name(address)
            ));
        };
        match need {
            Need::Consent(station) if !run.has_consent(station) => {
                self.offer(&mut run, station, from);
            }
            Need::Acceptance if run.next.is_none() => {
                run.offered = Some(Offered {
                    next_try: 0.0,
                    why: String::new(),
                });
            }
            _ => {}
        }
        self.auto.runs.insert(address, run);
        Ok(())
    }

    fn run_in_local_station(&self, address: u16) -> Result<Run, String> {
        let run = self.auto.runs.get(&address).filter(|r| r.active());
        let run = run.filter(|r| {
            let mut moves = r.place().moves.iter();
            moves.any(|m| self.stations.is_local(self.station_of(m)))
        });
        run.cloned().ok_or_else(|| {
            tr!(
                "{} is not in a station under local operation",
                "{} není ve stanici s místní obsluhou",
                "{} ist in keinem örtlich bedienten Bahnhof",
                self.train_name(address)
            )
        })
    }

    fn not_stopped(&self, address: u16) -> String {
        tr!(
            "{} has not stopped yet",
            "{} ještě nezastavil",
            "{} hat noch nicht angehalten",
            self.train_name(address)
        )
    }

    /// Can the user already offer the train and set its route for the move? Also while it is
    /// only coming to the track where it stops, but not when it turns there: the switches
    /// that it has just passed have to be free first.
    fn can_prepare(&self, run: &Run, m: &Move) -> bool {
        let place = run.place();
        let goes_on = || {
            let route = &self.tracks.routes[m.route];
            m.forward == place.forward
                && !run.train.stops[place.stop].shunting()
                && !(route.shunting || route.early || route.from_afar)
        };
        match run.stage {
            _ if run.resumed.is_some() => false,
            Stage::Standing { .. } | Stage::Asking { .. } => true,
            Stage::Setting { .. } | Stage::Riding { .. } => !place.standing || goes_on(),
            Stage::Arriving { .. } => goes_on(),
            _ => false,
        }
    }

    /// Why no route can be set for the train now.
    fn can_not_get_route(&self, run: &Run) -> Option<String> {
        let name = self.train_name(run.address);
        if run.next.is_some_and(|n| n.lock.is_some()) {
            return Some(tr!(
                "{name} already has a route from here",
                "{name} už odsud cestu má",
                "{name} hat von hier bereits eine Fahrstraße"
            ));
        }
        if run.node == 0 && !run.on && !run.needed {
            return Some(tr!(
                "{name} ends here",
                "{name} tady končí",
                "{name} endet hier"
            ));
        }
        let ready = run.place().moves.iter().any(|m| self.can_prepare(run, m));
        (!ready).then(|| self.not_stopped(run.address))
    }

    /// The train under automatic operation that waits for a route from the signal, or will
    /// when it gets there, if the station is operated by the user.
    pub(super) fn train_at(&self, signal: usize, start: usize) -> Option<u16> {
        if !self.stations.is_local(self.signal_station(signal)) {
            return None;
        }
        let owner = *self.auto.owners.get(&start)?;
        let run = self.auto.runs.get(&owner).filter(|r| r.active())?;
        (run.place().section == start).then_some(owner)
    }

    /// Sets the route by which the train goes on by its timetable.
    pub(super) fn dispatch(
        &mut self,
        now: Instant,
        address: u16,
        force: bool,
    ) -> Result<(), String> {
        let run = self.run_in_local_station(address)?;
        let moves = run.place().moves.iter();
        let all = moves.filter(|m| self.stations.is_local(self.station_of(m)));
        let routes: Vec<usize> = all.map(|m| m.route).collect();
        self.set_route_for(now, address, &routes, force)
    }

    /// Sets one of the routes for the automatic train that is there or on its way there.
    pub(super) fn set_route_for(
        &mut self,
        now: Instant,
        address: u16,
        routes: &[usize],
        force: bool,
    ) -> Result<(), String> {
        let run = self.auto.runs[&address].clone();
        if let Some(why) = self.can_not_get_route(&run) {
            return Err(why);
        }
        let mut answers = vec![];
        // one without any doubts is better
        for force in [false, true].into_iter().filter(|f| !f || force) {
            for &r in routes {
                match self.try_route(now, &run, r, force) {
                    Ok(()) => return Ok(()),
                    Err(e) => answers.push(e),
                }
            }
        }
        // a question to the user is better than a refusal
        let question = answers.iter().position(|e| e.starts_with("CONFIRM"));
        Err(answers.swap_remove(question.unwrap_or(0)))
    }

    fn try_route(
        &mut self,
        now: Instant,
        before: &Run,
        route: usize,
        force: bool,
    ) -> Result<(), String> {
        let mut run = before.clone();
        let index = self.choose_move(&mut run, route)?;
        if !self.can_prepare(&run, &run.place().moves[index]) {
            return Err(self.not_stopped(run.address));
        }
        let changed = run.extra.len() != before.extra.len();
        let accepted = match run.next {
            Some(n) if n.index == index && !changed => Accepted::This,
            Some(_) => Accepted::Another,
            None => Accepted::No,
        };
        let old = self.auto.guard.witness().clone();
        if accepted == Accepted::Another {
            self.drop_next(now, &mut run);
        }
        if changed {
            self.auto.guard.renew(run.address);
        }
        self.auto.runs.insert(run.address, run.clone());
        let result = self.route_by_hand(now, &mut run, index, accepted, force);
        match result {
            Ok(()) => drop(self.auto.runs.insert(run.address, run)),
            Err(_) => {
                if changed {
                    self.auto.guard.renew(run.address);
                }
                self.auto.guard.accept(old);
                self.auto.runs.insert(before.address, before.clone());
            }
        }
        result
    }

    fn route_by_hand(
        &mut self,
        now: Instant,
        run: &mut Run,
        index: usize,
        accepted: Accepted,
        force: bool,
    ) -> Result<(), String> {
        let m = run.place().moves[index].clone();
        let name = self.train_name(run.address);
        match self.need(run, &m) {
            Need::Consent(station) if !run.has_consent(station) => {
                return Err(tr!(
                    "{} has not given its consent to {name} yet",
                    "{} vlaku {name} ještě neudělila souhlas",
                    "{} hat {name} noch nicht zugestimmt",
                    self.stations.name(Some(station))
                ));
            }
            // another track of the line does not matter, the way is checked again
            Need::Acceptance if accepted == Accepted::No => {
                return Err(tr!(
                    "offer {name} to the next station first",
                    "nejdřív vlak {name} nabídněte sousední stanici",
                    "bieten Sie {name} zuerst dem Nachbarbahnhof an"
                ));
            }
            _ => {}
        }
        let check = self.passable(now, run, &m)?;
        let mut doubts = check.doubts.clone();
        doubts.extend(self.notes_on(&self.tracks.routes[m.route]));
        let witness: Option<[Witness; 2]> = match accepted {
            Accepted::This => None,
            _ => {
                let found = self.keeps_moving(now, run.address, index);
                if found.is_none() {
                    doubts.push(tr!(
                        "the trains could block each other then",
                        "vlaky by se pak mohly navzájem zablokovat",
                        "die Züge könnten sich dann gegenseitig blockieren"
                    ));
                }
                found
            }
        };
        if !doubts.is_empty() && !force {
            return Err(format!("CONFIRM: {}", doubts.join("; ")));
        }
        if let Some(w) = witness {
            self.auto.guard.accept(w);
        }
        let lock = self.lock(now, m.route, check, Some(run.address));
        self.reserve(lock, &m.beyond);
        self.hold_next(run, index, lock);
        Ok(())
    }

    /// The user cancels a route set for an automatic train that has not started on it.
    /// False = it is not such a route.
    pub(super) fn cancel_for_train(&mut self, now: Instant, id: u16, address: u16) -> bool {
        let Some(mut run) = self.auto.runs.get(&address).filter(|r| r.active()).cloned() else {
            return false;
        };
        if run.next.and_then(|n| n.lock) == Some(id) {
            if self.waiting_route(&run).is_none() {
                return false;
            }
            self.drop_next(now, &mut run);
        } else {
            let start = run.origin().moves.get(run.last_move.1);
            let own = start.is_some_and(|m| self.stations.is_local(self.station_of(m)));
            let waits =
                matches!(run.stage, Stage::Setting { .. }) && run.has_stood(self.auto_clock());
            if run.lock != id || !own || !waits {
                return false;
            }
            self.give_back(now, &mut run);
        }
        self.auto.runs.insert(address, run);
        true
    }

    // ------------------------------------------------------------ for the panel

    pub(super) fn stations_json(&self) -> String {
        let all = self.stations.all.iter().enumerate();
        json_list(all.map(|(i, s)| {
            let runs = self.active_runs().filter(|_| s.local);
            let trains = json_list(runs.filter_map(|r| self.train_for(i, r)));
            // whose trains it may accept by itself, and whether it does
            let from = s.neighbours.iter().map(|&n| (n, Some(n)));
            let from = json_list(from.chain(s.others.then_some((i, None))).map(|(n, from)| {
                let (name, on) = (self.stations.name(from), self.stations.accepts(i, from));
                format!("[{n},{},{on}]", text_json(name))
            }));
            format!(
                "{{\"name\":{},\"local\":{},\"from\":[{from}],\"trains\":[{trains}]}}",
                text_json(&s.name),
                s.local
            )
        }))
    }

    /// A train that has something to do with the station, for its dispatcher.
    fn train_for(&self, station: usize, run: &Run) -> Option<String> {
        let mut buttons: Vec<&str> = vec![];
        // tracks where the user may lead it now by its timetable, on the plan
        let mut ways: Vec<String> = vec![];
        let consent = run.consent.filter(|c| c.station == station);
        let place = run.place();
        let here = self.station_at(&run.trip, run.node) == Some(station);
        let (kind, text) = if here {
            let next = place.moves.iter().enumerate();
            let mut leaves = next.clone().map(|(_, m)| self.need(run, m));
            let need = leaves.find(|n| *n != Need::Nobody);
            let mut ready = next.clone().filter(|(_, m)| self.can_prepare(run, m));
            let agreed = ready.clone().any(|(i, _)| self.is_agreed(run, i));
            let can_offer = ready.any(|(_, m)| self.need(run, m) != Need::Nobody);
            let set = run.next.is_some_and(|n| n.lock.is_some());
            let free = self.can_not_get_route(run).is_none() && !place.moves.is_empty();
            let mut to = place
                .moves
                .iter()
                .filter_map(|m| self.next_station(&run.trip, m));
            let to = to.find(|t| t.0 != Some(station)).and_then(|t| t.0);
            let to = Some(self.stations.name(to)).filter(|n| !n.is_empty());
            let offered =
                run.offered.is_some() || run.consent.is_some_and(|c| c.station != station);
            if free && agreed {
                let agreed = next
                    .clone()
                    .filter(|(i, m)| self.can_prepare(run, m) && self.is_agreed(run, *i));
                for (_, m) in agreed {
                    let target = self.tracks.routes[m.route].target;
                    let name = match self.plan.sections[target].name.as_str() {
                        "" => self.section_name(target),
                        name => name.into(),
                    };
                    if !ways.contains(&name) {
                        ways.push(name);
                    }
                }
            }
            if let Some(need) = need.filter(|_| free && can_offer) {
                let accepted = match need {
                    Need::Consent(s) => run.has_consent(s),
                    _ => run.next.is_some(),
                };
                buttons.push(match offered || accepted {
                    true => "withdraw",
                    false => "offer",
                });
            }
            let track = self.section_name(place.section);
            let arrived = !matches!(
                run.stage,
                Stage::Setting { .. } | Stage::Riding { .. } | Stage::Arriving { .. }
            );
            let whereabouts = match place.standing && arrived {
                true => track,
                false => {
                    let signal = place.signal.filter(|_| !place.standing);
                    let signal = signal.map(|s| self.plan.signals[s].name.as_str());
                    tr!(
                        "coming to {}",
                        "jede k {}",
                        "kommt zu {}",
                        signal.unwrap_or(&track)
                    )
                }
            };
            let to = to.unwrap_or(pick("the line", "trať", "Strecke"));
            let then = match (&run.offered, need) {
                _ if set => pick("route set", "cesta postavená", "Fahrstraße eingestellt").into(),
                (Some(o), _) if !o.why.is_empty() => {
                    tr!(
                        "{to} can not accept it: {}",
                        "{to} ho nemůže přijmout: {}",
                        "{to} kann ihn nicht annehmen: {}",
                        o.why
                    )
                }
                (None, Some(_)) if agreed => {
                    tr!("{to} accepts it", "{to} ho přijímá", "{to} nimmt ihn an")
                }
                (_, Some(_)) if offered => match run.consent.map(|c| c.answer) {
                    Some(Answer::Refused) => tr!(
                        "{to} refuses it now",
                        "{to} ho teď odmítá",
                        "{to} lehnt ihn jetzt ab"
                    ),
                    _ => tr!(
                        "offered to {to}",
                        "nabídnutý, čeká na odpověď ({to})",
                        "angeboten ({to})"
                    ),
                },
                (_, Some(_)) => tr!("goes on to {to}", "pokračuje: {to}", "fährt weiter: {to}"),
                _ => String::new(),
            };
            let text = [whereabouts, then].into_iter().filter(|t| !t.is_empty());
            (
                if place.standing { "here" } else { "coming" },
                text.collect::<Vec<_>>().join(", "),
            )
        } else {
            let consent = consent?;
            let mut from = place.moves.iter().map(|m| self.station_of(m));
            let from = self.stations.name(from.next().flatten());
            match consent.answer {
                Answer::Offered => {
                    buttons.extend(["accept", "refuse"]);
                    let text = match from {
                        "" => pick("offered", "nabídnutý", "angeboten").into(),
                        from => tr!("offered by {from}", "nabízí {from}", "angeboten von {from}"),
                    };
                    ("offered", text)
                }
                Answer::Refused => {
                    buttons.push("accept");
                    let text = match from {
                        "" => pick("refused", "odmítnutý", "abgelehnt").into(),
                        from => tr!(
                            "refused, waits: {from}",
                            "odmítnutý, čeká: {from}",
                            "abgelehnt, wartet: {from}"
                        ),
                    };
                    ("refused", text)
                }
                Answer::Given => {
                    let mut moves = place.moves.iter();
                    if moves.any(|m| self.need(run, m) == Need::Consent(station)) {
                        buttons.push("refuse");
                    }
                    ("accepted", pick("accepted", "přijatý", "angenommen").into())
                }
            }
        };
        let buttons = json_list(buttons.iter().map(|b| format!("\"{b}\"")));
        Some(format!(
            "{{\"address\":{},\"kind\":\"{kind}\",\"text\":{},\"departs\":{},\
             \"buttons\":[{buttons}],\"ways\":[{}]}}",
            run.address,
            text_json(&text),
            self.departure_from(run, station),
            json_list(ways.iter().map(|w| text_json(w)))
        ))
    }
}

/// A train offered to an automatic station.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Offered {
    pub next_try: f64,
    /// Why it has not been accepted yet.
    pub why: String,
}

impl Run {
    fn has_consent(&self, station: usize) -> bool {
        let given = Consent {
            station,
            answer: Answer::Given,
        };
        self.consent == Some(given)
    }

    /// Its timetable without the tracks chosen by the user in a station.
    pub(super) fn timetable(&self) -> crate::plan::Train {
        let mut train = self.train.clone();
        for (stop, track) in &self.extra {
            let tracks = &mut train.stops[*stop].tracks;
            if let Some(i) = tracks.iter().rposition(|t| t.sensor == track.sensor) {
                tracks.remove(i);
            }
        }
        train
    }

    /// The user has changed times and speeds in its timetable.
    pub(super) fn set_timetable(&mut self, train: crate::plan::Train) {
        self.train = train;
        add_tracks(self);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Bench;
    use crate::plan::Plan;
    use std::collections::BTreeMap;

    /// Tracks of two stations; a line leads from one to the other on both sides.
    const FIRST: [u16; 8] = [1, 2, 9, 10, 11, 12, 25, 26];
    const SECOND: [u16; 10] = [3, 4, 5, 6, 7, 15, 16, 33, 34, 37];

    fn plan() -> Plan {
        let mut plan = Plan::test();
        for s in &mut plan.sections {
            let has = |all: &[u16]| s.sensor.is_some_and(|n| all.contains(&n));
            if has(&FIRST) {
                s.station = "Buková".into();
            } else if has(&SECOND) {
                s.station = "Lipová".into();
            }
        }
        plan
    }

    impl Bench {
        fn station(&self, name: &str) -> usize {
            let mut all = self.r.stations.all.iter();
            all.position(|s| s.name == name).unwrap()
        }

        fn operate(&mut self, name: &str, local: bool) {
            let i = self.station(name);
            self.command(&format!("station {i} {}", u8::from(local)))
                .unwrap();
        }

        /// What the dispatcher of the station sees about the train: kind and buttons.
        fn seen(&self, station: &str, address: u16) -> Option<(String, Vec<String>)> {
            let state = self.state();
            let all = state["stations"].as_array().unwrap();
            let own = all.iter().find(|s| s["name"] == station).unwrap();
            let mut trains = own["trains"].as_array().unwrap().iter();
            let t = trains.find(|t| t["address"] == address)?;
            let buttons = t["buttons"].as_array().unwrap().iter();
            let mut buttons: Vec<String> = buttons.map(|b| b.as_str().unwrap().into()).collect();
            if !t["ways"].as_array().unwrap().is_empty() {
                buttons.push("route".into());
            }
            Some((t["kind"].as_str().unwrap().into(), buttons))
        }

        fn offers(&self, station: &str, address: u16, button: &str) -> bool {
            let seen = self.seen(station, address);
            seen.is_some_and(|s| s.1.iter().any(|b| b == button))
        }

        /// The dispatcher does all that can be done for the train.
        fn serve(&mut self, station: &str, address: u16) {
            for (button, command) in [("accept", "consent"), ("offer", "offer")] {
                if self.offers(station, address, button) {
                    self.command(&format!("{command} {address} 1")).unwrap();
                }
            }
            if self.offers(station, address, "route") {
                let _ = self.command(&format!("dispatch {address}"));
            }
        }

        fn wait_for(&mut self, what: &str, mut done: impl FnMut(&mut Bench) -> bool) {
            for _ in 0..2400 {
                if done(self) {
                    return;
                }
                self.run(0.25);
                self.no_accident();
            }
            panic!("{what}: {:#?}", self.r.notices);
        }

        /// The same for a train that may stop too late, only a fault is a mistake then.
        fn wait_long(&mut self, what: &str, mut done: impl FnMut(&mut Bench) -> bool) {
            for _ in 0..4800 {
                if done(self) {
                    return;
                }
                self.run(0.25);
                assert!(!self.said("Fault"), "{what}: {:#?}", self.r.notices);
                assert!(self.s.notices.is_empty(), "{:?}", self.s.notices);
            }
            panic!("{what}: {:#?}", self.r.notices);
        }

        fn place_of(&self, address: u16) -> Option<u16> {
            self.r.sensor(self.r.auto.runs[&address].place().section)
        }

        fn stands_at(&self, address: u16, sensor: u16) -> bool {
            let run = &self.r.auto.runs[&address];
            run.stands() && run.place().standing && self.place_of(address) == Some(sensor)
        }
    }

    #[test]
    fn stations_of_signals() {
        let z = Bench::with_on(&[], plan());
        let of = |name: &str| {
            let signal = z.r.signal_station(z.signal(name));
            z.r.stations.name(signal).to_string()
        };
        // departures, and entries from both lines
        for name in ["Sig-1-C", "Sig-1-H", "Sig-3-A", "Sig-3-C"] {
            assert_eq!(of(name), "Buková", "{name}");
        }
        for name in ["Sig-2-C", "Sig-2-G", "Sig-3-F", "Sig-3-H", "Sig-3-I"] {
            let station = if name == "Sig-3-I" { "" } else { "Lipová" };
            assert_eq!(of(name), station, "{name}");
        }
        assert_eq!(of("Sig-1-K"), "");
        // the choice of the user has precedence
        let mut plan = plan();
        let (i, k) = (z.signal("Sig-3-I"), z.signal("Sig-3-F"));
        plan.signals[i].station = Some("Lipová".into());
        plan.signals[k].station = Some(String::new());
        let z = Bench::with_on(&[], plan);
        assert_eq!(z.r.signal_station(i), Some(z.station("Lipová")));
        assert_eq!(z.r.signal_station(k), None);
    }

    /// Without a local station the stations of the plan change nothing.
    #[test]
    fn automatic_stations() {
        let mut z = Bench::with_on(&[5], plan());
        z.command("train 5 1").unwrap();
        z.wait_for("the other station", |z| z.stands_at(5, 5));
        z.wait_for("home again", |z| z.stands_at(5, 10));
    }

    #[test]
    fn a_train_is_offered_and_accepted() {
        let mut z = Bench::with_on(&[5], plan());
        z.operate("Lipová", true);
        z.command("train 5 1").unwrap();
        z.wait_for("an offer", |z| z.offers("Lipová", 5, "accept"));
        assert!(z.said("offers"));
        z.command("consent 5 0").unwrap();
        // however long it takes, it stays and gets no precedence before the others
        z.run(300.0);
        assert_eq!(z.at(5), [10]);
        assert_eq!(z.seen("Lipová", 5).unwrap().0, "refused");
        assert_eq!(z.r.auto.runs[&5].waiting, None);
        z.command("consent 5 1").unwrap();
        z.wait_for("the departure", |z| z.at(5) != [10]);
        assert!(z.command("consent 5 0").is_err(), "too late");
        // it stops in front of the entry signal
        z.wait_for("the entry signal", |z| {
            z.r.auto.runs[&5].stands() && z.at(5).contains(&30)
        });
        z.run(60.0);
        assert!(z.at(5).contains(&30));
        assert!(z.offers("Lipová", 5, "route"));
        z.command("dispatch 5").unwrap();
        z.wait_for("the first track", |z| z.stands_at(5, 5));
        z.no_accident();
    }

    fn accept_from(z: &mut Bench, station: &str, from: &str, on: bool) {
        let (i, n) = (z.station(station), z.station(from));
        z.command(&format!("accept-from {i} {n} {}", u8::from(on)))
            .unwrap();
    }

    #[test]
    fn neighbours_of_stations() {
        let from = |z: &Bench, name: &str| z.state()["stations"][z.station(name)]["from"].clone();
        let z = Bench::with_on(&[5], plan());
        let (first, second) = (z.station("Buková"), z.station("Lipová"));
        // some trains stop also where no station is filled in
        let others = |i: usize| serde_json::json!([i, "", false]);
        assert_eq!(
            from(&z, "Lipová"),
            serde_json::json!([[first, "Buková", false], others(second)])
        );
        assert_eq!(
            from(&z, "Buková"),
            serde_json::json!([[second, "Lipová", false], others(first)])
        );
        // signals of the line stand already in sections that belong to the station behind them
        let mut long = plan();
        for (i, n) in long.signals.iter_mut().enumerate() {
            let mut own = z.r.tracks.routes.iter().filter(|r| r.signal == i);
            let start = own.next().map(|r| r.start);
            let start = start.filter(|&s| z.r.section_station(s).is_none());
            if let Some(start) = start.filter(|_| z.r.signal_station(i) == Some(second)) {
                n.station = Some(String::new());
                long.sections[start].station = "Buková".into();
            }
        }
        let long = Bench::with_on(&[5], long);
        assert_eq!(from(&long, "Lipová")[0][1], "Buková");
        // only one station has a name
        let mut alone = plan();
        for s in alone.sections.iter_mut().filter(|s| s.station == "Buková") {
            s.station.clear();
        }
        let z = Bench::with_on(&[5], alone);
        assert_eq!(from(&z, "Lipová"), serde_json::json!([others(0)]));
    }

    #[test]
    fn trains_accepted_automatically() {
        let mut z = Bench::with_on(&[5], plan());
        z.operate("Lipová", true);
        accept_from(&mut z, "Lipová", "Buková", true);
        z.command("train 5 1").unwrap();
        // nobody touches anything, the train only waits for its route in front of the signal
        z.wait_for("the entry signal", |z| {
            assert!(!z.offers("Lipová", 5, "accept"));
            z.r.auto.runs[&5].stands() && z.at(5).contains(&30)
        });
        assert!(z.said("is accepted automatically") && !z.said("offers"));
        z.command("dispatch 5").unwrap();
        z.wait_for("the first track", |z| z.stands_at(5, 5));
        // a change of the plan and the end of the local operation do not lose it
        let p = z.r.plan().clone();
        z.r.set_plan(p);
        z.operate("Lipová", false);
        z.wait_for("home", |z| z.stands_at(5, 10));
        z.operate("Lipová", true);
        z.wait_for("the consent", |z| z.seen("Lipová", 5).is_some());
        // the user may still refuse the train, and it is not accepted again
        z.command("consent 5 0").unwrap();
        z.run(120.0);
        assert_eq!(z.seen("Lipová", 5).unwrap().0, "refused");
        accept_from(&mut z, "Lipová", "Buková", false);
        accept_from(&mut z, "Lipová", "Buková", true);
        z.run(10.0);
        assert_eq!(
            (z.at(5), z.seen("Lipová", 5).unwrap().0),
            (vec![10], "refused".into())
        );
    }

    /// It holds only for one direction, and helps also the train that already waits.
    #[test]
    fn accepted_automatically_from_one_side_only() {
        let mut z = Bench::with_on(&[5], plan());
        z.operate("Lipová", true);
        let own = z.station("Lipová");
        z.command(&format!("accept-from {own} {own} 1")).unwrap();
        z.command("train 5 1").unwrap();
        z.wait_for("an offer", |z| z.offers("Lipová", 5, "accept"));
        z.run(60.0);
        assert_eq!(z.at(5), [10]);
        accept_from(&mut z, "Lipová", "Buková", true);
        assert_eq!(z.seen("Lipová", 5).unwrap().0, "accepted");
        z.wait_for("the departure", |z| z.at(5) != [10]);
        assert!(z.command("accept-from 0 9 1").is_err());
    }

    /// The dispatcher sees when the train is to leave their station, not the one before.
    #[test]
    fn departures_by_the_clock() {
        let mut plan = plan();
        let train = plan.trains.iter_mut().find(|t| t.address == 5).unwrap();
        train.every = 60;
        train.stops[0].departs = Some(365);
        train.stops[1].departs = Some(380);
        let mut z = Bench::with_on(&[5], plan);
        z.operate("Buková", true);
        z.operate("Lipová", true);
        z.command("clock 6 0").unwrap();
        z.command("train 5 1").unwrap();
        let departs = |z: &Bench, station: &str| {
            let state = z.state();
            let mut all = state["stations"].as_array().unwrap().iter();
            let own = all.find(|s| s["name"] == station).unwrap();
            let train = own["trains"].as_array().unwrap().first()?;
            let d = &train["departs"];
            assert_eq!(d["about"], false);
            Some((d["time"].as_u64().unwrap(), d["delay"].as_u64().unwrap()))
        };
        z.run(2.0);
        assert_eq!(departs(&z, "Buková"), Some((365, 0)));
        assert_eq!(
            departs(&z, "Lipová"),
            None,
            "it has nothing to do with it yet"
        );
        z.wait_for("a button", |z| z.offers("Buková", 5, "offer"));
        z.command("offer 5 1").unwrap();
        z.wait_for("an offer", |z| z.offers("Lipová", 5, "accept"));
        // it still stands in the first station and is late, because nobody has answered
        z.run(60.0);
        let late = departs(&z, "Buková").unwrap();
        assert!(late.0 == 365 && late.1 > 0, "{late:?}");
        assert_eq!(departs(&z, "Lipová").unwrap().0, 380);
        z.command("consent 5 1").unwrap();
        z.wait_for("the acceptance", |z| z.offers("Buková", 5, "route"));
        z.command("dispatch 5").unwrap();
        z.wait_for("the entry", |z| z.offers("Lipová", 5, "route"));
        assert_eq!(departs(&z, "Lipová").unwrap().0, 380);
        z.command("dispatch 5").unwrap();
        z.wait_for("the first track", |z| z.stands_at(5, 5));
        assert_eq!(departs(&z, "Lipová").unwrap().0, 380);
        assert_eq!(departs(&z, "Buková"), None);
        z.no_accident();
    }

    /// Everything for the departure is ready before the train stops. It stops anyway.
    fn departure_in_advance(time: Option<f64>) {
        let mut changed = plan();
        let train = changed.trains.iter_mut().find(|t| t.address == 11).unwrap();
        for stop in &mut train.stops {
            stop.wait = 40.0;
        }
        let mut z = Bench::with_on(&[11], changed);
        z.operate("Lipová", true);
        z.command("train 11 1").unwrap();
        // only the train, the simulator makes the tracks as long as its times say
        let run = z.r.auto.runs.get_mut(&11).unwrap();
        let all = run.train.stops.iter_mut().flat_map(|s| &mut s.tracks);
        for t in all.filter(|t| SECOND.contains(&t.sensor)) {
            t.time = time.unwrap_or(t.time);
        }
        let ready = |z: &mut Bench, button: &str| {
            z.r.auto.runs[&11].place().standing && z.offers("Lipová", 11, button)
        };
        let mut over = false;
        for round in 0..3 {
            let mut rides = false;
            z.wait_long("a button before it stops", |z| {
                z.serve("Lipová", 11);
                let run = &z.r.auto.runs[&11];
                rides = !run.stands();
                run.place().standing && run.next.is_some_and(|n| n.lock.is_some())
            });
            assert!(rides, "round {round}");
            assert!(!ready(&mut z, "offer") && !ready(&mut z, "route"));
            let node = z.r.auto.runs[&11].node;
            z.wait_long("the stop", |z| z.r.auto.runs[&11].stands());
            z.run(6.0);
            let run = &z.r.auto.runs[&11];
            assert_eq!(run.node, node);
            let sections = &run.place().moves[run.next.unwrap().index].sections;
            over |= sections.iter().any(|&s| z.r.occupied(s));
            z.run(24.0);
            assert!(
                z.r.auto.runs[&11].stands(),
                "it waits as its timetable says"
            );
            z.wait_long("the departure", |z| !z.r.auto.runs[&11].stands());
            z.wait_long("the other station", |z| {
                let run = &z.r.auto.runs[&11];
                run.stands() && run.place().standing && run.node != node
            });
        }
        assert_eq!(over, time.is_some(), "it rolled behind the signal");
        assert_eq!(z.said("Shorten its stopping time"), over);
    }

    #[test]
    fn departure_before_it_stops() {
        departure_in_advance(None);
    }

    /// It rolls behind the signal, where its route already leads.
    #[test]
    fn departure_before_it_stops_too_late() {
        departure_in_advance(Some(16.0));
    }

    /// A train that turns has to free the switches behind it first.
    #[test]
    fn no_departure_in_advance_for_a_turning_train() {
        let mut z = Bench::with_on(&[1], plan());
        z.operate("Lipová", true);
        z.command("train 1 1").unwrap();
        for _ in 0..5 {
            z.wait_for("a ride to a track", |z| {
                z.serve("Lipová", 1);
                let run = &z.r.auto.runs[&1];
                run.place().standing && !run.stands()
            });
            let place = z.r.auto.runs[&1].place().clone();
            let turns = place.moves.iter().all(|m| m.forward != place.forward);
            if !turns || z.place_of(1) != Some(6) {
                z.wait_for("the stop", |z| z.r.auto.runs[&1].stands());
                continue;
            }
            for command in ["offer 1 1", "dispatch 1"] {
                let e = z.command(command).unwrap_err();
                assert!(e.contains("has not stopped yet"), "{e}");
            }
            assert_eq!(z.seen("Lipová", 1).unwrap().1, [""; 0]);
            return z.wait_for("the stop", |z| z.offers("Lipová", 1, "offer"));
        }
        panic!("it has not turned there");
    }

    /// The user leads it to a track that its timetable does not have, before it has to stop.
    #[test]
    fn another_track_in_advance() {
        let mut changed = plan();
        let train = changed.trains.iter_mut().find(|t| t.address == 5).unwrap();
        train.stops[1].tracks.retain(|t| t.sensor == 5);
        let timetable = train.clone();
        let mut z = Bench::with_on(&[5], changed);
        z.operate("Lipová", true);
        z.command("train 5 1").unwrap();
        z.wait_for("an offer", |z| z.offers("Lipová", 5, "accept"));
        z.command("consent 5 1").unwrap();
        z.wait_for("the line", |z| z.at(5).contains(&32));
        z.route("Sig-3-E", 6, "").unwrap();
        assert!(z.route("Sig-3-E", 5, "").is_err(), "it already has a route");
        let mut slowest = u8::MAX;
        z.wait_for("track 3", |z| {
            if !z.at(5).contains(&6) {
                slowest = slowest.min(z.speed(5));
            }
            z.stands_at(5, 6)
        });
        assert!(slowest > 0, "it did not stop on the way");
        assert_eq!(z.at(5), [6]);
        // a change of the timetable does not lose it
        let mut p = z.r.plan().clone();
        p.trains
            .iter_mut()
            .find(|t| t.address == 5)
            .unwrap()
            .give_way = 1;
        z.r.can_change_plan(&p).unwrap();
        z.r.set_plan(p);
        assert_eq!(z.r.auto.runs[&5].train.stops[1].tracks.len(), 2);
        // back home, and the timetable is as before
        z.wait_for("a button", |z| z.offers("Lipová", 5, "offer"));
        assert!(z.command("dispatch 5").is_err(), "not accepted yet");
        z.command("offer 5 1").unwrap();
        z.wait_for("the acceptance", |z| z.offers("Lipová", 5, "route"));
        z.command("dispatch 5").unwrap();
        z.wait_for("home", |z| z.stands_at(5, 10));
        let tracks = |t: &crate::plan::Train| t.stops[1].tracks.len();
        assert_eq!(tracks(&z.r.auto.runs[&5].train), tracks(&timetable));
    }

    /// A route set before anybody comes is used by the first train.
    #[test]
    fn route_set_before_the_train_comes() {
        let mut z = Bench::with_on(&[5], plan());
        z.operate("Lipová", true);
        z.route("Sig-3-E", 4, "").unwrap();
        z.command("train 5 1").unwrap();
        z.wait_for("an offer", |z| z.offers("Lipová", 5, "accept"));
        z.command("consent 5 1").unwrap();
        z.wait_for("track 2", |z| z.stands_at(5, 4));
        assert_eq!(z.at(5), [4]);
    }

    #[test]
    fn cancelling_of_a_route_for_a_train() {
        let mut z = Bench::with_on(&[5], plan());
        z.operate("Lipová", true);
        z.command("train 5 1").unwrap();
        z.wait_for("an offer", |z| z.offers("Lipová", 5, "accept"));
        z.command("consent 5 1").unwrap();
        z.wait_for("the line", |z| z.at(5).contains(&32));
        z.command("dispatch 5").unwrap();
        z.wait_for("the signal", |z| z.clear("Sig-3-E"));
        z.cancel_from("Sig-3-E");
        assert!(!z.clear("Sig-3-E"));
        // the train notices it and stops in front of the signal
        z.wait_for("the entry signal", |z| {
            z.r.auto.runs[&5].stands() && z.at(5).contains(&30)
        });
        z.run(20.0);
        assert!(!z.at(5).contains(&16), "it stands in front of the signal");
        z.route("Sig-3-E", 5, "").unwrap();
        z.wait_for("track 1", |z| z.stands_at(5, 5));
        // from a track, before the train leaves
        z.command("offer 5 1").unwrap();
        z.wait_for("the acceptance", |z| z.offers("Lipová", 5, "route"));
        z.command("dispatch 5").unwrap();
        z.cancel_from("Sig-2-H");
        z.run(30.0);
        assert_eq!(z.at(5), [5]);
        assert!(z.r.locks.is_empty());
        assert_eq!(z.r.auto.owners.len(), 1);
        z.command("offer 5 1").unwrap();
        z.wait_for("another acceptance", |z| z.offers("Lipová", 5, "route"));
        z.command("dispatch 5").unwrap();
        z.wait_for("home", |z| z.stands_at(5, 10));
        // once it rides, it is too late
        z.wait_for("an offer", |z| z.offers("Lipová", 5, "accept"));
        z.command("consent 5 1").unwrap();
        z.wait_for("a ride", |z| !z.at(5).contains(&10));
        let lock = z.r.auto.runs[&5].lock;
        assert!(z.command(&format!("cancel {lock}")).is_err());
    }

    /// Whatever was arranged with a station ends when the automatic operation gets it back.
    #[test]
    fn given_back_to_the_automatic_operation() {
        let mut z = Bench::with_on(&[5], plan());
        z.command("train 5 1").unwrap();
        z.wait_for("the line", |z| z.at(5).contains(&32));
        // too late to refuse it
        z.operate("Lipová", true);
        assert_eq!(z.seen("Lipová", 5).unwrap().0, "coming");
        z.wait_for("the entry signal", |z| {
            z.r.auto.runs[&5].stands() && z.at(5).contains(&30)
        });
        z.operate("Lipová", false);
        z.wait_for("a track", |z| z.stands_at(5, 5));
        z.operate("Lipová", true);
        z.command("offer 5 1").unwrap();
        z.wait_for("the acceptance", |z| z.r.auto.runs[&5].next.is_some());
        assert_eq!(
            z.r.promised_to(z.r.plan.section_with(34).unwrap(), None),
            Some(5)
        );
        z.operate("Lipová", false);
        assert_eq!(z.r.auto.runs[&5].next, None);
        z.wait_for("home", |z| z.stands_at(5, 10));
        // not offered to a station that nobody operates
        z.operate("Buková", true);
        z.operate("Buková", false);
        z.wait_for("the second round", |z| z.stands_at(5, 5));
    }

    /// Both stations have a dispatcher, so one offers and the other one answers.
    #[test]
    fn two_local_stations() {
        let mut z = Bench::with_on(&[5], plan());
        z.operate("Buková", true);
        z.operate("Lipová", true);
        z.command("train 5 1").unwrap();
        z.wait_for("a button", |z| z.offers("Buková", 5, "offer"));
        z.run(60.0);
        assert_eq!(z.seen("Lipová", 5), None);
        assert!(z.route("Sig-1-B", 30, "").is_err(), "without the consent");
        z.command("offer 5 1").unwrap();
        assert!(z.offers("Lipová", 5, "accept") && z.offers("Buková", 5, "withdraw"));
        z.command("offer 5 0").unwrap();
        assert_eq!(z.seen("Lipová", 5), None);
        z.command("offer 5 1").unwrap();
        z.command("consent 5 1").unwrap();
        z.route("Sig-1-B", 30, "").unwrap();
        z.wait_for("the departure", |z| !z.at(5).contains(&10));
        z.route("Sig-3-E", 5, "").unwrap();
        z.wait_for("a track", |z| z.stands_at(5, 5));
        z.no_accident();
    }

    /// Nothing stays locked after a train with a route in advance is taken over by hand.
    #[test]
    fn taken_over_with_a_route_in_advance() {
        let mut z = Bench::with_on(&[5], plan());
        z.operate("Lipová", true);
        z.command("train 5 1").unwrap();
        z.wait_for("an offer", |z| z.offers("Lipová", 5, "accept"));
        z.command("consent 5 1").unwrap();
        z.wait_for("the line", |z| z.at(5).contains(&32));
        z.command("dispatch 5").unwrap();
        z.run(3.0);
        assert!(z.clear("Sig-3-E"));
        z.command("train-take 5").unwrap();
        z.run(5.0);
        assert!(!z.clear("Sig-3-E"));
        assert_eq!(z.seen("Lipová", 5), None);
        z.command("train-clear 5 1").unwrap();
        z.run(5.0);
        assert!(z.r.locks.is_empty() && z.r.auto.owners.is_empty());
    }

    /// A track from which the train would get on only through another station is refused.
    #[test]
    fn no_detour_through_another_station() {
        let mut z = Bench::with_on(&[18], plan());
        z.operate("Lipová", true);
        z.command("train 18 1").unwrap();
        // on the line from Dubová home
        z.wait_for("the way back", |z| {
            let place = z.r.auto.runs[&18].place();
            let (there, stands) = (place.section == 39 && place.stop == 4, place.standing);
            let _ = z.r.command(z.t, "consent 18 1");
            if stands {
                let _ = z.r.command(z.t, "offer 18 1");
                let _ = z.r.command(z.t, "dispatch 18");
            }
            there
        });
        let why = z.route("Sig-2-N", 6, "").unwrap_err();
        assert!(why.contains("could not go on from Lipová 3"), "{why}");
    }

    /// Trains with timetables and a dispatcher who does everything after a while. Stations
    /// are taken over and given back in the middle of the traffic.
    fn traffic(seed: u64, trains: &[u16], minutes: u32, all: &[&str]) {
        let mut z = Bench::with_on(trains, plan());
        let mut random = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut below = move |n: u64| {
            random ^= random << 13;
            random ^= random >> 7;
            random ^= random << 17;
            random % n
        };
        for name in all {
            z.operate(name, true);
        }
        for a in trains {
            z.command(&format!("train {a} 1")).unwrap();
        }
        let mut arrivals: BTreeMap<u16, u32> = BTreeMap::new();
        let mut last: BTreeMap<u16, usize> = BTreeMap::new();
        for step in 0..minutes * 30 {
            z.run(2.0);
            z.no_accident();
            for &a in trains {
                let run = &z.r.auto.runs[&a];
                if run.stands()
                    && run.place().standing
                    && last.insert(a, run.node) != Some(run.node)
                {
                    *arrivals.entry(a).or_default() += 1;
                }
            }
            if step % 150 == 149 && all.len() > 1 {
                let from = below(2) as usize;
                accept_from(&mut z, all[from], all[1 - from], below(2) == 0);
            }
            if step % 200 == 199 && all.len() > 1 {
                let name = all[below(all.len() as u64) as usize];
                let local = z.r.stations.all[z.station(name)].local;
                z.operate(name, !local);
            }
            let mut wanted = vec![];
            for i in (0..z.r.stations.all.len()).filter(|&i| z.r.stations.all[i].local) {
                for run in z.r.active_runs() {
                    let Some(json) = z.r.train_for(i, run) else {
                        continue;
                    };
                    let has = |b: &str| match b {
                        "route" => !json.contains("\"ways\":[]"),
                        _ => json.contains(&format!("\"{b}\"")),
                    };
                    let a = run.address;
                    // any track where a route leads, also one that is not in the timetable
                    let own = z.r.tracks.routes.iter();
                    let ways: Vec<_> = own
                        .filter(|r| r.start == run.place().section && !r.shunting && !r.early)
                        .map(|r| (r.signal, r.target))
                        .collect();
                    let set = run.next.and_then(|n| n.lock);
                    let command = match below(8) {
                        _ if set.is_some() && below(40) == 0 => {
                            format!("cancel {}", set.unwrap())
                        }
                        2..=4 if has("route") && !ways.is_empty() => {
                            let (signal, to) = ways[below(ways.len() as u64) as usize];
                            format!("route {signal} {to}")
                        }
                        0 if has("refuse") => format!("consent {a} 0"),
                        1 if has("withdraw") => format!("offer {a} 0"),
                        2.. if has("accept") => format!("consent {a} 1"),
                        2.. if has("route") => format!("dispatch {a}"),
                        2.. if has("offer") => format!("offer {a} 1"),
                        _ => continue,
                    };
                    wanted.push(command);
                }
            }
            for command in wanted {
                // it may not be possible yet
                let _ = z.r.command(z.t, &command);
            }
        }
        for a in trains {
            let count = arrivals.get(a).copied().unwrap_or(0);
            assert!(
                count >= minutes / 15,
                "train {a}, seed {seed}: {arrivals:?} {:#?}",
                z.r.notices
            );
        }
    }

    #[test]
    fn traffic_with_a_local_station() {
        traffic(1, &[2, 5, 10, 11], 60, &["Lipová"]);
    }

    #[test]
    fn traffic_with_stations_changing_hands() {
        traffic(2, &[2, 5, 6, 16], 60, &["Lipová", "Buková"]);
    }

    /// Many hours of it.
    #[test]
    #[ignore = "takes long"]
    fn long_traffic_with_local_stations() {
        std::thread::scope(|s| {
            for seed in 0..12 {
                s.spawn(move || {
                    let trains: &[u16] = match seed % 3 {
                        0 => &[1, 2, 5, 11, 13, 14],
                        1 => &[3, 7, 10, 12, 16, 17],
                        _ => &[5, 6, 9, 11, 15, 16, 18],
                    };
                    traffic(seed, trains, 240, &["Lipová", "Buková"]);
                });
            }
        });
    }
}
