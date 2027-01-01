//! Signals of an automatic block on the line. As on the real railway they clear by themselves
//! when the next section is free, also without a train. This is only what they show: trains of
//! the automatic operation still go only by routes that are set and locked.
//!
//! With such signals for both directions a line is open only for one of them, by the consent of
//! the station at its other end. It turns by itself with a route, when the whole line is free.
//! A line without such signals has the same consent when the user turns it on at its arrow.

use super::*;
use crate::routes::{Piece, Route};

/// A line that is open only for one direction at a time.
pub(super) struct Line {
    /// Signals of an automatic block of each direction, in the order of the ride.
    signals: [Vec<usize>; 2],
    /// Its track in the first direction.
    pieces: Vec<Piece>,
    /// All sections in front of and behind these signals.
    sections: BTreeSet<usize>,
    /// Which of the two directions has the consent.
    open: usize,
}

impl Line {
    /// Another drawing of the same line. In the section that both have, the directions are those
    /// in which the tracks are drawn.
    fn join(&mut self, pieces: Vec<Piece>) {
        let way = |p: &Piece| [p.to[0] - p.from[0], p.to[1] - p.from[1]];
        let common = pieces.iter().find_map(|p| {
            let own = self.pieces.iter().find(|o| o.section == p.section)?;
            let (a, b) = (way(own), way(p));
            Some(a[0] * b[0] + a[1] * b[1])
        });
        let turned = common.is_some_and(|c| c < 0.0);
        for p in pieces {
            let p = if turned { p.turned() } else { p };
            self.sections.insert(p.section);
            if !self.pieces.contains(&p) && !self.pieces.contains(&p.turned()) {
                self.pieces.push(p);
            }
        }
    }

    /// In which of its directions the route leads over the line, without the section where the
    /// train already stands.
    fn side(&self, r: &Route) -> Option<usize> {
        let own = |i: &usize| *i == r.signal || Some(*i) == r.end_signal;
        if !self.signals[0].is_empty() {
            return self.signals.iter().position(|all| all.iter().any(own));
        }
        let parts = r.parts.iter().skip(r.approach.into());
        let mut over = parts.flat_map(|p| {
            let pieces = self.pieces.iter().filter(|x| x.section == p.section);
            pieces.filter_map(|x| p.direction_on(x))
        });
        over.next().map(|forward| usize::from(!forward))
    }
}

impl Controller {
    /// Finds lines where signals of an automatic block stand against each other.
    pub(super) fn find_lines(&mut self) {
        let mut chains: Vec<Vec<usize>> = vec![];
        let ways: BTreeMap<usize, &Route> = (0..self.plan.signals.len())
            .filter_map(|i| Some((i, self.block(i)?)))
            .collect();
        let follows = |i: usize| ways.values().any(|w| w.end_signal == Some(i));
        for &first in ways.keys().filter(|&&i| !follows(i)) {
            let mut chain = vec![];
            let mut next = Some(first);
            while let Some(i) = next.filter(|i| ways.contains_key(i) && !chain.contains(i)) {
                chain.push(i);
                next = ways[&i].end_signal;
            }
            chains.push(chain);
        }
        let sections = |chain: &Vec<usize>| -> BTreeSet<usize> {
            let all = chain.iter().map(|i| ways[i]);
            all.flat_map(|w| w.parts.iter().map(|p| p.section).chain([w.start]))
                .collect()
        };
        let mut lines = vec![];
        for (k, a) in chains.iter().enumerate() {
            for b in &chains[k + 1..] {
                let (one, other) = (sections(a), sections(b));
                if !one.is_disjoint(&other) {
                    let signals = [a.clone(), b.clone()];
                    let parts = a.iter().flat_map(|i| &ways[i].parts);
                    let pieces = parts.flat_map(|p| {
                        let all = p.lines.iter().flat_map(|l| l.windows(2));
                        all.map(|w| Piece {
                            section: p.section,
                            from: w[0],
                            to: w[1],
                        })
                    });
                    lines.push(Line {
                        open: 0,
                        pieces: pieces.collect(),
                        sections: &one | &other,
                        signals,
                    });
                }
            }
        }
        for a in self.plan.arrows.iter().filter(|a| a.consent) {
            let pieces = self.tracks.line_at(&self.plan, [a.x, a.y]);
            let sections: BTreeSet<usize> = pieces.iter().map(|p| p.section).collect();
            if sections.is_empty() {
                continue;
            }
            // one line may have an arrow at each end, or may be drawn in two places
            let Some(l) = lines
                .iter_mut()
                .find(|l| !l.sections.is_disjoint(&sections))
            else {
                lines.push(Line {
                    open: 0,
                    signals: [vec![], vec![]],
                    pieces,
                    sections,
                });
                continue;
            };
            let by_signals = !l.signals[0].is_empty();
            if by_signals || pieces.iter().all(|p| l.pieces.contains(p)) {
                continue;
            }
            l.join(pieces);
        }
        for l in &mut lines {
            let same = |b: &&Line| b.signals == l.signals && b.pieces == l.pieces;
            l.open = self.lines.iter().find(same).map_or(0, |b| b.open);
        }
        self.lines = lines;
    }

