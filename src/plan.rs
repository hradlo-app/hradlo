//! The layout plan the user edits in the application: tracks with sensors,
//! switches, signals, labels, lights and locomotives. Stored as JSON.

use crate::tr;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::loconet::LAST_FUNCTION;
use crate::rules::Rule;
use crate::signals::Aspect;
use crate::stations::{Settings, System};
use crate::turntables::Turntable;

/// Minutes of a day.
const DAY: u16 = 24 * 60;
pub const MAX_NAME: usize = 60;
const MAX_COORDINATE: f64 = 10_000.0;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Plan {
    pub name: String,
    pub command_station: String,
    /// Its kind, see `stations::SYSTEMS`.
    #[serde(default = "loconet")]
    pub command_station_system: String,
    /// Shown in the panel; empty = the name that the command station tells itself.
    #[serde(default)]
    pub command_station_name: String,
    /// See `stations::Settings::swapped`; LocoNet does not need it.
    #[serde(default)]
    pub swapped_outputs: bool,
    pub sections: Vec<Section>,
    pub switches: Vec<Switch>,
    pub labels: Vec<Label>,
    #[serde(default)]
    pub signals: Vec<Signal>,
    #[serde(default)]
    pub lights: Vec<Light>,
    pub locomotives: Vec<Locomotive>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wagons: Vec<Wagon>,
    #[serde(default)]
    pub trains: Vec<Train>,
    #[serde(default)]
    pub panels: Vec<Panel>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<Rule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub turntables: Vec<Turntable>,
}

/// A part of the plan with its own tab above it; only for looking, it does not divide
/// the layout.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Panel {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

