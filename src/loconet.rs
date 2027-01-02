//! LocoNet messages: checks length and checksum, turns bytes into meaning.

use crate::lang::pick;
use crate::tr;
use crate::vehicle_address::shown;
use std::fmt;

/// Slot of the command station that programs decoders.
pub const PROGRAMMER: u8 = 124;
/// The last function of a decoder that can be switched.
pub const LAST_FUNCTION: u8 = 28;
/// Functions that LocoNet has in one message; bit N = function N.
pub const F0_F4: u32 = 0x1F;
pub const F5_F8: u32 = 0x1E0;
/// The higher ones are not in a slot. They go to the decoder as a packet with its address.
pub const F9_F12: u32 = 0x1E00;
pub const F13_F20: u32 = 0x1F_E000;
pub const F21_F28: u32 = 0x1FE0_0000;
pub const ALL_FUNCTIONS: u32 = 0x1FFF_FFFF;
pub const HIGHER: [u32; 3] = [F9_F12, F13_F20, F21_F28];
/// As they go to the decoder: every group has a packet of its own.
pub const GROUPS: [u32; 5] = [F0_F4, F5_F8, F9_F12, F13_F20, F21_F28];
/// Answer of our own bridge to other systems: the command station can not program.
pub const UNSUPPORTED: u8 = 0x7E;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Power(bool),
    /// Emergency stop of all locomotives (OPC_IDLE).
    EmergencyStop,
    Sensor {
        address: u16,
        occupied: bool,
    },
    /// Command for a switch or a signal; `active` = false ends the pulse.
    Switch {
        address: u16,
        straight: bool,
        active: bool,
    },
    Speed {
        slot: u8,
        speed: u8,
    },
    DirectionFunctions {
        slot: u8,
        forward: bool,
        functions: u8,
    },
    Functions5To8 {
        slot: u8,
        functions: u8,
    },
    /// Functions in a packet for the decoder; `mask` is one of `GROUPS`. Commands use it
    /// only for F9-F28, but every group is repeated this way.
    HigherFunctions {
        locomotive: u16,
        mask: u32,
        /// bit N = function N
        functions: u32,
    },
    /// Contents of a slot; `in_use` = somebody controls the locomotive.
    Slot {
        slot: u8,
        locomotive: u16,
        speed: u8,
        forward: bool,
        /// bit N = function N (F0-F8)
        functions: u16,
        /// first status byte of the slot
        stat: u8,
        in_use: bool,
    },
    /// Locomotive identified in a section (transponding or a RailCom detector).
    Locomotive {
        section: u16,
        locomotive: u16,
        present: bool,
    },
    /// The command station answers a command; `opcode` comes without its top bit.
    Answer {
        opcode: u8,
        status: u8,
    },
    /// Result of a programming task; `status` 0 = success.
    Programming {
        cv: u16,
        value: u8,
        status: u8,
    },
    Other {
        name: &'static str,
        bytes: Vec<u8>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageError {
    Empty,
    NotAnOpcode(u8),
    Length { expected: usize, got: usize },
    ByteOutOfRange(u8),
    Checksum,
}

impl fmt::Display for MessageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MessageError::Empty => {
                f.write_str(&tr!("empty message", "prázdná zpráva", "leere Meldung"))
            }
            MessageError::NotAnOpcode(b) => f.write_str(&tr!(
                "{b:02X} does not begin a message",
                "{b:02X} není začátek zprávy",
                "{b:02X} ist kein Anfang einer Meldung"
            )),
            MessageError::Length { expected, got } => f.write_str(&tr!(
                "length {got} instead of {expected}",
                "délka {got}, má být {expected}",
                "Länge {got} statt {expected}"
            )),
            MessageError::ByteOutOfRange(b) => f.write_str(&tr!(
                "invalid byte {b:02X}",
                "neplatný bajt {b:02X}",
                "ungültiges Byte {b:02X}"
            )),
            MessageError::Checksum => f.write_str(&tr!(
                "wrong checksum",
                "nesedí kontrolní součet",
                "falsche Prüfsumme"
            )),
        }
    }
}