    /// The line on which the route leads, and in which direction.
    fn on_line(&self, r: &Route) -> Option<(usize, usize)> {
        let mut all = self.lines.iter().enumerate();
        all.find_map(|(k, l)| Some((k, l.side(r)?)))
    }

    /// Is something on the line except the train that wants to turn it? `known` = trains of the
    /// automatic operation do not count, it has an order of its own in which they never meet.
    fn line_busy(
        &self,
        now: Instant,
        line: usize,
        start: Option<usize>,
        train: Option<u16>,
        known: bool,
    ) -> bool {
        let own = |t: Option<u16>| t.is_some() && (known || t == train);
        let busy = |&s: &usize| {
            let owner = self.owned_by_other(s, None);
            if self.locks_over(s).any(|t| !own(t)) || owner.is_some() && !own(owner) {
                return true;
            }
            let occupied = |n| self.not_free(now, n).is_some();
            // an occupied section that belongs to nobody is a train driven by hand
            owner.is_none()
                && self.locks_over(s).next().is_none()
                && self.sensor(s).is_some_and(occupied)
        };
        let all = self.lines[line].sections.iter();
        all.filter(|&&s| Some(s) != start).any(busy)
    }

    /// Why the route can not be set: the line is open for the other direction and not free.
    pub(super) fn without_consent(
        &self,
        now: Instant,
        r: &Route,
        train: Option<u16>,
    ) -> Option<String> {
        let Some((line, side)) = self.on_line(r) else {
            return r.needs_consent.then(|| {
                tr!(
                    "its condition is a consent of the line, but it does not lead to any line that has one",
                    "má podmínku souhlasu, ale nevede na žádnou trať se souhlasem",
                    "ihre Bedingung ist eine Erlaubnis, aber sie führt auf keine Strecke mit Erlaubnis"
                )
            });
        };
        if r.needs_consent && self.lines[line].open != side {
            return Some(tr!(
                "the line is open for the other direction, turn it by a click on its arrow first",
                "trať má souhlas pro opačný směr, nejdřív ji otočte kliknutím na její šipku",
                "die Strecke hat die Erlaubnis für die Gegenrichtung, wechseln Sie sie zuerst mit einem Klick auf ihren Pfeil"
            ));
        }
        let closed = self.lines[line].open != side
            && self.line_busy(now, line, Some(r.start), train, train.is_some());
        closed.then(line_closed)
    }

    /// A route that is being set gets the consent for its direction.
    pub(super) fn turn_line(&mut self, now: Instant, r: &Route, train: Option<u16>) {
        if let Some((line, side)) = self.on_line(r) {
            if !self.line_busy(now, line, Some(r.start), train, false) {
                self.lines[line].open = side;
            }
        }
    }

    /// Does the signal stand on a line that is open for the other direction?
    fn closed_side(&self, signal: usize) -> Option<(usize, usize)> {
        self.lines.iter().enumerate().find_map(|(k, l)| {
            let side = l.signals.iter().position(|all| all.contains(&signal))?;
            (l.open != side).then_some((k, side))
        })
    }

    /// The way on from a signal of an automatic block. None = an ordinary signal, also when
    /// a switch or a section without a sensor follows: nobody would guard them without a route.
    fn block(&self, signal: usize) -> Option<&Route> {
        let n = &self.plan.signals[signal];
        if !n.automatic || n.shunting {
            return None;
        }
        let own = |r: &&Route| r.signal == signal && !r.shunting && !r.from_afar;
        let mut ways = self.tracks.routes.iter().filter(own);
        let way = ways.next().filter(|_| ways.next().is_none())?;
        let mut parts = way.parts.iter();
        let simple = parts.all(|p| p.switches.is_empty() && self.sensor(p.section).is_some());
        let alone = way.flank.is_empty() && way.occupied.is_empty();
        (simple && alone).then_some(way)
    }

