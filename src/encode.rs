//! Composes the LocoNet messages the program sends.

use crate::loconet::{F0_F4, F13_F20, F5_F8, F9_F12, HIGHER, PROGRAMMER};

pub fn with_checksum(b: &[u8]) -> Vec<u8> {
    let mut v = b.to_vec();
    v.push(b.iter().fold(0xFF, |a, x| a ^ x));
    v
}

pub fn power(on: bool) -> Vec<u8> {
    with_checksum(&[if on { 0x83 } else { 0x82 }])
}

pub fn emergency_stop() -> Vec<u8> {
    with_checksum(&[0x85])
}

/// Speed as coded in LocoNet: 0 stop, 1 emergency stop, 2-127 driving.
pub fn speed(slot: u8, r: u8) -> Vec<u8> {
    with_checksum(&[0xA0, slot, r & 0x7F])
}

pub fn direction_f0_f4(slot: u8, forward: bool, functions: u32) -> Vec<u8> {
    let f = (functions as u8 & 1) << 4 | (functions >> 1) as u8 & 0x0F;
    with_checksum(&[0xA1, slot, f | if forward { 0 } else { 0x20 }])
}

pub fn f5_f8(slot: u8, functions: u32) -> Vec<u8> {
    with_checksum(&[0xA2, slot, (functions >> 5) as u8 & 0x0F])
}

/// One group of functions (`mask` is one of `GROUPS`) as a DCC packet that the command
/// station sends four times. The bytes are the same as those sent by JMRI.
pub fn function_packet(locomotive: u16, mask: u32, functions: u32) -> Vec<u8> {
    let mut packet = match locomotive {
        0..=127 => vec![locomotive as u8],
        _ => vec![0xC0 | (locomotive >> 8) as u8, locomotive as u8],
    };
    match mask {
        F0_F4 => packet.push(0x80 | (functions as u8 & 1) << 4 | (functions >> 1) as u8 & 0x0F),
        F5_F8 => packet.push(0xB0 | (functions >> 5) as u8 & 0x0F),
        F9_F12 => packet.push(0xA0 | (functions >> 9) as u8 & 0x0F),
        F13_F20 => packet.extend([0xDE, (functions >> 13) as u8]),
        _ => packet.extend([0xDF, (functions >> 21) as u8]),
    }
    let mut b = vec![0xED, 0x0B, 0x7F, (packet.len() as u8) << 4 | 3, 0];
    for (i, x) in packet.iter().enumerate() {
        b[4] |= (x >> 7) << i;
        b.push(x & 0x7F);
    }
    b.resize(10, 0);
    with_checksum(&b)
}

/// All messages needed when the functions in `changed` are to be as in `functions`.
pub fn functions(
    slot: u8,
    locomotive: u16,
    forward: bool,
    functions: u32,
    changed: u32,
) -> Vec<Vec<u8>> {
    let mut all = vec![];
    if changed & F0_F4 != 0 {
        all.push(direction_f0_f4(slot, forward, functions));
    }
    if changed & F5_F8 != 0 {
        all.push(f5_f8(slot, functions));
    }
    let higher = HIGHER.into_iter().filter(|mask| changed & mask != 0);
    all.extend(higher.map(|mask| function_packet(locomotive, mask, functions)));
    all
}

pub fn switch(address: u16, straight: bool, active: bool) -> Vec<u8> {
    let n = address - 1;
    let mut b = (n >> 7) as u8 & 0x0F;
    b |= if straight { 0x20 } else { 0 } | if active { 0x10 } else { 0 };
    with_checksum(&[0xB0, (n & 0x7F) as u8, b])
}

pub fn request_locomotive(address: u16) -> Vec<u8> {
    with_checksum(&[0xBF, (address >> 7) as u8 & 0x7F, (address & 0x7F) as u8])
}

/// NULL MOVE: takes control of the slot.
pub fn acquire_slot(slot: u8) -> Vec<u8> {
    with_checksum(&[0xBA, slot, slot])
}

/// Gives up the slot (status "common"); the decoder type in the low bits stays.
pub fn release_slot(slot: u8, stat: u8) -> Vec<u8> {
    with_checksum(&[0xB5, slot, stat & !0x30 | 0x10])
}

pub fn read_slot(slot: u8) -> Vec<u8> {
    with_checksum(&[0xBB, slot, 0])
}

