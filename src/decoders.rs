//! What is known about the decoders: last CV values, their changes and backups.
//! Stored next to the plan, so that it survives edits of the plan.

use crate::tr;
use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use serde::de::{self, Deserializer};
use serde::{Deserialize, Serialize, Serializer};

use crate::cv::Cv;
use crate::plan;

pub type Cvs = BTreeMap<Cv, u8>;

const MAX_CHANGES: usize = 200;
const MAX_BACKUPS: usize = 20;

/// Whose decoder it is. A locomotive and a module may have the same address.
/// Written as `11` (locomotive) or `m200` (module for switches or signals).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    Locomotive(u16),
    Module(u16),
}

impl Owner {
    pub fn address(self) -> u16 {
        match self {
            Owner::Locomotive(a) | Owner::Module(a) => a,
        }
    }

    pub fn is_module(self) -> bool {
        matches!(self, Owner::Module(_))
    }

    /// The same kind of decoder at another address.
    pub fn at(self, address: u16) -> Self {
        match self {
            Owner::Locomotive(_) => Owner::Locomotive(address),
            Owner::Module(_) => Owner::Module(address),
        }
    }
}

impl fmt::Display for Owner {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Owner::Locomotive(a) => write!(f, "{a}"),
            Owner::Module(a) => write!(f, "m{a}"),
        }
    }
}

impl FromStr for Owner {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        let number = |s: &str| {
            s.parse().map_err(|_| {
                tr!(
                    "invalid address {s:?}",
                    "neplatná adresa {s:?}",
                    "ungültige Adresse {s:?}"
                )
            })
        };
        match s.strip_prefix('m') {
            Some(a) => Ok(Owner::Module(number(a)?)),
            None => Ok(Owner::Locomotive(number(s)?)),
        }
    }
}

impl Serialize for Owner {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Owner::Locomotive(a) => s.serialize_u16(*a),
            Owner::Module(_) => s.collect_str(self),
        }
    }
}

impl<'de> Deserialize<'de> for Owner {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Written {
            Number(u16),
            Text(String),
        }
        match Written::deserialize(d)? {
            Written::Number(a) => Ok(Owner::Locomotive(a)),
            Written::Text(t) => t.parse().map_err(de::Error::custom),
        }
    }
}

/// Decoders by the address of the locomotive or of the module.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Decoders {
    pub locomotives: BTreeMap<u16, Decoder>,
    /// Accessory decoders. The user makes this list, the plan knows nothing about it.
    #[serde(default)]
    pub modules: BTreeMap<u16, Decoder>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Decoder {
    /// Only modules have it, locomotives are named in the plan.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// The latest values read from the decoder or written to it.
    #[serde(default)]
    pub cvs: Cvs,
    /// The newest one is last.
    #[serde(default)]
    pub changes: Vec<Change>,
    #[serde(default)]
    pub backups: Vec<Backup>,
    /// Its definition in the catalogue, chosen by the user.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<Model>,
}

