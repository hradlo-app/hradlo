//! Layouts of the user. Each has a folder of its own on this computer with the plan and
//! everything that belongs to it, so the program itself knows no layout:
//!
//! ```text
//! Hradlo/settings.json                         language, the layout used last
//! Hradlo/profiles/garden/layout.json           the plan
//! Hradlo/profiles/garden/layout.decoders.json  and other files next to it
//! Hradlo/deleted/garden                        a deleted layout can be put back by hand
//! ```
//!
//! The name of the layout is in its plan, the folder is only named after it. No two layouts
//! have the same name.

use std::io;
use std::path::{Path, PathBuf};

use chrono::Local;

use crate::plan::{self, Plan};
use crate::transfer::{self, Bundle};
use crate::{lang, settings, tr};

const FILE: &str = "layout.json";
/// The layout used last.
const CHOSEN: &str = "layout";

pub struct Profiles {
    folder: PathBuf,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    /// Name of its folder.
    pub id: String,
    pub name: String,
}

/// A small layout to begin with, in the language of the program.
pub fn example() -> Plan {
    fn translate(v: &mut serde_json::Value) {
        use serde_json::Value;
        match v {
            Value::String(s) => {
                if let [english, czech, german] = s.split('|').collect::<Vec<_>>()[..] {
                    *s = match lang::get() {
                        lang::Language::English => english,
                        lang::Language::Czech => czech,
                        lang::Language::German => german,
                    }
                    .into();
                }
            }
            Value::Array(a) => a.iter_mut().for_each(translate),
            Value::Object(o) => o.values_mut().for_each(translate),
            _ => {}
        }
    }
    let mut plan = serde_json::from_str(include_str!("example.json")).expect("a valid example");
    translate(&mut plan);
    serde_json::from_value(plan).expect("a valid example")
}

/// "Naše kolejiště" -> "nase-kolejiste"; usable as a folder in every system.
fn folder_name(name: &str) -> String {
    const PLAIN: [(&str, char); 14] = [
        ("áä", 'a'),
        ("č", 'c'),
        ("ď", 'd'),
        ("éěë", 'e'),
        ("í", 'i'),
        ("ľĺ", 'l'),
        ("ň", 'n'),
        ("óôö", 'o'),
        ("řŕ", 'r'),
        ("š", 's'),
        ("ť", 't'),
        ("úůü", 'u'),
        ("ý", 'y'),
        ("ž", 'z'),
    ];
    let plain = |c: char| PLAIN.iter().find(|p| p.0.contains(c)).map_or(c, |p| p.1);
    let mut id = String::new();
    for c in name.to_lowercase().chars().map(plain) {
        if c.is_ascii_alphanumeric() {
            id.push(c);
        } else if !id.is_empty() && !id.ends_with('-') {
            id.push('-');
        }
    }
    let id = id.trim_end_matches('-');
    // names of devices in Windows are short
    match id.len() {
        0..=4 => format!("layout-{id}").trim_end_matches('-').into(),
        _ => id.into(),
    }
}

/// Names that a person would not tell apart.
fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

fn cannot(what: String, e: io::Error) -> String {
    format!("{what}: {e}")
}

