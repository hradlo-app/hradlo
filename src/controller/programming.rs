//! Programming of decoders: reads and writes CVs on the programming track and
//! writes them on the main track.
//!
//! On the programming track the address of the decoder is checked first, so that
//! another locomotive forgotten there is not overwritten. Every CV is read before
//! it is written (the old value is kept) and once more afterwards. Index registers
//! of decoders with pages of CVs are written before each access to such a CV.
//!
//! Modules for switches and signals (accessory decoders) are programmed the same way,
//! but only on the programming track. Their address is in CV1 and CV9.

use crate::lang::pick;
use crate::tr;
use std::collections::VecDeque;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Deserialize;

use super::{json_list, text_json, Controller};
use crate::cv::Cv;
use crate::decoders::{Backup, Change, Cvs, Decoders, Model, Owner};
use crate::encode;
use crate::loconet::UNSUPPORTED;
use crate::vehicle_address;

/// The command station must accept a task within this time...
const ACCEPT: Duration = Duration::from_secs(8);
/// ...and finish it within this one. Reading takes up to several seconds.
const FINISH: Duration = Duration::from_secs(30);
/// On the main track no result has to come at all.
const FINISH_MAIN: Duration = Duration::from_secs(2);
const RETRY: Duration = Duration::from_secs(1);
const ATTEMPTS: u8 = 3;
/// A decoder may lose its page of CVs, it is written again after this time.
const INDEX_HOLDS: Duration = Duration::from_secs(1);
/// One page of the panel may show hundreds of them.
const MAX_CVS: usize = 2000;
const MAX_STORED: usize = 20_000;
/// Bit of the status: nobody has answered on the programming track.
const NO_DECODER: u8 = 1;
/// Manufacturer; writing 8 there restores the factory settings.
const MAKER: u16 = 8;
/// Writing these on the main track could make the locomotive unreachable.
const NOT_ON_MAIN: [u16; 6] = [1, 7, MAKER, 17, 18, 29];
/// Outputs of accessory decoders have addresses of 11 bits.
const LAST_MODULE: u16 = 2044;
const MAX_MODULES: usize = 500;

/// Request from the panel.
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase")]
enum Order {
    /// Which decoder is on the programming track?
    Identify,
    Read {
        address: Owner,
        cvs: Vec<Cv>,
    },
    Write {
        address: Owner,
        #[serde(default)]
        main: bool,
        values: Vec<Value>,
        #[serde(default)]
        confirmed: bool,
        /// The decoder can not be read: write without any check.
        #[serde(default)]
        unchecked: bool,
    },
    Address {
        address: Owner,
        new: u16,
        #[serde(default)]
        confirmed: bool,
        /// Any decoder may be on the track, such as a new one.
        #[serde(default)]
        any: bool,
    },
    /// Return to the factory settings, the way the maker has chosen.
    Reset {
        address: Owner,
        cv: Cv,
        value: u8,
        #[serde(default)]
        confirmed: bool,
    },
    Cancel,
    /// Stores the known values, or the given ones (import).
    Backup {
        address: Owner,
        name: String,
        values: Option<Vec<(Cv, u8)>>,
    },
    /// Which definition of the catalogue describes the decoder.
    Model {
        address: Owner,
        model: Option<Model>,
    },
    Forget {
        address: Owner,
        name: String,
    },
    /// Adds a module to the list, or changes its name.
    Module {
        address: u16,
        name: String,
    },
    /// Takes a module off the list with everything known about it.
    Remove {
        address: u16,
    },
}

/// Only the bits in `mask` are changed.
#[derive(Deserialize, Clone, Copy)]
struct Value {
    cv: Cv,
    value: u8,
    #[serde(default = "all_bits")]
    mask: u8,
}

fn all_bits() -> u8 {
    0xFF
}

#[derive(Clone, Copy)]
enum Step {
    Read(Cv, Then),
    Write {
        cv: Cv,
        value: u8,
        old: Option<u8>,
        verify: bool,
    },
}

impl Step {
    fn cv(self) -> Cv {
        match self {
            Step::Read(cv, _) | Step::Write { cv, .. } => cv,
        }
    }
}

/// What to do with a value that has been read.
#[derive(Clone, Copy, PartialEq)]
enum Then {
    /// It is a part of the address.
    Identity,
    Note,
    Change {
        value: u8,
        mask: u8,
    },
    Verify {
        value: u8,
        old: Option<u8>,
    },
}

struct Active {
    step: Step,
    /// Index registers to be written before the step itself.
    index: VecDeque<(u16, u8)>,
    attempt: u8,
    retry_at: Option<Instant>,
    /// When the request left for the command station.
    sent: Option<Instant>,
    accepted: bool,
}

impl Active {
    /// What the command station does now: number of the CV and the value to write.
    fn request(&self) -> (u16, Option<u8>) {
        match (self.index.front(), self.step) {
            (Some(&(register, value)), _) => (register, Some(value)),
            (_, Step::Read(cv, _)) => (cv.number, None),
            (_, Step::Write { cv, value, .. }) => (cv.number, Some(value)),
        }
    }

    fn try_again(&mut self, at: Instant) {
        self.sent = None;
        self.accepted = false;
        self.retry_at = Some(at);
    }
}

struct Task {
    kind: &'static str,
    owner: Option<Owner>,
    main: bool,
    /// What must be on the programming track...
    expected: Option<Owner>,
    /// ...and it is there.
    identified: bool,
    /// The decoder has no CV29, or nobody asks for it: only modules may do without it.
    no_cv29: bool,
    new_address: Option<u16>,
    steps: VecDeque<Step>,
    active: Option<Active>,
    /// The page the decoder is on, and since when.
    page: Option<(VecDeque<(u16, u8)>, Instant)>,
    done: usize,
    total: usize,
    /// Everything read during this task.
    seen: Cvs,
    missing: Vec<Cv>,
    failed: Vec<String>,
    written: Vec<Change>,
    /// Nobody has answered, or not even with the address.
    silent: bool,
    /// Some = finished.
    result: Option<Result<(), String>>,
}

#[derive(Default)]
pub(super) struct Programming {
    task: Option<Task>,
    last_id: u32,
    pub decoders: Decoders,
    /// Grows with every change of the stored values.
    pub stored: u32,
    renamed: Option<(u16, u16)>,
    /// A cancelled request may still be running in the command station until this time.
    draining: Option<Instant>,
}

/// Whose decoder has these CVs; Err = the CV that has to be read next to know that.
fn owner_of(cvs: &Cvs, no_cv29: bool) -> Result<Owner, u16> {
    let cv = |n: u16| cvs.get(&n.into()).map(|&v| u16::from(v)).ok_or(n);
    let flags = if no_cv29 { 0x80 } else { cv(29)? };
    if flags & 0xA0 == 0x20 {
        return Ok(Owner::Locomotive((cv(17)? & 0x3F) << 8 | cv(18)?));
    }
    let low = cv(1)?;
    // a locomotive can not have such a short address
    if flags & 0x80 == 0 && low < 128 {
        return Ok(Owner::Locomotive(low));
    }
    Ok(Owner::Module((cv(9)? & 7) << 8 | low))
}

/// Where makers keep the number of the product, the same as in JMRI (IdentifyDecoder).
/// Modules have it at the usual place, also those with a number of maker unknown to us.
fn product_cvs(maker: u8, version: u8, module: bool) -> Vec<Cv> {
    let on_page = |index: &str, cvs: &[u16]| -> Vec<Cv> {
        let cvs = cvs.iter().map(|cv| format!("{index}{cv}").parse());
        cvs.map(|cv| cv.expect("valid number")).collect()
    };
    match (maker, version) {
        (13, _) => on_page("", &[47, 48, 49, 50]),
        (48, 254) => on_page("", &[200, 201]),
        (48, _) => on_page("", &[159, 158]),
        (78, _) => on_page("", &[510, 509, 508]),
        (97, _) => on_page("", &[261]),
        (98, _) => on_page("", &[112, 113]),
        (113, _) => [
            on_page("49=254,50=4,", &[56]),
            on_page("49=254,50=5,", &[56]),
        ]
        .concat(),
        (115, _) => on_page("", &[128]),
        (141, 70..=72) => on_page("", &[253, 255, 256]),
        (145, _) => on_page("", &[250]),
        (151, 255) => on_page("31=0,32=255,", &[261, 262, 263, 264]),
        (153, _) => on_page("", &[249, 248, 111, 110]),
        (162, _) => on_page("31=0,32=255,", &[315, 316, 317]),
        _ if module => on_page("", &[47, 48, 49, 50]),
        _ => vec![],
    }
}

