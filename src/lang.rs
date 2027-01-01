//! Language of the texts for the user: English, Czech or German.
//!
//! Every text has all versions next to each other, so the compiler makes sure that none is
//! missing: `tr!("section {n}", "úsek {n}", "Abschnitt {n}")`, or [`pick`] for a text without
//! values.
//! The pages do the same, see `web/lang.js`. The language belongs to the whole program,
//! so all open panels, the menu bar and the terminal always use the same one.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

use crate::settings;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    English,
    Czech,
    German,
}

use Language::{Czech, English, German};

/// All of them, each with its own name, which is never translated.
pub const LANGUAGES: [(Language, &str); 3] = [
    (English, "English"),
    (Czech, "Čeština"),
    (German, "Deutsch"),
];

/// Index into `LANGUAGES`.
static NOW: AtomicU8 = AtomicU8::new(0);
/// Where the choice is remembered.
static FILE: OnceLock<PathBuf> = OnceLock::new();
const KEY: &str = "language";

/// `format!` in the language of the program: the English text, the Czech and the German one.
#[macro_export]
macro_rules! tr {
    ($english:literal, $czech:literal, $german:literal $(, $value:expr)* $(,)?) => {
        match $crate::lang::get() {
            $crate::lang::Language::English => format!($english $(, $value)*),
            $crate::lang::Language::Czech => format!($czech $(, $value)*),
            $crate::lang::Language::German => format!($german $(, $value)*),
        }
    };
}

/// One of the fixed texts.
pub fn pick(english: &'static str, czech: &'static str, german: &'static str) -> &'static str {
    match get() {
        English => english,
        Czech => czech,
        German => german,
    }
}

/// A text for constants, where [`pick`] can not be called: English, Czech, German.
pub struct Text(pub &'static str, pub &'static str, pub &'static str);

impl Text {
    pub fn get(&self) -> &'static str {
        pick(self.0, self.1, self.2)
    }
}

pub fn get() -> Language {
    LANGUAGES[usize::from(NOW.load(Ordering::Relaxed))].0
}

/// For this run only.
pub fn set(language: Language) {
    let index = LANGUAGES.iter().position(|(l, _)| *l == language);
    NOW.store(index.unwrap_or(0) as u8, Ordering::Relaxed);
}

/// The user has chosen a language: use it and remember it for the next time.
pub fn choose(language: Language) {
    set(language);
    if let Some(Err(e)) = FILE.get().map(|f| settings::set(f, KEY, language.id())) {
        eprintln!(
            "{}",
            tr!(
                "The language could not be saved: {e}",
                "Jazyk se nepodařilo uložit: {e}",
                "Die Sprache konnte nicht gespeichert werden: {e}"
            )
        );
    }
}

/// The language chosen last time, otherwise that of the system. `file` = settings where
/// the choice is remembered.
pub fn start(file: Option<PathBuf>) {
    set(file.as_deref().and_then(stored).unwrap_or_else(of_system));
    if let Some(f) = file {
        let _ = FILE.set(f);
    }
}

/// Czech for everybody who has it among the languages of the system, even if not as the
/// first one: the signals are Czech. Otherwise the first language that the program has.
pub fn of_system() -> Language {
    from_preferences(sys_locale::get_locales())
}

fn from_preferences(locales: impl Iterator<Item = String>) -> Language {
    let known = |l: String| Language::from_id(l.split(['-', '_', '.']).next()?);
    let known: Vec<_> = locales.filter_map(known).collect();
    match known.contains(&Czech) {
        true => Czech,
        false => known.first().copied().unwrap_or(English),
    }
}

fn stored(file: &Path) -> Option<Language> {
    Language::from_id(&settings::get(file, KEY)?)
}

impl Language {
    pub fn id(self) -> &'static str {
        match self {
            English => "en",
            Czech => "cs",
            German => "de",
        }
    }

    pub fn from_id(id: &str) -> Option<Language> {
        let mut all = LANGUAGES.iter().map(|(l, _)| *l);
        all.find(|l| l.id() == id)
    }
}

/// A page with the language written into its first tag.
pub fn page(html: &str) -> String {
    let tag = format!("<html lang=\"{}\">", get().id());
    html.replacen("<html lang=\"en\">", &tag, 1)
}

