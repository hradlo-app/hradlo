//! Aspects of signals: the part of the Czech signalling system (SŽDC 2015) that makes
//! sense on this layout.
//!
//! A main signal says two things: how fast to go now (40 or 60 km/h over a diverging
//! switch) and what to expect at the next signal. Which lamps shine is the business
//! of the signal decoder, the program only sends the command for the aspect. Not
//! every signal has a command for every aspect, see [`Signal::closest`].

use crate::lang::pick;
use serde::{Deserialize, Serialize};

use crate::plan::Signal;

/// The order is also the order in lists for the user.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Aspect {
    #[serde(rename = "stop")]
    Stop,
    #[serde(rename = "clear")]
    Clear,
    #[serde(rename = "caution")]
    Caution,
    #[serde(rename = "expect_40")]
    Expect40,
    #[serde(rename = "expect_60")]
    Expect60,
    #[serde(rename = "40_clear")]
    Slow,
    #[serde(rename = "40_caution")]
    SlowCaution,
    #[serde(rename = "40_expect_40")]
    SlowExpect40,
    #[serde(rename = "40_expect_60")]
    SlowExpect60,
    #[serde(rename = "60_clear")]
    Medium,
    #[serde(rename = "60_caution")]
    MediumCaution,
    #[serde(rename = "60_expect_40")]
    MediumExpect40,
    #[serde(rename = "60_expect_60")]
    MediumExpect60,
    /// The signal can not permit a ride, but the train may pass it slowly and carefully.
    /// Only by hand, no route asks for it.
    #[serde(rename = "call_on")]
    CallOn,
    #[serde(rename = "shunting")]
    Shunting,
}

/// What the next signal allows, from the best to the worst.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Next {
    Clear,
    Medium,
    Slow,
    Stop,
}

/// How fast a train may pass the signal, from the fastest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Limit {
    None,
    Kmh60,
    Kmh40,
}

use Aspect::*;

impl Aspect {
    pub const ALL: [Aspect; 15] = [
        Stop,
        Clear,
        Caution,
        Expect40,
        Expect60,
        Slow,
        SlowCaution,
        SlowExpect40,
        SlowExpect60,
        Medium,
        MediumCaution,
        MediumExpect40,
        MediumExpect60,
        CallOn,
        Shunting,
    ];

    pub fn main(limit: Limit, next: Next) -> Aspect {
        match (limit, next) {
            (Limit::None, Next::Clear) => Clear,
            (Limit::None, Next::Medium) => Expect60,
            (Limit::None, Next::Slow) => Expect40,
            (Limit::None, Next::Stop) => Caution,
            (Limit::Kmh60, Next::Clear) => Medium,
            (Limit::Kmh60, Next::Medium) => MediumExpect60,
            (Limit::Kmh60, Next::Slow) => MediumExpect40,
            (Limit::Kmh60, Next::Stop) => MediumCaution,
            (Limit::Kmh40, Next::Clear) => Slow,
            (Limit::Kmh40, Next::Medium) => SlowExpect60,
            (Limit::Kmh40, Next::Slow) => SlowExpect40,
            (Limit::Kmh40, Next::Stop) => SlowCaution,
        }
    }

    pub fn limit(self) -> Limit {
        match self {
            Stop | Clear | Caution | Expect40 | Expect60 => Limit::None,
            Medium | MediumCaution | MediumExpect40 | MediumExpect60 => Limit::Kmh60,
            Slow | SlowCaution | SlowExpect40 | SlowExpect60 | CallOn | Shunting => Limit::Kmh40,
        }
    }

    fn next(self) -> Next {
        match self {
            Clear | Slow | Medium => Next::Clear,
            Expect60 | SlowExpect60 | MediumExpect60 => Next::Medium,
            Expect40 | SlowExpect40 | MediumExpect40 => Next::Slow,
            Stop | Caution | SlowCaution | MediumCaution | CallOn | Shunting => Next::Stop,
        }
    }