fn product_of(cvs: &Cvs, module: bool) -> Option<u32> {
    let cv = |n: u16| cvs.get(&n.into()).copied();
    let (maker, version) = (cv(MAKER)?, cv(7)?);
    let read = product_cvs(maker, version, module);
    let read: Vec<u32> = read
        .iter()
        .map_while(|cv| cvs.get(cv).map(|&v| v.into()))
        .collect();
    let joined = |base: u32| read.iter().fold(0u32, |sum, v| sum.wrapping_mul(base) + v);
    match (maker, &read[..]) {
        (_, []) => None,
        (151, [a, b, c, d]) => Some(d << 24 | c << 16 | b << 8 | a),
        (141, [highest, high, low]) => Some(highest << 11 | (high & 7) << 8 | low),
        (48, [143, high]) if version != 254 => Some(high << 8 | 143),
        (48, [id, ..]) if version != 254 => Some(*id),
        (153, [id]) => Some(*id),
        (153, [id, ..]) if *id < 129 => Some(*id),
        (153, [id, low, rest @ ..]) => {
            let short = id + (low << 8);
            let long = match rest {
                [high, highest] => short + (high << 16) + (highest << 24),
                _ => short,
            };
            Some(match (id, version) {
                (180, 5) => short,
                (129..=135, _) if *low == 5 => long,
                (_, 5..) => long,
                (129..=135 | 170..=172 | 180, 4) => short,
                _ => *id,
            })
        }
        (162, [_, _, _]) => Some(joined(100)),
        (97 | 115 | 145, [id]) => Some(*id),
        (13, [_, _, _, _]) | (78, [_, _, _]) | (48 | 98 | 113, [_, _]) => Some(joined(256)),
        (_, [_, _, _, _]) if module => Some(joined(256)),
        _ => None,
    }
}

fn milliseconds() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| d.as_millis() as u64)
}

impl Controller {
    /// Handles a request of the panel (JSON).
    pub fn program(&mut self, now: Instant, json: &str) -> Result<(), String> {
        self.may_control()?;
        let order: Order = serde_json::from_str(json).map_err(|e| {
            tr!(
                "the request is not understood: {e}",
                "nerozumím požadavku: {e}",
                "die Anfrage wurde nicht verstanden: {e}"
            )
        })?;
        // stored values can be handled without a command station
        match order {
            Order::Cancel => {
                self.cancel_programming(
                    now,
                    pick(
                        "stopped by the button",
                        "zastaveno tlačítkem",
                        "mit der Taste angehalten",
                    ),
                );
                return Ok(());
            }
            Order::Backup {
                address,
                name,
                values,
            } => return self.back_up_decoder(address, name, values),
            Order::Model { address, model } => {
                self.listed(address)?;
                self.prog.decoders.entry(address).model = model;
                self.prog.stored += 1;
                return Ok(());
            }
            Order::Forget { address, name } => {
                if let Some(d) = self.prog.decoders.get_mut(address) {
                    d.backups.retain(|b| b.name != name);
                    self.prog.stored += 1;
                }
                return Ok(());
            }
            Order::Module { address, name } => return self.name_module(address, name),
            Order::Remove { address } => return self.remove_module(address),
            _ => {}
        }
        if !self.state.connected {
            return Err(tr!(
                "there is no connection to the command station",
                "není spojení s centrálou",
                "keine Verbindung zur Zentrale"
            ));
        }
        if self.programming() {
            return Err(tr!(
                "the previous programming is still running",
                "předchozí programování ještě běží",
                "die vorige Programmierung läuft noch"
            ));
        }
        if self.prog.draining.is_some_and(|t| t > now) {
            return Err(tr!(
                "the command station is still finishing a cancelled task, try again in a while",
                "centrála ještě dokončuje zrušenou úlohu, zkuste to za chvíli", "die Zentrale beendet noch eine abgebrochene Aufgabe, versuchen Sie es etwas später erneut"
            ));
        }
        self.panel = now;
        let task = self.new_task(order)?;
        if !task.main {
            self.trains_stand()?;
        }
        self.prog.last_id += 1;
        self.prog.task = Some(task);
        Ok(())
    }

    fn new_task(&self, order: Order) -> Result<Task, String> {
        let mut t = Task {
            kind: "identify",
            owner: None,
            main: false,
            expected: None,
            identified: false,
            no_cv29: false,
            new_address: None,
            steps: VecDeque::new(),
            active: None,
            page: None,
            done: 0,
            total: 0,
            seen: Cvs::new(),
            missing: vec![],
            failed: vec![],
            written: vec![],
            silent: false,
            result: None,
        };
        let listed = |o: Owner| self.listed(o).map(Some);
        // a module has CV1 for sure; what it is without comes later (`owner_of`)
        let check = |o: Owner| {
            let first: u16 = if o.is_module() { 1 } else { 29 };
            Step::Read(first.into(), Then::Identity)
        };
        // the number itself has been checked when the order was read
        let valid = |cv: Cv| match cv.index().find(|(r, _)| NOT_ON_MAIN.contains(r)) {
            None => Ok(cv),
            Some((r, _)) => Err(tr!(
                "CV{r} does not select a page",
                "CV{r} nevybírá stránku",
                "CV{r} wählt keine Seite aus"
            )),
        };
        let one_of = |cv: Cv, list: &[u16]| cv.plain().is_some_and(|n| list.contains(&n));
        let confirm = |confirmed: bool, main: bool| match (confirmed, main) {
            (true, _) => Ok(()),
            (_, true) => Err(pick(
                "CONFIRM: writing on the main track changes the locomotive without a check",
                "CONFIRM: zápis na trati změní lokomotivu bez kontroly",
                "CONFIRM: Das Schreiben auf dem Hauptgleis ändert die Lok ohne Kontrolle",
            )),
            _ => Err(pick(
                "CONFIRM: only this decoder may be on the programming track",
                "CONFIRM: na programovací koleji smí být jen tenhle dekodér",
                "CONFIRM: Auf dem Programmiergleis darf nur dieser Decoder sein",
            )),
        };
        match order {
            Order::Identify => {
                let cvs = [MAKER, 7].map(|cv| Step::Read(cv.into(), Then::Note));
                t.steps.extend(cvs);
                t.steps.push_back(Step::Read(29.into(), Then::Identity));
                t.total = t.steps.len();
            }
            Order::Read { address, cvs } => {
                (t.kind, t.owner, t.expected) = ("read", listed(address)?, Some(address));
                for cv in cvs {
                    t.steps.push_back(Step::Read(valid(cv)?, Then::Note));
                }
                t.total = t.steps.len();
                t.steps.push_front(check(address));
            }
            Order::Reset {
                address,
                cv,
                value,
                confirmed,
            } => {
                (t.kind, t.owner, t.expected) = ("reset", listed(address)?, Some(address));
                confirm(confirmed, false)?;
                if one_of(cv, &[1, 7, 17, 18]) {
                    return Err(tr!(
                        "CV{cv} does not restore the factory settings",
                        "CV{cv} nevrací tovární nastavení",
                        "CV{cv} stellt die Werkseinstellungen nicht wieder her"
                    ));
                }
                t.steps.push_back(check(address));
                t.steps.push_back(Step::Write {
                    cv: valid(cv)?,
                    value,
                    old: None,
                    verify: false,
                });
                t.total = 1;
            }
            Order::Write {
                address,
                main,
                values,
                confirmed,
                unchecked,
            } => {
                (t.kind, t.owner, t.main) = ("write", listed(address)?, main);
                if main && address.is_module() {
                    return Err(tr!(
                        "a module can be programmed only on the programming track",
                        "modul jde programovat jen na programovací koleji",
                        "ein Modul lässt sich nur auf dem Programmiergleis programmieren"
                    ));
                }
                for Value { cv, value, mask } in values {
                    if one_of(valid(cv)?, &[7]) || one_of(cv, &[MAKER]) && value != 8 {
                        return Err(tr!(
                            "CV{cv} can only be read",
                            "CV{cv} jde jen číst",
                            "CV{cv} kann nur gelesen werden"
                        ));
                    }
                    if main && (one_of(cv, &NOT_ON_MAIN) || mask != 0xFF) {
                        return Err(tr!(
                            "change CV{cv} only on the programming track",
                            "CV{cv} měňte jen na programovací koleji",
                            "ändern Sie CV{cv} nur auf dem Programmiergleis"
                        ));
                    }
                    if unchecked && mask != 0xFF {
                        return Err(tr!(
                            "CV{cv} can not be written without reading it first",
                            "CV{cv} nejde zapsat bez přečtení",
                            "CV{cv} kann nicht geschrieben werden, ohne vorher gelesen zu werden"
                        ));
                    }
                    let old = self.known_cv(address, cv);
                    let blind = Step::Write {
                        cv,
                        value,
                        old,
                        verify: false,
                    };
                    t.steps
                        .push_back(match main || unchecked || one_of(cv, &[MAKER]) {
                            true => blind,
                            false => Step::Read(cv, Then::Change { value, mask }),
                        });
                }
                confirm(confirmed, main)?;
                t.total = t.steps.len();
                if !main && !unchecked {
                    t.expected = Some(address);
                    t.steps.push_front(check(address));
                }
            }
            Order::Address {
                address,
                new,
                confirmed,
                any,
            } => {
                (t.kind, t.owner, t.new_address) = ("address", listed(address)?, Some(new));
                let module = address.is_module();
                let last = if module { LAST_MODULE } else { 9983 };
                if !(1..=last).contains(&new) {
                    return Err(tr!(
                        "the address must be 1 to {last}",
                        "adresa musí být 1 až {last}",
                        "die Adresse muss 1 bis {last} sein"
                    ));
                }
                let taken = address.at(new);
                if taken != address && listed(taken).is_ok() {
                    let name = self.decoder_name(taken);
                    return Err(tr!(
                        "{name} already has the address {new}",
                        "adresu {new} už má {name}",
                        "{name} hat bereits die Adresse {new}"
                    ));
                }
                if !module && self.throttles.contains_key(&address.address()) {
                    return Err(tr!(
                        "stop controlling the locomotive first (Release)",
                        "lokomotivu nejdřív přestaňte řídit (Pustit)",
                        "beenden Sie zuerst die Steuerung der Lok (Abgeben)"
                    ));
                }
                confirm(confirmed, false)?;
                let [high, low] = new.to_be_bytes();
                let set =
                    |cv: u16, value, mask| Step::Read(cv.into(), Then::Change { value, mask });
                // the choice of the kind of address comes last
                t.steps.extend(match new {
                    _ if module => vec![set(9, high, 7), set(1, low, 0xFF)],
                    0..=127 => vec![set(1, low, 0xFF), set(29, 0, 0x20)],
                    _ => vec![
                        set(17, 0xC0 | high, 0xFF),
                        set(18, low, 0xFF),
                        set(29, 0x20, 0x20),
                    ],
                });
                t.total = t.steps.len();
                if any {
                    t.no_cv29 = module;
                } else {
                    t.expected = Some(address);
                    t.steps.push_front(check(address));
                }
            }
            Order::Cancel
            | Order::Backup { .. }
            | Order::Forget { .. }
            | Order::Model { .. }
            | Order::Module { .. }
            | Order::Remove { .. } => unreachable!("handled by `program`"),
        }
        match t.total {
            0 => Err(tr!(
                "there is nothing to program",
                "není co programovat",
                "es gibt nichts zu programmieren"
            )),
            n if n > MAX_CVS => Err(tr!(
                "at most {MAX_CVS} CVs at once",
                "najednou nejvýš {MAX_CVS} CV",
                "höchstens {MAX_CVS} CVs auf einmal"
            )),
            _ => Ok(t),
        }
    }

