//! Train routes derived from the drawn track plan.
//!
//! The drawing is turned into a graph: lines are edges, places where they meet
//! are nodes, and a switch symbol says how its three tracks connect. A route
//! starts at a signal and runs to the next signal for the same direction or to
//! the end of the track. Where trains go from section to section (`Plan::by_sections`),
//! ends of tracks without a signal get one that nobody sees, see [`track_ends`].
//! Nothing here depends on one particular layout.

use crate::lang::pick;
use crate::mistakes::{Mistake, Repair};
use crate::route_table::{self, RouteKey};
use crate::tr;
use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::plan::{Plan, Signal, SwitchSymbol};

pub type Point = [f64; 2];
/// Edge and whether it is travelled from `from` to `to`.
pub type Step = (usize, bool);

/// Two points closer than this are the same point.
const SAME: f64 = 1.5;
/// A loose track end closer than this to another track is connected to it.
const SNAP: f64 = 6.0;
/// How far a switch or signal symbol may lie from its track.
const REACH: f64 = 12.0;
/// A section with switches has room for a train only on a track at least this long.
const ROOM: f64 = 100.0;
/// Limits that keep a nonsensical plan from blocking the program.
const MAX_EDGES: usize = 3000;
const MAX_STEPS: usize = 200_000;

/// One section of a route, in the direction of travel.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Part {
    /// Index of the section in the plan, see [`Tracks::section`].
    pub section: usize,
    /// Required switch positions: address, straight.
    pub switches: Vec<(u16, bool)>,
    /// The exact track used, for drawing.
    pub lines: Vec<Vec<Point>>,
    /// Other sections crossed on the level.
    #[serde(skip)]
    pub crossings: BTreeSet<usize>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Route {
    /// Index of the signal where the route starts.
    pub signal: usize,
    /// Section in which the start signal stands.
    pub start: usize,
    /// Section in which the route ends.
    pub target: usize,
    /// Signal at the end of the route, if there is one.
    pub end_signal: Option<usize>,
    /// The first part is the start section itself, because it has switches
    /// beyond the signal. The waiting train may occupy it.
    pub approach: bool,
    /// The train goes only behind a signal for the opposite direction, turns there and
    /// comes back, usually to another track of the same station. The sections beyond the
    /// end are among the crossings of the last part: they have to be free, in case the
    /// train stops too late.
    pub shunting: bool,
    /// Shunting that ends already in the section with the switch, once the end of the train
    /// has cleared it. No sensor tells when, so only a journey uses it, and only for a
    /// locomotive whose time through the section is known.
    pub early: bool,
    /// The way back from shunting to the section in front of the one with the signal: the
    /// signal stands inside a section with switches and the train has turned behind all of it.
    #[serde(skip)]
    pub from_afar: bool,
    /// Switches beside the route that the user wants in a position, usually so that nobody can
    /// ride into the train from the side. They stay locked until the whole route is released.
    #[serde(skip)]
    pub flank: Vec<(u16, bool)>,
    /// Sections that have to be occupied when the route is being set, by the user's wish.
    #[serde(skip)]
    pub occupied: Vec<usize>,
    /// Sections beside the route where nobody may be, by the user's wish. They are among the
    /// crossings of its first part too.
    #[serde(skip)]
    pub kept_free: Vec<usize>,
    /// The line has to be open for its direction before, the route does not turn it.
    #[serde(skip)]
    pub needs_consent: bool,
    pub parts: Vec<Part>,
}

/// Does the point lie on one of the lines?
pub fn lies_on(p: Point, lines: &[Vec<Point>]) -> bool {
    let mut all = lines.iter().flat_map(|l| l.windows(2));
    all.any(|w| project(p, w[0], w[1]).0 <= SNAP)
}

impl Part {
    /// Length of the track in the drawing.
    pub fn drawn_length(&self) -> f64 {
        let steps = self.lines.iter().flat_map(|l| l.windows(2));
        steps.map(|w| distance(w[0], w[1])).sum()
    }

    /// Does the switch symbol or signal at this point belong to the track?
    pub fn passes(&self, p: Point) -> bool {
        self.position(p).is_some()
    }

    /// How far from the beginning of the track the point lies, if it lies on it.
    fn position(&self, p: Point) -> Option<f64> {
        let mut passed = 0.0;
        let mut best: Option<(f64, f64)> = None;
        for w in self.lines.iter().flat_map(|l| l.windows(2)) {
            let (gap, t) = project(p, w[0], w[1]);
            let long = distance(w[0], w[1]);
            if gap <= REACH && best.is_none_or(|b| gap < b.0) {
                best = Some((gap, passed + t * long));
            }
            passed += long;
        }
        best.map(|b| b.1)
    }

    /// The track from its end back, only so much of it.
    fn backwards(&self, long: f64) -> Vec<Vec<Point>> {
        let mut left = long;
        let mut out = vec![];
        for l in self.lines.iter().rev() {
            let mut line: Vec<Point> = l.last().copied().into_iter().collect();
            for w in l.windows(2).rev() {
                let step = distance(w[0], w[1]);
                if left <= 0.0 || step == 0.0 {
                    break;
                }
                line.push(along(w[1], w[0], (left / step).min(1.0)));
                left -= step;
            }
            out.push(line);
            if left <= 0.0 {
                break;
            }
        }
        out
    }

    /// From the beginning of the track to its end.
    fn way(&self) -> Point {
        let line = self.lines.first();
        let ends = line.and_then(|l| Some((*l.first()?, *l.last()?)));
        ends.map_or([0.0, 0.0], |(a, b)| sub(b, a))
    }

    /// Direction of the ride at the place of the track nearest to the point. The track may
    /// turn back farther on, so its ends say nothing about it.
    /// Does the train go over the piece of a track from its beginning, or the other way? None =
    /// not over it.
    pub fn direction_on(&self, piece: &Piece) -> Option<bool> {
        let (a, b) = (piece.from, piece.to);
        let middle = |a, b| along(a, b, 0.5);
        let mut all = self.lines.iter().flat_map(|l| l.windows(2));
        let over = all.find(|w| {
            distance(w[0], w[1]) > 1e-6
                && (project(middle(w[0], w[1]), a, b).0 < 1.0
                    || project(middle(a, b), w[0], w[1]).0 < 1.0)
        })?;
        let way = dot(sub(over[1], over[0]), sub(b, a));
        (way.abs() > 1e-6).then_some(way > 0.0)
    }

    fn way_at(&self, p: Point) -> Point {
        let pieces = self.lines.iter().flat_map(|l| l.windows(2));
        pieces
            .filter(|w| distance(w[0], w[1]) > 1e-6)
            .min_by(|a, b| {
                project(p, a[0], a[1])
                    .0
                    .total_cmp(&project(p, b[0], b[1]).0)
            })
            .map_or([0.0, 0.0], |w| sub(w[1], w[0]))
    }
}

impl Route {
    /// All switches with the positions that the route needs, also those beside it.
    pub fn all_switches(&self) -> impl Iterator<Item = &(u16, bool)> {
        self.parts
            .iter()
            .flat_map(|p| &p.switches)
            .chain(&self.flank)
    }

    pub fn diverging(&self) -> usize {
        let all = self.parts.iter().flat_map(|p| &p.switches);
        all.filter(|s| !s.1).count()
    }

    /// Sections beyond the end of a shunting route.
    pub fn beyond(&self) -> impl Iterator<Item = usize> + '_ {
        let last = self.parts.last().filter(|_| self.shunting);
        last.into_iter().flat_map(|p| p.crossings.iter().copied())
    }

    /// The train that has come by this route is to go on by the other one, which needs a
    /// switch moved in the section between them.
    pub fn switches_under(&self, next: &Route, plan: &Plan) -> Vec<u16> {
        let here = plan.sections[next.start].sensor;
        let came = self.parts.iter().flat_map(|p| &p.switches);
        let moves = |&&(address, position): &&(u16, bool)| {
            let v = plan.switches.iter().find(|v| v.address == address);
            let mut all = next.parts.iter().flat_map(|p| &p.switches);
            v.is_some_and(|v| here.is_some_and(|s| v.sensors.contains(&s)))
                && all.any(|s| *s == (address, !position))
        };
        came.filter(moves).map(|s| s.0).collect()
    }

    /// The train turns at the end of this route and goes back over a switch that it has just
    /// passed there. Its end has to get behind the signal for the way back first: over which
    /// part of the section, 0 to 1. None = no such switch has to be moved.
    pub fn clearance(&self, back: &Route, plan: &Plan) -> Option<f64> {
        if back.start != self.target || self.end_signal == Some(back.signal) {
            return None;
        }
        let switches = self.switches_under(back, plan);
        if switches.is_empty() {
            return None;
        }
        let last = self.parts.last()?;
        let signal = &plan.signals[back.signal];
        let symbols = plan
            .switches
            .iter()
            .filter(|v| switches.contains(&v.address));
        let symbols = symbols.flat_map(|v| &v.symbols).map(|m| [m.x, m.y]);
        let farthest = symbols.filter_map(|p| last.position(p)).fold(0.0, f64::max);
        let signal = last.position([signal.x, signal.y]);
        let until = signal.map(|s| s.max(farthest) / last.drawn_length());
        Some(until.filter(|u| u.is_finite()).unwrap_or(1.0))
    }

    /// The section before the last one, if the train passes the whole of it on this route.
    pub fn part_before_last(&self) -> Option<&Part> {
        let i = self.parts.len().checked_sub(2)?;
        (i >= usize::from(self.approach)).then(|| &self.parts[i])
    }

    /// The previous pass through the section of this part. A return loop may begin and
    /// end in the same section, on different tracks of it.
    pub fn earlier_pass(&self, part: usize) -> Option<usize> {
        let mut before = usize::from(self.approach)..part;
        before.find(|&k| self.parts[k].section == self.parts[part].section)
    }
}

/// A straight piece of a line, in one of its directions.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub section: usize,
    pub from: Point,
    pub to: Point,
}

impl Piece {
    pub fn distance(&self, p: Point) -> f64 {
        project(p, self.from, self.to).0
    }

    pub fn turned(&self) -> Self {
        Piece {
            section: self.section,
            from: self.to,
            to: self.from,
        }
    }
}

struct Edge {
    nodes: [usize; 2],
    section: usize,
    from: Point,
    to: Point,
    /// Position along the edge, signal index, valid for travel `from` -> `to`.
    signals: Vec<(f64, usize, bool)>,
    crossings: BTreeSet<usize>,
    /// Connected piece of the section; a section may be drawn in several places.
    piece: usize,
}

struct Switch {
    address: u16,
    stem: usize,
    straight: usize,
    diverging: usize,
}

#[derive(Default)]
struct Node {
    edges: Vec<usize>,
    switch: Option<Switch>,
}

/// Everything the program knows about how the drawn tracks connect.
#[derive(Default)]
pub struct Tracks {
    pub routes: Vec<Route>,
    /// Those that the user does not want, see `route_table`.
    pub refused: Vec<Route>,
    /// Mistakes in the drawing, for the user.
    pub problems: Vec<Mistake>,
    sections: Vec<usize>,
    edges: Vec<Edge>,
    nodes: Vec<Node>,
    /// Sections with a track where a train can wait, when trains go from section to section.
    places: BTreeSet<usize>,
    /// Main signals to which the distant signals of the plan belong.
    distant: Vec<Option<usize>>,
    /// Switches without a drive, see `plan::Switch::undriven`.
    undriven: BTreeSet<u16>,
}

