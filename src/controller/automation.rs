//! Automatic operation: drives trains by their timetables.
//!
//! A train moves only on train routes, set and guarded by the interlocking like
//! those made by hand. On top of that every train owns the section where it
//! stands, so nobody is sent there even if the train loses contact.
//!
//! A train may also be sent once to a chosen track, see `journeys.rs`. Its
//! destination is node 0 of its trip, as if it was going home by a timetable.
//!
//! Time here runs only while the trains can move and the sensors can be
//! trusted; a power cut or a pause therefore does not spoil any timing.

use crate::lang::pick;
use crate::tr;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;

use super::interlocking::{Check, Phase, RouteState};
use super::positions::{Arrival, Position, Restored, Spot};
use super::stations::{Consent, Next, Offered};
use super::{json_list, text_json, Controller};
use crate::deadlock::{Guard, Unit, Witness};
use crate::encode;
use crate::journey::{Journey, START};
use crate::loconet::{F0_F4, F5_F8};
use crate::plan::{Locomotive, Plan, Side, StopTrack, Train};
use crate::routes::{Part, Route};
use crate::trips::{Move, Node, Trip};

/// All times are in seconds.
const RETRY_STANDING: f64 = 1.0;
const RETRY_MOVING: f64 = 0.1;
/// A moving train stops if it does not get the next route within this time.
pub(super) const NO_ROUTE: f64 = 2.0;
/// The same if it has the route, but the switches are not ready yet.
const NOT_READY: f64 = 4.0;
/// From a clear signal to the departure from a station.
const DEPARTURE_DELAY: f64 = 6.0;
/// The same for a train that waits at a signal on its way.
const SIGNAL_DELAY: f64 = 4.0;
/// How long it usually takes to set a route.
const SETTING_TIME: f64 = 2.0;
/// Standstill before the train starts again, maybe in the other direction.
const STANDSTILL: f64 = 1.0;
/// How long after stopping the train may still roll on.
const ROLLING: f64 = 3.0;
const BRAKING: f64 = 1.0;
/// A train leaving a station speeds up this long after it reached the last section with
/// switches. Such a section often goes on far along the line.
const SPEED_UP: f64 = 5.0;
/// A train that no sensor reports must reach the next section within this time, below
/// `USUAL_SPEED` percent it has more. As long as its section reports it, the ride may take
/// any time: a line can be long.
const SECTION_TIMEOUT: f64 = 90.0;
const USUAL_SPEED: f64 = 40.0;
/// A train waiting longer than this has precedence.
const PRECEDENCE: f64 = 60.0;
/// A train waiting this long while nothing else moves may go on by a weaker check.
const NOTHING_MOVES: f64 = 10.0;
/// When a train has waited this long, the others do only what lets it go on.
const PATIENCE: f64 = 180.0;
/// How many times a route may fail before the train gives up.
const ATTEMPTS: u8 = 5;

/// Reason of the end of a ride which is no fault.
const TAKEN: &str = "taken";
/// A section beyond the end of a route must be occupied for so long, so that a flicker does
/// not stop a train that is still in front of it.
const OVERRUN: f64 = 1.0;
/// The section from which the train has come may flicker under its end while it leaves. Only when
/// it stays occupied for so long, the train goes back into it.
const GOES_BACK: f64 = 4.0;
/// A train that turns above a switch stops at the latest when it has passed this part of the
/// section, unless the switch is still not clear. Estimated from its speed before.
const FARTHEST: f64 = 0.6;
/// By now it would have to be in the next section, which is kept free for it.
const LAST_CHANCE: f64 = 1.2;
/// Reserve for the end of the train to clear the switch: seconds, and how many times longer it
/// may take when the lengths of the sections are known and when they are only drawn.
const CLEARING: f64 = 1.0;
/// A long train that turns by a time known from earlier rides may go so much further.
const FURTHER: f64 = 1.8;
/// How long a train may take to slow down from the line speed to the one in stations.
const SLOWING: f64 = 4.0;
const CLEARING_MEASURED: f64 = 1.3;
const CLEARING_DRAWN: f64 = 2.0;
/// A train that has stood for so long should have left the sections behind it. Its end may
/// still be there, but the detectors are asked, once.
const STILL_BEHIND: f64 = 8.0;
/// Reason of a fault after which the train is probably still in its last place.
const LOST: &str = "lost";