    /// Name in the plan and for the panel.
    pub fn id(self) -> &'static str {
        match self {
            Stop => "stop",
            Clear => "clear",
            Caution => "caution",
            Expect40 => "expect_40",
            Expect60 => "expect_60",
            Slow => "40_clear",
            SlowCaution => "40_caution",
            SlowExpect40 => "40_expect_40",
            SlowExpect60 => "40_expect_60",
            Medium => "60_clear",
            MediumCaution => "60_caution",
            MediumExpect40 => "60_expect_40",
            MediumExpect60 => "60_expect_60",
            CallOn => "call_on",
            Shunting => "shunting",
        }
    }

    /// Name for the user.
    pub fn name(self, shunting_signal: bool) -> &'static str {
        match self {
            Stop if shunting_signal => {
                pick("shunting forbidden", "posun zakázán", "Rangieren verboten")
            }
            Stop => pick("stop", "stůj", "Halt"),
            Clear => pick("clear", "volno", "Fahrt"),
            Caution => pick("caution", "výstraha", "Halt erwarten"),
            Expect40 => pick("expect 40", "očekávej 40", "40 erwarten"),
            Expect60 => pick("expect 60", "očekávej 60", "60 erwarten"),
            Slow => pick(
                "speed 40 and clear",
                "rychlost 40 a volno",
                "Geschwindigkeit 40 und Fahrt",
            ),
            SlowCaution => pick(
                "speed 40 and caution",
                "rychlost 40 a výstraha",
                "Geschwindigkeit 40 und Halt erwarten",
            ),
            SlowExpect40 => pick(
                "speed 40 and expect 40",
                "rychlost 40 a očekávej 40",
                "Geschwindigkeit 40 und 40 erwarten",
            ),
            SlowExpect60 => pick(
                "speed 40 and expect 60",
                "rychlost 40 a očekávej 60",
                "Geschwindigkeit 40 und 60 erwarten",
            ),
            Medium => pick(
                "speed 60 and clear",
                "rychlost 60 a volno",
                "Geschwindigkeit 60 und Fahrt",
            ),
            MediumCaution => pick(
                "speed 60 and caution",
                "rychlost 60 a výstraha",
                "Geschwindigkeit 60 und Halt erwarten",
            ),
            MediumExpect40 => pick(
                "speed 60 and expect 40",
                "rychlost 60 a očekávej 40",
                "Geschwindigkeit 60 und 40 erwarten",
            ),
            MediumExpect60 => pick(
                "speed 60 and expect 60",
                "rychlost 60 a očekávej 60",
                "Geschwindigkeit 60 und 60 erwarten",
            ),
            CallOn => pick("call-on", "přivolávací návěst", "Ersatzsignal"),
            Shunting => pick("shunting permitted", "posun dovolen", "Rangieren erlaubt"),
        }
    }
}

impl Signal {
    /// The aspect that the signal shows when it should show the given one. If it has
    /// no command for it, a stricter one is used, and only a signal without a stricter
    /// one promises more than it should: a simple signal has just red and green.
    pub fn closest(&self, wanted: Aspect) -> Aspect {
        if wanted == Stop {
            return Stop;
        }
        if self.shunting {
            return Shunting;
        }
        // without an output it is only on the screen and there it can show anything
        if self.proceed.is_empty() || self.proceed.contains_key(&wanted) {
            return wanted;
        }
        // it is never shown instead of another aspect, nor another one instead of it
        if wanted == CallOn {
            return Stop;
        }
        // white means shunting, never use it instead of an aspect for trains
        let known = self.proceed.keys().copied();
        let main = || known.clone().filter(|a| !matches!(a, CallOn | Shunting));
        let (limit, next) = (wanted.limit(), wanted.next());
        main()
            .filter(|a| a.limit() >= limit && a.next() >= next)
            .min_by_key(|a| (a.limit(), a.next()))
            .or_else(|| main().filter(|a| a.next() >= next).min_by_key(|a| a.next()))
            .or_else(|| main().max_by_key(|a| (a.next(), a.limit())))
            .unwrap_or(match self.proceed.contains_key(&Shunting) {
                true => Shunting,
                false => Stop,
            })
    }