/// Ends of tracks where a train can wait and the user has drawn no signal for its direction.
/// The sensor of the section says that the train is there, so nothing else is needed.
pub fn track_ends(plan: &Plan) -> Vec<Signal> {
    let Some(t) = Tracks::joined(plan) else {
        return vec![];
    };
    let mut ends: Vec<Signal> = vec![];
    for run in t.waiting_tracks(plan) {
        let back: Vec<Step> = run.iter().rev().map(|&(e, f)| (e, !f)).collect();
        let end = |way: &[Step]| t.ends(way[way.len() - 1])[1];
        let (a, b) = (end(&back), end(&run));
        // A bent track may leave to the same side on both ends. One of them still has to be
        // the left one, otherwise nobody could tell the directions of a train there.
        let run_left = (b[0], b[1]) < (a[0], a[1]);
        let drawn = |way: &[Step]| {
            let mut all = way.iter().flat_map(|s| {
                let own = t.edges[s.0].signals.iter();
                own.filter(|x| x.2 == s.1).map(|x| x.1)
            });
            all.next().map(|i| plan.signals[i].left)
        };
        let (ahead, behind) = (drawn(&run), drawn(&back));
        let ways = [
            (run, ahead, behind, run_left),
            (back, behind, ahead, !run_left),
        ];
        for (way, own, other, left) in ways {
            let last = way[way.len() - 1];
            if t.next(last).is_empty() || own.is_some() {
                continue;
            }
            let [a, b] = t.ends(last);
            let place = along(b, a, 0.4_f64.min(10.0 / distance(a, b)));
            let left = other.map_or(left, |l| !l);
            let arrow = if left { '←' } else { '→' };
            // positions are remembered by names, so every one has its own
            let sensor = plan.sections[t.section_at(last.0)].sensor;
            let base = format!("{} {arrow}", sensor.unwrap_or_default());
            let mut names = (1..).map(|n| match n {
                1 => base.clone(),
                _ => format!("{base} {n}"),
            });
            let taken = |n: &String| plan.signals.iter().chain(&ends).any(|s| s.name == *n);
            let name = names.find(|n| !taken(n)).expect("there is always another");
            ends.push(Signal {
                name,
                x: place[0],
                y: place[1],
                left,
                implied: true,
                ..Signal::default()
            });
        }
    }
    ends
}

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn distance(a: Point, b: Point) -> f64 {
    let d = sub(a, b);
    d[0].hypot(d[1])
}

fn unit(a: Point) -> Point {
    let l = a[0].hypot(a[1]).max(1e-9);
    [a[0] / l, a[1] / l]
}

fn along(a: Point, b: Point, t: f64) -> Point {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

/// Nearest place on a line segment: distance and position 0..1.
fn project(p: Point, a: Point, b: Point) -> (f64, f64) {
    let d = sub(b, a);
    let t = (dot(sub(p, a), d) / dot(d, d).max(1e-9)).clamp(0.0, 1.0);
    (distance(p, along(a, b, t)), t)
}

/// Do two segments cross somewhere in the middle of both?
fn cross(a: &Edge, b: &Edge) -> bool {
    let (r, s, q) = (sub(a.to, a.from), sub(b.to, b.from), sub(b.from, a.from));
    let det = r[0] * s[1] - r[1] * s[0];
    if det.abs() < 1e-9 {
        return false;
    }
    let t = (q[0] * s[1] - q[1] * s[0]) / det;
    let u = (q[0] * r[1] - q[1] * r[0]) / det;
    (0.01..0.99).contains(&t) && (0.01..0.99).contains(&u)
}

fn root(parents: &[usize], mut i: usize) -> usize {
    while parents[i] != i {
        i = parents[i];
    }
    i
}

/// Directions in which the three tracks leave a switch symbol.
fn directions(m: &SwitchSymbol) -> [Point; 3] {
    let sx = if m.right { 1.0 } else { -1.0 };
    let sy = if m.down { 1.0 } else { -1.0 };
    let slant = |x: f64, y: f64| unit([x, 2.0 * y]);
    if m.slanted {
        [slant(-sx, sy), slant(sx, -sy), [sx, 0.0]]
    } else {
        [[-sx, 0.0], [sx, 0.0], slant(sx, sy)]
    }
}

/// Ends of the three legs of a switch symbol, as the panel draws them.
fn leg_ends(m: &SwitchSymbol) -> [Point; 3] {
    directions(m).map(|d| {
        let long = if d[1] == 0.0 { 12.0 } else { 500_f64.sqrt() };
        [m.x + d[0] * long, m.y + d[1] * long]
    })
}

/// Legs of a switch symbol over which the track leads or at whose ends it ends.
fn covered_legs(m: &SwitchSymbol, line: &[Point]) -> [bool; 3] {
    let (center, legs) = ([m.x, m.y], directions(m));
    let mut covers = [false; 3];
    for w in line.windows(2) {
        let (gap, t) = project(center, w[0], w[1]);
        let q = along(w[0], w[1], t);
        // every track that leaves the middle belongs to the leg with the nearest direction
        for e in w.iter().filter(|e| gap <= REACH && distance(**e, q) > SNAP) {
            let fits = legs.map(|l| dot(l, unit(sub(*e, q))));
            let best = (0..3).max_by(|a, b| fits[*a].total_cmp(&fits[*b]));
            if let Some(best) = best.filter(|&b| fits[b] > 0.3) {
                covers[best] = true;
            }
        }
    }
    for end in line.first().into_iter().chain(line.last()) {
        for (covered, leg) in covers.iter_mut().zip(leg_ends(m)) {
            *covered |= distance(*end, leg) <= SNAP;
        }
    }
    covers
}

/// Sensors of the section in which a switch lies: the one whose track leads over it, or else the
/// one at its points. The neighbors do not count, a train standing there must not block the
/// switch. The editor does the same (`sensorsUnder`).
pub fn sensors_under(plan: &Plan, m: &SwitchSymbol) -> Vec<u16> {
    // sensor and which legs its track covers
    let mut found: Vec<(u16, [bool; 3])> = Vec::new();
    for section in &plan.sections {
        let Some(sensor) = section.sensor else {
            continue;
        };
        let mut covers = [false; 3];
        for line in &section.lines {
            for (c, own) in covers.iter_mut().zip(covered_legs(m, line)) {
                *c |= own;
            }
        }
        if covers.contains(&true) {
            found.push((sensor, covers));
        }
    }
    let all = |f: fn(&[bool; 3]) -> bool| -> Vec<u16> {
        found.iter().filter(|x| f(&x.1)).map(|x| x.0).collect()
    };
    let over = all(|c| c[0] && (c[1] || c[2]));
    let points = all(|c| c[0]);
    match (over.is_empty(), points.is_empty()) {
        (false, _) => over,
        (true, false) => points,
        _ => found.iter().take(1).map(|x| x.0).collect(),
    }
}

/// Ends of those legs of switches where neither a track nor another switch follows, with the
/// indexes of the switch and of its symbol. The editor marks the same ones (`freeLegs`).
fn free_legs(plan: &Plan) -> Vec<(usize, usize, Point)> {
    let lines: Vec<&Vec<Point>> = plan.sections.iter().flat_map(|u| &u.lines).collect();
    let switches = plan.switches.iter().enumerate();
    let symbols = switches.flat_map(|(i, v)| {
        let own = v.symbols.iter().enumerate();
        own.map(move |(k, m)| (i, k, m))
    });
    let symbols: Vec<(usize, usize, &SwitchSymbol)> = symbols.collect();
    let mut free = vec![];
    for (i, k, m) in &symbols {
        let mut taken = [false; 3];
        for line in &lines {
            for (t, c) in taken.iter_mut().zip(covered_legs(m, line)) {
                *t |= c;
            }
        }
        for (leg, _) in leg_ends(m).into_iter().zip(taken).filter(|l| !l.1) {
            let others = symbols.iter().filter(|o| (o.0, o.1) != (*i, *k));
            let mut ends = others.flat_map(|o| leg_ends(o.2));
            if !ends.any(|e| distance(e, leg) <= SNAP) {
                free.push((*i, *k, leg));
            }
        }
    }
    free
}

/// Tracks under those legs of switches where the user has drawn none: up to the end of a track
/// that comes only to the edge of the symbol, and between two switches whose legs meet. On the
/// plan both look connected, so they have to be.
fn bare_legs(plan: &Plan) -> Vec<(usize, Vec<Point>)> {
    let lines: Vec<(usize, &Vec<Point>)> = plan
        .sections
        .iter()
        .enumerate()
        .flat_map(|(s, u)| u.lines.iter().map(move |line| (s, line)))
        .filter(|(_, line)| line.len() > 1)
        .collect();
    let gap = |p: Point, line: &[Point]| {
        line.windows(2)
            .map(|w| project(p, w[0], w[1]).0)
            .fold(f64::MAX, f64::min)
    };
    // is there a track at this place, besides the given one?
    let covered = |p: Point, except: Option<usize>| {
        lines
            .iter()
            .enumerate()
            .any(|(l, (_, line))| Some(l) != except && gap(p, line) <= SNAP)
    };
    let symbols: Vec<(Point, [Point; 3])> = plan
        .switches
        .iter()
        .flat_map(|v| &v.symbols)
        .map(|m| ([m.x, m.y], leg_ends(m)))
        .collect();
    let mut found = vec![];
    for (center, legs) in &symbols {
        for (l, (section, line)) in lines.iter().enumerate() {
            for end in [line[0], line[line.len() - 1]] {
                if legs.iter().any(|&leg| distance(end, leg) <= SNAP)
                    && distance(end, *center) > SNAP
                    && !covered(end, Some(l))
                {
                    found.push((*section, vec![end, *center]));
                }
            }
        }
    }
    let section_at = |center: Point| {
        let near = lines.iter().map(|(s, line)| (gap(center, line), *s));
        near.filter(|x| x.0 <= REACH)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| x.1)
    };
    for (i, (a, legs)) in symbols.iter().enumerate() {
        for (b, others) in &symbols[..i] {
            let meet = legs.iter().any(|&leg| {
                !covered(leg, None) && others.iter().any(|&other| distance(leg, other) <= SNAP)
            });
            let sections = (section_at(*a), section_at(*b));
            // each half belongs to the section of its switch
            if let (true, Some(x), Some(y)) =
                (meet, sections.0.or(sections.1), sections.1.or(sections.0))
            {
                let middle = along(*a, *b, 0.5);
                found.push((x, vec![*a, middle]));
                found.push((y, vec![middle, *b]));
            }
        }
    }
    found
}

/// Route under construction.
#[derive(Clone)]
struct Walk {
    step: Step,
    /// Where on the edge the walk begins.
    offset: f64,
    parts: Vec<Part>,
    /// Section travelled before the current one.
    previous: Option<usize>,
    /// Pieces of the current section already used.
    pieces: Vec<usize>,
    /// Edges travelled in every part.
    edges: Vec<Vec<usize>>,
    /// The part in which the train passes the first signal for the opposite direction.
    turn: Option<usize>,
}

impl Tracks {
    pub fn new(plan: &Plan) -> Self {
        let Some(mut t) = Self::joined(plan) else {
            return Tracks {
                sections: (0..plan.sections.len()).collect(),
                problems: vec![Mistake {
                    text: pick(
                        "the plan is too complicated",
                        "plán je příliš složitý",
                        "der Gleisplan ist zu kompliziert",
                    )
                    .into(),
                    ..Mistake::default()
                }],
                ..Tracks::default()
            };
        };
        t.check_branches(plan);
        if plan.by_sections {
            // a signal among switches must not stop a train there
            let runs = t.waiting_tracks(plan);
            let edges: BTreeSet<usize> = runs.iter().flatten().map(|s| s.0).collect();
            t.places = edges.iter().map(|&e| t.edges[e].section).collect();
            for (i, e) in t.edges.iter_mut().enumerate() {
                if !edges.contains(&i) {
                    e.signals.clear();
                }
            }
        }
        t.find_routes(plan);
        let table = &plan.route_table;
        if !table.is_default() {
            let all = std::mem::take(&mut t.routes);
            for mut r in all {
                let key = RouteKey::new(plan, &t, &r);
                match table.allows(&key) && table.add_conditions(&key, &mut r, plan, &t) {
                    true => t.routes.push(r),
                    false => t.refused.push(r),
                }
            }
        }
        t
    }

    /// What tells the routes apart: of the usable ones and of the refused ones.
    pub fn keys(&self, plan: &Plan) -> [Vec<RouteKey>; 2] {
        [&self.routes, &self.refused].map(|all| {
            let keys = all.iter().map(|r| RouteKey::new(plan, self, r));
            keys.collect()
        })
    }

    /// The drawing with switches and signals on it, or None when it is too complicated.
    fn joined(plan: &Plan) -> Option<Self> {
        let mut t = Tracks {
            sections: plan
                .sections
                .iter()
                .enumerate()
                .map(|(i, u)| {
                    let same =
                        |o: &crate::plan::Section| u.sensor.is_some() && o.sensor == u.sensor;
                    plan.sections.iter().position(same).unwrap_or(i)
                })
                .collect(),
            undriven: plan
                .switches
                .iter()
                .filter(|v| v.undriven)
                .map(|v| v.address)
                .collect(),
            ..Tracks::default()
        };
        if !t.build_graph(plan) {
            return None;
        }
        t.place_switches(plan);
        t.place_signals(plan);
        t.find_pieces();
        t.place_distant_signals(plan);
        Some(t)
    }