impl Profiles {
    /// None = the system does not say where files of the user belong.
    pub fn of_user() -> Option<Self> {
        let env = |k| {
            std::env::var_os(k)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        let folder = if cfg!(target_os = "macos") {
            env("HOME")?.join("Library/Application Support")
        } else if cfg!(windows) {
            env("APPDATA")?
        } else {
            env("XDG_CONFIG_HOME").or_else(|| Some(env("HOME")?.join(".config")))?
        };
        Some(Self::at(folder.join("Hradlo")))
    }

    pub fn at(folder: PathBuf) -> Self {
        Profiles { folder }
    }

    pub fn settings(&self) -> PathBuf {
        self.folder.join("settings.json")
    }

    /// An older version kept them next to its only layout. Has to be done before the
    /// language is read.
    pub fn take_over_settings(&self) {
        let old = self.folder.join("layout.settings.json");
        if old.exists() && !self.settings().exists() {
            let _ = std::fs::rename(old, self.settings());
        }
    }

    /// Folder with all files of one layout.
    pub fn folder(&self, id: &str) -> PathBuf {
        self.folder.join("profiles").join(id)
    }

    /// File with the plan; the others are next to it.
    pub fn file(&self, id: &str) -> PathBuf {
        self.folder(id).join(FILE)
    }

    /// All layouts by their names. One with a damaged plan is there too. A folder copied by
    /// hand may bring a name that is already there, it is then shown with that folder.
    pub fn list(&self) -> Vec<Profile> {
        let folders = std::fs::read_dir(self.folder.join("profiles"));
        let ids = folders.into_iter().flatten().flatten();
        let mut all: Vec<Profile> = ids
            .filter_map(|f| f.file_name().into_string().ok())
            .filter(|id| self.file(id).is_file())
            .map(|id| Profile {
                name: plan::load(&self.file(&id)).map_or_else(|_| id.clone(), |p| p.name),
                id,
            })
            .collect();
        all.sort_by_key(|p| (p.name.to_lowercase(), p.id.clone()));
        for i in 1..all.len() {
            if all[..i].iter().any(|p| same(&p.name, &all[i].name)) {
                all[i].name = format!("{} ({})", all[i].name, all[i].id);
            }
        }
        all
    }

    /// The layout used last, otherwise the first one.
    pub fn chosen(&self) -> Option<String> {
        let all = self.list();
        let last = settings::get(&self.settings(), CHOSEN);
        let known = last.filter(|id| all.iter().any(|p| p.id == *id));
        known.or_else(|| Some(all.first()?.id.clone()))
    }

    /// Accepts the folder of the layout as well as its name.
    pub fn find(&self, text: &str) -> Result<String, String> {
        let all = self.list();
        let found = all.iter().find(|p| p.id == text);
        let found = found.or_else(|| all.iter().find(|p| p.name == text));
        found.map(|p| p.id.clone()).ok_or(tr!(
            "there is no profile {text}",
            "profil {text} neexistuje",
            "das Profil {text} gibt es nicht"
        ))
    }

    pub fn choose(&self, id: &str) -> Result<(), String> {
        settings::set(&self.settings(), CHOSEN, id).map_err(|e| {
            cannot(
                tr!(
                    "the choice can not be saved",
                    "výběr se nepodařilo uložit",
                    "die Auswahl kann nicht gespeichert werden"
                ),
                e,
            )
        })
    }

    /// Before the first use: takes over the layout of an older version, which had only
    /// one, and gives a new user the example.
    pub fn prepare(&self) -> Result<(), String> {
        if self.folder.join(FILE).is_file() {
            self.take_over().map_err(|e| {
                cannot(
                    tr!(
                        "the profile from the older version can not be moved",
                        "profil ze starší verze se nepodařilo přesunout",
                        "das Profil aus der älteren Version kann nicht verschoben werden"
                    ),
                    e,
                )
            })?;
        }
        if self.list().is_empty() {
            self.create(&example())?;
        }
        Ok(())
    }

    /// Moves layout.json and the files next to it. The plan goes last, so that an
    /// interrupted move is finished the next time.
    fn take_over(&self) -> io::Result<()> {
        let old = self.folder.join(FILE);
        let plan = plan::load(&old).unwrap_or_default();
        let id = self.free(&plan.name);
        std::fs::create_dir_all(self.folder(&id))?;
        for f in std::fs::read_dir(&self.folder)?.flatten() {
            let Ok(name) = f.file_name().into_string() else {
                continue;
            };
            if name.starts_with("layout.") && name != FILE {
                std::fs::rename(f.path(), self.folder(&id).join(name))?;
            }
        }
        std::fs::rename(old, self.file(&id))?;
        let _ = self.choose(&id);
        Ok(())
    }

    /// Name of a folder where no layout is yet.
    fn free(&self, name: &str) -> String {
        let id = folder_name(name);
        let numbered = (2..).map(|n| format!("{id}-{n}"));
        let mut all = std::iter::once(id.clone()).chain(numbered);
        all.find(|id| !self.file(id).exists())
            .expect("there is always another number")
    }

    /// The user may not give a layout the name of another one than `own`.
    fn check_name(&self, name: &str, own: Option<&str>) -> Result<(), String> {
        let mut others = self.list().into_iter().filter(|p| Some(&*p.id) != own);
        match others.any(|p| same(&p.name, name)) {
            true => Err(tr!(
                "there already is a profile named {}, choose another name",
                "profil s názvem {} už existuje, zvolte jiný",
                "ein Profil mit dem Namen {} gibt es bereits, wählen Sie einen anderen",
                name.trim()
            )),
            false => Ok(()),
        }
    }

    /// A name that comes from a file or from the example gets a number when it is taken.
    fn free_name(&self, name: &str) -> String {
        let all = self.list();
        let numbered = (2..).map(|n| {
            let number = format!(" {n}");
            let most = plan::MAX_NAME - number.len();
            name.chars().take(most).collect::<String>() + &number
        });
        let mut names = std::iter::once(name.to_string()).chain(numbered);
        names
            .find(|n| !all.iter().any(|p| same(&p.name, n)))
            .expect("there is always another number")
    }

    /// Saves a new layout and chooses it.
    pub fn create(&self, plan: &Plan) -> Result<String, String> {
        // the same rules as for a plan from the editor
        let mut plan = Plan::from_json(&plan.json())?;
        plan.name = self.free_name(&plan.name);
        let id = self.free(&plan.name);
        plan::save(&self.file(&id), &plan).map_err(|e| {
            cannot(
                tr!(
                    "it can not be saved",
                    "nejde uložit",
                    "Speichern nicht möglich"
                ),
                e,
            )
        })?;
        self.choose(&id)?;
        Ok(id)
    }

    /// Another layout with the same plan and everything known about the locomotives, for
    /// example to try changes. Where the trains stand is not copied.
    pub fn copy(&self, id: &str, name: &str) -> Result<String, String> {
        if name.is_empty() {
            return Err(tr!(
                "fill in the name",
                "vyplňte název",
                "geben Sie den Namen ein"
            ));
        }
        self.unpack(&Bundle::of(&self.file(id))?, name)
    }

    /// A new profile from a whole one; it keeps its name when no other is given.
    fn unpack(&self, bundle: &Bundle, name: &str) -> Result<String, String> {
        let mut plan = bundle.plan()?;
        if !name.is_empty() {
            self.check_name(name, None)?;
            plan.name = name.into();
        }
        let new = self.create(&plan)?;
        bundle.save_next_to(&self.file(&new))?;
        Ok(new)
    }

    /// Saves the whole profile to one file in the folder and returns the file.
    pub fn export(&self, id: &str, folder: &Path) -> Result<PathBuf, String> {
        let bundle = Bundle::of(&self.file(id))?;
        let name = folder_name(&bundle.plan()?.name);
        let date = Local::now().format("%Y-%m-%d");
        let numbered = (1..).map(|n| match n {
            1 => folder.join(format!("{name}-{date}.{}", transfer::EXTENSION)),
            n => folder.join(format!("{name}-{date}-{n}.{}", transfer::EXTENSION)),
        });
        let mut free = numbered.skip_while(|f| f.exists());
        let file = free.next().expect("there is always another number");
        plan::write(&file, &bundle.json()).map_err(|e| {
            cannot(
                tr!(
                    "it can not be saved",
                    "nejde uložit",
                    "Speichern nicht möglich"
                ),
                e,
            )
        })?;
        Ok(file)
    }

    /// The folder keeps its name, only the plan is changed.
    pub fn rename(&self, id: &str, name: &str) -> Result<(), String> {
        let mut plan = plan::load(&self.file(id))?;
        self.check_name(name, Some(id))?;
        plan.name = name.into();
        let plan = Plan::from_json(&plan.json())?;
        plan::save(&self.file(id), &plan).map_err(|e| {
            cannot(
                tr!(
                    "it can not be saved",
                    "nejde uložit",
                    "Speichern nicht möglich"
                ),
                e,
            )
        })
    }

    /// Only moves the folder aside, the user can put it back.
    pub fn delete(&self, id: &str) -> Result<(), String> {
        let deleted = self.folder.join("deleted");
        let move_aside = || {
            std::fs::create_dir_all(&deleted)?;
            let mut places = (1..).map(|n| match n {
                1 => deleted.join(id),
                n => deleted.join(format!("{id}-{n}")),
            });
            let place = places.find(|p| !p.exists());
            std::fs::rename(
                self.folder(id),
                place.expect("there is always another number"),
            )
        };
        move_aside().map_err(|e| {
            cannot(
                tr!(
                    "it can not be deleted",
                    "nejde smazat",
                    "Löschen nicht möglich"
                ),
                e,
            )
        })?;
        // there is always something to choose from
        self.prepare()
    }
}

/// The plan in this file is getting another name in the editor. A file that is not among
/// the profiles can have any.
pub fn check_new_name(file: &Path, name: &str) -> Result<(), String> {
    let place = || {
        let folder = file.parent()?;
        let all = folder.parent().filter(|f| f.ends_with("profiles"))?;
        Some((
            Profiles::at(all.parent()?.into()),
            folder.file_name()?.to_str()?,
        ))
    };
    match place() {
        Some((profiles, id)) => profiles.check_name(name, Some(id)),
        None => Ok(()),
    }
}

/// A request of the start screen about the layouts, in JSON.
pub fn request(profiles: &Profiles, json: &str) -> Result<(), String> {
    let r: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let text = |key: &str| r[key].as_str().unwrap_or("").trim().to_string();
    let name = text("name");
    let current = || {
        profiles.chosen().ok_or(tr!(
            "no profile is chosen",
            "není vybraný žádný profil",
            "kein Profil ist ausgewählt"
        ))
    };
    let named = |mut plan: Plan| {
        // a file has a name of its own
        if !name.is_empty() {
            profiles.check_name(&name, None)?;
            plan.name = name.clone();
        }
        profiles.create(&plan).map(|_| ())
    };
    match text("do").as_str() {
        "choose" => profiles.choose(&profiles.find(&text("id"))?),
        "example" => named(example()),
        "empty" => named(Plan::default()),
        "file" => match Bundle::read(&text("text")) {
            Some(bundle) => profiles.unpack(&bundle?, &name).map(|_| ()),
            None => named(Plan::from_json(&text("text"))?),
        },
        "export" => {
            let id = current()?;
            let folder = downloads().unwrap_or_else(|| profiles.folder(&id));
            profiles.export(&id, &folder)?;
            show(&folder)
        }
        "copy" => profiles.copy(&current()?, &name).map(|_| ()),
        "rename" => profiles.rename(&current()?, &name),
        "delete" => profiles.delete(&current()?),
        "show" => show(&profiles.folder(&current()?)),
        _ => Err(tr!(
            "unknown command",
            "neznámý povel",
            "unbekannter Befehl"
        )),
    }
}

/// Where the system keeps files from elsewhere; the user finds them there easily.
fn downloads() -> Option<PathBuf> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?;
    Some(PathBuf::from(home).join("Downloads")).filter(|f| f.is_dir())
}