/// Names as in the catalogue (`catalogue.rs`), so that they survive its updates.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Model {
    pub maker: String,
    pub family: String,
    pub model: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Change {
    /// milliseconds since 1970
    pub time: u64,
    pub cv: Cv,
    pub old: Option<u8>,
    pub new: u8,
    /// Read back from the decoder after writing.
    pub verified: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Backup {
    pub time: u64,
    pub name: String,
    pub cvs: Cvs,
}

impl Decoder {
    pub fn changed(&mut self, change: Change) {
        self.cvs.insert(change.cv, change.new);
        self.changes.push(change);
        let extra = self.changes.len().saturating_sub(MAX_CHANGES);
        self.changes.drain(..extra);
    }

    /// A backup of the same name is replaced.
    pub fn back_up(&mut self, backup: Backup) -> Result<(), String> {
        self.backups.retain(|b| b.name != backup.name);
        if self.backups.len() >= MAX_BACKUPS {
            return Err(tr!(
                "at most {MAX_BACKUPS} backups, delete one first",
                "nejvýš {MAX_BACKUPS} záloh, nějakou nejdřív smažte",
                "höchstens {MAX_BACKUPS} Sicherungen, löschen Sie zuerst eine"
            ));
        }
        self.backups.push(backup);
        Ok(())
    }
}

impl Decoders {
    fn list(&mut self, owner: Owner) -> &mut BTreeMap<u16, Decoder> {
        match owner {
            Owner::Locomotive(_) => &mut self.locomotives,
            Owner::Module(_) => &mut self.modules,
        }
    }

    pub fn get(&self, owner: Owner) -> Option<&Decoder> {
        match owner {
            Owner::Locomotive(a) => self.locomotives.get(&a),
            Owner::Module(a) => self.modules.get(&a),
        }
    }

    pub fn get_mut(&mut self, owner: Owner) -> Option<&mut Decoder> {
        self.list(owner).get_mut(&owner.address())
    }

    pub fn entry(&mut self, owner: Owner) -> &mut Decoder {
        self.list(owner).entry(owner.address()).or_default()
    }

    /// The decoder has got another address, everything known about it moves too.
    pub fn move_to(&mut self, owner: Owner, address: u16) {
        let list = self.list(owner);
        if let Some(d) = list.remove(&owner.address()) {
            list.insert(address, d);
        }
    }

    pub fn json(&self) -> String {
        serde_json::to_string_pretty(self).expect("decoders can always be serialized")
    }
}

/// The file belonging to a plan: layout.json -> layout.decoders.json
pub fn file_for(plan: &Path) -> PathBuf {
    plan.with_extension("decoders.json")
}

/// A damaged file is an error, so that the next save does not overwrite it.
pub fn load(file: &Path) -> Result<Decoders, String> {
    match std::fs::read_to_string(file) {
        Ok(t) => serde_json::from_str(&t).map_err(|e| format!("{}: {e}", file.display())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Decoders::default()),
        Err(e) => Err(format!("{}: {e}", file.display())),
    }
}

pub fn save(file: &Path, decoders: &Decoders) -> io::Result<()> {
    plan::write(file, &decoders.json())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_and_load() {
        let folder = std::env::temp_dir().join(format!("tt-decoders-{}", std::process::id()));
        let file = file_for(&folder.join("layout.json"));
        assert_eq!(file.file_name().unwrap(), "layout.decoders.json");
        assert_eq!(load(&file), Ok(Decoders::default()));
        let mut d = Decoders::default();
        let loco = d.locomotives.entry(11).or_default();
        loco.changed(Change {
            time: 1,
            cv: 3.into(),
            old: None,
            new: 20,
            verified: true,
        });
        let backup = |name: &str| Backup {
            time: 2,
            name: name.into(),
            cvs: Cvs::from([(3.into(), 10)]),
        };
        loco.back_up(backup("JMRI")).unwrap();
        loco.back_up(backup("JMRI")).unwrap();
        assert_eq!((loco.cvs[&3.into()], loco.backups.len()), (20, 1));
        save(&file, &d).unwrap();
        assert_eq!(load(&file), Ok(d));
        std::fs::write(&file, "{").unwrap();
        assert!(load(&file).is_err());
        // a file from the time before modules
        std::fs::write(&file, r#"{"locomotives":{"11":{"cvs":{"3":20}}}}"#).unwrap();
        let old = load(&file).unwrap();
        assert_eq!(old.locomotives[&11].cvs[&3.into()], 20);
        assert!(old.modules.is_empty());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn module_and_locomotive_of_the_same_address() {
        let owners = [Owner::Locomotive(100), Owner::Module(100)];
        assert_eq!(serde_json::to_string(&owners).unwrap(), r#"[100,"m100"]"#);
        let read = |t: &str| serde_json::from_str::<Owner>(t).ok();
        assert_eq!(read("100"), Some(owners[0]));
        assert_eq!(read(r#""m100""#), Some(owners[1]));
        for wrong in [r#""m""#, r#""x100""#, "70000", r#""m70000""#, "null"] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
        let mut d = Decoders::default();
        d.entry(owners[0]).name = "loco".into();
        d.entry(owners[1]).name = "module".into();
        d.move_to(owners[1], 104);
        assert_eq!(d.get(Owner::Module(104)).unwrap().name, "module");
        assert_eq!(d.get(owners[0]).unwrap().name, "loco");
        assert!(d.get(owners[1]).is_none());
        let copy: Decoders = serde_json::from_str(&d.json()).unwrap();
        assert_eq!(copy, d);
    }
}
