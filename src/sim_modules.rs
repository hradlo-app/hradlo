//! Simulated modules for switches and signals, so that programming of accessory
//! decoders can be tried without them. They behave as the modules of dccdoma.cz:
//! UNI16ARD-8VYH for eight switches and ARD-SCOM-TC for sixteen signals.

use crate::simulator::Cvs;

/// Numbers of the simulated decoders. No locomotive can have such an address.
pub const FIRST: u16 = 10_000;

/// First addresses, as on the layout that the simulator runs.
const SWITCHES: [u16; 3] = [200, 208, 216];
const SIGNALS: [u16; 2] = [100, 128];

const RESET: u32 = 8;
const KEY: u32 = 15;
const LOCK: u32 = 16;
const MASTER_KEY: u8 = 255;

pub fn all() -> impl Iterator<Item = (u16, Cvs)> {
    let switches = SWITCHES.map(|a| with_address(for_switches(), a));
    let signals = SIGNALS.map(|a| with_address(for_signals(2), a));
    (FIRST..).zip(switches.into_iter().chain(signals))
}

pub fn address(cvs: &Cvs) -> u16 {
    let cv = |n: u32| u16::from(cvs.get(&n).copied().unwrap_or(0));
    (cv(9) & 7) << 8 | cv(1)
}

fn with_address(mut cvs: Cvs, address: u16) -> Cvs {
    let [high, low] = address.to_be_bytes();
    cvs.extend([(1, low), (9, high)]);
    cvs
}

fn common(version: u8, product: [u8; 4]) -> Cvs {
    let mut cvs = Cvs::from([(7, version), (8, 13), (KEY, 0), (LOCK, 0)]);
    cvs.extend([(29, 0xC0), (34, 0)]);
    cvs.extend((47..).zip(product));
    cvs
}

/// Every switch has two outputs: address, reversed, length of the pulse, only once.
fn for_switches() -> Cvs {
    let mut cvs = common(41, [1, 1, 1, 1]);
    cvs.extend([(36, 255), (37, 15)]);
    for output in 0..16u8 {
        let values = [output / 2, output % 2, 4, 1, 0];
        cvs.extend((129 + 5 * u32::from(output)..).zip(values));
    }
    cvs.extend((256..=1023).map(|cv| (cv, 255)));
    with_address(cvs, 200)
}

/// `addresses` = how many each signal has; two aspects for every one of them.
fn for_signals(addresses: u8) -> Cvs {
    const USUAL_ORDER: [u8; 14] = [0, 1, 9, 4, 2, 3, 6, 7, 8, 10, 13, 11, 12, 5];
    let mut cvs = common(10, [1, 1, 2, 2]);
    cvs.extend([(42, 20), (43, 24)]);
    for signal in 0..16 {
        cvs.extend([(128 + 2 * signal, 0), (129 + 2 * signal, addresses)]);
        let aspects = (0..32u8).map(|i| USUAL_ORDER.get(usize::from(i)).copied().unwrap_or(i));
        cvs.extend((512 + 32 * signal..).zip(aspects));
    }
    with_address(cvs, 100)
}

fn locked(cvs: &Cvs) -> bool {
    let (key, lock) = (cvs[&KEY], cvs[&LOCK]);
    lock != 0 && key != lock && key != MASTER_KEY
}

pub fn read(cvs: &Cvs, cv: u16) -> Option<u8> {
    if locked(cvs) {
        return None;
    }
    cvs.get(&cv.into()).copied()
}

/// Returns whether the module has confirmed it.
pub fn write(cvs: &mut Cvs, cv: u16, value: u8) -> bool {
    let cv = u32::from(cv);
    if locked(cvs) && cv != KEY {
        return false;
    }
    match cv {
        // any value restores the factory settings, that of signals chooses which ones
        RESET if cvs[&49] == 1 => *cvs = for_switches(),
        RESET => *cvs = for_signals(value.clamp(1, 10)),
        7 | 47..=50 => return false,
        _ => match cvs.get_mut(&cv) {
            Some(v) => *v = value,
            None => return false,
        },
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_and_factory_settings() {
        let (_, mut cvs) = all().nth(1).unwrap();
        assert_eq!(address(&cvs), 208);
        assert!(write(&mut cvs, 16, 7));
        assert_eq!(read(&cvs, 1), None, "locked");
        assert!(!write(&mut cvs, 1, 3) && !write(&mut cvs, 8, 33));
        assert!(write(&mut cvs, 15, 255), "the master key");
        assert_eq!(read(&cvs, 1), Some(208));
        assert!(write(&mut cvs, 8, 33));
        assert_eq!((address(&cvs), cvs[&16]), (200, 0));
        assert!(!write(&mut cvs, 7, 1) && !write(&mut cvs, 60, 1));

        let (_, mut cvs) = all().nth(3).unwrap();
        assert!(write(&mut cvs, 8, 4));
        assert_eq!((address(&cvs), cvs[&129], cvs[&159]), (100, 4, 4));
        assert_eq!((cvs[&514], cvs[&1023]), (9, 31));
    }
}