    /// Tracks without switches where a train can wait: one in every drawn piece of a section
    /// with a sensor. Where the section has switches too, the train needs enough room
    /// beside them, otherwise it would stand in the throat of a station.
    fn waiting_tracks(&self, plan: &Plan) -> Vec<Vec<Step>> {
        let long = |way: &[Step]| -> f64 { way.iter().map(|s| self.drawn_length(s.0)).sum() };
        let mut used = BTreeSet::new();
        // by pieces: the longest way and the length of everything
        let mut pieces: BTreeMap<usize, (Vec<Step>, f64)> = BTreeMap::new();
        for (i, e) in self.edges.iter().enumerate() {
            if plan.sections[e.section].sensor.is_none() || used.contains(&i) {
                continue;
            }
            used.insert(i);
            let mut onward = |mut step: Step| {
                let mut way = vec![];
                loop {
                    let node = &self.nodes[self.edges[step.0].nodes[usize::from(step.1)]];
                    let next = self.next(step);
                    match next[..] {
                        [(n, _)]
                            if node.switch.is_none()
                                && self.section_at(n.0) == e.section
                                && used.insert(n.0) =>
                        {
                            way.push(n);
                            step = n;
                        }
                        _ => return way,
                    }
                }
            };
            let after = onward((i, true));
            let before = onward((i, false));
            let before = before.into_iter().rev().map(|(e, f)| (e, !f));
            let way: Vec<Step> = before.chain([(i, true)]).chain(after).collect();
            let piece = pieces.entry(e.piece).or_default();
            piece.1 += long(&way);
            if long(&way) > long(&piece.0) {
                piece.0 = way;
            }
        }
        let has_switch = |piece: usize| {
            self.nodes.iter().any(|n| {
                let inside = n.edges.iter().filter(|&&e| self.edges[e].piece == piece);
                n.switch.is_some() && inside.count() > 1
            })
        };
        let room = |way: &[Step], all: f64| long(way) >= ROOM && long(way) * 2.0 >= all;
        pieces
            .into_iter()
            .filter(|(piece, (way, all))| !has_switch(*piece) || room(way, *all))
            .map(|(_, (way, _))| way)
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.edges.is_empty()
    }

    /// Does a track lead from the section to another one?
    pub fn is_joined(&self, section: usize) -> bool {
        let section = self.sections[section];
        let leaves = |e: usize| self.leaves((e, true)) || self.leaves((e, false));
        (0..self.edges.len()).any(|e| self.edges[e].section == section && leaves(e))
    }

    /// Does the section end at a branching without a switch? Nothing can ride over that.
    pub fn lacks_switch(&self, section: usize) -> bool {
        let own = |e: &&Edge| e.section == self.sections[section];
        let mut nodes = self.edges.iter().filter(own).flat_map(|e| e.nodes);
        nodes.any(|n| {
            let node = &self.nodes[n];
            node.edges.len() == 3 && node.switch.is_none()
        })
    }

