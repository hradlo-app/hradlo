//! Number of a CV, also of one that is reached through index registers: many decoders
//! have pages, and which one is seen in CV257-512 is chosen by CV31 and CV32.
//! Written as `3` or `31=16,32=0,257`: what to write first, then the CV itself.

use crate::lang::pick;
use crate::tr;
use std::fmt;
use std::str::FromStr;

use serde::de::{self, Deserializer, Visitor};
use serde::{Deserialize, Serialize, Serializer};

pub const LAST: u16 = 1024;

/// Plain CVs are sorted before the indexed ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Cv {
    index: [Option<(u16, u8)>; 2],
    pub number: u16,
}

impl Cv {
    /// None = it is reached through index registers.
    pub fn plain(self) -> Option<u16> {
        self.index[0].is_none().then_some(self.number)
    }

    /// Registers to be written before the CV is used, and their values.
    pub fn index(self) -> impl Iterator<Item = (u16, u8)> {
        self.index.into_iter().flatten()
    }
}

impl From<u16> for Cv {
    fn from(number: u16) -> Self {
        let index = [None; 2];
        Cv { index, number }
    }
}

impl fmt::Display for Cv {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (register, value) in self.index() {
            write!(f, "{register}={value},")?;
        }
        write!(f, "{}", self.number)
    }
}

impl FromStr for Cv {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        let wrong = || {
            tr!(
                "the CV number must be 1 to {LAST}",
                "číslo CV musí být 1 až {LAST}",
                "die CV-Nummer muss 1 bis {LAST} sein"
            )
        };
        let number = |s: &str| match s.trim().parse() {
            Ok(n) if (1..=LAST).contains(&n) => Ok(n),
            _ => Err(wrong()),
        };
        let (index, cv) = s.rsplit_once(',').map_or((None, s), |(i, c)| (Some(i), c));
        let mut found = Cv::from(number(cv)?);
        for (i, part) in index.into_iter().flat_map(|i| i.split(',')).enumerate() {
            let (register, value) = part.split_once('=').ok_or_else(wrong)?;
            let value = value.trim().parse().map_err(|_| wrong())?;
            let place = found.index.get_mut(i).ok_or_else(wrong)?;
            *place = Some((number(register)?, value));
        }
        Ok(found)
    }
}

impl Serialize for Cv {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self.plain() {
            Some(n) => s.serialize_u16(n),
            None => s.collect_str(self),
        }
    }
}

impl<'de> Deserialize<'de> for Cv {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Reader;
        impl Visitor<'_> for Reader {
            type Value = Cv;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str(pick("a CV number", "číslo CV", "eine CV-Nummer"))
            }

            fn visit_u64<E: de::Error>(self, n: u64) -> Result<Cv, E> {
                self.visit_str(&n.to_string())
            }

            fn visit_str<E: de::Error>(self, s: &str) -> Result<Cv, E> {
                s.parse().map_err(E::custom)
            }
        }
        d.deserialize_any(Reader)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn text_and_back() {
        for text in ["1", "1024", "31=16,257", "31=16,32=0,257", "1021=3,900"] {
            assert_eq!(text.parse::<Cv>().unwrap().to_string(), text);
        }
        for text in [
            "",
            "0",
            "1025",
            "x",
            "31=256,1",
            "31,1",
            "0=1,5",
            "1=1,2=2,3=3,4",
        ] {
            assert!(text.parse::<Cv>().is_err(), "{text}");
        }
    }

    #[test]
    fn as_a_key_and_as_a_value() {
        let text = r#"{"3":10,"257":1,"31=16,32=0,257":2}"#;
        let map: BTreeMap<Cv, u8> = serde_json::from_str(text).unwrap();
        assert_eq!(map[&3.into()], 10);
        assert_eq!(serde_json::to_string(&map).unwrap(), text);
        let list: Vec<Cv> = serde_json::from_str(r#"[3,"4","31=16,32=0,257"]"#).unwrap();
        assert_eq!(list[1].plain(), Some(4));
        assert_eq!(list[2].plain(), None);
        let text = serde_json::to_string(&list).unwrap();
        assert_eq!(text, r#"[3,4,"31=16,32=0,257"]"#);
        assert!(serde_json::from_str::<Cv>("0").is_err());
    }
}