/// Length of the whole message including the checksum, given by the opcode.
pub(crate) fn length(b: &[u8]) -> Option<usize> {
    match b.first()? & 0x60 {
        0x00 => Some(2),
        0x20 => Some(4),
        0x40 => Some(6),
        _ => b.get(1).map(|&d| if d == 0 { 128 } else { d as usize }),
    }
}

fn verify(b: &[u8]) -> Result<(), MessageError> {
    let &first = b.first().ok_or(MessageError::Empty)?;
    if first & 0x80 == 0 {
        return Err(MessageError::NotAnOpcode(first));
    }
    let expected = length(b).unwrap_or(3);
    if b.len() != expected || expected < 2 {
        return Err(MessageError::Length {
            expected,
            got: b.len(),
        });
    }
    if let Some(&x) = b[1..].iter().find(|&&x| x & 0x80 != 0) {
        return Err(MessageError::ByteOutOfRange(x));
    }
    if b.iter().fold(0, |a, x| a ^ x) != 0xFF {
        return Err(MessageError::Checksum);
    }
    Ok(())
}

fn switch_address(a: u8, b: u8) -> u16 {
    (u16::from(a) | u16::from(b & 0x0F) << 7) + 1
}

/// F9-F28 from a DCC packet that a throttle sends through the command station.
fn higher_functions(b: &[u8]) -> Option<Message> {
    let bytes = usize::from(b[3] >> 4 & 7);
    let packet = b[5..10].iter().enumerate();
    let packet: Vec<u8> = packet.map(|(i, x)| x | (b[4] >> i & 1) << 7).collect();
    let (locomotive, rest) = match *packet.get(..bytes)? {
        [a @ 1..=127, ref rest @ ..] => (a.into(), rest),
        // real long addresses end at E7, above are those of `vehicle_address`
        [high @ 0xC0..=0xFE, low, ref rest @ ..] => (u16::from_be_bytes([high & 0x3F, low]), rest),
        _ => return None,
    };
    let (mask, functions) = match *rest {
        [x] if x & 0xE0 == 0x80 => (F0_F4, u32::from(x >> 4 & 1 | (x & 0x0F) << 1)),
        [x] if x & 0xF0 == 0xB0 => (F5_F8, u32::from(x & 0x0F) << 5),
        [x] if x & 0xF0 == 0xA0 => (F9_F12, u32::from(x & 0x0F) << 9),
        [0xDE, x] => (F13_F20, u32::from(x) << 13),
        [0xDF, x] => (F21_F28, u32::from(x) << 21),
        _ => return None,
    };
    Some(Message::HigherFunctions {
        locomotive,
        mask,
        functions,
    })
}

