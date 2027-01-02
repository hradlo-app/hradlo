//! Control: commands from the panel, the queue of messages for the command
//! station and safeguards (lost panel, lost connection, switch under a train).
//!
//! No thread and no network: time and events come from outside, so all of it can be tested.

use crate::lang::pick;
use crate::tr;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Write;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::encode;
use crate::journal::{Kind, Record};
use crate::lbserver::{parse_line, Event, Line};
use crate::loconet::{decode, Message, F0_F4, F5_F8, GROUPS, HIGHER};
use crate::plan::Plan;
use crate::routes::Tracks;
use crate::signals::{self, Aspect};
use crate::state::State;
use crate::stations::System;
use crate::vehicle_address::{shown, split};

mod aspects;
mod automation;
mod blocks;
pub mod clock;
mod coupling;
mod delivery;
mod detectors;
mod drivers;
mod feedback;
mod interlocking;
mod journeys;
mod listing;
pub mod marks;
mod measuring;
mod peers;
pub mod positions;
mod programming;
mod rolling;
mod rules;
mod stations;
mod statistics;
mod traffic;
#[cfg(test)]
mod trials;
mod turntables;
mod upkeep;
mod wagons;
mod waiting;
mod whereabouts;

use listing::Listing;

/// Without a live page in a browser trains are stopped after this time.
pub const PANEL_TIMEOUT: Duration = Duration::from_secs(6);
/// The command station forgets a locomotive it has not heard about for some 200 s.
const REFRESH: Duration = Duration::from_secs(60);
/// The command station repeats the speed of a locomotive all the time, but not always its
/// functions. A decoder that has lost the power for a moment then drives on without lights.
const FUNCTIONS_REPEAT: Duration = Duration::from_secs(5);
/// Between two such packets. The command station has room only for a few at a time.
const REPEAT_GAP: Duration = Duration::from_millis(300);
/// How long after a refused one the next is tried, twice as long after every other refusal.
const REFUSED_PAUSE: Duration = Duration::from_secs(1);
const LONGEST_PAUSE: Duration = Duration::from_secs(60);
const ACK_TIMEOUT: Duration = Duration::from_millis(500);
const SLOT_TIMEOUT: Duration = Duration::from_millis(1500);
/// A LocoNet command station that has said nothing for this long gets a question.
const QUIET: Duration = Duration::from_secs(4);
/// After so many questions without any answer the connection is dead.
const QUESTIONS: u8 = 2;
const PULSE: Duration = Duration::from_millis(150);

struct Throttle {
    slot: Option<u8>,
    stat: u8,
    /// as coded in LocoNet: 0 or 2-127
    speed: u8,
    forward: bool,
    /// bit N = function N (F0-F28)
    functions: u32,
    /// the command station has confirmed that we control the locomotive
    owned: bool,
    force: bool,
    requested: Instant,
    attempts: u8,
    refreshed: Instant,
    /// When its functions were last sent again, and the groups that are still to be sent.
    repeated: Instant,
    to_repeat: u32,
}

struct Queued {
    not_before: Instant,
    data: Vec<u8>,
    urgent: bool,
    /// Functions sent again without any change, not worth a record.
    repeat: bool,
}

/// Could this command of the panel set a train in motion?
pub fn may_start(command: &str) -> bool {
    match command.split_whitespace().collect::<Vec<_>>()[..] {
        ["speed" | "train" | "power" | "accept-from", .., value] => value != "0",
        ["resume" | "consent" | "dispatch" | "route" | "shunt" | "mark" | "queue" | "turn-line", ..] => {
            true
        }
        _ => false,
    }
}

pub struct Controller {
    pub state: State,
    simulator: bool,
    address: String,
    /// What the command station says about itself after connecting.
    station: String,
    system: System,
    throttles: BTreeMap<u16, Throttle>,
    /// Locomotives that somebody else controlled when we asked for them.
    foreign: BTreeSet<u16>,
    /// F9-F28 as somebody last set them. Slots do not have them, so they can not be asked for.
    higher: BTreeMap<u16, u32>,
    queue: VecDeque<Queued>,
    /// Ends of pulses that did not go out before the connection was lost.
    unfinished: Vec<Vec<u8>>,
    /// Sent and not confirmed yet, in the order in which they went out.
    unconfirmed: VecDeque<delivery::Unconfirmed>,
    /// How many times in a row the command station has not taken a message.
    failures: BTreeMap<Vec<u8>, u8>,
    /// Switches whose contacts have not confirmed our command yet.
    awaited: BTreeMap<u16, feedback::Awaited>,
    /// The next answer to a packet for a decoder belongs to repeated functions.
    repeating: bool,
    /// The last repeated group, how many in a row were refused and when the next may go.
    last_repeat: (u16, u32),
    refusals: u32,
    repeat_from: Instant,
    unanswered: u32,
    /// When the command station last said anything, or was last asked to, and how many
    /// such questions it has not answered.
    quiet: (Instant, u8),
    /// The connection looks open, but nothing comes through it.
    silent: bool,
    /// None = the state of all sensors is known, or nothing may be sent.
    asking: Option<detectors::Asking>,
    power_cycle: detectors::PowerCycle,
    /// Sections whose sensors may have been misheard, and when the detectors were last woken
    /// because of them.
    doubts: Vec<detectors::Doubt>,
    woken: Option<Instant>,
    /// Trains that may still roll on after they have stopped.
    rolling: Vec<rolling::Rolling>,
    peers: peers::Peers,
    panel: Instant,
    drivers: drivers::Drivers,
    /// How many times everything was stopped on request, see `stopped_since`.
    stops: u64,
    notices: VecDeque<(u64, u128, String)>,
    last_notice: u64,
    /// What has not been written to the record of the day yet; None = nobody writes it.
    records: Option<Vec<Record>>,
    plan: Plan,
    /// What the signals (index in the plan) show, by the messages from the command station.
    aspects: BTreeMap<usize, Aspect>,
    /// What they were asked to show last.
    asked_aspects: BTreeMap<usize, Aspect>,
    /// Signals of an automatic block that somebody has put to stop by hand.
    held_blocks: BTreeSet<usize>,
    /// Lines with an automatic block for both directions.
    lines: Vec<blocks::Line>,
    /// Stations of the plan and which of them the user operates.
    stations: stations::Stations,
    /// The same for the distant signals of the plan.
    distant_aspects: BTreeMap<usize, Aspect>,
    asked_distant: BTreeMap<usize, Aspect>,
    /// Last known positions of outputs, and signals that have not got all of theirs yet.
    outputs: signals::Heard,
    unsettled: BTreeMap<aspects::Lamps, Instant>,
    /// Routes possible on the current plan, and those that are set.
    tracks: Tracks,
    locks: Vec<interlocking::Lock>,
    last_route: u16,
    /// Last known occupancy and when a section was last vacated.
    occupied_before: BTreeMap<u16, bool>,
    cleared: BTreeMap<u16, Instant>,
    distrust_until: Instant,
    /// Wall clock time of some moment, to convert the others.
    wall: (SystemTime, Instant),
    auto: automation::Automation,
    memory: positions::Memory,
    clock: clock::Clock,
    /// The minute of the model time that the command station has been told.
    told_minute: Option<u16>,
    /// What the model time has asked of the lights last. A light changed by hand stays
    /// so until its next time.
    lit: BTreeMap<u16, bool>,
    prog: programming::Programming,
    traffic: traffic::Traffic,
    upkeep: upkeep::Upkeep,
    statistics: statistics::Statistics,
    measuring: measuring::Measuring,
    rules: rules::Rules,
    wagons: wagons::Wagons,
    waiting: waiting::Waiting,
    /// Only for names on the plan.
    whereabouts: whereabouts::Whereabouts,
    /// One for every turntable of the plan.
    bridges: Vec<turntables::Bridge>,
    /// The command station has to be asked where its own turntables stand.
    ask_bridges: bool,
    /// Locomotives with a picture and a number that changes with it.
    pub pictures: BTreeMap<u16, u64>,
    listing: Listing,
    /// Grows with every change of the plan; tells the pages when to reload it.
    pub version: u64,
}

fn text_json(s: &str) -> String {
    let mut v = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => v.push_str("\\\""),
            '\\' => v.push_str("\\\\"),
            c if (c as u32) < 0x20 => drop(write!(v, "\\u{:04x}", c as u32)),
            c => v.push(c),
        }
    }
    v.push('"');
    v
}

/// Do both messages set the same thing, so that the newer one replaces the older?
fn same_command(a: &[u8], b: &[u8]) -> bool {
    let packet = |b: &[u8]| match decode(b) {
        Ok(Message::HigherFunctions {
            locomotive, mask, ..
        }) => Some((locomotive, mask)),
        _ => None,
    };
    a[..2] == b[..2] && (a[0] != 0xED || packet(a) == packet(b))
}

fn json_list(items: impl Iterator<Item = String>) -> String {
    items.collect::<Vec<_>>().join(",")
}

impl Controller {
    pub fn new(address: String, simulator: bool, now: Instant) -> Self {
        Controller {
            state: State::default(),
            simulator,
            address,
            station: String::new(),
            system: System::LbServer,
            throttles: BTreeMap::new(),
            foreign: BTreeSet::new(),
            higher: BTreeMap::new(),
            queue: VecDeque::new(),
            unfinished: vec![],
            unconfirmed: VecDeque::new(),
            failures: BTreeMap::new(),
            awaited: BTreeMap::new(),
            repeating: false,
            last_repeat: (0, 0),
            refusals: 0,
            repeat_from: now,
            unanswered: 0,
            quiet: (now, 0),
            silent: false,
            asking: None,
            power_cycle: detectors::PowerCycle::default(),
            doubts: vec![],
            woken: None,
            rolling: vec![],
            peers: peers::Peers::new(),
            panel: now,
            drivers: BTreeMap::new(),
            stops: 0,
            notices: VecDeque::new(),
            last_notice: 0,
            records: None,
            plan: Plan::default(),
            aspects: BTreeMap::new(),
            asked_aspects: BTreeMap::new(),
            held_blocks: BTreeSet::new(),
            lines: vec![],
            stations: stations::Stations::default(),
            distant_aspects: BTreeMap::new(),
            outputs: signals::Heard::default(),
            unsettled: BTreeMap::new(),
            asked_distant: BTreeMap::new(),
            tracks: Tracks::default(),
            locks: vec![],
            last_route: 0,
            occupied_before: BTreeMap::new(),
            cleared: BTreeMap::new(),
            distrust_until: now,
            wall: (SystemTime::now(), now),
            auto: automation::Automation::default(),
            memory: positions::Memory::default(),
            clock: clock::Clock::default(),
            lit: BTreeMap::new(),
            prog: programming::Programming::default(),
            traffic: traffic::Traffic::default(),
            upkeep: upkeep::Upkeep::new(now),
            statistics: statistics::Statistics::new(now),
            measuring: measuring::Measuring::default(),
            rules: rules::Rules::default(),
            wagons: wagons::Wagons::default(),
            waiting: waiting::Waiting::default(),
            whereabouts: whereabouts::Whereabouts::default(),
            bridges: vec![],
            ask_bridges: true,
            told_minute: None,
            pictures: BTreeMap::new(),
            listing: Listing::default(),
            version: 0,
        }
    }

    /// Kind of the command station.
    pub fn set_system(&mut self, system: System) {
        self.system = system;
        self.state.bridged = !system.is_loconet();
    }

    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    /// The drawing must not change under a set route.
    pub fn can_change_plan(&self, new: &Plan) -> Result<(), String> {
        self.can_change_trains(new)?;
        self.can_couple(new)?;
        if self.has_routes() && !self.plan.same_tracks(new) {
            return Err(tr!(
                "cancel the train routes that are set first",
                "nejdřív zrušte postavené jízdní cesty",
                "lösen Sie zuerst die eingestellten Fahrstraßen auf"
            ));
        }
        Ok(())
    }

    /// Names that come from the program are translated, so call it again with the same
    /// plan after the language changes.
    pub fn set_plan(&mut self, plan: Plan) {
        let plan = plan.with_track_ends();
        let redraw = self.version == 0 || !self.plan.same_tracks(&plan);
        // the same plan in another language must not spoil an unfinished edit of it
        let changed = self.version == 0 || self.plan != plan;
        self.directions_changed(&plan);
        self.upkeep_follows(&plan);
        self.rules_follow(&plan);
        self.plan = plan;
        self.state.follow(&self.plan);
        self.whereabouts_follow();
        // there may be new sensors
        self.ask_detectors();
        self.version += u64::from(changed);
        if redraw {
            self.forget_aspects();
            self.held_blocks.clear();
            self.empty_queue();
            self.locks.clear();
            self.rolling.clear();
            self.forget_bridges();
            self.rebuild_tracks();
            self.lines.clear();
        }
        self.marks_follow();
        self.find_lines();
        self.find_stations();
        self.trains_changed(redraw);
    }

    /// The plan for the web pages, with its train routes and mistakes in timetables.
    pub fn published_plan(&self) -> String {
        format!(
            "{{\"version\":{},\"plan\":{},\"routes\":{},\"refused\":{},\"keys\":{},\"mistakes\":{{{}}},\"arrivals\":{{{}}},\"sides\":{}}}",
            self.version,
            self.plan.json(),
            self.routes_json(),
            serde_json::to_string(&self.tracks.refused).expect("plain data"),
            serde_json::to_string(&self.tracks.keys(&self.plan)).expect("plain data"),
            self.timetable_mistakes(),
            self.all_arrivals(),
            serde_json::to_string(&self.tracks.sides(&self.plan)).expect("plain data")
        )
    }

    /// From now on `take_records` has to be called often.
    pub fn keep_records(&mut self) {
        self.records.get_or_insert_default();
    }

    pub fn record(&mut self, kind: Kind, text: impl Into<String>) {
        if let Some(all) = &mut self.records {
            all.push(Record {
                time: SystemTime::now(),
                kind,
                text: text.into(),
            });
        }
    }