    /// The command station may cut the power of the layout during programming.
    fn trains_stand(&self) -> Result<(), String> {
        if self.automation_runs() {
            return Err(tr!(
                "pause the automatic operation first",
                "nejdřív pozastavte automatický provoz",
                "halten Sie zuerst den Automatikbetrieb an"
            ));
        }
        if self.throttles.values().any(|t| t.speed > 0) {
            return Err(tr!(
                "stop the trains first, the command station may turn off the tracks while \
                 programming",
                "nejdřív zastavte vlaky, centrála může při programování vypnout koleje", "halten Sie zuerst die Züge an, die Zentrale kann beim Programmieren die Gleise abschalten"
            ));
        }
        Ok(())
    }

    pub(super) fn programming(&self) -> bool {
        self.prog.task.as_ref().is_some_and(|t| t.result.is_none())
    }

    /// The command station works on a task, maybe on a cancelled one.
    pub(super) fn programmer_busy(&self, now: Instant) -> bool {
        self.programming() || self.prog.draining.is_some_and(|t| t > now)
    }

    /// Trains must not start while the programming track is used.
    pub(super) fn programming_on_track(&self) -> bool {
        self.programming() && self.prog.task.as_ref().is_some_and(|t| !t.main)
    }

    fn known_cv(&self, owner: Owner, cv: Cv) -> Option<u8> {
        self.prog.decoders.get(owner)?.cvs.get(&cv).copied()
    }

    /// Locomotives are listed in the plan, modules here.
    fn listed(&self, owner: Owner) -> Result<Owner, String> {
        if matches!(owner, Owner::Locomotive(a) if !vehicle_address::is_dcc(a)) {
            return Err(tr!(
                "only DCC decoders can be programmed, set this one in the command station",
                "programovat jde jen dekodéry DCC, tenhle nastavte v centrále",
                "nur DCC-Decoder lassen sich programmieren, stellen Sie diesen in der Zentrale ein"
            ));
        }
        let (known, what) = match owner {
            Owner::Locomotive(a) => {
                let mut all = self.plan.locomotives.iter();
                (
                    all.any(|l| l.address == a) || self.plan.wagon(a).is_some(),
                    pick("locomotive", "lokomotiva", "Lok"),
                )
            }
            Owner::Module(_) => (
                self.prog.decoders.get(owner).is_some(),
                pick("module", "modul", "Modul"),
            ),
        };
        match known {
            true => Ok(owner),
            false => Err(tr!(
                "{what} {} is not in the list",
                "{what} {} není v seznamu",
                "{what} {} ist nicht in der Liste",
                owner.address()
            )),
        }
    }

    /// For messages.
    fn decoder_name(&self, owner: Owner) -> String {
        match owner {
            Owner::Locomotive(a) => self.plan.loco_name(a),
            Owner::Module(a) => {
                let known = self.prog.decoders.get(owner).map(|d| d.name.clone());
                known.filter(|n| !n.is_empty()).unwrap_or(tr!(
                    "module {a}",
                    "modul {a}",
                    "Modul {a}"
                ))
            }
        }
    }

    fn name_module(&mut self, address: u16, name: String) -> Result<(), String> {
        let name = name.trim();
        if !(1..=LAST_MODULE).contains(&address) {
            return Err(tr!(
                "the address of a module must be 1 to {LAST_MODULE}",
                "adresa modulu musí být 1 až {LAST_MODULE}",
                "die Adresse eines Moduls muss 1 bis {LAST_MODULE} sein"
            ));
        }
        if name.is_empty() || name.chars().count() > 60 {
            return Err(tr!(
                "fill in the name of the module (at most 60 characters)",
                "vyplňte název modulu (nejvýš 60 znaků)",
                "geben Sie den Namen des Moduls ein (höchstens 60 Zeichen)"
            ));
        }
        let modules = &mut self.prog.decoders.modules;
        if !modules.contains_key(&address) && modules.len() >= MAX_MODULES {
            return Err(tr!(
                "at most {MAX_MODULES} modules",
                "nejvýš {MAX_MODULES} modulů",
                "höchstens {MAX_MODULES} Module"
            ));
        }
        modules.entry(address).or_default().name = name.into();
        self.prog.stored += 1;
        Ok(())
    }

    fn remove_module(&mut self, address: u16) -> Result<(), String> {
        let owner = self.listed(Owner::Module(address))?;
        let task = self.prog.task.as_ref();
        if self.programming() && task.is_some_and(|t| t.owner == Some(owner)) {
            return Err(tr!(
                "this module is just being programmed",
                "tenhle modul se právě programuje",
                "dieses Modul wird gerade programmiert"
            ));
        }
        self.prog.decoders.modules.remove(&address);
        self.prog.stored += 1;
        Ok(())
    }

    fn back_up_decoder(
        &mut self,
        owner: Owner,
        name: String,
        values: Option<Vec<(Cv, u8)>>,
    ) -> Result<(), String> {
        self.listed(owner)?;
        if name.trim().is_empty() || name.chars().count() > 60 {
            return Err(tr!(
                "fill in the name of the backup (at most 60 characters)",
                "vyplňte název zálohy (nejvýš 60 znaků)",
                "geben Sie den Namen der Sicherung ein (höchstens 60 Zeichen)"
            ));
        }
        let decoder = self.prog.decoders.entry(owner);
        let cvs = values.map_or_else(|| decoder.cvs.clone(), Cvs::from_iter);
        if cvs.is_empty() || cvs.len() > MAX_STORED {
            return Err(tr!(
                "there is nothing to back up, read the decoder first",
                "není co zálohovat, nejdřív dekodér přečtěte",
                "es gibt nichts zu sichern, lesen Sie zuerst den Decoder aus"
            ));
        }
        decoder.back_up(Backup {
            time: milliseconds(),
            name,
            cvs,
        })?;
        self.prog.stored += 1;
        Ok(())
    }