pub fn decode(b: &[u8]) -> Result<Message, MessageError> {
    verify(b)?;
    let other = |name| Message::Other {
        name,
        bytes: b.to_vec(),
    };
    Ok(match b[0] {
        0x81 => other(pick(
            "command station busy",
            "centrála zaneprázdněna",
            "Zentrale belegt",
        )),
        0x82 => Message::Power(false),
        0x83 => Message::Power(true),
        0x85 => Message::EmergencyStop,
        0xA0 => Message::Speed {
            slot: b[1],
            speed: b[2],
        },
        0xA1 => Message::DirectionFunctions {
            slot: b[1],
            forward: b[2] & 0x20 == 0,
            // F0 is bit 4, F1-F4 are bits 0-3; the result has bit N = function N
            functions: (b[2] >> 4 & 1) | (b[2] & 0x0F) << 1,
        },
        0xA2 => Message::Functions5To8 {
            slot: b[1],
            functions: b[2] & 0x0F,
        },
        0xB0 | 0xBD => Message::Switch {
            address: switch_address(b[1], b[2]),
            straight: b[2] & 0x20 != 0,
            active: b[2] & 0x10 != 0,
        },
        0xB1 => other(pick("switch report", "hlášení výhybky", "Weichenmeldung")),
        0xB2 => Message::Sensor {
            address: ((u16::from(b[1]) | u16::from(b[2] & 0x0F) << 7) << 1
                | u16::from(b[2] >> 5 & 1))
                + 1,
            occupied: b[2] & 0x10 != 0,
        },
        0xB4 => Message::Answer {
            opcode: b[1],
            status: b[2],
        },
        0xB5 => other(pick("slot state", "stav slotu", "Slotzustand")),
        0xBA => other(pick("slot move", "přesun slotu", "Slotverschiebung")),
        0xBB => other(pick("slot request", "dotaz na slot", "Slotanfrage")),
        0xBC => other(pick("switch request", "dotaz na výhybku", "Weichenbefehl")),
        0xBF => other(pick(
            "locomotive request",
            "dotaz na lokomotivu",
            "Lokanfrage",
        )),
        0xD0 if b[1] & 0x40 == 0 => Message::Locomotive {
            section: (u16::from(b[1] & 0x1F) << 7 | u16::from(b[2])) + 1,
            locomotive: if b[3] == 0x7D {
                u16::from(b[4])
            } else {
                u16::from(b[3]) << 7 | u16::from(b[4])
            },
            present: b[1] & 0x20 != 0,
        },
        0xD0 => other(pick("detector report", "hlášení detektoru", "Rückmeldung")),
        // EF with the same slot is only an echo of the request
        0xE7 if b.len() == 14 && b[2] == PROGRAMMER => Message::Programming {
            cv: (u16::from(b[8] & 0x30) << 4 | u16::from(b[8] & 1) << 7 | u16::from(b[9])) + 1,
            value: b[10] | (b[8] & 2) << 6,
            status: b[4],
        },
        // Slots 1-119 belong to locomotives, higher ones to the system (clock, programming)
        0xE7 | 0xEF if b.len() == 14 && (1..120).contains(&b[2]) => Message::Slot {
            slot: b[2],
            // 0x7F in the high part marks an alias of a short address
            locomotive: if b[9] == 0x7F {
                u16::from(b[4])
            } else {
                u16::from(b[9]) << 7 | u16::from(b[4])
            },
            speed: b[5],
            forward: b[6] & 0x20 == 0,
            functions: u16::from((b[6] >> 4 & 1) | (b[6] & 0x0F) << 1)
                | u16::from(b[10] & 0x0F) << 5,
            stat: b[3],
            in_use: b[3] & 0x30 == 0x30,
        },
        0xE7 | 0xEF => other(pick("system slot", "systémový slot", "Systemslot")),
        0xE5 if crate::encode::read_peer(b).is_some() => other(pick(
            "search for another Hradlo",
            "hledání jiného Hradla",
            "Suche nach einem anderen Hradlo",
        )),
        0xE5 => other(pick(
            "peer transfer",
            "přenos mezi zařízeními",
            "Datenübertragung",
        )),
        0xED => match b.len() == 11 && b[2] == 0x7F {
            true => higher_functions(b),
            false => None,
        }
        .unwrap_or_else(|| {
            other(pick(
                "direct DCC packet",
                "přímý DCC paket",
                "direktes DCC-Paket",
            ))
        }),
        _ => other(pick("unknown", "neznámá", "unbekannt")),
    })
}

impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let direction = |v: &bool| {
            if *v {
                pick("forward", "vpřed", "vorwärts")
            } else {
                pick("backward", "vzad", "rückwärts")
            }
        };
        match self {
            Message::Power(true) => f.write_str(&tr!(
                "track power on",
                "napájení zapnuto",
                "Gleisspannung ein"
            )),
            Message::Power(false) => f.write_str(&tr!(
                "track power off",
                "napájení vypnuto",
                "Gleisspannung aus"
            )),
            Message::EmergencyStop => {
                f.write_str(&tr!("emergency stop", "nouzové zastavení", "Nothalt"))
            }
            Message::Sensor { address, occupied } => {
                write!(
                    f,
                    "LS{address} {}",
                    if *occupied {
                        pick("occupied", "obsazeno", "besetzt")
                    } else {
                        pick("free", "volno", "frei")
                    }
                )
            }
            Message::Switch {
                address,
                straight,
                active,
            } => write!(
                f,
                "LT{address} {}{}",
                if *straight {
                    pick("straight", "přímo", "gerade")
                } else {
                    pick("diverging", "odbočkou", "abzweigend")
                },
                if *active {
                    ""
                } else {
                    pick(
                        ", end of the pulse",
                        ", konec impulzu",
                        ", Ende des Impulses",
                    )
                }
            ),
            Message::Speed { slot, speed: 1 } => f.write_str(&tr!(
                "slot {slot}: emergency stop",
                "slot {slot}: nouzově stát",
                "Slot {slot}: Nothalt"
            )),
            Message::Speed { slot, speed } => f.write_str(&tr!(
                "slot {slot}: speed {speed}",
                "slot {slot}: rychlost {speed}",
                "Slot {slot}: Geschwindigkeit {speed}"
            )),
            Message::DirectionFunctions {
                slot,
                forward,
                functions,
            } => {
                write!(
                    f,
                    "slot {slot}: {}, F0–F4 {functions:05b}",
                    direction(forward)
                )
            }
            Message::Functions5To8 { slot, functions } => {
                write!(f, "slot {slot}: F5–F8 {functions:04b}")
            }
            Message::HigherFunctions {
                locomotive,
                mask,
                functions,
            } => {
                let (first, count) = (mask.trailing_zeros(), mask.count_ones());
                let (last, width) = (first + count - 1, count as usize);
                let (bits, locomotive) = (functions >> first, shown(*locomotive));
                f.write_str(&tr!(
                    "locomotive {locomotive}: F{first}–F{last} {bits:0width$b}",
                    "lokomotiva {locomotive}: F{first}–F{last} {bits:0width$b}",
                    "Lok {locomotive}: F{first}–F{last} {bits:0width$b}"
                ))
            }
            Message::Slot {
                slot,
                locomotive,
                speed,
                forward,
                in_use,
                ..
            } => f.write_str(&tr!(
                "slot {slot}: locomotive {}, speed {speed}, {}{}",
                "slot {slot}: lokomotiva {}, rychlost {speed}, {}{}",
                "Slot {slot}: Lok {}, Geschwindigkeit {speed}, {}{}",
                shown(*locomotive),
                direction(forward),
                if *in_use {
                    ""
                } else {
                    pick(", not in use", ", nepoužitý", ", unbenutzt")
                }
            )),
            Message::Locomotive {
                section,
                locomotive,
                present,
            } => f.write_str(&tr!(
                "section {section}: locomotive {locomotive} {}",
                "úsek {section}: lokomotiva {locomotive} {}",
                "Abschnitt {section}: Lok {locomotive} {}",
                if *present {
                    pick("arrived", "přijela", "angekommen")
                } else {
                    pick("left", "odjela", "abgefahren")
                }
            )),
            Message::Answer { opcode, status } => f.write_str(&tr!(
                "answer to {:02X}: {status:02X}",
                "odpověď na {:02X}: {status:02X}",
                "Antwort auf {:02X}: {status:02X}",
                opcode | 0x80
            )),
            Message::Programming {
                cv,
                value,
                status: 0,
            } => f.write_str(&tr!(
                "programming: CV{cv} = {value}",
                "programování: CV{cv} = {value}",
                "Programmierung: CV{cv} = {value}"
            )),
            Message::Programming { cv, status, .. } => f.write_str(&tr!(
                "programming: CV{cv}, error {status:02X}",
                "programování: CV{cv}, chyba {status:02X}",
                "Programmierung: CV{cv}, Fehler {status:02X}"
            )),
            Message::Other { name, bytes } => {
                write!(f, "{name}:")?;
                bytes.iter().try_for_each(|b| write!(f, " {b:02X}"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checksummed(b: &[u8]) -> Vec<u8> {
        let mut v = b.to_vec();
        v.push(b.iter().fold(0xFF, |a, x| a ^ x));
        v
    }

    #[test]
    fn sensors_of_all_addresses() {
        for address in 1..=4096u16 {
            let n = address - 1;
            let b = checksummed(&[
                0xB2,
                (n >> 1 & 0x7F) as u8,
                (n >> 8) as u8 | if n & 1 == 1 { 0x20 } else { 0 } | 0x50,
            ]);
            assert_eq!(
                decode(&b),
                Ok(Message::Sensor {
                    address,
                    occupied: true
                })
            );
        }
    }

    #[test]
    fn known_message_of_sensor_32() {
        // n = 31: IN1 = 15, bit I = 1
        assert_eq!(
            decode(&[0xB2, 0x0F, 0x70, 0x32]),
            Ok(Message::Sensor {
                address: 32,
                occupied: true
            })
        );
        assert_eq!(
            decode(&[0xB2, 0x0F, 0x60, 0x22]),
            Ok(Message::Sensor {
                address: 32,
                occupied: false
            })
        );
    }

    #[test]
    fn switches() {
        // LT200: n = 199 = 0x47 + 1 * 128
        assert_eq!(
            decode(&checksummed(&[0xB0, 0x47, 0x31])),
            Ok(Message::Switch {
                address: 200,
                straight: true,
                active: true
            })
        );
    }

    #[test]
    fn slot_with_short_and_long_address() {
        let slot = |addr, addr2| {
            decode(&checksummed(&[
                0xE7, 0x0E, 3, 0x33, addr, 40, 0x20, 7, 0, addr2, 0, 0, 0,
            ]))
        };
        let expected = |locomotive| {
            Ok(Message::Slot {
                slot: 3,
                locomotive,
                speed: 40,
                forward: false,
                functions: 0,
                stat: 0x33,
                in_use: true,
            })
        };
        assert_eq!(slot(11, 0), expected(11));
        assert_eq!(slot(11, 0x7F), expected(11));
        assert_eq!(slot(0x34, 0x0A), expected(0x0A * 128 + 0x34));
    }

    #[test]
    fn functions_f0_and_f1() {
        assert_eq!(
            decode(&checksummed(&[0xA1, 5, 0x11])),
            Ok(Message::DirectionFunctions {
                slot: 5,
                forward: true,
                functions: 0b00011
            })
        );
    }

    #[test]
    fn locomotive_in_section() {
        assert_eq!(
            decode(&checksummed(&[0xD0, 0x20, 4, 0x7D, 16])),
            Ok(Message::Locomotive {
                section: 5,
                locomotive: 16,
                present: true
            })
        );
    }

    #[test]
    fn invalid_messages() {
        assert_eq!(decode(&[]), Err(MessageError::Empty));
        assert_eq!(decode(&[0x12, 0x34]), Err(MessageError::NotAnOpcode(0x12)));
        assert_eq!(
            decode(&[0xB2, 0x0F]),
            Err(MessageError::Length {
                expected: 4,
                got: 2
            })
        );
        assert_eq!(
            decode(&[0xB2, 0x0F, 0x70, 0x33]),
            Err(MessageError::Checksum)
        );
        assert_eq!(
            decode(&[0xB2, 0x8F, 0x70, 0xB2]),
            Err(MessageError::ByteOutOfRange(0x8F))
        );
    }

    #[test]
    fn random_bytes_never_panic() {
        let mut x = 0x2545_F491_4F6C_DD1Du64;
        for _ in 0..200_000 {
            let mut b = Vec::new();
            for _ in 0..(x % 17) {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                b.push((x >> 24) as u8);
            }
            // half of them with a valid checksum, so that they get as far as decoding
            if x & 1 == 0 && !b.is_empty() {
                b[0] |= 0x80;
                b[1..].iter_mut().for_each(|v| *v &= 0x7F);
                b = checksummed(&b);
            }
            let _ = decode(&b).map(|z| z.to_string());
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
        }
    }
}
