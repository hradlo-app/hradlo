//! Command stations of other systems than LocoNet.
//!
//! The rest of the program speaks LocoNet. For the other systems a [`Bridge`] pretends
//! to be a LocoNet command station (slots, acknowledgements, slot 124 for programming)
//! and a driver translates its requests into the language of the real one. All the
//! safeguards in `controller.rs` therefore stay the same for every system.
//!
//! No I/O here and in the drivers: bytes and time come from outside. The connections
//! are in `link.rs`. The protocols were written according to the sources of JMRI.

use crate::lang::Text;
use crate::tr;
use std::collections::{BTreeMap, VecDeque};
use std::time::{Duration, Instant};

use crate::encode::{self, with_checksum, Inner, Moves};
use crate::loconet::{decode, Message, F0_F4, F5_F8, HIGHER, PROGRAMMER};

mod binary;
mod dccex;
mod ecos;
#[cfg(test)]
pub(crate) mod emulators;
pub mod link;
mod marklin;
mod nce;
mod xpressnet;
mod z21;

/// How the program talks to the command station.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    LbServer,
    LocoNetTcp,
    LocoNetSerial,
    Z21,
    XpressNetTcp,
    XpressNetSerial,
    DccExTcp,
    DccExSerial,
    NceSerial,
    Ecos,
    Marklin,
}

/// What an address of the system looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Address {
    /// `host:port`, the number is the usual port
    Tcp(u16),
    Udp(u16),
    /// `port@speed`, the speeds in use, the usual one first
    Serial(&'static [u32]),
}

pub struct Info {
    pub system: System,
    /// Name in the plan and on the command line.
    pub id: &'static str,
    /// Name for the user.
    pub name: Text,
    pub address: Address,
    /// What the numbers of sensors in the plan mean.
    pub sensors: Text,
}

pub const SYSTEMS: &[Info] = &[
    Info {
        system: System::LbServer,
        id: "loconet",
        name: Text(
            "LocoNet over the network (LbServer)",
            "LocoNet po síti (LbServer)",
            "LocoNet über das Netzwerk (LbServer)",
        ),
        address: Address::Tcp(5550),
        sensors: Text(
            "number of the LocoNet sensor",
            "číslo snímače LocoNetu",
            "Nummer des LocoNet-Melders",
        ),
    },
    Info {
        system: System::LocoNetTcp,
        id: "loconet-tcp",
        name: Text(
            "LocoNet over the network, binary",
            "LocoNet po síti, binární",
            "LocoNet über das Netzwerk, binär",
        ),
        address: Address::Tcp(5550),
        sensors: Text(
            "number of the LocoNet sensor",
            "číslo snímače LocoNetu",
            "Nummer des LocoNet-Melders",
        ),
    },
    Info {
        system: System::LocoNetSerial,
        id: "loconet-usb",
        name: Text(
            "LocoNet over USB (LocoBuffer, PR3, PR4, DCS 52/210+/240)",
            "LocoNet přes USB (LocoBuffer, PR3, PR4, DCS 52/210+/240)",
            "LocoNet über USB (LocoBuffer, PR3, PR4, DCS 52/210+/240)",
        ),
        address: Address::Serial(&[57_600, 19_200, 115_200]),
        sensors: Text(
            "number of the LocoNet sensor",
            "číslo snímače LocoNetu",
            "Nummer des LocoNet-Melders",
        ),
    },
    Info {
        system: System::Z21,
        id: "z21",
        name: Text(
            "Z21 (Roco, Fleischmann, DR5000, YaMoRC)",
            "Z21 (Roco, Fleischmann, DR5000, YaMoRC)",
            "Z21 (Roco, Fleischmann, DR5000, YaMoRC)",
        ),
        address: Address::Udp(21_105),
        sensors: Text(
            "R-Bus input (module 1 = 1–8, module 2 = 9–16) or number of the LocoNet sensor",
            "vstup R-Bus (modul 1 = 1–8, modul 2 = 9–16) nebo číslo snímače LocoNetu",
            "R-Bus-Eingang (Modul 1 = 1–8, Modul 2 = 9–16) oder Nummer des LocoNet-Melders",
        ),
    },
    Info {
        system: System::XpressNetTcp,
        id: "xpressnet",
        name: Text(
            "XpressNet over the network (Lenz LAN/USB 23151)",
            "XpressNet po síti (Lenz LAN/USB 23151)",
            "XpressNet über das Netzwerk (Lenz LAN/USB 23151)",
        ),
        address: Address::Tcp(5550),
        sensors: Text(
            "module address × 8 + input (module 0 = 1–8, module 1 = 9–16)",
            "adresa modulu × 8 + vstup (modul 0 = 1–8, modul 1 = 9–16)",
            "Moduladresse × 8 + Eingang (Modul 0 = 1–8, Modul 1 = 9–16)",
        ),
    },
    Info {
        system: System::XpressNetSerial,
        id: "xpressnet-usb",
        name: Text(
            "XpressNet over USB (Lenz LI-USB, 23151, LI101F)",
            "XpressNet přes USB (Lenz LI-USB, 23151, LI101F)",
            "XpressNet über USB (Lenz LI-USB, 23151, LI101F)",
        ),
        address: Address::Serial(&[57_600, 19_200, 38_400, 115_200, 9_600]),
        sensors: Text(
            "module address × 8 + input (module 0 = 1–8, module 1 = 9–16)",
            "adresa modulu × 8 + vstup (modul 0 = 1–8, modul 1 = 9–16)",
            "Moduladresse × 8 + Eingang (Modul 0 = 1–8, Modul 1 = 9–16)",
        ),
    },
    Info {
        system: System::DccExTcp,
        id: "dcc-ex",
        name: Text(
            "DCC-EX and DCC++ over the network",
            "DCC-EX a DCC++ po síti",
            "DCC-EX und DCC++ über das Netzwerk",
        ),
        address: Address::Tcp(2560),
        sensors: Text(
            "number of the sensor set in DCC-EX",
            "číslo snímače nastavené v DCC-EX",
            "in DCC-EX eingestellte Nummer des Melders",
        ),
    },
    Info {
        system: System::DccExSerial,
        id: "dcc-ex-usb",
        name: Text(
            "DCC-EX and DCC++ over USB",
            "DCC-EX a DCC++ přes USB",
            "DCC-EX und DCC++ über USB",
        ),
        address: Address::Serial(&[115_200]),
        sensors: Text(
            "number of the sensor set in DCC-EX",
            "číslo snímače nastavené v DCC-EX",
            "in DCC-EX eingestellte Nummer des Melders",
        ),
    },
    Info {
        system: System::NceSerial,
        id: "nce",
        name: Text(
            "NCE (Power Pro, Power Cab, USB interface)",
            "NCE (Power Pro, Power Cab, USB převodník)",
            "NCE (Power Pro, Power Cab, USB-Interface)",
        ),
        address: Address::Serial(&[9_600, 19_200]),
        sensors: Text(
            "(AIU number − 1) × 16 + input",
            "(číslo AIU − 1) × 16 + vstup",
            "(AIU-Nummer − 1) × 16 + Eingang",
        ),
    },
    Info {
        system: System::Ecos,
        id: "ecos",
        name: Text(
            "ESU ECoS and Märklin Central Station 1",
            "ESU ECoS a Märklin Central Station 1",
            "ESU ECoS und Märklin Central Station 1",
        ),
        address: Address::Tcp(15_471),
        sensors: Text(
            "(S88 module − 1) × 16 + input",
            "(modul S88 − 1) × 16 + vstup",
            "(S88-Modul − 1) × 16 + Eingang",
        ),
    },
    Info {
        system: System::Marklin,
        id: "marklin",
        name: Text(
            "Märklin Central Station 2 and 3",
            "Märklin Central Station 2 a 3",
            "Märklin Central Station 2 und 3",
        ),
        address: Address::Udp(15_731),
        sensors: Text(
            "number of the S88 contact in the command station",
            "číslo kontaktu S88 v centrále",
            "Nummer des S88-Kontakts in der Zentrale",
        ),
    },
];