    /// The node where a drawn point has ended up.
    fn node_at(&self, p: Point) -> Option<usize> {
        let drawn = (0..self.nodes.len()).filter(|&n| !self.nodes[n].edges.is_empty());
        let near = drawn.map(|n| (distance(self.place(n, self.nodes[n].edges[0]), p), n));
        near.filter(|x| x.0 <= SNAP)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| x.1)
    }

    /// Ends of tracks to which nothing is connected, except in dead ends.
    pub fn loose_ends(&self, plan: &Plan) -> Vec<(usize, Point)> {
        let open = plan.sections.iter().enumerate().filter(|u| !u.1.dead_end);
        let ends = open.flat_map(|(i, u)| {
            let ends = u.lines.iter().flat_map(|l| [l.first(), l.last()]);
            ends.flatten().map(move |&p| (i, p))
        });
        let alone = |p: Point| {
            self.node_at(p)
                .is_some_and(|n| self.nodes[n].edges.len() == 1)
        };
        ends.filter(|e| alone(e.1)).collect()
    }

    /// Connected pieces of the tracks of its sensor to which the drawn section belongs.
    pub fn pieces(&self, plan: &Plan, section: usize) -> BTreeSet<usize> {
        let nodes = plan.sections[section]
            .lines
            .iter()
            .filter_map(|l| l.first());
        let nodes = nodes.filter_map(|&p| self.node_at(p));
        let edges = nodes.flat_map(|n| self.nodes[n].edges.iter().map(|&e| &self.edges[e]));
        let own = edges.filter(|e| e.section == self.sections[section]);
        own.map(|e| e.piece).collect()
    }

    /// Why no route leads from the section, if it is clear from the drawing.
    pub fn why_no_route(&self, plan: &Plan, section: usize) -> Option<&'static str> {
        let own = || (0..self.edges.len()).filter(|&e| self.edges[e].section == section);
        if !self.is_joined(section) {
            return Some(pick(
                "it is not connected to any other track",
                "není spojená s žádnou další kolejí",
                "es ist mit keinem anderen Gleis verbunden",
            ));
        }
        let signals = own().any(|e| !self.edges[e].signals.is_empty());
        (!signals && !plan.by_sections).then(|| {
            pick(
                "there is no signal on it",
                "není na ní návěstidlo",
                "dort steht kein Signal",
            )
        })
    }

    /// Sections sharing a sensor are one section; this is its first index.
    pub fn section(&self, i: usize) -> Option<usize> {
        self.sections.get(i).copied()
    }

    /// A dead end without main signals: used only for shunting.
    pub fn is_siding(&self, plan: &Plan, section: usize) -> bool {
        let edges = self.edges.iter().filter(|e| e.section == section);
        let mut signals = edges.flat_map(|e| &e.signals);
        plan.sections[section].dead_end && signals.all(|s| plan.signals[s.1].shunting)
    }

    /// Routes from a signal to a section, best first. A section in the middle
    /// of the only possible route selects that route as well.
    pub fn find(
        &self,
        signal: usize,
        section: usize,
        shunting: bool,
    ) -> Result<Vec<usize>, String> {
        let from: Vec<usize> = (0..self.routes.len())
            .filter(|&r| self.routes[r].signal == signal && self.routes[r].shunting == shunting)
            .filter(|&r| !self.routes[r].early)
            .collect();
        let refused = self.refused.iter().any(|r| {
            (r.signal, r.shunting, r.early) == (signal, shunting, false) && r.target == section
        });
        if refused && !from.iter().any(|&r| self.routes[r].target == section) {
            return Err(route_table::refusal().into());
        }
        if shunting && !from.iter().any(|&r| self.routes[r].target == section) {
            return Err(tr!(
                "shunting from this signal does not lead here",
                "posun od tohoto návěstidla sem nevede",
                "Rangieren von diesem Signal führt nicht hierher"
            ));
        }
        if from.is_empty() {
            return Err(tr!(
                "no route leads from this signal",
                "od tohoto návěstidla nevede žádná cesta",
                "von diesem Signal führt keine Fahrstraße"
            ));
        }
        let pick = |f: &dyn Fn(&Route) -> bool| -> Vec<usize> {
            let mut v: Vec<usize> = from
                .iter()
                .copied()
                .filter(|&r| f(&self.routes[r]))
                .collect();
            v.sort_by_key(|&r| (self.routes[r].diverging(), self.routes[r].parts.len()));
            v
        };
        let direct = pick(&|r| r.target == section);
        if !direct.is_empty() {
            return Ok(direct);
        }
        let through = pick(&|r| {
            let first = usize::from(r.approach);
            r.parts[first..].iter().any(|p| p.section == section)
        });
        let targets: BTreeSet<usize> = through.iter().map(|&r| self.routes[r].target).collect();
        match targets.len() {
            0 => Err(tr!(
                "no route leads here from this signal",
                "sem od tohoto návěstidla cesta nevede",
                "von diesem Signal führt keine Fahrstraße hierher"
            )),
            1 => Ok(through),
            _ => Err(tr!(
                "several routes lead through this section, click the destination track",
                "přes tenhle úsek vede víc cest, klikněte až na cílovou kolej",
                "durch diesen Abschnitt führen mehrere Fahrstraßen, klicken Sie auf das Zielgleis"
            )),
        }
    }

    // ------------------------------------------------------------ graph

    fn build_graph(&mut self, plan: &Plan) -> bool {
        let mut points: Vec<Point> = vec![];
        let mut lines: Vec<(usize, Vec<usize>)> = vec![];
        let legs = bare_legs(plan);
        let drawn = plan.sections.iter().enumerate();
        let drawn = drawn.flat_map(|(i, u)| u.lines.iter().map(move |line| (i, line)));
        for (i, line) in drawn.chain(legs.iter().map(|(i, line)| (*i, line))) {
            if points.len() > MAX_EDGES {
                return false;
            }
            let mut ids: Vec<usize> = vec![];
            for &p in line {
                let id = points.iter().position(|&q| distance(p, q) <= SAME);
                let id = id.unwrap_or_else(|| {
                    points.push(p);
                    points.len() - 1
                });
                if ids.last() != Some(&id) {
                    ids.push(id);
                }
            }
            lines.push((self.sections[i], ids));
        }
        // (line, section, node, node), and places where other tracks join
        let segments: Vec<(usize, usize, usize, usize)> = lines
            .iter()
            .enumerate()
            .flat_map(|(l, (s, ids))| ids.windows(2).map(move |w| (l, *s, w[0], w[1])))
            .collect();
        if segments.len() > MAX_EDGES {
            return false;
        }
        let mut joints: Vec<Vec<(f64, usize)>> = vec![vec![]; segments.len()];
        let mut parents: Vec<usize> = (0..points.len()).collect();
        for (l, (_, ids)) in lines.iter().enumerate() {
            if ids.len() < 2 {
                continue;
            }
            for end in [ids[0], ids[ids.len() - 1]] {
                let shared = lines
                    .iter()
                    .enumerate()
                    .any(|(o, x)| o != l && x.1.contains(&end));
                let limit = if shared { SAME } else { SNAP };
                let nearest = segments
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| s.0 != l && s.2 != end && s.3 != end)
                    .map(|(i, s)| (i, project(points[end], points[s.2], points[s.3])))
                    .filter(|(_, (d, _))| *d <= limit)
                    .min_by(|a, b| a.1 .0.total_cmp(&b.1 .0));
                let Some((i, (_, t))) = nearest else { continue };
                let (_, _, a, b) = segments[i];
                let place = along(points[a], points[b], t);
                let corner = [a, b]
                    .into_iter()
                    .find(|&c| distance(points[c], place) <= SAME);
                match corner {
                    Some(c) => {
                        let (x, y) = (root(&parents, end), root(&parents, c));
                        parents[x] = y;
                    }
                    None => joints[i].push((t, end)),
                }
            }
        }
        self.nodes = points.iter().map(|_| Node::default()).collect();
        for (&(_, section, a, b), joints) in segments.iter().zip(&mut joints) {
            joints.push((0.0, a));
            joints.push((1.0, b));
            joints.sort_by(|x, y| x.0.total_cmp(&y.0));
            for w in joints.windows(2) {
                let nodes = [root(&parents, w[0].1), root(&parents, w[1].1)];
                if nodes[0] == nodes[1] {
                    continue;
                }
                for n in nodes {
                    self.nodes[n].edges.push(self.edges.len());
                }
                self.edges.push(Edge {
                    nodes,
                    section,
                    from: along(points[a], points[b], w[0].0),
                    to: along(points[a], points[b], w[1].0),
                    signals: vec![],
                    crossings: BTreeSet::new(),
                    piece: 0,
                });
            }
        }
        if self.edges.len() > MAX_EDGES {
            return false;
        }
        for i in 0..self.edges.len() {
            for j in 0..i {
                let (a, b) = (self.edges[i].section, self.edges[j].section);
                if a != b && cross(&self.edges[i], &self.edges[j]) {
                    self.edges[i].crossings.insert(b);
                    self.edges[j].crossings.insert(a);
                }
            }
        }
        true
    }

    /// Where a node lies, seen from one of its edges.
    fn place(&self, node: usize, edge: usize) -> Point {
        let e = &self.edges[edge];
        if e.nodes[0] == node {
            e.from
        } else {
            e.to
        }
    }

    /// Direction in which an edge leaves the node.
    fn direction(&self, node: usize, edge: usize) -> Point {
        let e = &self.edges[edge];
        if e.nodes[0] == node {
            unit(sub(e.to, e.from))
        } else {
            unit(sub(e.from, e.to))
        }
    }

    /// Edges of the node that belong to the points, the straight and the diverging leg of the
    /// symbol, and how well they fit together. None = the symbol is turned otherwise.
    fn legs_at(&self, n: usize, m: &SwitchSymbol) -> Option<(f64, [usize; 3])> {
        let e = &self.nodes[n].edges;
        let fit = |edge: usize, d: Point| dot(self.direction(n, edge), d);
        let [stem, straight, diverging] = directions(m);
        let mut best: Option<(f64, [usize; 3])> = None;
        for &a in e {
            for &b in e.iter().filter(|&&b| b != a) {
                for &c in e.iter().filter(|&&c| c != a && c != b) {
                    let f = [fit(a, stem), fit(b, straight), fit(c, diverging)];
                    let sum: f64 = f.iter().sum();
                    if f.iter().all(|&x| x > 0.3) && best.is_none_or(|x| sum > x.0) {
                        best = Some((sum, [a, b, c]));
                    }
                }
            }
        }
        best
    }

    /// A symbol at the node turned as its tracks lead, and how well it fits.
    fn fitting_symbol(&self, n: usize, [x, y]: Point) -> Option<(f64, SwitchSymbol)> {
        let turned = (0..8).map(|i| SwitchSymbol {
            x,
            y,
            right: i & 1 == 0,
            down: i & 2 == 0,
            slanted: i & 4 != 0,
        });
        let fits = turned.filter_map(|m| Some((self.legs_at(n, &m)?.0, m)));
        fits.max_by(|a, b| a.0.total_cmp(&b.0))
    }

    fn place_switches(&mut self, plan: &Plan) {
        let free = free_legs(plan);
        for (i, v) in plan.switches.iter().enumerate() {
            for (k, m) in v.symbols.iter().enumerate() {
                let mistake = |text: String| Mistake {
                    text,
                    at: Some([m.x, m.y]),
                    item: Some(("switches", i)),
                    repair: None,
                };
                let node = (0..self.nodes.len())
                    .filter(|&n| self.nodes[n].edges.len() >= 3)
                    .map(|n| {
                        let d = distance(self.place(n, self.nodes[n].edges[0]), [m.x, m.y]);
                        (d, n)
                    })
                    .filter(|x| x.0 <= REACH)
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                let name = v.title();
                let name = tr!(
                    "{name} (address {})",
                    "{name} (adresa {})",
                    "{name} (Adresse {})",
                    v.address
                );
                let Some((_, n)) = node else {
                    let leg = free.iter().find(|f| (f.0, f.1) == (i, k));
                    self.problems.push(match leg {
                        Some(leg) => Mistake {
                            at: Some(leg.2),
                            ..mistake(tr!(
                                "{name} does not have a track at every leg",
                                "{name} nemá kolej u každé větve",
                                "{name} hat nicht an jedem Strang ein Gleis"
                            ))
                        },
                        None => mistake(tr!(
                            "{name} does not lie where the tracks branch",
                            "{name} neleží na rozvětvení kolejí",
                            "{name} liegt nicht an einer Gleisverzweigung"
                        )),
                    });
                    continue;
                };
                if self.nodes[n].switch.is_some() {
                    self.problems.push(mistake(tr!(
                        "{name} lies at the same place as another one",
                        "{name} leží na stejném místě jako jiná",
                        "{name} liegt an derselben Stelle wie eine andere Weiche"
                    )));
                    continue;
                }
                let legs = self.legs_at(n, m);
                let turned = self.fitting_symbol(n, [m.x, m.y]);
                // turned otherwise it may still find three legs, but not those that belong together
                let fit = legs.map_or(f64::MIN, |l| l.0 + 0.25);
                let turned = turned.filter(|t| t.0 > fit);
                if turned.is_some() || legs.is_none() {
                    self.problems.push(Mistake {
                        repair: turned.map(|t| Repair::Turn(k, t.1)),
                        ..mistake(tr!(
                            "{name} is turned otherwise than the tracks under it",
                            "{name} je natočená jinak než koleje pod ní",
                            "{name} ist anders gedreht als die Gleise darunter"
                        ))
                    });
                }
                if let Some((_, [stem, straight, diverging])) = legs {
                    self.nodes[n].switch = Some(Switch {
                        address: v.address,
                        stem,
                        straight,
                        diverging,
                    });
                }
            }
        }
    }

    /// The track on which a signal lies: the edge, how far from its beginning, and whether a
    /// train goes along the edge when it goes the way for which the signal is valid.
    fn nearest(&self, p: Point, left: bool) -> Option<(usize, f64, bool)> {
        let forward = |e: &Edge| {
            let d = sub(e.to, e.from);
            let main = if d[0].abs() > 1e-6 { d[0] } else { d[1] };
            (main < 0.0) == left
        };
        // on a border it belongs to the section where a train waits in front of it
        let behind = |e: &Edge, t: f64| t < 1e-6 && forward(e) || t > 1.0 - 1e-6 && !forward(e);
        let (n, (_, t)) = self
            .edges
            .iter()
            .enumerate()
            .map(|(n, e)| (n, project(p, e.from, e.to)))
            .filter(|x| x.1 .0 <= REACH)
            .min_by(|a, b| {
                let order = |x: &(usize, (f64, f64))| behind(&self.edges[x.0], x.1 .1);
                let nearer = (a.1 .0 - b.1 .0).abs() > 1e-6;
                match nearer {
                    true => a.1 .0.total_cmp(&b.1 .0),
                    false => order(a).cmp(&order(b)),
                }
            })?;
        Some((n, t, forward(&self.edges[n])))
    }

    /// The line at the point up to the nearest switches, in one of its directions. Sections with
    /// switches belong to the stations and not to the line, unless the point lies in one.
    pub fn line_at(&self, plan: &Plan, p: Point) -> Vec<Piece> {
        let near = self.edges.iter().enumerate().map(|(i, e)| {
            let gap = project(p, e.from, e.to).0;
            (gap, i)
        });
        let near = near.filter(|x| x.0 <= REACH);
        let Some((_, start)) = near.min_by(|a, b| a.0.total_cmp(&b.0)) else {
            return vec![];
        };
        let mut used = BTreeSet::from([start]);
        let mut onward = |mut step: Step| {
            let mut way = vec![];
            loop {
                let node = &self.nodes[self.edges[step.0].nodes[usize::from(step.1)]];
                match self.next(step)[..] {
                    [(next, _)] if node.switch.is_none() && used.insert(next.0) => {
                        way.push(next);
                        step = next;
                    }
                    _ => return way,
                }
            }
        };
        let after = onward((start, true));
        let before = onward((start, false));
        let before = before.into_iter().rev().map(|(e, f)| (e, !f));
        let own = self.edges[start].section;
        let in_station = |s: usize| {
            let mut all = plan.switches.iter().flat_map(|v| &v.sensors);
            s != own
                && plan.sections[s]
                    .sensor
                    .is_some_and(|n| all.any(|&x| x == n))
        };
        before
            .chain([(start, true)])
            .chain(after)
            .filter(|s| !in_station(self.edges[s.0].section))
            .map(|s| {
                let [from, to] = self.ends(s);
                Piece {
                    section: self.section(self.edges[s.0].section).unwrap_or_default(),
                    from,
                    to,
                }
            })
            .collect()
    }

    /// A distant signal belongs to the first main signal ahead. Behind a switch where the train
    /// may go two ways nobody would know which one it is.
    fn place_distant_signals(&mut self, plan: &Plan) {
        let main = |s: &&(f64, usize, bool)| {
            let n = &plan.signals[s.1];
            !n.shunting && !n.implied
        };
        let search = |p: Point, left: bool| {
            let (edge, t, forward) = self.nearest(p, left)?;
            let (mut step, mut from) = ((edge, forward), Some(t));
            for _ in 0..2 * self.edges.len() {
                let (edge, forward) = step;
                let order = |t: f64| if forward { t } else { -t };
                let signals = self.edges[edge].signals.iter().filter(main);
                let ahead = signals
                    .filter(|s| s.2 == forward && from.is_none_or(|t| order(s.0) > order(t) + 1e-6))
                    .min_by(|a, b| order(a.0).total_cmp(&order(b.0)));
                if let Some(s) = ahead {
                    return Some(s.1);
                }
                let next = self.next(step);
                let [(_, needs)] = next[..] else { return None };
                step = self.onward(step, &|_| needs.is_none_or(|n| n.1))?;
                from = None;
            }
            None
        };
        let found: Vec<_> = plan
            .distant_signals
            .iter()
            .map(|d| search([d.x, d.y], d.left))
            .collect();
        for (i, d) in plan.distant_signals.iter().enumerate() {
            if found[i].is_none() {
                self.problems.push(Mistake {
                    text: pick(
                        "the distant signal has no main signal ahead on its track",
                        "předvěst nemá před sebou na koleji žádné hlavní návěstidlo",
                        "das Vorsignal hat auf seinem Gleis kein Hauptsignal vor sich",
                    )
                    .into(),
                    at: Some([d.x, d.y]),
                    item: Some(("distant_signals", i)),
                    repair: None,
                });
            }
        }
        self.distant = found;
    }

    /// The main signal to which the distant signal (index in the plan) belongs.
    pub fn main_signal(&self, distant: usize) -> Option<usize> {
        *self.distant.get(distant)?
    }

    /// Does the main signal have a distant signal of its own on the plan?
    pub fn has_distant(&self, plan: &Plan, signal: usize) -> bool {
        let mut all = self.distant.iter().zip(&plan.distant_signals);
        all.any(|(main, d)| *main == Some(signal) && !d.repeats)
    }

    fn place_signals(&mut self, plan: &Plan) {
        for (i, s) in plan.signals.iter().enumerate() {
            let near = self.nearest([s.x, s.y], s.left);
            let Some((n, t, forward)) = near else {
                self.problems.push(Mistake {
                    text: tr!(
                        "signal {} does not lie on a track",
                        "návěstidlo {} neleží na koleji",
                        "Signal {} liegt nicht auf einem Gleis",
                        s.name
                    ),
                    at: Some([s.x, s.y]),
                    item: Some(("signals", i)),
                    repair: None,
                });
                continue;
            };
            // the program puts its own ones close to the end to which they belong
            let valid = match s.implied {
                true => t > 0.5,
                false => forward,
            };
            self.edges[n].signals.push((t, i, valid));
        }
    }

    fn find_pieces(&mut self) {
        let mut next = 0;
        for i in 0..self.edges.len() {
            if self.edges[i].piece != 0 {
                continue;
            }
            next += 1;
            let mut open = vec![i];
            while let Some(e) = open.pop() {
                if self.edges[e].piece != 0 {
                    continue;
                }
                self.edges[e].piece = next;
                for n in self.edges[e].nodes {
                    open.extend(
                        self.nodes[n]
                            .edges
                            .iter()
                            .filter(|&&o| self.edges[o].section == self.edges[e].section),
                    );
                }
            }
        }
    }

    fn check_branches(&mut self, plan: &Plan) {
        for n in 0..self.nodes.len() {
            let node = &self.nodes[n];
            if node.edges.len() < 3 || node.switch.is_some() {
                continue;
            }
            // a plain crossing is fine: every track continues straight on
            if node.edges.iter().any(|&e| self.opposite(n, e).is_none()) {
                let [x, y] = self.place(n, node.edges[0]);
                // a switch that is there, but turned wrong, has been reported already
                let mut symbols = plan.switches.iter().flat_map(|v| &v.symbols);
                if symbols.any(|m| distance([m.x, m.y], [x, y]) <= REACH) {
                    continue;
                }
                let symbol = Some(n).filter(|&n| self.nodes[n].edges.len() == 3);
                let symbol = symbol.and_then(|n| self.fitting_symbol(n, [x, y]));
                self.problems.push(Mistake {
                    text: pick(
                        "the tracks branch, but there is no switch",
                        "koleje se větví, ale není tam výhybka",
                        "die Gleise verzweigen sich, dort ist aber keine Weiche",
                    )
                    .into(),
                    at: Some([x, y]),
                    item: None,
                    repair: symbol.map(|s| Repair::AddSwitch(s.1)),
                });
            }
        }
    }

    /// The edge that continues straight on over the node.
    fn opposite(&self, node: usize, edge: usize) -> Option<usize> {
        let d = self.direction(node, edge);
        self.nodes[node]
            .edges
            .iter()
            .copied()
            .find(|&o| o != edge && dot(d, self.direction(node, o)) < -0.94)
    }

    /// Where a train can go from the end of an edge, and what it needs.
    fn next(&self, (edge, forward): Step) -> Vec<(Step, Option<(u16, bool)>)> {
        let n = self.edges[edge].nodes[usize::from(forward)];
        let node = &self.nodes[n];
        let go = |e: usize| (e, self.edges[e].nodes[0] == n);
        if let Some(s) = &node.switch {
            let (straight, diverging) = (Some((s.address, true)), Some((s.address, false)));
            return if edge == s.stem {
                vec![(go(s.straight), straight), (go(s.diverging), diverging)]
            } else if edge == s.straight {
                vec![(go(s.stem), straight)]
            } else if edge == s.diverging {
                vec![(go(s.stem), diverging)]
            } else {
                vec![]
            };
        }
        let other = if node.edges.len() == 2 {
            node.edges.iter().copied().find(|&e| e != edge)
        } else {
            self.opposite(n, edge)
        };
        other.map(|e| (go(e), None)).into_iter().collect()
    }

    // ------------------------------------------------------------ running

    /// Section in which an edge lies.
    pub fn section_at(&self, edge: usize) -> usize {
        self.edges[edge].section
    }

    /// Beginning and end of a step.
    pub fn ends(&self, (edge, forward): Step) -> [Point; 2] {
        let e = &self.edges[edge];
        if forward {
            [e.from, e.to]
        } else {
            [e.to, e.from]
        }
    }

    /// The step drawn between these two points.
    pub fn step_between(&self, ends: [Point; 2]) -> Option<Step> {
        let same = |s: Step| {
            let [a, b] = self.ends(s);
            distance(a, ends[0]) < 0.01 && distance(b, ends[1]) < 0.01
        };
        let all = (0..self.edges.len()).flat_map(|i| [(i, true), (i, false)]);
        all.into_iter().find(|&s| same(s))
    }

    /// Length of an edge in the drawing.
    pub fn drawn_length(&self, edge: usize) -> f64 {
        distance(self.edges[edge].from, self.edges[edge].to)
    }

    /// The step on which a train comes to the signal.
    pub fn at_signal(&self, signal: usize) -> Option<Step> {
        self.edges.iter().enumerate().find_map(|(i, e)| {
            let on = e.signals.iter().find(|s| s.1 == signal)?;
            Some((i, on.2))
        })
    }

    /// Address of the switch at the end of a step.
    pub fn switch_after(&self, (edge, forward): Step) -> Option<u16> {
        let node = self.edges[edge].nodes[usize::from(forward)];
        self.nodes[node].switch.as_ref().map(|s| s.address)
    }

    /// The switch without a drive that a train moves at the end of the step, and to which side.
    pub fn moved_by_train(&self, step: Step) -> Option<(u16, bool)> {
        match self.next(step)[..] {
            [(_, Some(s))] if self.undriven.contains(&s.0) => Some(s),
            _ => None,
        }
    }

    /// Where a train goes from the end of a step with the switches as they are set.
    pub fn onward(&self, step: Step, set: &dyn Fn(u16) -> bool) -> Option<Step> {
        let own = self.moved_by_train(step);
        let fits = |s: &Option<(u16, bool)>| {
            s.is_none_or(|(a, position)| own.is_some() || set(a) == position)
        };
        let ahead = self.next(step).into_iter().find(|x| fits(&x.1))?.0;
        let (from, to) = (self.section_at(step.0), self.section_at(ahead.0));
        if from == to || self.leaves(ahead) {
            return Some(ahead);
        }
        // the drawing ends in there, but the same section may go on elsewhere
        let elsewhere = self
            .entries(from, to)
            .find(|s| self.edges[s.0].piece != self.edges[ahead.0].piece && self.leaves(*s));
        elsewhere.or(Some(ahead))
    }

    /// Steps by which a train gets from one section into another.
    fn entries(&self, from: usize, to: usize) -> impl Iterator<Item = Step> + '_ {
        let edges = (0..self.edges.len()).filter(move |&i| self.edges[i].section == from);
        edges
            .flat_map(|i| [(i, true), (i, false)])
            .flat_map(|s| self.next(s))
            .map(|x| x.0)
            .filter(move |s| self.edges[s.0].section == to)
    }

    /// Sections that touch this one, whichever way the switches are set.
    pub fn next_sections(&self, section: usize) -> BTreeSet<usize> {
        let edges = (0..self.edges.len()).filter(|&i| self.edges[i].section == section);
        let steps = edges.flat_map(|i| [(i, true), (i, false)]);
        let next = steps
            .flat_map(|s| self.next(s))
            .map(|x| self.section_at(x.0 .0));
        next.filter(|&s| s != section).collect()
    }

    /// Is there a way from the step out of its section?
    fn leaves(&self, step: Step) -> bool {
        let section = self.section_at(step.0);
        let mut seen = BTreeSet::from([step]);
        let mut open = vec![step];
        while let Some(s) = open.pop() {
            for (n, _) in self.next(s) {
                if self.section_at(n.0) != section {
                    return true;
                }
                if seen.insert(n) {
                    open.push(n);
                }
            }
        }
        false
    }

    /// The best place for a train in a section: the way through it that is open on more
    /// ends, then the longest one. It runs from the left to the right.
    pub fn way_through(&self, section: usize) -> Vec<Step> {
        self.way_over(section, |_| true)
    }

    /// First sections behind a signal.
    pub fn behind_signal(&self, signal: usize) -> BTreeSet<usize> {
        let from = self.routes.iter();
        let from = from.filter(|r| r.signal == signal && !r.from_afar);
        from.map(|r| r.parts[usize::from(r.approach)].section)
            .collect()
    }

    /// Length of the way through the piece of a section where the edge lies.
    pub fn drawn_way(&self, edge: usize) -> f64 {
        let piece = self.edges[edge].piece;
        let way = self.way_over(self.section_at(edge), |i| self.edges[i].piece == piece);
        way.iter().map(|s| self.drawn_length(s.0)).sum()
    }

    pub fn edges(&self) -> std::ops::Range<usize> {
        0..self.edges.len()
    }

    /// Does the section contain a switch, other than on its border?
    pub fn has_switch(&self, section: usize) -> bool {
        self.nodes.iter().any(|n| {
            let inside = |e: &&usize| self.edges[**e].section == section;
            n.switch.is_some() && n.edges.iter().filter(inside).count() > 1
        })
    }

    fn way_over(&self, section: usize, allowed: impl Fn(usize) -> bool) -> Vec<Step> {
        let steps = (0..self.edges.len()).filter(|&i| self.edges[i].section == section);
        let steps = steps
            .filter(|&i| allowed(i))
            .flat_map(|i| [(i, true), (i, false)]);
        let inside = |s: &Step| self.section_at(s.0) == section;
        let begins = |s: Step| !self.next((s.0, !s.1)).iter().any(|n| inside(&n.0));
        let (first, others): (Vec<Step>, Vec<Step>) = steps.partition(|&s| begins(s));
        let mut best = ((0, 0.0), vec![]);
        let mut budget = 2000;
        for s in if first.is_empty() { others } else { first } {
            self.longest(vec![s], &mut best, &mut budget);
        }
        let mut way: Vec<Step> = best.1;
        let place = |s: Option<&Step>, end: usize| s.map(|&s| self.ends(s)[end]);
        if let (Some(a), Some(b)) = (place(way.first(), 0), place(way.last(), 1)) {
            if (b[0], b[1]) < (a[0], a[1]) {
                way = way
                    .iter()
                    .rev()
                    .map(|&(e, forward)| (e, !forward))
                    .collect();
            }
        }
        way
    }

    fn longest(&self, way: Vec<Step>, best: &mut ((u8, f64), Vec<Step>), budget: &mut u32) {
        *budget = budget.saturating_sub(1);
        let (first, last) = (way[0], way[way.len() - 1]);
        let section = self.section_at(first.0);
        let next = self.next(last).into_iter().map(|x| x.0);
        let used = |s: &Step| way.iter().any(|w| w.0 == s.0);
        let inside = next.filter(|s| self.section_at(s.0) == section && !used(s));
        let inside: Vec<Step> = inside.collect();
        if inside.is_empty() || *budget == 0 {
            let open = |s: Step| u8::from(!self.next(s).is_empty());
            let ends = open(last) + open((first.0, !first.1));
            let score = (ends, way.iter().map(|s| self.drawn_length(s.0)).sum());
            if score > best.0 {
                *best = (score, way);
            }
            return;
        }
        for s in inside {
            self.longest([&way[..], &[s]].concat(), best, budget);
        }
    }

    /// Can a train stand here for long? There is no switch, and there are signals for both
    /// directions or the end of the track. The open line has only the entry signal of
    /// the next station.
    pub fn is_track(&self, plan: &Plan, section: usize) -> bool {
        if plan.by_sections {
            return self.places.contains(&section);
        }
        let signal = |left: bool| {
            let mut edges = self.edges.iter().filter(|e| e.section == section);
            edges.any(|e| e.signals.iter().any(|s| plan.signals[s.1].left == left))
        };
        let both = signal(true) && signal(false);
        (both || plan.sections[section].dead_end) && !self.has_switch(section)
    }

    // ------------------------------------------------------------ routes

    fn find_routes(&mut self, plan: &Plan) {
        let mut found = vec![];
        let mut budget = MAX_STEPS;
        for (i, e) in self.edges.iter().enumerate() {
            for &(offset, signal, forward) in &e.signals {
                let walk = Walk {
                    step: (i, forward),
                    offset,
                    parts: vec![Part {
                        section: e.section,
                        lines: vec![vec![along(e.from, e.to, offset)]],
                        ..Part::default()
                    }],
                    previous: None,
                    pieces: vec![e.piece],
                    edges: vec![vec![]],
                    turn: None,
                };
                self.walk(walk, signal, &mut found, &mut budget);
            }
        }
        if budget == 0 {
            self.problems.push(Mistake {
                text: pick(
                    "the plan has too many possible routes, some are missing",
                    "plán má příliš mnoho možných cest, některé chybí",
                    "der Gleisplan hat zu viele mögliche Fahrstraßen, einige fehlen",
                )
                .into(),
                ..Mistake::default()
            });
        }
        let sees = |s: usize| plan.sections[s].sensor.is_some();
        let same = |a: &Route, b: &Route| {
            let switches = |r: &Route| -> BTreeSet<(u16, bool)> {
                r.parts.iter().flat_map(|p| p.switches.clone()).collect()
            };
            (a.signal, a.target) == (b.signal, b.target) && switches(a) == switches(b)
        };
        let (shunting, mut found): (Vec<Route>, Vec<Route>) =
            found.into_iter().partition(|r: &Route| r.shunting);
        for r in shunting {
            // without switches it would only come back to the same track, and the program
            // has to see that the whole train has left them
            let useful = r.parts.iter().any(|p| !p.switches.is_empty());
            let watched = r.parts.iter().all(|p| sees(p.section)) && r.beyond().all(&sees);
            let early = self.has_switch(r.target);
            // an ordinary route to a signal does not say that the train wants to come back
            let known = |x: &Route| same(x, &r) && (x.shunting || early || x.end_signal.is_none());
            if useful && watched && !found.iter().any(known) {
                found.push(Route { early, ..r });
            }
        }
        let back = self.ways_back(&found, plan);
        found.extend(back);
        // from where the train could not come back it must not go; on is not back
        let onward: BTreeSet<(usize, usize)> = found
            .iter()
            .filter(|r| !r.shunting)
            .map(|r| (r.start, r.parts[usize::from(r.approach)].section))
            .collect();
        found.retain(|r| {
            let beyond = &r.parts[r.parts.len() - 1].crossings;
            let back =
                |(from, first): &(usize, usize)| *from == r.target && !beyond.contains(first);
            !r.shunting || onward.iter().any(back)
        });
        found.sort_by_key(|r| (r.signal, r.target));
        debug_assert!(found.iter().all(|r| r.signal < plan.signals.len()));
        self.routes = found;
    }

    /// First signal valid for this direction beyond the given place.
    fn signal_ahead(&self, (edge, forward): Step, offset: Option<f64>) -> Option<(f64, usize)> {
        let ahead = |t: f64| match offset {
            None => true,
            Some(o) if forward => t > o + 1e-6,
            Some(o) => t < o - 1e-6,
        };
        let e = &self.edges[edge];
        let valid = e.signals.iter().filter(|s| s.2 == forward && ahead(s.0));
        let order = |t: f64| if forward { t } else { -t };
        valid
            .min_by(|a, b| order(a.0).total_cmp(&order(b.0)))
            .map(|s| (s.0, s.1))
    }

    fn walk(&self, mut w: Walk, signal: usize, found: &mut Vec<Route>, budget: &mut usize) {
        let mut offset = Some(w.offset);
        let whole = |f: &[Route]| f.iter().filter(|r| !r.shunting).count();
        loop {
            if *budget == 0 {
                return;
            }
            *budget -= 1;
            let (edge, forward) = w.step;
            let e = &self.edges[edge];
            let current = w.parts.len() - 1;
            w.edges[current].push(edge);
            let mut before = w.parts[..current].iter().zip(&w.edges);
            if before.any(|(p, used)| p.section == e.section && self.meets(edge, used)) {
                // the train would run into its own end
                return;
            }
            let part = &mut w.parts[current];
            part.crossings.extend(&e.crossings);
            let ahead = self.signal_ahead(w.step, offset.take());
            let stop = ahead.map_or(f64::from(u8::from(forward)), |a| a.0);
            if let Some(l) = part.lines.last_mut() {
                l.push(along(e.from, e.to, stop));
            }
            let passed = |t: f64| ahead.is_none() || if forward { t < stop } else { t > stop };
            let mut signals = e.signals.iter();
            if current > 0 && w.turn.is_none() && signals.any(|s| s.2 != forward && passed(s.0)) {
                w.turn = Some(current);
            }
            let node = &self.nodes[e.nodes[usize::from(forward)]];
            let next = self.next(w.step);
            // against the blades of a switch without a drive nobody knows where the train goes
            let against = node.switch.as_ref().is_some_and(|s| {
                s.stem == edge && self.undriven.contains(&s.address) && ahead.is_none()
            });
            if against {
                return self.finish_early(w.parts, signal, found);
            }
            if ahead.is_none() && node.switch.is_none() && node.edges.len() > 2 {
                w.parts[current]
                    .crossings
                    .extend(node.edges.iter().map(|&o| self.edges[o].section));
            }
            let onward = next.iter().map(|n| self.edges[n.0 .0].section);
            let onward: BTreeSet<usize> = onward.filter(|&s| s != e.section).collect();
            // in a section with switches nobody knows where the train ends, so it turns only
            // when it has left all of it
            let turned = w.turn.is_some_and(|k| {
                k == current || k + 1 == current && self.has_switch(w.parts[k].section)
            });
            // a signal in front of switches ends a track of a station, one on the line does not
            let line = ahead.is_none() || !onward.iter().any(|&s| self.has_switch(s));
            if turned && line && !onward.is_empty() {
                self.finish_behind(w.parts.clone(), signal, onward, found);
            }
            if let Some((_, end)) = ahead {
                return self.finish(w.parts, signal, Some(end), found);
            }
            if next.is_empty() {
                if node.edges.len() > 1 {
                    return self.finish_early(w.parts, signal, found);
                }
                // The drawing ends here, but the same section may continue
                // elsewhere, e.g. at the opposite edge of the plan.
                let copy = w
                    .previous
                    .and_then(|p| self.other_piece(p, e.section, &w.pieces));
                let Some(step) = copy else {
                    return self.finish(w.parts, signal, None, found);
                };
                w.pieces.push(self.edges[step.0].piece);
                w.parts[current].lines.push(vec![self.start_of(step)]);
                w.step = step;
                continue;
            }
            for (step, switch) in next {
                let mut x = w.clone();
                let mut early = None;
                if let Some((address, position)) = switch {
                    let all = x.parts.iter().flat_map(|p| &p.switches);
                    if all.clone().any(|s| s.0 == address && s.1 != position) {
                        continue;
                    }
                    let s = &mut x.parts[current].switches;
                    if !s.contains(&(address, position)) {
                        s.push((address, position));
                    }
                }
                x.step = step;
                let to = self.edges[step.0].section;
                if to != e.section {
                    let (now, before) = x.parts.split_last().expect("it has the start");
                    let mut before = before.iter().filter(|p| p.section == now.section);
                    if before.any(|p| dot(p.way(), now.way()) >= 0.0) {
                        // only a detour, a loop brings the train back the other way
                        continue;
                    }
                    let seen = x.previous.and_then(|p| {
                        let from = self.other_piece(p, e.section, &x.pieces)?;
                        self.pass(from, to, 0)
                    });
                    if let Some((line, end)) = seen {
                        x.parts[current].lines.push(line);
                        if end.is_some() {
                            self.finish(x.parts, signal, end, found);
                            continue;
                        }
                    }
                    let passes: Vec<usize> = (0..x.parts.len())
                        .filter(|&i| x.parts[i].section == to)
                        .collect();
                    // behind a return loop the train may pass the section once more
                    let again = match passes[..] {
                        [] => false,
                        [i] if i > 0 && x.parts[i].lines.len() == 1 => true,
                        _ => {
                            self.finish_early(x.parts, signal, found);
                            continue;
                        }
                    };
                    early = again.then(|| (x.parts.clone(), whole(found)));
                    x.previous = Some(e.section);
                    x.pieces = vec![self.edges[step.0].piece];
                    x.parts.push(Part {
                        section: to,
                        switches: switch.into_iter().collect(),
                        lines: vec![vec![self.start_of(step)]],
                        ..Part::default()
                    });
                    x.edges.push(vec![]);
                }
                // the offset only matters on the first edge
                x.offset = if step.1 { -1.0 } else { 2.0 };
                self.walk(x, signal, found, budget);
                if let Some((parts, _)) = early.filter(|e| e.1 == whole(found)) {
                    // it leads nowhere, so the route ends before it
                    self.finish_early(parts, signal, found);
                }
            }
            return;
        }
    }

    /// Does an edge touch or cross any of the others?
    fn meets(&self, edge: usize, others: &[usize]) -> bool {
        let e = &self.edges[edge];
        others.iter().map(|&o| &self.edges[o]).any(|o| {
            let shared = o.nodes.iter().any(|n| e.nodes.contains(n));
            shared || cross(e, o)
        })
    }

    fn start_of(&self, (edge, forward): Step) -> Point {
        let e = &self.edges[edge];
        if forward {
            e.from
        } else {
            e.to
        }
    }

    /// Entry from section `from` into a differently drawn piece of `section`.
    fn other_piece(&self, from: usize, section: usize, used: &[usize]) -> Option<Step> {
        self.edges
            .iter()
            .enumerate()
            .filter(|(_, e)| e.section == from)
            .flat_map(|(i, _)| [(i, true), (i, false)])
            .flat_map(|s| self.next(s))
            .map(|x| x.0)
            .find(|s| {
                let e = &self.edges[s.0];
                e.section == section && !used.contains(&e.piece)
            })
    }

    /// Passes a piece of a section up to section `to`: its track and the first
    /// signal on the way.
    fn pass(&self, step: Step, to: usize, depth: usize) -> Option<(Vec<Point>, Option<usize>)> {
        if depth > 50 {
            return None;
        }
        let end = self.signal_ahead(step, None);
        self.next(step).into_iter().find_map(|(next, _)| {
            let (mut line, signal) = if self.edges[next.0].section == to {
                (vec![self.start_of(next)], None)
            } else if self.edges[next.0].section == self.edges[step.0].section {
                self.pass(next, to, depth + 1)?
            } else {
                return None;
            };
            line.insert(0, self.start_of(step));
            Some((line, end.map(|e| e.1).or(signal)))
        })
    }

    fn finish(&self, parts: Vec<Part>, signal: usize, end: Option<usize>, out: &mut Vec<Route>) {
        let (last, others) = parts.split_last().expect("a route has its start");
        // the sensor could not tell the arrival from the end of the train in the first pass
        if others.is_empty() || others.iter().any(|p| p.section == last.section) {
            return;
        }
        let start = parts[0].section;
        let approach = !parts[0].switches.is_empty();
        let own: BTreeSet<usize> = parts.iter().map(|p| p.section).collect();
        let mut parts: Vec<Part> = parts
            .into_iter()
            .skip(usize::from(!approach))
            .map(|mut p| {
                p.crossings.retain(|c| !own.contains(c));
                p
            })
            .collect();
        parts.iter_mut().for_each(|p| p.switches.dedup());
        out.push(Route {
            signal,
            start,
            target: parts[parts.len() - 1].section,
            end_signal: end,
            approach,
            shunting: false,
            early: false,
            from_afar: false,
            flank: vec![],
            occupied: vec![],
            kept_free: vec![],
            needs_consent: false,
            parts,
        });
    }

    /// The train stops behind a signal for the opposite direction.
    fn finish_behind(
        &self,
        parts: Vec<Part>,
        signal: usize,
        beyond: BTreeSet<usize>,
        out: &mut Vec<Route>,
    ) {
        let known = out.len();
        self.finish(parts, signal, None, out);
        for r in &mut out[known..] {
            r.shunting = true;
            let own: Vec<usize> = r.parts.iter().map(|p| p.section).collect();
            let last = r.parts.last_mut().expect("a route has its end");
            last.crossings
                .extend(beyond.iter().filter(|s| !own.contains(s)));
        }
    }

    /// Routes for trains that have turned in the section behind the one with the signal, see
    /// `Route::from_afar`. They lead over all of it, past the signal and on.
    fn ways_back(&self, routes: &[Route], plan: &Plan) -> Vec<Route> {
        let mut out: Vec<Route> = vec![];
        for there in routes.iter().filter(|r| r.shunting && !r.early) {
            let [.., passed, _] = &there.parts[..] else {
                continue;
            };
            // the train must not pass a signal that stands in front of it already there
            let stopped =
                |r: &Route| r.start == there.target && r.parts[0].section == passed.section;
            if routes.iter().any(stopped) {
                continue;
            }
            let first = |r: &&Route| r.approach && r.start == passed.section;
            for on in routes.iter().filter(first) {
                let signal = &plan.signals[on.signal];
                let at = [signal.x, signal.y];
                let Some(place) = passed.position(at) else {
                    continue;
                };
                // against the first ride, and no switch may lie in front of the signal
                let against = dot(passed.way_at(at), on.parts[0].way_at(at)) < 0.0;
                let mut symbols = plan
                    .switches
                    .iter()
                    .filter(|v| passed.switches.iter().any(|s| s.0 == v.address))
                    .flat_map(|v| &v.symbols)
                    .filter_map(|m| passed.position([m.x, m.y]));
                let known = out.iter().any(|r| {
                    (r.signal, r.start, r.target) == (on.signal, there.target, on.target)
                        && r.parts[0].switches == on.parts[0].switches
                });
                if !against || known || symbols.any(|s| s > place) {
                    continue;
                }
                let mut route = on.clone();
                (route.start, route.approach, route.from_afar) = (there.target, false, true);
                let mut own: BTreeSet<usize> = route.parts.iter().map(|p| p.section).collect();
                own.insert(there.target);
                let part = &mut route.parts[0];
                part.crossings.extend(&passed.crossings);
                part.crossings.retain(|c| !own.contains(c));
                // from the end of the section to the signal and on without a break
                let to_signal = passed.backwards(passed.drawn_length() - place);
                let mut onward = std::mem::replace(&mut part.lines, to_signal).into_iter();
                if let (Some(line), Some(next)) = (part.lines.last_mut(), onward.next()) {
                    line.extend(next);
                }
                part.lines.extend(onward);
                out.push(route);
            }
        }
        out
    }

    /// No signal and no end of track: stop at the last section without switches.
    fn finish_early(&self, mut parts: Vec<Part>, signal: usize, out: &mut Vec<Route>) {
        while parts.len() > 1 && !parts[parts.len() - 1].switches.is_empty() {
            parts.pop();
        }
        self.finish(parts, signal, None, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{Section, Signal, Switch};

    /// Switches with their positions.
    type Positions = Vec<(u16, bool)>;
    /// (section, neighbors, switch positions); 0 = end of track.
    type Passage = (u16, [u16; 2], Positions);

    fn passages(t: &Tracks, plan: &Plan) -> BTreeSet<Passage> {
        fn follow(
            t: &Tracks,
            s: Step,
            mut sw: Positions,
            out: &mut Vec<(Option<usize>, Positions)>,
        ) {
            let next = t.next(s);
            if next.is_empty() {
                sw.sort();
                out.push((None, sw));
                return;
            }
            for (n, x) in next {
                let mut sw = sw.clone();
                if let Some(x) = x {
                    if sw.iter().any(|y| y.0 == x.0 && y.1 != x.1) {
                        continue;
                    }
                    if !sw.contains(&x) {
                        sw.push(x);
                    }
                }
                if t.edges[n.0].section == t.edges[s.0].section {
                    follow(t, n, sw, out);
                } else {
                    sw.sort();
                    out.push((Some(t.edges[n.0].section), sw));
                }
            }
        }
        let id = |s: usize| plan.sections[s].sensor.unwrap();
        let mut all = BTreeSet::new();
        for i in 0..t.edges.len() {
            for s in [(i, true), (i, false)] {
                for (n, _) in t.next(s) {
                    let (from, here) = (t.edges[i].section, t.edges[n.0].section);
                    if from == here {
                        continue;
                    }
                    let mut out = vec![];
                    follow(t, n, vec![], &mut out);
                    for (to, sw) in out {
                        if to.is_none() && !plan.sections[here].dead_end {
                            continue; // edge of the drawing
                        }
                        let mut sides = [id(from), to.map_or(0, id)];
                        sides.sort();
                        all.insert((id(here), sides, sw));
                    }
                }
            }
        }
        all
    }

    /// The drawing must give the passages listed in the test data.
    #[test]
    fn test_plan_matches_passages() {
        let plan = Plan::test();
        let t = Tracks::new(&plan);
        assert_eq!(t.problems, []);
        let mut listed: BTreeSet<Passage> =
            serde_json::from_str(include_str!("../tests/data/passages.json")).unwrap();
        // the list leaves out that a train can weave out of 34 over 33 and back
        listed.insert((33, [34, 34], vec![(208, false), (209, false)]));
        let drawn = passages(&t, &plan);
        let missing: Vec<_> = listed.difference(&drawn).collect();
        let extra: Vec<_> = drawn.difference(&listed).collect();
        assert!(
            missing.is_empty() && extra.is_empty(),
            "missing {missing:?}\nextra {extra:?}"
        );
    }

    fn describe(plan: &Plan, t: &Tracks, signal: &str) -> Vec<(Vec<u16>, Positions)> {
        let mut v: Vec<_> = t
            .routes
            .iter()
            .filter(|r| plan.signals[r.signal].name == signal && !r.shunting)
            .map(|r| {
                let ids = r.parts.iter().map(|p| plan.sections[p.section].sensor);
                let sw = r.parts.iter().flat_map(|p| p.switches.clone());
                (ids.map(Option::unwrap).collect(), sw.collect())
            })
            .collect();
        v.sort();
        v
    }

    /// Signals between the sections of a line let trains follow each other, and shunting to
    /// the line and back stays as it was.
    #[test]
    fn signals_on_the_line() {
        let before = Plan::signal_at_the_switch(8.0);
        let after = Plan::signals_on_the_line();
        let ways = |plan: &Plan, shunting: bool| -> BTreeSet<(String, u16, u16)> {
            let t = Tracks::new(plan);
            let sensor = |s: usize| plan.sections[s].sensor.unwrap();
            let all = t.routes.iter().filter(|r| r.shunting == shunting);
            let name = |r: &Route| plan.signals[r.signal].name.clone();
            all.map(|r| (name(r), sensor(r.start), sensor(r.target)))
                .collect()
        };
        assert_eq!(ways(&before, true), ways(&after, true));
        let (before, after) = (ways(&before, false), ways(&after, false));
        // from every section only to the next one, no longer over the whole line at once
        for (line, to) in [(29, 31), (31, 1), (32, 30), (24, 27), (28, 23)] {
            assert!(after.contains(&(format!("Line {line}"), line, to)));
            let ends = |ways: &BTreeSet<(String, u16, u16)>| {
                let there = ways.iter().filter(|w| w.2 == to && w.1 < 20);
                there.count()
            };
            assert_eq!(ends(&after), 0, "{to}");
            assert!(to == 31 || ends(&before) > 0, "{to}");
        }
        // back from shunting the train does not pass a signal that stands in front of it
        let plan = Plan::signals_on_the_line();
        let t = Tracks::new(&plan);
        let mut afar = t.routes.iter().filter(|r| r.from_afar);
        assert!(afar.all(|r| plan.sections[r.start].sensor == Some(32)));
    }

    /// A distant signal belongs to the first main signal ahead, over switches where the way
    /// is given and over the edge of the plan.
    #[test]
    fn main_signals_of_distant_ones() {
        use crate::plan::DistantSignal;
        let line = |n, a: Point, b: Point| section(n, vec![vec![a, b]]);
        let sections = vec![
            line(1, [0.0, 0.0], [100.0, 0.0]),
            line(2, [100.0, 0.0], [300.0, 0.0]),
        ];
        let mut p = plan(
            sections,
            vec![],
            vec![
                signal(80.0, 0.0, true),
                signal(120.0, 0.0, false),
                signal(200.0, 0.0, false),
                signal(250.0, 0.0, false),
            ],
        );
        p.signals[1].shunting = true;
        let at = |x, left| DistantSignal {
            x,
            left,
            ..DistantSignal::default()
        };
        p.distant_signals = vec![at(20.0, false), at(210.0, false), at(280.0, false)];
        p.distant_signals.push(at(270.0, true));
        let t = Tracks::new(&p);
        let main: Vec<_> = (0..4).map(|i| t.main_signal(i)).collect();
        assert_eq!(main, [Some(2), Some(3), None, Some(0)]);
        assert!(t.has_distant(&p, 2) && !t.has_distant(&p, 1));
        let alone: Vec<_> = t.problems.iter().filter_map(|m| m.item).collect();
        assert!(alone.contains(&("distant_signals", 2)), "{:?}", t.problems);
        p.distant_signals[0].repeats = true;
        assert!(!Tracks::new(&p).has_distant(&p, 2));

        // every place of the test plan from which the way to an entry signal is given
        let mut p = Plan::test();
        let lines: Vec<_> = p.sections.iter().flat_map(|u| u.lines.clone()).collect();
        for c in lines {
            let [x, y] = along(c[0], c[1], 0.5);
            for left in [false, true] {
                p.distant_signals.push(DistantSignal {
                    x,
                    y,
                    left,
                    ..DistantSignal::default()
                });
            }
        }
        let t = Tracks::new(&p);
        let found = (0..p.distant_signals.len()).filter_map(|i| t.main_signal(i));
        let found: BTreeSet<usize> = found.collect();
        assert!(found.len() > 10, "{found:?}");
        assert!(found
            .iter()
            .all(|&m| !p.signals[m].shunting && !p.signals[m].implied));
    }

    /// With the entry signal inside the section with the switch there are the same ways to
    /// shunt as with the signal in front of it, and new ones only for trains waiting there.
    #[test]
    fn shunting_past_a_signal_at_the_switch() {
        // signal, sensors of the start and the target, shunting
        type Way = (String, Option<u16>, Option<u16>, bool, Positions);
        let ways = |plan: &Plan| -> BTreeSet<Way> {
            let t = Tracks::new(plan);
            let sensor = |s: usize| plan.sections[s].sensor;
            let way = |r: &Route| {
                let switches = r.parts.iter().flat_map(|p| p.switches.clone()).collect();
                let name = plan.signals[r.signal].name.clone();
                (
                    name,
                    sensor(r.start),
                    sensor(r.target),
                    r.shunting,
                    switches,
                )
            };
            t.routes.iter().map(way).collect()
        };
        let (before, after) = (Plan::measured(), Plan::signal_at_the_switch(8.0));
        let (before, after) = (ways(&before), ways(&after));
        let entry = |s: Option<u16>| matches!(s, Some(31 | 32));
        let same = |w: &&Way| w.3 || entry(w.1);
        let kept: Vec<_> = before.iter().filter(same).collect();
        assert!(kept.iter().filter(|w| entry(w.2)).count() == 4 && kept.len() > 8);
        assert!(kept.iter().all(|w| after.contains(w)), "{kept:#?}");
        let waiting = |s: Option<u16>| matches!(s, Some(1 | 2));
        let new: Vec<_> = after.difference(&before).collect();
        assert!(new.iter().all(|w| waiting(w.1) || waiting(w.2)), "{new:#?}");
    }

    /// The section with the switch goes round a bend and may end even beyond its signal. The
    /// place of its end must not change the ways to shunt.
    #[test]
    fn shunting_round_a_bend() {
        let ways = |end: f64| {
            let around = vec![
                [380.0, 450.0],
                [220.0, 450.0],
                [200.0, 470.0],
                [200.0, 610.0],
                [220.0, 630.0],
                [end, 630.0],
            ];
            let mut points = switch(1, 370.0, 450.0);
            points.symbols[0].down = false;
            let p = plan(
                vec![
                    section(1, vec![vec![[380.0, 450.0], [500.0, 450.0]]]),
                    section(
                        2,
                        vec![vec![[380.0, 430.0], [390.0, 410.0], [500.0, 410.0]]],
                    ),
                    section(3, vec![around, vec![[370.0, 450.0], [380.0, 430.0]]]),
                    section(4, vec![vec![[end, 630.0], [900.0, 630.0]]]),
                    section(5, vec![vec![[900.0, 630.0], [1200.0, 630.0]]]),
                ],
                vec![points],
                vec![
                    signal(400.0, 450.0, true),
                    signal(400.0, 410.0, true),
                    signal(350.0, 450.0, false),
                ],
            );
            let t = Tracks::new(&p);
            let way = |r: &Route| (r.signal, r.start, r.target, r.shunting, r.from_afar);
            let early = t.routes.iter().filter(|r| r.early).count();
            assert_eq!(early, 2, "the same behind the switch only");
            let all = t.routes.iter().filter(|r| !r.early);
            all.map(way).collect::<BTreeSet<_>>()
        };
        let before = ways(300.0);
        // from both tracks behind the signal and back to both of them
        assert_eq!(before.iter().filter(|w| w.3).count(), 2, "{before:?}");
        assert_eq!(before.iter().filter(|w| w.4).count(), 2, "{before:?}");
        for end in [360.0, 550.0, 800.0] {
            assert_eq!(ways(end), before, "{end}");
        }
    }

    /// From every track of a station behind the signal in front of it, where the train
    /// can turn and come back to another track.
    #[test]
    fn shunting_routes() {
        let plan = Plan::test();
        let t = Tracks::new(&plan);
        let sensor = |s: usize| plan.sections[s].sensor.unwrap();
        let all = || t.routes.iter().filter(|r| r.shunting && !r.early);
        let from = |start: u16| -> BTreeSet<u16> {
            let mine = all().filter(|r| sensor(r.start) == start);
            mine.map(|r| sensor(r.target)).collect()
        };
        assert_eq!(from(7), BTreeSet::from([27, 28, 29, 30]));
        assert_eq!(from(3), BTreeSet::from([27, 28, 29, 30]));
        assert!(all().count() > 10);
        for r in all() {
            assert!(r.end_signal.is_none(), "it can only turn there");
            let last = &r.parts[r.parts.len() - 1];
            assert!(last.switches.is_empty() && r.parts.iter().any(|p| !p.switches.is_empty()));
            // the way back
            let left = plan.signals[r.signal].left;
            let mut back = t
                .routes
                .iter()
                .filter(|b| b.start == r.target && !b.shunting);
            assert!(back.any(|b| plan.signals[b.signal].left != left));
            // the train could run on into these
            assert!(r.beyond().count() > 0);
            assert!(r.beyond().all(|s| !r.parts.iter().any(|p| p.section == s)));
        }
        let ordinary = t.routes.iter().filter(|r| !r.shunting);
        assert!(ordinary.into_iter().all(|r| r.beyond().count() == 0));

        // by hand it has to be asked for
        let section = |s| plan.section_with(s).unwrap();
        let signal = all().find(|r| (sensor(r.start), sensor(r.target)) == (7, 30));
        let signal = signal.unwrap().signal;
        let by_hand = t.find(signal, section(30), false).unwrap();
        let through = |&r: &usize| !t.routes[r].shunting && t.routes[r].target != section(30);
        assert!(
            by_hand.iter().all(through),
            "the click chooses the route that leads through"
        );
        assert!(t.find(signal, section(30), true).is_ok());
        assert!(t.find(signal, section(1), true).is_err());
    }

    #[test]
    fn test_plan_routes() {
        let plan = Plan::test();
        let t = Tracks::new(&plan);
        let show = |s| describe(&plan, &t, s);
        // station to the line: up to the entry signal of the next station
        assert_eq!(
            show("Sig-1-C"),
            [(vec![1, 31, 29], vec![(205, true)])],
            "ends at Sig-3-F"
        );
        // entry to a station: every track it can reach
        let entry: Vec<u16> = show("Sig-3-F").iter().map(|r| r.0[r.0.len() - 1]).collect();
        assert_eq!(entry, [5, 6, 7, 3, 4]);
        // the line drawn at both edges of the plan is one track
        assert_eq!(
            show("Sig-1-G"),
            [(vec![25, 24, 27], vec![(206, true)])],
            "ends at Sig-3-H"
        );
        assert!(show("Sig-2-H").contains(&(
            vec![34, 27, 24],
            vec![(210, true), (209, true), (208, true)]
        )));
        assert!(show("Sig-3-D").contains(&(vec![25, 12], vec![(206, false)])));
        // start signal inside the section that also holds the switch
        assert_eq!(
            show("Sig-3-J"),
            [
                (vec![17, 20, 21], vec![(219, true), (220, true)]),
                (vec![17, 20, 22], vec![(219, true), (220, false)]),
                (vec![17, 39], vec![(219, false)]),
            ]
        );
        assert!(t
            .routes
            .iter()
            .all(|r| r.approach == (r.parts[0].section == r.start)));
        // around the return loop to the neighboring track, twice through the throat
        assert!(show("Sig-2-I").contains(&(
            vec![37, 40, 38, 37, 7],
            vec![(215, true), (214, true), (216, false), (216, false)]
        )));
        let twice = |r: &Route| (0..r.parts.len()).any(|i| r.earlier_pass(i).is_some());
        assert_eq!(t.routes.iter().filter(|r| twice(r)).count(), 1);
        // every signal leads somewhere
        for (i, n) in plan.signals.iter().enumerate() {
            assert!(t.routes.iter().any(|r| r.signal == i), "{}", n.name);
        }
    }

    #[test]
    fn target_selection() {
        let plan = Plan::test();
        let t = Tracks::new(&plan);
        let signal = |s: &str| plan.signals.iter().position(|n| n.name == s).unwrap();
        let section = |n: u16| {
            plan.sections
                .iter()
                .position(|u| u.sensor == Some(n))
                .unwrap()
        };
        let end = |s: &str, n: u16| {
            t.find(signal(s), section(n), false)
                .map(|r| plan.sections[t.routes[r[0]].target].sensor.unwrap())
        };
        assert_eq!(end("Sig-1-C", 29), Ok(29));
        assert_eq!(end("Sig-1-C", 31), Ok(29), "middle of the only route");
        assert!(end("Sig-3-F", 15).is_err(), "station throat is ambiguous");
        assert!(end("Sig-1-C", 11).is_err(), "behind the signal");
        assert!(end("Sig-1-C", 13).is_err(), "another line");
    }

    fn section(n: u16, lines: Vec<Vec<Point>>) -> Section {
        Section {
            sensor: Some(n),
            name: String::new(),
            lines,
            dead_end: false,
            slow: false,
            max_speed: None,
            length: None,
            free_delay: 0.0,
            station: String::new(),
        }
    }

    fn signal(x: f64, y: f64, left: bool) -> Signal {
        Signal {
            name: format!("{x}"),
            x,
            y,
            left,
            ..Signal::default()
        }
    }

    fn switch(address: u16, x: f64, y: f64) -> Switch {
        Switch {
            address,
            name: String::new(),
            symbols: vec![SwitchSymbol {
                x,
                y,
                right: true,
                down: true,
                slanted: false,
            }],
            sensors: vec![],
            feedback: Default::default(),
            inverted: false,
            speed: None,
            undriven: false,
        }
    }

    fn plan(sections: Vec<Section>, switches: Vec<Switch>, signals: Vec<Signal>) -> Plan {
        Plan {
            sections,
            switches,
            signals,
            ..Plan::default()
        }
    }

    /// A plan drawn by hand: ends a few points off, branch at another angle.
    #[test]
    fn hand_drawn_plan() {
        let p = plan(
            vec![
                section(1, vec![vec![[0.0, 100.0], [100.0, 100.0]]]),
                section(
                    2,
                    vec![
                        vec![[103.0, 101.0], [200.0, 100.0]],
                        vec![[130.0, 104.0], [170.0, 140.0]],
                    ],
                ),
                section(3, vec![vec![[200.0, 100.0], [300.0, 100.0]]]),
                section(4, vec![vec![[170.0, 140.0], [300.0, 140.0]]]),
            ],
            vec![switch(7, 128.0, 100.0)],
            vec![signal(80.0, 100.0, false), signal(250.0, 100.0, true)],
        );
        let t = Tracks::new(&p);
        assert_eq!(t.problems, []);
        assert_eq!(
            describe(&p, &t, "80"),
            [
                (vec![2, 3], vec![(7, true)]),
                (vec![2, 4], vec![(7, false)])
            ]
        );
        assert_eq!(
            describe(&p, &t, "250"),
            [(vec![2, 1], vec![(7, true)])],
            "back over the switch"
        );
    }

    /// Trains wait at the ends of tracks with sensors, but not in the throat with the switch.
    #[test]
    fn tracks_without_signals() {
        let mut p = plan(
            vec![
                section(1, vec![vec![[0.0, 100.0], [100.0, 100.0]]]),
                section(
                    2,
                    vec![
                        vec![[100.0, 100.0], [200.0, 100.0]],
                        vec![[130.0, 100.0], [170.0, 140.0]],
                    ],
                ),
                section(3, vec![vec![[200.0, 100.0], [300.0, 100.0]]]),
                section(4, vec![vec![[170.0, 140.0], [300.0, 140.0]]]),
            ],
            vec![switch(7, 130.0, 100.0)],
            vec![],
        );
        p.switches[0].sensors = vec![2];
        let check = |p: &Plan, first: &str| {
            let t = Tracks::new(p);
            assert_eq!(t.problems, []);
            assert_eq!(
                describe(p, &t, first),
                [
                    (vec![2, 3], vec![(7, true)]),
                    (vec![2, 4], vec![(7, false)])
                ]
            );
            assert_eq!(describe(p, &t, "3 ←"), [(vec![2, 1], vec![(7, true)])]);
            assert_eq!(describe(p, &t, "4 ←"), [(vec![2, 1], vec![(7, false)])]);
            assert_eq!(t.routes.len(), 4);
            let tracks: Vec<bool> = (0..4).map(|s| t.is_track(p, s)).collect();
            assert_eq!(tracks, [true, false, true, true]);
        };
        p = p.with_track_ends();
        check(&p, "1 →");
        // a drawn signal takes over its end of the track, and one among switches changes nothing
        p.signals = vec![signal(80.0, 100.0, false), signal(190.0, 100.0, true)];
        p.by_sections = true;
        p = p.with_track_ends();
        assert_eq!(p.signals.iter().filter(|s| s.implied).count(), 2);
        check(&p, "80");
        // the program keeps them to itself
        let stored = Plan::from_json(&p.json()).unwrap();
        assert_eq!((stored.signals.len(), stored.by_sections), (2, true));
        assert!(stored.same_tracks(&p));
        assert_eq!(stored.with_track_ends(), p);
        // both ends of a bent track look to the left, but trains have to tell them apart
        let bent = vec![[50.0, 0.0], [90.0, 0.0], [90.0, 80.0], [60.0, 80.0]];
        let p = plan(
            vec![
                section(1, vec![vec![[0.0, 0.0], [50.0, 0.0]]]),
                section(2, vec![bent]),
                section(3, vec![vec![[60.0, 80.0], [0.0, 80.0]]]),
            ],
            vec![],
            vec![],
        )
        .with_track_ends();
        let t = Tracks::new(&p);
        let sides = |name: &str| {
            (
                describe(&p, &t, name),
                p.signals.iter().find(|s| s.name == name),
            )
        };
        let (upper, lower) = (sides("2 ←"), sides("2 →"));
        assert_eq!(
            (upper.0, lower.0),
            (vec![(vec![1], vec![])], vec![(vec![3], vec![])])
        );
        assert_eq!((upper.1.unwrap().y, lower.1.unwrap().y), (0.0, 80.0));
        // where routes lead from a signal to a signal, nothing is added
        assert_eq!(Plan::test().with_track_ends(), Plan::test());
    }

    #[test]
    fn crossing_and_loop() {
        // two lines crossing on the level
        let p = plan(
            vec![
                section(1, vec![vec![[0.0, 0.0], [50.0, 0.0]]]),
                section(2, vec![vec![[50.0, 0.0], [150.0, 0.0]]]),
                section(3, vec![vec![[80.0, -40.0], [120.0, 40.0]]]),
            ],
            vec![],
            vec![signal(20.0, 0.0, false)],
        );
        let t = Tracks::new(&p);
        assert_eq!(t.routes.len(), 1);
        assert_eq!(t.routes[0].parts[0].crossings, BTreeSet::from([2]));
        // a circle with a single signal: the route must not bite its own tail
        let p = plan(
            vec![
                section(1, vec![vec![[0.0, 0.0], [100.0, 0.0]]]),
                section(
                    2,
                    vec![vec![
                        [100.0, 0.0],
                        [120.0, 20.0],
                        [120.0, 80.0],
                        [100.0, 100.0],
                    ]],
                ),
                section(
                    3,
                    vec![vec![
                        [100.0, 100.0],
                        [0.0, 100.0],
                        [-20.0, 80.0],
                        [-20.0, 20.0],
                        [0.0, 0.0],
                    ]],
                ),
            ],
            vec![],
            vec![signal(80.0, 0.0, false)],
        );
        let t = Tracks::new(&p);
        assert_eq!(describe(&p, &t, "80"), [(vec![2, 3], vec![])]);
    }

    /// The sensors of the test layout and of the example were entered by hand.
    #[test]
    fn section_of_a_switch() {
        for plan in [Plan::test(), crate::profiles::example()] {
            // a plan of an older version without them gets them when it is read
            let mut without = plan.clone();
            without.switches.iter_mut().for_each(|v| v.sensors.clear());
            let read = Plan::from_json(&serde_json::to_string(&without).unwrap()).unwrap();
            for (v, known) in read.switches.iter().zip(&plan.switches) {
                let mut known = known.sensors.clone();
                known.sort_unstable();
                assert_eq!(v.sensors, known, "{}", v.name);
            }
        }
    }

    /// Tracks drawn only to the edges of two switches, and nothing between the switches.
    #[test]
    fn switches_joined_by_their_legs() {
        let turned = |address, x, y, right, down| {
            let mut v = switch(address, x, y);
            v.symbols[0].right = right;
            v.symbols[0].down = down;
            v
        };
        let p = plan(
            vec![
                section(1, vec![vec![[200.0, 140.0], [420.0, 140.0]]]),
                section(2, vec![vec![[440.0, 140.0], [600.0, 140.0]]]),
                section(3, vec![vec![[200.0, 100.0], [400.0, 100.0]]]),
                section(4, vec![vec![[420.0, 100.0], [600.0, 100.0]]]),
            ],
            vec![
                turned(7, 430.0, 140.0, false, false),
                turned(8, 410.0, 100.0, true, true),
            ],
            vec![signal(220.0, 100.0, false), signal(580.0, 140.0, true)],
        );
        let t = Tracks::new(&p);
        assert_eq!(t.problems, []);
        let ends = |signal: &str| -> Vec<(u16, Positions)> {
            let all = describe(&p, &t, signal).into_iter();
            // a switch on the border of two sections belongs to both of them
            let once = |mut v: Positions| {
                v.dedup();
                v
            };
            all.map(|(s, v)| (s[s.len() - 1], once(v))).collect()
        };
        assert_eq!(
            ends("220"),
            [(2, vec![(8, false), (7, false)]), (4, vec![(8, true)])]
        );
        assert_eq!(
            ends("580"),
            [(1, vec![(7, true)]), (3, vec![(7, false), (8, false)])]
        );
    }

    /// Where tracks lie under the whole switches, nothing is added.
    #[test]
    fn drawn_legs_stay_as_they_are() {
        for p in [Plan::test(), crate::profiles::example()] {
            assert_eq!(bare_legs(&p), []);
        }
    }

    #[test]
    fn mistakes_are_reported() {
        let p = plan(
            vec![section(
                1,
                vec![
                    vec![[0.0, 0.0], [100.0, 0.0]],
                    vec![[50.0, 0.0], [70.0, 40.0]],
                ],
            )],
            vec![switch(5, 300.0, 0.0)],
            vec![signal(50.0, 200.0, false)],
        );
        let t = Tracks::new(&p);
        assert_eq!(t.problems.len(), 3, "{:?}", t.problems);
        assert!(t.routes.is_empty());
        assert!(Tracks::new(&plan(vec![], vec![], vec![])).routes.is_empty());
    }
}