    pub fn take_records(&mut self) -> Vec<Record> {
        self.records
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    pub fn notify(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.record(Kind::Notice, text.as_str());
        let ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        self.last_notice += 1;
        self.notices.push_back((self.last_notice, ms, text));
        if self.notices.len() > 50 {
            self.notices.pop_front();
        }
    }

    // ------------------------------------------------------------ queue

    fn enqueue(&mut self, not_before: Instant, data: Vec<u8>) {
        self.queue.push_back(Queued {
            not_before,
            data,
            urgent: false,
            repeat: false,
        });
    }

    /// Command for a slot; replaces an older unsent command of the same kind.
    fn replace_queued(&mut self, now: Instant, data: Vec<u8>, urgent: bool) {
        self.queue.retain(|p| !same_command(&p.data, &data));
        let p = Queued {
            not_before: now,
            data,
            urgent,
            repeat: false,
        };
        if urgent {
            self.queue.push_front(p);
        } else {
            self.queue.push_back(p);
        }
    }

    /// The next message to send. One at a time, until the previous one is confirmed; only
    /// urgent ones do not wait.
    pub fn next_to_send(&mut self, now: Instant) -> Option<Vec<u8>> {
        if !self.state.connected {
            return None;
        }
        self.expire_unconfirmed(now);
        let p = loop {
            let i = self.next_ready(now)?;
            if !self.queue[i].urgent && !self.unconfirmed.is_empty() {
                return None;
            }
            let p = self.queue.remove(i)?;
            if self.may_send(&p.data) {
                break p;
            }
        };
        self.on_its_way(now, &p.data);
        self.program_sent(now, &p.data);
        if p.repeat {
            self.repeating = true;
            self.expect_echo(&p.data);
        } else {
            if p.data[0] == 0xED {
                self.repeating = false;
            }
            self.message_sent(&p.data);
        }
        Some(p.data)
    }

    fn set_power(&mut self, now: Instant, on: bool) {
        self.queue.retain(|p| !matches!(p.data[0], 0x82 | 0x83));
        if !on {
            self.stop_own(now);
            self.empty_queue();
        }
        self.queue.push_front(Queued {
            not_before: now,
            data: encode::power(on),
            urgent: !on,
            repeat: false,
        });
    }

    /// Nothing is left to send, and the command station has taken everything.
    pub fn queue_empty(&self) -> bool {
        self.queue.is_empty() && self.unconfirmed.is_empty()
    }

    /// Nobody can ask signals what they show.
    fn forget_aspects(&mut self) {
        self.aspects.clear();
        self.asked_aspects.clear();
        self.distant_aspects.clear();
        self.asked_distant.clear();
        self.outputs.clear();
        self.unsettled.clear();
    }

    /// Stops everything this program drives.
    fn stop_own(&mut self, now: Instant) -> bool {
        let moving: Vec<u16> = self
            .throttles
            .iter()
            .filter(|l| l.1.speed > 0)
            .map(|l| *l.0)
            .collect();
        for &a in &moving {
            self.speed(now, a, 0);
        }
        !moving.is_empty()
    }

    // ------------------------------------------------------------ events

    pub fn handle_event(&mut self, time: SystemTime, now: Instant, u: &Event) {
        self.wall = (time, now);
        let power = self.state.power;
        let text = self.state.handle_event(time, u);
        match u {
            Event::Connected => {
                self.notify(text.unwrap_or_default());
                self.unconfirmed.clear();
                self.failures.clear();
                self.unanswered = 0;
                self.quiet = (now, 0);
                self.silent = false;
                self.panel = now;
                // First stop what was moving before the loss, then acquire it again
                let mut resume = vec![];
                for (a, l) in &mut self.throttles {
                    if let Some(slot) = l.slot.take() {
                        resume.push(encode::speed(slot, 0));
                    }
                    resume.push(encode::request_locomotive(*a));
                    l.speed = 0;
                    l.owned = false;
                    l.force = true;
                    l.attempts = 0;
                    l.requested = now;
                }
                // a drive of a switch must not stay under current
                resume.append(&mut self.unfinished);
                resume.push(encode::read_slot(0));
                for z in resume {
                    self.enqueue(now, z);
                }
                self.power_cycle = detectors::PowerCycle::default();
                self.ask_after_connecting();
                self.look_for_peers(now);
                self.connection_restored(now);
            }
            Event::Disconnected(_) => {
                let ends: Vec<Vec<u8>> = self.pulse_ends().collect();
                self.unfinished.extend(ends);
                self.queue.clear();
                self.cancel_programming(
                    now,
                    pick(
                        "the connection to the command station failed",
                        "vypadlo spojení s centrálou",
                        "die Verbindung zur Zentrale ist ausgefallen",
                    ),
                );
                self.forget_aspects();
                self.lit.clear();
                self.told_minute = None;
                self.forget_bridges();
                self.end_listing(None);
                self.forget_rules();
                self.empty_queue();
                self.remember(now, true);
                self.connection_lost();
                self.trains_lost(now);
                self.unconfirmed.clear();
                self.failures.clear();
                self.awaited.clear();
                self.doubts.clear();
                if let Some(t) = text {
                    self.notify(t);
                }
                if self.throttles.values().any(|l| l.speed > 0) {
                    self.notify(
                        pick("Attention: the trains keep going at their last speed, stop them by the button \
                         on the command station", "Pozor: vlaky jedou dál poslední rychlostí, zastavte je tlačítkem na centrále", "Achtung: Die Züge fahren mit der letzten Geschwindigkeit weiter, halten Sie sie mit der Taste an der Zentrale an"),
                    );
                }
            }
            Event::Line(r) => {
                self.quiet = (now, 0);
                if r.starts_with("SENT") {
                    return self.answered(now, r);
                }
                let b = match parse_line(r) {
                    Line::Message(b) => b,
                    Line::Version(v) => {
                        self.station = v.chars().take(60).collect();
                        return;
                    }
                    Line::Notice(text) => return self.notify(text),
                    Line::Wire(text) => return self.wire(&text),
                    Line::Locomotives(json) => return self.locomotives_listed(&json),
                    _ => return,
                };
                self.echo_heard(&b);
                self.message_received(&b);
                self.peer_heard(now, &b);
                if let Some(encode::Inner::Table {
                    table,
                    position,
                    moves,
                }) = encode::read_inner(&b)
                {
                    return self.bridge_reported(now, table, position, moves);
                }
                // reports of the inputs and of the outputs
                if matches!(b[0], 0xB1 | 0xB2) {
                    self.detector_heard(now);
                }
                let Ok(z) = decode(&b) else { return };
                let news = match z {
                    Message::Power(n) => power != Some(n),
                    _ => z == Message::EmergencyStop,
                };
                if news {
                    self.notify(z.to_string());
                }
                if let Message::Sensor { address, .. } = z {
                    // the message itself may still wait for its delay
                    let sensor = self.state.sensors.get(&address);
                    if let Some(occupied) = sensor.and_then(|s| s.occupied) {
                        self.note_sensor(now, address, occupied);
                    }
                    self.supervise(now);
                }
                self.handle_message(now, &b, z);
            }
        }
    }

    fn handle_message(&mut self, now: Instant, b: &[u8], z: Message) {
        let ours = self.unconfirmed.iter().any(|u| u.data == b)
            || b.len() > 2 && self.queue.iter().any(|p| same_command(&p.data, b));
        let in_slot = |l: &&mut Throttle, s: u8| l.slot == Some(s);
        match z {
            Message::Switch {
                address,
                straight,
                active: true,
            } => {
                self.output_heard(now, (address, straight));
                self.bridge_heard(now, (address, straight));
            }
            Message::Power(false) => {
                self.empty_queue();
                self.stops_after_waking(now, encode::power(false));
            }
            Message::EmergencyStop => {
                self.empty_queue();
                self.stops_after_waking(now, encode::emergency_stop());
                self.leave_power();
                self.throttles.values_mut().for_each(|l| l.speed = 0);
                self.pause(now, pick("emergency stop", "nouzové zastavení", "Nothalt"));
            }
            // Another throttle may change the same thing; our own echo does not count
            Message::Speed { slot, speed } if !ours => {
                let mut all = self.throttles.iter_mut();
                if let Some((&a, l)) = all.find(|(_, l)| l.slot == Some(slot)) {
                    l.speed = if speed == 1 { 0 } else { speed };
                    if l.speed == 0 {
                        self.stopped_elsewhere(now, a);
                    }
                }
            }
            Message::DirectionFunctions {
                slot,
                forward,
                functions,
            } if !ours => {
                if let Some(l) = self.throttles.values_mut().find(|l| in_slot(l, slot)) {
                    l.forward = forward;
                    l.functions = l.functions & !F0_F4 | u32::from(functions);
                }
            }
            Message::Functions5To8 { slot, functions } if !ours => {
                if let Some(l) = self.throttles.values_mut().find(|l| in_slot(l, slot)) {
                    l.functions = l.functions & !F5_F8 | u32::from(functions) << 5;
                }
            }
            Message::HigherFunctions {
                locomotive,
                mask,
                functions,
            } => {
                if HIGHER.contains(&mask) {
                    let known = self.higher.entry(locomotive).or_default();
                    *known = *known & !mask | functions;
                }
                if let (Some(l), false) = (self.throttles.get_mut(&locomotive), ours) {
                    l.functions = l.functions & !mask | functions;
                }
            }
            Message::Answer {
                opcode: 0x6D,
                status: 0,
            } if self.repeating => self.repeat_refused(now),
            Message::Answer { opcode: 0x6D, .. } if self.repeating => self.refusals = 0,
            Message::Answer {
                opcode: 0x6D,
                status: 0,
            } => self.notify(pick(
                "the command station has refused a command for functions F9 to F28",
                "centrála odmítla povel pro funkce F9 až F28",
                "die Zentrale hat einen Befehl für die Funktionen F9 bis F28 abgelehnt",
            )),
            Message::Slot {
                slot,
                locomotive,
                speed,
                forward,
                functions,
                stat,
                in_use,
            } => {
                if let Some(a) = self
                    .throttles
                    .iter()
                    .find(|l| l.1.slot == Some(slot) && *l.0 != locomotive)
                    .map(|l| *l.0)
                {
                    self.throttles.remove(&a);
                    let a = shown(a);
                    self.notify(tr!(
                        "locomotive {a}: the command station gave the slot to another one",
                        "lokomotiva {a}: centrála slot přidělila jiné",
                        "Lok {a}: Die Zentrale hat den Slot einer anderen Lok gegeben"
                    ));
                }
                let Some(l) = self.throttles.get_mut(&locomotive) else {
                    return;
                };
                if l.slot.is_none() {
                    if in_use && !l.force {
                        self.throttles.remove(&locomotive);
                        self.foreign.insert(locomotive);
                        let locomotive = shown(locomotive);
                        self.notify(tr!(
                            "locomotive {locomotive} is already controlled by another throttle",
                            "lokomotivu {locomotive} už řídí jiný ovladač",
                            "Lok {locomotive} wird bereits von einem anderen Fahrregler gesteuert"
                        ));
                        return;
                    }
                    l.slot = Some(slot);
                    l.speed = if speed == 1 { 0 } else { speed };
                    l.forward = forward;
                    l.functions = l.functions & !(F0_F4 | F5_F8) | u32::from(functions);
                    l.stat = stat;
                    l.requested = now;
                    l.attempts = 0;
                    l.refreshed = now;
                    if !in_use {
                        self.enqueue(now, encode::acquire_slot(slot));
                    }
                }
                if in_use {
                    if let Some(l) = self.throttles.get_mut(&locomotive) {
                        l.owned = true;
                    }
                }
            }
            // the same mask as in JMRI; 6F = answer to a write into a slot
            Message::Answer { opcode, status } if opcode & 0x6F == 0x6F => {
                self.program_answer(now, status);
            }
            Message::Programming { cv, value, status } => {
                self.program_result(now, cv, value, status);
            }
            _ => {}
        }
    }

    /// A lost network does not close the connection, it only gets quiet. The other
    /// systems are watched by `stations/link.rs`.
    fn watch_silence(&mut self, now: Instant) {
        // the command station may be busy with a decoder, that has its own time limits
        if self.state.bridged || self.programmer_busy(now) {
            self.quiet = (now, 0);
        }
        let (since, questions) = self.quiet;
        if now.saturating_duration_since(since) < QUIET {
            return;
        }
        self.quiet = (now, questions + 1);
        if questions < QUESTIONS {
            self.enqueue(now, encode::read_slot(0));
        } else {
            self.quiet = (now, 0);
            self.silent = true;
        }
    }

    /// True = the connection has to be opened again. Tells it only once.
    pub fn take_silence(&mut self) -> bool {
        std::mem::take(&mut self.silent)
    }

    /// What has to be sent at once when the program can not go on: stops all trains and
    /// ends the pulses of switches.
    pub fn last_messages(&self) -> Vec<Vec<u8>> {
        if self.is_aside() {
            return vec![];
        }
        let own = self.throttles.values().filter_map(|l| l.slot);
        let slots: BTreeSet<u8> = self.state.slots.keys().copied().chain(own).collect();
        let stops = slots.into_iter().map(|s| encode::speed(s, 1));
        std::iter::once(encode::emergency_stop())
            .chain(stops)
            .chain(self.pulse_ends())
            .collect()
    }

    /// The messages that end pulses of switches and have not certainly got through.
    fn pulse_ends(&self) -> impl Iterator<Item = Vec<u8>> + '_ {
        let sent = self.unconfirmed.iter().map(|u| &u.data);
        let all = sent.chain(self.queue.iter().map(|p| &p.data));
        all.filter(|b| delivery::ends_pulse(b)).cloned()
    }

    /// The time by the clock of the computer.
    fn wall_at(&self, now: Instant) -> SystemTime {
        self.wall.0 + now.saturating_duration_since(self.wall.1)
    }

    /// Periodic check; call at least several times a second.
    pub fn tick(&mut self, now: Instant) {
        self.count_running(now);
        self.count_usage(now);
        if now.saturating_duration_since(self.panel) > PANEL_TIMEOUT && self.state.connected {
            self.empty_queue();
            self.pause(
                now,
                pick(
                    "the control panel does not respond",
                    "ovládací panel se neozývá",
                    "das Stellpult antwortet nicht",
                ),
            );
            if self.stop_own(now) {
                self.notify(pick(
                    "the control panel does not respond, the trains were stopped",
                    "ovládací panel se neozývá, vlaky zastaveny",
                    "das Stellpult antwortet nicht, die Züge wurden angehalten",
                ));
            }
        }
        if !self.state.connected {
            return;
        }
        self.watch_drivers(now);
        for (sensor, lasts) in self.state.settle(self.wall_at(now)) {
            // the time to release a route runs since the train has really left
            self.note_sensor(now.checked_sub(lasts).unwrap_or(now), sensor, false);
        }
        self.watch_silence(now);
        self.peers_step(now);
        self.ask_step(now);
        self.contacts_step(now);
        self.supervise(now);
        self.couple_step(now);
        self.bridges_step(now);
        self.whereabouts_step(now);
        self.rolling_step(now);
        self.drive_all(now);
        self.stations_step(now);
        self.queue_step(now);
        self.measure_step(now);
        self.lights_by_clock(now);
        self.tell_time(now);
        self.rules_step(now);
        self.wagons_step(now);
        self.program_step(now);
        let mut to_send = vec![];
        let mut give_up = vec![];
        for (&a, l) in &mut self.throttles {
            if !l.owned && now.duration_since(l.requested) > SLOT_TIMEOUT {
                l.requested = now;
                l.attempts += 1;
                if l.attempts > 3 {
                    give_up.push(a);
                } else {
                    to_send.push(match l.slot {
                        None => encode::request_locomotive(a),
                        Some(s) => encode::acquire_slot(s),
                    });
                }
            }
            if let (true, Some(s)) = (l.owned && now.duration_since(l.refreshed) > REFRESH, l.slot)
            {
                l.refreshed = now;
                to_send.push(encode::speed(s, l.speed));
            }
        }
        for z in to_send {
            // a newer waiting command takes precedence over a refresh
            if !self.queue.iter().any(|p| p.data[..2] == z[..2]) {
                self.enqueue(now, z);
            }
        }
        self.repeat_functions(now);
        self.settle_aspects(now);
        self.signals_to_stop(now);
        self.update_blocks(now);
        self.update_distant_signals(now);
        for a in give_up {
            self.throttles.remove(&a);
            let a = shown(a);
            self.notify(tr!(
                "locomotive {a}: the command station did not provide it",
                "lokomotiva {a}: centrála ji nepřidělila",
                "Lok {a}: Die Zentrale hat sie nicht bereitgestellt"
            ));
        }
        self.watch_listing(now);
        self.remember(now, false);
    }

    /// Sends the functions that are on again. It goes straight to the decoder: nothing has
    /// changed in the slot, so the command station might ignore a message for it. Only
    /// when nothing else waits, so an older state never overtakes a newer one, and one
    /// group at a time.
    fn repeat_functions(&mut self, now: Instant) {
        let may = self.state.power == Some(true) && !self.state.halted && !self.state.bridged;
        if !may || now < self.repeat_from || !self.queue.is_empty() || self.programmer_busy(now) {
            return;
        }
        let owned = self.throttles.iter_mut().filter(|(_, t)| t.owned);
        let waiting = owned.filter_map(|(&address, t)| {
            // what has been turned off meanwhile is not sent
            t.to_repeat &= t.functions;
            if t.to_repeat == 0 && now.duration_since(t.repeated) >= FUNCTIONS_REPEAT {
                (t.repeated, t.to_repeat) = (now, t.functions);
            }
            let mask = GROUPS.into_iter().find(|mask| t.to_repeat & mask != 0)?;
            Some((address, t, mask))
        });
        // with many locomotives a round takes longer, but everyone gets its turn
        let Some((address, t, mask)) = waiting.min_by_key(|(_, t, _)| t.repeated) else {
            return;
        };
        t.to_repeat &= !mask;
        self.last_repeat = (address, mask);
        self.repeat_from = now + REPEAT_GAP;
        self.queue.push_back(Queued {
            not_before: now,
            data: encode::function_packet(address, mask, t.functions),
            urgent: false,
            repeat: true,
        });
    }

    /// The command station refuses a packet when it has no room for it at the moment, so
    /// the same one is tried again later. One that never takes them is asked only rarely.
    fn repeat_refused(&mut self, now: Instant) {
        let (address, mask) = self.last_repeat;
        if let Some(t) = self.throttles.get_mut(&address) {
            t.to_repeat |= mask;
        }
        let pause = REFUSED_PAUSE * 2u32.pow(self.refusals.min(6));
        self.repeat_from = now + pause.min(LONGEST_PAUSE);
        self.refusals += 1;
    }

    // ------------------------------------------------------------ commands

    /// Every request comes through a connection of its own, so one sent before Stop may come
    /// after it. The panel therefore says how many stops it knew about, and whatever could
    /// start a train is refused when there has been another one since.
    pub fn stopped_since(&self, known: Option<u64>) -> Result<(), String> {
        if known.is_none_or(|n| n == self.stops) {
            return Ok(());
        }
        Err(tr!(
            "everything was stopped in the meantime, give the command again",
            "mezitím se všechno zastavilo, zadejte povel znovu",
            "inzwischen wurde alles angehalten, geben Sie den Befehl erneut"
        ))
    }