/// Programming task: writes a CV, or reads it without `value`. With an address on
/// the main track, otherwise on the programming track (direct mode). The bytes are
/// the same as those sent by JMRI.
pub fn program(main: Option<u16>, cv: u16, value: Option<u8>) -> Vec<u8> {
    let (a, n, v) = (main.unwrap_or(0), cv - 1, value.unwrap_or(0));
    let task = match (main, value) {
        (Some(_), _) => 0x67,
        (None, Some(_)) => 0x6B,
        (None, None) => 0x2B,
    };
    with_checksum(&[
        0xEF,
        0x0E,
        PROGRAMMER,
        task,
        0,
        (a >> 7) as u8 & 0x7F,
        (a & 0x7F) as u8,
        0,
        (n >> 4 & 0x30 | n >> 7 & 1) as u8 | v >> 6 & 2,
        (n & 0x7F) as u8,
        v & 0x7F,
        0x7F,
        0x7F,
    ])
}

/// Asks the detectors to report their state (the same query JMRI uses).
pub fn query_sensors() -> Vec<Vec<u8>> {
    [0x27, 0x07]
        .iter()
        .flat_map(|&b| (0x78..=0x7B).map(move |a| with_checksum(&[0xB0, a, b])))
        .collect()
}

/// Messages between two Hradlos, see `controller/peers.rs`: "HHR" as the addresses of the
/// devices, so that no real one takes it for its own.
const PEER: [u8; 6] = [0xE5, 0x10, 0x48, 0x48, 0x52, 0];
/// The largest number that fits into the message.
pub const PEER_IDS: u64 = (1 << 35) - 1;

/// "Is anybody here?", or "I control the layout". `held` = it has been in control before.
pub fn peer(controls: bool, held: bool, id: u64) -> Vec<u8> {
    let part = |n: u32| (id >> (7 * n)) as u8 & 0x7F;
    let mut b = PEER.to_vec();
    b.extend([0x11 + u8::from(controls), held.into(), part(4), part(3)]);
    b.extend([0, part(2), part(1), part(0), 0]);
    with_checksum(&b)
}

pub fn read_peer(b: &[u8]) -> Option<(bool, bool, u64)> {
    if b.len() != 16 || b[..6] != PEER || !matches!(b[6], 0x11 | 0x12) {
        return None;
    }
    let id = [b[8], b[9], b[11], b[12], b[13]];
    let id = id.iter().fold(0, |n, &x| n << 7 | u64::from(x));
    Some((b[6] == 0x12, b[7] != 0, id))
}

/// What LocoNet has no message for. These never leave the program: they go only to the
/// [`Bridge`](crate::stations::Bridge) of another system or to the simulator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inner {
    /// Command for a turntable that the command station knows by its number.
    Turn { table: u16, position: u8 },
    /// Where is the bridge?
    AskTable(u16),
    /// The command station says where the bridge is, or where it is going to.
    Table {
        table: u16,
        position: u8,
        moves: Moves,
    },
    /// Model time: the minute of the day and how many times it is faster than the real one.
    Time { minute: u16, rate: u8 },
    /// Which locomotives does the command station have in its list?
    AskLocomotives,
}

/// What the bridge of a turntable does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moves {
    Stands,
    /// The command station will say when it stops.
    UntilReport,
    /// Nobody will say it.
    Silently,
}

const INNER: [u8; 6] = [0xE5, 0x10, 0x48, 0x48, 0x54, 0];

pub fn inner(what: Inner) -> Vec<u8> {
    let (kind, number, x, y) = match what {
        Inner::Turn { table, position } => (1, table, position, 0),
        Inner::AskTable(table) => (2, table, 0, 0),
        Inner::Table {
            table,
            position,
            moves,
        } => (3, table, position, moves as u8),
        Inner::Time { minute, rate } => (4, minute, rate, 0),
        Inner::AskLocomotives => (5, 0, 0, 0),
    };
    let mut b = INNER.to_vec();
    b.extend([kind, (number >> 7) as u8 & 0x7F, number as u8 & 0x7F]);
    b.extend([x & 0x7F, y, 0, 0, 0, 0]);
    with_checksum(&b)
}

