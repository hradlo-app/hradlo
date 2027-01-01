//! Looks of the plan by the control panels of real railways. Only the plan changes, the rest
//! of the application is the same in all of them. Colors and shapes are in `src/web/looks.css`,
//! those of the first one in `src/web/panel.css`.

use serde_json::json;

use crate::lang::pick;

pub struct Look {
    pub id: &'static str,
    english: &'static str,
    czech: &'static str,
    german: &'static str,
}

const fn look(
    id: &'static str,
    english: &'static str,
    czech: &'static str,
    german: &'static str,
) -> Look {
    Look {
        id,
        english,
        czech,
        german,
    }
}

pub const LOOKS: [Look; 4] = [
    look("jop", "JOP (Czechia)", "JOP (Česko)", "JOP (Tschechien)"),
    look(
        "desk",
        "Relay desk (ČSD)",
        "Reléový pult (ČSD)",
        "Relaisstellpult (ČSD)",
    ),
    look(
        "estw",
        "ESTW (Germany)",
        "ESTW (Německo)",
        "ESTW (Deutschland)",
    ),
    look(
        "iecc",
        "IECC (Great Britain)",
        "IECC (Velká Británie)",
        "IECC (Großbritannien)",
    ),
];

impl Look {
    pub fn name(&self) -> &'static str {
        pick(self.english, self.czech, self.german)
    }
}

/// The look with this name, or the first one.
pub fn known(id: &str) -> &'static str {
    let look = LOOKS.iter().find(|l| l.id == id);
    look.unwrap_or(&LOOKS[0]).id
}

/// Writes the list of looks into a page.
pub fn fill(page: &str) -> String {
    let all = LOOKS.iter().map(|l| json!({"id": l.id, "name": l.name()}));
    page.replace("/*looks*/[]", &json!(all.collect::<Vec<_>>()).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::web;

    fn luminance(color: &str) -> f64 {
        let hex: Vec<u32> = color[1..]
            .chars()
            .map(|c| c.to_digit(16).unwrap())
            .collect();
        let part = |i: usize| match hex.len() {
            3 | 4 => hex[i] * 17,
            _ => hex[2 * i] * 16 + hex[2 * i + 1],
        };
        let linear = |i| {
            let c = f64::from(part(i)) / 255.0;
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(0) + 0.7152 * linear(1) + 0.0722 * linear(2)
    }

    fn contrast(a: &str, b: &str) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    /// The color of a look; what it does not have comes from the first one.
    fn color(id: &str, name: &str) -> &'static str {
        let own = web::LOOKS.split_once(&format!("[data-look={id}] :is(#plan,.sample){{"));
        let usual = web::STYLE.split_once(":root{").unwrap().1;
        let find = |css: &'static str| {
            let (block, _) = css.split_once('}')?;
            let (_, value) = block.split_once(&format!("{name}:"))?;
            value.split(';').next()
        };
        own.and_then(|(_, css)| find(css))
            .or_else(|| find(usual))
            .unwrap_or_else(|| panic!("{id}: {name}"))
    }

    /// Texts and states of tracks can be seen in every look.
    #[test]
    fn colors_of_looks() {
        for (front, back, least) in [
            ("--text", "--bg", 7.0),
            ("--text", "--panel", 7.0),
            ("--text", "--raised", 7.0),
            ("--muted", "--panel", 4.5),
            ("--error", "--panel", 4.5),
            ("--accent", "--panel", 4.5),
            ("--on-accent", "--accent", 4.5),
            ("--caution", "--panel", 4.5),
        ] {
            let x = contrast(color("jop", front), color("jop", back));
            assert!(x >= least, "{front} on {back} {x:.2}");
        }
        for l in &LOOKS {
            for (front, back, least) in [
                ("--label", "--plan", 7.0),
                ("--track", "--bed", 5.0),
                ("--occupied", "--bed", 3.5),
                ("--route", "--bed", 7.0),
                ("--select", "--bed", 3.0),
                ("--broken", "--bed", 3.0),
                ("--unknown", "--bed", 2.0),
                ("--missing", "--bed", 7.0),
                ("--structure", "--plan", 3.0),
                ("--arrow", "--plan", 3.0),
            ] {
                let x = contrast(color(l.id, front), color(l.id, back));
                assert!(x >= least, "{}: {front} on {back} {x:.2}", l.id);
            }
            let missing = color(l.id, "--missing");
            assert_ne!(missing, color(l.id, "--track"), "{}: no sensor", l.id);
            // a route can not be taken for a free or an occupied track
            let states = ["--track", "--occupied", "--route", "--broken"].map(|n| color(l.id, n));
            for (i, a) in states.iter().enumerate() {
                assert!(!states[..i].contains(a), "{}: {a} twice", l.id);
            }
        }
    }

    /// White is only for shunting in the JOP, a closure and a note are behind the track.
    #[test]
    fn jop_by_its_requirements() {
        let jop = |name| color("jop", name);
        assert_eq!((jop("--shunt"), jop("--track")), ("#fff", jop("--signal")));
        assert!(contrast(jop("--shunt"), jop("--track")) >= 2.0);
        for band in ["--closed", "--noted"] {
            assert!(contrast(jop(band), jop("--plan")) >= 2.0, "{band}");
            assert!(contrast(jop("--track"), jop(band)) >= 3.0, "{band}");
            for on_it in ["--occupied", "--route", "--shunt"] {
                let x = contrast(jop(on_it), jop(band));
                assert!(x >= 2.0, "{on_it} on {band} {x:.2}");
            }
        }
    }

    /// What the manuals of the German and British screens say and the other colors do not tell.
    #[test]
    fn screens_by_their_manuals() {
        let (_, own) = web::LOOKS.split_once("nosensor{--track:").unwrap();
        let own = own.split('}').next().unwrap();
        for other in ["--track", "--occupied", "--route", "--shunt", "--broken"] {
            assert_ne!(own, color("estw", other), "{other}");
        }
        // the blue edges of a closed track are seen on the plan and beside an occupied one
        let closed = color("iecc", "--closed");
        assert!(contrast(closed, color("iecc", "--plan")) >= 3.0);
        assert_ne!(closed, color("iecc", "--structure"));
        assert_ne!(color("iecc", "--distant"), color("iecc", "--free"));
    }

    #[test]
    fn known_looks() {
        assert_eq!((known("estw"), known("paper")), ("estw", "jop"));
        assert!(fill("x = /*looks*/[];").contains(r#""id":"iecc""#));
    }
}