impl System {
    /// The program talks to it directly, without a [`Bridge`].
    pub fn is_loconet(self) -> bool {
        matches!(
            self,
            System::LbServer | System::LocoNetTcp | System::LocoNetSerial
        )
    }

    pub fn info(self) -> &'static Info {
        let i = SYSTEMS.iter().find(|i| i.system == self);
        i.expect("every system is in the table")
    }

    pub fn from_id(id: &str) -> Option<System> {
        SYSTEMS.iter().find(|i| i.id == id).map(|i| i.system)
    }

    /// Completes an address typed by the user, for example with the usual port.
    pub fn complete(self, address: &str) -> Result<String, String> {
        let address = address.trim();
        if address.is_empty() || address.starts_with('-') {
            return Err(tr!(
                "fill in the address of the command station",
                "vyplňte adresu centrály",
                "geben Sie die Adresse der Zentrale ein"
            ));
        }
        if address.contains(char::is_whitespace) {
            return Err(tr!(
                "the address of the command station must not contain a space",
                "v adrese centrály nesmí být mezera",
                "die Adresse der Zentrale darf kein Leerzeichen enthalten"
            ));
        }
        match self.info().address {
            Address::Tcp(port) | Address::Udp(port) => {
                if address.starts_with('/') || address.contains('@') {
                    return Err(tr!(
                        "this command station is connected over the network, enter its IP address",
                        "tahle centrála se připojuje po síti, zadejte její IP adresu", "diese Zentrale ist über das Netzwerk angeschlossen, geben Sie ihre IP-Adresse ein"
                    ));
                }
                Ok(match address.rsplit_once(':') {
                    Some((_, p)) if p.parse::<u16>().is_ok() => address.into(),
                    Some(_) => {
                        return Err(tr!(
                            "invalid address of the command station",
                            "neplatná adresa centrály", "ungültige Adresse der Zentrale"
                        ))
                    }
                    None => format!("{address}:{port}"),
                })
            }
            Address::Serial(speeds) => match address.rsplit_once('@') {
                Some((_, s)) if s.parse::<u32>().is_ok_and(|s| s > 0) => Ok(address.into()),
                Some(_) => Err(tr!("invalid speed of the port", "neplatná rychlost portu", "ungültige Geschwindigkeit des Anschlusses")),
                None if address.contains(':')
                    || address.starts_with(|c: char| c.is_ascii_digit()) =>
                {
                    Err(tr!(
                        "this command station is connected by a cable, choose the serial port",
                        "tahle centrála se připojuje kabelem, vyberte sériový port", "diese Zentrale ist über ein Kabel angeschlossen, wählen Sie den seriellen Anschluss"
                    ))
                }
                None => Ok(format!("{address}@{}", speeds[0])),
            },
        }
    }
}

/// What the program wants from the command station.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Power(bool),
    /// Stop all trains at once.
    EmergencyStop,
    /// Speed is coded as in LocoNet: 0 stop, 1 emergency stop, 2-127 driving.
    Drive {
        loco: u16,
        speed: u8,
        forward: bool,
    },
    /// Bit N = function N; `changed` marks those that differ from the last request.
    Functions {
        loco: u16,
        on: u32,
        changed: u32,
    },
    Switch {
        address: u16,
        straight: bool,
        active: bool,
    },
    /// Asks for the state of a locomotive that is going to be driven.
    Acquire(u16),
    Release(u16),
    ReadCv(u16),
    WriteCv(u16, u8),
    WriteMain {
        loco: u16,
        cv: u16,
        value: u8,
    },
    QuerySensors,
    QueryPower,
    /// Turntables and the model time, only DCC-EX knows them.
    Inner(Inner),
}

/// Result of a programming task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Programmed {
    Done(u8),
    /// The decoder has not answered.
    Silence,
    /// Nobody is on the programming track or there is a short circuit.
    NoDecoder,
    /// The command station can not do it at all.
    Unsupported,
}

/// What the command station says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Report {
    Power(bool),
    EmergencyStop,
    Sensor {
        address: u16,
        occupied: bool,
    },
    Switch {
        address: u16,
        straight: bool,
    },
    Loco(LocoState),
    /// The command station has no such locomotive in its list.
    UnknownLoco(u16),
    Cv {
        cv: u16,
        result: Programmed,
    },
    /// Where the bridge of a turntable is or is going to.
    Turntable {
        table: u16,
        position: u8,
        moves: Moves,
    },
    /// Name of the command station.
    Name(String),
    /// Something the user should know.
    Notice(String),
    /// Locomotives in the list of the command station.
    Locomotives(Vec<Listed>),
}