    pub fn command(&mut self, now: Instant, text: &str) -> Result<(), String> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let [kind, values @ ..] = &words[..] else {
            return Err(tr!("empty command", "prázdný povel", "leerer Befehl"));
        };
        if *kind == "alive" {
            self.panel = now;
            return Ok(());
        }
        if self.upkeep_command(&words) {
            return Ok(());
        }
        if *kind == "mark" {
            self.may_control()?;
            return self.mark_command(values);
        }
        if !self.state.connected {
            return Err(tr!(
                "there is no connection to the command station",
                "není spojení s centrálou",
                "keine Verbindung zur Zentrale"
            ));
        }
        if *kind == "look-again" {
            self.look_again(now);
            return Ok(());
        }
        self.may_control()?;
        // the only word among the values: the aspect that a signal should show
        let aspect = match (*kind, values) {
            ("signal", [_, id, ..]) => Aspect::from_id(id),
            _ => None,
        };
        let c: Vec<u16> = values
            .iter()
            .enumerate()
            .map(|(k, h)| {
                if k == 1 && aspect.is_some() {
                    return Ok(1);
                }
                h.parse().map_err(|_| {
                    tr!(
                        "not understood: {text}",
                        "nerozumím: {text}",
                        "nicht verstanden: {text}"
                    )
                })
            })
            .collect::<Result<_, _>>()?;
        self.panel = now;
        let starts = matches!(
            (*kind, &c[..]),
            ("train", [_, 1]) | ("resume", _) | ("speed", [_, 1..=126])
        );
        if starts && self.programming_on_track() {
            return Err(tr!(
                "the train can start only after the programming of the decoder ends",
                "vlak se rozjede, až skončí programování dekodéru",
                "der Zug kann erst nach dem Ende der Decoderprogrammierung losfahren"
            ));
        }
        if let ("acquire" | "release" | "speed" | "direction", [a, ..]) = (*kind, &c[..]) {
            self.can_drive(*a)?;
        }
        match (*kind, &c[..]) {
            ("stop", []) => {
                self.stops += 1;
                // it would let the trains go again
                self.queue.retain(|p| p.data[0] != 0x83);
                self.stop_rules();
                self.empty_queue();
                self.leave_power();
                self.cancel_programming(
                    now,
                    pick(
                        "interrupted by the Stop button",
                        "přerušeno tlačítkem Stop",
                        "mit der Stopptaste abgebrochen",
                    ),
                );
                self.pause(
                    now,
                    pick("Stop was pressed", "stisknuto Stop", "Stopp wurde gedrückt"),
                );
                // Everything we know about, not only our own locomotives
                let mut slots: BTreeSet<u8> = self.state.slots.keys().copied().collect();
                for l in self.throttles.values_mut() {
                    l.speed = 0;
                    slots.extend(l.slot);
                }
                for s in slots {
                    self.replace_queued(now, encode::speed(s, 1), true);
                }
                self.queue.push_front(Queued {
                    not_before: now,
                    data: encode::emergency_stop(),
                    urgent: true,
                    repeat: false,
                });
            }
            ("power", [n @ (0 | 1)]) => {
                self.stops += u64::from(*n == 0);
                self.leave_power();
                self.set_power(now, *n == 1);
            }
            ("switch", [lt, straight @ (0 | 1), force @ ..]) if force.len() < 2 => {
                self.move_switch(now, *lt, *straight == 1, !force.is_empty())?;
            }
            ("light", [address, on @ (0 | 1)]) => {
                self.turn_light(now, *address, *on == 1)?;
            }
            ("wagon", [a, n @ 0..=28, on @ (0 | 1)]) => self.wagon_function(*a, *n, *on == 1)?,
            ("rule", [i]) => self.rule_by_hand(now, (*i).into())?,
            ("turntable", [table, track, other @ (0 | 1), force @ ..]) if force.len() < 2 => {
                let to = (usize::from(*track), *other == 1);
                self.move_bridge(now, (*table).into(), to, !force.is_empty())?;
            }
            // 0 = stop, 1 = what belongs there, or the name of an aspect
            ("signal", [i, on @ (0 | 1), force @ ..]) if force.len() < 2 => {
                let i = usize::from(*i);
                if i >= self.plan.signals.len() {
                    return Err(tr!(
                        "the signal is not in the plan",
                        "návěstidlo není v plánu",
                        "das Signal ist nicht im Gleisplan"
                    ));
                }
                let stop = *on == 0 || aspect == Some(Aspect::Stop);
                let wanted = aspect.filter(|&a| a != Aspect::CLEAR);
                let asked = if stop { Some(Aspect::Stop) } else { wanted };
                if self.block_by_hand(now, i, asked)? {
                    return Ok(());
                }
                let aspect = if stop {
                    Aspect::Stop
                } else {
                    self.manual_aspect(i, wanted, !force.is_empty())?
                };
                self.show_signal(now, i, aspect);
            }
            ("route" | "shunt", [signal, section, force @ ..]) if force.len() < 2 => {
                self.set_route(
                    now,
                    usize::from(*signal),
                    usize::from(*section),
                    *kind == "shunt",
                    !force.is_empty(),
                )?;
            }
            ("queue", [signal, section, shunting @ (0 | 1), force @ ..]) if force.len() < 2 => {
                let to = ((*signal).into(), (*section).into());
                self.queue_route(to.0, to.1, *shunting == 1, !force.is_empty())?;
            }
            ("turn-line", [arrow, force @ ..]) if force.len() < 2 => {
                self.turn_by_hand(now, (*arrow).into(), !force.is_empty())?;
            }
            ("unqueue", [id]) => self.leave_queue(*id),
            ("cancel", [id, force @ ..]) if force.len() < 2 => {
                self.cancel_route(now, *id, !force.is_empty())?;
            }
            // the user is the dispatcher of a station, or not any more
            ("station", [i, local @ (0 | 1)]) if self.has_station((*i).into()) => {
                self.operate_station(now, (*i).into(), *local == 1);
            }
            ("accept-from", [i, from, on @ (0 | 1)])
                if self.has_station((*i).into()) && self.has_station((*from).into()) =>
            {
                self.accept_from((*i).into(), (*from).into(), *on == 1);
            }
            ("consent", [a, given @ (0 | 1)]) => self.answer_train(*a, *given == 1)?,
            ("offer", [a, offered @ (0 | 1)]) => self.offer_train(now, *a, *offered == 1)?,
            ("dispatch", [a, force @ ..]) if force.len() < 2 => {
                self.dispatch(now, *a, !force.is_empty())?;
            }
            ("acquire", [a, force @ ..]) if split(*a).is_some() && force.len() < 2 => {
                for a in self.members(*a) {
                    self.foreign.remove(&a);
                }
                if self.throttles.contains_key(a) {
                    return Ok(());
                }
                self.acquire(now, *a, !force.is_empty());
            }
            ("release" | "speed" | "direction", [a, ..]) if self.automated(*a) => {
                return Err(tr!(
                    "{} runs automatically. End its timetable, or take it over",
                    "{} jezdí automaticky. Ukončete mu jízdní řád, nebo ho převezměte",
                    "{} fährt automatisch. Beenden Sie den Fahrplan oder übernehmen Sie den Zug",
                    self.train_name(*a)
                ));
            }
            ("train", [a, on @ (0 | 1), force @ ..]) if force.len() < 2 => {
                self.switch_train(now, *a, *on == 1, !force.is_empty())?;
            }
            ("restore", trains @ [_, ..]) => self.restore_trains(now, trains)?,
            ("ask-locomotives", []) => self.ask_locomotives(now)?,
            ("stands", [a, sensor]) => self.put_at(now, *a, *sensor)?,
            ("forget-positions", []) => self.forget_positions(None),
            ("trains-off", []) => self.switch_trains_off(),
            ("train-take", [a, force @ ..]) if force.len() < 2 => {
                self.take_over(now, *a, !force.is_empty())?;
            }
            ("train-clear", [a, force @ ..]) if force.len() < 2 => {
                self.clear_train(now, *a, !force.is_empty())?;
            }
            ("pause", []) => self.pause(
                now,
                pick(
                    "the button was pressed",
                    "stisknuto tlačítko",
                    "die Taste wurde gedrückt",
                ),
            ),
            ("resume", []) => self.resume()?,
            ("clock", [hour @ 0..=23, minute @ 0..=59]) => self.set_time(*hour, *minute),
            ("clock-rate", [rate]) if (1..=clock::MAX_RATE).contains(rate) => {
                self.clock.rate = *rate
            }
            ("clock-run", [on @ (0 | 1)]) => self.clock.running = *on == 1,
            ("release", [a]) => self.release(now, *a),
            ("speed", [a, r @ 0..=126]) => {
                for a in self.members(*a) {
                    self.own(a)?;
                }
                if *r > 0 && self.state.power == Some(false) {
                    return Err(tr!(
                        "turn on the track power first",
                        "nejdřív zapněte napájení kolejí",
                        "schalten Sie zuerst die Gleisspannung ein"
                    ));
                }
                if *r > 0 {
                    self.driven_by_hand(now, *a);
                }
                self.speed(now, *a, if *r == 0 { 0 } else { *r as u8 + 1 });
            }
            ("direction", [a, forward @ (0 | 1)]) => {
                // at speed too: the decoder brakes, turns round and speeds up again
                for a in self.members(*a) {
                    self.own(a)?;
                }
                self.turn(now, *a, *forward == 1);
            }
            ("function", [a, n @ 0..=28, on @ (0 | 1)]) => {
                self.set_functions(now, *a, 1 << n, u32::from(*on) << n)?;
            }
            _ => {
                return Err(tr!(
                    "not understood: {text}",
                    "nerozumím: {text}",
                    "nicht verstanden: {text}"
                ))
            }
        }
        Ok(())
    }

    /// Moves a switch by itself, not for a route. Without `force` never under a train.
    fn move_switch(
        &mut self,
        now: Instant,
        lt: u16,
        straight: bool,
        force: bool,
    ) -> Result<(), String> {
        let Some(v) = self.plan.switches.iter().find(|v| v.address == lt) else {
            return Err(tr!(
                "switch {lt} is not in the plan",
                "výhybka {lt} není v plánu",
                "Weiche {lt} ist nicht im Gleisplan"
            ));
        };
        let name = v.title();
        if v.undriven {
            return Err(tr!(
                "{name} has no drive, only a train moves it",
                "{name} nemá přestavník, přestaví ji jen vlak",
                "{name} hat keinen Antrieb, nur ein Zug stellt sie"
            ));
        }
        if let Some(why) = self.switch_closed(lt, straight) {
            return Err(why);
        }
        if let Some(route) = self.locked_by(lt) {
            return Err(tr!(
                "{name} is locked, {route} leads over it",
                "{name} je zamčená, vede přes ni {route}",
                "{name} ist verschlossen, {route} führt darüber"
            ));
        }
        let blocking = v
            .sensors
            .iter()
            .find_map(|b| Some((b, self.not_free(now, *b)?)));
        let owner = v.sensors.iter().find_map(|b| {
            let section = self.plan.section_with(*b)?;
            Some((b, self.owned_by_other(section, None)?))
        });
        if let (Some((b, a)), None, false) = (owner, blocking, force) {
            let train = self.train_name(a);
            return Err(tr!(
                "OCCUPIED: {name} lies in section {b}, where {train} is",
                "OCCUPIED: {name} leží v úseku {b}, kde je {train}",
                "OCCUPIED: {name} liegt in Abschnitt {b}, dort steht {train}"
            ));
        }
        if let (Some((b, why)), false) = (blocking, force) {
            return Err(tr!(
                "OCCUPIED: {name} lies in section {b}, which {why}",
                "OCCUPIED: {name} leží v úseku {b}, který {why}",
                "OCCUPIED: {name} liegt in Abschnitt {b}, dieser {why}"
            ));
        }
        if let (Some(why), false) = (self.why_rolled(lt), force) {
            return Err(format!("OCCUPIED: {why}"));
        }
        self.set_switch(now, lt, straight);
        Ok(())
    }

    /// Message that moves a switch, with regard to its wiring.
    fn switch_command(&self, lt: u16, straight: bool, active: bool) -> Vec<u8> {
        encode::switch(lt, straight != self.is_inverted(lt), active)
    }

    fn is_inverted(&self, lt: u16) -> bool {
        self.plan.inverted_outputs().contains(&lt)
    }

    /// Sends a command to an output instead of unfinished ones for the same address.
    fn replace_output(&mut self, now: Instant, key: Vec<u8>) {
        self.queue.retain(|p| {
            p.data[0] != 0xB0 || p.data[1] != key[1] || p.data[2] & 0x0F != key[2] & 0x0F
        });
        self.enqueue(now, key);
    }

    /// A light, or a changeover, which never moves under a train.
    fn turn_light(&mut self, now: Instant, address: u16, on: bool) -> Result<(), String> {
        let Some(l) = self.plan.lights.iter().find(|l| l.address == address) else {
            return Err(tr!(
                "light {address} is not in the plan",
                "světlo {address} není v plánu",
                "Licht {address} ist nicht im Gleisplan"
            ));
        };
        for &s in l.changeover.iter().flat_map(|c| &c.sensors) {
            let (name, section) = (&l.name, self.plan.section_with(s));
            let title = section.map_or(s.to_string(), |i| self.section_name(i));
            if let Some(why) = self.not_free(now, s) {
                return Err(tr!(
                    "{name} can not be switched over: {title} {why}",
                    "{name} nejde přepnout: {title} {why}",
                    "{name} lässt sich nicht umschalten: {title} {why}"
                ));
            }
            let used = section
                .is_some_and(|i| self.taken_by_route(i) || self.owned_by_other(i, None).is_some());
            if used {
                return Err(tr!(
                    "{name} can not be switched over: a train route leads to {title}",
                    "{name} nejde přepnout: do {title} vede jízdní cesta",
                    "{name} lässt sich nicht umschalten: Eine Fahrstraße führt nach {title}"
                ));
            }
        }
        self.set_light(now, address, on);
        Ok(())
    }

    /// On LocoNet one message without the end of a pulse, as from JMRI: the output
    /// stays on. The other systems get the same as for a switch.
    fn set_light(&mut self, now: Instant, address: u16, on: bool) {
        if self.state.bridged {
            return self.set_switch(now, address, on);
        }
        self.replace_output(now, self.switch_command(address, on, true));
    }

    fn set_switch(&mut self, now: Instant, lt: u16, straight: bool) {
        self.await_switch(now, lt, straight);
        self.send_switch(now, lt, straight);
    }

    fn send_switch(&mut self, now: Instant, lt: u16, straight: bool) {
        // the end of the pulse is sent again
        self.replace_output(now, self.switch_command(lt, straight, true));
        let end = self.switch_command(lt, straight, false);
        self.enqueue(now + PULSE, end);
    }

    /// Asks the command station for a locomotive and for those coupled to it.
    fn acquire(&mut self, now: Instant, address: u16, force: bool) {
        for a in self.members(address) {
            self.foreign.remove(&a);
            self.acquire_one(now, a, force);
        }
    }

    fn acquire_one(&mut self, now: Instant, address: u16, force: bool) {
        let functions = self.higher.get(&address).copied().unwrap_or_default();
        self.throttles.insert(
            address,
            Throttle {
                slot: None,
                stat: 0,
                speed: 0,
                forward: true,
                functions,
                owned: false,
                force,
                requested: now,
                attempts: 0,
                refreshed: now,
                repeated: now,
                to_repeat: 0,
            },
        );
        self.enqueue(now, encode::request_locomotive(address));
    }

    fn own(&mut self, a: u16) -> Result<(u8, &mut Throttle), String> {
        let throttle = self.throttles.get_mut(&a);
        let a = shown(a);
        match throttle {
            Some(l) if l.owned => match l.slot {
                Some(s) => Ok((s, l)),
                None => Err(tr!(
                    "locomotive {a} is not ready yet",
                    "lokomotiva {a} ještě není připravená",
                    "Lok {a} ist noch nicht bereit"
                )),
            },
            Some(_) => Err(tr!(
                "locomotive {a} is not ready yet",
                "lokomotiva {a} ještě není připravená",
                "Lok {a} ist noch nicht bereit"
            )),
            None => Err(tr!(
                "you do not control locomotive {a}",
                "lokomotivu {a} neřídíte",
                "Sie steuern Lok {a} nicht"
            )),
        }
    }

    fn release(&mut self, now: Instant, a: u16) {
        for a in self.members(a) {
            self.release_one(now, a);
        }
    }

    fn release_one(&mut self, now: Instant, a: u16) {
        if self.throttles.get(&a).is_some_and(|l| l.speed > 0) {
            self.speed(now, a, 0);
        }
        if let Some(l) = self.throttles.remove(&a) {
            if let Some(s) = l.slot {
                self.enqueue(now, encode::release_slot(s, l.stat));
            }
        }
    }

    /// End of the program: stops and releases our own trains.
    pub fn shut_down(&mut self, now: Instant) {
        self.cancel_programming(
            now,
            pick(
                "the program is closing",
                "program končí",
                "das Programm wird beendet",
            ),
        );
        self.close_positions(now);
        self.end_automation();
        for a in self.throttles.keys().copied().collect::<Vec<_>>() {
            self.release(now, a);
        }
        self.drop_routes(now);
        self.close_blocks(now);
        // it was turned off only for a moment because of the detectors
        if matches!(self.power_cycle, detectors::PowerCycle::Off(_)) {
            self.leave_power();
            self.enqueue(now, encode::power(true));
        }
    }

    // ------------------------------------------------------------ state for the panel

    pub fn json(&self, time: SystemTime) -> String {
        let s = &self.state;
        let or_null = |x: Option<bool>| x.map_or("null".to_string(), |b| b.to_string());
        let blocks = json_list(s.sensors.iter().map(|(a, x)| {
            format!(
                "\"{a}\":[{},{},{},{}]",
                or_null(x.occupied),
                x.flickers(time),
                x.changes,
                x.dropouts
            )
        }));
        let switches = json_list(s.switches.iter().map(|(a, p)| format!("\"{a}\":{p}")));
        let last_switches = json_list(self.last_switches().map(|(a, p)| format!("\"{a}\":{p}")));
        let contacts = self.contacts_json();
        let aspects = json_list(
            self.aspects
                .iter()
                .map(|(i, a)| format!("\"{i}\":\"{}\"", a.id())),
        );
        // what each distant signal shows and the main signal to which it belongs
        let distant = json_list(self.distant_aspects.iter().map(|(i, a)| {
            let main = self.tracks.main_signal(*i);
            let main = main.map_or("null".to_string(), |m| m.to_string());
            format!("\"{i}\":[\"{}\",{main}]", a.id())
        }));
        let blocks_shown = self.blocks_json();
        let lines_shown = self.lines_json();
        let throttles = json_list(self.throttles.iter().map(|(a, l)| {
            format!(
                "{{\"address\":{a},\"speed\":{},\"forward\":{},\"functions\":{},\"owned\":{}}}",
                l.speed.saturating_sub(1),
                l.forward,
                l.functions,
                l.owned
            )
        }));
        let notices = json_list(
            self.notices
                .iter()
                .map(|(n, t, h)| format!("[{n},{t},{}]", text_json(h))),
        );
        format!(
            "{{\"language\":\"{}\",\"control\":\"{}\",\"version\":{},\"connected\":{},\"error\":{},\"address\":{},\"station\":{},\"system\":{},\"sensorNumbers\":{},\"bridged\":{},\"protocols\":{},\"listed\":{},\"simulator\":{},\
             \"power\":{},\"unresponsive\":{},\"received\":{},\"invalid\":{},\"disconnects\":{},\"stops\":{},\
             \"sensors\":{{{blocks}}},\"switches\":{{{switches}}},\"lastSwitches\":{{{last_switches}}},\"contacts\":{{{contacts}}},\"aspects\":{{{aspects}}},\"distant\":{{{distant}}},\"blocks\":{{{blocks_shown}}},\"lines\":[{lines_shown}],\"arrows\":{{{}}},\"stations\":[{}],\"routes\":[{}],\"throttles\":[{throttles}],\"foreign\":[{}],\
             \"automation\":{},\"upkeep\":{},\"positions\":{},\"detectors\":{},\"clock\":{},\"programming\":{},\"rules\":[{}],\"turntables\":[{}],\"whereabouts\":[{}],\"wagons\":{{{}}},\"marks\":[{}],\"queue\":[{}],\"notices\":[{notices}]}}",
            crate::lang::get().id(),
            self.control_json(),
            self.version,
            s.connected,
            s.last_error.as_deref().map_or("null".into(), text_json),
            text_json(&self.address),
            text_json(&self.station),
            text_json(self.system.info().name.get()),
            text_json(self.system.info().sensors.get()),
            s.bridged,
            self.has_protocols(),
            self.listing_json(),
            self.simulator,
            or_null(s.power),
            self.unanswered >= 3,
            s.received,
            s.invalid,
            s.disconnects,
            self.stops,
            self.arrows_json(),
            self.stations_json(),
            self.locks_json(),
            json_list(self.foreign.iter().map(u16::to_string)),
            self.automation_json(),
            self.upkeep_json(),
            self.positions_json(),
            self.detectors_json(),
            self.clock_json(),
            self.programming_json(),
            self.rules_json(),
            self.bridges_json(),
            self.whereabouts_json(),
            self.wagons_json(),
            self.marks_json(),
            self.queue_json(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{Changeover, Light};
    use crate::routes::Route;
    use crate::simulator::World;
    use crate::stations::emulators::{emulator, nce_input, Emulator, EMULATED, LONG};
    use crate::stations::{protocol, Out, Protocol, Settings};

    /// What happens to a message on its way to the command station.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub(super) enum Fate {
        Taken,
        Refused,
        /// It has not got there.
        Lost,
        /// It has got there and is repeated, but never confirmed.
        Unconfirmed,
    }

    pub(super) type Decide = Box<dyn FnMut(&[u8]) -> Fate>;

    /// Controller against a simulated command station, without network, with its own time.
    pub(super) struct Bench {
        pub r: Controller,
        pub s: World,
        pub t: Instant,
        pub sent: Vec<Vec<u8>>,
        pub panel: bool,
        start: (SystemTime, Instant),
        /// Length of one step in seconds.
        pub dt: f64,
        /// Sensor that does not report anything.
        pub dead: Option<u16>,
        /// So many reports of sensors come until one is lost, and how many are left.
        pub losses: Option<(u32, u32)>,
        /// Decides about every message for the command station.
        pub(super) fate: Decide,
        /// Another system between the program and the layout.
        pub(super) other: Option<(Box<dyn Protocol>, Box<dyn Emulator>)>,
        /// Sensors have other numbers than in the plan.
        nce: bool,
    }

    pub fn line(b: &[u8]) -> Event {
        let h: Vec<String> = b.iter().map(|x| format!("{x:02X}")).collect();
        Event::Line(format!("RECEIVE {}", h.join(" ")))
    }

    impl Bench {
        pub fn new() -> Self {
            Self::over(None)
        }

        /// All signals already show stop and nothing more comes by itself.
        pub fn settled() -> Self {
            let mut z = Self::new();
            z.settle();
            z
        }

        pub fn settle(&mut self) {
            for _ in 0..200 {
                if self.r.aspects.len() == self.r.plan.signals.len() {
                    self.run(1.0);
                    return self.sent.clear();
                }
                self.run(0.2);
            }
            panic!("some signals are still unknown");
        }

        /// The layout is controlled by a command station of another system.
        pub fn over(system: Option<(System, bool)>) -> Self {
            Self::on(Plan::test(), system)
        }

        pub fn on(plan: Plan, system: Option<(System, bool)>) -> Self {
            let t = Instant::now();
            let mut z = Bench {
                r: Controller::new("test".into(), true, t),
                s: World::new(&plan),
                t,
                sent: vec![],
                panel: true,
                start: (SystemTime::now(), t),
                dt: 0.02,
                dead: None,
                losses: None,
                fate: Box::new(|_| Fate::Taken),
                other: system.map(|(s, l)| (protocol(s, None), emulator(s, l))),
                nce: false,
            };
            if let Some((s, _)) = system {
                z.r.set_system(s);
            }
            z.r.set_plan(plan);
            z.r.set_positions(positions::Positions::default());
            z.r.handle_event(SystemTime::now(), t, &Event::Connected);
            z.nce = system.is_some_and(|s| s.0 == System::NceSerial);
            let used = |n| if z.nce { nce_input(n) } else { n };
            let settings = Settings {
                sensors: (1..=40).map(used).collect(),
                swapped: false,
                motorola: false,
            };
            z.through(|p, t, o| {
                p.follow(&settings);
                p.start(t, o);
            });
            z.run(1.0);
            z
        }

        /// Wall clock of the simulated time.
        pub fn wall(&self) -> SystemTime {
            self.start.0 + self.t.duration_since(self.start.1)
        }

        pub fn receive(&mut self, b: &[u8]) {
            self.r.handle_event(self.wall(), self.t, &line(b));
        }

        pub fn run(&mut self, seconds: f64) {
            for _ in 0..(seconds / self.dt).round() as usize {
                self.t += Duration::from_secs_f64(self.dt);
                if self.panel {
                    self.r.command(self.t, "alive").unwrap();
                }
                self.r.tick(self.t);
                while let Some(b) = self.r.next_to_send(self.t) {
                    self.sent.push(b.clone());
                    if self.other.is_some() {
                        self.through(|p, t, o| p.command(t, &b, o));
                        continue;
                    }
                    let fate = (self.fate)(&b);
                    if fate == Fate::Lost {
                        continue;
                    }
                    if fate != Fate::Refused {
                        self.receive(&b);
                    }
                    if fate != Fate::Unconfirmed {
                        let ok = fate == Fate::Taken;
                        let answer = if ok { "SENT OK" } else { "SENT ERROR" };
                        let answer = Event::Line(answer.into());
                        self.r.handle_event(self.wall(), self.t, &answer);
                    }
                    if fate == Fate::Refused {
                        continue;
                    }
                    for o in self.s.receive(&b) {
                        self.hear(&o);
                    }
                }
                self.through(|p, t, o| p.tick(t, o));
                for o in self.s.step(self.dt) {
                    if let Some((p, mut e)) = self.other.take() {
                        let all = decode(&o).map(|m| e.event(&mut self.s, &m));
                        self.other = Some((p, e));
                        for b in all.unwrap() {
                            self.through(|p, t, o| p.receive(t, &b, o));
                        }
                        continue;
                    }
                    self.hear(&o);
                }
            }
        }

        /// A message from the layout, unless it is from the dead sensor.
        fn hear(&mut self, b: &[u8]) {
            let sensor = match decode(b) {
                Ok(Message::Sensor { address, .. }) => Some(address),
                _ => None,
            };
            if sensor.is_some() {
                if let Some((every, left)) = &mut self.losses {
                    *left = left.checked_sub(1).unwrap_or(*every);
                    if *left == 0 {
                        return;
                    }
                }
            }
            if sensor.is_none() || sensor != self.dead {
                self.receive(b);
            }
        }

        /// Everything that passes through the other system in one moment.
        fn through(&mut self, f: impl FnOnce(&mut dyn Protocol, Instant, &mut Out)) {
            let Some((mut p, mut e)) = self.other.take() else {
                return;
            };
            let mut o = Out::default();
            f(p.as_mut(), self.t, &mut o);
            loop {
                for mut line in std::mem::take(&mut o.lines) {
                    if self.nce && line.starts_with("RECEIVE B2") {
                        let b: Vec<u8> = line[8..]
                            .split(' ')
                            .map(|h| u8::from_str_radix(h, 16).unwrap())
                            .collect();
                        let Ok(Message::Sensor { address, occupied }) = decode(&b) else {
                            panic!("{line}");
                        };
                        let section = (1..=40).find(|n| nce_input(*n) == address);
                        let Some(n) = section else { continue };
                        line = crate::stations::sensor_line(n, occupied);
                    }
                    self.r.handle_event(self.wall(), self.t, &Event::Line(line));
                }
                let wire = std::mem::take(&mut o.wire);
                if wire.is_empty() {
                    break;
                }
                for b in wire {
                    for answer in e.hear(&mut self.s, &b) {
                        p.receive(self.t, &answer, &mut o);
                    }
                }
            }
            self.other = Some((p, e));
        }

        pub fn command(&mut self, p: &str) -> Result<(), String> {
            let v = self.r.command(self.t, p);
            self.run(0.3);
            v
        }

        pub(super) fn speed(&self, a: u16) -> u8 {
            self.r.throttles[&a].speed
        }
    }

    /// The same work on every system: what the panel asks for happens on the layout.
    #[test]
    fn other_systems() {
        for system in EMULATED {
            println!("{system:?}");
            let mut z = Bench::over(Some(system));
            let told = !matches!(system.0, System::NceSerial | System::Marklin);
            assert_eq!(z.r.state.power, told.then_some(true));
            assert!(z.r.state.sensors.len() >= 40);
            assert_eq!(z.r.state.sensors[&5].occupied, Some(true));
            assert_eq!(z.r.state.sensors[&15].occupied, Some(false));
            assert!(!z.r.station.is_empty());
            z.command("power 1").unwrap();

            // Train 11, a short address, and a long one
            for a in [11, LONG] {
                let layout = |z: &Bench| {
                    let l = z.s.slots.values().find(|s| s.address == a).unwrap();
                    (l.speed, l.dirf, l.snd)
                };
                z.command(&format!("acquire {a}")).unwrap();
                z.run(1.0);
                assert!(z.r.throttles[&a].owned);
                z.command(&format!("speed {a} 40")).unwrap();
                assert_eq!(layout(&z), (41, 0, 0));
                z.command(&format!("function {a} 2 1")).unwrap();
                z.command(&format!("function {a} 0 1")).unwrap();
                z.command(&format!("function {a} 6 1")).unwrap();
                assert_eq!(layout(&z), (41, 0x12, 2));
                z.command(&format!("speed {a} 126")).unwrap();
                assert_eq!(layout(&z).0, 127);
                // the direction changes at speed too and the speed stays
                z.command(&format!("direction {a} 0")).unwrap();
                assert_eq!(layout(&z), (127, 0x32, 2));
                z.command(&format!("direction {a} 1")).unwrap();
                assert_eq!(layout(&z), (127, 0x12, 2));
                z.command(&format!("speed {a} 0")).unwrap();
                z.command(&format!("direction {a} 0")).unwrap();
                z.command(&format!("speed {a} 1")).unwrap();
                assert_eq!(layout(&z), (2, 0x32, 2));
                // reports of what we did ourselves change nothing
                z.run(5.0);
                let l = &z.r.throttles[&a];
                assert_eq!((l.speed, l.forward, l.functions), (2, false, 0x45));
                z.command(&format!("speed {a} 0")).unwrap();

                for f in [9, 12, 13, 20, 21, 28] {
                    z.command(&format!("function {a} {f} 1")).unwrap();
                }
                z.command(&format!("function {a} 12 0")).unwrap();
                z.run(5.0);
                let on = 1 << 9 | 1 << 13 | 1 << 20 | 1 << 21 | 1 << 28;
                assert_eq!(z.s.higher[&a], on);
                assert_eq!(z.r.throttles[&a].functions, on | 0x45);
            }

            for (switch, straight) in [(200, 0), (201, 0), (220, 0), (200, 1), (201, 1)] {
                z.command(&format!("switch {switch} {straight} 1")).unwrap();
                z.run(0.5);
                assert_eq!(z.s.switches[&switch], straight == 1, "{switch}");
                assert_eq!(z.r.state.switches[&switch], straight == 1, "{switch}");
            }

            z.command("speed 11 60").unwrap();
            z.command("stop").unwrap();
            let l = z.s.slots.values().find(|s| s.address == 11).unwrap();
            assert!(l.speed < 2);
            z.command("power 0").unwrap();
            assert_eq!(z.r.state.power, Some(false));
            assert!(!z.s.power);
            z.command("power 1").unwrap();
            z.run(0.5);
            assert_eq!(z.r.state.power, Some(true));
            assert!(z.s.power);
            assert_eq!(z.r.unanswered, 0);
            assert!(!z.r.notices.iter().any(|n| n.2.contains("does not confirm")));
        }
    }

    /// A locomotive that somebody else has driven before keeps its direction and functions.
    #[test]
    fn state_before_the_acquisition() {
        let on = 1 << 10 | 1 << 14 | 1 << 27;
        for system in EMULATED {
            // it tells nothing about locomotives
            if system.0 == System::NceSerial {
                continue;
            }
            let mut z = Bench::over(Some(system));
            z.s.receive(&encode::request_locomotive(11));
            let slot = *z.s.slots.iter().find(|s| s.1.address == 11).unwrap().0;
            for b in encode::functions(slot, 11, false, on | 0x45, u32::MAX) {
                z.s.receive(&b);
            }
            z.command("acquire 11").unwrap();
            z.run(3.0);
            let l = &z.r.throttles[&11];
            assert_eq!((l.forward, l.functions), (false, on | 0x45), "{system:?}");
        }
    }

    #[test]
    fn name_of_the_command_station() {
        let mut z = Bench::new();
        let version = Event::Line("VERSION DR5000 \"1.5\"".into());
        z.r.handle_event(z.wall(), z.t, &version);
        let state: serde_json::Value = serde_json::from_str(&z.r.json(z.wall())).unwrap();
        assert_eq!(state["station"], "DR5000 \"1.5\"");
    }

    #[test]
    fn knows_occupancy_and_power_after_connecting() {
        let z = Bench::new();
        assert_eq!(z.r.state.power, Some(true));
        assert_eq!(z.r.state.sensors.len(), 40);
        assert_eq!(z.r.state.sensors[&5].occupied, Some(true));
        assert_eq!(z.r.state.sensors[&15].occupied, Some(false));
    }

    #[test]
    fn drive_direction_functions_and_release() {
        let mut z = Bench::new();
        assert!(
            z.command("speed 11 40").is_err(),
            "can not drive without acquiring"
        );
        z.command("acquire 11").unwrap();
        assert!(z.r.throttles[&11].owned);
        z.command("direction 11 0").unwrap();
        z.command("function 11 0 1").unwrap();
        z.command("function 11 6 1").unwrap();
        z.command("speed 11 126").unwrap();
        z.run(12.0);
        assert!(z.s.trains.iter().any(|v| v.address == 11));
        assert_ne!(z.s.sensors_under(11), [5]);
        assert_eq!(z.r.throttles[&11].functions, 0b100_0001);
        z.command("release 11").unwrap();
        assert!(z.r.throttles.is_empty());
        // first stop, only then release
        let tail: Vec<u8> = z.sent.iter().rev().take(2).map(|b| b[0]).collect();
        assert_eq!(tail, [0xB5, 0xA0]);
    }

    #[test]
    fn direction_changes_at_speed() {
        let mut z = Bench::new();
        z.command("acquire 11").unwrap();
        z.command("speed 11 60").unwrap();
        z.run(3.0);
        z.sent.clear();
        z.command("direction 11 0").unwrap();
        let l = &z.r.throttles[&11];
        assert_eq!((l.speed, l.forward), (61, false));
        // the train is not told to stop, only to go the other way
        assert_eq!(z.sent.iter().filter(|b| b[0] == 0xA1).count(), 1);
        assert!(z.sent.iter().all(|b| b[0] != 0xA0 || b[2] == 61));
        z.command("direction 11 1").unwrap();
        assert!(z.r.throttles[&11].forward);
    }

    #[test]
    fn trains_stop_without_panel() {
        let mut z = Bench::new();
        z.command("acquire 11").unwrap();
        z.command("speed 11 50").unwrap();
        z.panel = false;
        z.run(5.0);
        assert_eq!(z.speed(11), 51);
        z.run(2.0);
        assert_eq!(z.speed(11), 0);
        assert_eq!(z.sent.last().unwrap()[..1], [0xA0]);
        assert_eq!(z.sent.last().unwrap()[2], 0);
    }

    #[test]
    fn silent_command_station() {
        let mut z = Bench::new();
        // a quiet layout is no reason to give the connection up
        z.run(60.0);
        assert!(!z.r.take_silence());
        z.r.handle_event(z.wall(), z.t, &Event::Line("RECEIVE".into()));
        let mut seconds = 0.0;
        while !z.r.take_silence() {
            seconds += 0.1;
            assert!(seconds < 15.0);
            z.t += Duration::from_millis(100);
            z.r.command(z.t, "alive").unwrap();
            z.r.tick(z.t);
            while z.r.next_to_send(z.t).is_some() {}
        }
        assert!(seconds > 10.0, "{seconds}");
        assert!(!z.r.take_silence());
    }

    #[test]
    fn last_messages_stop_everything() {
        let mut z = Bench::new();
        z.command("acquire 11").unwrap();
        z.command("speed 11 50").unwrap();
        z.r.command(z.t, "switch 200 0 1").unwrap();
        let slot = z.r.throttles[&11].slot.unwrap();
        let all = z.r.last_messages();
        assert_eq!(all[0], encode::emergency_stop());
        assert!(all.contains(&encode::speed(slot, 1)));
        assert!(all.contains(&z.r.switch_command(200, false, false)));
        assert!(!all.contains(&z.r.switch_command(200, false, true)));
    }

    #[test]
    fn a_pulse_ends_after_a_lost_connection() {
        let mut z = Bench::settled();
        z.r.command(z.t, "switch 200 0 1").unwrap();
        let [on, off] = [true, false].map(|on| z.r.switch_command(200, false, on));
        assert_eq!(z.r.next_to_send(z.t), Some(on));
        let lost = Event::Disconnected("x".into());
        z.r.handle_event(z.wall(), z.t, &lost);
        z.sent.clear();
        z.r.handle_event(z.wall(), z.t, &Event::Connected);
        z.run(1.0);
        assert_eq!(z.sent.iter().filter(|b| **b == off).count(), 1);
    }

    #[test]
    fn stop_jumps_the_queue() {
        let mut z = Bench::settled();
        z.command("acquire 11").unwrap();
        z.command("speed 11 50").unwrap();
        for lt in 200..=220 {
            let _ = z.r.command(z.t, &format!("switch {lt} 0 1"));
        }
        z.r.command(z.t, "speed 11 90").unwrap();
        z.r.command(z.t, "stop").unwrap();
        z.sent.clear();
        z.run(1.0);
        assert_eq!(z.sent[0], encode::emergency_stop());
        assert_eq!((z.sent[1][0], z.sent[1][2]), (0xA0, 1));
        assert!(!z.sent.iter().any(|b| b[0] == 0xA0 && b[2] > 1));
        // the ends of switch pulses must not get lost
        let ends = |c: u8| {
            z.sent
                .iter()
                .filter(|b| b[0] == 0xB0 && b[2] & 0x10 == c)
                .count()
        };
        assert_eq!((ends(0x10), ends(0)), (21, 21));
    }

    #[test]
    fn late_commands_do_not_start_after_stop() {
        let mut z = Bench::new();
        let before = Some(z.r.stops);
        assert_eq!(z.r.stopped_since(before), Ok(()));
        z.command("stop").unwrap();
        assert!(z.r.stopped_since(before).is_err());
        // a page that does not say it, and one that has seen the stop
        assert_eq!(z.r.stopped_since(None), Ok(()));
        let after = Some(z.r.stops);
        assert_eq!(z.r.stopped_since(after), Ok(()));
        assert!(z
            .r
            .json(SystemTime::now())
            .contains(&format!("\"stops\":{}", z.r.stops)));
        z.command("power 1").unwrap();
        assert_eq!(z.r.stopped_since(after), Ok(()));
        z.command("power 0").unwrap();
        assert!(z.r.stopped_since(after).is_err());

        for p in [
            "speed 11 60",
            "train 11 1",
            "resume",
            "power 1",
            "accept-from 0 1 1",
        ] {
            assert!(may_start(p), "{p}");
        }
        for p in [
            "speed 11 0",
            "train 11 0",
            "stop",
            "power 0",
            "accept-from 0 1 0",
            "alive",
            "light 221 1",
        ] {
            assert!(!may_start(p), "{p}");
        }
    }

    #[test]
    fn lights() {
        let mut z = Bench::settled();
        z.command("light 221 1").unwrap();
        z.run(2.0);
        // the same bytes as from JMRI, and nothing after them
        let to_output = |z: &Bench| -> Vec<Vec<u8>> {
            let all = z.sent.iter().filter(|b| b[0] == 0xB0);
            all.cloned().collect()
        };
        assert_eq!(to_output(&z), [encode::with_checksum(&[0xB0, 92, 0x31])]);
        assert_eq!(z.r.state.switches.get(&221), Some(&true));
        z.command("light 221 0").unwrap();
        assert_eq!(to_output(&z)[1], encode::with_checksum(&[0xB0, 92, 0x11]));
        assert_eq!(z.r.state.switches.get(&221), Some(&false));
        assert!(z.command("light 200 1").is_err(), "that is a switch");
        assert!(z.command("switch 221 1").is_err(), "and that is not");
        // another throttle
        z.receive(&encode::switch(222, true, true));
        assert_eq!(z.r.state.switches.get(&222), Some(&true));

        let mut plan = Plan::test();
        plan.lights[0].inverted = true;
        z.r.set_plan(plan.clone());
        z.s.set_plan(&plan);
        z.sent.clear();
        z.command("light 221 1").unwrap();
        assert_eq!(to_output(&z), [encode::switch(221, false, true)]);
        assert_eq!(z.r.state.switches.get(&221), Some(&true));
        assert_eq!(z.s.switches.get(&221), Some(&true));

        for system in EMULATED {
            let mut z = Bench::over(Some(system));
            for on in [true, false] {
                z.command(&format!("light 221 {}", u8::from(on))).unwrap();
                z.run(1.0);
                assert_eq!(z.s.switches.get(&221), Some(&on), "{system:?}");
                assert_eq!(z.r.state.switches.get(&221), Some(&on), "{system:?}");
            }
        }
    }

    /// Messages of an inverted switch are the other way round, in both directions.
    #[test]
    fn inverted_switches() {
        let mut z = Bench::settled();
        for (lt, inverted) in [(200, true), (203, false)] {
            z.sent.clear();
            z.command(&format!("switch {lt} 0")).unwrap();
            assert_eq!(z.sent[0], encode::switch(lt, inverted, true), "{lt}");
            z.run(1.0);
            assert_eq!(z.sent[1], encode::switch(lt, inverted, false), "{lt}");
            assert!(!z.r.state.switches[&lt] && !z.s.switches[&lt], "{lt}");
            // moved by another throttle
            z.receive(&encode::switch(lt, !inverted, true));
            assert!(z.r.state.switches[&lt], "{lt}");
        }
        // the user corrects the plan: the switch has not moved, only its meaning changes
        let mut plan = z.r.plan().clone();
        let v = plan.switches.iter_mut().find(|v| v.address == 200);
        v.unwrap().inverted = false;
        z.r.set_plan(plan);
        assert!(!z.r.state.switches[&200] && z.r.state.switches[&203]);
        z.sent.clear();
        z.command("switch 200 1").unwrap();
        assert_eq!(z.sent[0], encode::switch(200, true, true));
    }

    #[test]
    fn switch_under_train_only_by_force() {
        let mut z = Bench::new();
        assert!(z.command("switch 200 0").is_ok());
        assert!(!z.r.state.switches[&200]);
        z.receive(&[0xB2, 0x07, 0x50, 0x1A]); // LS15 occupied
        assert!(z
            .command("switch 200 1")
            .unwrap_err()
            .starts_with("OCCUPIED"));
        assert!(!z.r.state.switches[&200]);
        z.command("switch 200 1 1").unwrap();
        assert!(z.r.state.switches[&200]);
    }

    #[test]
    fn signal_on_command() {
        let mut z = Bench::settled();
        let n = &z.r.plan.signals;
        let i = n
            .iter()
            .position(|n| n.proceed.contains_key(&Aspect::CLEAR))
            .unwrap();
        let without = n.iter().position(|n| n.stop.is_none()).unwrap();
        let e = z.command(&format!("signal {i} 1")).unwrap_err();
        assert!(e.starts_with("CONFIRM"), "no route is set: {e}");
        z.command(&format!("signal {i} 1 1")).unwrap();
        assert_eq!(z.r.aspects[&i], Aspect::CLEAR);
        z.command(&format!("signal {i} 0")).unwrap();
        assert_eq!(z.r.aspects[&i], Aspect::Stop);
        // without an address it is only on the screen and can show anything
        z.run(2.0);
        let commands = |z: &Bench| z.sent.iter().filter(|b| b[0] == 0xB0).count();
        let sent = commands(&z);
        let all =
            "clear 40_expect_60 120_repeat_caution 40_on_sight call_on train_allowed shunting";
        for id in all.split(' ') {
            let aspect = Aspect::from_id(id).unwrap();
            let e = z.command(&format!("signal {without} {id}")).unwrap_err();
            assert!(e.starts_with("CONFIRM"), "{e}");
            z.command(&format!("signal {without} {id} 1")).unwrap();
            assert_eq!(z.r.aspects[&without], aspect);
        }
        z.command(&format!("signal {without} 0")).unwrap();
        assert_eq!(z.r.aspects[&without], Aspect::Stop);
        z.run(2.0);
        assert_eq!(z.r.aspects[&without], Aspect::Stop);
        assert_eq!(commands(&z), sent);
        assert!(z.command("signal 999 1").is_err());
    }

    /// A distant signal goes by what its main signal really shows.
    #[test]
    fn distant_signals_follow() {
        use crate::plan::DistantSignal;
        let mut plan = Plan::test();
        let main = plan.signals.iter().position(|n| n.name == "Sig-3-F");
        let main = main.unwrap();
        let (x, y, left) = {
            let n = &plan.signals[main];
            (n.x, n.y, n.left)
        };
        let before = |by: f64| if left { x + by } else { x - by };
        let commands = [
            ("caution", 900, true),
            ("clear", 900, false),
            ("expect_40", 901, true),
        ];
        let commands = commands.map(|(id, a, p)| (Aspect::from_id(id).unwrap(), (a, p).into()));
        plan.distant_signals = vec![
            DistantSignal {
                x: before(20.0),
                y,
                left,
                commands: commands.into(),
                ..DistantSignal::default()
            },
            DistantSignal {
                x: before(10.0),
                y,
                left,
                repeats: true,
                ..DistantSignal::default()
            },
        ];
        let mut z = Bench::on(plan, None);
        let shown = |z: &Bench, i: usize| z.r.distant_aspects.get(&i).map(|a| a.id());
        let sent = |z: &Bench, address: u16, straight: bool| {
            let own = z.r.switch_command(address, straight, true);
            z.sent.iter().filter(|b| **b == own).count()
        };
        // after connecting it warns, and the command goes only once
        for _ in 0..100 {
            z.run(0.2);
            assert!(z.r.queue.len() <= 2, "one after another");
        }
        assert_eq!(z.r.tracks.main_signal(0), Some(main));
        assert_eq!(z.r.tracks.main_signal(1), Some(main));
        assert_eq!(shown(&z, 0).as_deref(), Some("caution"));
        assert_eq!(shown(&z, 1).as_deref(), Some("repeat_caution"));
        assert_eq!(sent(&z, 900, true), 1);

        let mut z = emptied(z);
        z.ready("Sig-3-F", 5);
        z.run(1.0);
        assert_eq!(z.aspect("Sig-3-F"), "caution");
        assert_eq!(shown(&z, 0).as_deref(), Some("clear"));
        assert_eq!(shown(&z, 1).as_deref(), Some("repeat_clear"));
        assert_eq!(sent(&z, 900, false), 1);
        // the main signal is put to stop by hand
        z.command(&format!("signal {main} 0")).unwrap();
        z.run(1.0);
        assert_eq!(shown(&z, 0).as_deref(), Some("caution"));
        z.command(&format!("signal {main} 1")).unwrap();
        z.run(1.0);
        assert_eq!(shown(&z, 0).as_deref(), Some("clear"));
        let e = z.r.json(z.wall());
        assert!(
            e.contains(&format!("\"distant\":{{\"0\":[\"clear\",{main}]")),
            "{e}"
        );

        let lost = Event::Disconnected("x".into());
        z.r.handle_event(z.wall(), z.t, &lost);
        assert!(z.r.distant_aspects.is_empty());
    }

    /// Nobody knows what signals show after the start, so they get the command for stop.
    #[test]
    fn signals_start_at_stop() {
        let mut z = Bench::new();
        let signals = z.r.plan.signals.clone();
        let wired = |i: &usize| signals[*i].stop.is_some();
        assert!((0..signals.len()).any(|i| !wired(&i)));
        for i in (0..signals.len()).filter(|i| !wired(i)) {
            assert_eq!(
                z.r.aspects.get(&i),
                Some(&Aspect::Stop),
                "only on the screen"
            );
        }
        // one that the user has cleared meanwhile stays so
        let cleared = (0..signals.len()).rfind(|i| wired(i) && !signals[*i].shunting);
        let cleared = cleared.unwrap();
        assert!(!z.r.aspects.contains_key(&cleared));
        z.command(&format!("signal {cleared} 1 1")).unwrap();
        // and commands do not wait for the others
        z.command("acquire 11").unwrap();
        assert!(z.r.throttles[&11].owned);
        assert!(z.r.aspects.len() < signals.len());

        for _ in 0..100 {
            z.run(0.2);
            assert!(z.r.queue.len() <= 2, "one after another");
        }
        for (i, n) in signals.iter().enumerate() {
            let shown = z.r.aspects[&i];
            assert_eq!(shown == Aspect::Stop, i != cleared, "{}", n.name);
            let stop = n.stop.as_ref().map(|c| c.outputs()[0]);
            let stop = stop.map(|(a, s)| z.r.switch_command(a, s, true));
            let stops = |b: &&Vec<u8>| Some(*b) == stop.as_ref();
            let sent = z.sent.iter().filter(stops).count();
            assert_eq!(sent, usize::from(wired(&i) && i != cleared), "{}", n.name);
        }
        // that is all, a signal is never commanded again by itself
        z.sent.clear();
        z.run(20.0);
        assert!(!z.sent.iter().any(|b| b[0] == 0xB0), "{:X?}", z.sent);

        // the layout may have changed while the connection was lost
        let lost = Event::Disconnected("x".into());
        z.r.handle_event(z.wall(), z.t, &lost);
        assert!(z.r.aspects.is_empty());
        z.r.handle_event(z.wall(), z.t, &Event::Connected);
        z.settle();
        assert!(z.r.aspects.values().all(|a| *a == Aspect::Stop));
    }

    /// Modules of signals may hear nothing while the track power is off.
    #[test]
    fn signals_wait_for_the_power() {
        let mut z = Bench::new();
        z.command("power 0").unwrap();
        z.run(1.0);
        z.sent.clear();
        z.run(5.0);
        assert!(!z.sent.iter().any(|b| b[0] == 0xB0), "{:X?}", z.sent);
        z.command("power 1").unwrap();
        z.settle();
    }

    #[test]
    fn signal_without_a_command_for_stop_stays_unknown() {
        let mut plan = Plan::test();
        let i = plan.signals.iter().position(|n| n.stop.is_some()).unwrap();
        plan.signals[i].stop = None;
        assert!(!plan.signals[i].proceed.is_empty());
        let mut z = Bench::on(plan, None);
        z.run(20.0);
        let unknown = |k: &usize| !z.r.aspects.contains_key(k);
        let left: Vec<_> = (0..z.r.plan.signals.len()).filter(unknown).collect();
        assert_eq!(left, [i]);
    }

    #[test]
    fn foreign_locomotive_and_takeover() {
        let mut z = Bench::new();
        let c = z.s.receive(&encode::request_locomotive(2))[0][2];
        z.s.receive(&encode::acquire_slot(c));
        z.command("acquire 2").unwrap();
        assert!(z.r.throttles.is_empty() && z.r.foreign.contains(&2));
        z.command("acquire 2 1").unwrap();
        assert!(z.r.throttles[&2].owned);
        // another throttle changes the speed, the panel shows it
        z.receive(&encode::speed(c, 77));
        assert_eq!(z.speed(2), 77);
    }

    #[test]
    fn after_reconnect_trains_stand_and_are_reacquired() {
        let mut z = Bench::new();
        z.command("acquire 11").unwrap();
        z.command("speed 11 50").unwrap();
        z.r.handle_event(z.wall(), z.t, &Event::Disconnected("x".into()));
        assert!(z.command("speed 11 90").is_err());
        z.sent.clear();
        z.r.handle_event(z.wall(), z.t, &Event::Connected);
        z.run(1.0);
        assert_eq!((z.sent[0][0], z.sent[0][2]), (0xA0, 0));
        assert_eq!(z.speed(11), 0);
        assert!(z.r.throttles[&11].owned);
    }

    /// A decoder that has lost the power for a moment gets its functions back.
    #[test]
    fn functions_are_repeated() {
        let mut z = Bench::settled();
        z.command("acquire 11").unwrap();
        z.command("acquire 14").unwrap();
        for p in ["function 11 0 1", "function 11 6 1", "function 11 10 1"] {
            z.command(p).unwrap();
        }
        z.sent.clear();
        let version = z.r.traffic_version();
        z.run(12.0);
        let on = 1 | 1 << 6 | 1 << 10;
        let packets: Vec<_> = z.sent.iter().filter(|b| b[0] == 0xED).cloned().collect();
        assert_eq!(packets.len(), 6);
        for mask in [F0_F4, F5_F8, crate::loconet::F9_F12] {
            let expected = encode::function_packet(11, mask, on);
            assert_eq!(packets.iter().filter(|b| **b == expected).count(), 2);
        }
        // nothing about it among the messages, except questions about the state
        let shown = z.r.traffic_json();
        assert!(
            !shown.contains(&"ED 0B 7F 23 02 0B 11".to_string()),
            "{shown}"
        );
        assert!(z.r.traffic_version() - version < 10);

        // what has been turned off stays so
        z.command("function 11 0 0").unwrap();
        z.sent.clear();
        z.run(6.0);
        assert!(!z.sent.contains(&encode::function_packet(11, F0_F4, on)));
        assert!(z.sent.contains(&encode::function_packet(11, F5_F8, on)));

        // not without the power and not to somebody else's locomotive
        z.command("power 0").unwrap();
        z.sent.clear();
        z.run(12.0);
        assert!(!z.sent.iter().any(|b| b[0] == 0xED));
        z.command("power 1").unwrap();
        z.command("release 11").unwrap();
        z.sent.clear();
        z.run(12.0);
        assert!(!z.sent.iter().any(|b| b[0] == 0xED));
    }

    /// A command station that is full for a moment refuses a packet. That must not end the
    /// repeating: the user has seen locomotives go on without lights because of it.
    #[test]
    fn refused_repeats_come_again() {
        let mut z = Bench::new();
        z.command("acquire 11").unwrap();
        z.command("function 11 0 1").unwrap();
        z.settle();
        let packets = |z: &Bench| z.sent.iter().filter(|b| b[0] == 0xED).count();
        let refused = encode::with_checksum(&[0xB4, 0x6D, 0]);
        while packets(&z) == 0 {
            z.run(0.02);
        }
        z.receive(&refused);
        z.sent.clear();
        z.run(0.8);
        assert_eq!(packets(&z), 0, "it waits for a while");
        z.run(0.6);
        assert_eq!(packets(&z), 1, "the same group again");
        z.run(20.0);
        assert_eq!(packets(&z), 5, "and then as usual");
        assert!(!z.r.notices.iter().any(|n| n.2.contains("refused")));

        // one that never takes them is not flooded
        z.sent.clear();
        let mut answered = 0;
        for _ in 0..3000 {
            z.run(0.1);
            if packets(&z) > answered {
                // the simulated one has just accepted it, which this one never does
                z.r.refusals = answered as u32;
                answered = packets(&z);
                z.receive(&refused);
            }
        }
        assert!((7..15).contains(&answered), "{answered} in five minutes");
    }

    /// The command station has room only for a few packets.
    #[test]
    fn repeats_do_not_come_at_once() {
        let mut z = Bench::new();
        for a in [11, 14, 17] {
            z.command(&format!("acquire {a}")).unwrap();
            for f in [0, 5, 10] {
                z.command(&format!("function {a} {f} 1")).unwrap();
            }
        }
        z.settle();
        let mut times = vec![];
        for i in 0..600 {
            z.sent.clear();
            z.run(0.02);
            let packets = z.sent.iter().filter(|b| b[0] == 0xED);
            times.extend(packets.map(|_| i));
        }
        assert!((18..=27).contains(&times.len()), "{times:?}");
        assert!(times.windows(2).all(|w| w[1] - w[0] >= 14), "{times:?}");
    }

    /// There is not enough time to repeat the functions of all of them every 5 s.
    #[test]
    fn repeats_reach_every_locomotive() {
        let mut z = Bench::new();
        let all: Vec<u16> = z.r.plan.locomotives.iter().map(|l| l.address).collect();
        for a in &all {
            z.command(&format!("acquire {a}")).unwrap();
            for f in [0, 5, 10] {
                z.command(&format!("function {a} {f} 1")).unwrap();
            }
        }
        z.settle();
        z.run(60.0);
        for &a in &all {
            for mask in &GROUPS[..3] {
                let on = z.r.throttles[&a].functions;
                let packet = encode::function_packet(a, *mask, on);
                let times = z.sent.iter().filter(|b| **b == packet).count();
                assert!(times >= 3, "{a}: {times}");
            }
        }
    }

    #[test]
    fn slot_is_refreshed() {
        let mut z = Bench::new();
        z.command("acquire 11").unwrap();
        z.sent.clear();
        z.run(130.0);
        assert_eq!(z.sent.iter().filter(|b| b[0] == 0xA0).count(), 2);
    }

    /// F9-F28 are sent straight to the decoder, the slot of the locomotive has only F0-F8.
    #[test]
    fn higher_functions() {
        let mut z = Bench::new();
        z.command("acquire 11").unwrap();
        z.command("acquire 14").unwrap();
        // all at once: a command must not push another one out of the queue
        for p in [
            "function 11 9 1",
            "function 11 10 1",
            "function 11 20 1",
            "function 14 9 1",
            "function 11 28 1",
            "function 11 10 0",
        ] {
            z.r.command(z.t, p).unwrap();
        }
        z.run(1.0);
        let on = 1 << 9 | 1 << 20 | 1 << 28;
        assert_eq!(z.s.higher, BTreeMap::from([(11, on), (14, 1 << 9)]));
        assert_eq!(z.r.throttles[&11].functions, on);
        let packets = z.sent.iter().filter(|b| b[0] == 0xED);
        assert_eq!(packets.count(), 4);

        // another throttle sets F13-F20
        z.receive(&encode::function_packet(11, 0xFF << 13, 1 << 15));
        let now = 1 << 9 | 1 << 15 | 1 << 28;
        assert_eq!(z.r.throttles[&11].functions, now);
        // the command station can not say it, so it is remembered
        z.command("release 11").unwrap();
        z.command("acquire 11").unwrap();
        assert_eq!(z.r.throttles[&11].functions, now);

        z.receive(&encode::with_checksum(&[0xB4, 0x6D, 0]));
        assert!(z.r.notices.back().unwrap().2.contains("refused"));
    }

    #[test]
    fn nonsense_commands() {
        let mut z = Bench::new();
        for p in [
            "",
            "x",
            "switch 199 1",
            "switch 200 2",
            "speed 11 127",
            "acquire 0",
            "acquire 99999",
            "function 11 29 1",
            "stop 1",
            "power",
            "direction -1 1",
        ] {
            assert!(z.r.command(z.t, p).is_err(), "{p}");
        }
        assert_eq!(text_json("a\"b\\\n"), "\"a\\\"b\\\\\\u000a\"");
    }

    // ------------------------------------------------------------ routes

    impl Bench {
        pub fn signal(&self, name: &str) -> usize {
            let mut n = self.r.plan.signals.iter();
            n.position(|n| n.name == name).unwrap()
        }

        pub fn section(&self, sensor: u16) -> usize {
            let mut u = self.r.plan.sections.iter();
            u.position(|u| u.sensor == Some(sensor)).unwrap()
        }

        pub fn route(&mut self, from: &str, to: u16, force: &str) -> Result<(), String> {
            let p = format!("route {} {} {force}", self.signal(from), self.section(to));
            self.command(&p)
        }

        fn cancel(&mut self, force: &str) -> Result<(), String> {
            let state = self.state();
            let id = state["routes"][0]["id"].as_u64().unwrap();
            self.command(&format!("cancel {id} {force}"))
        }

        /// What the panel sees.
        pub fn state(&self) -> serde_json::Value {
            serde_json::from_str(&self.r.json(self.wall())).unwrap()
        }

        fn phase(&self) -> String {
            let s = self.state();
            s["routes"][0]["phase"].as_str().unwrap_or("none").into()
        }

        pub fn clear(&self, name: &str) -> bool {
            let shown = self.r.aspects.get(&self.signal(name));
            shown.is_some_and(|&a| a != Aspect::Stop)
        }

        pub fn sensor(&mut self, n: u16, occupied: bool) {
            let i = n - 1;
            let b = encode::with_checksum(&[
                0xB2,
                (i >> 1) as u8,
                0x40 | ((i & 1) as u8) << 5 | u8::from(occupied) << 4,
            ]);
            self.receive(&b);
            self.run(0.1);
        }

        pub fn said(&self, text: &str) -> bool {
            self.r.notices.iter().any(|h| h.2.contains(text))
        }
    }

    /// Shunting is a command of its own, the signal permits only shunting and nobody
    /// else may come to the place behind the signal.
    #[test]
    fn shunting_by_hand() {
        let mut z = Bench::new();
        let from = z.r.tracks.routes.iter().find(|r| {
            let sensor = |s: usize| z.r.plan.sections[s].sensor;
            r.shunting && (sensor(r.start), sensor(r.target)) == (Some(7), Some(30))
        });
        let signal = from.unwrap().signal;
        let to = z.section(30);
        let shunt = format!("shunt {signal} {to}");
        z.sensor(32, true);
        let e = z.command(&shunt).unwrap_err();
        assert!(e.contains("sensor 32") && !e.starts_with("CONFIRM"), "{e}");
        z.sensor(32, false);
        z.run(5.0);
        z.command(&shunt).unwrap();
        z.run(3.0);
        assert_eq!(z.phase(), "ready");
        assert_eq!(z.r.aspects.get(&signal), Some(&Aspect::Shunting));
        // a train from the other side would come right in front of it
        let line = z.section(32);
        let mut others = z.r.tracks.routes.iter();
        let other = others.find(|r| !r.shunting && r.parts.iter().any(|p| p.section == line));
        let other = other.unwrap().clone();
        assert!(z.r.check(z.t, &other, None).is_err());
        z.cancel("").unwrap();
        z.run(1.0);
        assert!(z.r.locks.is_empty());

        // there with a real train, and back to another track
        z.s.trains.clear();
        z.s.place(16, Some(7));
        z.run(6.0);
        let left = z.s.faces_left(16);
        z.command(&shunt).unwrap();
        z.command("acquire 16").unwrap();
        z.run(3.0);
        let drive = |z: &mut Bench, forward: bool, speed: u8, to: u16| {
            z.command(&format!("direction 16 {}", u8::from(forward)))
                .unwrap();
            z.run(0.5);
            z.command(&format!("speed 16 {speed}")).unwrap();
            for _ in 0..400 {
                z.run(0.25);
                if z.s.sensors_under(16) == [to] {
                    break;
                }
            }
            z.command("speed 16 0").unwrap();
            z.run(6.0);
            assert_eq!(z.s.sensors_under(16), [to]);
            assert!(z.s.notices.is_empty(), "{:?}", z.s.notices);
        };
        drive(&mut z, left, 40, 30);
        assert!(!z.said("without a route"), "{:#?}", z.r.notices);
        let back = z.r.plan.signals.iter().map(|n| n.name.clone());
        let back = back.zip(0..).find(|(_, i)| {
            let mut all = z.r.tracks.routes.iter();
            all.any(|r| r.signal == *i && r.start == to && r.target == z.section(3))
        });
        let (name, _) = back.unwrap();
        z.route(&name, 3, "").unwrap();
        z.run(3.0);
        assert!(z.clear(&name));
        drive(&mut z, !left, 40, 3);
        assert!(z.r.locks.is_empty(), "{}", z.state()["routes"]);
    }

    /// Lipova 1 to Bukova 1 on two routes, with a real simulated train.
    #[test]
    fn train_runs_on_routes() {
        let mut z = Bench::new();
        for lt in [200, 202, 205] {
            z.command(&format!("switch {lt} 0")).unwrap();
        }
        z.route("Sig-2-C", 31, "").unwrap();
        assert_eq!(z.phase(), "setting");
        assert!(!z.clear("Sig-2-C"), "switches are still moving");
        z.run(2.0);
        assert_eq!(z.phase(), "ready");
        assert!(z.clear("Sig-2-C"));
        assert!(z.r.state.switches[&200] && z.r.state.switches[&202]);
        // locked: neither by hand nor by force, and not for a conflicting route
        for p in ["switch 200 0", "switch 200 0 1"] {
            assert!(z.command(p).unwrap_err().contains("is locked"));
        }
        let e = z.route("Sig-2-D", 31, "1").unwrap_err();
        assert!(
            e.contains("route Sig-2-C") && e.contains("leads here"),
            "{e}"
        );

        z.command("acquire 11").unwrap();
        z.command("direction 11 0").unwrap();
        z.command("speed 11 126").unwrap();
        while z.phase() == "ready" {
            z.run(0.1);
        }
        z.run(0.3);
        assert!(!z.clear("Sig-2-C"), "stop behind the train");
        assert!(z.command("switch 200 0").is_err());
        // the next route can be set while the train is still coming
        z.route("Sig-3-B", 11, "").unwrap();
        let mut released_first = false;
        for _ in 0..2000 {
            z.run(0.1);
            let s = z.state();
            if s["routes"].as_array().unwrap().len() == 2 {
                released_first |= s["routes"][0]["released"][0] == true;
            }
            if z.s.sensors_under(11) == [11] && z.speed(11) > 0 {
                z.command("speed 11 0").unwrap();
            }
            if z.phase() == "none" {
                break;
            }
        }
        assert!(released_first, "sections are released one by one");
        assert_eq!(z.phase(), "none", "both routes are finished");
        assert!(z.s.notices.is_empty(), "{:?}", z.s.notices);
        assert_eq!(z.s.sensors_under(11), [11]);
        z.command("switch 200 0").unwrap();
    }

    impl Bench {
        /// What the signal shows, and the last command it got.
        pub fn aspect(&self, name: &str) -> String {
            let shown = self.r.aspects.get(&self.signal(name));
            shown.map_or("unknown".into(), |a| a.id())
        }

        /// Sets a route and waits until the signal is cleared.
        pub fn ready(&mut self, from: &str, to: u16) {
            self.route(from, to, "").unwrap();
            self.run(3.0);
        }

        pub fn cancel_from(&mut self, name: &str) {
            let signal = self.signal(name);
            let l = self.r.locks_from(signal)[0];
            self.command(&format!("cancel {l} 1")).unwrap();
            self.run(6.0);
        }
    }

    /// Trains are taken away, so that all tracks are free.
    fn empty_layout() -> Bench {
        emptied(Bench::new())
    }

    pub(super) fn emptied(mut z: Bench) -> Bench {
        for s in 1..=40 {
            z.sensor(s, false);
        }
        z.run(5.0);
        z
    }

    #[test]
    fn aspect_says_speed_and_what_comes_next() {
        let mut z = empty_layout();
        // Lipova 1, straight, the departure signal shows stop
        z.ready("Sig-3-F", 5);
        assert_eq!(z.aspect("Sig-3-F"), "caution");
        // straight on to a long line: the entry signal there has its distant signal
        z.ready("Sig-2-H", 24);
        assert_eq!(z.aspect("Sig-2-H"), "clear");
        assert_eq!(z.aspect("Sig-3-F"), "clear", "follows the next signal");
        z.cancel_from("Sig-2-H");
        assert_eq!(z.aspect("Sig-2-H"), "stop");
        assert_eq!(z.aspect("Sig-3-F"), "caution");
        // over a diverging switch
        z.ready("Sig-2-H", 23);
        assert_eq!(z.aspect("Sig-2-H"), "40_clear");
        assert_eq!(z.aspect("Sig-3-F"), "expect_40");
        // put to stop by hand it stays so, and the previous one warns
        let i = z.signal("Sig-2-H");
        z.command(&format!("signal {i} 0")).unwrap();
        z.run(1.0);
        assert_eq!(z.aspect("Sig-2-H"), "stop");
        assert_eq!(z.aspect("Sig-3-F"), "caution");
        z.command(&format!("signal {i} 1")).unwrap();
        z.run(1.0);
        assert_eq!(z.aspect("Sig-2-H"), "40_clear");
        // the route decides, not the user
        let e = z.command(&format!("signal {i} caution 1")).unwrap_err();
        assert!(e.contains("is given by the route"), "{e}");
        // the same by another throttle
        let stop = z.r.plan.signals[i].stop.as_ref().unwrap().outputs()[0];
        z.receive(&encode::switch(stop.0, stop.1, true));
        z.run(1.0);
        assert_eq!(z.aspect("Sig-2-H"), "stop");
        assert_eq!(z.aspect("Sig-3-F"), "caution");
    }

    #[test]
    fn aspects_of_special_routes() {
        let mut z = empty_layout();
        // a siding: only shunting; from it as well
        z.ready("Sig-2-A", 8);
        assert_eq!(z.aspect("Sig-2-A"), "shunting");
        z.cancel_from("Sig-2-A");
        z.ready("Sig-2-K", 3);
        assert_eq!(z.aspect("Sig-2-K"), "shunting");
        // the end of the track in Javorova
        z.ready("Sig-3-J", 39);
        assert_eq!(z.aspect("Sig-3-J"), "40_caution");
        z.cancel_from("Sig-3-J");
        // this one can not show "caution" and uses a stricter aspect
        z.ready("Sig-1-L", 17);
        assert!(!z.r.plan.signals[z.signal("Sig-1-L")]
            .proceed
            .contains_key(&Aspect::CAUTION));
        assert_eq!(z.aspect("Sig-1-L"), "40_caution");
    }

    /// A decoder set for Hl gets exactly the command of the aspect that belongs to the route.
    #[test]
    fn commands_of_hl_signals() {
        use crate::signals::Signalling;
        let mut plan = Plan::test();
        plan.signal_system = Signalling::Hl;
        let ids = ["clear", "expect_100", "expect_40", "caution"];
        let limits = ["", "100_", "60_", "40_"];
        let find = |name: &str| plan.signals.iter().position(|n| n.name == name).unwrap();
        let (entry, departure) = (find("Sig-3-F"), find("Sig-2-H"));
        for (i, first) in [(entry, 1100), (departure, 1200)] {
            let all = limits.iter().flat_map(|l| ids.map(|id| format!("{l}{id}")));
            let all = all.map(|id| Aspect::from_id(&id).unwrap());
            plan.signals[i].stop = Some((first, true).into());
            plan.signals[i].proceed = (first + 1..)
                .map(|a| (a, true).into())
                .zip(all)
                .map(|(c, a)| (a, c))
                .collect();
        }
        let command = |plan: &Plan, i: usize, id: &str| {
            let aspect = Aspect::from_id(id).unwrap();
            let command = plan.signals[i].command(plan.signal_system, aspect);
            command.unwrap().outputs()[0]
        };
        for (speed, near, shown, before) in [
            (None, false, "40_clear", "expect_40"),
            (Some(60), false, "60_clear", "expect_40"),
            (Some(80), false, "60_clear", "expect_40"),
            (Some(100), false, "100_clear", "expect_100"),
            (Some(160), true, "100_clear", "expect_100"),
        ] {
            for v in &mut plan.switches {
                v.speed = speed;
            }
            plan.signals[departure].near = near;
            let mut z = Bench::on(plan.clone(), None);
            z.settle();
            let mut z = emptied(z);
            z.ready("Sig-3-F", 5);
            assert_eq!(z.aspect("Sig-3-F"), "caution");
            z.ready("Sig-2-H", 23);
            assert_eq!(z.aspect("Sig-2-H"), shown);
            assert_eq!(z.aspect("Sig-3-F"), before);
            // the station has really got them
            for (i, id) in [(departure, shown), (entry, before)] {
                let (address, straight) = command(&plan, i, id);
                let own = z.r.switch_command(address, straight, true);
                assert!(z.sent.contains(&own), "{id}");
            }
        }
    }

    /// In H/V the main signal and the distant one on its mast have decoders of their own.
    #[test]
    fn commands_of_two_signals_on_one_mast() {
        use crate::signals::Signalling;
        let mut plan = Plan::test();
        plan.signal_system = Signalling::Hv;
        for n in &mut plan.signals {
            (n.stop, n.proceed) = (None, BTreeMap::new());
        }
        let commands = |all: &[(&str, u16, bool)]| {
            let all = all.iter();
            all.map(|&(id, a, p)| (Aspect::from_id(id).unwrap(), (a, p).into()))
                .collect()
        };
        let find = |name: &str| plan.signals.iter().position(|n| n.name == name).unwrap();
        let (entry, departure) = (find("Sig-3-F"), find("Sig-2-H"));
        let n = &mut plan.signals[entry];
        n.stop = Some((1100, false).into());
        n.proceed = commands(&[("clear", 1100, true), ("40_clear", 1101, false)]);
        n.announces = true;
        n.distant_commands = commands(&[
            ("caution", 1102, false),
            ("clear", 1102, true),
            ("expect_40", 1103, false),
        ]);
        let n = &mut plan.signals[departure];
        n.stop = Some((1200, false).into());
        n.proceed = commands(&[("clear", 1200, true), ("40_clear", 1201, false)]);

        let mut z = Bench::on(plan, None);
        z.settle();
        let mut z = emptied(z);
        z.ready("Sig-3-F", 5);
        assert_eq!(z.aspect("Sig-3-F"), "caution");
        z.sent.clear();
        z.ready("Sig-2-H", 23);
        assert_eq!(z.aspect("Sig-2-H"), "40_clear");
        assert_eq!(z.aspect("Sig-3-F"), "expect_40");
        for (address, straight) in [(1201, false), (1100, true), (1103, false)] {
            let own = z.r.switch_command(address, straight, true);
            assert!(z.sent.contains(&own), "{address}");
        }
        // another throttle puts only the main one to stop, its distant one stays as it was
        let stop = z.r.switch_command(1100, false, true);
        z.r.output_heard(z.t, (1100, false));
        assert!(!z.sent.contains(&stop));
        z.settle();
        assert_eq!(z.aspect("Sig-3-F"), "stop");
    }

    /// Hl has no repeated aspects, so the warning has to come one signal earlier.
    #[test]
    fn near_signals_in_hl() {
        use crate::signals::{Limit, Signalling};
        let mut plan = Plan::test();
        plan.signal_system = Signalling::Hl;
        for n in &mut plan.signals {
            (n.stop, n.proceed) = (None, BTreeMap::new());
        }
        let i = plan.signals.iter().position(|n| n.name == "Sig-2-H");
        for (near, before) in [(false, "clear"), (true, "caution")] {
            plan.signals[i.unwrap()].near = near;
            let mut r = Bench::on(plan.clone(), None).r;
            r.aspects.insert(i.unwrap(), Aspect::CAUTION);
            let next = r.announced_by(i);
            let aspect = Aspect::main(Limit::None, next, false);
            assert_eq!(aspect, Aspect::from_id(before).unwrap());
        }
    }

    /// A distant signal added or changed in the editor counts at once.
    #[test]
    fn changed_distant_signals_count_at_once() {
        use crate::plan::DistantSignal;
        let plan = Plan::test();
        let mut z = Bench::on(plan.clone(), None);
        let main = plan.signals.iter().find(|n| n.name == "Sig-3-F").unwrap();
        let mut changed = plan.clone();
        changed.distant_signals.push(DistantSignal {
            x: main.x + if main.left { 10.0 } else { -10.0 },
            y: main.y,
            left: main.left,
            ..DistantSignal::default()
        });
        assert_eq!(z.r.tracks.main_signal(0), None);
        z.r.set_plan(changed);
        assert!(z.r.tracks.main_signal(0).is_some());
    }

    /// Speeds over the switches, and a next signal nearer than the braking distance.
    #[test]
    fn aspects_by_speeds_of_switches() {
        let mut plan = Plan::test();
        // they are only drawn, so that they can show anything
        for n in &mut plan.signals {
            (n.stop, n.proceed) = (None, BTreeMap::new());
        }
        let all: Vec<u16> = plan.switches.iter().map(|v| v.address).collect();
        let near = plan.signals.iter().position(|n| n.name == "Sig-3-F");
        let near = near.unwrap();
        for (speed, near_next, departure, entry) in [
            (None, false, "40_clear", "expect_40"),
            (Some(30), false, "30_clear", "expect_40"),
            (Some(60), false, "60_clear", "expect_60"),
            (Some(80), true, "80_clear", "repeat_expect_80"),
            (Some(120), true, "120_clear", "repeat_expect_120"),
        ] {
            for v in &mut plan.switches {
                v.speed = speed;
            }
            plan.signals[near].near = near_next;
            let mut z = Bench::on(plan.clone(), None);
            z.settle();
            let mut z = emptied(z);
            z.ready("Sig-3-F", 5);
            let repeats = if near_next {
                "repeat_caution"
            } else {
                "caution"
            };
            assert_eq!(z.aspect("Sig-3-F"), repeats);
            z.ready("Sig-2-H", 23);
            assert_eq!(z.aspect("Sig-2-H"), departure);
            assert_eq!(z.aspect("Sig-3-F"), entry);
        }
        // the slowest switch of the route decides
        for v in &mut plan.switches {
            v.speed = Some(if v.address == all[0] { 50 } else { 100 });
        }
        let r = Bench::on(plan.clone(), None).r;
        let over = |t: &&crate::routes::Route| {
            let slow = |s: &&(u16, bool)| s.0 == all[0] && !s.1;
            t.parts.iter().flat_map(|p| &p.switches).any(|s| slow(&s))
        };
        let route = r.tracks.routes.iter().filter(|t| !t.shunting).find(over);
        let aspect = r.route_aspect(route.unwrap());
        assert!(aspect.id().starts_with("50_"), "{}", aspect.id());
    }

    /// Green, yellow and flashing yellow of Sig-1-P are one and the same output.
    #[test]
    fn aspects_with_one_output_are_not_sent_again() {
        let mut z = empty_layout();
        z.ready("Sig-1-P", 13);
        assert_eq!(z.aspect("Sig-1-P"), "caution");
        z.sent.clear();
        z.ready("Sig-1-K", 17);
        assert_eq!(z.aspect("Sig-1-K"), "40_caution");
        assert_eq!(z.aspect("Sig-1-P"), "expect_40");
        let address = z.r.plan.signals[z.signal("Sig-1-P")].stop.as_ref().unwrap();
        let address = address.outputs()[0].0;
        let own = encode::switch(address, false, true);
        assert!(!z.sent.contains(&own), "{:?}", z.sent);
    }

    #[test]
    fn signal_by_hand() {
        let mut z = empty_layout();
        let i = z.signal("Sig-2-J");
        for aspect in ["40_clear", "40_expect_40", "shunting"] {
            let e = z.command(&format!("signal {i} {aspect}")).unwrap_err();
            assert!(e.starts_with("CONFIRM"), "{e}");
            z.command(&format!("signal {i} {aspect} 1")).unwrap();
            z.run(0.5);
            assert_eq!(z.aspect("Sig-2-J"), aspect);
        }
        // all routes from here are slow, it has no green alone
        z.command(&format!("signal {i} 1 1")).unwrap();
        z.run(0.5);
        assert_eq!(z.aspect("Sig-2-J"), "40_clear");
        let e = z.command(&format!("signal {i} caution 1")).unwrap_err();
        assert!(e.contains("has no command"), "{e}");
        assert!(z.command(&format!("signal {i} 2 1")).is_err());
        // a route takes it over
        z.ready("Sig-2-J", 40);
        assert_eq!(z.aspect("Sig-2-J"), "40_caution");
    }

    #[test]
    fn occupied_track_needs_confirmation() {
        let mut z = Bench::new();
        // Lipova 1 is occupied by a standing train
        let e = z.route("Sig-3-F", 5, "").unwrap_err();
        assert!(e.starts_with("CONFIRM"), "{e}");
        assert_eq!(z.phase(), "none");
        z.route("Sig-3-F", 5, "1").unwrap();
        z.run(2.0);
        assert_eq!(z.phase(), "ready");
        assert!(!z.clear("Sig-3-F"), "no clear signal onto a train");
        z.cancel("").unwrap();
        assert_eq!(z.phase(), "none");
        // occupied section on the way can not be forced
        z.sensor(29, true);
        let e = z.route("Sig-2-C", 31, "1").unwrap_err();
        assert!(e.contains("is not free"), "{e}");
        // and a section just vacated is not free yet
        z.sensor(29, false);
        assert!(z.route("Sig-2-C", 31, "1").is_err());
        z.run(4.0);
        z.route("Sig-2-C", 31, "").unwrap();
    }

    /// The signal clears by itself after the train has left the target, not when it has only
    /// lost contact for a moment.
    #[test]
    fn signal_waits_for_a_free_target() {
        let mut z = Bench::new();
        z.route("Sig-3-F", 5, "1").unwrap();
        z.run(2.0);
        assert!(!z.clear("Sig-3-F"));
        z.sensor(5, false);
        z.run(2.0);
        assert!(!z.clear("Sig-3-F"));
        z.sensor(5, true);
        z.run(6.0);
        assert!(!z.clear("Sig-3-F"), "it was only a loss of contact");
        // no train at all, so the detector confirms it
        z.s.trains.clear();
        z.sensor(5, false);
        for _ in 0..40 {
            z.run(1.0);
        }
        assert!(z.clear("Sig-3-F"));
        assert!(z.said("permits a ride"));
        assert_eq!(z.phase(), "ready");
        // from now on it is a usual route
        z.sensor(5, true);
        assert!(!z.clear("Sig-3-F"));
        assert!(z.said("out of order"));
    }

    /// A switch beside the route moves and is locked with it, a section beside it has to be free.
    #[test]
    fn conditions_of_a_route() {
        use crate::route_table::{Condition, Decision, RouteKey};
        let mut plan = Plan::test();
        let t = Tracks::new(&plan);
        let signal = plan
            .signals
            .iter()
            .position(|n| n.name == "Sig-1-C")
            .unwrap();
        let mut all = t.routes.iter();
        let r = all.find(|r| r.signal == signal && !r.shunting).unwrap();
        plan.route_table.decisions.push(Decision {
            route: RouteKey::new(&plan, &t, r),
            allowed: true,
            conditions: vec![
                Condition::Switch(215, false),
                Condition::Free(37),
                Condition::Occupied(5),
            ],
        });
        let plan = Plan::from_json(&plan.json()).unwrap();
        let mut z = Bench::on(plan.clone(), None);
        z.settle();
        z.command("switch 215 1").unwrap();
        z.run(2.0);
        z.sensor(5, false);
        let e = z.route("Sig-1-C", 29, "1").unwrap_err();
        assert!(e.contains("has to be occupied"), "{e}");
        z.sensor(5, true);
        z.sensor(37, true);
        let e = z.route("Sig-1-C", 29, "1").unwrap_err();
        assert!(e.contains("37") && e.contains("is not free"), "{e}");
        z.sensor(37, false);
        z.run(5.0);
        z.route("Sig-1-C", 29, "").unwrap();
        z.run(3.0);
        assert!(z.clear("Sig-1-C"));
        assert_eq!(z.r.state.switches.get(&215), Some(&false));
        assert!(z.command("switch 215 1").is_err(), "it is locked");
        // the diverging switch beside the route does not slow the train down
        assert!(!z.aspect("Sig-1-C").starts_with("40"));
        // nobody else gets into the section beside it
        let section = z.section(37);
        let mut others = z.r.tracks.routes.iter();
        let other = others.find(|r| r.parts.iter().skip(1).any(|p| p.section == section));
        let other = other.unwrap().clone();
        assert!(z.r.check(z.t, &other, None).is_err());
        z.sensor(37, true);
        assert!(!z.clear("Sig-1-C"));
        assert_eq!(z.phase(), "broken");

        // what can not be met refuses the whole route, and the check of the plan says it
        let mut wrong = plan;
        wrong.route_table.decisions[0].conditions = vec![Condition::Free(999)];
        let t = Tracks::new(&wrong);
        assert_eq!(t.refused.len(), 1);
        assert_eq!(crate::route_table::mistakes(&wrong, &t).len(), 1);
    }

    /// An output with two states never changes under a train.
    #[test]
    fn changeover_of_a_track() {
        let mut plan = Plan::test();
        let sensors = vec![29];
        let changeover = Changeover {
            sensors: sensors.clone(),
            ..Changeover::default()
        };
        plan.lights.push(Light {
            address: 300,
            name: "Programming".into(),
            changeover: Some(changeover),
            ..Light::default()
        });
        let mut wrong = plan.clone();
        wrong.lights.last_mut().unwrap().changeover = Some(Changeover {
            sensors: vec![99],
            ..Changeover::default()
        });
        assert!(Plan::from_json(&wrong.json()).is_err());
        let plan = Plan::from_json(&plan.json()).unwrap();

        let mut z = Bench::on(plan, None);
        z.settle();
        z.command("light 300 1").unwrap();
        let report = |z: &mut Bench, occupied| {
            let line = Event::Line(crate::stations::sensor_line(29, occupied));
            z.r.handle_event(z.wall(), z.t, &line);
        };
        report(&mut z, true);
        let e = z.command("light 300 0").unwrap_err();
        assert!(e.contains("is not free"), "{e}");
        z.run(1.0);
        report(&mut z, false);
        z.run(6.0);
        z.command("light 300 0").unwrap();
        z.route("Sig-1-C", 29, "").unwrap();
        let e = z.command("light 300 1").unwrap_err();
        assert!(e.contains("train route"), "{e}");
    }

    /// The train moves it by itself, and no route leads over it the other way.
    #[test]
    fn switch_without_a_drive() {
        let plan = Plan::test();
        let all = Tracks::new(&plan).routes;
        // one over which train 11 rides from behind when it leaves its track
        let (i, plan) = (0..plan.switches.len())
            .find_map(|i| {
                let mut p = plan.clone();
                (p.switches[i].undriven, p.switches[i].address) = (true, 3001);
                let t = Tracks::new(&p);
                let mut own = t
                    .routes
                    .iter()
                    .filter(|r| r.start == p.section_with(5).unwrap());
                let over = |r: &Route| r.parts.iter().any(|q| q.switches.contains(&(3001, true)));
                own.any(over).then_some((i, p))
            })
            .unwrap();
        let old = Plan::test().switches[i].address;
        let t = Tracks::new(&plan);
        let over = |all: &[Route], address: u16| {
            let uses = |r: &&Route| r.all_switches().any(|s| s.0 == address);
            all.iter().filter(uses).count()
        };
        assert!(over(&t.routes, 3001) > 0 && over(&t.routes, 3001) < over(&all, old));
        let index = t.routes.iter().position(|r| {
            r.start == plan.section_with(5).unwrap()
                && r.all_switches().any(|s| *s == (3001, true))
                && !r.shunting
        });
        let r = t.routes[index.unwrap()].clone();
        let plan = Plan::from_json(&plan.json()).unwrap();
        let mut wrong = plan.clone();
        wrong.switches[i].address = 200;
        assert!(
            Plan::from_json(&wrong.json()).is_err(),
            "an output can not have it"
        );

        let mut z = Bench::on(plan.clone(), None);
        z.settle();
        assert!(z.command("switch 3001 1").is_err());
        z.r.state.switches.insert(3001, false);
        z.s.switches.insert(3001, false);
        let name = plan.signals[r.signal].name.clone();
        let to = plan.sections[r.target].sensor.unwrap();
        z.route(&name, to, "").unwrap();
        z.run(5.0);
        assert!(z.clear(&name), "{:?}", z.r.notices);
        assert!(!z.r.state.switches[&3001], "the train is still waiting");
        z.command("acquire 11").unwrap();
        z.run(1.0);
        let forward = u8::from(plan.trains.iter().any(|t| t.address == 11 && t.forward));
        z.command(&format!("direction 11 {forward}")).unwrap();
        z.command("speed 11 80").unwrap();
        for _ in 0..600 {
            z.run(0.1);
            if z.s.sensors_under(11) == [to] {
                break;
            }
        }
        z.command("speed 11 0").unwrap();
        z.run(6.0);
        assert!(z.r.state.switches[&3001] && z.s.switches[&3001]);
        assert!(z.r.locks.is_empty(), "{}", z.phase());
        assert!(z.s.notices.is_empty(), "{:?}", z.s.notices);
        // nothing for it has ever gone out
        assert!(z.sent.iter().all(|b| b[0] != 0xB0 || !matches!(decode(b), Ok(Message::Switch { address, .. }) if address > 2048 || address == old)));
    }

    #[test]
    fn cancelling() {
        let mut z = Bench::new();
        z.route("Sig-2-C", 31, "").unwrap();
        z.run(2.0);
        // a train waits in front of the signal: release with a delay
        z.cancel("").unwrap();
        assert!(!z.clear("Sig-2-C"));
        assert_eq!(z.phase(), "releasing");
        assert!(z.command("switch 200 0").is_err());
        z.run(5.0);
        assert_eq!(z.phase(), "none");
        z.command("switch 200 0").unwrap();
        // the train did not stop in time
        z.route("Sig-2-C", 31, "").unwrap();
        z.run(2.0);
        z.cancel("").unwrap();
        z.sensor(15, true);
        z.run(6.0);
        assert_eq!(z.phase(), "passing");
        assert!(z.cancel("").unwrap_err().starts_with("CONFIRM"));
        z.cancel("1").unwrap();
        assert_eq!(z.phase(), "none");
    }

    /// Short loss of contact and a power cut must not release anything.
    #[test]
    fn lost_contact_does_not_release() {
        let mut z = Bench::new();
        z.route("Sig-2-C", 31, "").unwrap();
        z.run(2.0);
        z.sensor(15, true);
        // standing train without contact, however long: it never reached 29
        z.sensor(15, false);
        z.run(20.0);
        assert!(z.r.locked_by(200).is_some());
        z.sensor(15, true);
        z.sensor(29, true);
        z.sensor(15, false);
        z.run(3.0);
        z.sensor(15, true);
        z.run(0.5);
        z.sensor(15, false);
        z.run(3.0);
        assert!(z.r.locked_by(200).is_some(), "flickered under the train");
        z.command("power 0").unwrap();
        z.run(30.0);
        assert!(z.r.locked_by(200).is_some(), "sensors without power");
        z.command("power 1").unwrap();
        z.run(1.0);
        z.sensor(15, true);
        z.run(10.0);
        assert!(z.r.locked_by(200).is_some());
        z.sensor(15, false);
        z.run(5.0);
        assert!(z.r.locked_by(200).is_none());
        assert_eq!(z.phase(), "passing", "29 and 31 are still locked");
    }

    /// The return loop begins and ends in the same section, so its sensor does not tell
    /// the end of a leaving train from the front of a coming one.
    #[test]
    fn twice_through_the_throat() {
        let set = || {
            let mut z = empty_layout();
            z.sensor(6, true);
            z.route("Sig-2-I", 7, "").unwrap();
            z.run(3.0);
            assert_eq!(z.phase(), "ready");
            z.sensor(37, true);
            assert_eq!(z.phase(), "passing");
            z.sensor(6, false);
            z.sensor(40, true);
            z
        };
        let locked = |z: &mut Bench| z.route("Sig-2-J", 35, "").is_err();

        // longer than the loop: its end is in the throat all the time
        let mut z = set();
        z.sensor(37, false);
        z.sensor(37, true);
        z.run(10.0);
        assert_eq!(z.phase(), "passing", "a bad contact of its end");
        for n in [38, 7] {
            z.sensor(n, true);
            z.run(5.0);
            assert_eq!(z.phase(), "passing");
        }
        for n in [40, 38] {
            z.sensor(n, false);
            z.run(5.0);
            assert!(locked(&mut z), "{n}");
        }
        z.sensor(37, false);
        z.run(1.0);
        assert_eq!(z.phase(), "passing");
        z.run(5.0);
        assert_eq!(z.phase(), "none");
        assert!(!z.said("Attention"), "{:?}", z.r.notices);

        // a short one leaves the throat empty, but it will come back
        let mut z = set();
        z.sensor(37, false);
        z.run(10.0);
        assert!(locked(&mut z));
        z.sensor(38, true);
        z.sensor(40, false);
        z.sensor(37, true);
        z.sensor(38, false);
        z.run(10.0);
        assert!(locked(&mut z));
        z.sensor(7, true);
        z.sensor(37, false);
        z.run(6.0);
        assert_eq!(z.phase(), "none");
        assert!(!z.said("Attention"), "{:?}", z.r.notices);

        // something else in the empty throat while the train is in the loop
        let mut z = set();
        z.sensor(37, false);
        z.run(10.0);
        z.sensor(37, true);
        assert_eq!(z.phase(), "broken");
        assert!(z.said("out of order"));
    }

    #[test]
    fn anything_unexpected_stops_the_signal() {
        let set = || {
            let mut z = Bench::new();
            z.route("Sig-2-C", 31, "").unwrap();
            z.run(2.0);
            assert!(z.clear("Sig-2-C"));
            z
        };
        let broken = |z: &mut Bench, why: &str| {
            z.run(0.5);
            assert_eq!(z.phase(), "broken");
            assert!(!z.clear("Sig-2-C"));
            assert!(z.said(why), "{why}");
            z.run(30.0);
            assert_eq!(z.phase(), "broken", "stays locked");
        };
        // another throttle moves a switch
        let mut z = set();
        z.receive(&z.r.switch_command(202, false, true));
        broken(&mut z, "by another throttle");
        z.cancel("").unwrap();
        // a train from the other side
        let mut z = set();
        z.sensor(31, true);
        broken(&mut z, "out of order");
        // connection lost and restored
        let mut z = set();
        z.r.handle_event(z.wall(), z.t, &Event::Disconnected("x".into()));
        z.r.handle_event(z.wall(), z.t, &Event::Connected);
        broken(&mut z, "after the connection failed");
        // section occupied while the switches are still moving
        let mut z = Bench::new();
        z.route("Sig-2-C", 31, "").unwrap();
        z.sensor(15, true);
        broken(&mut z, "before it was set");
    }

    /// The start section holds the switch, the waiting train stands on it.
    #[test]
    fn approach_section() {
        let mut z = Bench::new();
        z.command("switch 219 1").unwrap();
        z.sensor(17, true);
        let e = z.route("Sig-3-J", 21, "").map_err(|e| e.contains("20"));
        assert_eq!(e, Ok(()), "219 already points there");
        z.run(2.0);
        assert!(z.command("switch 219 0 1").is_err());
        z.sensor(20, true);
        z.sensor(17, false);
        z.run(2.0);
        assert!(z.r.locked_by(219).is_some());
        z.run(3.0);
        assert!(z.r.locked_by(219).is_none());
        assert!(z.r.locked_by(220).is_some());
        // now the switch has to move under the train
        let mut z = Bench::new();
        z.command("switch 219 0").unwrap();
        z.sensor(17, true);
        let e = z.route("Sig-3-J", 21, "").unwrap_err();
        assert!(e.starts_with("CONFIRM") && e.contains("20"), "{e}");
        z.route("Sig-3-J", 21, "1").unwrap();
        z.run(2.0);
        assert!(z.r.state.switches[&219]);
    }

    /// A faulty sensor must not make the line unusable.
    #[test]
    fn flickering_sensor() {
        let mut z = Bench::new();
        for _ in 0..10 {
            z.sensor(29, true);
            z.sensor(29, false);
        }
        let e = z.route("Sig-2-C", 31, "").unwrap_err();
        assert!(e.starts_with("CONFIRM") && e.contains("flickers"), "{e}");
        z.route("Sig-2-C", 31, "1").unwrap();
        z.run(2.0);
        z.sensor(29, true);
        assert_eq!(z.phase(), "ready", "the faulty sensor is ignored");
        for (n, occupied) in [(15, true), (31, true), (15, false)] {
            z.sensor(n, occupied);
        }
        z.run(5.0);
        assert!(z.r.locked_by(200).is_none());
        assert_eq!(z.phase(), "passing", "nobody knows whether 29 is empty");
        z.cancel("1").unwrap();
    }

    /// With a delay the same sensor can be relied on again.
    #[test]
    fn flickering_sensor_with_a_delay() {
        let mut plan = Plan::test();
        let u = plan.sections.iter_mut().find(|u| u.sensor == Some(29));
        u.unwrap().free_delay = 3.0;
        let mut z = Bench::on(plan, None);
        z.run(3.0);
        for _ in 0..10 {
            z.sensor(29, true);
            z.sensor(29, false);
        }
        let e = z.route("Sig-2-C", 31, "").unwrap_err();
        assert!(e.contains("is not free"), "{e}");
        z.run(5.0);
        z.route("Sig-2-C", 31, "").unwrap();
        z.run(2.0);
        z.sensor(15, true);
        z.sensor(29, true);
        z.run(1.0);
        z.sensor(15, false);
        for _ in 0..10 {
            z.sensor(29, false);
            z.run(2.0);
            z.sensor(29, true);
        }
        assert!(z.r.locked_by(200).is_none(), "15 has no delay");
        assert_eq!(z.r.state.sensors[&29].occupied, Some(true));
        z.sensor(31, true);
        z.sensor(29, false);
        z.run(3.5);
        assert_eq!(z.r.state.sensors[&29].occupied, Some(false));
        assert!(z.r.not_free(z.t, 29).is_some());
        z.run(0.6);
        // 4 s since the train left, not 4 s after the delay
        assert_eq!(z.r.not_free(z.t, 29), None);
    }

    #[test]
    fn plan_can_not_change_under_a_route() {
        let mut z = Bench::new();
        z.route("Sig-2-C", 31, "").unwrap();
        let mut new = z.r.plan.clone();
        new.locomotives.pop();
        assert_eq!(z.r.can_change_plan(&new), Ok(()));
        z.r.set_plan(new.clone());
        assert_eq!(z.phase(), "setting", "locomotives do not matter");
        new.sections[0].lines[0][0][0] += 1.0;
        assert!(z.r.can_change_plan(&new).is_err());
        // the end of the program returns the signal to stop
        z.run(2.0);
        assert!(z.clear("Sig-2-C"));
        z.r.shut_down(z.t);
        z.run(0.5);
        assert!(!z.clear("Sig-2-C"));
    }
}