    pub(super) fn works_by_itself(&self, signal: usize) -> bool {
        self.block(signal).is_some() && !self.held_blocks.contains(&signal)
    }

    /// May the signal clear without a route? Not when Hradlo holds a train in front of it.
    fn block_free(&self, now: Instant, way: &Route) -> bool {
        let wall = self.wall_at(now);
        let free = |&s: &usize| {
            let flickers = |n: &u16| {
                let sensor = self.state.sensors.get(n);
                sensor.is_some_and(|x| x.flickers(wall))
            };
            let mut sensor = self.sensor(s).into_iter();
            sensor.all(|n| self.not_free(now, n).is_none() && !flickers(&n))
                && self.owned_by_other(s, None).is_none()
                && !self.taken_by_route(s)
        };
        let mut parts = way.parts.iter();
        self.closed_side(way.signal).is_none()
            && self.owned_by_other(way.start, None).is_none()
            && parts.all(|p| free(&p.section) && p.crossings.iter().all(free))
    }

    /// Shows what the sections say. A set route has its own rules, see `interlocking.rs`.
    pub(super) fn update_blocks(&mut self, now: Instant) {
        if !self.in_control() || !self.state.connected || !self.detection_valid(now) {
            return;
        }
        for i in 0..self.plan.signals.len() {
            // after connecting it gets the command for stop first, as all the others
            let Some(&asked) = self.asked_aspects.get(&i) else {
                continue;
            };
            let Some(way) = self.block(i).filter(|_| !self.has_route_from(i)) else {
                continue;
            };
            let clear = !self.held_blocks.contains(&i) && self.block_free(now, way);
            let aspect = match clear {
                true => self.route_aspect(way),
                false => Aspect::Stop,
            };
            let aspect = self.plan.signals[i].closest(self.plan.signal_system, aspect);
            if aspect == asked {
                continue;
            }
            // our command is still on its way, or another throttle has put it to stop
            let stopped = self.aspects.get(&i).is_none_or(|&a| a == Aspect::Stop);
            if clear && (asked != Aspect::Stop && stopped || self.commands_wait(now)) {
                continue;
            }
            self.change_signal(now, i, aspect);
        }
    }

    /// Such a signal is not set by hand: it can be put to stop and given back to the block.
    /// Returns false for the others, and when a route is set from it.
    pub(super) fn block_by_hand(
        &mut self,
        now: Instant,
        signal: usize,
        wanted: Option<Aspect>,
    ) -> Result<bool, String> {
        let Some(way) = self.block(signal) else {
            return Ok(false);
        };
        let free = self.block_free(now, way);
        if wanted == Some(Aspect::Stop) {
            self.held_blocks.insert(signal);
            return Ok(false);
        }
        if self.has_route_from(signal) {
            self.held_blocks.remove(&signal);
            return Ok(false);
        }
        let name = &self.plan.signals[signal].name;
        if wanted.is_some() {
            return Err(tr!(
                "signal {name} belongs to an automatic block, it shows only what the sections say",
                "návěstidlo {name} patří k autobloku, ukazuje jen to, co hlásí úseky",
                "Signal {name} gehört zum Selbstblock, es zeigt nur, was die Abschnitte melden"
            ));
        }
        if let Some((line, side)) = self.closed_side(signal) {
            if !self.held_blocks.contains(&signal) {
                if self.line_busy(now, line, None, None, false) {
                    return Err(line_closed());
                }
                self.lines[line].open = side;
            }
            self.held_blocks.remove(&signal);
            return Ok(true);
        }
        let held = self.held_blocks.remove(&signal);
        if !free && !held {
            let name = &self.plan.signals[signal].name;
            return Err(tr!(
                "signal {name} clears by itself when the next section is free",
                "návěstidlo {name} povolí jízdu samo, až bude další úsek volný",
                "Signal {name} zeigt von selbst Fahrt, sobald der nächste Abschnitt frei ist"
            ));
        }
        Ok(true)
    }

