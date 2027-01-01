//! Rules of the user: when something happens on the layout, do these steps. This is only
//! what the plan stores, `controller/rules.rs` carries them out.
//!
//! A rule never starts a train and never moves a switch that is locked or under a train.

use crate::tr;
use serde::{Deserialize, Serialize};

use crate::loconet::LAST_FUNCTION;
use crate::plan::{within, Plan, MAX_NAME};

const DAY: u16 = 24 * 60;
const MAX_STEPS: usize = 40;
/// Seconds.
const MAX_WAIT: f64 = 3600.0;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Rule {
    pub name: String,
    /// Turned off by the user; its button works all the same.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    pub when: Cause,
    /// Only when this train does it; for sections.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub train: Option<u16>,
    /// Only between these minutes of the day in model time; both or neither.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<u16>,
    pub steps: Vec<Step>,
}

/// What starts a rule.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Cause {
    /// Only the button on the panel.
    Button,
    /// A train has entered the section with the sensor.
    Occupied {
        sensor: u16,
    },
    /// The whole train has left it.
    Free {
        sensor: u16,
    },
    Switch {
        address: u16,
        straight: bool,
    },
    /// A minute of the day in model time.
    Time {
        minute: u16,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Step {
    Light {
        address: u16,
        on: bool,
    },
    Switch {
        address: u16,
        straight: bool,
    },
    Function {
        /// None = the train that started the rule.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        address: Option<u16>,
        function: u8,
        on: bool,
    },
    Wait {
        seconds: f64,
    },
    Notice {
        text: String,
    },
}

impl Rule {
    /// May it run at this minute of the day?
    pub fn at(&self, minute: u16) -> bool {
        match (self.from, self.to) {
            (Some(from), Some(to)) => within(from, to, minute),
            _ => true,
        }
    }

    pub fn validate(&self, plan: &Plan) -> Result<(), String> {
        self.mistake(plan)
            .map_or(Ok(()), |e| match self.name.trim() {
                "" => Err(tr!(
                    "fill in the name of the rule (at most 60 characters)",
                    "vyplňte název pravidla (nejvýš 60 znaků)",
                    "geben Sie den Namen der Regel ein (höchstens 60 Zeichen)"
                )),
                name => Err(tr!(
                    "rule {name}: {e}",
                    "pravidlo {name}: {e}",
                    "Regel {name}: {e}"
                )),
            })
    }

    fn mistake(&self, plan: &Plan) -> Option<String> {
        let long = |t: &str| t.chars().count() > MAX_NAME;
        let switch = |a: u16| plan.switches.iter().any(|v| v.address == a);
        let loco = |a: u16| plan.locomotives.iter().any(|l| l.address == a);
        if self.name.trim().is_empty() || long(&self.name) {
            return Some(tr!(
                "the name can have at most 60 characters",
                "název může mít nejvýš 60 znaků",
                "der Name darf höchstens 60 Zeichen haben"
            ));
        }
        let missing_switch = || {
            tr!(
                "the switch is not in the plan",
                "výhybka není v plánu",
                "die Weiche ist nicht im Gleisplan"
            )
        };
        let missing_loco = || {
            tr!(
                "the locomotive is not in the list",
                "lokomotiva není v seznamu",
                "die Lok ist nicht in der Liste"
            )
        };
        match self.when {
            Cause::Occupied { sensor } | Cause::Free { sensor }
                if plan.section_with(sensor).is_none() =>
            {
                return Some(tr!(
                    "no section has the sensor {sensor}",
                    "snímač {sensor} nemá žádný úsek",
                    "kein Abschnitt hat den Melder {sensor}"
                ));
            }
            Cause::Switch { address, .. } if !switch(address) => return Some(missing_switch()),
            Cause::Time { minute } if minute >= DAY => {
                return Some(tr!("wrong time", "chybný čas", "falsche Zeit"));
            }
            _ => {}
        }
        if self.train.is_some_and(|a| !loco(a)) {
            return Some(missing_loco());
        }
        let times = match (self.from, self.to) {
            (None, None) => true,
            (Some(from), Some(to)) => from != to && from.max(to) < DAY,
            _ => false,
        };
        if !times {
            return Some(tr!(
                "it needs two different times, from and to",
                "potřebuje dva různé časy, od a do",
                "sie braucht zwei verschiedene Zeiten, von und bis"
            ));
        }
        if self.steps.is_empty() || self.steps.len() > MAX_STEPS {
            return Some(tr!(
                "it must have 1 to {MAX_STEPS} steps",
                "musí mít 1 až {MAX_STEPS} kroků",
                "sie muss 1 bis {MAX_STEPS} Schritte haben"
            ));
        }
        self.steps.iter().find_map(|s| match s {
            Step::Light { address, .. } if !plan.lights.iter().any(|l| l.address == *address) => {
                Some(tr!(
                    "the light is not in the plan",
                    "světlo není v plánu",
                    "das Licht ist nicht im Gleisplan"
                ))
            }
            Step::Switch { address, .. } if !switch(*address) => Some(missing_switch()),
            Step::Switch { address, .. } if plan.is_undriven(*address) => Some(tr!(
                "a switch without a drive can not be moved",
                "výhybku bez přestavníku nejde přestavit",
                "eine Weiche ohne Antrieb lässt sich nicht stellen"
            )),
            Step::Function { address, .. }
                if address.is_some_and(|a| !loco(a) && plan.wagon(a).is_none()) =>
            {
                Some(missing_loco())
            }
            Step::Function { function, .. } if *function > LAST_FUNCTION => {
                Some(tr!("wrong function", "chybná funkce", "falsche Funktion"))
            }
            Step::Wait { seconds } if !(0.1..=MAX_WAIT).contains(seconds) => Some(tr!(
                "a pause must be 0.1 to {MAX_WAIT} s",
                "pauza musí být 0,1 až {MAX_WAIT} s",
                "eine Pause muss 0,1 bis {MAX_WAIT} s sein"
            )),
            Step::Notice { text } if text.trim().is_empty() || long(text) => Some(tr!(
                "fill in the text of the notice (at most 60 characters)",
                "vyplňte text hlášení (nejvýš 60 znaků)",
                "geben Sie den Text der Meldung ein (höchstens 60 Zeichen)"
            )),
            _ => None,
        })
    }

    /// The locomotive has another address now.
    pub fn readdress(&mut self, old: u16, new: u16) {
        let own = self.steps.iter_mut().filter_map(|s| match s {
            Step::Function { address, .. } => address.as_mut(),
            _ => None,
        });
        for a in own.chain(&mut self.train).filter(|a| **a == old) {
            *a = new;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mistakes() {
        let mut plan = Plan::test();
        let good = Rule {
            name: "Evening".into(),
            off: false,
            when: Cause::Occupied { sensor: 5 },
            train: Some(11),
            from: Some(18 * 60),
            to: Some(6 * 60),
            steps: vec![
                Step::Function {
                    address: None,
                    function: 2,
                    on: true,
                },
                Step::Wait { seconds: 1.5 },
            ],
        };
        assert!(good.at(20 * 60) && good.at(0) && !good.at(12 * 60));
        plan.rules = vec![good.clone()];
        assert_eq!(Plan::from_json(&plan.json()), Ok(plan.clone()));
        let step = |s: Step| Rule {
            steps: vec![s],
            ..good.clone()
        };
        let when = |when: Cause| Rule {
            when,
            ..good.clone()
        };
        for (rule, why) in [
            (when(Cause::Free { sensor: 99 }), "sensor 99"),
            (when(Cause::Time { minute: 1440 }), "wrong time"),
            (
                when(Cause::Switch {
                    address: 1,
                    straight: true,
                }),
                "switch",
            ),
            (
                Rule {
                    train: Some(9000),
                    ..good.clone()
                },
                "locomotive",
            ),
            (
                Rule {
                    to: None,
                    ..good.clone()
                },
                "two different times",
            ),
            (
                Rule {
                    steps: vec![],
                    ..good.clone()
                },
                "steps",
            ),
            (
                Rule {
                    name: " ".into(),
                    ..good.clone()
                },
                "fill in the name",
            ),
            (
                step(Step::Light {
                    address: 1,
                    on: true,
                }),
                "light",
            ),
            (step(Step::Wait { seconds: 0.0 }), "pause"),
            (step(Step::Notice { text: "".into() }), "text"),
            (
                step(Step::Function {
                    address: None,
                    function: 29,
                    on: true,
                }),
                "function",
            ),
        ] {
            let e = rule.validate(&plan).unwrap_err();
            assert!(e.contains(why), "{e}");
        }
    }
}
