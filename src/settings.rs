//! What the program remembers for the user apart from the layouts: a small JSON file
//! with texts, for example the language.

use std::io::{self, ErrorKind};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde_json::{json, Map, Value};

fn all(file: &Path) -> Map<String, Value> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

pub fn get(file: &Path, key: &str) -> Option<String> {
    Some(all(file).get(key)?.as_str()?.into())
}

/// The window, the panel and the access of tablets save from different threads.
static SAVING: Mutex<()> = Mutex::new(());

/// The other settings stay as they are.
pub fn set(file: &Path, key: &str, value: &str) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let _one = SAVING.lock().unwrap_or_else(PoisonError::into_inner);
    // a file that is there but can not be read now must not be replaced by an empty one
    let text = match std::fs::read_to_string(file) {
        Err(e) if !matches!(e.kind(), ErrorKind::NotFound | ErrorKind::InvalidData) => {
            return Err(e);
        }
        text => text.unwrap_or_default(),
    };
    let mut settings: Map<String, Value> = serde_json::from_str(&text).unwrap_or_default();
    settings.insert(key.into(), json!(value));
    let new_file = file.with_extension(format!("{}.new", std::process::id()));
    std::fs::write(&new_file, Value::Object(settings).to_string())?;
    std::fs::rename(new_file, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_do_not_disturb_each_other() {
        let folder = std::env::temp_dir().join(format!("hradlo-settings-{}", std::process::id()));
        let file = folder.join("settings.json");
        assert_eq!(get(&file, "language"), None);
        set(&file, "language", "cs").unwrap();
        set(&file, "layout", "garden").unwrap();
        set(&file, "language", "en").unwrap();
        assert_eq!(get(&file, "language").as_deref(), Some("en"));
        assert_eq!(get(&file, "layout").as_deref(), Some("garden"));
        std::thread::scope(|t| {
            for n in 0..8 {
                let (file, key) = (&file, format!("key{n}"));
                t.spawn(move || (0..20).for_each(|i| set(file, &key, &i.to_string()).unwrap()));
            }
        });
        assert!((0..8).all(|n| get(&file, &format!("key{n}")).as_deref() == Some("19")));
        assert_eq!(get(&file, "layout").as_deref(), Some("garden"));
        std::fs::write(&file, "damaged").unwrap();
        assert_eq!(get(&file, "layout"), None);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