    /// Command (address, straight) for an aspect the signal has.
    pub fn command(&self, aspect: Aspect) -> Option<(u16, bool)> {
        match aspect {
            Stop => self.stop,
            _ => self.proceed.get(&aspect).copied(),
        }
    }

    /// The aspect a command means. Several can have the same one, then it is the one
    /// asked for last, if it is among them.
    pub fn aspect_of(&self, command: (u16, bool), asked: Option<Aspect>) -> Option<Aspect> {
        let fits = |a: &Aspect| self.command(*a) == Some(command);
        asked
            .filter(fits)
            .or_else(|| Aspect::ALL.into_iter().find(fits))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signal(aspects: &[Aspect]) -> Signal {
        Signal {
            stop: Some((100, true)),
            proceed: (101..).zip(aspects).map(|(i, &a)| (a, (i, true))).collect(),
            ..Signal::default()
        }
    }

    #[test]
    fn closest_aspect_is_not_more_permissive() {
        for (has, wanted, shown) in [
            // departure signals
            (&[Clear, SlowCaution, Shunting][..], Caution, SlowCaution),
            (&[Clear, SlowCaution, Shunting], Slow, SlowCaution),
            (&[Slow, SlowCaution, Shunting], Clear, Slow),
            (&[Slow, SlowCaution, Shunting], SlowExpect40, SlowCaution),
            (
                &[Clear, Slow, SlowCaution, SlowExpect40],
                Expect40,
                SlowExpect40,
            ),
            // three lamps: speed can not be shown, the next signal can
            (&[Clear, Caution], Slow, Clear),
            (&[Clear, Caution], SlowCaution, Caution),
            (&[Clear, Caution], Expect40, Caution),
            // only red and green
            (&[Clear], SlowCaution, Clear),
            (&[Clear], Shunting, Clear),
            (&[Clear, SlowCaution], Shunting, SlowCaution),
            (&[], Expect40, Expect40),
            (&[Clear], Stop, Stop),
            // without 60 the signal shows 40, and never the other way round
            (&[Clear, Slow, SlowCaution], Medium, Slow),
            (&[Clear, Slow, SlowCaution], MediumExpect60, SlowCaution),
            (&[Clear, Caution, Expect40], Expect60, Expect40),
            (&[Clear, Medium, SlowCaution], Slow, SlowCaution),
            (
                &[Clear, Medium, MediumCaution],
                MediumExpect40,
                MediumCaution,
            ),
            (&[Clear, CallOn], CallOn, CallOn),
            (&[Clear], CallOn, Stop),
            (&[CallOn], Clear, Stop),
        ] {
            assert_eq!(signal(has).closest(wanted), shown, "{has:?} {wanted:?}");
        }
        let mut n = signal(&[Shunting]);
        n.shunting = true;
        assert_eq!(n.closest(Clear), Shunting);
    }

    #[test]
    fn aspects_with_the_same_command() {
        let mut n = signal(&[Clear, Caution]);
        n.proceed.insert(Caution, (101, true));
        assert_eq!(n.aspect_of((101, true), Some(Caution)), Some(Caution));
        assert_eq!(n.aspect_of((101, true), None), Some(Clear));
        assert_eq!(n.aspect_of((100, true), Some(Caution)), Some(Stop));
        assert_eq!(n.aspect_of((100, false), Some(Caution)), None);
    }

    #[test]
    fn names() {
        for a in Aspect::ALL {
            assert_eq!(serde_json::to_value(a).unwrap(), a.id());
        }
        for limit in [Limit::None, Limit::Kmh60, Limit::Kmh40] {
            for next in [Next::Clear, Next::Medium, Next::Slow, Next::Stop] {
                let a = Aspect::main(limit, next);
                assert_eq!((a.limit(), a.next()), (limit, next));
            }
        }
    }
}