    /// Nobody watches the sections any more, so none of them may stay clear.
    pub(super) fn close_blocks(&mut self, now: Instant) {
        for i in 0..self.plan.signals.len() {
            if self.block(i).is_some() {
                self.held_blocks.insert(i);
                if self.asked_aspects.get(&i) != Some(&Aspect::Stop) {
                    self.show_signal(now, i, Aspect::Stop);
                }
            }
        }
    }

    /// The line at the arrow and its piece there.
    fn line_of_arrow(&self, arrow: usize) -> Option<(usize, &Piece)> {
        let a = self.plan.arrows.get(arrow)?;
        let all = self.lines.iter().enumerate();
        let all = all.flat_map(|(k, l)| l.pieces.iter().map(move |p| (k, p)));
        let near = all.map(|(k, p)| (p.distance([a.x, a.y]), k, p));
        let near = near.filter(|x| x.0 < 12.0);
        let (_, k, p) = near.min_by(|a, b| a.0.total_cmp(&b.0))?;
        Some((k, p))
    }

    /// The user turns the line at the arrow to the other direction.
    pub(super) fn turn_by_hand(
        &mut self,
        now: Instant,
        arrow: usize,
        force: bool,
    ) -> Result<(), String> {
        let Some((line, _)) = self.line_of_arrow(arrow) else {
            return Err(tr!(
                "the line has no consent, turn it on at its arrow in the editor",
                "trať nemá souhlas, zapněte ho u její šipky v editoru",
                "die Strecke hat keine Erlaubnis, schalten Sie sie am Pfeil im Editor ein"
            ));
        };
        let sections = &self.lines[line].sections;
        let taken = |&s: &usize| {
            self.locks_over(s).next().is_some() || self.owned_by_other(s, None).is_some()
        };
        if sections.iter().any(taken) {
            return Err(pick(
                "a train route leads over the line, or a train of the automatic operation is there",
                "po trati vede jízdní cesta, nebo je na ní vlak automatického provozu",
                "über die Strecke führt eine Fahrstraße, oder ein Zug des Automatikbetriebs ist dort",
            )
            .into());
        }
        if !force && self.line_busy(now, line, None, None, false) {
            return Err(tr!(
                "CONFIRM: the line is not free. Trains could meet on it after the direction is changed",
                "CONFIRM: trať není volná. Po otočení směru by se na ní mohly potkat vlaky",
                "CONFIRM: Die Strecke ist nicht frei. Nach dem Richtungswechsel könnten sich dort Züge begegnen"
            ));
        }
        let l = &mut self.lines[line];
        l.open = 1 - l.open;
        Ok(())
    }

    /// For each arrow at a line with a consent the direction for which it is open, whether a route
    /// or a train is there, and the train of the automatic operation with its departure.
    pub(super) fn arrows_json(&self) -> String {
        json_list((0..self.plan.arrows.len()).filter_map(|i| {
            let (k, p) = self.line_of_arrow(i)?;
            let l = &self.lines[k];
            let used = |&s: &usize| self.occupied(s) || self.locks_over(s).next().is_some();
            let (a, b) = match l.open {
                0 => (p.from, p.to),
                _ => (p.to, p.from),
            };
            let (x, y) = (b[0] - a[0], b[1] - a[1]);
            let mut trains = l.sections.iter().flat_map(|&s| self.locks_over(s));
            let train = trains.find_map(|t| t).map_or("null".into(), |t| {
                let or_null = |m: Option<u32>| m.map_or("null".into(), |m| m.to_string());
                let times = self.departure(t);
                let real = or_null(times.and_then(|d| d.1));
                format!("[{t},{},{real}]", or_null(times.map(|d| d.0)))
            });
            let used = l.sections.iter().any(used);
            Some(format!("\"{i}\":[{x},{y},{used},{train}]"))
        }))
    }

    /// For each line the signals of the direction for which it is open.
    pub(super) fn lines_json(&self) -> String {
        let open = self.lines.iter().map(|l| &l.signals[l.open]);
        json_list(open.map(|all| format!("{all:?}")))
    }

    /// Signals that work by themselves: "works", "held" at stop by hand, or "closed" by the
    /// consent for the other direction.
    pub(super) fn blocks_json(&self) -> String {
        let all = (0..self.plan.signals.len()).filter(|&i| self.block(i).is_some());
        json_list(all.map(|i| {
            let how = match self.held_blocks.contains(&i) {
                true => "held",
                false if self.closed_side(i).is_some() => "closed",
                false => "works",
            };
            format!("\"{i}\":\"{how}\"")
        }))
    }
}