    // ------------------------------------------------------------ course of a task

    /// Called on every tick: sends the next request, watches the time limits.
    pub(super) fn program_step(&mut self, now: Instant) {
        let Some(t) = self.prog.task.as_mut().filter(|t| t.result.is_none()) else {
            return;
        };
        let main = t.main;
        if t.active.is_none() {
            // what the check of the address has already read
            while let Some(&Step::Read(cv, Then::Note)) = t.steps.front() {
                if !t.seen.contains_key(&cv) {
                    break;
                }
                t.steps.pop_front();
                t.done += 1;
            }
            let Some(step) = t.steps.pop_front() else {
                return self.finish_programming(Ok(()));
            };
            let index: VecDeque<_> = step.cv().index().collect();
            let there = t.page.take().filter(|(page, since)| {
                *page == index && now.saturating_duration_since(*since) < INDEX_HOLDS
            });
            t.active = Some(Active {
                step,
                index: if there.is_some() {
                    VecDeque::new()
                } else {
                    index
                },
                attempt: 1,
                retry_at: Some(now),
                sent: None,
                accepted: false,
            });
        }
        let Some(a) = t.active.as_mut() else { return };
        if a.retry_at.is_some_and(|r| r <= now) {
            a.retry_at = None;
            let address = t.owner.filter(|_| main).map(Owner::address);
            let request = match a.request() {
                (cv, None) => encode::program(None, cv, None),
                (cv, value) => encode::program(address, cv, value),
            };
            return self.enqueue(now, request);
        }
        let Some(sent) = a.sent else { return };
        let waiting = now.saturating_duration_since(sent);
        if a.accepted && main && waiting > FINISH_MAIN {
            self.program_done(now, 0, None);
        } else if a.accepted && waiting > FINISH {
            self.finish_programming(Err(tr!(
                "the command station did not return a result",
                "centrála nevrátila výsledek",
                "die Zentrale hat kein Ergebnis zurückgegeben"
            )));
        } else if !a.accepted && waiting > ACCEPT {
            self.finish_programming(Err(tr!(
                "the command station does not answer to programming",
                "centrála na programování neodpovídá",
                "die Zentrale antwortet beim Programmieren nicht"
            )));
        }
    }

    /// A message has just been sent.
    pub(super) fn program_sent(&mut self, now: Instant, data: &[u8]) {
        if data[0] != 0xEF {
            return;
        }
        if let Some(a) = self.prog.task.as_mut().and_then(|t| t.active.as_mut()) {
            a.sent = Some(now);
            a.accepted = false;
        }
    }

    /// Answer of the command station to the request (OPC_LONG_ACK).
    pub(super) fn program_answer(&mut self, now: Instant, status: u8) {
        let Some(t) = self.prog.task.as_mut() else {
            return;
        };
        let main = t.main;
        let Some(a) = t.active.as_mut().filter(|a| a.sent.is_some()) else {
            return;
        };
        match (status, a.request()) {
            // busy, for example with a request of another program
            (0, _) if a.attempt < 5 => {
                a.attempt += 1;
                a.try_again(now + RETRY);
            }
            (0, _) => self.finish_programming(Err(tr!(
                "the programmer of the command station is busy",
                "programování centrály je obsazené",
                "der Programmer der Zentrale ist belegt"
            ))),
            (UNSUPPORTED, _) => {
                let e = pick(
                    "this command station can not program",
                    "tahle centrála programovat neumí",
                    "diese Zentrale kann nicht programmieren",
                );
                self.finish_programming(Err(e.into()));
            }
            (0x40, (_, None)) => {
                self.finish_programming(Err(tr!(
                    "the command station can not read the decoder",
                    "centrála neumí dekodér přečíst",
                    "die Zentrale kann den Decoder nicht auslesen"
                )));
            }
            // accepted, but no result will come
            (0x40, _) => self.program_done(now, 0, None),
            // JMRI ignores this one as well, the result may still come
            (0x7F, _) => {}
            (1 | 0x23 | 0x2B | 0x6B, _) => a.accepted = true,
            _ if main => a.accepted = true,
            _ => {
                let e = tr!(
                    "the command station refused programming (status {status:02X})",
                    "centrála programování odmítla (stav {status:02X})",
                    "die Zentrale hat das Programmieren abgelehnt (Status {status:02X})"
                );
                self.finish_programming(Err(e));
            }
        }
    }

    /// Result of the request (slot 124).
    pub(super) fn program_result(&mut self, now: Instant, cv: u16, value: u8, status: u8) {
        self.prog.draining = None;
        let Some(a) = self.prog.task.as_ref().and_then(|t| t.active.as_ref()) else {
            return;
        };
        if a.sent.is_some() && a.request().0 == cv {
            self.program_done(now, status, Some(value));
        }
    }

    fn program_done(&mut self, now: Instant, status: u8, read: Option<u8>) {
        let Some(t) = self.prog.task.as_mut() else {
            return;
        };
        let Some(mut a) = t.active.take() else { return };
        // several attempts, contact on the rails may be bad
        if status != 0 && !t.main && a.attempt < ATTEMPTS {
            a.attempt += 1;
            a.index = a.step.cv().index().collect();
            a.try_again(now);
            t.active = Some(a);
            return;
        }
        if status == 0 || t.main {
            // the page is chosen, now the CV itself
            if let Some((register, value)) = a.index.pop_front() {
                t.seen.insert(register.into(), value);
                a.try_again(now);
                t.active = Some(a);
                return;
            }
            let page: VecDeque<_> = a.step.cv().index().collect();
            t.page = (!page.is_empty()).then_some((page, now));
        }
        let identity = matches!(a.step, Step::Read(_, Then::Identity));
        // some command stations say this also about a CV that the decoder does not have
        let no_cv29 = identity && a.step.cv().plain() == Some(29) && !t.seen.is_empty();
        if status & NO_DECODER != 0 && !t.main && !no_cv29 {
            t.silent = true;
            let e = pick(
                "no decoder answered on the programming track, the wheels or the track may be dirty",
                "na programovací koleji se žádný dekodér neozval, může jít o špinavá kola nebo kolej", "auf dem Programmiergleis hat kein Decoder geantwortet, die Räder oder das Gleis können verschmutzt sein",
            );
            return self.finish_programming(Err(e.into()));
        }
        match a.step {
            Step::Read(cv, then) if status != 0 => match then {
                Then::Note => {
                    t.missing.push(cv);
                    t.done += 1;
                }
                Then::Identity if no_cv29 && !matches!(t.expected, Some(Owner::Locomotive(_))) => {
                    t.no_cv29 = true;
                    self.identify(cv);
                }
                Then::Identity => {
                    t.silent = true;
                    let e = tr!(
                        "the address of the decoder could not be read (CV{cv})",
                        "adresu dekodéru se nepodařilo přečíst (CV{cv})",
                        "die Adresse des Decoders konnte nicht gelesen werden (CV{cv})"
                    );
                    self.finish_programming(Err(e));
                }
                _ => self.cv_failed(tr!(
                    "the decoder did not return CV{cv}",
                    "CV{cv} dekodér nevrátil",
                    "der Decoder hat CV{cv} nicht zurückgegeben"
                )),
            },
            Step::Read(cv, then) => {
                let value = read.unwrap_or(0);
                t.seen.insert(cv, value);
                self.program_read(cv, value, then);
            }
            Step::Write { cv, .. } if status != 0 && !t.main => {
                self.cv_failed(tr!(
                    "the decoder did not accept CV{cv}",
                    "CV{cv} dekodér nepřijal",
                    "der Decoder hat CV{cv} nicht angenommen"
                ));
            }
            Step::Write {
                cv,
                value,
                old,
                verify: true,
            } => {
                let then = Then::Verify { value, old };
                t.steps.push_front(Step::Read(cv, then));
            }
            Step::Write { cv, value, old, .. } => self.cv_written(cv, value, old, false),
        }
    }