pub fn read_inner(b: &[u8]) -> Option<Inner> {
    if b.len() != 16 || b[..6] != INNER {
        return None;
    }
    let (number, x) = (u16::from(b[7]) << 7 | u16::from(b[8]), b[9]);
    Some(match b[6] {
        1 => Inner::Turn {
            table: number,
            position: x,
        },
        2 => Inner::AskTable(number),
        3 => Inner::Table {
            table: number,
            position: x,
            moves: match b[10] {
                0 => Moves::Stands,
                1 => Moves::UntilReport,
                _ => Moves::Silently,
            },
        },
        4 => Inner::Time {
            minute: number,
            rate: x,
        },
        5 => Inner::AskLocomotives,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loconet::{decode, Message, GROUPS};

    #[test]
    fn inner_messages() {
        for i in [
            Inner::Turn {
                table: 9999,
                position: 48,
            },
            Inner::AskTable(1),
            Inner::Table {
                table: 200,
                position: 3,
                moves: Moves::Silently,
            },
            Inner::Time {
                minute: 1439,
                rate: 10,
            },
            Inner::AskLocomotives,
        ] {
            let b = inner(i);
            assert!(matches!(decode(&b), Ok(Message::Other { .. })), "{b:02X?}");
            assert_eq!(read_inner(&b), Some(i));
            assert_eq!(read_peer(&b), None);
        }
        assert_eq!(read_inner(&peer(true, false, 1)), None);
    }

    #[test]
    fn commands_decode_back() {
        for address in [1, 128, 129, 200, 220, 2048] {
            for straight in [true, false] {
                assert_eq!(
                    decode(&switch(address, straight, true)),
                    Ok(Message::Switch {
                        address,
                        straight,
                        active: true
                    })
                );
            }
        }
        assert_eq!(
            decode(&direction_f0_f4(4, false, 0b1_0101)),
            Ok(Message::DirectionFunctions {
                slot: 4,
                forward: false,
                functions: 0b1_0101
            })
        );
        assert_eq!(
            decode(&f5_f8(4, 0b1010_00000)),
            Ok(Message::Functions5To8 {
                slot: 4,
                functions: 0b1010
            })
        );
        let on = 1 << 9 | 1 << 12 | 1 << 13 | 1 << 20 | 1 << 21 | 1 << 28;
        for locomotive in [1, 11, 127, 128, 3632, 9983, 10_024, 16_000] {
            for mask in GROUPS {
                assert_eq!(
                    decode(&function_packet(locomotive, mask, on)),
                    Ok(Message::HigherFunctions {
                        locomotive,
                        mask,
                        functions: on & mask
                    })
                );
            }
        }
        // F9 and F12 of locomotive 11, F20 of locomotive 3632, as JMRI builds them
        assert_eq!(
            function_packet(11, F9_F12, on)[..10],
            [0xED, 0x0B, 0x7F, 0x23, 0x02, 11, 0x29, 0, 0, 0]
        );
        assert_eq!(
            function_packet(3632, F13_F20, 1 << 20)[..10],
            [0xED, 0x0B, 0x7F, 0x43, 0x0D, 0x4E, 0x30, 0x5E, 0, 0]
        );
        assert_eq!(functions(1, 11, true, on, F0_F4 | F9_F12).len(), 2);
        assert_eq!(speed(1, 0x20), [0xA0, 1, 0x20, 0x7E]);
        for cv in [1, 29, 128, 129, 256, 257, 1024] {
            for value in [0, 127, 128, 255] {
                let mut answer = program(None, cv, Some(value));
                answer.pop();
                answer[0] = 0xE7;
                let status = 0;
                let expected = Message::Programming { cv, value, status };
                assert_eq!(decode(&with_checksum(&answer)), Ok(expected));
            }
        }
        // written down from JMRI: CV29 = 6 on the programming track, CV3 = 200 for address 300
        assert_eq!(
            program(None, 29, Some(6))[..13],
            [0xEF, 0x0E, 0x7C, 0x6B, 0, 0, 0, 0, 0, 28, 6, 0x7F, 0x7F]
        );
        assert_eq!(
            program(Some(300), 3, Some(200))[..13],
            [0xEF, 0x0E, 0x7C, 0x67, 0, 2, 44, 0, 2, 2, 72, 0x7F, 0x7F]
        );
        assert_eq!(program(None, 1, None)[3], 0x2B);
        for z in query_sensors() {
            assert!(decode(&z).is_ok());
        }
    }

    #[test]
    fn peers() {
        for (controls, held, id) in [(false, true, PEER_IDS), (true, false, 0x5_1234_5678)] {
            let b = peer(controls, held, id);
            assert_eq!(b.len(), 16);
            assert!(b[1..].iter().all(|x| x & 0x80 == 0));
            assert!(crate::loconet::decode(&b).is_ok());
            assert_eq!(read_peer(&b), Some((controls, held, id)));
        }
        // a message of somebody else
        let other = [0xE5, 0x10, 0x50, 1, 1, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(read_peer(&with_checksum(&other)), None);
    }
}