fn fault_text(why: &str) -> &str {
    match why {
        LOST => pick(
            "the connection to the command station failed during the ride",
            "za jízdy vypadlo spojení s centrálou",
            "die Verbindung zur Zentrale ist während der Fahrt ausgefallen",
        ),
        _ => why,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Stage {
    /// Waiting for the command station to assign the locomotive.
    Acquiring,
    Standing {
        until: f64,
    },
    /// Wants the next route.
    Asking {
        since: f64,
        next_try: f64,
        free_since: Option<f64>,
    },
    /// Back on a route on which it stood before the program was closed.
    Resuming,
    /// The route is being set.
    Setting {
        since: f64,
        ready: Option<f64>,
    },
    /// On the route; `since` = when it reached the latest section.
    Riding {
        since: f64,
        visited: usize,
    },
    /// On the track where it is to stop.
    Arriving {
        since: f64,
    },
    /// Finished at home; keeps its track.
    Parked,
    Faulty(String),
}

/// What a train was doing before the program was closed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Resumed {
    Waiting,
    Arriving(Arrival),
    Riding,
}

#[derive(Clone)]
pub(super) struct Run {
    pub address: u16,
    /// The timetable, or what stands for it on a journey.
    pub train: Train,
    pub(super) trip: Arc<Trip>,
    /// Sent once by the user; does not drive by its timetable.
    pub(super) journey: Option<Journey>,
    /// False = finishes as soon as it gets home.
    pub on: bool,
    /// Has to go once more, because it stands in the way of another train.
    pub(super) needed: bool,
    pub stage: Stage,
    /// Where the train is or where its latest route leads.
    pub(super) node: usize,
    /// The latest route: lock, node where it starts, move.
    pub(super) lock: u16,
    pub(super) last_move: (usize, usize),
    /// It has gone by this route. After a restart on a track only the place is known.
    rode: bool,
    /// Speed the train should have, as coded in LocoNet, and the last one sent.
    pub(super) speed: u8,
    pub(super) sent: Option<u8>,
    stopped: f64,
    /// Sections behind the train, owned until they are free.
    pub(super) leaving: Vec<usize>,
    /// Sections beyond the end of the route that were free when the train came.
    beyond: Vec<usize>,
    /// Sections on the other side of the track where it starts that were free then. It gets
    /// there only when it stands the other way round.
    opposite: Vec<usize>,
    /// The one of them from which Hradlo has brought it, see `Brought`.
    came_from: Option<usize>,
    /// Since when one of them has been occupied.
    backwards: Option<(usize, f64)>,
    /// While stopping it has rolled into the route that the user had set for it in advance.
    entered: bool,
    /// Sections through which it has gone and when it came there, until the first is free.
    trail: Vec<(usize, Instant)>,
    /// The end of its route has reported it only after a question.
    late: bool,
    /// The section on its way that has already been asked about.
    asked: Option<usize>,
    /// One of them that got occupied, and since when.
    over: Option<(usize, f64)>,
    /// It has disappeared from the sensors in front of the end of its route, so it stands.
    hidden: bool,
    /// And it was no bad contact.
    surely_hidden: bool,
    /// Sections where it may still be although their sensors do not tell. They stay owned
    /// until it is seen at the end of a route.
    unseen: Vec<usize>,
    /// Seconds in which it would pass the whole last section of its route at the station
    /// speed, by the time it needed for the sections before. None = not known.
    pace: Option<f64>,
    /// It has been moving since it entered the latest section, so its speed can be measured.
    steady: bool,
    /// Its speed on the route, since when, and the one before it.
    even: (u8, f64, u8),
    /// Since when nothing behind it has been occupied at the end of its route.
    tail: Option<f64>,
    /// It has stopped only after its end had cleared the switches there.
    clear: bool,
    /// When it came to its latest place.
    arrived: f64,
    pub(super) waiting: Option<f64>,
    /// Why it waits.
    reason: String,
    failures: u8,
    /// The locomotive was not controlled by the user before.
    pub(super) acquired: bool,
    /// Restored after the start of the program and has not started yet.
    pub(super) resumed: Option<Resumed>,
    /// Model time of the departure for which it waits, or of the last one.
    pub due: Option<f64>,
    /// By how many minutes of model time it left late.
    pub delay: u32,
    /// When it left the latest stop, None = not known after a restart.
    pub(super) left: Option<f64>,
    /// In a station under local operation, see `stations.rs`: the move prepared for it in
    /// advance, what the dispatcher has said to it, whether the user offers it to the next
    /// station, and tracks that he has given it in addition to the timetable.
    pub(super) next: Option<Next>,
    pub(super) consent: Option<Consent>,
    pub(super) offered: Option<Offered>,
    pub(super) extra: Vec<(usize, StopTrack)>,
}

/// How Hradlo has brought a train to the track where it stands, so its direction is sure until
/// somebody may have moved it. Not stored.
pub(super) struct Brought {
    track: usize,
    from: usize,
    /// Direction of the locomotive during the ride.
    forward: bool,
    /// The command station has already said that it stands.
    stood: bool,
}

#[derive(Default)]
pub(super) struct Automation {
    pub(super) brought: BTreeMap<u16, Brought>,
    pub(super) runs: BTreeMap<u16, Run>,
    /// Section -> train that stands there, is going there or has not left it yet.
    pub(super) owners: BTreeMap<usize, u16>,
    paused: Option<String>,
    clock: f64,
    pub(super) ticked: Option<Instant>,
    pub(super) guard: Guard,
    /// Seconds that a train needs from one stop to the next: address and their sensors.
    pub(super) rides: BTreeMap<(u16, u16, u16), f64>,
}

pub(super) fn coded(percent: f64) -> u8 {
    if percent <= 0.0 {
        return 0;
    }
    (percent * 1.26).round().clamp(1.0, 126.0) as u8 + 1
}

fn without_a_route(section: &str) -> String {
    tr!(
        "it entered section {section} without a route",
        "vjel do úseku {section} bez cesty",
        "der Zug ist ohne Fahrstraße in Abschnitt {section} eingefahren"
    )
}

/// Within this time a train going at the speed reaches the next section.
fn section_timeout(speed: u8) -> f64 {
    SECTION_TIMEOUT * (f64::from(coded(USUAL_SPEED)) / f64::from(speed.max(1))).max(1.0)
}

/// Would the train go the same way? Times and speeds may differ.
fn same_way(a: &Train, b: &Train) -> bool {
    let way = |t: &Train| -> Vec<_> {
        let stops = t.stops.iter();
        stops
            .map(|s| {
                let tracks: Vec<u16> = s.tracks.iter().map(|t| t.sensor).collect();
                (tracks, s.departure)
            })
            .collect()
    };
    a.forward == b.forward && way(a) == way(b)
}

impl Run {
    fn new(train: Train, trip: Arc<Trip>, clock: f64, acquired: bool) -> Self {
        Run {
            address: train.address,
            train,
            trip,
            journey: None,
            on: true,
            needed: false,
            stage: Stage::Acquiring,
            node: 0,
            lock: 0,
            last_move: (0, 0),
            rode: false,
            speed: 0,
            sent: None,
            stopped: clock,
            leaving: vec![],
            beyond: vec![],
            opposite: vec![],
            came_from: None,
            backwards: None,
            entered: false,
            trail: vec![],
            late: false,
            asked: None,
            over: None,
            hidden: false,
            surely_hidden: false,
            unseen: vec![],
            pace: None,
            steady: false,
            even: (0, 0.0, 0),
            tail: None,
            clear: true,
            arrived: clock,
            waiting: None,
            reason: String::new(),
            failures: 0,
            acquired,
            resumed: None,
            due: None,
            delay: 0,
            left: None,
            next: None,
            consent: None,
            offered: None,
            extra: vec![],
        }
    }

    pub fn place(&self) -> &Node {
        &self.trip.nodes[self.node]
    }

    /// Takes part in traffic.
    pub(super) fn active(&self) -> bool {
        !matches!(self.stage, Stage::Parked | Stage::Faulty(_))
    }

    /// Is it surely in its place and not moving?
    pub(super) fn stands(&self) -> bool {
        let still = matches!(
            self.stage,
            Stage::Acquiring | Stage::Standing { .. } | Stage::Asking { .. } | Stage::Parked
        );
        let resumed = self.resumed.is_none_or(|r| r == Resumed::Waiting);
        still && resumed && self.speed == 0
    }

    /// The node where the train was before its latest route.
    pub fn origin(&self) -> &Node {
        &self.trip.nodes[self.last_move.0]
    }

    /// Has it stood long enough not to roll any more?
    pub(super) fn has_stood(&self, clock: f64) -> bool {
        self.speed == 0 && (self.origin().standing || clock - self.stopped >= ROLLING)
    }

    fn stop(&mut self, clock: f64) {
        if self.speed > 0 {
            self.stopped = clock;
        }
        self.speed = 0;
        self.steady = false;
    }

    fn ask(&mut self, clock: f64) {
        self.stage = Stage::Asking {
            since: clock,
            next_try: clock,
            free_since: None,
        };
    }
}

impl Controller {
    // ------------------------------------------------------------ for the interlocking

    pub(super) fn train_name(&self, address: u16) -> String {
        self.plan.loco_name(address)
    }

    /// Train other than `who` that owns the section.
    pub(super) fn owned_by_other(&self, section: usize, who: Option<u16>) -> Option<u16> {
        let owner = self.auto.owners.get(&section).copied();
        owner.filter(|&o| Some(o) != who)
    }

    /// Is the locomotive driven automatically right now?
    pub(super) fn automated(&self, address: u16) -> bool {
        self.auto.runs.get(&address).is_some_and(Run::active)
    }

    // ------------------------------------------------------------ for the model time

    pub(super) fn auto_clock(&self) -> f64 {
        self.auto.clock
    }

    /// Time stands because the trains can not move.
    pub(super) fn time_held(&self) -> bool {
        self.auto.paused.is_some() || self.state.power == Some(false) || !self.state.connected
    }

    pub(super) fn active_runs(&self) -> impl Iterator<Item = &Run> {
        self.auto.runs.values().filter(|r| r.active())
    }

    pub(super) fn change_runs(&mut self, change: impl Fn(&Self, &mut Run)) {
        let mut runs = std::mem::take(&mut self.auto.runs);
        runs.values_mut().for_each(|r| change(self, r));
        self.auto.runs = runs;
    }

    // ------------------------------------------------------------ user commands

    pub(super) fn switch_train(
        &mut self,
        now: Instant,
        address: u16,
        on: bool,
        force: bool,
    ) -> Result<(), String> {
        self.can_drive(address)?;
        let name = self.train_name(address);
        if let Some(run) = self.auto.runs.get_mut(&address) {
            match run.stage {
                Stage::Faulty(_) => {
                    return Err(tr!(
                        "{name} has a fault. Check it and release its sections",
                        "{name} má poruchu. Zkontrolujte ho a uvolněte jeho úseky", "{name} hat eine Störung. Prüfen Sie den Zug und geben Sie seine Abschnitte frei"
                    ))
                }
                Stage::Parked if on => {}
                Stage::Parked => return Ok(()),
                _ if run.journey.is_some() => {
                    return match on {
                        true => Err(tr!(
                            "{name} is going somewhere else now. Start its timetable when it arrives",
                            "{name} teď jede jinam. Jízdní řád spusťte, až dojede", "{name} fährt gerade woandershin. Starten Sie den Fahrplan nach der Ankunft"
                        )),
                        false => Ok(()),
                    }
                }
                _ => {
                    run.on = on;
                    return Ok(());
                }
            }
        } else if !on {
            return Ok(());
        }
        let train = self.plan.trains.iter().find(|t| t.address == address);
        let train = train
            .ok_or_else(|| {
                tr!(
                    "{name} has no timetable",
                    "{name} nemá jízdní řád",
                    "{name} hat keinen Fahrplan"
                )
            })?
            .clone();
        let trip = Trip::new(&train, &self.plan, &self.tracks).map_err(|e| {
            tr!(
                "{name}: {e}. Correct the timetable",
                "{name}: {e}. Opravte jízdní řád",
                "{name}: {e}. Korrigieren Sie den Fahrplan"
            )
        })?;
        let home = &trip.nodes[0];
        // after a journey the program knows where the train is and how it is turned
        let sent = self.auto.runs.get(&address);
        if let Some(run) = sent.filter(|r| r.journey.is_some()) {
            let (place, start) = (run.place().section, home.section);
            if place != start {
                return Err(tr!(
                    "{name} stands on track {}, but its timetable starts from track {}. Send it \
                     there first",
                    "{name} stojí na koleji {}, ale podle jízdního řádu vyjíždí z koleje {}. \
                     Nejdřív ho tam pošlete", "{name} steht auf Gleis {}, der Fahrplan beginnt aber auf Gleis {}. Schicken Sie den Zug zuerst dorthin",
                    self.section_name(place),
                    self.section_name(start)
                ));
            }
        }
        let wanted = home.moves.first().map(|m| {
            let signal = self.tracks.routes[m.route].signal;
            self.plan.signals[signal].left == home.forward
        });
        let turned = self
            .faces_left(address, home.section)
            .is_some_and(|f| Some(f) != wanted);
        if turned && !force {
            return Err(tr!(
                "CONFIRM: {name} stands at home facing the other way than it leaves by its \
                 timetable. Turn it round on the track first",
                "CONFIRM: {name} stojí doma otočený opačně, než odjíždí podle jízdního řádu. \
                 Nejdřív ho na koleji otočte", "CONFIRM: {name} steht auf dem Heimatgleis andersherum, als der Zug nach dem Fahrplan abfährt. Drehen Sie ihn zuerst auf dem Gleis um"
            ));
        }
        self.ask_if_empty(home.section);
        self.ready_to_start(address, home.section)?;
        self.memory.facing.remove(&address);
        self.start_run(now, train, Arc::new(trip), None);
        Ok(())
    }

    /// The user wants to start a train from the track. If it looks empty, its message may
    /// have been lost and the second attempt will do.
    pub(super) fn ask_if_empty(&mut self, section: usize) {
        if let Some(sensor) = self.sensor(section).filter(|_| !self.occupied(section)) {
            self.ask_about(sensor, false);
        }
    }

    /// Can the train be started from the track by the program?
    pub(super) fn ready_to_start(&self, address: u16, section: usize) -> Result<(), String> {
        let (name, track) = (self.train_name(address), self.section_name(section));
        if self.state.power == Some(false) {
            return Err(tr!(
                "turn on the track power first",
                "nejdřív zapněte napájení kolejí",
                "schalten Sie zuerst die Gleisspannung ein"
            ));
        }
        if let Some(other) = self.owned_by_other(section, Some(address)) {
            return Err(tr!(
                "{track}: {} stands there",
                "{track}: stojí tam {}",
                "{track}: Dort steht {}",
                self.train_name(other)
            ));
        }
        // the end of the train may still hold the route by which it has come
        let own = self.route_train(section) == Some(address);
        if let Some(route) = self.route_over(section).filter(|_| !own) {
            return Err(tr!(
                "{track}: {route} leads there, cancel it first",
                "{track}: vede tam {route}, nejdřív ji zrušte",
                "{track}: {route} führt dorthin, lösen Sie sie zuerst auf"
            ));
        }
        if !self.occupied(section) {
            return Err(tr!(
                "{name} starts from track {track}, but the track is empty. Put it there",
                "{name} vyjíždí z koleje {track}, ale ta je prázdná. Postavte ho tam", "{name} beginnt auf Gleis {track}, das Gleis ist aber leer. Stellen Sie den Zug dorthin"
            ));
        }
        if self.throttles.get(&address).is_some_and(|t| t.speed > 0) {
            return Err(tr!(
                "{name} is moving, stop it first",
                "{name} jede, nejdřív ho zastavte",
                "{name} fährt, halten Sie den Zug zuerst an"
            ));
        }
        Ok(())
    }

    /// Takes over a checked train standing where its trip starts.
    pub(super) fn start_run(
        &mut self,
        now: Instant,
        train: Train,
        trip: Arc<Trip>,
        journey: Option<Journey>,
    ) {
        let address = train.address;
        let acquired = !self.throttles.contains_key(&address);
        if acquired {
            self.foreign.remove(&address);
            self.acquire(now, address, false);
        }
        let mut run = Run::new(train, trip, self.auto.clock, acquired);
        if journey.is_some() {
            (run.journey, run.on, run.node) = (journey, false, START);
        }
        let place = run.place().section;
        if let Some(before) = self.auto.runs.get(&address) {
            run.leaving = before.leaving.clone();
            run.leaving.retain(|&s| s != place);
        }
        self.auto.guard.renew(address);
        let leaving = &run.leaving;
        self.auto
            .owners
            .retain(|s, o| *o != address || leaving.contains(s));
        self.auto.owners.insert(place, address);
        self.auto.runs.insert(address, run);
        self.forget_positions(Some(address));
    }

    // ------------------------------------------------------------ after a restart

    /// Puts a train back where it was before the program was closed.
    pub(super) fn restore_train(
        &mut self,
        now: Instant,
        address: u16,
        r: Restored,
    ) -> Result<(), String> {
        self.can_drive(address)?;
        if self
            .auto
            .runs
            .get(&address)
            .is_some_and(|r| r.stage != Stage::Parked)
        {
            return Err(tr!(
                "it is already in automatic operation",
                "už je v automatickém provozu",
                "der Zug ist bereits im Automatikbetrieb"
            ));
        }
        if self.throttles.get(&address).is_some_and(|t| t.speed > 0) {
            return Err(tr!(
                "it is moving, stop it first",
                "jede, nejdřív ho zastavte",
                "der Zug fährt, halten Sie ihn zuerst an"
            ));
        }
        let acquired = !self.throttles.contains_key(&address);
        let mut run = Run::new(r.train, r.trip, self.auto.clock, acquired);
        run.journey = r.journey;
        run.extra = r.extra;
        run.on = r.on;
        run.due = r.due;
        let (node, resumed) = match r.spot {
            Spot::Node(n, None) => (n, Resumed::Waiting),
            Spot::Node(n, Some(arrival)) => (n, Resumed::Arriving(arrival)),
            Spot::Route(n, index, _) => {
                (run.last_move, run.rode) = ((n, index), true);
                (run.trip.nodes[n].moves[index].to, Resumed::Riding)
            }
        };
        run.node = node;
        run.resumed = Some(resumed);
        let target = run.place().section;
        if self.owned_by_other(target, Some(address)).is_some() || self.route_over(target).is_some()
        {
            let track = self.section_name(target);
            return Err(tr!(
                "{track} already belongs to another train or route",
                "{track} už patří jinému vlaku nebo cestě",
                "{track} gehört bereits zu einem anderen Zug oder einer anderen Fahrstraße"
            ));
        }
        if let Spot::Route(n, index, part) = r.spot {
            let route = run.trip.nodes[n].moves[index].route;
            run.lock = self.relock(now, route, address, part, &r.released)?;
            self.reserve(run.lock, &run.trip.nodes[n].moves[index].beyond);
        }
        if r.parked {
            run.stage = Stage::Parked;
            run.resumed = None;
            self.auto.owners.insert(target, address);
            self.auto.runs.insert(address, run);
            return Ok(());
        }
        run.beyond = self.sections_beyond(run.place());
        run.beyond.retain(|&s| !self.occupied(s));
        run.leaving = r.leaving;
        run.leaving.retain(|&s| {
            let sensor = self.sensor(s);
            s != target
                && self.owned_by_other(s, Some(address)).is_none()
                && self.route_train(s).is_none_or(|a| a == address)
                && sensor.is_some_and(|x| self.not_free(now, x).is_some())
        });
        self.auto.owners.retain(|_, o| *o != address);
        for &s in run.leaving.iter().chain([&target]) {
            self.auto.owners.insert(s, address);
        }
        if acquired {
            self.foreign.remove(&address);
            // after a lost connection the command station still considers it ours
            self.acquire(now, address, true);
        }
        self.auto.runs.insert(address, run);
        Ok(())
    }

    pub(super) fn witness(&self) -> [Witness; 2] {
        self.auto.guard.witness().clone()
    }

    /// Goes on with the witness from before the restart; `undone` = accepted
    /// moves on which their trains have not started.
    pub(super) fn resume_witness(
        &mut self,
        witness: [Witness; 2],
        undone: Vec<(u16, usize, usize)>,
    ) {
        let present: Vec<u16> = self.auto.runs.keys().copied().collect();
        self.auto.guard.resume(witness, &present);
        undone.into_iter().for_each(|s| self.auto.guard.undo(s));
    }

    /// Where the trains in traffic are now, to be found there after a restart.
    pub(super) fn live_positions(&self, before: &[Position], last: bool) -> Vec<Position> {
        let runs = self.auto.runs.values();
        runs.filter_map(|r| match &r.stage {
            Stage::Faulty(why) if why == LOST => {
                before.iter().find(|p| p.address == r.address).cloned()
            }
            Stage::Faulty(_) => None,
            // a journey that was called off leads nowhere
            _ if r.journey.as_ref().is_some_and(|j| j.points.is_empty()) => None,
            _ => Some(self.live_position(r, last)),
        })
        .collect()
    }

    fn live_position(&self, r: &Run, last: bool) -> Position {
        let on_route = matches!(
            r.stage,
            Stage::Setting { .. } | Stage::Riding { .. } | Stage::Resuming
        ) || r.resumed == Some(Resumed::Riding);
        let progress = self.lock_progress(r.lock).filter(|_| on_route);
        // at the end of the route the train is where the route leads
        let progress = progress.filter(|(route, _, at)| *at != Some(route.parts.len() - 1));
        let node = if progress.is_some() {
            r.origin()
        } else {
            r.place()
        };
        // it changes all the time, so it is known only if the program ends in order
        let moving = self
            .throttles
            .get(&r.address)
            .filter(|_| last && r.speed > 0);
        let arrival = |since: f64| {
            moving.map(|t| Arrival {
                seconds: self.auto.clock - since,
                forward: t.forward,
                speed: r.speed,
            })
        };
        let arriving = match (&r.stage, r.resumed) {
            (_, Some(Resumed::Arriving(arrival))) => Some(arrival),
            (
                Stage::Arriving { since }
                | Stage::Asking { since, .. }
                | Stage::Setting { since, .. },
                _,
            ) => arrival(*since),
            (Stage::Riding { .. }, _) if progress.is_none() => arrival(self.auto.clock),
            _ => None,
        };
        let mut leaving = r.leaving.clone();
        leaving.extend(self.tail(r.address, if progress.is_some() { r.lock } else { 0 }));
        let entered = progress.as_ref().is_none_or(|p| p.2.is_some());
        if entered && matches!(r.stage, Stage::Riding { visited: 0, .. }) {
            // it has just left, which `ride` has not noticed yet
            leaving.push(r.origin().section);
        }
        if progress.is_none() {
            leaving.retain(|&s| s != node.section);
        }
        let mut leaving: Vec<u16> = leaving.iter().filter_map(|&s| self.sensor(s)).collect();
        leaving.sort_unstable();
        leaving.dedup();
        Position {
            address: r.address,
            on: r.on,
            parked: r.stage == Stage::Parked,
            place: self.place(node),
            started: progress.is_some() && !matches!(r.stage, Stage::Setting { .. }),
            ride: progress.map(|(route, released, at)| self.ride_on(route, released, at)),
            arriving,
            leaving,
            due: r.due,
            journey: r.journey.clone(),
            extra: r.extra.clone(),
        }
    }

    /// Everybody finishes at home.
    pub(super) fn switch_trains_off(&mut self) {
        self.auto.runs.values_mut().for_each(|r| r.on = false);
    }

    /// Stops all automatic trains where they are. Their routes stay.
    pub(super) fn pause(&mut self, now: Instant, why: &str) {
        if self.auto.paused.is_some() || !self.auto.runs.values().any(Run::active) {
            return;
        }
        self.auto.paused = Some(why.into());
        self.notify(tr!(
            "Automatic operation paused: {why}",
            "Automatický provoz pozastaven: {why}",
            "Automatikbetrieb angehalten: {why}"
        ));
        self.drive_all(now);
    }

    pub(super) fn is_paused(&self) -> bool {
        self.auto.paused.is_some()
    }

    pub(super) fn resume(&mut self) -> Result<(), String> {
        if self.state.power == Some(false) {
            return Err(tr!(
                "turn on the track power first",
                "nejdřív zapněte napájení kolejí",
                "schalten Sie zuerst die Gleisspannung ein"
            ));
        }
        if self.auto.paused.take().is_some() {
            // whatever happened to the speeds in the meantime, send them again
            self.auto.runs.values_mut().for_each(|r| r.sent = None);
            self.notify(pick(
                "Automatic operation goes on",
                "Automatický provoz pokračuje",
                "Der Automatikbetrieb läuft weiter",
            ));
        }
        Ok(())
    }

    /// The user has checked a faulty or parked train; its sections are released.
    pub(super) fn clear_train(
        &mut self,
        now: Instant,
        address: u16,
        force: bool,
    ) -> Result<(), String> {
        let name = self.train_name(address);
        let Some(run) = self.auto.runs.get(&address) else {
            return Ok(());
        };
        if run.active() {
            return Err(tr!(
                "{name} is running, end its timetable first",
                "{name} jezdí, nejdřív mu ukončete jízdní řád",
                "{name} ist in Betrieb, beenden Sie zuerst den Fahrplan"
            ));
        }
        if !force {
            return Err(tr!(
                "CONFIRM: check that all of {name} stands on one track and that nothing is left \
                 on the line. Its sections will be released for other trains",
                "CONFIRM: zkontrolujte, že {name} stojí celý na jedné koleji a že na trati nic \
                 nezůstalo. Jeho úseky se uvolní pro ostatní vlaky", "CONFIRM: Prüfen Sie, dass {name} vollständig auf einem Gleis steht und nichts auf der Strecke geblieben ist. Die Abschnitte werden für andere Züge freigegeben"
            ));
        }
        self.forget_train(now, address);
        Ok(())
    }

    fn forget_train(&mut self, now: Instant, address: u16) {
        self.auto.runs.remove(&address);
        self.forget_arrival(address);
        self.auto.owners.retain(|_, o| *o != address);
        self.drop_train_routes(now, address, None);
    }

    /// The user wants to drive an automatic train by hand.
    pub(super) fn take_over(
        &mut self,
        now: Instant,
        address: u16,
        force: bool,
    ) -> Result<(), String> {
        let run = self.auto.runs.get(&address).filter(|r| r.active());
        let Some(mut run) = run.cloned() else {
            return Err(tr!(
                "{} does not run automatically",
                "{} nejezdí automaticky",
                "{} fährt nicht automatisch",
                self.train_name(address)
            ));
        };
        if self.before_journey(&run) {
            return self.cancel_journey(now, run, force);
        }
        self.halt(now, &mut run, TAKEN);
        self.auto.runs.insert(address, run);
        self.notify(tr!(
            "{}: manual control. The sections of the train stay locked until you release \
             them",
            "{}: ruční řízení. Úseky vlaku zůstávají zamčené, dokud je neuvolníte", "{}: Handsteuerung. Die Abschnitte des Zuges bleiben verschlossen, bis Sie sie freigeben",
            self.train_name(address)
        ));
        Ok(())
    }

    /// The user takes a parked locomotive elsewhere, so it does not keep its track.
    pub(super) fn driven_by_hand(&mut self, now: Instant, address: u16) {
        self.forget_positions(Some(address));
        self.forget_arrival(address);
        if self
            .auto
            .runs
            .get(&address)
            .is_some_and(|r| r.stage == Stage::Parked)
        {
            self.forget_train(now, address);
        }
    }

    /// Somebody has moved the locomotive, also one coupled to another.
    pub(super) fn forget_arrival(&mut self, address: u16) {
        let mut brought = std::mem::take(&mut self.auto.brought);
        brought.retain(|a, _| !self.members(*a).contains(&address));
        self.auto.brought = brought;
    }

    /// Ends the automatic operation without waiting for anything.
    pub fn end_automation(&mut self) {
        self.auto = Automation::default();
    }

    // ------------------------------------------------------------ changes of the plan

    /// Trains on the way can get new times and speeds, but not another way.
    /// Automatic trains are moving or may start at any moment.
    pub(super) fn automation_runs(&self) -> bool {
        self.auto.paused.is_none() && self.auto.runs.values().any(Run::active)
    }

    pub(super) fn can_change_trains(&self, new: &Plan) -> Result<(), String> {
        for run in self.auto.runs.values() {
            let name = self.train_name(run.address);
            let same = |t: &Train| t.address == run.address && same_way(t, &run.timetable());
            let gone = !new.locomotives.iter().any(|l| l.address == run.address);
            if run.active() && gone && run.journey.is_some() {
                return Err(tr!(
                    "{name} is moving now, it can be removed when it arrives",
                    "{name} zrovna jede, odebrat ho půjde, až dojede",
                    "{name} fährt gerade, der Zug kann nach der Ankunft entfernt werden"
                ));
            }
            if run.active() && run.journey.is_none() && (gone || !new.trains.iter().any(same)) {
                return Err(tr!(
                    "{name} is running now. You can change its stops after you end its timetable and it \
                     gets home",
                    "{name} zrovna jezdí. Zastávky mu změníte, až mu ukončíte jízdní řád a dojede domů", "{name} ist jetzt in Betrieb. Die Halte lassen sich ändern, wenn Sie den Fahrplan beendet haben und der Zug zu Hause angekommen ist"
                ));
            }
            if run.stage != Stage::Parked && !self.plan.same_tracks(new) {
                return Err(tr!(
                    "{name} is in automatic operation, the tracks can not be changed now",
                    "{name} je v automatickém provozu, koleje teď změnit nejde",
                    "{name} ist im Automatikbetrieb, die Gleise lassen sich jetzt nicht ändern"
                ));
            }
        }
        Ok(())
    }

    pub(super) fn trains_changed(&mut self, redrawn: bool) {
        let trains = &self.plan.trains;
        let (mut gone, mut shifted) = (vec![], vec![]);
        let departures = |t: &Train| -> (u16, Vec<Option<u16>>) {
            (t.every, t.stops.iter().map(|s| s.departs).collect())
        };
        for run in self.auto.runs.values_mut() {
            if run.journey.is_some() && !redrawn {
                let mut all = self.plan.locomotives.iter();
                if all.all(|l| l.address != run.address) {
                    gone.push(run.address);
                }
                continue;
            }
            let own = run.timetable();
            let same = |t: &&Train| t.address == run.address && same_way(t, &own);
            match trains.iter().find(same) {
                Some(t) if !redrawn => {
                    if departures(t) != departures(&run.train) {
                        shifted.push(run.address);
                    }
                    run.set_timetable(t.clone());
                }
                _ if matches!(run.stage, Stage::Faulty(_)) => {}
                _ => gone.push(run.address),
            }
        }
        if redrawn {
            self.auto.brought.clear();
        }
        for a in gone {
            self.auto.runs.remove(&a);
            self.auto.owners.retain(|_, o| *o != a);
        }
        self.change_runs(|z, run| {
            if shifted.contains(&run.address) {
                z.reschedule(run);
            }
        });
        self.auto.guard.reset();
        self.recognize_positions();
    }

    // ------------------------------------------------------------ connection

    /// Nobody watched the trains, so those on the way need a check by the user.
    pub(super) fn trains_lost(&mut self, now: Instant) {
        self.auto.brought.clear();
        for a in self.auto.runs.keys().copied().collect::<Vec<_>>() {
            let run = &self.auto.runs[&a];
            let on_way =
                run.speed > 0 || matches!(run.stage, Stage::Setting { .. } | Stage::Riding { .. });
            if run.active() && on_way {
                let mut run = run.clone();
                self.fault(now, &mut run, LOST);
                self.auto.runs.insert(a, run);
            }
        }
        self.pause(
            now,
            pick(
                "the connection to the command station failed",
                "výpadek spojení s centrálou",
                "die Verbindung zur Zentrale ist ausgefallen",
            ),
        );
    }

    // ------------------------------------------------------------ driving

    /// One step of all trains; call it at least several times a second.
    pub(super) fn drive_all(&mut self, now: Instant) {
        let ticked = self.auto.ticked.replace(now).unwrap_or(now);
        let held = self.auto.paused.is_some() || !self.detection_valid(now);
        if !held {
            let passed = now.saturating_duration_since(ticked).as_secs_f64();
            self.auto.clock += passed;
            self.clock.advance(passed);
            self.release_owned(now);
        }
        self.watch_brought();
        for a in self.auto.runs.keys().copied().collect::<Vec<_>>() {
            let mut run = self.auto.runs[&a].clone();
            if !held && !matches!(run.stage, Stage::Faulty(_)) {
                self.watch_trail(now, &mut run);
            }
            if !run.active() {
                self.auto.runs.insert(a, run);
                continue;
            }
            // after a lost connection the locomotive is being acquired again
            let ready = !self.has_whole(a) || self.owns_whole(a);
            if !held && (ready || run.stage == Stage::Acquiring) {
                self.step(now, &mut run);
            } else {
                // it stops, so nobody knows how far it gets in the meantime
                (run.steady, run.tail) = (false, None);
            }
            if run.active() {
                let speed = if held { 0 } else { run.speed };
                if run.even.0 != speed {
                    run.even = (speed, self.auto.clock, run.even.0);
                }
                if run.sent != Some(speed) && self.owns_whole(a) {
                    self.speed(now, a, speed);
                    run.sent = Some(speed);
                }
            }
            if run.stage == Stage::Parked && !self.auto.owners.values().any(|o| *o == a) {
                self.auto.runs.remove(&a);
            } else {
                self.auto.runs.insert(a, run);
            }
        }
    }

    /// A standing train that somebody moves, also by another throttle, may be turned round.
    fn watch_brought(&mut self) {
        // without power anybody may lift it from the track
        if self.state.power == Some(false) {
            return self.auto.brought.clear();
        }
        let mut brought = std::mem::take(&mut self.auto.brought);
        brought.retain(|a, b| {
            // other systems say nothing about a locomotive that Hradlo has released
            if self.state.bridged && !self.throttles.contains_key(a) {
                return false;
            }
            let own = self.members(*a);
            // a slot without an address may be anybody
            let mine = |x: Option<u16>| x.is_none_or(|x| own.contains(&x));
            let mut slots = self.state.slots.values();
            let moves = slots.any(|l| l.speed > 1 && mine(l.address));
            let keep = !(moves && b.stood);
            b.stood |= !moves;
            keep
        });
        self.auto.brought = brought;
    }

    /// Sections behind the trains are free for others once they are really empty.
    fn release_owned(&mut self, now: Instant) {
        for a in self.auto.runs.keys().copied().collect::<Vec<_>>() {
            let mut leaving = self.auto.runs[&a].leaving.clone();
            if leaving.is_empty() {
                continue;
            }
            leaving.retain(|&s| {
                let busy = self.sensor(s).and_then(|x| self.not_free(now, x)).is_some();
                if !busy {
                    self.auto.owners.remove(&s);
                }
                busy
            });
            self.auto.runs.entry(a).and_modify(|r| r.leaving = leaving);
        }
    }

    fn step(&mut self, now: Instant, run: &mut Run) {
        let clock = self.auto.clock;
        let (present, owned) = (self.has_whole(run.address), self.owns_whole(run.address));
        if run.stage != Stage::Acquiring && !present {
            return self.fault(
                now,
                run,
                pick(
                    "the command station gave its locomotive to another throttle",
                    "centrála jeho lokomotivu přidělila jinam",
                    "die Zentrale hat die Lok einem anderen Fahrregler gegeben",
                ),
            );
        }
        // a route that fails before the start is dealt with separately
        let setting = matches!(run.stage, Stage::Setting { .. });
        let except = [setting.then_some(run.lock), self.waiting_route(run)];
        if let Some(why) = self.failed_route(run.address, except) {
            return self.fault(now, run, &why);
        }
        match run.stage.clone() {
            Stage::Parked | Stage::Faulty(_) => {}
            Stage::Acquiring => match self.throttles.get_mut(&run.address).filter(|_| present) {
                Some(t) if owned => {
                    let slot = t.slot.unwrap_or_default();
                    let wanted = run.train.functions.iter().fold(0, |x, f| x | 1 << f);
                    t.functions |= wanted;
                    let changed = wanted | F0_F4 | F5_F8;
                    let (a, on) = (run.address, t.functions);
                    for z in encode::functions(slot, a, t.forward, on, changed) {
                        self.replace_queued(now, z, false);
                    }
                    match run.resumed.take() {
                        None | Some(Resumed::Waiting) => {
                            if run.due.is_none() || !run.place().standing {
                                self.set_due(run);
                            }
                            if self.until_due(run, run.place()) > 0.0 {
                                run.stage = Stage::Standing { until: clock };
                            } else {
                                run.ask(clock);
                            }
                        }
                        Some(Resumed::Riding) => run.stage = Stage::Resuming,
                        Some(Resumed::Arriving(a)) => {
                            // first it has to get all the way in
                            self.face(now, run.address, a.forward);
                            let usual = coded(run.train.station_speed.into());
                            run.speed = if a.speed > 0 { a.speed } else { usual };
                            let since = clock - a.seconds;
                            run.stage = if run.place().standing {
                                Stage::Arriving { since }
                            } else {
                                Stage::Asking {
                                    since,
                                    next_try: clock,
                                    free_since: None,
                                }
                            };
                        }
                    }
                }
                Some(_) => {}
                None if run.resumed.is_some() => {
                    self.fault(
                        now,
                        run,
                        pick(
                            "the locomotive could not be taken over",
                            "lokomotivu se nepodařilo převzít",
                            "die Lok konnte nicht übernommen werden",
                        ),
                    );
                }
                None => {
                    let name = self.train_name(run.address);
                    self.notify(tr!(
                        "{name} will not start: the locomotive could not be taken over. Try to take it \
                         over in the throttles", "{name} nevyjede: lokomotivu se nepodařilo převzít. Zkuste ji převzít v ovladačích", "{name} fährt nicht los: Die Lok konnte nicht übernommen werden. Versuchen Sie, sie bei den Fahrreglern zu übernehmen"
                    ));
                    // without its track the train is taken out, see `drive_all`
                    self.auto.owners.retain(|_, o| *o != run.address);
                    run.stage = Stage::Parked;
                }
            },
            Stage::Standing { until } => {
                self.check_overrun(now, run);
                // the route is set a bit sooner, so that the train leaves on time
                let sooner = DEPARTURE_DELAY + SETTING_TIME + f64::from(run.train.give_way);
                let due = self.until_due(run, run.place()) <= sooner;
                if clock >= until && due || run.node == 0 && !run.on {
                    run.ask(clock);
                }
            }
            Stage::Asking { .. } => self.ask(now, run),
            Stage::Resuming => match self.route_state(run.lock) {
                Some(r) if r.phase == Phase::Setting => {}
                Some(r) if r.phase == Phase::Passing => {
                    let forward = run.origin().moves[run.last_move.1].forward;
                    self.face(now, run.address, forward);
                    run.speed = coded(self.speed_at(run, r.current, r.arrived));
                    run.stage = Stage::Riding {
                        since: clock,
                        visited: r.visited,
                    };
                }
                // it is still in the section with the signal
                Some(r) if r.phase == Phase::Ready => self.depart(now, run),
                _ => self.fault(
                    now,
                    run,
                    pick(
                        "its route could not be restored",
                        "jeho cestu se nepodařilo obnovit",
                        "die Fahrstraße konnte nicht wiederhergestellt werden",
                    ),
                ),
            },
            Stage::Setting { .. } => self.await_route(now, run),
            Stage::Riding { .. } => self.ride(now, run),
            Stage::Arriving { since } => {
                self.check_overrun(now, run);
                if run.speed == 0 || !matches!(run.stage, Stage::Arriving { .. }) {
                    return;
                }
                if self.has_rolled(run.address) {
                    return self.stand(run);
                }
                let sensor = self.sensor(run.place().section);
                let stop = &run.train.stops[run.place().stop];
                let track = stop.tracks.iter().find(|t| Some(t.sensor) == sensor);
                let mut time = track.map_or(0.0, |t| t.time);
                if self.clearance(run).is_some() {
                    let pace = self.pace_at(run);
                    time = pace.map_or(time, |p| time.min(p * FARTHEST));
                }
                // the train covers about the same distance as if it stopped at once
                let braking = BRAKING.min(2.0 * time);
                let left = time + braking / 2.0 - (clock - since);
                run.tail = match self.reaches_into(run) {
                    None => run.tail.or(Some(clock)),
                    Some(_) => None,
                };
                run.clear = self.is_clear(run);
                if left <= braking && (self.on_switches(run) || !run.clear) {
                    let far = if self.known_before(run) {
                        FURTHER
                    } else {
                        LAST_CHANCE
                    };
                    let last_chance = self.pace_at(run).map_or(0.0, |p| p * far);
                    let long = match run.clear {
                        true => section_timeout(run.speed),
                        false => last_chance.min(section_timeout(run.speed)),
                    };
                    if clock - run.arrived > long {
                        return self.fault(now, run, &self.too_long(run, None));
                    }
                    run.speed = coded(run.train.station_speed.into());
                    run.stage = Stage::Arriving {
                        since: clock - (time - braking / 2.0),
                    };
                } else if left <= 0.0 {
                    self.stand(run);
                } else if left < braking {
                    let step = (left / braking * 4.0).ceil() - 0.5;
                    run.speed = coded(f64::from(run.train.station_speed) * step / 4.0);
                }
            }
        }
    }

    /// The train comes behind a signal only to turn there and its end has not left the
    /// switches yet.
    fn on_switches(&self, run: &Run) -> bool {
        self.beyond_signal(run).is_some() && self.reaches_into(run).is_some()
    }

    /// The train turns here and goes back over a switch that it has just passed: which part of
    /// this section its end has to clear first, see `Route::clearance`.
    fn clearance(&self, run: &Run) -> Option<f64> {
        let place = run.place();
        // nothing would stop it in front of a buffer stop
        let goes_on = |came: &Route| place.signal.is_some() || came.early;
        let came = self.last_route(run).filter(|_| place.standing);
        let (_, came) = came.filter(|(_, came)| goes_on(came))?;
        let turning = place.moves.iter().filter(|m| m.forward != place.forward);
        turning
            .filter_map(|m| came.clearance(&self.tracks.routes[m.route], &self.plan))
            .max_by(f64::total_cmp)
    }

    /// The route by which the train has come or is coming to its place, and its first node.
    fn last_route(&self, run: &Run) -> Option<(usize, &Route)> {
        let known = run.origin().moves.get(run.last_move.1);
        let known = known.filter(|m| m.to == run.node);
        // after a restart only the place is known
        let known = known.map(|m| (run.last_move.0, m));
        let (from, m) = known.or_else(|| run.trip.moves_to(run.node).next())?;
        Some((from, &self.tracks.routes[m.route]))
    }

    /// The last section of the latest route and the one before it, which tells the speed.
    /// None = the train started just in front of the last one.
    fn last_parts(&self, run: &Run) -> Option<(&Part, &Part)> {
        let (from, route) = self.last_route(run)?;
        let through = || {
            let (_, m) = run.trip.moves_to(from).next()?;
            let passes = !run.trip.nodes[from].standing;
            self.tracks.routes[m.route].parts.last().filter(|_| passes)
        };
        let before = route.part_before_last().or_else(through)?;
        Some((before, route.parts.last()?))
    }

    /// Has the end of the train cleared the switch in the section where it turns? The sensors
    /// can not tell, but its speed is known from the sections before.
    fn is_clear(&self, run: &Run) -> bool {
        let Some(part) = self.clearance(run) else {
            return true;
        };
        let parts = self.last_parts(run);
        let early = self.last_route(run).is_some_and(|(_, r)| r.early);
        if parts.is_none() && !early && self.pace_at(run).is_none() {
            // only the user knows how fast it is, from the stopping time
            return self.reaches_into(run).is_none();
        }
        let Some((pace, tail)) = self.pace_at(run).zip(run.tail) else {
            return false;
        };
        let known = |p: &Part| self.plan.sections[p.section].length.is_some();
        let measured = parts.is_some_and(|(before, last)| known(before) && known(last));
        let reserve = match measured || self.known_before(run) {
            true => CLEARING_MEASURED,
            false => CLEARING_DRAWN,
        };
        self.auto.clock - tail >= pace * part * reserve + CLEARING
    }

    /// Seconds in which it would pass the whole section where it is stopping: from the sections
    /// before, or on a journey from its earlier rides.
    fn pace_at(&self, run: &Run) -> Option<f64> {
        let earlier = || {
            let speed = run.train.station_speed;
            self.passing_time(run.address, run.place().section, speed)
        };
        run.pace
            .or_else(|| run.journey.as_ref().and_then(|_| earlier()))
    }

    /// It turns above a switch by the time of its earlier rides only.
    fn known_before(&self, run: &Run) -> bool {
        run.pace.is_none() && self.clearance(run).is_some() && self.pace_at(run).is_some()
    }

    /// The train has passed the whole section, which it entered at that time.
    fn note_pass(&mut self, run: &Run, section: usize, entered: f64) {
        let speed = run.train.station_speed;
        let (now, since, before) = run.even;
        // a new speed at the border of the section is seen only in the next step
        let even = now == coded(speed.into()) && since <= entered + 0.5;
        let Some(sensor) = self.sensor(section).filter(|_| even) else {
            return;
        };
        // it came faster and slowed down only inside
        let faster = (f64::from(before) / f64::from(now) - 1.0).max(0.0);
        let slowing = (SLOWING - (entered - since).max(0.0)).max(0.0);
        let seconds = self.auto.clock - entered + faster * slowing / 2.0;
        let records = &mut self.upkeep.service.locomotives;
        let record = records.entry(run.address).or_default();
        record.note_pass(sensor, speed, seconds);
        self.service_changed();
    }

    /// The same for a train that has passed the whole section, so its speed there is known.
    fn is_clear_beyond(&self, run: &Run) -> bool {
        let Some(part) = self.clearance(run).filter(|_| !run.clear) else {
            return true;
        };
        let clock = self.auto.clock;
        let passed = run.tail.map_or(0.0, |t| clock - t);
        passed >= (clock - run.arrived) * part * CLEARING_MEASURED
    }

    /// How long it would take to pass the last section of the route, when the one before it
    /// took so many seconds.
    fn pace_from(&self, run: &Run, seconds: f64) -> Option<f64> {
        let (before, last) = self.last_parts(run)?;
        let real = |p: &Part| self.plan.sections[p.section].length.map(f64::from);
        let ratio = match real(last).zip(real(before)) {
            Some((last, before)) => last / before,
            None => last.drawn_length() / before.drawn_length(),
        };
        let slower = f64::from(run.speed) / f64::from(coded(run.train.station_speed.into()));
        let pace = seconds * ratio * slower;
        (pace.is_finite() && pace > 0.0).then_some(pace)
    }

    /// Sections beyond the place where the train turns behind a signal, if it does.
    fn beyond_signal(&self, run: &Run) -> Option<Vec<usize>> {
        let place = run.place();
        // the home in a timetable has no signal in front of the train either
        if place.signal.is_some() || run.journey.is_none() && run.node == 0 {
            return None;
        }
        let mut all = self.tracks.routes.iter();
        let route = all.find(|r| r.shunting && r.target == place.section)?;
        Some(route.beyond().collect())
    }

    /// Why the train can not turn behind the signal. `over` = the section it has reached.
    fn too_long(&self, run: &Run, over: Option<usize>) -> String {
        let end = self.reaches_into(run);
        if end.is_none() && !run.clear {
            return tr!(
                "it can not turn on {}, the switch under it may not be free yet",
                "nemůže se otočit na {}, výhybka pod ním ještě nemusí být volná",
                "der Zug kann auf {} nicht wenden, die Weiche unter ihm ist vielleicht noch nicht frei",
                self.section_name(run.place().section)
            );
        }
        let end = self.section_name(end.unwrap_or(run.origin().section));
        match over.map(|s| self.section_name(s)) {
            Some(over) => tr!(
                "it can not turn here, it reaches from section {end} to section {over}",
                "nemůže se tu otočit, zasahuje od úseku {end} až do úseku {over}",
                "der Zug kann hier nicht wenden, er reicht von Abschnitt {end} bis Abschnitt {over}"
            ),
            None => tr!(
                "it can not turn here, section {end} behind it is still occupied",
                "nemůže se tu otočit, úsek {end} za ním je pořád obsazený",
                "der Zug kann hier nicht wenden, Abschnitt {end} hinter ihm ist noch besetzt"
            ),
        }
    }

    /// The train stands at its stop now.
    fn stand(&mut self, run: &mut Run) {
        let clock = self.auto.clock;
        run.stop(clock);
        // the user may have offered it to the next station already
        let here = self.station_at(&run.trip, run.node);
        let onwards = |c: &Consent| self.stations.is_local(here) && Some(c.station) != here;
        run.consent = run.consent.filter(onwards);
        self.reserve(run.lock, &BTreeSet::new());
        self.watch_behind(run);
        self.stops_rolling(run.address);
        self.note_ride(run);
        self.note_arrival(run);
        self.set_due(run);
        run.stage = Stage::Standing {
            until: clock + run.train.stops[run.place().stop].wait,
        };
    }

    fn note_arrival(&mut self, run: &Run) {
        let ridden = run.origin().moves.get(run.last_move.1);
        let ridden = ridden.filter(|m| run.rode && m.to == run.node);
        let brought = ridden.and_then(|m| {
            Some(Brought {
                track: run.place().section,
                from: self.before_last(run)?,
                forward: m.forward,
                stood: false,
            })
        });
        match brought {
            Some(b) => self.auto.brought.insert(run.address, b),
            None => self.auto.brought.remove(&run.address),
        };
    }

    /// The train may not stop in time on the track where it is.
    fn watch_behind(&mut self, run: &Run) {
        let signal = run.place().signal;
        let signal = signal.or_else(|| self.last_route(run).and_then(|r| r.1.end_signal));
        self.watch_rolling(run.address, run.place().section, signal);
    }

    // ------------------------------------------------------------ next route

    fn ask(&mut self, now: Instant, run: &mut Run) {
        let clock = self.auto.clock;
        let Stage::Asking {
            since,
            next_try,
            free_since,
        } = run.stage
        else {
            return;
        };
        if let Some(Next { index, lock }) = run.next.filter(|n| n.lock.is_some()) {
            // the user has set its route in advance
            let lock = lock.unwrap_or_default();
            let failed = |r: RouteState| r.phase == Phase::Broken;
            match self.route_state(lock).is_none_or(failed) {
                true => self.drop_next(now, run),
                false => return self.take_route(run, since, index, lock),
            }
        }
        if run.node == 0 && !run.on && clock >= next_try {
            // nobody can send a train on from the end of its journey
            run.needed = run.journey.is_none() && !self.may_rest(now, run.address);
            if !run.needed {
                return self.park(now, run);
            }
        }
        self.check_overrun(now, run);
        if !run.active() {
            return;
        }
        if run.speed > 0 && clock - since >= self.roll_in(run) {
            run.stop(clock);
        }
        if clock < next_try {
            return;
        }
        let stop = &run.train.stops[run.place().stop];
        let give_way = if run.place().standing && !stop.shunting() {
            f64::from(run.train.give_way)
        } else {
            0.0
        };
        let mut free = None;
        let by_hand = self.waits_for_the_user(run);
        let person = by_hand.is_some();
        match by_hand.map_or_else(|| self.next_route(now, run), Err) {
            Ok((index, check, witness)) => {
                let start = *free.insert(free_since.unwrap_or(clock));
                if clock - start >= give_way {
                    return self.grant(now, run, since, index, check, witness);
                }
                run.reason = tr!(
                    "it gives way to the others",
                    "dává přednost ostatním",
                    "der Zug lässt die anderen vor"
                );
            }
            Err(why) => {
                match person {
                    true => run.waiting = None,
                    false => drop(run.waiting.get_or_insert(clock)),
                }
                run.reason = why;
                if self.signal_time(run, run.place()) > 0.0 {
                    // it goes on to the signal, but no longer at line speed
                    run.speed = run.speed.min(coded(run.train.station_speed.into()));
                }
            }
        }
        let retry = if run.speed > 0 {
            RETRY_MOVING
        } else {
            RETRY_STANDING
        };
        run.stage = Stage::Asking {
            since,
            next_try: clock + retry,
            free_since: free,
        };
    }

    /// How long the train goes on in the section where it waits for a signal on its way.
    pub(super) fn roll_in(&self, run: &Run) -> f64 {
        let usual = self.rolling_time(run).max(NO_ROUTE);
        usual.max(self.signal_time(run, run.place()))
    }

    /// After how long the train stops at a signal on its way that lets trains go on up to it: the
    /// stopping time of the locomotive for that track, or the one for all from the signal.
    fn signal_time(&self, run: &Run, place: &Node) -> f64 {
        let signal = place.signal.filter(|_| !place.standing);
        let signal = signal.map(|s| &self.plan.signals[s]);
        let Some(signal) = signal.filter(|s| s.stops_after > 0.0) else {
            return 0.0;
        };
        let from = match signal.left {
            true => Side::Right,
            false => Side::Left,
        };
        let sensor = self.plan.sections[place.section].sensor;
        let own = || self.plan.drive(run.address)?.time(sensor?, from);
        own().unwrap_or(signal.stops_after)
    }

    /// The best route that can be set right now, or why there is none.
    fn next_route(
        &mut self,
        now: Instant,
        run: &Run,
    ) -> Result<(usize, Check, [Witness; 2]), String> {
        let mut refused: Option<String> = None;
        let late = self.waiting_too_long(run);
        let mut preferred: Option<Vec<(u16, BTreeSet<usize>)>> = None;
        for (i, m) in run.place().moves.iter().enumerate() {
            if let Some(why) = self.up_to_the_user(run, m) {
                refused.get_or_insert(why);
                continue;
            }
            let why = match self.move_possible(now, run, i) {
                Err(e) => e,
                Ok((c, w)) => {
                    let first = if late.is_empty() {
                        let longer = preferred.get_or_insert_with(|| self.waiting_longer(now, run));
                        let first = longer.iter().find(|p| !p.1.is_disjoint(&m.sections));
                        first.map(|p| p.0)
                    } else {
                        let (units, _, obstacles) = self.situation(now);
                        let guard = &mut self.auto.guard;
                        guard.delays(&units, &obstacles, &late, run.address, i)
                    };
                    match first {
                        None => return Ok((i, c, w)),
                        Some(first) => {
                            tr!(
                                "{} goes first, it has been waiting for long",
                                "přednost má {}, čeká už dlouho",
                                "{} fährt zuerst, der Zug wartet schon lange",
                                self.train_name(first)
                            )
                        }
                    }
                }
            };
            refused.get_or_insert(why);
        }
        Err(refused.unwrap_or_default())
    }

    /// Can the train make the move now without any doubts and without blocking the others?
    pub(super) fn move_possible(
        &mut self,
        now: Instant,
        run: &Run,
        index: usize,
    ) -> Result<(Check, [Witness; 2]), String> {
        let check = self.passable(now, run, &run.place().moves[index])?;
        if !check.doubts.is_empty() {
            return Err(check.doubts.join("; "));
        }
        match self.keeps_moving(now, run.address, index) {
            // better to wait here than somewhere on the way
            None if self.before_journey(run) => Err(self.way_blocked(now, run)),
            None => Err(tr!(
                "the other trains could block each other",
                "ostatní vlaky by se mohly zablokovat",
                "die anderen Züge könnten sich gegenseitig blockieren"
            )),
            Some(w) => Ok((check, w)),
        }
    }

    /// Is the way free, and is it safe to set it with regard to where the train stands?
    pub(super) fn passable(&self, now: Instant, run: &Run, m: &Move) -> Result<Check, String> {
        let behind = self.behind(run).first().copied();
        let unseen = run.unseen.first().copied();
        let mut route = Cow::Borrowed(&self.tracks.routes[m.route]);
        if !m.beyond.is_empty() {
            let last = route.to_mut().parts.last_mut();
            last.into_iter().for_each(|p| p.crossings.extend(&m.beyond));
        }
        let turns = run.place().standing && m.forward != run.place().forward;
        let check = self.check(now, &route, Some(run.address))?;
        if let Some(why) = m.beyond.iter().find_map(|&s| self.track_closed(s)) {
            return Err(why);
        }
        if turns && !run.clear {
            return Err(self.too_long(run, None));
        }
        if behind.is_some() && turns
            || behind.or(unseen).is_some() && self.moves_switch_behind(&route)
        {
            let track = self.section_name(behind.or(unseen).unwrap_or_default());
            return Err(tr!(
                "the switches behind it can be moved only after it leaves section {track}",
                "výhybky za ním se můžou přestavit, až uvolní úsek {track}", "die Weichen hinter dem Zug lassen sich erst stellen, wenn er Abschnitt {track} verlassen hat"
            ));
        }
        if check.target_occupied {
            return Err(tr!(
                "{} is occupied",
                "{} je obsazený",
                "{} ist besetzt",
                self.section_name(route.target)
            ));
        }
        Ok(check)
    }

    /// Sections where the end of the train stays while it waits on its way for another route.
    /// Another train may want to wait there, behind this one.
    fn end_of(&self, run: &Run) -> BTreeSet<usize> {
        if run.place().standing {
            return BTreeSet::new();
        }
        let known = run.origin().moves.get(run.last_move.1);
        let Some(m) = known.filter(|m| m.to == run.node) else {
            // after a restart only its place is known
            return run.leaving.iter().chain(&run.unseen).copied().collect();
        };
        // the sections further behind will be free in a moment, as the guard has counted on
        let coming = matches!(run.stage, Stage::Setting { .. } | Stage::Riding { .. });
        let mine = Some(run.address);
        let held =
            self.auto.owners.get(&m.behind).copied() == mine || self.route_train(m.behind) == mine;
        (coming || held).then_some(m.behind).into_iter().collect()
    }

    /// Trains in traffic, parked trains, and sections closed for everybody.
    pub(super) fn situation(&self, now: Instant) -> (Vec<Unit>, Vec<Unit>, BTreeSet<usize>) {
        let mut units = vec![];
        let mut parked = vec![];
        for run in self.auto.runs.values() {
            // where it gets by the move prepared for it, if there is one
            let ahead = run.next.map(|n| &run.place().moves[n.index]);
            let unit = Unit {
                id: run.address,
                trip: run.trip.clone(),
                node: ahead.map_or(run.node, |m| m.to),
                // even a train switched off makes way before it is parked
                may_leave: true,
                waits_at: run.journey.is_some().then_some(START),
                tail: match ahead {
                    Some(m) if run.trip.nodes[m.to].standing => BTreeSet::new(),
                    Some(m) => BTreeSet::from([m.behind]),
                    None => self.end_of(run),
                },
            };
            match run.stage {
                Stage::Faulty(_) => {}
                Stage::Parked => parked.push(unit),
                _ => units.push(unit),
            }
        }
        let obstacles = (0..self.plan.sections.len())
            .filter(|&s| self.tracks.section(s) == Some(s))
            .filter(|&s| {
                if self.track_closed(s).is_some() {
                    return true;
                }
                let user = self.auto.owners.get(&s).copied();
                match user.or(self.route_train(s)) {
                    // a parked train will release everything but its track
                    Some(a) => self.auto.runs.get(&a).is_none_or(|r| match r.stage {
                        Stage::Faulty(_) => true,
                        Stage::Parked => r.place().section == s,
                        _ => false,
                    }),
                    None => {
                        self.route_over(s).is_some() && !self.set_by_dispatcher(s)
                            || self
                                .sensor(s)
                                .is_some_and(|x| self.not_free(now, x).is_some())
                    }
                }
            })
            .collect();
        (units, parked, obstacles)
    }

    fn may_rest(&mut self, now: Instant, address: u16) -> bool {
        let (units, _, obstacles) = self.situation(now);
        self.auto.guard.may_rest(&units, &obstacles, address)
    }

    /// Checks that all trains can still get home after the move.
    pub(super) fn keeps_moving(
        &mut self,
        now: Instant,
        address: u16,
        index: usize,
    ) -> Option<[Witness; 2]> {
        let (mut units, mut parked, mut obstacles) = self.situation(now);
        let guard = &mut self.auto.guard;
        let current = guard.check(0, &units, &obstacles, address, index)?;
        // and the same as if the user switched all trains on
        for u in &parked {
            obstacles.remove(&u.trip.nodes[0].section);
        }
        units.append(&mut parked);
        let all = match guard.check(1, &units, &obstacles, address, index) {
            Some(all) => all,
            // From section to section there are so many possibilities that the search may give
            // up. When nothing moves any more, the trains in traffic are what matters.
            None if self.plan.by_sections && self.everything_waits(address) => {
                self.auto.guard.witness()[1].clone()
            }
            None => return None,
        };
        Some([current, all])
    }

    /// The train has been waiting for a while and no other one is moving either.
    fn everything_waits(&self, address: u16) -> bool {
        let runs = &self.auto.runs;
        let since = runs.get(&address).and_then(|r| r.waiting);
        since.is_some_and(|w| self.auto.clock - w >= NOTHING_MOVES)
            && runs.values().all(|r| !r.active() || r.stands())
    }

    /// Trains that have waited long and only need others to pass, with the
    /// sections they need. Their way must not be taken again.
    fn waiting_longer(&mut self, now: Instant, run: &Run) -> Vec<(u16, BTreeSet<usize>)> {
        let clock = self.auto.clock;
        let longer = |r: &&Run| {
            let since = r.waiting.unwrap_or(clock);
            r.address != run.address
                && r.active()
                && r.next.is_none()
                && clock - since >= PRECEDENCE
                && run.waiting.is_none_or(|w| w > since)
        };
        let waiting: Vec<Run> = self.auto.runs.values().filter(longer).cloned().collect();
        let mut out = vec![];
        for r in waiting {
            for (i, m) in r.place().moves.iter().enumerate() {
                let passing = |&s: &usize| {
                    let user = self.auto.owners.get(&s).copied().or(self.route_train(s));
                    match user {
                        None => {
                            self.route_over(s).is_none()
                                && self
                                    .sensor(s)
                                    .is_none_or(|x| self.not_free(now, x).is_none())
                        }
                        Some(a) => {
                            let other = self.auto.runs.get(&a);
                            other.is_some_and(|o| o.active() && o.place().section != s)
                        }
                    }
                };
                if m.sections.iter().all(passing) && self.keeps_moving(now, r.address, i).is_some()
                {
                    out.push((r.address, m.sections.clone()));
                    break;
                }
            }
        }
        out
    }

    /// Other trains on their way that have waited very long, the longest first. One that
    /// waits at home does not count, it is there already and the others may go.
    ///
    /// By themselves the others would never let such a train go when it needs more of
    /// them to stay away for a while: each starts another round as soon as it is at
    /// home. So for some time all of them go only in the order in which the guard knows
    /// that everybody arrives, see `Guard::delays`.
    fn waiting_too_long(&self, run: &Run) -> Vec<u16> {
        let clock = self.auto.clock;
        let over = |r: &Run| r.waiting.map(|w| clock - w - PATIENCE);
        let mut late: Vec<(f64, u16)> = (self.auto.runs.values())
            .filter(|r| r.active() && r.node != 0 && r.address != run.address)
            .filter_map(|r| Some((over(r).filter(|&x| x >= 0.0)?, r.address)))
            .collect();
        late.sort_by(|a, b| b.0.total_cmp(&a.0));
        // not for ever, it may be waiting for something else than trains
        match late.first() {
            Some(longest) if longest.0 % (2.0 * PATIENCE) < PATIENCE => {
                late.into_iter().map(|l| l.1).collect()
            }
            _ => vec![],
        }
    }

    fn grant(
        &mut self,
        now: Instant,
        run: &mut Run,
        since: f64,
        index: usize,
        check: Check,
        witness: [Witness; 2],
    ) {
        let m = run.place().moves[index].clone();
        self.auto.guard.accept(witness);
        let lock = self.lock(now, m.route, check, Some(run.address));
        self.reserve(lock, &m.beyond);
        self.take_route(run, since, index, lock);
    }

    /// The train goes on by a route that belongs to it.
    fn take_route(&mut self, run: &mut Run, since: f64, index: usize, lock: u16) {
        self.entered_station(run, index);
        run.next = None;
        run.lock = lock;
        run.last_move = (run.node, index);
        run.node = run.place().moves[index].to;
        let target = run.place().section;
        run.leaving.retain(|&s| s != target);
        run.unseen.retain(|&s| s != target);
        self.auto.owners.insert(target, run.address);
        run.waiting = None;
        run.reason.clear();
        run.stage = Stage::Setting { since, ready: None };
    }

    // ------------------------------------------------------------ on the route

    fn await_route(&mut self, now: Instant, run: &mut Run) {
        let clock = self.auto.clock;
        let Stage::Setting { since, ready } = run.stage else {
            return;
        };
        if run.last_move.0 == 0 && !run.on && !run.needed {
            // switched off again before it left home
            return self.give_back(now, run);
        }
        let rolling = run.speed > 0 || clock - run.stopped < ROLLING && !run.origin().standing;
        let state = self.route_state(run.lock).map(|r| match r.phase {
            // nobody else can be there, and it still waits for its departure
            Phase::Passing if run.entered => (Phase::Ready, r.why),
            phase => (phase, r.why),
        });
        match state {
            Some((Phase::Setting, _)) => {
                let limit = self.signal_time(run, run.origin()).max(NOT_READY);
                if run.speed > 0 && clock - since >= limit {
                    run.stop(clock);
                }
            }
            Some((Phase::Ready, _)) if run.speed > 0 => self.depart(now, run),
            Some((Phase::Ready, _)) => {
                let ready = ready.unwrap_or(clock);
                let stop = &run.train.stops[run.origin().stop];
                let delay = match run.origin().standing {
                    _ if stop.shunting() => 0.0,
                    true => DEPARTURE_DELAY,
                    false => SIGNAL_DELAY,
                };
                run.stage = Stage::Setting {
                    since,
                    ready: Some(ready),
                };
                let due = !self.clock.running || self.until_due(run, run.origin()) <= 0.0;
                if due && clock - ready >= delay && clock - run.stopped >= STANDSTILL {
                    self.depart(now, run);
                }
            }
            Some((Phase::Broken, why)) if !rolling => {
                // something got in the way before the train started; try again later
                run.failures += 1;
                if run.failures >= ATTEMPTS {
                    return self.fault(now, run, &why);
                }
                let name = self.train_name(run.address);
                self.notify(tr!(
                    "{name} keeps waiting, the route was not set: {why}",
                    "{name} čeká dál, cesta se nepostavila: {why}",
                    "{name} wartet weiter, die Fahrstraße wurde nicht eingestellt: {why}"
                ));
                self.give_back(now, run);
            }
            Some((Phase::Broken, why)) => self.fault(now, run, &why),
            // the train itself has just rolled into its own route
            Some((Phase::Passing, _)) if rolling => self.depart(now, run),
            _ => self.fault(
                now,
                run,
                pick(
                    "something else has entered its route",
                    "do jeho cesty vjelo něco jiného",
                    "etwas anderes ist in die Fahrstraße eingefahren",
                ),
            ),
        }
    }

    /// Returns a route on which the train has not started yet.
    pub(super) fn give_back(&mut self, now: Instant, run: &mut Run) {
        self.drop_train_routes(now, run.address, Some(run.lock));
        self.auto.owners.remove(&run.place().section);
        let (from, index) = run.last_move;
        self.auto.guard.undo((run.address, from, index));
        run.node = from;
        self.auto.owners.insert(run.place().section, run.address);
        run.stage = Stage::Asking {
            since: self.auto.clock,
            next_try: self.auto.clock + RETRY_STANDING,
            free_since: None,
        };
    }

    /// Sets the direction of a standing locomotive.
    fn face(&mut self, now: Instant, address: u16, forward: bool) {
        let own = self.throttles.get(&address).map(|t| t.forward);
        if own.is_some_and(|f| f != forward) {
            self.turn(now, address, forward);
        }
    }

    fn depart(&mut self, now: Instant, run: &mut Run) {
        let forward = run.origin().moves[run.last_move.1].forward;
        run.rode = true;
        self.face(now, run.address, forward);
        self.note_delay(run);
        if run.origin().standing {
            run.left = Some(self.auto.clock);
        }
        if run.origin().standing || run.speed == 0 {
            run.speed = coded(run.train.station_speed.into());
        }
        run.failures = 0;
        run.needed = false;
        (run.over, run.hidden) = (None, false);
        (run.pace, run.tail) = (None, None);
        run.clear = self.clearance(run).is_none();
        run.beyond = self.ahead_of(run);
        run.beyond.retain(|&s| !self.occupied(s));
        run.opposite = match run.origin().standing {
            true => self.opposite_to(run),
            false => vec![],
        };
        let start = run.origin().section;
        let brought = self.auto.brought.remove(&run.address);
        let brought = brought.filter(|b| b.track == start && b.forward == forward);
        run.came_from = brought.map(|b| b.from);
        // the others have to be seen first
        run.opposite.sort_by_key(|s| run.came_from == Some(*s));
        (run.backwards, run.asked, run.late) = (None, None, false);
        run.entered = false;
        if run.trail.last().is_none_or(|t| t.0 != start) {
            run.trail.push((start, now));
        }
        run.stage = Stage::Riding {
            since: self.auto.clock,
            visited: 0,
        };
    }

    /// Free sections on the other side of the track where the train starts.
    fn opposite_to(&self, run: &Run) -> Vec<usize> {
        let Some((_, own)) = self.last_route(run) else {
            return vec![];
        };
        let signals = &self.plan.signals;
        let left = signals[own.signal].left;
        let mut all = BTreeSet::new();
        for r in &self.tracks.routes {
            if r.start == own.start && !r.from_afar && signals[r.signal].left != left {
                all.insert(r.parts[usize::from(r.approach)].section);
            }
            if r.target == own.start && r.end_signal == Some(own.signal) {
                all.extend(r.part_before_last().map(|p| p.section));
            }
        }
        let ahead = self.tracks.behind_signal(own.signal);
        let mut all: Vec<usize> = all.difference(&ahead).copied().collect();
        all.retain(|&s| s != own.start && own.parts.iter().all(|p| p.section != s));
        all.retain(|&s| !self.occupied(s) && self.belongs_to_nobody(s));
        all
    }

    /// The section into which the train has gone instead of its route.
    fn left_backwards(&self, now: Instant, run: &mut Run) -> Option<usize> {
        let clock = self.auto.clock;
        let entered = |s: &usize| self.occupied(*s) && self.belongs_to_nobody(*s);
        let entered = run.opposite.iter().copied().find(entered);
        run.backwards = entered.map(|s| match run.backwards {
            Some((before, since)) if before == s => (s, since),
            _ => (s, clock),
        });
        let (s, since) = run.backwards.filter(|b| clock - b.1 >= OVERRUN)?;
        let start = run.origin().section;
        if run.came_from == Some(s) && clock - since < GOES_BACK {
            let freed = self.sensor(start).and_then(|x| self.cleared.get(&x));
            let long = |t: &Instant| now.saturating_duration_since(*t).as_secs_f64() >= OVERRUN;
            if self.occupied(start) || !freed.is_none_or(long) {
                return None; // its end has a contact there again
            }
        }
        // somebody else may drive there by hand
        let left = !self.occupied(start);
        (left || !self.others_move()).then_some(s)
    }

    /// Does a locomotive move that is not in the automatic operation?
    pub(super) fn others_move(&self) -> bool {
        let runs = self.auto.runs.values().filter(|r| r.active());
        let own: BTreeSet<u16> = runs.flat_map(|r| self.members(r.address)).collect();
        let mut slots = self.state.slots.values().filter(|l| l.speed > 1);
        slots.any(|l| l.address.is_none_or(|a| !own.contains(&a)))
    }

    /// The first section behind the train is still occupied although the train has already
    /// left a later one, or stands for some time: the message about it may have been lost.
    fn watch_trail(&mut self, now: Instant, run: &mut Run) {
        while let Some(&(s, _)) = run.trail.first() {
            let mine = self.auto.owners.get(&s) == Some(&run.address)
                || self.route_train(s) == Some(run.address);
            let sensor = self.sensor(s);
            let free = sensor.is_none_or(|x| self.not_free(now, x).is_none());
            if mine && !free {
                break;
            }
            run.trail.remove(0);
        }
        let Some((&(first, _), later)) = run.trail.split_first() else {
            return;
        };
        let left = |&(s, since): &(usize, Instant)| {
            let sensor = self.sensor(s).filter(|&x| self.not_free(now, x).is_none());
            let cleared = sensor.and_then(|x| self.cleared.get(&x));
            s != first && cleared.is_some_and(|&t| t > since)
        };
        let stands = !later.is_empty()
            && first != run.place().section
            && run.stands()
            && self.auto.clock - run.stopped >= STILL_BEHIND;
        if self.occupied(first) && (stands || later.iter().any(left)) {
            if let Some(sensor) = self.sensor(first) {
                self.ask_about(sensor, true);
            }
        }
    }

    fn ride(&mut self, now: Instant, run: &mut Run) {
        let clock = self.auto.clock;
        let Stage::Riding { since, visited } = run.stage else {
            return;
        };
        if run.late {
            return self.found_late(now, run);
        }
        // a finished route has disappeared
        let route = self.route_state(run.lock);
        let arrived = route.as_ref().is_none_or(|r| r.arrived);
        let all = self
            .last_route(run)
            .map_or(0, |(_, r)| r.parts[usize::from(r.approach)..].len());
        let reached = route.as_ref().map_or(all, |r| r.visited);
        if reached > visited {
            let steady = std::mem::replace(&mut run.steady, true);
            // the section before may belong to the previous route
            let entered = if visited > 0 { since } else { run.arrived };
            if steady && reached == visited + 1 {
                if let Some(passed) = self.last_route(run).and_then(|(_, r)| {
                    let i = visited.checked_sub(1).map(|i| i + usize::from(r.approach));
                    let section = i.map_or(run.origin().section, |i| r.parts[i].section);
                    let all = r.parts.iter().filter(|p| p.section == section);
                    (all.count() < 2).then_some(section)
                }) {
                    self.note_pass(run, passed, entered);
                }
            }
            run.pace = match steady && arrived && reached == visited + 1 {
                true => self.pace_from(run, clock - entered),
                false => None,
            };
        }
        if reached > visited {
            let passed = self.last_route(run).map_or(vec![], |(_, r)| {
                let parts = r.parts.iter().skip(usize::from(r.approach));
                let new = parts.take(reached).skip(visited);
                new.map(|p| p.section).collect()
            });
            for s in passed {
                run.trail.retain(|t| t.0 != s);
                run.trail.push((s, now));
            }
        } else if visited == 0 {
            if let Some(s) = self.left_backwards(now, run) {
                self.auto.owners.insert(s, run.address);
                run.unseen.push(s);
                self.memory.facing.remove(&run.address);
                let why = tr!(
                    "it left to the other side, into section {}. It probably stands the other way round",
                    "odjel na opačnou stranu, do úseku {}. Nejspíš stojí obráceně",
                    "der Zug ist zur anderen Seite gefahren, in Abschnitt {}. Er steht vermutlich andersherum",
                    self.section_name(s)
                );
                return self.fault(now, run, &why);
            }
        }
        if let Some(r) = &route {
            let timeout = section_timeout(match run.hidden {
                true => coded(run.train.station_speed.into()),
                false => run.speed,
            });
            let lost = self.unreported(now, run.lock).is_some_and(|t| t > timeout);
            if r.visited == visited && clock - since > timeout && lost {
                let why = tr!(
                    "no sensor has reported it for {} s on the way to section {}",
                    "{} s ho na cestě do úseku {} nehlásí žádný snímač",
                    "seit {} s meldet ihn auf dem Weg zu Abschnitt {} kein Melder",
                    timeout.round(),
                    self.section_name(r.next)
                );
                return self.fault(now, run, &why);
            }
            if r.visited > visited {
                run.stage = Stage::Riding {
                    since: clock,
                    visited: r.visited,
                };
                run.speed = coded(self.speed_at(run, r.current, arrived));
            } else if !run.hidden && clock - since >= SPEED_UP && visited > 0 {
                if let Some(speed) = self.leaves_station(run, r.current) {
                    run.speed = coded(speed.into());
                }
            }
        }
        if visited == 0 && (arrived || route.is_some_and(|r| r.visited > 0)) {
            let left = run.origin().section;
            if left != run.place().section && !run.leaving.contains(&left) {
                // its sensor may have been silent, so nobody knows when it is really free
                match run.unseen.is_empty() {
                    true => run.leaving.push(left),
                    false => run.unseen.push(left),
                }
            }
        }
        if !arrived {
            return self.watch(now, run);
        }
        run.arrived = clock;
        run.leaving.append(&mut run.unseen);
        run.beyond = self.ahead_of(run);
        run.beyond.retain(|&s| !self.occupied(s));
        if !run.place().standing {
            run.ask(clock);
            return;
        }
        let end = self.sensor(run.place().section);
        let hidden = std::mem::take(&mut run.hidden) && run.clear;
        if hidden && run.surely_hidden {
            // it has been here for some time and stands already
            self.stand(run);
        } else if hidden && end.is_some_and(|s| self.found_by_asking(s)) {
            run.late = true;
            run.stop(clock);
            // the message of the section before may have got lost too
            let before = self.before_last(run).filter(|&s| !self.occupied(s));
            if let Some(sensor) = before.and_then(|s| self.sensor(s)) {
                self.ask_about(sensor, false);
            }
        } else {
            self.watch_behind(run);
            run.speed = coded(run.train.station_speed.into());
            run.stage = Stage::Arriving { since: clock };
        }
    }

    /// The section in front of the last one of the latest route.
    fn before_last(&self, run: &Run) -> Option<usize> {
        let parts = self.last_parts(run).map(|(before, _)| before.section);
        let before = parts.unwrap_or(run.origin().section);
        (before != run.place().section).then_some(before)
    }

    /// The train has stopped, because its message got lost. Is it whole on its track, or had
    /// the section before only a bad contact?
    fn found_late(&mut self, now: Instant, run: &mut Run) {
        let before = self.before_last(run);
        let sensor = before.and_then(|s| self.sensor(s));
        let asked = sensor.is_some_and(|x| self.is_asked_about(x, now));
        if before.is_some_and(|s| self.occupied(s)) {
            run.speed = coded(run.train.station_speed.into());
            run.stage = Stage::Arriving {
                since: self.auto.clock,
            };
        } else if !asked && sensor.is_none_or(|x| self.not_free(now, x).is_none()) {
            self.stand(run);
        } else {
            return;
        }
        // it does not matter any more
        self.doubts
            .retain(|d| Some(d.sensor) != sensor || d.occupied);
        run.late = false;
    }

    /// The train has not come to the end of its route yet. Or has it, and the sensor there
    /// is silent? Then nobody else would stop it in front of the signal.
    fn watch(&mut self, now: Instant, run: &mut Run) {
        let clock = self.auto.clock;
        let (Some(r), Stage::Riding { since, .. }) = (self.route_state(run.lock), &run.stage)
        else {
            return;
        };
        let since = *since;
        let lost = self.out_of_sight(now, run.lock);
        // its message may have got lost, so the detectors are asked before anybody is told
        let ask = lost.filter(|l| r.ahead == 1 || l.1).map(|_| r.next);
        if let Some(s) = ask.filter(|s| run.asked != Some(*s)) {
            run.asked = Some(s);
            if let Some(sensor) = self.sensor(s) {
                self.ask_about(sensor, false);
            }
        }
        // one silent section on the way does not matter
        let near = r.ahead == 1 || r.ahead == 2 && lost.is_some_and(|l| l.1);
        let over = self.entered_beyond(run).filter(|_| near);
        run.over = over.map(|s| match run.over {
            Some((before, since)) if before == s => (s, since),
            _ => (s, clock),
        });
        let turns = self.beyond_signal(run).is_some();
        if let Some((s, _)) = run.over.filter(|o| clock - o.1 >= OVERRUN) {
            return self.ran_over(now, run, s, turns);
        }
        // behind a signal where it only turns the next section will tell
        let patience = if turns {
            section_timeout(run.speed) / 2.0
        } else {
            0.0
        };
        let lost = lost.filter(|_| r.ahead == 1 && clock - since >= patience);
        let Some((seen, surely)) = lost else {
            if run.hidden {
                // it was only a bad contact
                run.hidden = false;
                run.speed = coded(self.speed_at(run, r.current, false));
            }
            return;
        };
        if !run.hidden {
            (run.hidden, run.surely_hidden) = (true, false);
            run.stop(clock);
        }
        if !surely || std::mem::replace(&mut run.surely_hidden, true) {
            return;
        }
        let (name, end) = (
            self.train_name(run.address),
            self.section_name(run.place().section),
        );
        self.notify(tr!(
            "{name} has stopped: section {end} does not report it. Check the sensor",
            "{name} zastavil: úsek {end} ho nehlásí. Zkontrolujte jeho snímač",
            "{name} hat angehalten: Abschnitt {end} meldet den Zug nicht. Prüfen Sie den Melder"
        ));
        if !run.place().standing {
            // it stands in front of the signal and goes on when it gets the next route
            self.auto.owners.insert(seen, run.address);
            run.unseen.push(seen);
            self.come_unseen(now, run);
        }
    }

    /// Section beyond the end of the route that nobody else could have entered.
    fn entered_beyond(&self, run: &mut Run) -> Option<usize> {
        let mut beyond = self.ahead_of(run);
        let entered =
            |s: usize| self.occupied(s) && run.beyond.contains(&s) && self.belongs_to_nobody(s);
        beyond.retain(|&s| !self.occupied(s) || entered(s));
        let over = beyond.iter().copied().find(|&s| entered(s));
        run.beyond = beyond;
        over
    }

    pub(super) fn belongs_to_nobody(&self, section: usize) -> bool {
        self.route_over(section).is_none() && !self.auto.owners.contains_key(&section)
    }

    /// Sections where the train gets when it does not stop at the end of its route.
    fn ahead_of(&self, run: &Run) -> Vec<usize> {
        let beyond = self.beyond_signal(run);
        beyond.unwrap_or_else(|| self.sections_beyond(run.place()))
    }

    /// The train has passed the end of its route and nobody has seen it there.
    fn ran_over(&mut self, now: Instant, run: &mut Run, over: usize, turns: bool) {
        self.auto.owners.insert(over, run.address);
        run.unseen.push(over);
        if !turns && self.clearance(run).is_none() {
            let over = self.section_name(over);
            return self.fault(now, run, &without_a_route(&over));
        }
        let unknown = self.clearance(run).is_some();
        if unknown || self.on_switches(run) || self.occupied(run.origin().section) {
            return self.fault(now, run, &self.too_long(run, Some(over)));
        }
        // it is behind the signal, only a bit further than it should be
        let end = self.section_name(run.place().section);
        self.notify(tr!(
            "{end}: the sensor did not notice the train",
            "{end}: snímač nezachytil vlak",
            "{end}: Der Melder hat den Zug nicht bemerkt"
        ));
        self.come_unseen(now, run);
    }

    /// Goes on as if the sensor at the end of the route had reported the train.
    fn come_unseen(&mut self, now: Instant, run: &mut Run) {
        let clock = self.auto.clock;
        self.reached_unseen(now, run.lock);
        let left = run.origin().section;
        if left != run.place().section
            && !run.leaving.contains(&left)
            && !run.unseen.contains(&left)
        {
            run.leaving.push(left);
        }
        (run.arrived, run.hidden, run.over) = (clock, false, None);
        run.beyond = self.ahead_of(run);
        run.beyond.retain(|&s| !self.occupied(s));
        run.stop(clock);
        if run.place().standing {
            self.stand(run);
        } else {
            run.ask(clock);
        }
    }

    /// Line speed only on the open line, away from switches, and never in the
    /// section before a station: the train has to slow down there.
    fn speed_at(&self, run: &Run, part: usize, last: bool) -> f64 {
        let route = &self.tracks.routes[run.origin().moves[run.last_move.1].route];
        let p = &route.parts[part];
        let slow = self.plan.sections[p.section].slow || !p.switches.is_empty();
        let next = || run.place().moves.iter().map(|m| &run.trip.nodes[m.to]);
        // on a journey the train may have to stop in a station on its way
        let station = run.place().standing
            || self.rolling_time(run) > 0.0
            || self.section_station(p.section).is_some();
        let before_station = last && (station || next().any(|n| n.standing));
        f64::from(if slow || before_station {
            run.train.station_speed
        } else {
            self.line_speed(run, p.section)
        })
    }

    /// Line speed of the train, unless the section has a lower limit. A locomotive whose speed
    /// has not been measured keeps its station speed there.
    fn line_speed(&self, run: &Run, section: usize) -> u8 {
        let t = &run.train;
        let Some(kmh) = self.plan.sections[section].max_kmh else {
            return t.line_speed;
        };
        let record = self.service().locomotives.get(&run.address);
        record.map_or(t.station_speed, |r| {
            r.percent_within(kmh, self.scale(), t.station_speed, t.line_speed)
        })
    }

    /// Is the train on the way out of the station where it stood, with only the open line
    /// in front of it? Then it may already have this speed.
    fn leaves_station(&self, run: &Run, part: usize) -> Option<u8> {
        let route = &self.tracks.routes[run.origin().moves[run.last_move.1].route];
        let slow = |p: usize| self.plan.sections[route.parts[p].section].slow;
        let next = part + 1;
        let last = route.parts.len() - 1;
        let leaves = run.origin().standing
            && next <= last
            && !slow(part)
            && route.parts[next].switches.is_empty();
        let speed = |p: usize| self.line_speed(run, route.parts[p].section);
        let beyond = leaves.then(|| speed(next))?;
        // it does not have to slow down there
        let on_line = self.speed_at(run, next, next == last) == f64::from(beyond);
        on_line.then(|| beyond.min(speed(part)))
    }

    /// First sections behind the signal in front of the train.
    fn sections_beyond(&self, place: &Node) -> Vec<usize> {
        let beyond = place.signal.map(|s| self.tracks.behind_signal(s));
        beyond.into_iter().flatten().collect()
    }

    /// Has the train run past the place where it should have stopped?
    fn check_overrun(&mut self, now: Instant, run: &mut Run) {
        let rolling = run.speed > 0 || self.auto.clock - run.stopped < ROLLING;
        let next = run.next.and_then(|n| Some((n.index, n.lock?)));
        if let Some((index, lock)) = next.filter(|_| rolling && !run.entered) {
            if self
                .route_state(lock)
                .is_some_and(|r| r.phase == Phase::Passing)
            {
                run.entered = true;
                let route = &self.tracks.routes[run.place().moves[index].route];
                let mut parts = route.parts.iter().skip(route.approach.into());
                if let Some(s) = parts.find(|p| self.occupied(p.section)).map(|p| p.section) {
                    self.tell_overrun(run.address, run.place().section, s);
                }
                if matches!(run.stage, Stage::Arriving { .. }) {
                    self.stand(run);
                }
                return;
            }
        }
        let over = run.beyond.iter().copied();
        let Some(s) = over
            .filter(|_| rolling)
            .find(|&s| self.occupied(s) && self.belongs_to_nobody(s))
        else {
            return;
        };
        run.beyond.clear();
        let clear = !self.on_switches(run) && self.is_clear_beyond(run);
        if !clear && run.speed > 0 && self.known_before(run) {
            // a long train; the section was kept free for it, so it goes on until it is clear
            return;
        }
        if !clear {
            return self.fault(now, run, &self.too_long(run, Some(s)));
        }
        run.clear = true;
        if self.clearance(run).is_some() {
            // it had to go so far, and the section was kept free for it
            if matches!(run.stage, Stage::Arriving { .. }) {
                self.stand(run);
            }
        } else if run.place().standing {
            self.tell_overrun(run.address, run.place().section, s);
            if matches!(run.stage, Stage::Arriving { .. }) {
                self.stand(run);
            }
        } else {
            self.fault(now, run, &without_a_route(&self.section_name(s)));
        }
    }

    // ------------------------------------------------------------ the end

    pub(super) fn park(&mut self, now: Instant, run: &mut Run) {
        run.stop(self.auto.clock);
        run.stage = Stage::Parked;
        if run.acquired {
            self.release(now, run.address);
        }
        let name = self.train_name(run.address);
        self.notify(match run.journey {
            Some(_) => tr!(
                "{name} stands on track {}",
                "{name} stojí na koleji {}",
                "{name} steht auf Gleis {}",
                self.section_name(run.place().section)
            ),
            None => tr!("{name} is at home", "{name} je doma", "{name} ist zu Hause"),
        });
        self.remember_times(run);
    }

    fn fault(&mut self, now: Instant, run: &mut Run, why: &str) {
        self.halt(now, run, why);
        let why = fault_text(why);
        self.notify(tr!(
            "Fault, {}: {why}. The train stands and its sections stay locked",
            "Porucha, {}: {why}. Vlak stojí a jeho úseky zůstaly zamčené",
            "Störung, {}: {why}. Der Zug steht und seine Abschnitte bleiben verschlossen",
            self.train_name(run.address)
        ));
    }

    /// Stops the train and ends its automatic ride; its sections stay locked.
    fn halt(&mut self, now: Instant, run: &mut Run, why: &str) {
        run.speed = 0;
        run.on = false;
        run.stage = Stage::Faulty(why.into());
        (run.consent, run.offered) = (None, None);
        for a in self.members(run.address) {
            if let Some(t) = self.throttles.get_mut(&a) {
                t.speed = 0;
                if let Some(slot) = t.slot {
                    self.replace_queued(now, encode::speed(slot, 1), true);
                }
            }
        }
        self.break_train_routes(now, run.address);
    }

    // ------------------------------------------------------------ for the panel

    /// The next stop of a train on the line: a track, or a station if the track
    /// is not known yet.
    fn heading(&self, run: &Run) -> Option<String> {
        if run.place().standing {
            return None;
        }
        let next = (run.place().stop + 1) % run.train.stops.len();
        let tracks = run.train.stops[next].tracks.iter();
        let names: Vec<&str> = tracks
            .filter_map(|t| self.plan.section_with(t.sensor))
            .map(|s| self.plan.sections[s].name.as_str())
            .collect();
        let first = *names.first()?;
        if names.len() == 1 {
            return Some(first.into()).filter(|n: &String| !n.is_empty());
        }
        // Lipova 2, Lipova 4 -> Lipova
        let mut end = first.rfind(' ')?;
        while !names.iter().all(|n| n.starts_with(&first[..end])) {
            end = first[..end].rfind(' ')?;
        }
        Some(first[..end].into())
    }

    /// Mistakes in timetables: address -> text.
    pub(super) fn timetable_mistakes(&self) -> String {
        let trains = self.plan.trains.iter();
        json_list(trains.filter_map(|t| {
            let e = Trip::new(t, &self.plan, &self.tracks).err()?;
            Some(format!("\"{}\":{}", t.address, text_json(&e)))
        }))
    }

    /// Checks a timetable that is being edited. Returns sections on its way and
    /// one round: route, stop where it ends, direction of the locomotive.
    pub fn check_timetable(&self, json: &str) -> Result<String, String> {
        let train: Train = serde_json::from_str(json).map_err(|e| {
            tr!(
                "the timetable can not be read: {e}",
                "jízdní řád nejde přečíst: {e}",
                "der Fahrplan kann nicht gelesen werden: {e}"
            )
        })?;
        let trip = Trip::new(&train, &self.plan, &self.tracks)?;
        let sections = trip.sections().into_iter().map(|s| s.to_string());
        let round = trip.round().into_iter().map(|(m, stop)| {
            let stop = stop.map_or("null".into(), |s| s.to_string());
            format!("[{},{stop},{}]", m.route, m.forward)
        });
        Ok(format!(
            "{{\"sections\":[{}],\"round\":[{}],\"arrivals\":[{}]}}",
            json_list(sections),
            json_list(round),
            self.arrivals_json(&trip)
        ))
    }

    /// Stops, their tracks and the sides from which the train comes there.
    fn arrivals_json(&self, trip: &Trip) -> String {
        let all = trip.arrivals(&self.plan, &self.tracks).into_iter();
        json_list(all.map(|((stop, sensor), from)| {
            let from = serde_json::to_string(&from).expect("sides are plain data");
            format!("[{stop},{sensor},{from}]")
        }))
    }

    /// The same for all timetables.
    pub(super) fn all_arrivals(&self) -> String {
        json_list(self.plan.trains.iter().filter_map(|t| {
            let trip = Trip::new(t, &self.plan, &self.tracks).ok()?;
            Some(format!("\"{}\":[{}]", t.address, self.arrivals_json(&trip)))
        }))
    }

    /// An older timetable had two stopping times where a locomotive has only one.
    pub fn remind_of_times(&mut self) {
        let doubt = |l: &&Locomotive| {
            let drive = l.drive.iter();
            drive.flat_map(|d| &d.stops).any(|s| s.other.is_some())
        };
        let all = self.plan.locomotives.iter().filter(doubt);
        let names: Vec<String> = all.map(|l| l.name.clone()).collect();
        for name in names {
            self.notify(tr!(
                "{name} had two stopping times for one track. Hradlo uses the shorter one, \
                 choose the right one in \"Edit the locomotive\"",
                "{name}: v jízdním řádu byly pro jednu kolej dva časy zastavení. Hradlo používá \
                 ten kratší, správný vyberte v „Upravit lokomotivu“",
                "{name} hatte für ein Gleis zwei Anhaltezeiten. Hradlo benutzt die kürzere, \
                 wählen Sie die richtige unter „Lok bearbeiten“"
            ));
        }
    }

    /// Where the train is, or was seen last.
    fn section_of(&self, r: &Run) -> usize {
        let route = self.route_state(r.lock);
        let on_route = |x: &RouteState| x.visited > 0;
        let place = r.place().section;
        match &r.stage {
            Stage::Acquiring | Stage::Resuming if r.resumed.is_some() || r.lock > 0 => {
                route.map_or(place, |x| x.section)
            }
            Stage::Setting { .. } => r.origin().section,
            Stage::Riding { .. } => {
                let there = route.filter(on_route);
                there.map_or(r.origin().section, |x| x.section)
            }
            Stage::Faulty(_) => match route {
                Some(x) if on_route(&x) => x.section,
                Some(_) => r.origin().section,
                None => place,
            },
            _ => place,
        }
    }

    /// The same, unless it may have been taken away.
    pub(super) fn known_section(&self, r: &Run) -> Option<usize> {
        let here = self.section_of(r);
        let holds = self.auto.owners.get(&here) == Some(&r.address)
            || self.route_train(here) == Some(r.address);
        Some(here).filter(|_| holds || r.active())
    }

    pub(super) fn automation_json(&self) -> String {
        let trains = json_list(self.auto.runs.values().map(|r| {
            let clock = self.auto.clock;
            let track = |s: usize| {
                let u = &self.plan.sections[s];
                match (u.name.as_str(), u.sensor) {
                    ("", Some(n)) => tr!("track without a name (sensor {n})", "kolej bez názvu (snímač {n})", "Gleis ohne Namen (Melder {n})"),
                    (n, _) => n.into(),
                }
            };
            let to = self.heading(r).unwrap_or_else(|| track(r.place().section));
            let here = self.section_of(r);
            let (stage, text) = match &r.stage {
                Stage::Acquiring | Stage::Resuming if r.resumed.is_some() || r.lock > 0 => {
                    ("waiting", tr!("stands, {}", "stojí, {}", "steht, {}", track(here)))
                }
                Stage::Acquiring | Stage::Resuming => ("waiting", tr!("getting ready", "připravuje se", "wird vorbereitet")),
                Stage::Standing { until } => {
                    let left = (until - clock).max(0.0).ceil();
                    let text = match self.waits_until(r) {
                        Some(due) => tr!("stands, {to}, departs at {due}", "stojí, {to}, odjezd v {due}", "steht, {to}, Abfahrt um {due}"),
                        None => tr!("stands, {to}, {left} s left", "stojí, {to}, ještě {left} s", "steht, {to}, noch {left} s"),
                    };
                    ("standing", text)
                }
                Stage::Asking { .. } if r.speed == 0 && self.waits_until(r).is_some() => {
                    let due = self.waits_until(r).unwrap_or_default();
                    ("waiting", tr!("stands, {to}, departs at {due}", "stojí, {to}, odjezd v {due}", "steht, {to}, Abfahrt um {due}"))
                }
                Stage::Asking { since, .. } if r.speed > 0 || clock - since < 0.5 => {
                    ("riding", tr!("moving, {to}", "jede, {to}", "fährt, {to}"))
                }
                Stage::Asking { .. } if r.needed => (
                    "waiting",
                    tr!(
                        "it will go once more, it stands in the way of another train. Waiting: {}", "ještě jednou vyjede, stojí v cestě jinému vlaku. Čeká: {}", "fährt noch einmal los, steht einem anderen Zug im Weg. Wartet: {}",
                        r.reason
                    ),
                ),
                Stage::Asking { .. } => match self.reaches_into(r).filter(|_| r.journey.is_some()) {
                    Some(s) => (
                        "waiting",
                        tr!("waiting, {to}. Not all of it fits in, it reaches into section {}", "čeká, {to}. Nevjel celý, zasahuje do úseku {}", "wartet, {to}. Der Zug passt nicht ganz hinein, er reicht bis in Abschnitt {}", track(s)),
                    ),
                    None => ("waiting", tr!("waiting, {to}: {}", "čeká, {to}: {}", "wartet, {to}: {}", r.reason)),
                },
                Stage::Setting { .. } => {
                    ("riding", tr!("route is being set → {to}", "staví se cesta → {to}", "Fahrstraße wird eingestellt → {to}"))
                }
                Stage::Riding { .. } => {
                    ("riding", tr!("moving → {to}", "jede → {to}", "fährt → {to}"))
                }
                Stage::Arriving { .. } => ("riding", tr!("stopping, {to}", "zastavuje, {to}", "hält an, {to}")),
                Stage::Parked => {
                    let what = if r.journey.is_some() { pick("stands", "stojí", "steht") } else { pick("at home", "doma", "zu Hause") };
                    let behind = self.reaches_into(r);
                    let behind = behind.map(|s| tr!(". Not all of it fits in, it reaches into section {}", ". Nevjel celý, zasahuje do úseku {}", ". Der Zug passt nicht ganz hinein, er reicht bis in Abschnitt {}", track(s)));
                    ("parked", format!("{what}, {to}{}", behind.unwrap_or_default()))
                }
                Stage::Faulty(why) => {
                    let text = match why.as_str() {
                        TAKEN => tr!("under manual control. When the line is free, release its sections", "v ručním řízení. Až bude trať volná, uvolněte jeho úseky", "in Handsteuerung. Geben Sie die Abschnitte frei, sobald die Strecke frei ist"),
                        _ => tr!("Fault: {}", "Porucha: {}", "Störung: {}", fault_text(why)),
                    };
                    ("faulty", text)
                }
            };
            let owned = self.auto.owners.get(&here) == Some(&r.address);
            let known = self.known_section(r).is_some();
            let still = matches!(
                r.stage,
                Stage::Standing { .. } | Stage::Asking { .. } | Stage::Parked
            );
            let seen = |now| {
                self.sensor(here)
                    .and_then(|x| self.not_free(now, x))
                    .is_some()
            };
            let lost = still && owned && r.speed == 0 && !self.auto.ticked.is_none_or(seen);
            // for a journey: is it before it, on the way, or at its end?
            let journey = match (&r.journey, &r.stage) {
                (None, _) => "null",
                (_, Stage::Parked) => "\"end\"",
                _ if self.before_journey(r) => "\"start\"",
                _ => "\"way\"",
            };
            // the last stop, to tune the stopping time
            let stop = match r.stage {
                _ if r.journey.is_some() => "null".into(),
                // it has come there by itself
                Stage::Standing { .. } | Stage::Parked if r.lock > 0 => r.place().stop.to_string(),
                _ => "null".into(),
            };
            let ahead = Some(r.place().section).filter(|&s| s != here && r.active());
            format!(
                "{{\"address\":{},\"on\":{},\"stage\":\"{stage}\",\"text\":{},\"lost\":{lost},\"stop\":{stop},\
                 \"section\":{},\"ahead\":{},\"delay\":{},\"journey\":{journey}}}",
                r.address,
                r.on,
                text_json(&text),
                if known {
                    here.to_string()
                } else {
                    "null".into()
                },
                ahead.map_or("null".into(), |s| s.to_string()),
                if r.active() { self.delay(r) } else { 0 },
            )
        }));
        let paused = self.auto.paused.as_deref();
        format!(
            "{{\"paused\":{},\"trains\":[{trains}]}}",
            paused.map_or("null".into(), text_json)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Bench;
    use super::*;
    use crate::plan::{Side, Stop};
    use crate::simulator::Detectors;
    use crate::stations::System;

    impl Bench {
        /// Only the given trains on the layout, each on its home track.
        pub fn with(trains: &[u16]) -> Self {
            Self::with_on(trains, Plan::test())
        }

        pub fn with_on(trains: &[u16], plan: Plan) -> Self {
            let mut z = Bench::on(plan, None);
            z.dt = 0.05;
            trains.iter().for_each(|&a| z.s.place(a, None));
            z.s.trains.retain(|v| trains.contains(&v.address));
            z.run(5.0);
            z
        }

        fn stage(&self, a: u16) -> &Stage {
            &self.r.auto.runs[&a].stage
        }

        pub fn parked(&self, a: u16) -> bool {
            *self.stage(a) == Stage::Parked
        }

        pub fn no_accident(&self) {
            assert!(self.s.notices.is_empty(), "{:?}", self.s.notices);
            for t in ["Fault", "did not notice", " ran from track "] {
                assert!(!self.said(t), "{t}: {:#?}", self.r.notices);
            }
        }

        pub fn at(&self, a: u16) -> Vec<u16> {
            assert!(self.s.trains.iter().any(|v| v.address == a));
            self.s.sensors_under(a)
        }
    }

    /// The train goes once around and finishes at home.
    fn round_trip(address: u16) {
        let mut z = Bench::with(&[address]);
        z.command(&format!("train {address} 1")).unwrap();
        while z.departures() == 0 {
            z.run(0.5);
        }
        z.command(&format!("train {address} 0")).unwrap();
        let mut stops = vec![];
        let mut seconds = 0;
        while !z.parked(address) {
            z.run(1.0);
            seconds += 1;
            assert!(
                seconds < 900,
                "{:?} {stops:?}",
                z.r.auto.runs[&address].stage
            );
            z.no_accident();
            if matches!(z.stage(address), Stage::Standing { .. }) {
                let stop = z.r.auto.runs[&address].place().stop;
                if stops.last() != Some(&stop) {
                    stops.push(stop);
                    // it stands on the right track, whole
                    let sensor = z.r.sensor(z.r.auto.runs[&address].place().section);
                    assert_eq!(z.at(address), [sensor.unwrap()], "stop {stop}");
                }
            }
        }
        let run = &z.r.auto.runs[&address];
        let n = run.train.stops.len();
        // shunting stops are short, so they need not be noticed
        let expected: Vec<usize> = (1..n).filter(|&k| run.train.stops[k].wait > 0.0).collect();
        assert!(expected.iter().all(|k| stops.contains(k)), "{stops:?}");
        z.run(5.0);
        assert_eq!(z.r.auto.owners.len(), 1, "only the home track");
        assert!(z.r.locks.is_empty());
        assert!(z.r.throttles.is_empty(), "the locomotive is released");
        // and once more from where it stands
        z.command(&format!("train {address} 1")).unwrap();
        z.run(30.0);
        z.no_accident();
        assert_ne!(z.r.auto.runs[&address].node, 0);
    }

    macro_rules! round_trips {
        ($($name:ident $address:literal)*) => { $(
            #[test]
            fn $name() {
                round_trip($address);
            }
        )* };
    }
    round_trips! {
        train_1_alone 1 train_2_alone 2 train_3_alone 3 train_5_alone 5 train_6_alone 6
        train_7_alone 7 train_9_alone 9 train_10_alone 10 train_11_alone 11
        train_12_alone 12 train_13_alone 13 train_14_alone 14 train_15_alone 15
        train_16_alone 16 train_17_alone 17 train_18_alone 18
    }

    /// The ways from both tracks of the first stop pass the same places in the opposite
    /// order (see `ways_that_would_go_round` in `trips.rs`).
    #[test]
    fn ways_in_the_opposite_order() {
        let mut plan = Plan::test();
        let known = plan.trains.iter().flat_map(|t| &t.stops);
        let known: Vec<StopTrack> = known.flat_map(|s| s.tracks.clone()).collect();
        let track = |sensor: &u16| known.iter().find(|t| t.sensor == *sensor).unwrap().clone();
        let stop = |tracks: &[u16], departure| Stop {
            tracks: tracks.iter().map(track).collect(),
            departure,
            wait: 5.0,
            departs: None,
        };
        let stops = vec![
            stop(&[4], Side::Left),
            stop(&[12, 3], Side::Right),
            stop(&[5, 12, 6], Side::Right),
        ];
        let train = plan.trains.iter_mut().find(|t| t.address == 11).unwrap();
        (train.stops, train.forward) = (stops, false);
        let mut z = Bench::with_on(&[11], plan);
        z.command("train 11 1").unwrap();
        let mut rounds = 0;
        let mut home = true;
        for _ in 0..3000 {
            z.run(0.5);
            z.no_accident();
            let now = z.r.auto.runs[&11].node == 0;
            rounds += usize::from(now && !home);
            home = now;
        }
        assert!(rounds >= 2, "{rounds}: {:?}", z.stage(11));
    }

    /// Small generator of repeatable random numbers.
    struct Random(u64);

    impl Random {
        fn below(&mut self, n: u64) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0 % n
        }
    }

    impl Bench {
        pub fn report(&mut self, sensor: u16, occupied: bool) {
            let i = sensor - 1;
            self.receive(&encode::with_checksum(&[
                0xB2,
                (i >> 1) as u8,
                0x40 | ((i & 1) as u8) << 5 | u8::from(occupied) << 4,
            ]));
        }

        /// Detectors see nothing without power and everything once it is back.
        fn power_cut(&mut self, seconds: f64) {
            self.command("power 0").unwrap();
            for b in self.s.occupied() {
                self.report(b, false);
            }
            self.run(seconds);
            self.command("power 1").unwrap();
            for b in self.s.occupied() {
                self.report(b, true);
            }
        }

        fn departures(&self) -> usize {
            let moving = |r: &&Run| matches!(r.stage, Stage::Riding { .. });
            self.r.auto.runs.values().filter(moving).count()
        }
    }

    /// Every timetable of the test plan can be shown as one closed round.
    #[test]
    fn round_of_a_timetable() {
        let z = Bench::new();
        for t in &z.r.plan().trains {
            let answer = z.r.check_timetable(&serde_json::to_string(t).unwrap());
            let answer: serde_json::Value = serde_json::from_str(&answer.unwrap()).unwrap();
            assert!(!answer["sections"].as_array().unwrap().is_empty());
            let round = answer["round"].as_array().unwrap();
            let stops: Vec<u64> = round.iter().filter_map(|m| m[1].as_u64()).collect();
            let expected: Vec<u64> = (1..t.stops.len() as u64).chain([0]).collect();
            assert_eq!(stops, expected, "train {}", t.address);
            for m in round.windows(2) {
                let route =
                    |m: &serde_json::Value| &z.r.tracks.routes[m[0].as_u64().unwrap() as usize];
                assert_eq!(route(&m[0]).target, route(&m[1]).start);
            }
        }
    }

    /// The editor asks with sides not chosen yet and fills in those of the way found.
    #[test]
    fn sides_found_for_a_timetable() {
        let z = Bench::new();
        for t in &z.r.plan().trains {
            let mut t = t.clone();
            // the home track always has a side
            for s in &mut t.stops[1..] {
                s.departure = crate::plan::Side::Any;
            }
            let check = |t: &Train| z.r.check_timetable(&serde_json::to_string(t).unwrap());
            let answer: serde_json::Value = serde_json::from_str(&check(&t).unwrap()).unwrap();
            let mut from = Some(0);
            for m in answer["round"].as_array().unwrap() {
                if let Some(stop) = from {
                    let route = &z.r.tracks.routes[m[0].as_u64().unwrap() as usize];
                    t.stops[stop].departure = match z.r.plan.signals[route.signal].left {
                        true => crate::plan::Side::Left,
                        false => crate::plan::Side::Right,
                    };
                }
                from = m[1].as_u64().map(|s| s as usize);
            }
            let open = |s: &crate::plan::Stop| s.departure == crate::plan::Side::Any;
            assert!(!t.stops.iter().any(open), "train {}", t.address);
            let again = check(&t).map_err(|e| format!("train {}: {e}", t.address));
            let again: serde_json::Value = serde_json::from_str(&again.unwrap()).unwrap();
            assert_eq!(answer["round"], again["round"], "train {}", t.address);
        }
    }

    /// Busy traffic with power cuts, lost contacts and trains switched on and
    /// off. Nothing may collide and everybody must get home in the end.
    /// The first thing a new user sees has to work.
    #[test]
    fn example_layout_runs() {
        let plan = crate::profiles::example();
        // by the clock everybody is on time once the traffic has settled
        let mut z = Bench::on(plan.clone(), None);
        z.run(5.0);
        for t in &plan.trains {
            z.command(&format!("train {} 1", t.address)).unwrap();
        }
        let mut rides = 0;
        for i in 0..1800 {
            z.run(1.0);
            z.no_accident();
            rides += z.departures();
            let late = z.r.auto.runs.values().find(|r| i > 600 && r.delay > 3);
            assert!(late.is_none(), "{:#}", z.state()["automation"]);
        }
        assert!(rides > 100, "{rides}");
        assert!(z.r.departures_json().contains("8114"));
        // the same without the clock, so that nobody rests
        let mut plan = plan;
        let stops = plan.trains.iter_mut().flat_map(|t| &mut t.stops);
        stops.for_each(|s| s.departs = None);
        let t = crate::routes::Tracks::new(&plan);
        assert_eq!(t.problems, []);
        let mut z = Bench::on(plan.clone(), None);
        assert_eq!(z.r.timetable_mistakes(), "");
        z.run(5.0);
        let trains: Vec<u16> = plan.trains.iter().map(|t| t.address).collect();
        for a in &trains {
            assert!(z.s.fits(
                *a,
                plan.trains[trains.iter().position(|t| t == a).unwrap()].stops[0].tracks[0].sensor
            ));
            z.command(&format!("train {a} 1")).unwrap();
        }
        let mut rides = 0;
        for _ in 0..3600 {
            z.run(1.0);
            z.no_accident();
            rides += z.departures();
        }
        assert!(rides > 2000, "{rides} {:#}", z.state()["automation"]);
        for a in &trains {
            z.command(&format!("train {a} 0")).unwrap();
        }
        z.run(150.0);
        z.no_accident();
        assert!(
            trains.iter().all(|&a| z.parked(a)),
            "{:#}",
            z.state()["automation"]
        );
        // by hand from the entry signal to the engine shed
        let shed = plan.sections.iter().position(|s| s.dead_end).unwrap();
        let entry = plan.signals.iter().position(|s| s.name == "N-E").unwrap();
        assert!(t.find(entry, shed, false).is_ok() || t.routes.iter().any(|r| r.target == shed));
    }

    /// Sensors alone are enough, with no signal at all or with only some of them drawn.
    fn traffic_by_sections(seed: u64) {
        let mut plan = Plan::test();
        plan.by_sections = true;
        let mut n = 0;
        plan.signals.retain(|_| {
            n += 1;
            seed % 4 >= 2 && n % 3 == 0
        });
        traffic_on(&plan, seed, seed.is_multiple_of(2), false, None);
    }

    /// In these the trains used to block each other: one that waits on the line has its end
    /// in the section before, and the guard took that one for free. In the last ones it gave
    /// up looking for the way of all trains.
    #[test]
    fn traffic_without_signals() {
        let runs = [226, 239, 249, 251, 1019, 1111]
            .map(|seed| std::thread::spawn(move || traffic_by_sections(seed)));
        runs.into_iter().for_each(|r| r.join().unwrap());
    }

    #[test]
    #[ignore = "long"]
    fn traffic_without_signals_many() {
        for seed in 200..232 {
            println!("seed {seed}");
            traffic_by_sections(seed);
        }
    }

    fn traffic(seed: u64, restarts: bool, by_clock: bool, over: Option<(System, bool)>) {
        traffic_on(&Plan::test(), seed, restarts, by_clock, over);
    }

    /// Lines open only for one direction must not stop trains that the guard lets go.
    #[test]
    fn traffic_with_consents() {
        let run = |seed| {
            let mut plan = Plan::test();
            for (x, y) in [
                (700.0, 454.0),
                (700.0, 494.0),
                (1455.0, 494.0),
                (215.0, 454.0),
            ] {
                plan.arrows.push(crate::plan::Arrow {
                    x,
                    y,
                    consent: true,
                    ..Default::default()
                });
            }
            assert!(Bench::on(plan.clone(), None).r.lines.len() >= 2);
            traffic_on(&plan, seed, seed % 2 == 0, false, None);
        };
        let runs = [51, 52, 53, 54].map(|seed| std::thread::spawn(move || run(seed)));
        runs.into_iter().for_each(|r| r.join().unwrap());
    }

    /// Every sensor has a delay, longer than the time a route waits for too.
    #[test]
    fn traffic_with_delayed_sensors() {
        let run = |seed, delay| {
            let mut plan = Plan::test();
            plan.sections.iter_mut().for_each(|u| u.free_delay = delay);
            traffic_on(&plan, seed, seed % 2 == 0, false, None);
        };
        let runs = [(41, 2.0), (42, 6.0), (43, 3.0), (44, 10.0)]
            .map(|(seed, delay)| std::thread::spawn(move || run(seed, delay)));
        runs.into_iter().for_each(|r| r.join().unwrap());
    }

    fn traffic_on(
        plan: &Plan,
        seed: u64,
        restarts: bool,
        by_clock: bool,
        over: Option<(System, bool)>,
    ) {
        let mut x = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let all: Vec<u16> = plan.trains.iter().map(|t| t.address).collect();
        let mut trains = all.clone();
        // in a random order, so that every home track gets a random train
        for i in (1..trains.len()).rev() {
            trains.swap(i, x.below(i as u64 + 1) as usize);
        }
        let mut z = Bench::on(plan.clone(), over);
        z.dt = 0.05;
        z.s.trains.clear();
        let mut homes = BTreeSet::new();
        trains.retain(|&a| {
            let t = plan.trains.iter().find(|t| t.address == a).unwrap();
            homes.insert(t.stops[0].tracks[0].sensor)
        });
        z.s.place_home();
        for &a in &trains {
            z.s.place(a, None);
        }
        if by_clock {
            let mut plan = plan.clone();
            for t in &mut plan.trains {
                t.every = [15, 20, 30][x.below(3) as usize];
                for s in &mut t.stops {
                    if s.wait > 0.0 && x.below(3) > 0 {
                        s.departs = Some(x.below(24 * 60) as u16);
                    }
                }
            }
            z.r.set_plan(plan);
            // the times below count with waiting for half an hour of the fastest model time
            z.r.clock.rate = super::super::clock::MAX_RATE;
        }
        // the clock makes trains wait, all of them at the worst, and real lines are long
        let measured = plan.sections.iter().any(|s| s.length.is_some());
        let (longest, least) = if by_clock || measured {
            (200, 300)
        } else {
            (60, 1500)
        };
        if z.r.state.power.is_none() {
            // some systems do not tell it
            z.command("power 1").unwrap();
        }
        for &a in &trains {
            z.command(&format!("train {a} 1")).unwrap();
        }
        let mut rides = 0;
        let mut still = 0;
        for _ in 0..1500 {
            z.run(1.0);
            z.no_accident();
            let moving = z.departures();
            rides += moving;
            still = if moving > 0 { 0 } else { still + 1 };
            assert!(
                still < longest,
                "nobody has moved for {longest} s: {:#}",
                z.state()["automation"]
            );
            match x.below(60) {
                0 => z.power_cut(2.0 + x.below(8) as f64),
                1..=4 => {
                    // a short loss of contact under a random train
                    let seen: Vec<u16> = z.s.occupied().into_iter().collect();
                    let b = seen[x.below(seen.len() as u64) as usize];
                    z.report(b, false);
                    z.run(0.3 + x.below(30) as f64 / 10.0);
                    if z.s.occupied().contains(&b) {
                        z.report(b, true);
                    }
                }
                5 => {
                    let a = trains[x.below(trains.len() as u64) as usize];
                    let on = x.below(3);
                    z.command(&format!("train {a} {}", on.min(1))).unwrap();
                }
                6 if x.below(4) == 0 => {
                    z.command("pause").unwrap();
                    z.run(5.0);
                    z.command("resume").unwrap();
                }
                8 if by_clock => {
                    match x.below(4) {
                        0 => z
                            .command(&format!("clock {} {}", x.below(24), x.below(60)))
                            .unwrap(),
                        // also faster than a user can set it, so that there is more traffic
                        1 => z.r.clock.rate = 5 + x.below(20) as u16,
                        _ => z.command("clock-run 0").unwrap(),
                    }
                    z.run(10.0);
                    z.command("clock-run 1").unwrap();
                }
                7 if restarts => {
                    let active = z.r.auto.runs.values().filter(|r| r.active()).count();
                    let offered = z.restart();
                    assert!(offered.len() + 1 >= active, "{active} {offered:?}");
                    z.restore(&offered);
                }
                _ => {}
            }
        }
        assert!(rides > least, "too little traffic: {rides}");
        z.command("trains-off").unwrap();
        let mut seconds = 0;
        while z.r.auto.runs.values().any(Run::active) {
            z.run(1.0);
            seconds += 1;
            assert!(seconds < 1200, "stuck: {:#}", z.state()["automation"]);
        }
        z.no_accident();
        let delay = plan.sections.iter().map(|u| u.free_delay);
        z.run(5.0 + delay.fold(0.0, f64::max));
        assert!(z.r.locks.is_empty());
        for r in z.r.auto.runs.values() {
            assert_eq!(z.at(r.address), [r.train.stops[0].tracks[0].sensor]);
        }
    }

    /// One or two contacts at every switch.
    fn with_contacts() -> Plan {
        let mut plan = Plan::test();
        for (i, v) in plan.switches.iter_mut().enumerate() {
            let first = 101 + 2 * i as u16;
            v.feedback.straight = (i % 3 != 0).then_some(first);
            v.feedback.diverging = (i % 3 != 1).then_some(first + 1);
        }
        plan
    }

    #[test]
    fn traffic_with_contacts() {
        let runs = [51, 52].map(|seed| {
            std::thread::spawn(move || traffic_on(&with_contacts(), seed, seed == 52, false, None))
        });
        runs.into_iter().for_each(|r| r.join().unwrap());
    }

    /// Whichever switch gets stuck, no train goes where it should not.
    #[test]
    fn traffic_with_a_stuck_switch() {
        let plan = with_contacts();
        let mut failed = 0;
        for i in (0..plan.switches.len()).step_by(4) {
            let mut z = Bench::on(plan.clone(), None);
            z.dt = 0.05;
            let homes: Vec<u16> = z.s.trains.iter().map(|t| t.address).collect();
            z.run(2.0);
            for a in homes {
                z.command(&format!("train {a} 1")).unwrap();
            }
            z.run(20.0);
            let address = plan.switches[i].address;
            z.s.stick(address);
            for _ in 0..240 {
                z.run(1.0);
                assert!(z.s.notices.is_empty(), "{address}: {:?}", z.s.notices);
                failed += usize::from(z.r.switch_failed(address));
            }
        }
        assert!(failed > 0);
    }

    /// The program is closed and started again many times in busy traffic.
    #[test]
    fn traffic_with_restarts() {
        let runs: Vec<_> = (1..=3)
            .map(|seed| std::thread::spawn(move || traffic(seed, true, seed == 3, None)))
            .collect();
        runs.into_iter().for_each(|r| r.join().unwrap());
    }

    /// With lengths of all sections.
    #[test]
    fn traffic_on_measured_tracks() {
        let run = |seed| traffic_on(&Plan::measured(), seed, seed == 41, false, None);
        let runs: Vec<_> = (41..=43)
            .map(|seed| std::thread::spawn(move || run(seed)))
            .collect();
        runs.into_iter().for_each(|r| r.join().unwrap());
    }

    /// Dense automatic operation over each of the other systems.
    #[test]
    fn traffic_on_other_systems() {
        let runs: Vec<_> = (21..)
            .zip(crate::stations::emulators::EMULATED)
            .map(|(seed, s)| std::thread::spawn(move || traffic(seed, false, false, Some(s))))
            .collect();
        runs.into_iter().for_each(|r| r.join().unwrap());
    }

    macro_rules! traffic {
        ($($name:ident $seed:literal)*) => { $(
            #[test]
            fn $name() {
                traffic($seed, false, false, None);
            }
        )* };
    }
    traffic! {
        traffic_1 1 traffic_2 2 traffic_3 3 traffic_4 4 traffic_5 5 traffic_6 6
    }

    #[test]
    fn traffic_by_the_clock() {
        let runs: Vec<_> = (11..=13)
            .map(|seed| std::thread::spawn(move || traffic(seed, false, true, None)))
            .collect();
        runs.into_iter().for_each(|r| r.join().unwrap());
    }

    /// Train 11 on its way, some seconds after the departure from Lipova 1.
    fn on_the_way(seconds: f64) -> Bench {
        let mut z = Bench::with(&[11, 14]);
        z.command("train 11 1").unwrap();
        while !z.at(11).contains(&15) {
            z.run(0.1);
        }
        z.run(seconds);
        z
    }

    fn speed(z: &Bench, a: u16) -> u8 {
        z.s.trains.iter().find(|v| v.address == a).unwrap();
        z.r.throttles.get(&a).map_or(0, |t| t.speed)
    }

    fn faulty(z: &Bench, a: u16, why: &str) {
        match z.stage(a) {
            Stage::Faulty(w) => assert!(w.contains(why), "{w}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(speed(z, a), 0);
        assert!(z.said("Fault"));
    }

    #[test]
    fn what_can_not_start() {
        let mut z = Bench::with(&[11, 14]);
        let refused = |z: &mut Bench, command: &str, why: &str| {
            let e = z.command(command).unwrap_err();
            assert!(e.contains(why), "{command}: {e}");
        };
        refused(&mut z, "train 16 1", "the track is empty");
        refused(&mut z, "train 999 1", "has no timetable");
        z.route("Sig-3-F", 5, "1").unwrap();
        refused(&mut z, "train 11 1", "cancel it first");
        z.r.drop_routes(z.t);
        z.command("power 0").unwrap();
        refused(&mut z, "train 11 1", "turn on the track power");
        z.command("power 1").unwrap();
        z.command("train 11 1").unwrap();
        // the same track is home for another one
        refused(&mut z, "train 12 1", "Train 11 stands there");
        // somebody else drives it
        let slot = z.s.receive(&encode::request_locomotive(14))[0][2];
        z.s.receive(&encode::acquire_slot(slot));
        z.command("train 14 1").unwrap();
        z.run(5.0);
        assert!(z.said("will not start"));
        assert!(!z.r.auto.runs.contains_key(&14));
        assert!(!z.r.auto.owners.values().any(|o| *o == 14));
    }

    #[test]
    fn user_can_not_interfere_by_mistake() {
        let mut z = on_the_way(1.0);
        for command in ["speed 11 10", "direction 11 1", "release 11"] {
            let e = z.command(command).unwrap_err();
            assert!(e.contains("runs automatically"), "{e}");
        }
        let id = z.state()["routes"][0]["id"].as_u64().unwrap();
        let e = z.command(&format!("cancel {id} 1")).unwrap_err();
        assert!(e.contains("the automatic operation"), "{e}");
        // neither its route nor its track is available
        assert!(z
            .route("Sig-2-D", 31, "1")
            .unwrap_err()
            .contains("Train 11"));
        assert!(z.command("switch 200 0 1").is_err());
        z.no_accident();
    }

    /// Functions belong to the user also during the ride, the train must not set them back.
    #[test]
    fn functions_by_hand_on_the_way() {
        let mut z = on_the_way(1.0);
        let own = z.r.throttles[&11].functions;
        z.command("function 11 0 0").unwrap();
        z.command("function 11 2 1").unwrap();
        z.command("function 11 7 1").unwrap();
        let wanted = own & !1 | 1 << 2 | 1 << 7;
        // it stops, turns and goes on, the choice stays
        for _ in 0..1200 {
            z.run(0.1);
            assert_eq!(z.r.throttles[&11].functions, wanted);
            if *z.stage(11) == Stage::Parked {
                break;
            }
        }
        assert!(!matches!(z.stage(11), Stage::Faulty(_)));
        z.no_accident();
    }

    #[test]
    fn higher_functions_of_a_timetable() {
        let mut plan = Plan::test();
        let train = plan.trains.iter_mut().find(|t| t.address == 11).unwrap();
        train.functions = vec![0, 10, 28];
        let mut z = Bench::on(plan, None);
        z.command("train 11 1").unwrap();
        z.run(3.0);
        assert_eq!(z.s.higher[&11], 1 << 10 | 1 << 28);
        assert_eq!(z.r.throttles[&11].functions, 1 | 1 << 10 | 1 << 28);
        // the group without any of them is left alone
        assert_eq!(z.sent.iter().filter(|b| b[0] == 0xED).count(), 2);
    }

    #[test]
    fn switched_off_before_the_departure() {
        let mut z = Bench::with(&[11]);
        z.command("train 11 1").unwrap();
        while !matches!(z.stage(11), Stage::Setting { .. }) {
            z.run(0.1);
        }
        z.command("train 11 0").unwrap();
        z.run(3.0);
        assert!(z.parked(11) && z.r.locks.is_empty());
        assert_eq!(z.at(11), [5]);
    }

    #[test]
    fn lost_train_keeps_its_track() {
        let mut z = Bench::with(&[14]);
        z.command("train 14 1").unwrap();
        z.command("train 14 0").unwrap();
        z.run(2.0);
        assert!(z.parked(14));
        z.report(8, false);
        z.run(10.0);
        let train = &z.state()["automation"]["trains"][0];
        assert_eq!(train["lost"], true, "{train}");
        let e = z.route("Sig-2-K", 3, "1").unwrap_err();
        assert!(e.contains("Train 14"), "{e}");
        let e = z.command("train-clear 14").unwrap_err();
        assert!(e.starts_with("CONFIRM"));
        z.command("train-clear 14 1").unwrap();
        assert!(z.r.auto.owners.is_empty());
    }

    #[test]
    fn parked_train_driven_by_hand() {
        let mut z = Bench::with(&[14]);
        z.command("train 14 1").unwrap();
        z.command("train 14 0").unwrap();
        z.run(2.0);
        z.command("acquire 14").unwrap();
        z.command("speed 14 20").unwrap();
        assert!(z.r.auto.runs.is_empty() && z.r.auto.owners.is_empty());
    }

    #[test]
    fn stop_and_continue() {
        for why in ["stop", "pause", "foreign", "panel", "power"] {
            let mut z = on_the_way(2.0);
            match why {
                "foreign" => z.receive(&encode::emergency_stop()),
                "panel" => {
                    z.panel = false;
                    z.run(7.0);
                    z.panel = true;
                }
                "power" => z.power_cut(10.0),
                c => z.command(c).unwrap(),
            }
            z.run(2.0);
            assert_eq!(speed(&z, 11), 0, "{why}");
            let place = z.at(11);
            z.run(200.0 * f64::from(u8::from(why != "power")));
            assert_eq!(z.at(11), place, "{why}");
            assert!(!z.parked(11));
            if why != "power" {
                assert_ne!(z.state()["automation"]["paused"], serde_json::Value::Null);
                z.command("resume").unwrap();
            }
            z.run(3.0);
            assert!(speed(&z, 11) > 0, "{why}");
            z.command("train 11 0").unwrap();
            for _ in 0..300 {
                z.run(1.0);
            }
            assert!(z.parked(11), "{why}: {:?}", z.stage(11));
            assert_eq!(z.at(11), [5], "{why}");
            z.no_accident();
        }
    }

    #[test]
    fn faults_stop_the_train() {
        // another throttle moves a switch in front of it
        let mut z = on_the_way(0.0);
        z.receive(&z.r.switch_command(202, false, true));
        z.run(0.5);
        faulty(&z, 11, "by another throttle");
        assert!(!z.r.locks.is_empty(), "everything stays locked");
        z.run(100.0);
        assert!(z.route("Sig-2-D", 31, "1").is_err());
        assert!(z.command("train 11 1").unwrap_err().contains("has a fault"));
        // the user drives it by hand and clears it
        z.command("speed 11 20").unwrap();
        z.command("speed 11 0").unwrap();
        z.command("train-clear 11 1").unwrap();
        assert!(z.r.locks.is_empty() && z.r.auto.owners.is_empty());

        // no sensor reports it any more, for example because it has derailed
        let mut z = on_the_way(2.0);
        z.s.trains.retain(|v| v.address != 11);
        z.run(80.0);
        assert!(matches!(z.stage(11), Stage::Riding { .. }));
        z.run(15.0);
        assert!(
            matches!(z.stage(11), Stage::Faulty(w) if w.contains("no sensor has reported it")),
            "{:?}",
            z.stage(11)
        );
        assert!(z.said("Fault") && z.r.throttles.get(&11).is_none_or(|t| t.speed == 0));

        // its sensor reports it: the ride may take any time, the line can be long
        let mut z = on_the_way(2.0);
        let train = z.s.trains.iter_mut().find(|v| v.address == 11);
        train.unwrap().crashed = true;
        z.run(400.0);
        assert!(matches!(z.stage(11), Stage::Riding { .. }));
        assert!(!z.said("Fault"));

        // the connection was lost
        let mut z = on_the_way(2.0);
        z.r.command(z.t, "train 14 1").unwrap();
        let wall = z.wall();
        z.r.handle_event(wall, z.t, &crate::lbserver::Event::Disconnected("x".into()));
        z.r.handle_event(wall, z.t, &crate::lbserver::Event::Connected);
        z.run(3.0);
        faulty(&z, 11, LOST);
        assert!(z.said("the connection to the command station failed during the ride"));
        assert_ne!(z.state()["automation"]["paused"], serde_json::Value::Null);

        // taken out of traffic by the user
        let mut z = on_the_way(2.0);
        z.command("train-take 11").unwrap();
        assert!(matches!(z.stage(11), Stage::Faulty(w) if w == TAKEN));
        assert_eq!(speed(&z, 11), 0);
        assert!(!z.said("Fault") && !z.r.locks.is_empty());
        let train = z.state()["automation"]["trains"][0].clone();
        assert!(
            train["section"].is_u64(),
            "its name stays on the plan: {train}"
        );
        z.command("speed 11 20").unwrap();
    }

    /// The command station turns the power off because of a short circuit and its slots go on
    /// claiming that it is on. The detectors then report everything as free.
    #[test]
    fn short_circuit_on_the_way() {
        let mut z = Bench::with(&[11]);
        z.command("train 11 1").unwrap();
        while !z.at(11).contains(&31) {
            z.run(0.5);
        }
        let message = z.s.short_circuit();
        z.receive(&message);
        for b in z.s.occupied() {
            z.report(b, false);
        }
        let (before, sent) = (z.at(11), z.sent.len());
        z.run(200.0);
        assert_eq!(z.r.state.power, Some(false));
        assert_eq!(z.at(11), before);
        // the end of a pulse for a switch may still come
        let starts = |b: &Vec<u8>| b[0] == 0xA0 && b[2] > 1 || b[0] == 0xB0 && b[2] & 0x10 != 0;
        let starts: Vec<_> = z.sent[sent..].iter().filter(|b| starts(b)).collect();
        assert!(starts.is_empty(), "{starts:02X?}");
        z.command("power 1").unwrap();
        for b in z.s.occupied() {
            z.report(b, true);
        }
        z.run(60.0);
        z.no_accident();
        assert_ne!(z.at(11), before, "it goes on by itself");
    }

    #[test]
    fn missed_section_does_not_matter() {
        let mut z = Bench::with(&[11]);
        z.command("train 11 1").unwrap();
        // section 15 is short and its sensor is dead
        z.dead = Some(15);
        while !z.at(11).contains(&31) {
            z.run(0.5);
        }
        assert!(z.said("did not notice"));
        assert!(!z.said("Fault"), "{:?}", z.stage(11));
        assert!(!z
            .r
            .auto
            .owners
            .contains_key(&z.r.plan.section_with(5).unwrap()));
    }

    /// Rides on until the message about a free section 15 gets lost, returns the messages
    /// that wake the detectors.
    fn lost_free() -> Bench {
        let mut z = on_the_way(0.0);
        z.s.detectors = Detectors::ReportAfterPowerOn;
        z.dead = Some(15);
        while z.at(11).contains(&15) {
            z.run(0.05);
        }
        z.run(0.2);
        z.dead = None;
        z.sent.clear();
        z
    }

    fn wakes(z: &Bench) -> usize {
        z.sent.iter().filter(|b| b[0] == 0x83).count()
    }

    #[test]
    fn lost_message_about_a_free_section() {
        let mut z = lost_free();
        let section = z.r.plan.section_with(15).unwrap();
        assert!(z.r.occupied(section));
        for _ in 0..1200 {
            z.run(0.1);
            if !z.r.occupied(section) {
                break;
            }
        }
        assert!(!z.r.occupied(section), "{:#?}", z.r.notices);
        assert_eq!(wakes(&z), 1);
        assert!(z.said("got lost"));
        z.run(10.0);
        assert!(!z.r.auto.owners.contains_key(&section) && !z.said("Fault"));
        z.run(200.0);
        assert_eq!(wakes(&z), 1);

        // a section that stays occupied is not asked about again and again
        let mut z = lost_free();
        z.dead = Some(15);
        z.run(300.0);
        assert_eq!(wakes(&z), 3);
        assert!(!z.said("Fault"), "{:#?}", z.r.notices);
    }

    /// The message that wakes the detectors must not undo a stop.
    #[test]
    fn stop_and_waking_of_detectors() {
        let woken = || {
            let mut z = lost_free();
            while wakes(&z) == 0 {
                z.run(0.05);
            }
            z.sent.clear();
            z
        };
        for stop in [encode::emergency_stop(), encode::power(false)] {
            let mut z = woken();
            z.receive(&stop);
            z.run(5.0);
            assert_eq!(z.sent.iter().filter(|b| **b == stop).count(), 1);
            assert_eq!(wakes(&z), 0);
            // much later it is only heard
            let mut z = woken();
            z.run(5.0);
            z.receive(&stop);
            z.run(5.0);
            assert_eq!(z.sent.iter().filter(|b| **b == stop).count(), 0);
        }
        // Stop just before it
        let mut z = lost_free();
        z.command("stop").unwrap();
        z.run(60.0);
        assert_eq!(wakes(&z), 0);
        // both in one moment
        let mut z = lost_free();
        let t = z.t;
        z.r.enqueue(t, encode::power(true));
        z.r.command(t, "stop").unwrap();
        z.run(5.0);
        assert_eq!(wakes(&z), 0);
    }

    /// Dense traffic in which the messages of the sensors get lost now and then.
    #[test]
    fn traffic_with_lost_messages() {
        let run = |every: u32| {
            let mut z = Bench::on(Plan::test(), None);
            z.dt = 0.05;
            z.s.place_home();
            z.s.detectors = Detectors::ReportAfterPowerOn;
            let mut homes = BTreeSet::new();
            let mut trains = Plan::test().trains;
            trains.retain(|t| homes.insert(t.stops[0].tracks[0].sensor));
            z.run(5.0);
            for t in &trains {
                z.command(&format!("train {} 1", t.address)).unwrap();
            }
            z.losses = Some((every, every));
            let (mut rides, mut still) = (0, 0);
            for _ in 0..1500 {
                z.run(1.0);
                let moving = z.departures();
                rides += moving;
                still = if moving > 0 { 0 } else { still + 1 };
                // a train that is stopped late may touch the buffers of a short track
                z.s.notices.retain(|n| !n.contains("no track leads on"));
                assert!(z.s.notices.is_empty(), "{every}: {:?}", z.s.notices);
                assert!(!z.said("Fault"), "{every}: {:#?}", z.r.notices);
                assert!(still < 120, "{every}: {:#}", z.state()["automation"]);
            }
            assert!(rides > 500, "{every}: {rides}");
            assert!(z.said("got lost"));
        };
        let runs = [23, 37, 61, 97].map(|every| std::thread::spawn(move || run(every)));
        runs.into_iter().for_each(|r| r.join().unwrap());
    }

    /// It stands at home the other way round than Hradlo thinks.
    #[test]
    fn train_leaves_to_the_other_side() {
        let mut z = Bench::with(&[11]);
        z.s.turn_round(11);
        z.command("train 11 1").unwrap();
        while !matches!(z.stage(11), Stage::Riding { .. }) {
            z.run(0.1);
        }
        let mut wrong = 0.0;
        while z.r.auto.runs[&11].active() {
            z.run(0.1);
            wrong += if z.at(11) == [5] { 0.0 } else { 0.1 };
            assert!(wrong < 3.0, "{:?}", z.at(11));
        }
        faulty(&z, 11, "it left to the other side");
        let section = z.r.plan.section_with(34).unwrap();
        assert_eq!(z.r.auto.owners.get(&section), Some(&11));
        assert!(z.r.faces_left(11, section).is_none());
        z.command("train-clear 11 1").unwrap();
        assert!(z.r.locks.is_empty() && z.r.auto.owners.is_empty());
    }

    /// Brings a train by a journey and sends it on in the same direction. Returns the section
    /// from which it came.
    fn sent_on(z: &mut Bench, between: impl Fn(&mut Bench)) -> u16 {
        z.send(17, 6, &[7]);
        z.arrives(17, 7);
        let from = z.r.sensor(z.r.auto.brought[&17].from).unwrap();
        between(z);
        z.send(17, 7, &[11, 6]);
        for _ in 0..600 {
            if matches!(z.stage(17), Stage::Riding { .. }) {
                assert!(!z.at(17).contains(&from));
                return from;
            }
            z.run(0.1);
        }
        panic!("{}", z.r.automation_json());
    }

    /// The last wagon gets a contact again in the section from which the train has come.
    #[test]
    fn end_of_a_leaving_train_flickers() {
        let mut z = Bench::with(&[17]);
        let from = sent_on(&mut z, |_| {});
        for _ in 0..3 {
            z.report(from, true);
            z.run(0.2);
            z.report(from, false);
            z.run(0.1);
        }
        z.report(from, true);
        z.run(2.0);
        z.report(from, false);
        z.arrives(17, 6);
        assert!(!z.said("other side"), "{:?}", z.r.notices);
    }

    /// Somebody has turned it round on the track to which Hradlo has brought it.
    #[test]
    fn brought_train_leaves_to_the_other_side() {
        let mut z = Bench::with(&[17]);
        let from = sent_on(&mut z, |z| z.s.turn_round(17));
        let mut wrong = 0.0;
        while z.r.auto.runs[&17].active() {
            z.run(0.1);
            wrong += if z.at(17).contains(&from) { 0.1 } else { 0.0 };
            assert!(wrong < GOES_BACK + 1.0, "{:?}", z.at(17));
        }
        faulty(&z, 17, "it left to the other side");
        assert!(wrong > 0.0);
    }

    /// After driving by hand nothing is known about its direction.
    #[test]
    fn brought_train_driven_by_hand() {
        let mut z = Bench::with(&[17]);
        let from = sent_on(&mut z, |z| {
            z.command("acquire 17").unwrap();
            z.run(2.0);
            z.command("speed 17 10").unwrap();
            z.run(0.3);
            z.command("speed 17 0").unwrap();
            z.run(2.0);
            assert!(!z.r.auto.brought.contains_key(&17));
            z.command("release 17").unwrap();
            z.run(1.0);
        });
        z.report(from, true);
        z.run(OVERRUN + 0.5);
        faulty(&z, 17, "it left to the other side");
    }

    /// Whoever may have been lifted from the track may be turned round.
    #[test]
    fn arrival_is_forgotten() {
        let brought = || {
            let mut z = Bench::with(&[17]);
            z.send(17, 6, &[7]);
            z.arrives(17, 7);
            assert!(z.r.auto.brought.contains_key(&17));
            z
        };
        let known = |z: &Bench| z.r.auto.brought.contains_key(&17);
        let mut z = brought();
        z.command("train-clear 17 1").unwrap();
        assert!(!known(&z));
        let mut z = brought();
        z.power_cut(1.0);
        assert!(!known(&z));
        // others do not report a released locomotive
        let mut z = brought();
        z.r.state.bridged = true;
        z.run(0.5);
        assert!(!known(&z));
        // a slot about which only the speed is known
        let mut z = brought();
        z.receive(&encode::with_checksum(&[0xA0, 99, 40]));
        z.run(0.5);
        assert!(!known(&z));
        let mut z = brought();
        z.restart();
        assert!(!known(&z));
    }

    #[test]
    fn overrun_at_a_station_is_reported() {
        let mut z = Bench::with(&[11]);
        let mut plan = z.r.plan.clone();
        let t = plan.trains.iter_mut().find(|t| t.address == 11).unwrap();
        t.stops[1].tracks[0].time = 60.0;
        z.r.can_change_plan(&plan).unwrap();
        z.r.set_plan(plan);
        z.command("train 11 1").unwrap();
        for _ in 0..200 {
            z.run(1.0);
        }
        assert!(z.said("Shorten its stopping time"), "{:?}", z.r.notices);
        assert_eq!(speed(&z, 11), 0);
        assert!(z.s.notices.is_empty());
    }

    #[test]
    fn route_that_fails_before_the_start() {
        let mut z = Bench::with(&[11]);
        z.command("switch 200 0").unwrap();
        z.command("train 11 1").unwrap();
        while !matches!(z.stage(11), Stage::Setting { .. }) {
            z.run(0.05);
        }
        z.report(29, true);
        z.run(0.5);
        assert!(z.said("keeps waiting"));
        assert!(z.r.locks.is_empty());
        z.run(20.0);
        assert!(matches!(z.stage(11), Stage::Asking { .. }));
        z.report(29, false);
        z.run(15.0 + DEPARTURE_DELAY);
        assert!(matches!(z.stage(11), Stage::Riding { .. }));
    }

    #[test]
    fn changes_of_the_timetable_on_the_way() {
        let mut z = on_the_way(2.0);
        let plan = z.r.plan.clone();
        let index = plan.trains.iter().position(|t| t.address == 11).unwrap();
        let mut faster = plan.clone();
        faster.trains[index].line_speed = 90;
        faster.trains[index].stops[1].tracks[0].time = 3.0;
        assert_eq!(z.r.can_change_plan(&faster), Ok(()));
        z.r.set_plan(faster);
        assert_eq!(z.r.auto.runs[&11].train.line_speed, 90);
        for change in [
            |t: &mut Plan, i: usize| drop(t.trains.remove(i)),
            |t: &mut Plan, i: usize| t.trains[i].stops[1].tracks[0].sensor = 9,
            |t: &mut Plan, _| t.sections[0].slow = true,
        ] {
            let mut other = z.r.plan.clone();
            change(&mut other, index);
            assert!(z.r.can_change_plan(&other).is_err());
        }
        // trains that do not run may change
        let mut other = z.r.plan.clone();
        other.trains.retain(|t| t.address == 11);
        assert_eq!(z.r.can_change_plan(&other), Ok(()));
    }

    #[test]
    fn highest_speed_of_sections() {
        let mut z = Bench::with(&[5]);
        let mut plan = z.r.plan.clone();
        let t = plan.trains.iter_mut().find(|t| t.address == 5).unwrap();
        (t.station_speed, t.line_speed) = (30, 70);
        // one percent is one km/h
        let mut service = crate::service::Service::default();
        plan.scale = Some(100);
        let record = service.locomotives.entry(5).or_default();
        record.measured(50, 50.0 / 3.6);
        z.r.set_service(service);
        // behind the station, then a limit lower than the station speed, then none
        for (sensor, speed) in [(2, 60), (32, 50), (30, 5)] {
            let s = plan.sections.iter_mut().find(|s| s.sensor == Some(sensor));
            s.unwrap().max_kmh = Some(speed);
        }
        z.r.set_plan(plan);
        z.command("train 5 1").unwrap();
        let mut fastest = BTreeMap::new();
        while fastest.len() < 3 || !z.at(5).iter().any(|s| [15, 16].contains(s)) {
            z.run(0.1);
            if let [only] = z.at(5)[..] {
                let top = fastest.entry(only).or_insert(0);
                *top = speed(&z, 5).max(*top);
            }
        }
        for (sensor, limit) in [(2, 60), (32, 50), (30, 30)] {
            if let Some(&top) = fastest.get(&sensor) {
                assert!(top <= coded(limit.into()), "{sensor}: {top}, {fastest:?}");
            }
        }
        assert_eq!(fastest[&32], coded(50.0), "{fastest:?}");
    }

    /// The section with switches behind a station goes on far along the line.
    #[test]
    fn speeds_up_behind_the_switches() {
        let mut z = Bench::with(&[5]);
        // slow enough to stay in the sections with switches for a long time
        let mut plan = z.r.plan.clone();
        let t = plan.trains.iter_mut().find(|t| t.address == 5).unwrap();
        (t.station_speed, t.line_speed) = (10, 70);
        z.r.can_change_plan(&plan).unwrap();
        z.r.set_plan(plan);
        let (slow, fast) = (coded(10.0), coded(70.0));
        z.command("train 5 1").unwrap();
        while !z.at(5).contains(&2) {
            z.run(0.1);
        }
        z.run(SPEED_UP - 1.0);
        assert_eq!(speed(&z, 5), slow);
        z.run(2.0);
        assert_eq!(speed(&z, 5), fast);
        assert!(!z.at(5).contains(&32), "it is still in the same section");
        // on the way in it stays slow, no matter how long it takes
        while !z.at(5).iter().any(|s| [15, 16].contains(s)) {
            z.run(0.1);
        }
        let mut seconds = 0.0;
        while matches!(z.stage(5), Stage::Riding { .. }) {
            assert_eq!(speed(&z, 5), slow);
            z.run(0.1);
            seconds += 0.1;
        }
        assert!(seconds > SPEED_UP + 1.0, "{seconds}");
        z.no_accident();
    }

    /// A driver needs a while after the signal clears, in a station and on the line too.
    #[test]
    fn trains_do_not_start_with_the_signal() {
        let mut z = Bench::with(&[11, 14]);
        z.command("train 11 1").unwrap();
        let mut waits = vec![];
        let mut ready = None;
        // an occupied section in front of the station holds it on the line for a while
        for i in 0..6000 {
            if i == 100 {
                z.report(1, true);
            }
            if i == 1500 {
                z.report(1, false);
            }
            z.run(0.1);
            let standing = speed(&z, 11) == 0;
            match z.stage(11) {
                Stage::Setting { ready: Some(_), .. } if standing => {
                    ready.get_or_insert(z.t);
                }
                Stage::Riding { .. } => {
                    if let Some(since) = ready.take() {
                        let at_home = z.r.auto.runs[&11].origin().standing;
                        waits.push((at_home, (z.t - since).as_secs_f64()));
                    }
                }
                _ => ready = None,
            }
        }
        let near = |a: f64, b: f64| (a - b).abs() < 0.5;
        assert!(
            waits.iter().any(|w| w.0) && waits.iter().any(|w| !w.0),
            "{waits:?}"
        );
        for (station, seconds) in waits {
            let expected = if station {
                DEPARTURE_DELAY
            } else {
                SIGNAL_DELAY
            };
            assert!(near(seconds, expected), "{station} {seconds}");
        }
        z.no_accident();
    }

    /// Runs until the train enters the section.
    fn enters(z: &mut Bench, a: u16, section: u16) {
        for _ in 0..4000 {
            if z.at(a).contains(&section) {
                return;
            }
            z.run(0.1);
        }
        panic!("it has not got to {section}: {:?}", z.at(a));
    }

    /// Speeds of the train at the moments when it enters the given sections.
    fn speeds_in(z: &mut Bench, a: u16, sections: &[u16]) -> Vec<u8> {
        z.command(&format!("train {a} 1")).unwrap();
        let seen = sections.iter().map(|&s| {
            enters(z, a, s);
            z.run(0.2);
            speed(z, a)
        });
        seen.collect()
    }

    /// At stop the train goes on into the section with the switch, slows down there, waits in
    /// front of the switch and the switch then moves in front of it.
    #[test]
    fn stops_later_in_a_long_section() {
        let (station, line) = (coded(60.0), coded(100.0));
        // the locomotive may have its own time there, it counts only for the right side
        let own = |time, from| {
            let mut plan = Plan::signal_at_the_switch(8.0).with_drives();
            let l = plan.locomotives.iter_mut().find(|l| l.address == 17);
            let drive = l.unwrap().drive.as_mut().unwrap();
            drive.stops.push(crate::driving::Stopping {
                sensor: 1,
                from,
                time,
                other: None,
            });
            plan
        };
        for (seconds, plan) in [
            (0.0, Plan::signal_at_the_switch(0.0)),
            (8.0, Plan::signal_at_the_switch(8.0)),
            (6.0, own(6.0, Side::Right)),
            (8.0, own(6.0, Side::Left)),
        ] {
            let mut z = Bench::with_on(&[17], plan.clone());
            assert_eq!(speeds_in(&mut z, 17, &[29, 31, 1]), [line, line, station]);
            z.no_accident();
            // a route from the other side leads to its track
            let mut z = Bench::with_on(&[17], plan);
            speeds_in(&mut z, 17, &[29]);
            z.route("Sig-3-D", 11, "").unwrap();
            let rides = |z: &Bench| z.r.auto.runs[&17].speed > 0;
            enters(&mut z, 17, 1);
            let mut rolled = 0.0;
            while rides(&z) {
                assert!(rolled < 20.0, "it does not stop");
                z.run(0.1);
                rolled += 0.1;
            }
            let expected = f64::max(seconds, NO_ROUTE);
            assert!((rolled - expected).abs() < 0.5, "{seconds}: {rolled}");
            z.run(20.0);
            assert!(!rides(&z));
            assert!(z.at(17).contains(&1) && !z.at(17).contains(&11));
            // the switch moves in front of the train, not under it
            assert!(z.command("switch 205 0 1").is_ok());
            z.run(1.0);
            assert!(!z.r.state.switches[&205]);
            z.cancel_from("Sig-3-D");
            for _ in 0..1000 {
                if z.at(17) == [11] {
                    break;
                }
                z.run(0.1);
            }
            assert_eq!(z.at(17), [11]);
            assert!(z.r.state.switches[&205]);
            z.run(20.0);
            z.no_accident();
        }
    }

    /// It stops in time even if it has got the route, but the switch has not moved yet.
    #[test]
    fn stops_in_front_of_a_slow_switch() {
        let mut z = Bench::with_on(&[17], Plan::signal_at_the_switch(8.0));
        speeds_in(&mut z, 17, &[29]);
        z.route("Sig-3-D", 11, "").unwrap();
        enters(&mut z, 17, 1);
        z.command("switch 205 0 1").unwrap();
        z.run(7.4);
        let hand = z.r.locks_from(z.signal("Sig-3-D"))[0];
        z.command(&format!("cancel {hand} 1")).unwrap();
        let mut rolled = 7.4;
        while z.r.auto.runs[&17].speed > 0 {
            assert!(rolled < 20.0, "it does not stop");
            z.run(z.dt);
            rolled += z.dt;
        }
        assert!(matches!(z.stage(17), Stage::Setting { .. }));
        assert!((7.0..8.5).contains(&rolled), "{rolled}");
    }

    /// Hradlo is closed when the train is already on the switch behind the signal: it keeps
    /// its route and no other one is set for it.
    #[test]
    fn restart_on_the_switch_behind_the_signal() {
        for wait in [0.5, 2.0, 5.0, 8.0, 11.0] {
            let mut z = Bench::with_on(&[17], Plan::signal_at_the_switch(8.0));
            speeds_in(&mut z, 17, &[1]);
            z.run(wait);
            let riding = matches!(z.stage(17), Stage::Riding { visited: 0, .. });
            let run = &z.r.auto.runs[&17];
            let route = run.origin().moves[run.last_move.1].route;
            assert_eq!(z.restart(), [17], "{wait}");
            z.restore(&[17]);
            z.run(1.0);
            let run = &z.r.auto.runs[&17];
            if riding {
                assert!(matches!(run.stage, Stage::Riding { .. }), "{:?}", run.stage);
                assert_eq!(run.origin().moves[run.last_move.1].route, route, "{wait}");
            }
            z.run(60.0);
            z.no_accident();
            assert!(!matches!(z.stage(17), Stage::Faulty(_)), "{wait}");
            assert!(!z.at(17).contains(&1), "{wait}: {:?}", z.at(17));
        }
    }

    /// Trains wait in front of the switch in dense traffic too, also when they may follow
    /// each other on the line.
    #[test]
    fn traffic_with_a_signal_at_the_switch() {
        let run = |plan: Plan, seed: u64| {
            traffic_on(&plan, seed, seed.is_multiple_of(2), false, None);
        };
        let plan = |seed| match seed {
            51..=54 => Plan::signal_at_the_switch(8.0),
            _ => Plan::signals_on_the_line(),
        };
        let runs = [51, 52, 53, 54, 61, 62, 63, 64]
            .map(|seed| std::thread::spawn(move || run(plan(seed), seed)));
        runs.into_iter().for_each(|r| r.join().unwrap());
    }

    #[test]
    fn end_of_the_program() {
        let mut z = on_the_way(2.0);
        z.r.shut_down(z.t);
        z.run(2.0);
        assert!(z.r.auto.runs.is_empty() && z.r.throttles.is_empty() && z.r.locks.is_empty());
        let slot = z.sent.iter().rev().find(|b| b[0] == 0xA0).unwrap();
        assert_eq!(slot[2], 0, "the last speed is zero");
    }

    /// Every fourth of 160 other seeds, with restarts in half of them. The four
    /// tests run at the same time, about a minute: cargo test --lib -- --ignored
    fn traffic_many(part: u64) {
        for seed in (0..40).map(|n| 100 + n * 4 + part) {
            println!("seed {seed}");
            traffic(seed, seed / 4 % 2 == 0, seed / 8 % 3 == 0, None);
        }
    }

    macro_rules! traffic_many {
        ($($name:ident $part:literal)*) => { $(
            #[test]
            #[ignore = "long"]
            fn $name() {
                traffic_many($part);
            }
        )* };
    }
    traffic_many! {
        traffic_many_1 0 traffic_many_2 1 traffic_many_3 2 traffic_many_4 3
    }
}