    fn program_read(&mut self, cv: Cv, read: u8, then: Then) {
        let Some(t) = self.prog.task.as_mut() else {
            return;
        };
        match then {
            Then::Note => t.done += 1,
            Then::Identity => self.identify(cv),
            Then::Change { value, mask } => {
                let new = read & !mask | value & mask;
                if new == read {
                    t.done += 1;
                } else {
                    t.steps.push_front(Step::Write {
                        cv,
                        value: new,
                        old: Some(read),
                        verify: true,
                    });
                }
            }
            Then::Verify { value, old } if value == read => self.cv_written(cv, value, old, true),
            Then::Verify { value, .. } => {
                self.cv_failed(tr!(
                    "CV{cv} is {read} instead of {value}",
                    "CV{cv} má {read} místo {value}",
                    "CV{cv} ist {read} statt {value}"
                ));
            }
        }
    }

    /// One of the CVs that tell whose decoder it is has been read, or it does not exist.
    fn identify(&mut self, cv: Cv) {
        let Some(t) = self.prog.task.as_mut() else {
            return;
        };
        let asked = t.expected.is_none();
        if asked && cv.plain() == Some(29) {
            t.done += 1;
        }
        let found = match owner_of(&t.seen, t.no_cv29) {
            Ok(found) => found,
            Err(next) => {
                t.steps.push_front(Step::Read(next.into(), Then::Identity));
                return;
            }
        };
        if asked {
            let cv = |n: u16| t.seen.get(&n.into()).copied();
            if let (Some(maker), Some(version)) = (cv(MAKER), cv(7)) {
                let product = product_cvs(maker, version, found.is_module());
                t.total += product.len();
                let read = product.into_iter().map(|cv| Step::Read(cv, Then::Note));
                t.steps.extend(read);
            }
        }
        let Some(expected) = t.expected else { return };
        t.identified = found == expected;
        if !t.identified {
            let whose = |o: Owner| {
                let kind = match (found.is_module() == expected.is_module(), o) {
                    (true, _) => "",
                    (_, Owner::Locomotive(_)) => pick("locomotive, ", "lokomotiva, ", "Lok, "),
                    (_, Owner::Module(_)) => pick("module, ", "modul, ", "Modul, "),
                };
                tr!(
                    "{} ({kind}address {})",
                    "{} ({kind}adresa {})",
                    "{} ({kind}Adresse {})",
                    self.decoder_name(o),
                    o.address()
                )
            };
            let e = tr!(
                "{} is on the programming track, not {}",
                "na programovací koleji je {}, ne {}",
                "auf dem Programmiergleis ist {}, nicht {}",
                whose(found),
                whose(expected)
            );
            self.finish_programming(Err(e));
        }
    }

    fn cv_written(&mut self, cv: Cv, new: u8, old: Option<u8>, verified: bool) {
        let Some(t) = self.prog.task.as_mut() else {
            return;
        };
        t.done += 1;
        t.written.push(Change {
            time: milliseconds(),
            cv,
            old,
            new,
            verified,
        });
    }

    /// One CV failed: the others can still be written, but not a part of an address.
    fn cv_failed(&mut self, why: String) {
        let Some(t) = self.prog.task.as_mut() else {
            return;
        };
        t.done += 1;
        t.failed.push(why);
        if t.kind == "address" {
            t.steps.clear();
        }
    }

    pub(super) fn cancel_programming(&mut self, now: Instant, why: &str) {
        self.queue.retain(|q| q.data[0] != 0xEF);
        if self.programming() {
            let active = self.prog.task.as_ref().and_then(|t| t.active.as_ref());
            if active.is_some_and(|a| a.sent.is_some()) {
                self.prog.draining = Some(now + FINISH);
            }
            self.finish_programming(Err(why.into()));
        }
    }

    /// Stores what is known now, also after a failure.
    fn finish_programming(&mut self, result: Result<(), String>) {
        let Some(t) = self.prog.task.as_mut() else {
            return;
        };
        // nobody knows whether an unfinished write has got through
        let doubtful = match t.active.take() {
            Some(a) if a.sent.is_some() => match a.step {
                Step::Write { cv, value, old, .. } => Some((cv, value, old)),
                _ => None,
            },
            _ => None,
        };
        t.steps.clear();
        let failed = match t.failed.len() {
            0 => None,
            n @ 1..=8 => Some(t.failed[..n].join(", ")),
            n => Some(tr!(
                "{} and {} more",
                "{} a dalších {}",
                "{} und {} weitere",
                t.failed[..5].join(", "),
                n - 5
            )),
        };
        let result = result.and(failed.map_or(Ok(()), Err));
        t.result = Some(result.clone());
        // values of another decoder do not belong to this one
        let ours = t.expected.is_none() || t.identified;
        let (kind, seen, written) = (t.kind, t.seen.clone(), t.written.clone());
        let (Some(owner), new_address) = (t.owner, t.new_address) else {
            return;
        };
        let name = self.decoder_name(owner);
        if ours && !(seen.is_empty() && written.is_empty() && doubtful.is_none()) {
            let decoder = self.prog.decoders.entry(owner);
            decoder.cvs.extend(seen);
            for change in &written {
                decoder.changed(change.clone());
            }
            // whatever was known does not hold after a return to the factory settings
            if kind == "reset" || written.iter().any(|c| c.cv == MAKER.into()) {
                decoder.cvs.clear();
            }
            if let Some((cv, new, old)) = doubtful {
                decoder.changed(Change {
                    time: milliseconds(),
                    cv,
                    old,
                    new,
                    verified: false,
                });
                decoder.cvs.remove(&cv);
            }
            self.prog.stored += 1;
        }
        if written.len() > 10 {
            self.notify(tr!(
                "{name}: {} CVs written",
                "{name}: zapsáno {} CV",
                "{name}: {} CVs geschrieben",
                written.len()
            ));
        } else if !written.is_empty() {
            let list = json_list(written.iter().map(|c| match c.old {
                Some(old) => tr!(
                    " CV{} = {} (it was {old})",
                    " CV{} = {} (bylo {old})",
                    " CV{} = {} (vorher {old})",
                    c.cv,
                    c.new
                ),
                None => format!(" CV{} = {}", c.cv, c.new),
            }));
            self.notify(tr!(
                "{name}: written{list}",
                "{name}: zapsáno{list}",
                "{name}: geschrieben{list}"
            ));
        }
        if let Err(e) = &result {
            self.notify(tr!(
                "Programming, {name}: {e}",
                "Programování, {name}: {e}",
                "Programmierung, {name}: {e}"
            ));
        }
        if let (Ok(()), "address", Some(new)) = (result, kind, new_address) {
            if new != owner.address() {
                // the plan has to follow, it does not know about modules
                if let Owner::Locomotive(old) = owner {
                    self.prog.renamed = Some((old, new));
                }
                self.prog.decoders.move_to(owner, new);
                self.prog.stored += 1;
            }
        }
    }

    // ------------------------------------------------------------ for the main loop

    pub fn set_decoders(&mut self, decoders: Decoders) {
        self.prog.decoders = decoders;
        self.prog.stored += 1;
    }

    pub fn decoders(&self) -> &Decoders {
        &self.prog.decoders
    }

    /// Grows with every change of the decoders.
    pub fn decoders_version(&self) -> u32 {
        self.prog.stored
    }

    /// The plan with the new address of a locomotive that has just been changed.
    pub fn take_renamed(&mut self) -> Option<crate::plan::Plan> {
        let (old, new) = self.prog.renamed.take()?;
        let mut plan = self.plan.clone();
        plan.readdress(old, new);
        Some(plan)
    }

