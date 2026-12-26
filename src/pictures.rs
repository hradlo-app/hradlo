//! Pictures of locomotives, one PNG file for each: layout.pictures/ADDRESS.png next to the
//! plan. The page makes them small before it sends them. They are not in the plan, so the
//! plan stays short and older versions do not lose them.

use crate::tr;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::plan::Plan;

pub const MAX_SIZE: usize = 1024 * 1024;
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

pub struct Pictures {
    folder: PathBuf,
}

impl Pictures {
    /// The folder belonging to a plan: layout.json -> layout.pictures
    pub fn of(plan: &Path) -> Self {
        Pictures {
            folder: plan.with_extension("pictures"),
        }
    }

    fn file(&self, address: u16) -> PathBuf {
        self.folder.join(format!("{address}.png"))
    }

    /// Locomotives with a picture. The number changes with the picture, so that a page
    /// can keep it until then.
    pub fn list(&self) -> BTreeMap<u16, u64> {
        let files = std::fs::read_dir(&self.folder).into_iter().flatten();
        files
            .flatten()
            .filter_map(|f| {
                let name = f.file_name().into_string().ok()?;
                let address = name.strip_suffix(".png")?.parse().ok()?;
                let changed = f.metadata().and_then(|m| m.modified()).ok()?;
                let changed = changed.duration_since(UNIX_EPOCH).ok()?;
                Some((address, changed.as_millis() as u64))
            })
            .collect()
    }

    pub fn load(&self, address: u16) -> Option<Vec<u8>> {
        std::fs::read(self.file(address)).ok()
    }

    /// Nothing = the locomotive has no picture any more.
    pub fn save(&self, address: u16, data: &[u8]) -> Result<(), String> {
        let failed = |e: io::Error| {
            tr!(
                "the picture can not be saved: {e}",
                "obrázek nejde uložit: {e}",
                "das Bild kann nicht gespeichert werden: {e}"
            )
        };
        if data.is_empty() {
            return match std::fs::remove_file(self.file(address)) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(failed(e)),
                _ => Ok(()),
            };
        }
        if !data.starts_with(PNG) || data.len() > MAX_SIZE {
            return Err(tr!(
                "this file is not a picture that can be used",
                "tenhle soubor není použitelný obrázek",
                "diese Datei ist kein verwendbares Bild"
            ));
        }
        std::fs::create_dir_all(&self.folder).map_err(failed)?;
        std::fs::write(self.file(address), data).map_err(failed)
    }

    /// The locomotives have changed their addresses, or are not in the plan any more.
    pub fn follow(&self, old: &Plan, new: &Plan) {
        let moved = old.moved_locomotives(new);
        let aside = |address: u16| self.folder.join(format!("{address}.moving"));
        // first all of them aside, the new address of one may be the old one of another;
        // a picture is not worth stopping anything
        for (address, now) in &moved {
            let _ = match now {
                Some(_) => std::fs::rename(self.file(*address), aside(*address)),
                None => std::fs::remove_file(self.file(*address)),
            };
        }
        for (address, now) in moved {
            if let Some(now) = now {
                let _ = std::fs::rename(aside(address), self.file(now));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_follow_the_locomotives() {
        let folder = std::env::temp_dir().join(format!("hradlo-pictures-{}", std::process::id()));
        let p = Pictures::of(&folder.join("layout.json"));
        assert!(p.list().is_empty());
        let picture = [PNG, b"the rest"].concat();
        let old = Plan::test();
        let addresses: Vec<u16> = old.locomotives.iter().map(|l| l.address).collect();
        for a in &addresses[..3] {
            p.save(*a, &picture).unwrap();
        }
        assert_eq!(p.load(addresses[0]).as_ref(), Some(&picture));
        assert!(p.save(addresses[0], b"<svg>").is_err());

        let mut new = old.clone();
        new.locomotives[0].address = 9000;
        p.follow(&old, &new);
        let mut fewer = new.clone();
        fewer.locomotives.remove(1);
        p.follow(&new, &fewer);
        let left: Vec<u16> = p.list().into_keys().collect();
        assert_eq!(left, [addresses[2], 9000]);
        // exchanged addresses
        let other = [PNG, b"another one"].concat();
        p.save(9000, &other).unwrap();
        let mut swapped = fewer.clone();
        let third = swapped
            .locomotives
            .iter()
            .position(|l| l.address == addresses[2]);
        swapped.locomotives[0].address = addresses[2];
        swapped.locomotives[third.unwrap()].address = 9000;
        p.follow(&fewer, &swapped);
        assert_eq!(p.load(addresses[2]), Some(other));
        assert_eq!(p.load(9000), Some(picture));
        p.save(9000, b"").unwrap();
        p.save(9000, b"").unwrap();
        assert_eq!(p.list().len(), 1);
        let _ = std::fs::remove_dir_all(folder);
    }
}
