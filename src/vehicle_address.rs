//! Address of a locomotive with the protocol of its decoder in one number.
//!
//! Everything in the program knows a locomotive by this number, so a Motorola decoder 24, an
//! mfx one 24 and a DCC one 24 are three different locomotives. Only the Central Station 2
//! and 3 of Märklin make a difference between them.

use crate::tr;

pub const LAST_DCC: u16 = 9983;
const MOTOROLA: u16 = 10_000;
const LAST_MOTOROLA: u16 = 255;
const MFX: u16 = 11_000;
/// More would not fit into the messages of LocoNet, by which the program talks to itself.
const LAST_MFX: u16 = 5000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protocol {
    Dcc,
    Motorola,
    Mfx,
}

/// None = no vehicle can have this address.
pub fn split(address: u16) -> Option<(Protocol, u16)> {
    let of = |p, first: u16, last: u16| {
        let n = address.checked_sub(first)?;
        (1..=last).contains(&n).then_some((p, n))
    };
    of(Protocol::Dcc, 0, LAST_DCC)
        .or_else(|| of(Protocol::Motorola, MOTOROLA, LAST_MOTOROLA))
        .or_else(|| of(Protocol::Mfx, MFX, LAST_MFX))
}

pub fn join(protocol: Protocol, number: u16) -> Option<u16> {
    let address = number.checked_add(match protocol {
        Protocol::Dcc => 0,
        Protocol::Motorola => MOTOROLA,
        Protocol::Mfx => MFX,
    })?;
    (split(address) == Some((protocol, number))).then_some(address)
}

pub fn is_dcc(address: u16) -> bool {
    address <= LAST_DCC
}

/// For the user: "11", "MM 24" or "mfx 5".
pub fn shown(address: u16) -> String {
    match split(address) {
        Some((Protocol::Motorola, n)) => format!("MM {n}"),
        Some((Protocol::Mfx, n)) => format!("mfx {n}"),
        _ => address.to_string(),
    }
}

/// Checks the address of a locomotive in the plan.
pub fn check(address: u16) -> Result<(), String> {
    match split(address) {
        Some(_) => Ok(()),
        None => Err(tr!(
            "the address of a locomotive must be 1 to {LAST_DCC}, with Motorola 1 to {LAST_MOTOROLA} and with mfx 1 to {LAST_MFX}",
            "adresa lokomotivy musí být 1 až {LAST_DCC}, u Motoroly 1 až {LAST_MOTOROLA} a u mfx 1 až {LAST_MFX}",
            "die Adresse einer Lok muss 1 bis {LAST_DCC} sein, bei Motorola 1 bis {LAST_MOTOROLA} und bei mfx 1 bis {LAST_MFX}"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_address_has_one_meaning() {
        use Protocol::{Dcc, Mfx, Motorola};
        for (address, protocol, number, name) in [
            (1, Dcc, 1, "1"),
            (9983, Dcc, 9983, "9983"),
            (10_001, Motorola, 1, "MM 1"),
            (10_255, Motorola, 255, "MM 255"),
            (11_005, Mfx, 5, "mfx 5"),
            (16_000, Mfx, 5000, "mfx 5000"),
        ] {
            assert_eq!(split(address), Some((protocol, number)));
            assert_eq!(join(protocol, number), Some(address));
            assert_eq!(shown(address), name);
            assert_eq!(is_dcc(address), protocol == Dcc);
            assert!(check(address).is_ok());
        }
        for none in [0, 9984, 10_000, 10_256, 11_000, 16_001, u16::MAX] {
            assert_eq!(split(none), None, "{none}");
            assert!(check(none).is_err());
        }
        for (protocol, number) in [(Dcc, 0), (Dcc, 9984), (Motorola, 256), (Mfx, 0)] {
            assert_eq!(join(protocol, number), None);
        }
        assert_eq!(join(Mfx, u16::MAX), None);
    }
}