fn loconet() -> String {
    System::LbServer.info().id.into()
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Section {
    /// Address of the occupancy sensor (LS); None = track without detection.
    pub sensor: Option<u16>,
    pub name: String,
    pub lines: Vec<Vec<[f64; 2]>>,
    /// Dead-end track: a buffer stop is drawn at its free end.
    #[serde(default)]
    pub dead_end: bool,
    /// Automatic trains keep to their station speed here.
    #[serde(default)]
    pub slow: bool,
    /// Real length in centimeters, for the simulator; None = it estimates it.
    #[serde(default)]
    pub length: Option<u32>,
    /// Seconds for which the sensor has to report free before it is believed. There is none
    /// for occupied: the time to stop a train runs from that report.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub free_delay: f64,
}

const MAX_FREE_DELAY: f64 = 60.0;

fn is_zero(x: &f64) -> bool {
    *x == 0.0
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Switch {
    /// Address of the switch (LT).
    pub address: u16,
    pub name: String,
    pub symbols: Vec<SwitchSymbol>,
    /// Sensors of the sections the switch lies in: it is not moved under a train.
    pub sensors: Vec<u16>,
    /// Wired the other way round: it goes straight when told to diverge. Only messages
    /// of the command station are turned round, everything else has the real position.
    #[serde(default)]
    pub inverted: bool,
    /// Trains may go 60 km/h over its diverging leg, otherwise 40. Only for the signals.
    #[serde(default, skip_serializing_if = "is_false")]
    pub fast: bool,
}

fn is_false(x: &bool) -> bool {
    !x
}

/// Symbol of a switch and the direction in which its branch leaves.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct SwitchSymbol {
    pub x: f64,
    pub y: f64,
    pub right: bool,
    pub down: bool,
    /// Lies on a slanted track: the points are at the bottom (`down`) or top, the
    /// straight leg continues on the slant and the branch is horizontal (`right`).
    #[serde(default)]
    pub slanted: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Signal {
    pub name: String,
    pub x: f64,
    pub y: f64,
    /// Valid for trains going left.
    pub left: bool,
    pub shunting: bool,
    /// Command (address, straight) for "stop"; None = signal without an output.
    pub stop: Option<(u16, bool)>,
    /// Commands for the aspects that allow driving; only those the signal can show.
    pub proceed: BTreeMap<Aspect, (u16, bool)>,
    /// An entry signal after a long line. It has a distant signal of its own, so the
    /// signal before it does not say what to expect here.
    #[serde(default)]
    pub distant: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum LabelKind {
    Station,
    Track,
    Direction,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Label {
    pub x: f64,
    pub y: f64,
    pub text: String,
    pub kind: LabelKind,
}

/// Lights of the layout, such as street lamps, on an output of an accessory module.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Light {
    /// Address of the output (LT); "straight" turns it on.
    pub address: u16,
    pub name: String,
    /// Wired the other way round, as `Switch::inverted`.
    #[serde(default)]
    pub inverted: bool,
    /// Minutes of the day in model time when it turns on and off by itself; both or
    /// neither. It may shine over midnight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub off: Option<u16>,
}

impl Light {
    /// Should it shine at this minute of the day? None = only by hand.
    pub fn shines_at(&self, minute: u16) -> Option<bool> {
        Some(within(self.on?, self.off?, minute))
    }
}

/// Is a minute of the day in a period that may go over midnight?
pub fn within(from: u16, to: u16, minute: u16) -> bool {
    if from < to {
        (from..to).contains(&minute)
    } else {
        !(to..from).contains(&minute)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Locomotive {
    pub address: u16,
    pub name: String,
    /// Labels of F0-F8 and of the higher ones up to the last named, at most F28. Version
    /// 0.2.6 and older open only plans with nine of them.
    pub functions: Vec<String>,
    /// Others coupled to it, they do what it does and can not be driven by themselves.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub helpers: Vec<Helper>,
}

/// A wagon with a decoder, for example for its lights. It has only functions, nobody can
/// drive it. See `controller/wagons.rs`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Wagon {
    pub address: u16,
    pub name: String,
    /// The same as with a locomotive.
    pub functions: Vec<String>,
    /// The locomotive that pulls it now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locomotive: Option<u16>,
    /// Functions that are on while that locomotive is being driven.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub automatic: Vec<u8>,
}

/// A locomotive coupled to another one, in front of it, behind it, or anywhere in the train.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Helper {
    pub address: u16,
    /// Turned the other way than the leading one.
    #[serde(default, skip_serializing_if = "is_false")]
    pub reversed: bool,
    /// Percent of the speed of the leading one, so that both go equally fast.
    #[serde(default = "same_speed", skip_serializing_if = "is_same_speed")]
    pub speed: u8,
    /// Functions of the leading one switch the same ones here.
    #[serde(default, skip_serializing_if = "is_false")]
    pub functions: bool,
}

fn same_speed() -> u8 {
    100
}

fn is_same_speed(x: &u8) -> bool {
    *x == 100
}

/// Timetable of a locomotive that drives by itself, over and over, until the
/// user ends it. The first stop is its home track, where it starts and ends.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Train {
    /// Address of the locomotive; also identifies the train.
    pub address: u16,
    pub stops: Vec<Stop>,
    /// The locomotive drives forward when it leaves home.
    pub forward: bool,
    /// Percent of full speed in stations and on the open line.
    pub station_speed: u8,
    pub line_speed: u8,
    /// Functions switched on for the whole ride (lights, sound).
    pub functions: Vec<u8>,
    /// Departs only after its route has stayed free for this many seconds, so
    /// that trains in a hurry can go first.
    pub give_way: u8,
    /// Departures by the clock repeat after this many minutes of model time.
    #[serde(default = "every_hour")]
    pub every: u16,
}

fn every_hour() -> u16 {
    60
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Stop {
    /// Tracks where the train may stop, the preferred one first.
    pub tracks: Vec<StopTrack>,
    /// Side to which the train then leaves, as seen on the plan.
    #[serde(default)]
    pub departure: Side,
    /// How long it waits, in seconds. Zero is a shunting move.
    pub wait: f64,
    /// Does not leave before this minute of the day (model time).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub departs: Option<u16>,
}

impl Stop {
    /// Only a change of direction; passengers do not get on.
    pub fn shunting(&self) -> bool {
        self.wait == 0.0 && self.departs.is_none()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StopTrack {
    pub sensor: u16,
    /// Seconds from entering the track until the train has to stand.
    pub time: f64,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    /// Not chosen yet, or in an older plan: whichever way is shorter. The panel fills in the side.
    #[default]
    Any,
    Left,
    Right,
}

impl Default for Plan {
    /// Nothing has been drawn yet.
    fn default() -> Self {
        Plan {
            name: tr!("Layout", "Kolejiště", "Anlage"),
            command_station: String::new(),
            command_station_system: loconet(),
            command_station_name: String::new(),
            swapped_outputs: false,
            sections: vec![],
            switches: vec![],
            labels: vec![],
            signals: vec![],
            lights: vec![],
            locomotives: vec![],
            wagons: vec![],
            trains: vec![],
            panels: vec![],
            rules: vec![],
            turntables: vec![],
        }
    }
}

fn valid_name(t: &str) -> bool {
    t.chars().count() <= MAX_NAME
}

fn valid_point(b: &[f64; 2]) -> bool {
    b.iter().all(|x| x.abs() <= MAX_COORDINATE)
}

#[cfg(test)]
impl Plan {
    /// A layout with 40 sections and 16 trains.
    pub fn test() -> Plan {
        serde_json::from_str(include_str!("../tests/data/layout.json")).unwrap()
    }

    /// The same with lengths of all sections.
    pub fn measured() -> Plan {
        let lengths = include_str!("../tests/data/lengths.json");
        let lengths: BTreeMap<u16, u32> = serde_json::from_str(lengths).unwrap();
        let mut plan = Plan::test();
        for s in &mut plan.sections {
            s.length = s.sensor.map(|n| lengths[&n]);
        }
        plan
    }
}

impl Plan {
    pub fn from_json(text: &str) -> Result<Plan, String> {
        let unreadable = |e: serde_json::Error| {
            tr!(
                "the plan can not be read: {e}",
                "plán nejde přečíst: {e}",
                "der Gleisplan kann nicht gelesen werden: {e}"
            )
        };
        let p: Plan = serde_json::from_str(text).map_err(unreadable)?;
        p.validate()?;
        Ok(p)
    }

    pub fn json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a plan can always be serialized")
    }

    /// Do both plans describe the same tracks, switches and signals?
    pub fn same_tracks(&self, other: &Plan) -> bool {
        self.sections == other.sections
            && self.switches == other.switches
            && self.signals == other.signals
            && self.turntables == other.turntables
    }

    /// Locomotives coupled to the given one.
    pub fn helpers(&self, address: u16) -> &[Helper] {
        let l = self.locomotives.iter().find(|l| l.address == address);
        l.map_or(&[], |l| &l.helpers)
    }

    /// The locomotive to which the given one is coupled.
    pub fn leader_of(&self, address: u16) -> Option<u16> {
        let has = |l: &&Locomotive| l.helpers.iter().any(|h| h.address == address);
        self.locomotives.iter().find(has).map(|l| l.address)
    }

    pub fn wagon(&self, address: u16) -> Option<&Wagon> {
        self.wagons.iter().find(|w| w.address == address)
    }

    /// Addresses and names of everything with a decoder: locomotives, then wagons.
    fn vehicles(&self) -> Vec<(u16, &str)> {
        let locomotives = self.locomotives.iter().map(|l| (l.address, &*l.name));
        let wagons = self.wagons.iter().map(|w| (w.address, &*w.name));
        locomotives.chain(wagons).collect()
    }

    /// A locomotive or a wagon has got another address.
    pub fn readdress(&mut self, old: u16, new: u16) {
        for l in &mut self.locomotives {
            let own = l.helpers.iter_mut().map(|h| &mut h.address);
            own.chain([&mut l.address])
                .filter(|a| **a == old)
                .for_each(|a| *a = new);
        }
        for w in &mut self.wagons {
            let with = w.locomotive.iter_mut();
            with.chain([&mut w.address])
                .filter(|a| **a == old)
                .for_each(|a| *a = new);
        }
        for t in self.trains.iter_mut().filter(|t| t.address == old) {
            t.address = new;
        }
        self.rules.iter_mut().for_each(|r| r.readdress(old, new));
    }

    /// Addresses of switches and lights wired the other way round.
    pub fn inverted_outputs(&self) -> BTreeSet<u16> {
        let switches = self.switches.iter().map(|v| (v.address, v.inverted));
        let lights = self.lights.iter().map(|l| (l.address, l.inverted));
        let inverted = switches.chain(lights).filter(|o| o.1);
        inverted.map(|o| o.0).collect()
    }

    pub fn system(&self) -> Result<System, String> {
        System::from_id(&self.command_station_system).ok_or(tr!(
            "unknown kind of command station",
            "neznámý typ centrály",
            "unbekannter Zentralentyp"
        ))
    }

    /// What the connection to the command station needs to know.
    pub fn settings(&self) -> Settings {
        let switches = self.switches.iter().flat_map(|v| v.sensors.iter().copied());
        let all: BTreeSet<u16> = self
            .sections
            .iter()
            .filter_map(|s| s.sensor)
            .chain(self.turntables.iter().filter_map(|t| t.sensor))
            .chain(switches)
            .collect();
        Settings {
            sensors: all.into_iter().collect(),
            swapped: self.swapped_outputs,
        }
    }

    fn validate(&self) -> Result<(), String> {
        self.validate_names()?;
        self.validate_panels()?;
        self.validate_sections()?;
        let mut addresses = self.validate_switches()?;
        self.validate_labels()?;
        self.validate_signals(&mut addresses)?;
        self.validate_lights(&mut addresses)?;
        self.validate_turntables(&addresses)?;
        let locomotives = self.validate_locomotives()?;
        self.validate_helpers()?;
        self.validate_wagons(locomotives)?;
        self.validate_trains()?;
        self.rules.iter().try_for_each(|r| r.validate(self))
    }

    fn validate_names(&self) -> Result<(), String> {
        if self.name.trim().is_empty() || !valid_name(&self.name) {
            return Err(tr!(
                "fill in the name of the layout (at most 60 characters)",
                "vyplňte název kolejiště (nejvýš 60 znaků)",
                "geben Sie den Namen der Anlage ein (höchstens 60 Zeichen)"
            ));
        }
        let system = self.system()?;
        if !self.command_station.is_empty() {
            system.complete(&self.command_station)?;
        }
        if !valid_name(&self.command_station_name) {
            return Err(tr!(
                "the name of the command station can have at most 60 characters",
                "název centrály může mít nejvýš 60 znaků",
                "der Name der Zentrale darf höchstens 60 Zeichen haben"
            ));
        }
        Ok(())
    }

    fn validate_panels(&self) -> Result<(), String> {
        for (i, p) in self.panels.iter().enumerate() {
            let same = self.panels[..i].iter().any(|q| q.name == p.name);
            if p.name.trim().is_empty() || !valid_name(&p.name) || same {
                return Err(tr!(
                    "every panel needs a different name (at most 60 characters)",
                    "každý panel potřebuje jiný název (nejvýš 60 znaků)",
                    "jede Ansicht braucht einen eigenen Namen (höchstens 60 Zeichen)"
                ));
            }
            let size = |x: f64| (1.0..=4.0 * MAX_COORDINATE).contains(&x);
            let corner = |x: f64| x.abs() <= 4.0 * MAX_COORDINATE;
            if !size(p.width) || !size(p.height) || !corner(p.x) || !corner(p.y) {
                return Err(tr!(
                    "panel {}: wrong part of the plan",
                    "panel {}: chybná část plánu",
                    "Ansicht {}: falscher Teil des Gleisplans",
                    p.name
                ));
            }
        }
        Ok(())
    }

    fn validate_sections(&self) -> Result<(), String> {
        for u in &self.sections {
            if u.sensor.is_some_and(|s| !(1..=4096).contains(&s)) {
                return Err(tr!(
                    "the sensor number must be 1 to 4096",
                    "číslo snímače musí být 1 až 4096",
                    "die Meldernummer muss 1 bis 4096 sein"
                ));
            }
            if u.length.is_some_and(|cm| !(1..=100_000).contains(&cm)) {
                return Err(tr!(
                    "the length of section {} must be 1 to 100000 cm",
                    "délka úseku {} musí být 1 až 100000 cm",
                    "die Länge von Abschnitt {} muss 1 bis 100000 cm sein",
                    u.name
                ));
            }
            if !(0.0..=MAX_FREE_DELAY).contains(&u.free_delay) {
                return Err(tr!(
                    "section {}: the delay of free must be 0 to {MAX_FREE_DELAY} s",
                    "úsek {}: zpoždění uvolnění musí být 0 až {MAX_FREE_DELAY} s", "Abschnitt {}: Die Verzögerung der Freimeldung muss 0 bis {MAX_FREE_DELAY} s sein",
                    u.name
                ));
            }
            if !valid_name(&u.name) {
                return Err(tr!(
                    "the name of section {} is too long",
                    "příliš dlouhý název úseku {}",
                    "der Name von Abschnitt {} ist zu lang",
                    u.name
                ));
            }
            if u.lines.is_empty()
                || u.lines
                    .iter()
                    .any(|c| c.len() < 2 || !c.iter().all(valid_point))
            {
                return Err(tr!(
                    "section {} has no track drawn",
                    "úsek {} nemá nakreslenou kolej",
                    "für Abschnitt {} ist kein Gleis gezeichnet",
                    u.name
                ));
            }
        }
        Ok(())
    }

    /// Returns the addresses of accessories taken by switches.
    fn validate_switches(&self) -> Result<BTreeSet<u16>, String> {
        let mut addresses = BTreeSet::new();
        for v in &self.switches {
            // 1017-1020 are reserved for querying the sensors
            if !(1..=2048).contains(&v.address) || (1017..=1020).contains(&v.address) {
                return Err(tr!(
                    "the address of a switch must be 1 to 2048 (except 1017–1020)",
                    "adresa výhybky musí být 1 až 2048 (kromě 1017–1020)",
                    "die Adresse einer Weiche muss 1 bis 2048 sein (außer 1017–1020)"
                ));
            }
            if !addresses.insert(v.address) {
                return Err(tr!(
                    "two switches have the address {}",
                    "adresu {} mají dvě výhybky",
                    "zwei Weichen haben die Adresse {}",
                    v.address
                ));
            }
            let places_ok = v.symbols.iter().all(|z| valid_point(&[z.x, z.y]));
            if !valid_name(&v.name) || v.symbols.is_empty() || !places_ok {
                return Err(tr!(
                    "switch {}: wrong name or place",
                    "výhybka {}: chybný název nebo umístění",
                    "Weiche {}: falscher Name oder Platz",
                    v.address
                ));
            }
        }
        Ok(addresses)
    }

    fn validate_labels(&self) -> Result<(), String> {
        if !self
            .labels
            .iter()
            .all(|n| valid_name(&n.text) && valid_point(&[n.x, n.y]))
        {
            return Err(tr!(
                "the label is too long",
                "příliš dlouhý nápis",
                "die Beschriftung ist zu lang"
            ));
        }
        Ok(())
    }

    /// Outputs of signals may be shared by signals, but not with a switch. Adds them to `addresses`.
    fn validate_signals(&self, addresses: &mut BTreeSet<u16>) -> Result<(), String> {
        for n in &self.signals {
            if !valid_name(&n.name) || !valid_point(&[n.x, n.y]) {
                return Err(tr!(
                    "signal {}: wrong name",
                    "návěstidlo {}: chybný název",
                    "Signal {}: falscher Name",
                    n.name
                ));
            }
            if n.stop.is_none() && !n.proceed.is_empty() {
                return Err(tr!(
                    "signal {}: fill in the address for stop",
                    "návěstidlo {}: vyplňte adresu pro stůj",
                    "Signal {}: geben Sie die Adresse für Halt ein",
                    n.name
                ));
            }
            if let Some(stop) = n.stop {
                let same = n.proceed.iter().find(|(_, c)| **c == stop);
                if let Some((a, _)) = same {
                    let name = a.name(n.shunting);
                    return Err(tr!(
                        "signal {}: stop and {name} have the same command",
                        "návěstidlo {}: stůj a {name} mají stejný povel",
                        "Signal {}: Halt und {name} haben denselben Befehl",
                        n.name
                    ));
                }
            }
            if n.proceed.contains_key(&Aspect::Stop) {
                return Err(tr!(
                    "signal {}: stop does not allow a ride",
                    "návěstidlo {}: stůj nedovoluje jízdu",
                    "Signal {}: Halt erlaubt keine Fahrt",
                    n.name
                ));
            }
            for (a, _) in n.stop.iter().chain(n.proceed.values()) {
                if !(1..=2048).contains(a) || (1017..=1020).contains(a) {
                    return Err(tr!(
                        "signal {}: the address must be 1 to 2048",
                        "návěstidlo {}: adresa musí být 1 až 2048",
                        "Signal {}: Die Adresse muss 1 bis 2048 sein",
                        n.name
                    ));
                }
                if addresses.contains(a) {
                    return Err(tr!(
                        "signal {}: a switch has the address {a}",
                        "návěstidlo {}: adresu {a} má výhybka",
                        "Signal {}: Die Adresse {a} hat eine Weiche",
                        n.name
                    ));
                }
            }
        }
        for n in &self.signals {
            addresses.extend(n.stop.iter().chain(n.proceed.values()).map(|c| c.0));
        }
        Ok(())
    }

    fn validate_lights(&self, addresses: &mut BTreeSet<u16>) -> Result<(), String> {
        for l in &self.lights {
            if !(1..=2048).contains(&l.address) || (1017..=1020).contains(&l.address) {
                return Err(tr!(
                    "light {}: the address must be 1 to 2048 (except 1017–1020)",
                    "světlo {}: adresa musí být 1 až 2048 (kromě 1017–1020)",
                    "Licht {}: Die Adresse muss 1 bis 2048 sein (außer 1017–1020)",
                    l.name
                ));
            }
            let times = match (l.on, l.off) {
                (None, None) => true,
                (Some(on), Some(off)) => on != off && on.max(off) < 24 * 60,
                _ => false,
            };
            if !times {
                return Err(tr!(
                    "light {}: it needs two different times, on and off",
                    "světlo {}: potřebuje dva různé časy, rozsvícení a zhasnutí",
                    "Licht {}: Es braucht zwei verschiedene Zeiten, ein und aus",
                    l.name
                ));
            }
            if !addresses.insert(l.address) {
                return Err(tr!(
                    "light {}: something else has the address {}",
                    "světlo {}: adresu {} už má něco jiného",
                    "Licht {}: Die Adresse {} gehört bereits etwas anderem",
                    l.name,
                    l.address
                ));
            }
            if l.name.trim().is_empty() || !valid_name(&l.name) {
                return Err(tr!(
                    "light {}: fill in the name (at most 60 characters)",
                    "světlo {}: vyplňte název (nejvýš 60 znaků)",
                    "Licht {}: Geben Sie den Namen ein (höchstens 60 Zeichen)",
                    l.address
                ));
            }
        }
        Ok(())
    }

    /// Returns the addresses of the locomotives.
    fn validate_locomotives(&self) -> Result<BTreeSet<u16>, String> {
        let mut addresses = BTreeSet::new();
        for l in &self.locomotives {
            if !(1..=9983).contains(&l.address) {
                return Err(tr!(
                    "the address of a locomotive must be 1 to 9983",
                    "adresa lokomotivy musí být 1 až 9983",
                    "die Adresse einer Lok muss 1 bis 9983 sein"
                ));
            }
            if !addresses.insert(l.address) {
                return Err(tr!(
                    "two locomotives have the address {}",
                    "adresu {} mají dvě lokomotivy",
                    "zwei Loks haben die Adresse {}",
                    l.address
                ));
            }
            if l.name.trim().is_empty() || !valid_name(&l.name) {
                return Err(tr!(
                    "locomotive {}: fill in the name",
                    "lokomotiva {}: vyplňte jméno",
                    "Lok {}: Geben Sie den Namen ein",
                    l.address
                ));
            }
            let names = 9..=usize::from(LAST_FUNCTION) + 1;
            if !names.contains(&l.functions.len()) || !l.functions.iter().all(|f| valid_name(f)) {
                return Err(tr!(
                    "locomotive {}: wrong names of functions",
                    "lokomotiva {}: chybné popisky funkcí",
                    "Lok {}: falsche Namen der Funktionen",
                    l.address
                ));
            }
        }
        Ok(addresses)
    }

    fn validate_trains(&self) -> Result<(), String> {
        let mut addresses = BTreeSet::new();
        for t in &self.trains {
            let Some(l) = self.locomotives.iter().find(|l| l.address == t.address) else {
                return Err(tr!(
                    "train {}: the locomotive is not in the list",
                    "vlak {}: lokomotiva není v seznamu",
                    "Zug {}: Die Lok ist nicht in der Liste",
                    t.address
                ));
            };
            t.validate()
                .map_err(|e| tr!("train {}: {e}", "vlak {}: {e}", "Zug {}: {e}", l.name))?;
            if !addresses.insert(t.address) {
                return Err(tr!(
                    "locomotive {} has two timetables",
                    "lokomotiva {} má dva jízdní řády",
                    "Lok {} hat zwei Fahrpläne",
                    l.name
                ));
            }
        }
        Ok(())
    }

    /// Every locomotive is coupled at most once, and only to one that leads.
    /// `addresses` are those of the locomotives.
    fn validate_wagons(&self, mut addresses: BTreeSet<u16>) -> Result<(), String> {
        let text = |t: &str| t.chars().count() <= 60;
        for w in &self.wagons {
            if !(1..=9983).contains(&w.address) {
                return Err(tr!(
                    "the address of a wagon must be 1 to 9983",
                    "adresa vagonu musí být 1 až 9983",
                    "die Adresse eines Wagens muss 1 bis 9983 sein"
                ));
            }
            if !addresses.insert(w.address) {
                return Err(tr!(
                    "another locomotive or wagon has the address {}",
                    "adresu {} už má jiná lokomotiva nebo vagon",
                    "eine andere Lok oder ein Wagen hat die Adresse {}",
                    w.address
                ));
            }
            if w.name.trim().is_empty() || !text(&w.name) {
                return Err(tr!(
                    "wagon {}: fill in the name",
                    "vagon {}: vyplňte jméno",
                    "Wagen {}: Geben Sie den Namen ein",
                    w.address
                ));
            }
            let names = 9..=usize::from(LAST_FUNCTION) + 1;
            if !names.contains(&w.functions.len())
                || !w.functions.iter().all(|f| text(f))
                || w.automatic.iter().any(|f| *f > LAST_FUNCTION)
            {
                return Err(tr!(
                    "wagon {}: wrong functions",
                    "vagon {}: chybné funkce",
                    "Wagen {}: falsche Funktionen",
                    w.address
                ));
            }
            let pulls = |a: u16| self.locomotives.iter().any(|l| l.address == a);
            if w.locomotive.is_some_and(|a| !pulls(a)) {
                return Err(tr!(
                    "wagon {}: its locomotive is not in the list",
                    "vagon {}: jeho lokomotiva není v seznamu",
                    "Wagen {}: Seine Lok ist nicht in der Liste",
                    w.name
                ));
            }
        }
        Ok(())
    }

    fn validate_helpers(&self) -> Result<(), String> {
        let mut seen = BTreeSet::new();
        for l in &self.locomotives {
            let name = &l.name;
            for h in &l.helpers {
                let Some(other) = self.locomotives.iter().find(|o| o.address == h.address) else {
                    return Err(tr!(
                        "locomotive {name}: the coupled one is not in the list",
                        "lokomotiva {name}: přivěšená není v seznamu",
                        "Lok {name}: Die gekuppelte ist nicht in der Liste"
                    ));
                };
                if h.address == l.address || !other.helpers.is_empty() || !seen.insert(h.address) {
                    return Err(tr!(
                        "locomotive {} can be coupled only to one other, which leads the train",
                        "lokomotiva {} může být přivěšená jen k jedné jiné, která vlak vede",
                        "Lok {} kann nur an eine andere gekuppelt sein, die den Zug führt",
                        other.name
                    ));
                }
                if !(50..=150).contains(&h.speed) {
                    return Err(tr!(
                        "locomotive {}: the speed must be 50 to 150 % of the leading one",
                        "lokomotiva {}: rychlost musí být 50 až 150 % vedoucí",
                        "Lok {}: Die Geschwindigkeit muss 50 bis 150 % der führenden sein",
                        other.name
                    ));
                }
            }
        }
        Ok(())
    }

    /// Index of the section with the given sensor.
    pub fn section_with(&self, sensor: u16) -> Option<usize> {
        self.sections.iter().position(|u| u.sensor == Some(sensor))
    }

    /// Name of a section for messages.
    pub fn section_name(&self, i: usize) -> String {
        let u = &self.sections[i];
        match (u.name.as_str(), u.sensor) {
            ("", Some(s)) => tr!("section {s}", "úsek {s}", "Abschnitt {s}"),
            ("", None) => tr!(
                "a section without a name",
                "úsek bez názvu",
                "ein Abschnitt ohne Namen"
            ),
            (n, Some(s)) => tr!("{n} (section {s})", "{n} (úsek {s})", "{n} (Abschnitt {s})"),
            (n, None) => n.into(),
        }
    }

    /// Locomotives and wagons that have another address in the new plan, or None when they are gone.
    /// All of them change at once, two may even have exchanged their addresses.
    pub fn moved_locomotives(&self, new: &Plan) -> Vec<(u16, Option<u16>)> {
        let (old_ones, new_ones) = (self.vehicles(), new.vehicles());
        let has = |p: &[(u16, &str)], a: u16| p.iter().any(|v| v.0 == a);
        let only_one = |p: &[(u16, &str)], name: &str| {
            let mut all = p.iter().filter(|v| v.1 == name);
            let first = all.next()?.0;
            all.next().is_none().then_some(first)
        };
        // a name that nobody shares tells which locomotive it is
        let mut now: Vec<Option<u16>> = old_ones
            .iter()
            .map(|v| only_one(&old_ones, v.1).and(only_one(&new_ones, v.1)))
            .collect();
        let same_length = new.locomotives.len() == self.locomotives.len()
            && new.wagons.len() == self.wagons.len();
        for (i, &(address, _)) in old_ones.iter().enumerate() {
            if now[i].is_none() {
                let stays = has(&new_ones, address).then_some(address);
                // the list keeps its order, so it is the one in the same place
                let there = same_length.then(|| new_ones[i].0);
                let there = there.filter(|&a| !has(&old_ones, a));
                let free = |a: &u16| !now.contains(&Some(*a));
                now[i] = stays.filter(free).or(there.filter(free));
            }
        }
        let before = old_ones.iter().map(|v| v.0);
        before.zip(now).filter(|(a, n)| *n != Some(*a)).collect()
    }

    /// Name of a locomotive or a wagon for messages.
    pub fn loco_name(&self, address: u16) -> String {
        let all = self.vehicles();
        let v = all.iter().find(|v| v.0 == address);
        v.map_or(
            tr!(
                "locomotive {address}",
                "lokomotiva {address}",
                "Lok {address}"
            ),
            |v| v.1.into(),
        )
    }
}

impl Train {
    pub fn validate(&self) -> Result<(), String> {
        if !(2..=40).contains(&self.stops.len()) {
            return Err(tr!(
                "a timetable must have 2 to 40 stops",
                "jízdní řád musí mít 2 až 40 zastávek",
                "ein Fahrplan muss 2 bis 40 Halte haben"
            ));
        }
        if self.stops[0].tracks.len() != 1 {
            return Err(tr!(
                "there must be exactly one home track",
                "výchozí kolej musí být právě jedna",
                "es muss genau ein Heimatgleis geben"
            ));
        }
        for (i, s) in self.stops.iter().enumerate() {
            if !(1..=20).contains(&s.tracks.len()) {
                return Err(tr!(
                    "stop {} has no track",
                    "zastávka {} nemá kolej",
                    "Halt {} hat kein Gleis",
                    i + 1
                ));
            }
            let time = |t: &StopTrack| (0.0..=300.0).contains(&t.time);
            if !s.tracks.iter().all(time) || !(0.0..=3600.0).contains(&s.wait) {
                return Err(tr!(
                    "stop {}: wrong time",
                    "zastávka {}: chybný čas",
                    "Halt {}: falsche Zeit",
                    i + 1
                ));
            }
            if s.departs.is_some_and(|m| m >= DAY) {
                return Err(tr!(
                    "stop {}: wrong time of departure",
                    "zastávka {}: chybný čas odjezdu",
                    "Halt {}: falsche Abfahrtszeit",
                    i + 1
                ));
            }
        }
        let speed = 1..=100;
        if !speed.contains(&self.station_speed) || !speed.contains(&self.line_speed) {
            return Err(tr!(
                "the speed must be 1 to 100 %",
                "rychlost musí být 1 až 100 %",
                "die Geschwindigkeit muss 1 bis 100 % sein"
            ));
        }
        if self.functions.iter().any(|&f| f > LAST_FUNCTION) || self.give_way > 120 {
            return Err(tr!(
                "wrong settings",
                "chybné nastavení",
                "falsche Einstellungen"
            ));
        }
        // otherwise the departures would differ from day to day
        if self.every < 5 || !DAY.is_multiple_of(self.every) {
            return Err(tr!(
                "departures must repeat so that they fit into a whole day",
                "odjezdy se musí opakovat tak, aby vyšly na celý den",
                "die Abfahrten müssen sich so wiederholen, dass sie in einen ganzen Tag passen"
            ));
        }
        Ok(())
    }
}

/// Without a file the plan is empty. A damaged file is an error, so that the next save
/// does not overwrite it.
pub fn load(file: &Path) -> Result<Plan, String> {
    match std::fs::read_to_string(file) {
        Ok(t) => Plan::from_json(&t).map_err(|e| format!("{}: {e}", file.display())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Plan::default()),
        Err(e) => Err(format!("{}: {e}", file.display())),
    }
}

pub fn save(file: &Path, plan: &Plan) -> io::Result<()> {
    write(file, &plan.json())
}

/// The previous version is kept next to it as .backup.json.
pub fn write(file: &Path, text: &str) -> io::Result<()> {
    if let Some(s) = file.parent() {
        std::fs::create_dir_all(s)?;
    }
    let new_file = file.with_extension("new.json");
    std::fs::write(&new_file, text)?;
    if file.exists() {
        std::fs::copy(file, file.with_extension("backup.json"))?;
    }
    std::fs::rename(new_file, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locomotives_with_other_addresses() {
        let loco = |l: &(&str, u16)| Locomotive {
            address: l.1,
            name: l.0.into(),
            ..Plan::test().locomotives[0].clone()
        };
        let plan = |all: &[(&str, u16)]| Plan {
            locomotives: all.iter().map(loco).collect(),
            ..Plan::default()
        };
        let old = plan(&[("a", 18), ("b", 5), ("", 7), ("", 8)]);
        for (new, moved) in [
            (vec![("a", 18), ("b", 5), ("", 7), ("", 8)], vec![]),
            // one takes the address that another one has just left, or they exchange them
            (
                vec![("a", 5), ("b", 90), ("", 7), ("", 8)],
                vec![(18, Some(5)), (5, Some(90))],
            ),
            (
                vec![("a", 5), ("b", 18), ("", 7), ("", 8)],
                vec![(18, Some(5)), (5, Some(18))],
            ),
            // renamed, with another address or without
            (
                vec![("c", 18), ("d", 90), ("", 7), ("", 8)],
                vec![(5, Some(90))],
            ),
            // without a name only the place in the list can tell
            (
                vec![("a", 18), ("b", 5), ("", 7), ("", 90)],
                vec![(8, Some(90))],
            ),
            // one removed and another one added
            (
                vec![("b", 5), ("", 7), ("", 8), ("c", 90)],
                vec![(18, None)],
            ),
            (
                vec![("b", 18), ("", 7), ("", 8)],
                vec![(18, None), (5, Some(18))],
            ),
        ] {
            assert_eq!(old.moved_locomotives(&plan(&new)), moved, "{new:?}");
        }
    }

    #[test]
    fn test_plan_is_valid() {
        let p = Plan::test();
        p.validate().unwrap();
        assert_eq!((p.sections.len(), p.switches.len()), (40, 21));
        assert_eq!(Plan::from_json(&p.json()), Ok(p));
        let empty = Plan::default();
        assert_eq!(Plan::from_json(&empty.json()), Ok(empty));
    }

    /// A command for one signal must not move another one.
    #[test]
    fn plans_have_signals_with_own_addresses() {
        own_addresses(Plan::test());
        own_addresses(crate::profiles::example());
    }

    fn own_addresses(p: Plan) {
        let mut owners = std::collections::BTreeMap::new();
        for (i, n) in p.signals.iter().enumerate() {
            assert_eq!(n.stop.is_some(), !n.proceed.is_empty(), "{}", n.name);
            for (address, _) in n.stop.iter().chain(n.proceed.values()) {
                let owner = *owners.entry(*address).or_insert(i);
                assert_eq!(owner, i, "{address} belongs to {}", p.signals[owner].name);
            }
        }
    }

    /// Most switches and all signals are wired the other way.
    #[test]
    fn inverted_outputs() {
        let p = Plan::test();
        let normal = [203, 209, 210, 213, 215, 218];
        for v in &p.switches {
            assert_eq!(v.inverted, !normal.contains(&v.address), "{}", v.address);
        }
        // stop is "closed" of an inverted output there, clear is "thrown"
        let n = p.signals.iter().find(|n| n.name == "Sig-1-C").unwrap();
        assert_eq!(n.stop, Some((104, false)));
        assert_eq!(n.proceed[&Aspect::Clear], (104, true));
        for n in &p.signals {
            assert!(n.stop.is_none_or(|c| !c.1), "{}", n.name);
        }
    }

    #[test]
    fn wrong_signals() {
        let attempt = |change: &dyn Fn(&mut Signal)| {
            let mut p = Plan::test();
            let n = p.signals.iter_mut().find(|n| n.name == "Sig-2-C").unwrap();
            change(n);
            Plan::from_json(&p.json()).unwrap_err()
        };
        assert!(attempt(&|n| n.stop = None).contains("fill in the address for stop"));
        let e = attempt(&|n| n.stop = n.command(Aspect::Caution));
        assert!(e.contains("stop and caution have the same command"), "{e}");
        let e = attempt(&|n| n.proceed.extend([(Aspect::Stop, (900, true))]));
        assert!(e.contains("does not allow a ride"), "{e}");
    }

    /// Tracks may join at most at the angle of a switch branch (63 degrees).
    #[test]
    fn plans_have_no_right_angles() {
        no_right_angles(Plan::test());
        no_right_angles(crate::profiles::example());
    }

    fn no_right_angles(p: Plan) {
        let lines: Vec<_> = p.sections.iter().flat_map(|u| &u.lines).collect();
        let smooth = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
            let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
            let cos = (u[0] * v[0] + u[1] * v[1]) / (u[0].hypot(u[1]) * v[0].hypot(v[1]));
            assert!(cos > 0.4, "sharp corner at {b:?}");
        };
        for c in &lines {
            c.windows(3).for_each(|t| smooth(t[0], t[1], t[2]));
        }
        // joint of two sections away from a switch
        let ends: Vec<_> = lines
            .iter()
            .flat_map(|c| [(c[0], c[1]), (c[c.len() - 1], c[c.len() - 2])])
            .collect();
        let symbols: Vec<_> = p.switches.iter().flat_map(|v| &v.symbols).collect();
        for (i, (point, a)) in ends.iter().enumerate() {
            if symbols.iter().any(|z| [z.x, z.y] == *point) {
                continue;
            }
            // four ends in one point are a crossing, not a bend
            if let [b] = ends
                .iter()
                .enumerate()
                .filter(|(j, k)| *j != i && k.0 == *point)
                .map(|(_, k)| k.1)
                .collect::<Vec<_>>()[..]
            {
                smooth(*a, *point, b);
            }
        }
    }

    #[test]
    fn invalid_plans() {
        let attempt = |f: fn(&mut Plan)| {
            let mut p = Plan::test();
            f(&mut p);
            Plan::from_json(&p.json()).unwrap_err()
        };
        attempt(|p| p.switches[0].address = p.switches[1].address);
        attempt(|p| p.switches[0].address = 1018);
        attempt(|p| p.lights[0].address = p.lights[1].address);
        attempt(|p| p.lights[0].address = p.switches[0].address);
        attempt(|p| p.lights[0].address = p.signals[0].stop.unwrap().0);
        attempt(|p| p.lights[0].address = 1018);
        attempt(|p| p.lights[0].name = "x".repeat(61));
        attempt(|p| p.lights[0].on = Some(60));
        attempt(|p| (p.lights[0].on, p.lights[0].off) = (Some(60), Some(60)));
        attempt(|p| (p.lights[0].on, p.lights[0].off) = (Some(60), Some(1440)));
        attempt(|p| p.locomotives[0].address = p.locomotives[1].address);
        attempt(|p| p.locomotives[0].name = " ".into());
        attempt(|p| p.locomotives[0].functions.clear());
        attempt(|p| p.locomotives[0].functions = vec![String::new(); 30]);
        let wagon = |p: &mut Plan, address, locomotive| {
            p.wagons.push(Wagon {
                address,
                name: "W".into(),
                functions: vec![String::new(); 9],
                locomotive,
                automatic: vec![0],
            });
        };
        let mut p = Plan::test();
        wagon(&mut p, 700, Some(11));
        assert_eq!(Plan::from_json(&p.json()).unwrap(), p);
        // it follows the locomotive to its new address, and has a new one itself
        p.readdress(11, 500);
        p.readdress(700, 701);
        assert_eq!(
            (p.wagons[0].address, p.wagons[0].locomotive),
            (701, Some(500))
        );
        for (address, locomotive) in [(11, None), (0, None), (700, Some(701))] {
            let mut p = Plan::test();
            wagon(&mut p, address, locomotive);
            Plan::from_json(&p.json()).unwrap_err();
        }
        attempt(|p| p.trains[0].functions = vec![29]);
        attempt(|p| p.sections[0].sensor = Some(0));
        attempt(|p| p.sections[0].lines[0].truncate(1));
        attempt(|p| p.labels[0].text = "x".repeat(61));
        attempt(|p| p.command_station_system = "x".into());
        attempt(|p| p.command_station_system = "nce".into());
        attempt(|p| p.command_station_name = "x".repeat(61));
        attempt(|p| p.trains[0].address = p.trains[1].address);
        attempt(|p| p.trains[0].address = 999);
        attempt(|p| p.trains[0].stops.truncate(1));
        attempt(|p| p.trains[0].stops[1].tracks.clear());
        attempt(|p| p.trains[0].stops[1].tracks[0].time = -1.0);
        attempt(|p| p.trains[0].line_speed = 0);
        assert!(Plan::from_json("{}").is_err());
    }

    #[test]
    fn save_and_backup() {
        let d = std::env::temp_dir().join(format!("tt-plan-{}", std::process::id()));
        let f = d.join("k.json");
        assert_eq!(load(&f), Ok(Plan::default()));
        let mut p = Plan {
            name: "First".into(),
            ..Plan::test()
        };
        save(&f, &p).unwrap();
        p.name = "Second".into();
        save(&f, &p).unwrap();
        assert_eq!(load(&f).unwrap().name, "Second");
        assert_eq!(load(&d.join("k.backup.json")).unwrap().name, "First");
        std::fs::write(&f, "broken").unwrap();
        assert!(load(&f).is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn delays_of_sensors() {
        let mut plan = Plan::test();
        let text = serde_json::to_string(&plan).unwrap();
        assert!(!text.contains("_delay"), "only where they are set");
        for (free, good) in [
            (60.0, true),
            (60.1, false),
            (-1.0, false),
            (f64::NAN, false),
        ] {
            plan.sections[0].free_delay = free;
            assert_eq!(plan.validate().is_ok(), good, "{free}");
        }
    }

    #[test]
    fn panels() {
        let panel = |name: &str, width| Panel {
            name: name.into(),
            x: -10.0,
            y: 0.0,
            width,
            height: 100.0,
        };
        let mut plan = Plan::test();
        for (panels, good) in [
            (vec![panel("A", 200.0), panel("B", 1.0)], true),
            (vec![panel("A", 200.0), panel("A", 1.0)], false),
            (vec![panel(" ", 200.0)], false),
            (vec![panel("A", 0.0)], false),
            (vec![panel("A", f64::NAN)], false),
        ] {
            plan.panels = panels;
            assert_eq!(plan.validate().is_ok(), good, "{:?}", plan.panels);
            assert!(plan.same_tracks(&Plan::test()));
        }
    }
}