/// Opens a folder in the file manager of the system.
fn show(folder: &Path) -> Result<(), String> {
    open(folder.as_os_str()).map_err(|e| {
        cannot(
            tr!(
                "the folder {} can not be opened",
                "složku {} nejde otevřít",
                "der Ordner {} kann nicht geöffnet werden",
                folder.display()
            ),
            e,
        )
    })
}

/// Opens a folder or an address in the program that the system has for it.
pub fn open(what: &std::ffi::OsStr) -> std::io::Result<()> {
    let program = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    let run = std::process::Command::new(program).arg(what).spawn();
    run.map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pictures::Pictures;
    use crate::{decoders, service};

    struct Folder(Profiles);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = format!("hradlo-{name}-{}", std::process::id());
            Folder(Profiles::at(std::env::temp_dir().join(folder)))
        }

        fn names(&self) -> Vec<String> {
            self.0.list().into_iter().map(|p| p.name).collect()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0.folder);
        }
    }

    #[test]
    fn folder_names() {
        for (name, folder) in [
            ("Naše kolejiště", "nase-kolejiste"),
            ("  Garden / 2026 ", "garden-2026"),
            ("../../etc", "layout-etc"),
            ("CON", "layout-con"),
            ("Модель", "layout"),
        ] {
            assert_eq!(folder_name(name), folder);
        }
    }

    #[test]
    fn first_start_has_the_example() {
        let f = Folder::new("first");
        f.0.prepare().unwrap();
        assert_eq!(f.names(), ["Example"]);
        assert_eq!(f.0.chosen().as_deref(), Some("example"));
        f.0.prepare().unwrap();
        assert_eq!(f.names().len(), 1);
    }

    #[test]
    fn layout_of_an_older_version_is_taken_over() {
        let f = Folder::new("older");
        let folder = &f.0.folder;
        plan::save(&folder.join(FILE), &Plan::test()).unwrap();
        for (file, text) in [
            ("layout.backup.json", "backup"),
            ("layout.trains.json", "trains"),
            ("layout.settings.json", "{\"language\":\"cs\"}"),
            ("notes.txt", "mine"),
        ] {
            std::fs::write(folder.join(file), text).unwrap();
        }
        f.0.take_over_settings();
        f.0.prepare().unwrap();
        let id = f.0.chosen().unwrap();
        assert_eq!((id.as_str(), f.names().len()), ("layout", 1));
        assert_eq!(plan::load(&f.0.file(&id)), Ok(Plan::test()));
        let read = |p: PathBuf| std::fs::read_to_string(p).unwrap();
        assert_eq!(read(f.0.folder(&id).join("layout.backup.json")), "backup");
        assert_eq!(read(f.0.folder(&id).join("layout.trains.json")), "trains");
        assert_eq!(read(folder.join("notes.txt")), "mine");
        let language = settings::get(&f.0.settings(), "language");
        assert_eq!(language.as_deref(), Some("cs"));
        assert!(!folder.join(FILE).exists());
        // another layout put there does not overwrite the first one
        plan::save(&folder.join(FILE), &Plan::test()).unwrap();
        f.0.prepare().unwrap();
        assert_eq!(f.names().len(), 2);
    }

    #[test]
    fn layouts_are_managed() {
        let f = Folder::new("managed");
        f.0.prepare().unwrap();
        let ask = |r: serde_json::Value| request(&f.0, &r.to_string());
        use serde_json::json;
        ask(json!({"do": "empty", "name": "Garden"})).unwrap();
        assert_eq!(f.0.chosen().as_deref(), Some("garden"));
        assert_eq!(f.names(), ["Example", "Garden"]);
        // no name twice, not even in other letters
        for taken in ["Garden", " garden ", "EXAMPLE"] {
            for what in ["empty", "example", "copy"] {
                assert!(ask(json!({"do": what, "name": taken})).is_err(), "{taken}");
            }
        }
        assert!(ask(json!({"do": "rename", "name": "Example"})).is_err());
        ask(json!({"do": "rename", "name": "garden"})).unwrap();
        ask(json!({"do": "rename", "name": "Garden"})).unwrap();
        let garden = f.0.file("garden");
        assert!(check_new_name(&garden, "example").is_err());
        assert_eq!(check_new_name(&garden, "Garden"), Ok(()));
        assert_eq!(check_new_name(Path::new("plan.json"), "Example"), Ok(()));
        // a name that nobody has typed gets a number
        ask(json!({"do": "example", "name": ""})).unwrap();
        assert_eq!(f.0.chosen().as_deref(), Some("example-2"));
        assert_eq!(f.names(), ["Example", "Example 2", "Garden"]);
        // a folder copied by hand
        let copied = f.0.file("by-hand");
        std::fs::create_dir_all(copied.parent().unwrap()).unwrap();
        std::fs::copy(&garden, &copied).unwrap();
        assert_eq!(f.names()[2..], ["Garden", "Garden (garden)"]);
        std::fs::remove_dir_all(copied.parent().unwrap()).unwrap();
        ask(json!({"do": "rename", "name": "Cellar"})).unwrap();
        ask(json!({"do": "choose", "id": "example"})).unwrap();
        let file = f.0.file("example");
        decoders::save(&decoders::file_for(&file), &decoders::Decoders::default()).unwrap();
        let picture = b"\x89PNG\r\n\x1a\nthe rest";
        Pictures::of(&file).save(11, picture).unwrap();
        let mut known = service::Service::default();
        known.locomotives.entry(11).or_default().run = 5.0;
        service::save(&service::file_for(&file, false), &known).unwrap();
        ask(json!({"do": "copy", "name": "Trial"})).unwrap();
        assert_eq!(f.names(), ["Cellar", "Example", "Garden", "Trial"]);
        let copy = f.0.file("trial");
        let mut plan = plan::load(&copy).unwrap();
        let whole = |file: &Path| {
            assert!(decoders::file_for(file).exists());
            assert_eq!(Pictures::of(file).load(11).unwrap(), picture);
            assert_eq!(
                service::load(&service::file_for(file, false)),
                Ok(known.clone())
            );
        };
        whole(&copy);
        plan.name = "Example".into();
        assert_eq!(plan, plan::load(&file).unwrap());
        ask(json!({"do": "file", "name": "", "text": Plan::test().json()})).unwrap();
        assert_eq!(f.names()[3], "Layout");
        ask(json!({"do": "delete"})).unwrap();
        // the whole profile in one file
        let first = f.0.export("trial", &f.0.folder).unwrap();
        let moved = f.0.export("trial", &f.0.folder).unwrap();
        assert_ne!(first, moved);
        let text = std::fs::read_to_string(&moved).unwrap();
        assert!(ask(
            json!({"do": "file", "name": "", "text": text.replace("\"hradlo\":1", "\"hradlo\":2")})
        )
        .is_err());
        ask(json!({"do": "file", "name": "Moved", "text": text})).unwrap();
        assert_eq!(f.0.chosen().as_deref(), Some("moved"));
        whole(&f.0.file("moved"));
        ask(json!({"do": "delete"})).unwrap();
        assert_eq!(f.names().len(), 4);
        assert!(f.0.folder.join("deleted/layout").join(FILE).exists());

        for wrong in [
            json!({"do": "empty", "name": "x".repeat(61)}),
            json!({"do": "file", "name": "Damaged", "text": "{}"}),
            json!({"do": "choose", "id": "../deleted/layout"}),
            json!({"do": "copy", "name": " "}),
            json!({"do": "rename", "name": ""}),
            json!({"do": "nonsense"}),
        ] {
            assert!(ask(wrong.clone()).is_err(), "{wrong}");
        }
        assert_eq!(f.names().len(), 4);
        // the last one is replaced by the example
        for _ in 0..4 {
            ask(json!({"do": "delete"})).unwrap();
        }
        assert_eq!(f.names(), ["Example"]);
    }

    #[test]
    fn damaged_layout_stays_in_the_list() {
        let f = Folder::new("damaged");
        f.0.prepare().unwrap();
        std::fs::write(f.0.file("example"), "{").unwrap();
        assert_eq!(f.names(), ["example"]);
        assert!(f.0.rename("example", "Other").is_err());
        f.0.prepare().unwrap();
        assert_eq!(f.names().len(), 1);
    }
}