    pub(super) fn programming_json(&self) -> String {
        let task = self.prog.task.as_ref().map(|t| {
            let json = |o: &Owner| serde_json::to_string(o).unwrap_or_default();
            let or_null = |x: Option<u16>| x.map_or("null".to_string(), |x| x.to_string());
            let cv = t.active.as_ref().map(|a| a.step.cv());
            let cvs = |cv: u16| t.seen.get(&cv.into()).map(|&v| v.into());
            let found = owner_of(&t.seen, t.no_cv29).ok();
            let module = found.is_some_and(Owner::is_module);
            let error = t.result.as_ref().and_then(|r| r.as_ref().err());
            format!(
                "{{\"id\":{},\"kind\":\"{}\",\"address\":{},\"main\":{},\"running\":{},\"done\":{},\
                 \"total\":{},\"cv\":{},\"error\":{},\"missing\":{},\"written\":{},\
                 \"silent\":{},\
                 \"found\":{{\"address\":{},\"module\":{module},\"maker\":{},\"version\":{},\
                 \"product\":{}}}}}",
                self.prog.last_id,
                t.kind,
                t.owner.map_or("null".into(), |o| json(&o)),
                t.main,
                t.result.is_none(),
                t.done,
                t.total,
                serde_json::to_string(&cv).unwrap_or_default(),
                error.map_or("null".into(), |e| text_json(e)),
                serde_json::to_string(&t.missing).unwrap_or_default(),
                t.written.len(),
                t.silent,
                or_null(found.map(Owner::address)),
                or_null(cvs(MAKER)),
                or_null(cvs(7)),
                product_of(&t.seen, module).map_or("null".into(), |p| p.to_string()),
            )
        });
        format!(
            "{{\"stored\":{},\"task\":{}}}",
            self.prog.stored,
            task.unwrap_or("null".into())
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Bench;
    use super::*;

    impl Bench {
        fn program(&mut self, json: &str) -> Result<(), String> {
            let v = self.r.program(self.t, json);
            self.run(0.3);
            v
        }

        /// Starts a task and waits for its end.
        fn whole(&mut self, json: &str) -> Result<(), String> {
            self.program(json).unwrap();
            for _ in 0..400 {
                if !self.r.programming() {
                    break;
                }
                self.run(0.5);
            }
            self.r.prog.task.as_ref().unwrap().result.clone().unwrap()
        }

        fn cv(&self, address: u16, cv: u16) -> Option<u8> {
            self.r.known_cv(Owner::Locomotive(address), cv.into())
        }

        fn requests(&self) -> usize {
            self.sent.iter().filter(|b| b[0] == 0xEF).count()
        }
    }

    fn on_track(address: u16) -> Bench {
        let mut z = Bench::new();
        z.s.place_for_programming(Owner::Locomotive(address));
        z
    }

    /// The module is also in the list.
    fn module_on_track(address: u16) -> Bench {
        let mut z = Bench::new();
        z.s.place_for_programming(Owner::Module(address));
        let order = format!(r#"{{"action":"module","address":{address},"name":"Throat"}}"#);
        z.program(&order).unwrap();
        z
    }

    #[test]
    fn on_other_systems() {
        use crate::stations::emulators::{EMULATED, LONG};
        for system in EMULATED {
            println!("{system:?}");
            let mut z = Bench::over(Some(system));
            let mut plan = crate::plan::Plan::test();
            plan.locomotives[0].address = LONG;
            z.r.set_plan(plan);
            let [high, low] = LONG.to_be_bytes();
            let cvs = z.s.decoders.get_mut(&9).unwrap();
            cvs.extend([(17, 0xC0 | high), (18, low), (29, cvs[&29] | 0x20)]);
            z.s.place_for_programming(Owner::Locomotive(11));
            z.whole(r#"{"action":"read","address":11,"cvs":[3,4,29,200]}"#)
                .unwrap();
            assert_eq!((z.cv(11, 3), z.cv(11, 4)), (Some(10), Some(8)));
            assert_eq!(z.r.prog.task.as_ref().unwrap().missing, [200.into()]);
            z.whole(
                r#"{"action":"write","address":11,"confirmed":true,
                "values":[{"cv":3,"value":213},{"cv":29,"value":1,"mask":1}]}"#,
            )
            .unwrap();
            assert_eq!(z.s.decoders[&11][&3], 213);
            assert_eq!(z.s.decoders[&11][&29], 0x03);
            z.whole(
                r#"{"action":"write","address":3632,"main":true,"confirmed":true,
                "values":[{"cv":4,"value":200}]}"#,
            )
            .unwrap();
            assert_eq!(z.s.decoders[&9][&4], 200);
            // the command station returns to normal operation by itself
            z.run(6.0);
            z.command("power 1").unwrap();
            z.command("acquire 11").unwrap();
            z.run(1.0);
            z.command("speed 11 30").unwrap();
            let l = z.s.slots.values().find(|s| s.address == 11).unwrap();
            assert_eq!(l.speed, 31);
            assert!(z.s.power);
        }
    }

    #[test]
    fn reads_and_writes_with_a_check() {
        let mut z = on_track(11);
        z.whole(r#"{"action":"read","address":11,"cvs":[3,4,29,900]}"#)
            .unwrap();
        assert_eq!((z.cv(11, 3), z.cv(11, 4)), (Some(10), Some(8)));
        let task = z.r.prog.task.as_ref().unwrap();
        assert_eq!((task.done, task.total), (4, 4));
        assert_eq!(task.missing, [900.into()], "this decoder does not have it");

        let write = r#"{"action":"write","address":11,"values":[{"cv":3,"value":25},
            {"cv":4,"value":8},{"cv":29,"value":1,"mask":1}]"#;
        let e = z.program(&format!("{write}}}")).unwrap_err();
        assert!(e.starts_with("CONFIRM"), "{e}");
        z.whole(&format!(r#"{write},"confirmed":true}}"#)).unwrap();
        assert_eq!(z.s.decoders[&11][&3], 25);
        assert_eq!(z.s.decoders[&11][&29], 0x03, "the other bits stay");
        let d = &z.r.prog.decoders.locomotives[&11];
        let changes: Vec<_> = d
            .changes
            .iter()
            .map(|c| (c.cv.number, c.old, c.new))
            .collect();
        // CV4 already had the value, so it was not written
        assert_eq!(changes, [(3, Some(10), 25), (29, Some(2), 3)]);
        assert!(d.changes.iter().all(|c| c.verified));
        assert_eq!(d.cvs[&3.into()], 25);
        assert!(z.said("written CV3 = 25 (it was 10)"));
    }

    #[test]
    fn decoder_with_pages_of_cvs() {
        let mut z = on_track(14);
        z.whole(r#"{"action":"identify"}"#).unwrap();
        let found = &z.state()["programming"]["task"]["found"];
        assert_eq!(found["maker"], 151);
        assert_eq!(found["product"], 16_777_390, "LokPilot 5 micro");
        // the first page of the function map; the same CV exists on many pages
        z.whole(
            r#"{"action":"write","address":14,"confirmed":true,"values":[
            {"cv":"31=16,32=3,257","value":4,"mask":12},{"cv":"31=16,32=8,257","value":7}]}"#,
        )
        .unwrap();
        let page = |si: u32| 16 << 24 | si << 16 | 257;
        let cvs = &z.s.decoders[&14];
        assert_eq!((cvs[&page(3)], cvs[&page(8)]), (4, 7));
        assert!(!cvs.contains_key(&257));
        let before = z.requests();
        z.whole(
            r#"{"action":"read","address":14,"cvs":["31=16,32=3,257","31=16,32=3,258",
            "31=16,32=8,257",3]}"#,
        )
        .unwrap();
        let known = |z: &Bench, cv: &str| z.r.known_cv(Owner::Locomotive(14), cv.parse().unwrap());
        assert_eq!(known(&z, "31=16,32=3,257"), Some(4));
        assert_eq!(known(&z, "31=16,32=3,258"), Some(0));
        assert_eq!(known(&z, "31=16,32=8,257"), Some(7));
        assert_eq!(known(&z, "257"), None);
        assert_eq!(known(&z, "32"), Some(8), "the page chosen last");
        // address 29 + 1, four reads, two registers for each of the two pages
        assert_eq!(z.requests() - before, 10);
        // an index register must not be a part of the address
        let e = z
            .program(r#"{"action":"read","address":14,"cvs":["17=16,3"]}"#)
            .unwrap_err();
        assert!(e.contains("CV17"), "{e}");
    }

    #[test]
    fn model_and_factory_settings() {
        let mut z = on_track(11);
        z.program(
            r#"{"action":"model","address":11,"model":{"maker":"Zimo","family":"F","model":"M"}}"#,
        )
        .unwrap();
        z.whole(r#"{"action":"read","address":11,"cvs":[3]}"#)
            .unwrap();
        let reset = r#"{"action":"reset","address":11,"cv":30,"value":2"#;
        assert!(z.program(&format!("{reset}}}")).is_err(), "not confirmed");
        z.whole(&format!(r#"{reset},"confirmed":true}}"#)).unwrap();
        assert_eq!(z.s.decoders[&11][&30], 2);
        let d = &z.r.prog.decoders.locomotives[&11];
        assert!(d.cvs.is_empty(), "nothing known holds any more");
        assert_eq!(d.model.as_ref().unwrap().maker, "Zimo");
    }

    #[test]
    fn module_is_read_and_written() {
        let mut z = module_on_track(200);
        z.whole(r#"{"action":"identify"}"#).unwrap();
        let state = z.state();
        let found = &state["programming"]["task"]["found"];
        assert_eq!(
            (&found["module"], &found["address"]),
            (&true.into(), &200.into())
        );
        assert_eq!(
            (&found["version"], &found["product"]),
            (&41.into(), &16_843_009.into())
        );

        let write = r#"{"action":"write","address":"m200","confirmed":true,
            "values":[{"cv":131,"value":24},{"cv":9,"value":0}]"#;
        let e = z.program(&format!(r#"{write},"main":true}}"#)).unwrap_err();
        assert!(e.contains("on the programming track"), "{e}");
        z.whole(&format!("{write}}}")).unwrap();
        let task = &z.state()["programming"]["task"];
        assert_eq!(
            (&task["address"], &task["written"]),
            (&"m200".into(), &1.into())
        );
        let module = z.s.programming_track.unwrap();
        assert_eq!(z.s.decoders[&module][&131], 24);
        let d = &z.r.prog.decoders.modules[&200];
        assert_eq!((d.cvs[&131.into()], d.changes.len()), (24, 1));
        assert!(z.said("Throat: written CV131 = 24 (it was 4)"));
        assert!(z.r.prog.decoders.locomotives.is_empty());

        // a module that is not in the list
        let e = z
            .program(r#"{"action":"read","address":"m208","cvs":[1]}"#)
            .unwrap_err();
        assert!(e.contains("module 208 is not in the list"), "{e}");
    }

    #[test]
    fn module_and_locomotive_are_not_confused() {
        // 100 could be a locomotive as well, 200 not
        for address in [100, 200] {
            let mut z = module_on_track(address);
            let mut plan = crate::plan::Plan::test();
            plan.locomotives[0].address = 100;
            z.r.set_plan(plan);
            let before = z.s.decoders.clone();
            let loco = r#"{"action":"write","address":100,"confirmed":true,
                "values":[{"cv":34,"value":1}]}"#;
            let e = z.whole(loco).unwrap_err();
            assert!(
                e.contains(&format!("Throat (module, address {address})")),
                "{e}"
            );
            let module = loco.replace(":100,", &format!(":\"m{address}\","));
            z.s.programming_track = Some(11);
            let e = z.whole(&module).unwrap_err();
            assert!(e.contains("(locomotive, address 11)"), "{e}");
            z.s.decoders.get_mut(&11).unwrap().insert(1, 100);
            let e = z.whole(&module).unwrap_err();
            assert!(e.contains("(locomotive, address 100)"), "{e}");
            z.s.decoders.get_mut(&11).unwrap().insert(1, 11);
            assert_eq!(z.s.decoders, before);
        }
    }

    #[test]
    fn module_without_cv29() {
        for address in [100, 200] {
            let mut z = module_on_track(address);
            let id = z.s.programming_track.unwrap();
            z.s.decoders.get_mut(&id).unwrap().remove(&29);
            z.whole(r#"{"action":"identify"}"#).unwrap();
            let task = &z.state()["programming"]["task"];
            assert_eq!(task["found"]["address"], address);
            assert_eq!(task["done"], task["total"]);
            let read = format!(r#"{{"action":"read","address":"m{address}","cvs":[34]}}"#);
            z.whole(&read).unwrap();
            // a locomotive must have it
            let e = z
                .whole(r#"{"action":"read","address":11,"cvs":[3]}"#)
                .unwrap_err();
            assert!(e.contains("CV29"), "{e}");
        }
    }

    #[test]
    fn address_of_a_module() {
        let mut z = module_on_track(200);
        let order = |address: u16, new: u16, any: bool| {
            format!(
                r#"{{"action":"address","address":"m{address}","new":{new},"any":{any},
                "confirmed":true}}"#
            )
        };
        assert!(z.program(&order(200, 2045, false)).is_err());
        z.whole(&order(200, 1021, false)).unwrap();
        let id = z.s.programming_track.unwrap();
        assert_eq!((z.s.decoders[&id][&9], z.s.decoders[&id][&1]), (3, 253));
        assert_eq!(z.state()["programming"]["task"]["found"]["address"], 1021);
        assert!(z.r.take_renamed().is_none(), "the plan stays as it is");
        assert_eq!(z.r.prog.decoders.modules[&1021].name, "Throat");
        z.program(r#"{"action":"module","address":200,"name":"Second"}"#)
            .unwrap();
        let e = z.program(&order(1021, 200, false)).unwrap_err();
        assert!(e.contains("Second already has"), "{e}");
        // the other one is new, still with the address from the factory
        let e = z.whole(&order(200, 208, false)).unwrap_err();
        assert!(
            e.contains("Throat (address 1021) is") && e.contains("not Second"),
            "{e}"
        );
        z.whole(&order(200, 208, true)).unwrap();
        assert_eq!((z.s.decoders[&id][&9], z.s.decoders[&id][&1]), (0, 208));
        assert_eq!(z.state()["programming"]["task"]["found"]["address"], 208);
        assert_eq!(z.r.prog.decoders.modules[&208].name, "Second");
    }

    #[test]
    fn list_of_modules() {
        let mut z = module_on_track(100);
        for wrong in [
            r#"{"action":"module","address":0,"name":"x"}"#,
            r#"{"action":"module","address":2045,"name":"x"}"#,
            r#"{"action":"module","address":5,"name":" "}"#,
            r#"{"action":"remove","address":5}"#,
        ] {
            assert!(z.program(wrong).is_err(), "{wrong}");
        }
        let backup = r#"{"action":"backup","address":"m100","name":"JMRI","values":[[34,1]]}"#;
        z.program(backup).unwrap();
        z.program(r#"{"action":"module","address":100,"name":"Signals"}"#)
            .unwrap();
        let d = &z.r.prog.decoders.modules[&100];
        assert_eq!((d.name.as_str(), d.backups.len()), ("Signals", 1));
        // not while it is being programmed
        let remove = r#"{"action":"remove","address":100}"#;
        z.program(r#"{"action":"read","address":"m100","cvs":[34,42,43]}"#)
            .unwrap();
        assert!(z
            .program(remove)
            .unwrap_err()
            .contains("is just being programmed"));
        z.run(10.0);
        z.program(remove).unwrap();
        assert!(z.r.prog.decoders.modules.is_empty());
    }

    #[test]
    fn locked_module() {
        let mut z = module_on_track(100);
        let id = z.s.programming_track.unwrap();
        z.s.decoders.get_mut(&id).unwrap().insert(16, 5);
        let e = z
            .whole(r#"{"action":"read","address":"m100","cvs":[34]}"#)
            .unwrap_err();
        assert!(e.contains("could not be read"), "{e}");
        assert_eq!(z.state()["programming"]["task"]["silent"], true);
        z.whole(
            r#"{"action":"write","address":"m100","confirmed":true,"unchecked":true,
            "values":[{"cv":15,"value":5}]}"#,
        )
        .unwrap();
        z.whole(r#"{"action":"read","address":"m100","cvs":[34]}"#)
            .unwrap();
        // factory settings with four addresses for each signal
        z.whole(r#"{"action":"reset","address":"m100","cv":8,"value":4,"confirmed":true}"#)
            .unwrap();
        assert_eq!((z.s.decoders[&id][&129], z.s.decoders[&id][&16]), (4, 0));
        assert!(z.r.prog.decoders.modules[&100].cvs.is_empty());
    }

    #[test]
    fn numbers_of_products() {
        let product = |cvs: &[(&str, u8)]| {
            let cvs = cvs.iter().map(|(cv, v)| (cv.parse().unwrap(), *v));
            product_of(&cvs.collect(), false)
        };
        assert_eq!(product(&[("8", 145), ("7", 31), ("250", 233)]), Some(233));
        assert_eq!(product(&[("8", 145), ("7", 31)]), None);
        assert_eq!(product(&[("8", 157), ("7", 35)]), None);
        // dccdoma UNI16ARD-8VYH
        let own = [
            ("8", 13),
            ("7", 1),
            ("47", 1),
            ("48", 1),
            ("49", 1),
            ("50", 1),
        ];
        assert_eq!(product(&own), Some(16_843_009));
        // a module may say another maker, its product is known all the same
        let own = own.map(|(cv, v)| (cv.parse().unwrap(), if cv == "8" { 33 } else { v }));
        assert_eq!(product_of(&Cvs::from(own), true), Some(16_843_009));
        assert_eq!(product_of(&Cvs::from(own), false), None);
        let piko = [
            ("8", 162),
            ("7", 1),
            ("31=0,32=255,315", 5),
            ("31=0,32=255,316", 63),
            ("31=0,32=255,317", 95),
        ];
        assert_eq!(product(&piko), Some(56_395));
        let tcs = |id, version| product(&[("8", 153), ("7", version), ("249", id), ("248", 5)]);
        assert_eq!(tcs(100, 3), Some(100));
        assert_eq!(tcs(180, 4), Some(180 + 5 * 256));
        assert_eq!(tcs(150, 4), Some(150));
        assert_eq!(
            product(&[("8", 48), ("7", 9), ("159", 143), ("158", 1)]),
            Some(399)
        );
    }

    #[test]
    fn another_locomotive_is_not_overwritten() {
        let mut z = on_track(14);
        let before = z.s.decoders.clone();
        let write = r#"{"action":"write","address":11,"confirmed":true,
            "values":[{"cv":3,"value":25}]}"#;
        let e = z.whole(write).unwrap_err();
        assert!(
            e.contains("Train 14") && e.contains("not ") && e.contains("11"),
            "{e}"
        );
        assert_eq!(z.s.decoders, before);
        assert!(z.r.prog.decoders.locomotives.is_empty());
        z.s.programming_track = None;
        let e = z.whole(write).unwrap_err();
        assert!(e.contains("no decoder answered"), "{e}");
        assert_eq!(z.s.decoders, before);
    }

    #[test]
    fn new_decoder_gets_an_address() {
        let mut z = Bench::new();
        z.whole(r#"{"action":"identify"}"#).unwrap();
        let state = z.state();
        let found = &state["programming"]["task"]["found"];
        assert_eq!(
            (&found["address"], &found["maker"]),
            (&3.into(), &157.into())
        );
        // the list has 11, the decoder is new
        let order = r#"{"action":"address","address":11,"new":11,"confirmed":true"#;
        let e = z.whole(&format!("{order}}}")).unwrap_err();
        assert!(e.contains("address 3"), "{e}");
        z.whole(&format!(r#"{order},"any":true}}"#)).unwrap();
        assert_eq!(z.s.decoders[&0][&1], 11);
        assert!(z.r.take_renamed().is_none());
    }

    #[test]
    fn address_changes_in_the_list_too() {
        let mut z = on_track(11);
        z.whole(r#"{"action":"read","address":11,"cvs":[3]}"#)
            .unwrap();
        let taken = r#"{"action":"address","address":11,"new":14,"confirmed":true}"#;
        assert!(z.program(taken).unwrap_err().contains("Train 14"));
        z.whole(r#"{"action":"address","address":11,"new":1234,"confirmed":true}"#)
            .unwrap();
        let cvs = &z.s.decoders[&11];
        assert_eq!((cvs[&17], cvs[&18], cvs[&29]), (0xC0 | 4, 210, 0x22));
        assert!(z.s.trains.iter().any(|v| v.address == 1234));
        let plan = z.r.take_renamed().unwrap();
        assert!(plan.trains.iter().any(|t| t.address == 1234));
        assert!(!plan.locomotives.iter().any(|l| l.address == 11));
        z.r.can_change_plan(&plan).unwrap();
        z.r.set_plan(plan);
        assert_eq!(z.cv(1234, 3), Some(10), "its values move with it");
        // and back to a short one
        z.whole(r#"{"action":"address","address":1234,"new":11,"confirmed":true}"#)
            .unwrap();
        assert_eq!((z.s.decoders[&11][&1], z.s.decoders[&11][&29]), (11, 2));
    }

    #[test]
    fn writing_on_the_main_track() {
        let mut z = Bench::new();
        for cv in NOT_ON_MAIN {
            let order = format!(
                r#"{{"action":"write","address":11,"main":true,"confirmed":true,
                "values":[{{"cv":{cv},"value":8}}]}}"#
            );
            assert!(z.program(&order).is_err(), "CV{cv}");
        }
        // it is possible while driving
        z.command("acquire 11").unwrap();
        z.command("speed 11 20").unwrap();
        z.whole(
            r#"{"action":"write","address":11,"main":true,"confirmed":true,
            "values":[{"cv":3,"value":30},{"cv":5,"value":180}]}"#,
        )
        .unwrap();
        assert_eq!(z.s.decoders[&11][&3], 30);
        assert_eq!(z.s.decoders[&11][&5], 180);
        assert_eq!(z.s.decoders[&14][&3], 10, "only this locomotive");
        assert!(!z.r.prog.decoders.locomotives[&11].changes[0].verified);
        assert!(z.r.throttles[&11].speed > 0);
    }

    #[test]
    fn trains_stand_while_programming() {
        let mut z = on_track(11);
        let read = r#"{"action":"read","address":11,"cvs":[1,2,3,4,5,6,7,8]}"#;
        z.command("acquire 14").unwrap();
        z.command("speed 14 20").unwrap();
        assert!(z
            .program(read)
            .unwrap_err()
            .contains("stop the trains first"));
        z.command("speed 14 0").unwrap();
        z.program(read).unwrap();
        for command in ["speed 14 20", "train 16 1", "resume"] {
            assert!(z.command(command).unwrap_err().contains("programming"));
        }
        assert!(z.program(read).unwrap_err().contains("is still running"));
        // STOP ends it, and the request in progress must not confuse the next one
        let active = |z: &Bench| z.r.prog.task.as_ref().unwrap().active.is_some();
        while !active(&z) {
            z.run(0.02);
        }
        z.r.command(z.t, "stop").unwrap();
        assert!(!z.r.programming());
        assert!(z
            .r
            .program(z.t, read)
            .unwrap_err()
            .contains("is still finishing"));
        z.run(1.0);
        z.whole(read).unwrap();
        assert_eq!(z.r.state.power, Some(true));
        z.command("train 16 1").unwrap();
        assert!(z
            .program(read)
            .unwrap_err()
            .contains("the automatic operation"));
    }

    #[test]
    fn backups_without_a_connection() {
        let mut z = Bench::new();
        z.r.handle_event(
            z.wall(),
            z.t,
            &crate::lbserver::Event::Disconnected("x".into()),
        );
        z.sent.clear();
        assert!(z.program(r#"{"action":"identify"}"#).is_err());
        assert_eq!(z.requests(), 0);
        // backups are only our own data
        let backup = r#"{"action":"backup","address":11,"name":"JMRI","values":[[3,15]]}"#;
        z.program(backup).unwrap();
        let d = &z.r.prog.decoders.locomotives[&11];
        assert_eq!((d.backups[0].cvs[&3.into()], d.cvs.len()), (15, 0));
        z.program(r#"{"action":"forget","address":11,"name":"JMRI"}"#)
            .unwrap();
        assert!(z.r.prog.decoders.locomotives[&11].backups.is_empty());
    }

    #[test]
    fn failures() {
        let start = |z: &mut Bench| {
            z.program(r#"{"action":"read","address":11,"cvs":[3]}"#)
                .unwrap()
        };
        let error = |z: &Bench| {
            let task = z.r.prog.task.as_ref().unwrap();
            task.result.clone().unwrap().unwrap_err()
        };
        // the connection is lost
        let mut z = on_track(11);
        start(&mut z);
        let wall = z.wall();
        let lost = crate::lbserver::Event::Disconnected("x".into());
        z.r.handle_event(wall, z.t, &lost);
        assert!(error(&z).contains("the connection"));

        // the decoder does not take the value
        let mut z = on_track(11);
        let e = z
            .whole(
                r#"{"action":"write","address":11,"confirmed":true,
            "values":[{"cv":900,"value":1},{"cv":3,"value":44}]}"#,
            )
            .unwrap_err();
        assert!(e.contains("CV900"), "{e}");
        assert_eq!(z.s.decoders[&11][&3], 44, "the others are written");

        // factory settings: whatever was known no longer holds
        z.whole(
            r#"{"action":"write","address":11,"confirmed":true,"values":[{"cv":8,"value":8}]}"#,
        )
        .unwrap();
        assert_eq!(z.s.decoders[&11][&1], 3);
        assert!(z.r.prog.decoders.locomotives[&11].cvs.is_empty());
    }

    #[test]
    fn command_station_that_does_not_answer() {
        let mut z = on_track(11);
        z.r.program(z.t, r#"{"action":"identify"}"#).unwrap();
        let mut waited = 0;
        while z.r.programming() {
            z.t += Duration::from_millis(500);
            z.r.command(z.t, "alive").unwrap();
            z.r.tick(z.t);
            while z.r.next_to_send(z.t).is_some() {}
            waited += 1;
            assert!(waited < 30);
        }
        let task = z.r.prog.task.as_ref().unwrap();
        let e = task.result.clone().unwrap().unwrap_err();
        assert!(e.contains("does not answer"), "{e}");
    }
}