/// A locomotive in the list of the command station. The address is that of
/// [`vehicle_address`](crate::vehicle_address).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Listed {
    pub address: u16,
    pub name: String,
}

/// State of a locomotive; None = not said.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LocoState {
    pub loco: u16,
    pub speed: Option<u8>,
    pub forward: Option<bool>,
    /// (which ones, state)
    pub functions: Option<(u32, u32)>,
    /// Somebody else controls it.
    pub foreign: Option<bool>,
}

impl LocoState {
    /// Adds what a newer report says.
    fn update(&mut self, newer: LocoState) {
        self.speed = newer.speed.or(self.speed);
        self.forward = newer.forward.or(self.forward);
        self.foreign = newer.foreign.or(self.foreign);
        if let Some((mask, on)) = newer.functions {
            let (known, before) = self.functions.unwrap_or_default();
            self.functions = Some((known | mask, before & !mask | on & mask));
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packet {
    pub bytes: Vec<u8>,
    /// Nothing else is sent until the answer comes, at most this long.
    pub wait: Option<Duration>,
    /// Belongs to this message of the program; 0 = question of the driver itself.
    owner: u64,
    /// Meaning is up to the driver.
    pub tag: u32,
    repeated: u8,
}

/// Messages waiting for the command station, sent one by one.
#[derive(Default)]
pub struct Outbox {
    queue: VecDeque<Packet>,
    awaiting: Option<(Instant, Packet)>,
    owner: u64,
    /// Owners of messages that were never answered.
    lost: Vec<u64>,
}

/// Ordinary commands are answered within this time.
const ANSWER: Duration = Duration::from_millis(400);

impl Outbox {
    /// Sends without waiting for any answer.
    fn send(&mut self, bytes: Vec<u8>) {
        self.push(bytes, None, 0);
    }

    fn push(&mut self, bytes: Vec<u8>, wait: Option<Duration>, tag: u32) {
        self.queue.push_back(Packet {
            bytes,
            wait,
            owner: self.owner,
            tag,
            repeated: 0,
        });
    }

    /// Overtakes everything and waits for nothing: stopping of trains.
    fn urgent(&mut self, bytes: Vec<u8>) {
        self.queue.push_front(Packet {
            bytes,
            wait: None,
            owner: self.owner,
            tag: u32::MAX,
            repeated: 0,
        });
    }

    fn is_urgent(p: &Packet) -> bool {
        p.tag == u32::MAX
    }

    fn next(&mut self, now: Instant) -> Option<Packet> {
        let urgent = self.queue.front().is_some_and(Self::is_urgent);
        if self.awaiting.is_some() && !urgent {
            return None;
        }
        let p = self.queue.pop_front()?;
        if p.wait.is_some() {
            self.awaiting = Some((now, p.clone()));
        }
        Some(p)
    }

    /// The message that is being answered.
    fn asked(&self) -> Option<&Packet> {
        self.awaiting.as_ref().map(|a| &a.1)
    }

    /// The answer has come.
    fn answered(&mut self) -> Option<Packet> {
        self.awaiting.take().map(|a| a.1)
    }

    /// The command station was busy or did not understand: sends it once more.
    fn again(&mut self) {
        if let Some(mut p) = self.answered() {
            if p.repeated < 3 {
                p.repeated += 1;
                self.queue.push_front(p);
            } else {
                self.lost.push(p.owner);
            }
        }
    }

    fn expired(&mut self, now: Instant) -> Option<Packet> {
        let (sent, p) = self.awaiting.as_ref()?;
        if now.saturating_duration_since(*sent) < p.wait? {
            return None;
        }
        let p = self.answered()?;
        self.lost.push(p.owner);
        Some(p)
    }

    fn unfinished(&self, owner: u64) -> bool {
        let of_owner = |p: &Packet| p.owner == owner;
        self.queue.iter().any(of_owner) || self.asked().is_some_and(of_owner)
    }

    fn idle(&self) -> bool {
        self.queue.is_empty() && self.awaiting.is_none()
    }

    fn clear(&mut self) {
        *self = Outbox::default();
    }
}

/// A driver: the language of one system.
///
/// `start` and `poll` only ask; they run also when the program just listens. Nothing
/// that changes anything on the layout may be sent outside of `request`. Only an output
/// that the driver itself has turned on is turned off again after a lost connection.
pub trait Station: Send {
    fn outbox(&mut self) -> &mut Outbox;
    /// The connection has been opened.
    fn start(&mut self, now: Instant);
    /// Called many times a second.
    fn poll(&mut self, now: Instant);
    fn request(&mut self, now: Instant, r: Request, out: &mut Vec<Report>);
    /// Data from the command station; true = it speaks the right language.
    fn receive(&mut self, now: Instant, data: &[u8], out: &mut Vec<Report>) -> bool;
    /// Nobody has answered this message.
    fn lost(&mut self, _p: &Packet, _out: &mut Vec<Report>) {}
    /// Reports the position of a switch by itself after a command.
    fn confirms_switches(&self) -> bool {
        false
    }
    /// Sensors used in the plan.
    fn sensors(&mut self, _used: &[u16]) {}
    /// Accessories have Motorola decoders.
    fn motorola(&mut self, _on: bool) {}
    /// Messages are lines of text, not bytes.
    fn is_text(&self) -> bool {
        false
    }
}

/// What has to be done after a step: bytes for the wire, lines for the program.
#[derive(Default)]
pub struct Out {
    pub wire: Vec<Vec<u8>>,
    pub lines: Vec<String>,
    /// The command station has said something meaningful.
    pub heard: bool,
}

impl Out {
    fn message(&mut self, b: &[u8]) {
        self.lines.push(format!("RECEIVE {}", hex(b)));
    }
}

/// What the drivers need to know from the plan.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    /// Sensors in use; some systems have to be asked about each of them.
    pub sensors: Vec<u16>,
    /// The two outputs of switches and signals are the other way round. Protocols
    /// number them 1 and 2 and do not say which one is the straight way.
    pub swapped: bool,
    /// Accessories have Motorola decoders, see `Plan::motorola_accessories`.
    pub motorola: bool,
}

/// One connection as seen by `link.rs`.
pub trait Protocol: Send {
    fn start(&mut self, now: Instant, o: &mut Out);
    /// A LocoNet message from the program.
    fn command(&mut self, now: Instant, message: &[u8], o: &mut Out);
    fn receive(&mut self, now: Instant, data: &[u8], o: &mut Out);
    fn tick(&mut self, now: Instant, o: &mut Out);
    fn closed(&mut self);
    fn follow(&mut self, _plan: &Settings) {}
    /// The command station has to answer within this time, otherwise it is lost.
    fn patience(&self) -> Option<Duration>;
}

fn hex(b: &[u8]) -> String {
    let bytes: Vec<String> = b.iter().map(|b| format!("{b:02X}")).collect();
    bytes.join(" ")
}

pub fn protocol(system: System, serial_speed: Option<u32>) -> Box<dyn Protocol> {
    fn bridge(s: impl Station + 'static) -> Box<dyn Protocol> {
        Box::new(Bridge::new(Box::new(s)))
    }
    match system {
        System::LbServer | System::LocoNetTcp | System::LocoNetSerial => {
            Box::new(binary::Binary::default())
        }
        System::Z21 => bridge(z21::Z21::default()),
        System::XpressNetTcp => bridge(xpressnet::XpressNet::new(true)),
        // LI-USB and 23151 run at 57600 and mark every message
        System::XpressNetSerial => bridge(xpressnet::XpressNet::new(serial_speed == Some(57_600))),
        System::DccExTcp | System::DccExSerial => bridge(dccex::DccEx::default()),
        System::NceSerial => bridge(nce::Nce::default()),
        System::Ecos => bridge(ecos::Ecos::default()),
        System::Marklin => bridge(marklin::Marklin::default()),
    }
}

/// Locomotive in a slot of the pretended command station.
#[derive(Clone, Debug)]
struct Slot {
    loco: u16,
    speed: u8,
    forward: bool,
    functions: u32,
    owned: bool,
    /// When we last sent something; older reports must not overwrite it.
    commanded: Option<Instant>,
    /// Report that came too early after our own command.
    later: Option<LocoState>,
}

/// Reports about a locomotive are delayed for this long after our own command.
const OWN_ECHO: Duration = Duration::from_millis(1200);
/// The command station tells who controls a locomotive within this time.
const WHO_CONTROLS: Duration = Duration::from_millis(700);
/// The decoder is not going to answer after this time.
const PROGRAMMING: Duration = Duration::from_secs(20);
const SLOTS: u8 = 119;

/// Pretends to be a LocoNet command station.
pub struct Bridge {
    station: Box<dyn Station>,
    slots: BTreeMap<u8, Slot>,
    power: Option<bool>,
    sensors: BTreeMap<u16, bool>,
    switches: BTreeMap<u16, bool>,
    /// Messages that are confirmed once their packets are sent and answered.
    unconfirmed: Vec<(u64, Vec<u8>)>,
    last_owner: u64,
    /// Messages of the program whose packets have not been sent yet.
    origins: BTreeMap<u64, Vec<u8>>,
    swapped: bool,
    /// Locomotives that the program has asked for, when the command station last said
    /// anything about them, and what it has said so far.
    acquiring: BTreeMap<u16, (Instant, LocoState)>,
    /// CV that is being programmed, the value written and since when.
    programming: Option<(u16, Option<u8>, Instant)>,
}

impl Bridge {
    pub fn new(station: Box<dyn Station>) -> Bridge {
        Bridge {
            station,
            slots: BTreeMap::new(),
            power: None,
            sensors: BTreeMap::new(),
            switches: BTreeMap::new(),
            unconfirmed: vec![],
            last_owner: 0,
            origins: BTreeMap::new(),
            swapped: false,
            acquiring: BTreeMap::new(),
            programming: None,
        }
    }

    fn slot_message(&self, slot: u8, stat: u8) -> Vec<u8> {
        let free = Slot {
            loco: 0,
            speed: 0,
            forward: true,
            functions: 0,
            owned: false,
            commanded: None,
            later: None,
        };
        let s = self.slots.get(&slot).unwrap_or(&free);
        let f = s.functions as u8;
        let direction = (f & 1) << 4 | f >> 1 & 0x0F | if s.forward { 0 } else { 0x20 };
        with_checksum(&[
            0xE7,
            0x0E,
            slot,
            stat,
            (s.loco & 0x7F) as u8,
            s.speed & 0x7F,
            direction,
            // bit 2 = LocoNet 1.1, bit 0 = track power
            0x04 | if self.power == Some(true) { 1 } else { 0 },
            0,
            (s.loco >> 7) as u8 & 0x7F,
            (s.functions >> 5) as u8 & 0x0F,
            0,
            0,
        ])
    }

    /// The answer to a request for a locomotive.
    fn give_slot(&mut self, state: LocoState, o: &mut Out) {
        let known = self.slots.iter().find(|s| s.1.loco == state.loco);
        // One just given to a locomotive is not owned until the program confirms it, so when
        // two are asked for at once, the second one must not get the same.
        let unused = || (1..=SLOTS).find(|n| !self.slots.contains_key(n));
        let left = || (1..=SLOTS).find(|n| self.slots.get(n).is_some_and(|s| !s.owned));
        let free = || unused().or_else(left);
        let Some(n) = known.map(|s| *s.0).or_else(free) else {
            // no free slot
            return o.message(&with_checksum(&[0xB4, 0x3F, 0]));
        };
        let slot = self.slots.entry(n).or_insert(Slot {
            loco: state.loco,
            speed: 0,
            forward: true,
            functions: 0,
            owned: false,
            commanded: None,
            later: None,
        });
        if slot.loco != state.loco {
            slot.loco = state.loco;
            slot.functions = 0;
            slot.speed = 0;
            slot.forward = true;
        }
        slot.commanded = None;
        slot.later = None;
        slot.speed = state.speed.unwrap_or(slot.speed);
        slot.forward = state.forward.unwrap_or(slot.forward);
        if let Some((mask, on)) = state.functions {
            slot.functions = slot.functions & !mask | on & mask;
        }
        let busy = state.foreign == Some(true) || slot.owned;
        let (loco, on) = (state.loco, slot.functions);
        o.message(&self.slot_message(n, if busy { 0x33 } else { 0x03 }));
        // a slot has only F0-F8
        let known = state.functions.map_or(0, |f| f.0) | on;
        for mask in HIGHER.into_iter().filter(|mask| known & mask != 0) {
            o.message(&encode::function_packet(loco, mask, on));
        }
    }

    fn apply(&mut self, now: Instant, r: Report, o: &mut Out) {
        match r {
            Report::Power(on) => {
                if self.power.replace(on) != Some(on) {
                    o.message(&encode::power(on));
                }
            }
            Report::EmergencyStop => {
                self.slots.values_mut().for_each(|s| s.speed = 0);
                o.message(&encode::emergency_stop());
            }
            Report::Sensor { address, occupied } => {
                if (1..=4096).contains(&address)
                    && self.sensors.insert(address, occupied) != Some(occupied)
                {
                    o.message(&sensor(address, occupied));
                }
            }
            Report::Switch { address, straight } => {
                let straight = straight != self.swapped;
                if (1..=2048).contains(&address)
                    && self.switches.insert(address, straight) != Some(straight)
                {
                    o.message(&encode::switch(address, straight, true));
                }
            }
            Report::Loco(state) => self.loco_reported(now, state, o),
            Report::UnknownLoco(loco) => {
                if self.acquiring.remove(&loco).is_some() {
                    o.message(&with_checksum(&[0xB4, 0x3F, 0]));
                }
            }
            Report::Cv { cv, result } => self.programmed(cv, result, o),
            Report::Turntable {
                table,
                position,
                moves,
            } => o.message(&encode::inner(Inner::Table {
                table,
                position,
                moves,
            })),
            Report::Name(n) => o.lines.push(format!("VERSION {n}")),
            Report::Notice(n) => o.lines.push(format!("NOTICE {n}")),
            Report::Locomotives(all) => {
                let all = serde_json::to_string(&all).expect("names are plain data");
                o.lines.push(format!("LOCOMOTIVES {all}"));
            }
        }
    }

    fn loco_reported(&mut self, now: Instant, state: LocoState, o: &mut Out) {
        if let Some((heard, known)) = self.acquiring.get_mut(&state.loco) {
            *heard = now;
            known.update(state);
            // an answer without the speed says only a part of what we want to know
            if state.speed.is_some() {
                let known = *known;
                self.acquiring.remove(&state.loco);
                self.give_slot(known, o);
            }
            return;
        }
        let found = self.slots.iter_mut().find(|s| s.1.loco == state.loco);
        let Some((&n, slot)) = found else { return };
        let ours = |t: Instant| now.saturating_duration_since(t) < OWN_ECHO;
        if slot.commanded.is_some_and(ours) {
            let mut l = slot.later.take().unwrap_or(state);
            l.update(state);
            slot.later = Some(l);
            return;
        }
        let speed = state.speed.unwrap_or(slot.speed);
        let forward = state.forward.unwrap_or(slot.forward);
        let functions = state.functions.map_or(slot.functions, |(mask, on)| {
            slot.functions & !mask | on & mask
        });
        // a stopped one is reported as 0 or 1
        if speed.max(1) != slot.speed.max(1) {
            o.message(&encode::speed(n, speed));
        }
        let mut changed = functions ^ slot.functions;
        if forward != slot.forward {
            // the same message has the direction
            changed |= F0_F4;
        }
        for z in encode::functions(n, state.loco, forward, functions, changed) {
            o.message(&z);
        }
        slot.speed = speed;
        slot.forward = forward;
        slot.functions = functions;
    }

    fn programmed(&mut self, cv: u16, result: Programmed, o: &mut Out) {
        let Some((asked, value, _)) = self.programming.filter(|p| p.0 == cv) else {
            return;
        };
        self.programming = None;
        let task = if value.is_some() { 0x6B } else { 0x2B };
        let (status, value) = match result {
            Programmed::Done(v) => (0, v),
            Programmed::Silence if value.is_some() => (0x02, 0),
            Programmed::Silence => (0x04, 0),
            Programmed::NoDecoder => (0x01, 0),
            Programmed::Unsupported => {
                return o.message(&with_checksum(&[0xB4, 0x6F, crate::loconet::UNSUPPORTED]));
            }
        };
        let n = asked - 1;
        o.message(&with_checksum(&[
            0xE7,
            0x0E,
            PROGRAMMER,
            task,
            status,
            0,
            0,
            0x04 | if self.power == Some(true) { 1 } else { 0 },
            (n >> 4 & 0x30 | n >> 7 & 1) as u8 | value >> 6 & 2,
            (n & 0x7F) as u8,
            value & 0x7F,
            0x7F,
            0x7F,
        ]));
    }

    /// Passes requests to the driver and remembers what to confirm afterwards.
    fn pass(
        &mut self,
        now: Instant,
        all: &[Request],
        message: &[u8],
        confirmed: bool,
        o: &mut Out,
    ) {
        self.last_owner += 1;
        self.origins.insert(self.last_owner, message.to_vec());
        self.station.outbox().owner = self.last_owner;
        let mut reports = vec![];
        for &r in all {
            self.station.request(now, r, &mut reports);
        }
        self.station.outbox().owner = 0;
        if confirmed {
            self.unconfirmed.push((self.last_owner, message.to_vec()));
        }
        for r in reports {
            self.apply(now, r, o);
        }
    }

    fn drive(&mut self, now: Instant, message: &[u8], o: &mut Out) {
        // F9-F28 come with the address of the decoder, not with a slot
        let higher = match decode(message) {
            Ok(Message::HigherFunctions {
                locomotive,
                mask,
                functions,
            }) => Some((locomotive, mask, functions)),
            _ => None,
        };
        let slot = match higher {
            Some((loco, ..)) => self.slots.values_mut().find(|s| s.loco == loco),
            None => self.slots.get_mut(&message[1]),
        };
        let Some(slot) = slot else {
            // a slot of a previous connection, nobody has it any more
            return confirm(message, o);
        };
        let (direction, functions) = (slot.forward, slot.functions);
        slot.commanded = Some(now);
        slot.later = None;
        slot.owned = true;
        match (message[0], higher) {
            (_, Some((_, mask, on))) => slot.functions = slot.functions & !mask | on,
            (0xA0, _) => slot.speed = message[2],
            (0xA1, _) => {
                let f = u32::from(message[2] >> 4 & 1 | (message[2] & 0x0F) << 1);
                slot.functions = slot.functions & !F0_F4 | f;
                slot.forward = message[2] & 0x20 == 0;
            }
            _ => slot.functions = slot.functions & !F5_F8 | u32::from(message[2] & 0x0F) << 5,
        }
        let loco = slot.loco;
        let mut all = vec![];
        if message[0] == 0xA0 || slot.forward != direction {
            all.push(Request::Drive {
                loco,
                speed: slot.speed,
                forward: slot.forward,
            });
        }
        if message[0] != 0xA0 && (slot.functions != functions || all.is_empty()) {
            all.push(Request::Functions {
                loco,
                on: slot.functions,
                changed: slot.functions ^ functions,
            });
        }
        self.pass(now, &all, message, true, o);
    }

    fn program(&mut self, now: Instant, b: &[u8], o: &mut Out) {
        let cv = (u16::from(b[8] & 0x30) << 4 | u16::from(b[8] & 1) << 7 | u16::from(b[9])) + 1;
        let value = b[10] | (b[8] & 2) << 6;
        let loco = u16::from(b[5]) << 7 | u16::from(b[6]);
        let (write, main) = (b[3] & 0x40 != 0, b[3] & 0x04 != 0);
        if self.programming.is_some() {
            // busy
            confirm(b, o);
            return o.message(&with_checksum(&[0xB4, 0x6F, 0]));
        }
        let r = match (write, main) {
            (true, true) => Request::WriteMain { loco, cv, value },
            (true, false) => Request::WriteCv(cv, value),
            (false, _) => Request::ReadCv(cv),
        };
        self.programming = Some((cv, write.then_some(value), now));
        confirm(b, o);
        // accepted; on the main track no result will come
        let status = if main { 0x40 } else { 1 };
        let refused = o.lines.len();
        self.pass(now, &[r], b, false, o);
        if main {
            // unless the driver has said that it can not do it
            if self.programming.take().is_some() {
                o.message(&with_checksum(&[0xB4, 0x6F, status]));
            }
        } else if self.programming.is_some() {
            let accepted = format!("RECEIVE {}", hex(&with_checksum(&[0xB4, 0x6F, status])));
            o.lines.insert(refused, accepted);
        }
    }

    /// Sends what may be sent and confirms what has been finished.
    fn settle(&mut self, now: Instant, o: &mut Out) {
        let mut reports = vec![];
        if let Some(p) = self.station.outbox().expired(now) {
            self.station.lost(&p, &mut reports);
        }
        for r in reports {
            self.apply(now, r, o);
        }
        while let Some(p) = self.station.outbox().next(now) {
            if let Some(origin) = self.origins.get(&p.owner) {
                let (origin, bytes) = (hex(origin), self.readable(&p.bytes));
                o.lines.push(format!("WIRE > {origin}|{bytes}"));
            }
            o.wire.push(p.bytes);
        }
        let outbox = self.station.outbox();
        let lost = std::mem::take(&mut outbox.lost);
        self.origins.retain(|owner, _| outbox.unfinished(*owner));
        let mut done = vec![];
        self.unconfirmed.retain(|(owner, message)| {
            if lost.contains(owner) {
                return false;
            }
            if outbox.unfinished(*owner) {
                return true;
            }
            done.push(message.clone());
            false
        });
        for message in done {
            let switch = message.first() == Some(&0xB0);
            match message.first() {
                // the command station reports these by itself
                Some(0x82 | 0x83) => o.lines.push("SENT OK".into()),
                Some(0xB0) if self.station.confirms_switches() => o.lines.push("SENT OK".into()),
                _ => confirm(&message, o),
            }
            if switch && !self.station.confirms_switches() {
                let address = (u16::from(message[1]) | u16::from(message[2] & 0x0F) << 7) + 1;
                self.switches.insert(address, message[2] & 0x20 != 0);
            }
        }
    }

    fn readable(&self, b: &[u8]) -> String {
        match self.station.is_text() {
            true => String::from_utf8_lossy(b).trim().replace(['\r', '\n'], " "),
            false => hex(b),
        }
    }
}

/// The echo and the confirmation, as LbServer sends them.
fn confirm(message: &[u8], o: &mut Out) {
    o.message(message);
    o.lines.push("SENT OK".into());
}

pub(crate) fn sensor(address: u16, occupied: bool) -> Vec<u8> {
    let n = address - 1;
    let high = (n >> 8) as u8 & 0x0F | if n & 1 != 0 { 0x20 } else { 0 };
    with_checksum(&[
        0xB2,
        (n >> 1 & 0x7F) as u8,
        high | if occupied { 0x10 } else { 0 } | 0x40,
    ])
}

#[cfg(test)]
pub(crate) fn sensor_line(address: u16, occupied: bool) -> String {
    format!("RECEIVE {}", hex(&sensor(address, occupied)))
}

impl Protocol for Bridge {
    fn start(&mut self, now: Instant, o: &mut Out) {
        self.station.outbox().clear();
        self.unconfirmed.clear();
        self.origins.clear();
        self.acquiring.clear();
        self.programming = None;
        self.power = None;
        self.sensors.clear();
        self.switches.clear();
        self.station.start(now);
        self.settle(now, o);
    }

    fn command(&mut self, now: Instant, b: &[u8], o: &mut Out) {
        match (b[0], b.len()) {
            (0x82 | 0x83, 2) => self.pass(now, &[Request::Power(b[0] == 0x83)], b, true, o),
            (0x85, 2) => {
                self.slots.values_mut().for_each(|s| s.speed = 1);
                self.pass(now, &[Request::EmergencyStop], b, true, o);
            }
            (0xA0..=0xA2, 4) | (0xED, 11) => self.drive(now, b, o),
            // the query of all sensors consists of eight messages, one is enough here
            (0xB0, 4) if b[1] >= 0x78 && b[2] & 0x0F == 7 => {
                confirm(b, o);
                if (b[1], b[2]) == (0x78, 0x27) {
                    self.sensors.clear();
                    self.pass(now, &[Request::QuerySensors], b, false, o);
                }
            }
            (0xB0, 4) => {
                let address = (u16::from(b[1]) | u16::from(b[2] & 0x0F) << 7) + 1;
                let (straight, active) = (b[2] & 0x20 != 0, b[2] & 0x10 != 0);
                if active {
                    // its confirmation has to get through even if nothing changes
                    self.switches.remove(&address);
                }
                let r = Request::Switch {
                    address,
                    straight: straight != self.swapped,
                    active,
                };
                self.pass(now, &[r], b, true, o);
            }
            (0xBF, 4) => {
                confirm(b, o);
                let loco = u16::from(b[1]) << 7 | u16::from(b[2]);
                let state = LocoState {
                    loco,
                    ..LocoState::default()
                };
                if self.acquiring.insert(loco, (now, state)).is_none() {
                    self.pass(now, &[Request::Acquire(loco)], b, false, o);
                }
            }
            (0xBA, 4) if b[1] == b[2] => {
                confirm(b, o);
                if let Some(s) = self.slots.get_mut(&b[1]) {
                    s.owned = true;
                }
                let status = if self.slots.contains_key(&b[1]) {
                    0x33
                } else {
                    0x03
                };
                o.message(&self.slot_message(b[1], status));
            }
            (0xB5, 4) if b[2] & 0x30 != 0x30 => {
                let loco = self.slots.get_mut(&b[1]).map(|s| {
                    s.owned = false;
                    s.loco
                });
                match loco {
                    Some(loco) => self.pass(now, &[Request::Release(loco)], b, true, o),
                    None => confirm(b, o),
                }
            }
            (0xBB, 4) => {
                confirm(b, o);
                if b[1] == 0 && self.power.is_none() {
                    self.pass(now, &[Request::QueryPower], b, false, o);
                } else {
                    o.message(&self.slot_message(b[1], 0));
                }
            }
            (0xEF, 14) if b[2] == PROGRAMMER => self.program(now, b, o),
            _ => match encode::read_inner(b) {
                Some(what) => self.pass(now, &[Request::Inner(what)], b, true, o),
                None => confirm(b, o),
            },
        }
        self.settle(now, o);
    }

    fn receive(&mut self, now: Instant, data: &[u8], o: &mut Out) {
        let mut reports = vec![];
        o.heard |= self.station.receive(now, data, &mut reports);
        let before = o.lines.len();
        for r in reports {
            self.apply(now, r, o);
        }
        if o.lines.len() > before {
            let bytes = self.readable(data);
            o.lines.insert(before, format!("WIRE < {bytes}"));
            o.lines.push("WIRE .".into());
        }
        self.settle(now, o);
    }

    fn tick(&mut self, now: Instant, o: &mut Out) {
        self.station.poll(now);
        let late = |t: Instant| now.saturating_duration_since(t) > PROGRAMMING;
        if let Some((cv, ..)) = self.programming.filter(|p| late(p.2)) {
            self.programmed(cv, Programmed::Silence, o);
        }
        // nobody has said who controls the locomotive, so probably no one
        let silent: Vec<LocoState> = self
            .acquiring
            .values()
            .filter(|a| now.saturating_duration_since(a.0) > WHO_CONTROLS)
            .map(|a| a.1)
            .collect();
        for state in silent {
            self.acquiring.remove(&state.loco);
            self.give_slot(state, o);
        }
        let ready: Vec<LocoState> = self
            .slots
            .values_mut()
            .filter(|s| {
                s.commanded
                    .is_none_or(|t| now.saturating_duration_since(t) >= OWN_ECHO)
            })
            .filter_map(|s| s.later.take())
            .collect();
        for state in ready {
            self.loco_reported(now, state, o);
        }
        self.settle(now, o);
    }

    fn closed(&mut self) {
        self.station.outbox().clear();
    }

    fn follow(&mut self, plan: &Settings) {
        self.station.sensors(&plan.sensors);
        self.station.motorola(plan.motorola);
        self.swapped = plan.swapped;
    }

    fn patience(&self) -> Option<Duration> {
        Some(Duration::from_secs(8))
    }
}

#[cfg(test)]
mod tests {
    use super::emulators::{emulator, EMULATED};
    use super::*;
    use crate::simulator::World;

    fn at(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    /// Packets sent for one message of the program, without any answers.
    fn wire(system: System, message: &[u8], swapped: bool) -> Vec<Vec<u8>> {
        let mut p = protocol(system, Some(57_600));
        let now = Instant::now();
        let settings = Settings {
            sensors: vec![],
            swapped,
            motorola: false,
        };
        p.follow(&settings);
        let mut o = Out::default();
        p.command(now, message, &mut o);
        o.wire
    }

    /// Without commands only questions go out, whatever happens.
    #[test]
    fn listening_only_asks() {
        for (system, loconet) in EMULATED {
            let start = Instant::now();
            let mut w = World::new(&crate::plan::Plan::test());
            let mut e = emulator(system, loconet);
            let mut p = protocol(system, None);
            let settings = Settings {
                sensors: (1..=40).collect(),
                swapped: false,
                motorola: false,
            };
            p.follow(&settings);
            let mut o = Out::default();
            p.start(start, &mut o);
            let mut sent = vec![];
            for step in 1..60 * 50 {
                // the command station is silent for some time
                let silent = (1000..1500).contains(&step);
                while !o.wire.is_empty() {
                    for b in std::mem::take(&mut o.wire) {
                        for answer in e.hear(&mut w, &b) {
                            if !silent {
                                p.receive(at(start, step * 20), &answer, &mut o);
                            }
                        }
                        sent.push(b);
                    }
                }
                p.tick(at(start, step * 20), &mut o);
            }
            assert!(sent.len() > 10, "{system:?}");
            for b in sent {
                let text = String::from_utf8_lossy(&b);
                let asks = match system {
                    System::Z21 => match (b[2], &b[4..]) {
                        (0x10 | 0x1A | 0x50 | 0x81 | 0xA4, _) => true,
                        (_, d) => d == [0x21, 0x24, 0x05],
                    },
                    System::XpressNetTcp => {
                        matches!(b[2..], [0x21, 0x21 | 0x24, _] | [0x42, _, 0x80 | 0x81, _])
                    }
                    System::DccExTcp => ["<s>\n", "<Q>\n", "<#>\n", "<=>\n"].contains(&&*text),
                    System::NceSerial => matches!(b[..], [0xAA] | [0x9B, _]),
                    System::Ecos => {
                        text.starts_with("get(")
                            || text.starts_with("queryObjects(")
                            || text.starts_with("request(") && text.ends_with(", view)\n")
                    }
                    // a ping, or the state of one contact
                    _ => matches!((b[1], b[4]), (0x30, 0) | (0x22, 4)),
                };
                assert!(asks, "{system:?} sends {b:02X?} {text}");
            }
        }
        // LocoNet reports everything by itself
        for system in [System::LocoNetTcp, System::LocoNetSerial] {
            let (now, mut p) = (Instant::now(), protocol(system, None));
            let mut o = Out::default();
            p.start(now, &mut o);
            (0..1000).for_each(|i| p.tick(at(now, i * 20), &mut o));
            assert!(o.wire.is_empty());
        }
    }

    /// The Z21 leaves an output under current until it is told to turn it off.
    #[test]
    fn a_lost_connection_ends_the_pulse_of_z21() {
        let start = Instant::now();
        let mut w = World::new(&crate::plan::Plan::test());
        let mut e = emulator(System::Z21, false);
        let mut p = protocol(System::Z21, None);
        let mut o = Out::default();
        p.start(start, &mut o);
        p.command(start, &encode::switch(21, false, true), &mut o);
        let mut hear = |o: &mut Out| -> Vec<String> {
            let sent = std::mem::take(&mut o.wire);
            for b in &sent {
                e.hear(&mut w, b);
            }
            sent.iter().map(|b| hex(b)).collect()
        };
        assert!(hear(&mut o).contains(&"09 00 40 00 53 00 14 89 CE".into()));
        p.closed();
        p.start(at(start, 1000), &mut o);
        assert!(hear(&mut o).contains(&"09 00 40 00 53 00 14 81 C6".into()));
        // and the next one can follow
        p.command(at(start, 1100), &encode::switch(22, true, true), &mut o);
        p.tick(at(start, 1200), &mut o);
        assert!(hear(&mut o).contains(&"09 00 40 00 53 00 15 88 CE".into()));
    }

    /// Bytes on the wire as in the documentation of each system.
    #[test]
    fn bytes_on_the_wire() {
        let switch = |straight| encode::switch(21, straight, true);
        let hexes = |system, message: &[u8], swapped| -> Vec<String> {
            let all = wire(system, message, swapped);
            all.iter().map(|b| hex(b)).collect()
        };
        for (straight, swapped, bytes) in [
            (true, false, "09 00 40 00 53 00 14 88 CF"),
            (false, false, "09 00 40 00 53 00 14 89 CE"),
            (true, true, "09 00 40 00 53 00 14 89 CE"),
        ] {
            assert_eq!(hexes(System::Z21, &switch(straight), swapped)[0], bytes);
        }
        let lenz = System::XpressNetSerial;
        assert_eq!(hexes(lenz, &switch(true), false), ["FF FE 52 05 88 DF"]);
        assert_eq!(hexes(lenz, &switch(false), true), ["FF FE 52 05 88 DF"]);
        assert_eq!(
            hexes(System::NceSerial, &switch(false), false),
            ["AD 00 15 04 00"]
        );
        assert_eq!(
            hexes(System::Marklin, &switch(true), false),
            ["00 16 03 00 06 00 00 38 14 01 01 00 00"]
        );
        let text = |system, message: &[u8]| -> Vec<String> {
            let all = wire(system, message, false).into_iter();
            all.map(|b| String::from_utf8(b).unwrap()).collect()
        };
        assert_eq!(text(System::DccExTcp, &switch(false)), ["<a 6 0 1>\n"]);
        assert_eq!(
            text(System::Ecos, &switch(true)),
            ["set(11, switch[DCC21g])\n"]
        );
        for on in [true, false] {
            let n = u8::from(on);
            let m = encode::power(on);
            assert_eq!(
                hexes(System::Z21, &m, false),
                [format!("07 00 40 00 21 8{n} A{}", 1 - n)]
            );
            assert_eq!(
                hexes(lenz, &m, false),
                [format!("FF FE 21 8{n} A{}", 1 - n)]
            );
            assert_eq!(text(System::DccExTcp, &m), [format!("<{n}>\n")]);
        }
        let stop = encode::emergency_stop();
        assert_eq!(hexes(System::Z21, &stop, false), ["06 00 40 00 80 80"]);
        assert_eq!(hexes(lenz, &stop, false), ["FF FE 80 80"]);
        assert_eq!(text(System::DccExTcp, &stop), ["<!>\n"]);
        assert_eq!(text(System::Ecos, &stop), ["set(1, stop)\n"]);
        assert_eq!(
            hexes(System::Marklin, &stop, false),
            ["00 00 03 00 05 00 00 00 00 02 00 00 00"]
        );
    }

    #[test]
    fn addresses_of_stations() {
        let z21 = System::Z21;
        assert_eq!(z21.complete(" 10.0.0.5 ").unwrap(), "10.0.0.5:21105");
        assert_eq!(z21.complete("dr5000.local:1").unwrap(), "dr5000.local:1");
        let nce = System::NceSerial;
        assert_eq!(nce.complete("COM3").unwrap(), "COM3@9600");
        assert_eq!(nce.complete("/dev/a@19200").unwrap(), "/dev/a@19200");
        for bad in ["", "-x", "a b", "a:b", "/dev/cu.usb"] {
            assert!(z21.complete(bad).is_err(), "{bad}");
        }
        for bad in ["", "-x", "10.0.0.5", "10.0.0.5:1", "/dev/a@x"] {
            assert!(nce.complete(bad).is_err(), "{bad}");
        }
        for i in SYSTEMS {
            assert_eq!(System::from_id(i.id), Some(i.system));
        }
    }
}