// These tests must not change the language, others run at the same time.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_of_the_system() {
        let from = |l: &[&str]| from_preferences(l.iter().map(|l| l.to_string()));
        assert_eq!(from(&["cs-CZ"]), Czech);
        assert_eq!(from(&["en-CZ", "cs-CZ"]), Czech);
        assert_eq!(from(&["cs_CZ.UTF-8"]), Czech);
        assert_eq!(from(&["en-CZ", "de"]), English);
        assert_eq!(from(&["de-AT", "en"]), German);
        assert_eq!(from(&["fr", "de_DE.UTF-8"]), German);
        assert_eq!(from(&["de", "cs"]), Czech);
        assert_eq!(from(&["csb-PL", "C"]), English);
        assert_eq!(from(&[]), English);
    }

    #[test]
    fn choice_is_remembered() {
        let folder = std::env::temp_dir().join(format!("hradlo-language-{}", std::process::id()));
        let file = folder.join("layout.settings.json");
        assert_eq!(stored(&file), None);
        for language in [Czech, German, English] {
            settings::set(&file, KEY, language.id()).unwrap();
            assert_eq!(stored(&file), Some(language));
        }
        std::fs::write(&file, "{\"language\":\"xx\"}").unwrap();
        assert_eq!(stored(&file), None);
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// Arguments of a call whose first bracket is at the beginning, without nested ones.
    fn arguments(code: &str) -> usize {
        // open brackets and quotes; "$" is an expression in a text
        let (mut open, mut commas) = (Vec::new(), 0);
        let mut chars = code.chars().peekable();
        while let Some(c) = chars.next() {
            let text = open
                .last()
                .copied()
                .filter(|o| ['"', '`', '\''].contains(o));
            match (text, c) {
                (Some(_), '\\') => {
                    chars.next();
                }
                (Some('`'), '$') if chars.peek() == Some(&'{') => {
                    chars.next();
                    open.push('$');
                }
                (Some(o), c) if o == c => {
                    open.pop();
                }
                (Some(_), _) => {}
                (None, '(' | '[' | '{' | '"' | '`' | '\'') => open.push(c),
                (None, ')' | ']' | '}') => {
                    open.pop();
                    if open.is_empty() {
                        return commas + 1;
                    }
                }
                (None, ',') if open.len() == 1 => commas += 1,
                _ => {}
            }
        }
        panic!("{}", code.lines().next().unwrap_or_default());
    }

    /// Texts of the pages without an English or a German version.
    #[test]
    fn pages_in_all_languages() {
        for (file, text) in [
            ("panel.html", include_str!("web/panel.html")),
            ("start.html", include_str!("web/start.html")),
            ("start.js", include_str!("web/start.js")),
            ("board.html", include_str!("web/board.html")),
            ("panel.css", include_str!("web/panel.css")),
            ("panel.js", include_str!("web/panel.js")),
            ("zoom.js", include_str!("web/zoom.js")),
            ("menu.js", include_str!("web/menu.js")),
            ("titlebar.js", include_str!("web/titlebar.js")),
            ("legend.js", include_str!("web/legend.js")),
            ("routetable.js", include_str!("web/routetable.js")),
            ("arrows.js", include_str!("web/arrows.js")),
            ("marks.js", include_str!("web/marks.js")),
            ("wagons.js", include_str!("web/wagons.js")),
            ("sounds.js", include_str!("web/sounds.js")),
            ("sizes.js", include_str!("web/sizes.js")),
            ("compact.js", include_str!("web/compact.js")),
            ("driving.js", include_str!("web/driving.js")),
            ("ride.js", include_str!("web/ride.js")),
            ("editor.js", include_str!("web/editor.js")),
            ("trains.js", include_str!("web/trains.js")),
            ("journey.js", include_str!("web/journey.js")),
            ("lists.js", include_str!("web/lists.js")),
            ("drawings.js", include_str!("web/drawings.js")),
            ("service.js", include_str!("web/service.js")),
            ("statistics.js", include_str!("web/statistics.js")),
            ("guide.js", include_str!("web/guide.js")),
            ("chapters.js", include_str!("web/chapters.js")),
            ("about.js", include_str!("web/about.js")),
            ("tablet.js", include_str!("web/tablet.js")),
            ("pair.html", include_str!("web/pair.html")),
            ("clock.js", include_str!("web/clock.js")),
            ("stations.js", include_str!("web/stations.js")),
            ("signals.js", include_str!("web/signals.js")),
            ("signal-pictures.js", include_str!("web/signal-pictures.js")),
            ("group.js", include_str!("web/group.js")),
            ("decoders.js", include_str!("web/decoders.js")),
            ("definitions.js", include_str!("web/definitions.js")),
        ] {
            assert_eq!(
                text.matches(" data-cs").count(),
                text.matches(" data-de").count(),
                "{file}"
            );
            for (at, _) in text.match_indices("say(") {
                let call = &text[at + 3..];
                assert_eq!(
                    arguments(call),
                    3,
                    "{file}: {}",
                    call.lines().next().unwrap()
                );
            }
            let mut before = "";
            for line in text.lines() {
                let czech = line
                    .chars()
                    .any(|c| "ěščřžýáíéúůďťňĚŠČŘŽÝÁÍÉÚŮĎŤŇ".contains(c));
                let both = |l: &str| {
                    // a rule of the style for Czech stands next to the English one
                    let marks = ["say(", "data-cs", ":lang(cs)"];
                    marks.iter().any(|m| l.contains(m))
                };
                // the name of the language itself is never translated
                let fine = both(line) || both(before) || line.contains("Čeština");
                assert!(!czech || fine, "{file}: {line}");
                before = line;
            }
        }
    }
}
