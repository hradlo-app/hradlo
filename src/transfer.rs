//! A whole profile in one file, to be taken to another computer: the plan, the values and
//! backups of decoders, what is known about the locomotives and their pictures. Where the
//! trains stand and the records of the operation stay here.

use crate::tr;
use std::collections::BTreeMap;
use std::path::Path;

use base64::prelude::{Engine, BASE64_STANDARD};
use serde::{Deserialize, Serialize};

use crate::decoders::{self, Decoders};
use crate::pictures::Pictures;
use crate::plan::{self, Plan};
use crate::service::{self, Service};

pub const EXTENSION: &str = "hradlo";
const FORMAT: u32 = 1;

#[derive(Serialize, Deserialize)]
pub struct Bundle {
    /// Version of this format; also tells the file from a plan.
    hradlo: u32,
    /// Checked by the same rules as any other plan.
    plan: serde_json::Value,
    #[serde(default)]
    decoders: Option<Decoders>,
    #[serde(default)]
    locomotives: Option<Service>,
    /// Address -> PNG in base64.
    #[serde(default)]
    pictures: BTreeMap<u16, String>,
}

impl Bundle {
    /// Everything that belongs to the plan in this file.
    pub fn of(file: &Path) -> Result<Self, String> {
        let plan = plan::load(file)?;
        let (values, known) = (decoders::file_for(file), service::file_for(file, false));
        let decoders = values.exists().then(|| decoders::load(&values));
        let locomotives = known.exists().then(|| service::load(&known));
        let pictures = Pictures::of(file);
        let addresses = pictures.list().into_keys();
        Ok(Bundle {
            hradlo: FORMAT,
            plan: serde_json::from_str(&plan.json()).map_err(|e| e.to_string())?,
            decoders: decoders.transpose()?,
            locomotives: locomotives.transpose()?,
            pictures: addresses
                .filter_map(|a| Some((a, BASE64_STANDARD.encode(pictures.load(a)?))))
                .collect(),
        })
    }

    /// None = something else, probably a plan alone.
    pub fn read(text: &str) -> Option<Result<Self, String>> {
        let v: serde_json::Value = serde_json::from_str(text).ok()?;
        let format = v.get("hradlo")?.as_u64();
        if format.is_none_or(|f| f > FORMAT.into()) {
            return Some(Err(tr!(
                "the file is from a newer version of Hradlo, update this one first",
                "soubor je z novější verze Hradla, nejdřív aktualizujte tuhle", "die Datei stammt aus einer neueren Version von Hradlo, aktualisieren Sie zuerst diese"
            )));
        }
        let bundle = serde_json::from_value(v).map_err(|e| {
            tr!(
                "the file with the profile is damaged: {e}",
                "soubor s profilem je poškozený: {e}",
                "die Datei mit dem Profil ist beschädigt: {e}"
            )
        });
        Some(bundle)
    }

    pub fn plan(&self) -> Result<Plan, String> {
        Plan::from_json(&self.plan.to_string()).map(Plan::with_drives)
    }

    /// Saves everything except the plan next to the plan in this file.
    pub fn save_next_to(&self, file: &Path) -> Result<(), String> {
        let failed = |e: std::io::Error| {
            tr!(
                "it can not be saved: {e}",
                "nejde uložit: {e}",
                "Speichern nicht möglich: {e}"
            )
        };
        if let Some(d) = &self.decoders {
            decoders::save(&decoders::file_for(file), d).map_err(failed)?;
        }
        if let Some(s) = &self.locomotives {
            service::save(&service::file_for(file, false), s).map_err(failed)?;
        }
        let pictures = Pictures::of(file);
        for (address, picture) in &self.pictures {
            let data = BASE64_STANDARD.decode(picture).map_err(|e| e.to_string())?;
            pictures.save(*address, &data)?;
        }
        Ok(())
    }

    pub fn json(&self) -> String {
        serde_json::to_string(self).expect("a profile can always be serialized")
    }
}