fn line_closed() -> String {
    pick(
        "the line is open for the other direction, it turns when all of it is free",
        "trať má souhlas pro opačný směr, otočí se, až bude celá volná",
        "die Strecke hat die Erlaubnis für die Gegenrichtung, sie wechselt, sobald alles frei ist",
    )
    .into()
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::controller::tests::{emptied, Bench};
    use crate::plan::Arrow;
    use crate::route_table::{Condition, Decision, RouteKey};
    use crate::signals::Command;

    const LINES: [u16; 5] = [29, 31, 32, 24, 28];

    /// Signals at the ends of sections on the line, all of them of an automatic block.
    fn plan() -> Plan {
        let mut plan = Plan::signals_on_the_line();
        for n in &mut plan.signals {
            n.automatic = n.name.starts_with("Line ");
        }
        plan
    }

    fn bench() -> Bench {
        let mut z = emptied(Bench::on(plan(), None));
        z.settle();
        z.run(1.0);
        z
    }

    #[test]
    fn clears_by_itself() {
        let mut z = bench();
        for n in LINES {
            assert_ne!(z.aspect(&format!("Line {n}")), "stop", "{n}");
        }
        // it always warns about the next signal, also about an entry signal with a distant one
        let entry = z.r.block(z.signal("Line 31")).unwrap().end_signal.unwrap();
        assert!(z.r.plan.signals[entry].distant);
        assert_eq!(z.r.aspects[&entry], Aspect::Stop);
        assert_eq!(z.aspect("Line 31"), "caution");
        assert_eq!(z.aspect("Line 29"), "clear");
        // a train, nobody has set a route for it
        z.sensor(31, true);
        assert_eq!(z.aspect("Line 29"), "stop");
        assert_eq!(z.aspect("Line 31"), "caution", "the train goes on");
        z.sensor(1, true);
        assert_eq!(z.aspect("Line 31"), "stop");
        z.sensor(31, false);
        z.run(2.0);
        assert_eq!(z.aspect("Line 29"), "stop", "a short loss of contact");
        z.run(3.0);
        assert_eq!(z.aspect("Line 29"), "caution", "the next one shows stop");
        z.sensor(1, false);
        z.run(5.0);
        assert_eq!(z.aspect("Line 29"), "clear");
        assert!(z.r.locks.is_empty());
    }

    /// It never says that a train may go where a route leads for somebody else.
    #[test]
    fn a_route_has_precedence() {
        let mut z = bench();
        let target = z.r.plan.section_with(31).unwrap();
        let against = z.r.tracks.routes.iter().find(|r| {
            let left = z.r.plan.signals[r.signal].left;
            !left && r.parts.iter().any(|p| p.section == target) && !r.shunting
        });
        let (signal, to) = against.map(|r| (r.signal, r.target)).unwrap();
        z.command(&format!("route {signal} {to}")).unwrap();
        z.run(3.0);
        assert_eq!(z.aspect("Line 29"), "stop");
        let id = z.r.locks_from(signal)[0];
        z.command(&format!("cancel {id} 1")).unwrap();
        z.run(6.0);
        assert_eq!(z.aspect("Line 29"), "clear");

        // a route from the signal does not put it to stop for a moment
        z.sent.clear();
        z.route("Line 29", 31, "").unwrap();
        for _ in 0..30 {
            assert_eq!(z.aspect("Line 29"), "clear");
            z.run(0.1);
        }
        z.sensor(31, true);
        assert_eq!(z.aspect("Line 29"), "stop");
    }

    #[test]
    fn put_to_stop_by_hand() {
        let mut z = bench();
        let i = z.signal("Line 29");
        z.command(&format!("signal {i} 0")).unwrap();
        z.run(10.0);
        assert_eq!(z.aspect("Line 29"), "stop");
        assert_eq!(z.state()["blocks"][i.to_string()], "held");
        // no other aspect, a train without a route must not pass it by a call-on aspect
        assert!(z.command(&format!("signal {i} call_on 1")).is_err());
        z.command(&format!("signal {i} 1")).unwrap();
        z.run(1.0);
        assert_eq!(z.aspect("Line 29"), "clear");
        z.sensor(31, true);
        assert!(z.command(&format!("signal {i} 1")).is_err());
        assert_eq!(z.aspect("Line 29"), "stop");
    }

    /// Nobody guards switches without a route, and unknown sections are not free.
    #[test]
    fn only_where_it_is_safe() {
        let mut plan = plan();
        for n in &mut plan.signals {
            n.automatic = !n.shunting;
        }
        let z = Bench::on(plan, None);
        let (r, mut works) = (&z.r, 0);
        for i in 0..r.plan.signals.len() {
            let own = r
                .tracks
                .routes
                .iter()
                .filter(|x| x.signal == i && !x.shunting);
            let over: Vec<_> = own.flat_map(|x| &x.parts).collect();
            if r.block(i).is_some() {
                works += 1;
                assert!(over.iter().all(|p| p.switches.is_empty()));
            }
        }
        assert!(
            works >= LINES.len() && works < r.plan.signals.len() / 2,
            "{works}"
        );

        let mut z = bench();
        z.r.state.sensors.remove(&31);
        z.run(0.5);
        assert_eq!(z.aspect("Line 29"), "stop");
    }

    /// The decoder gets the command, also for stop when the program ends.
    #[test]
    fn commands_for_the_decoder() {
        let mut p = plan();
        let n = p.signals.iter_mut().find(|n| n.name == "Line 29").unwrap();
        n.stop = Some(Command::from((900, false)));
        n.proceed.insert(Aspect::CLEAR, Command::from((900, true)));
        let mut z = emptied(Bench::on(p, None));
        z.settle();
        z.run(2.0);
        assert_eq!(z.aspect("Line 29"), "clear");
        let count = |z: &Bench, position| {
            let b = z.r.switch_command(900, position, true);
            z.sent.iter().filter(|x| **x == b).count()
        };
        z.sent.clear();
        z.run(20.0);
        assert_eq!(
            (count(&z, true), count(&z, false)),
            (0, 0),
            "sent only once"
        );
        z.sensor(31, true);
        z.run(1.0);
        assert_eq!((count(&z, true), count(&z, false)), (0, 1));
        z.sensor(31, false);
        z.run(6.0);
        assert_eq!((count(&z, true), count(&z, false)), (1, 1));
        z.r.shut_down(z.t);
        z.run(2.0);
        assert_eq!((count(&z, true), count(&z, false)), (1, 2));
        assert_eq!(z.aspect("Line 29"), "stop");
    }

    /// The line with signals for both directions, and those for the other one.
    pub fn plan_both_ways() -> Plan {
        let mut p = plan();
        for (x, y, name) in [(735.0, 454.0, "Back 31"), (635.0, 454.0, "Back 1")] {
            p.signals.push(crate::plan::Signal {
                name: name.into(),
                x,
                y,
                automatic: true,
                ..Default::default()
            });
        }
        p
    }

    fn both_ways() -> Bench {
        let mut z = emptied(Bench::on(plan_both_ways(), None));
        z.settle();
        z.run(1.0);
        z
    }

    #[test]
    fn a_line_is_open_for_one_direction() {
        let mut z = both_ways();
        assert_eq!(z.r.lines.len(), 1);
        let how = |z: &Bench, name: &str| z.state()["blocks"][z.signal(name).to_string()].clone();
        assert_eq!(how(&z, "Line 29"), "works");
        assert_eq!(how(&z, "Back 31"), "closed");
        assert_ne!(z.aspect("Line 29"), "stop");
        assert_eq!(z.aspect("Back 31"), "stop");

        // a route for the other direction turns the free line
        let back = z.signal("Back 31");
        let to = z.r.block(back).unwrap().target;
        z.command(&format!("route {back} {to}")).unwrap();
        z.run(2.0);
        assert_eq!(how(&z, "Line 29"), "closed");
        assert_eq!(z.aspect("Line 29"), "stop");
        assert_ne!(z.aspect("Back 31"), "stop");
        // and it stays so after the train
        z.cancel_from("Back 31");
        assert_eq!(z.aspect("Line 29"), "stop");
        assert_ne!(z.aspect("Back 31"), "stop");

        // somebody drives there by hand, so nobody may go against him
        z.sensor(29, true);
        let e = z.route("Line 31", 1, "").unwrap_err();
        assert!(e.contains("other direction"), "{e}");
        let line = z.signal("Line 31");
        assert!(z.command(&format!("signal {line} 1")).is_err());
        z.sensor(29, false);
        z.run(5.0);
        z.command(&format!("signal {line} 1")).unwrap();
        z.run(1.0);
        assert_ne!(z.aspect("Line 31"), "stop");
        assert_eq!(z.aspect("Back 31"), "stop");
        assert_eq!(z.state()["lines"][0][0], z.signal("Line 29"));
    }

    /// The train that turns on the line does not wait for itself.
    #[test]
    fn a_train_may_turn_on_the_line() {
        let mut z = both_ways();
        z.sensor(31, true);
        let back = z.signal("Back 31");
        let way = z.r.block(back).unwrap();
        assert_eq!(z.r.plan.sections[way.start].sensor, Some(31));
        let to = way.target;
        z.command(&format!("route {back} {to}")).unwrap();
        z.run(2.0);
        assert_ne!(z.aspect("Back 31"), "stop");
    }

    /// An arrow with a consent on the line of the test plan. The routes that lead there in both
    /// directions: signal and target.
    fn with_arrow(change: impl FnOnce(&mut Plan, [RouteKey; 2])) -> (Bench, [(usize, usize); 2]) {
        let mut plan = Plan::test();
        plan.arrows.push(Arrow {
            x: 700.0,
            y: 454.0,
            consent: true,
            ..Arrow::default()
        });
        let z = Bench::on(plan.clone(), None);
        let line = &z.r.lines[0];
        let routes = [0, 1].map(|side| {
            let mut all = z.r.tracks.routes.iter();
            let r = all.find(|r| !r.shunting && line.side(r) == Some(side));
            r.unwrap().clone()
        });
        let keys = [0, 1].map(|k| RouteKey::new(&plan, &z.r.tracks, &routes[k]));
        change(&mut plan, keys);
        let mut z = emptied(Bench::on(plan, None));
        z.settle();
        (z, [0, 1].map(|k| (routes[k].signal, routes[k].target)))
    }

    fn towards(z: &Bench) -> f64 {
        z.state()["arrows"]["0"][0].as_f64().unwrap()
    }

    #[test]
    fn consent_without_an_automatic_block() {
        let (mut z, [there, back]) = with_arrow(|_, _| {});
        let route = |(signal, to): (usize, usize)| format!("route {signal} {to}");
        assert_eq!(z.r.lines.len(), 1);
        let first = towards(&z);
        z.command(&route(there)).unwrap();
        z.run(3.0);
        assert_eq!(towards(&z), first);
        assert_eq!(z.state()["arrows"]["0"][2], true);
        let e = z.command(&route(back)).unwrap_err();
        assert!(!e.starts_with("CONFIRM"), "{e}");
        assert!(z.command("turn-line 0 1").is_err(), "a route is there");
        z.r.drop_routes(z.t);
        z.run(1.0);
        // a free line turns by itself
        z.command(&route(back)).unwrap();
        z.run(1.0);
        assert!(towards(&z) * first < 0.0);
        z.r.drop_routes(z.t);
        z.run(1.0);

        // a train driven by hand on the line: a departure against it must not turn the consent
        let sections = &z.r.lines[0].sections;
        let on_line = sections.iter().find_map(|&s| z.r.sensor(s)).unwrap();
        z.sensor(on_line, true);
        for force in ["", " 1"] {
            let e = z.command(&(route(there) + force)).unwrap_err();
            assert!(!e.starts_with("CONFIRM"), "{e}");
        }
        assert!(towards(&z) * first < 0.0);
        let e = z.command("turn-line 0").unwrap_err();
        assert!(e.starts_with("CONFIRM"), "{e}");
        z.sensor(on_line, false);
        z.run(5.0);
        z.command("turn-line 0").unwrap();
        assert_eq!(towards(&z), first);
        assert!(z.command("turn-line 1").is_err());
    }

    /// The consent may be a condition of a route, which then does not turn the line.
    #[test]
    fn a_route_that_needs_the_consent() {
        let (mut z, [_, back]) = with_arrow(|plan, [_, back]| {
            plan.route_table.decisions.push(Decision {
                route: back,
                allowed: true,
                conditions: vec![Condition::Consent],
            });
        });
        let route = format!("route {} {}", back.0, back.1);
        let first = towards(&z);
        let e = z.command(&route).unwrap_err();
        assert!(e.contains("turn it by a click"), "{e}");
        assert_eq!(towards(&z), first);
        z.command("turn-line 0").unwrap();
        z.command(&route).unwrap();
        let stored = Plan::from_json(&z.r.plan.json()).unwrap();
        assert_eq!(stored.route_table, z.r.plan.route_table);
    }
}
