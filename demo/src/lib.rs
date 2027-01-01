//! The demo on the website: the control of the layout and the simulator in one page of
//! a browser, without a server, threads and a network. The page is the panel of the
//! application; `demo.js` hands its requests over to this crate. There is no connection to
//! a command station here and nothing is stored.

use std::cell::RefCell;
use std::time::{Duration, Instant, SystemTime};

use hradlo::controller::{positions::Positions, Controller};
use hradlo::lang::{self, pick, Language};
use hradlo::lbserver::Event;
use hradlo::mistakes::mistakes;
use hradlo::plan::Plan;
use hradlo::route_table::published;
use hradlo::simulator::World;
use hradlo::{about, profiles, web};

const STEP: Duration = Duration::from_millis(20);
/// A browser wakes up a hidden page once in a minute, what has passed is made up for. After
/// a longer time, such as a computer put to sleep, the trains go on from where they were.
const LONGEST: Duration = Duration::from_secs(120);

pub struct Demo {
    world: World,
    controller: Controller,
    now: Instant,
    time: SystemTime,
    /// What has passed and is shorter than a step.
    rest: Duration,
}

fn received(b: &[u8]) -> Event {
    let bytes: Vec<String> = b.iter().map(|x| format!("{x:02X}")).collect();
    Event::Line(format!("RECEIVE {}", bytes.join(" ")))
}

impl Demo {
    /// The example with its trains just starting.
    pub fn new(language: Language) -> Self {
        lang::set(language);
        let (plan, now) = (profiles::example(), Instant::now());
        let timetables: Vec<u16> = plan.trains.iter().map(|t| t.address).collect();
        let mut demo = Demo {
            world: World::new(&plan),
            controller: Controller::new("demo".into(), true, now),
            now,
            time: SystemTime::now(),
            rest: Duration::ZERO,
        };
        demo.controller.set_plan(plan);
        // the page has the icons themselves
        let icons = profiles::EXAMPLE_PICTURES.iter().map(|p| (p.0, 1));
        demo.controller.pictures = icons.collect();
        demo.controller.set_positions(Positions::default());
        demo.controller.trains_placed(demo.world.places());
        demo.hear(Event::Connected);
        // the sensors have to be read first
        demo.advance(Duration::from_secs(4));
        // the visitor came to see the trains, the guide is in the menu
        let mut begin = vec!["guide 0".to_string()];
        begin.extend(timetables.iter().map(|a| format!("train {a} 1")));
        for command in begin {
            if let Err(e) = demo.controller.command(demo.now, &command) {
                demo.controller.notify(e);
            }
        }
        demo
    }

    fn hear(&mut self, event: Event) {
        self.controller.handle_event(self.time, self.now, &event);
    }

    pub fn advance(&mut self, passed: Duration) {
        self.rest = (self.rest + passed).min(LONGEST);
        while self.rest >= STEP {
            self.rest -= STEP;
            self.now += STEP;
            self.time += STEP;
            self.step();
        }
    }

    fn step(&mut self) {
        // the panel is in the same page, so it can not be lost
        let _ = self.controller.command(self.now, "alive");
        self.controller.tick(self.now);
        while let Some(b) = self.controller.next_to_send(self.now) {
            self.hear(received(&b));
            self.hear(Event::Line("SENT OK".into()));
            for answer in self.world.receive(&b) {
                self.hear(received(&answer));
            }
        }
        for message in self.world.step(STEP.as_secs_f64()) {
            self.hear(received(&message));
        }
        for notice in std::mem::take(&mut self.world.notices) {
            self.controller.notify(notice);
        }
    }

    /// What the web server of the application answers: the code of HTTP and the text.
    pub fn request(&mut self, path: &str, body: &str) -> (u32, String) {
        let answer = match path {
            "/" => Ok(web::panel_page()),
            "/board" => Ok(web::board_page()),
            "/about" => Ok(about::json().to_string()),
            "/events" => Ok(self.controller.json(self.time)),
            "/plan" => Ok(self.controller.published_plan()),
            "/departures" => Ok(self.controller.departures_json()),
            "/statistics" => Ok(self.controller.statistics_json()),
            "/traffic" => Ok(self.controller.traffic_json()),
            "/decoders" => Ok(self.controller.decoders().json()),
            "/command" => self.command(body).map(|()| String::new()),
            "/check" => self.controller.check_timetable(body),
            "/journey/check" => self.controller.check_journey(body),
            "/journey" => self.journey(body).map(|()| String::new()),
            "/measure" => self.controller.measure(self.now, body),
            "/mistakes" => Plan::from_json(body).map(|p| {
                let found = mistakes(&p.with_track_ends());
                serde_json::to_string(&found).expect("mistakes are plain data")
            }),
            "/routes" => Plan::from_json(body).map(|p| published(&p.with_track_ends())),
            _ => match path.split('/').collect::<Vec<_>>()[..] {
                ["", "plan", version] => self.set_plan(version, body).map(|()| String::new()),
                ["", "picture", address] => {
                    self.picture(address, body);
                    Ok(String::new())
                }
                // programming, other devices and everything else for a real layout
                _ => {
                    let why = pick(
                        "this is not in the demo",
                        "tohle v demu není",
                        "das gibt es in der Demo nicht",
                    );
                    return (404, why.into());
                }
            },
        };
        match answer {
            Ok(text) => (200, text),
            Err(why) => (409, why),
        }
    }

    // The simulator helps in the same places as in the application, see `panel` in `src/main.rs`

    fn command(&mut self, text: &str) -> Result<(), String> {
        if text == "sim-home" {
            self.world.place_home();
            self.controller.forget_positions(None);
            self.controller.forget_directions();
            self.controller.end_automation();
            self.controller.drop_routes(self.now);
            self.controller.trains_placed(self.world.places());
            return self.controller.command(self.now, "stop");
        }
        if let Some(address) = text.strip_prefix("sim-stick ") {
            let told = self.world.stick(address.parse().unwrap_or(0));
            self.controller.notify(told);
            return Ok(());
        }
        if let Some(result) = self.controller.put_simulated(&mut self.world, text) {
            return result;
        }
        self.controller.command(self.now, text)?;
        // the simulator has more locomotives than home tracks
        if let ["train", a, "1"] = text.split_whitespace().collect::<Vec<_>>()[..] {
            self.world.place(a.parse().unwrap_or(0), None);
        }
        Ok(())
    }

    fn journey(&mut self, json: &str) -> Result<(), String> {
        self.controller.send_journey(self.now, json)?;
        // the user says where the locomotive stands
        let journey: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
        let number = |key: &str| journey[key].as_u64()?.try_into().ok();
        if let (Some(address), from) = (number("address"), number("from")) {
            self.world.place(address, from);
        }
        Ok(())
    }

    fn set_plan(&mut self, version: &str, json: &str) -> Result<(), String> {
        if version.parse() != Ok(self.controller.version) {
            return Err(pick(
                "load the page again",
                "načtěte stránku znovu",
                "laden Sie die Seite neu",
            )
            .into());
        }
        let plan = Plan::from_json(json)?.with_drives();
        self.controller.can_change_plan(&plan)?;
        self.world.set_plan(&plan);
        self.controller.set_plan(plan);
        self.controller.trains_placed(self.world.places());
        Ok(())
    }

    /// The page keeps the picture itself, here is only its number; without one it is removed.
    fn picture(&mut self, address: &str, number: &str) {
        let Ok(address) = address.parse() else { return };
        match number.parse() {
            Ok(n) => self.controller.pictures.insert(address, n),
            Err(_) => self.controller.pictures.remove(&address),
        };
    }
}

// --- what the page calls. Texts go through one buffer in the memory of the module.

thread_local! {
    static DEMO: RefCell<Option<Demo>> = const { RefCell::new(None) };
    static BUFFER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn with_demo<T>(f: impl FnOnce(&mut Demo) -> T) -> T {
    DEMO.with_borrow_mut(|d| f(d.get_or_insert_with(|| Demo::new(lang::get()))))
}

/// A place for `length` bytes, which the page fills in before the next call.
#[no_mangle]
pub extern "C" fn buffer(length: usize) -> *mut u8 {
    BUFFER.with_borrow_mut(|b| {
        b.clear();
        b.resize(length, 0);
        b.as_mut_ptr()
    })
}

/// The buffer has the language of the page, such as `cs`.
#[no_mangle]
pub extern "C" fn start() {
    let id = BUFFER.with_borrow(|b| String::from_utf8_lossy(b).into_owned());
    let demo = Demo::new(Language::from_id(&id).unwrap_or(Language::English));
    DEMO.with_borrow_mut(|d| *d = Some(demo));
}

#[no_mangle]
pub extern "C" fn advance(milliseconds: f64) {
    let limit = LONGEST.as_secs_f64();
    let passed = Duration::from_secs_f64((milliseconds / 1000.0).clamp(0.0, limit));
    with_demo(|d| d.advance(passed));
}

/// The buffer has the path and the body right after it. Returns the code of HTTP, the answer
/// is then in the buffer.
#[no_mangle]
pub extern "C" fn request(path_length: usize) -> u32 {
    let text = BUFFER.with_borrow(|b| String::from_utf8_lossy(b).into_owned());
    let (path, body) = text.split_at_checked(path_length).unwrap_or((&text, ""));
    let (code, answer) = with_demo(|d| d.request(path, body));
    BUFFER.with_borrow_mut(|b| *b = answer.into_bytes());
    code
}

#[no_mangle]
pub extern "C" fn answer() -> *const u8 {
    BUFFER.with_borrow(|b| b.as_ptr())
}

#[no_mangle]
pub extern "C" fn answer_length() -> usize {
    BUFFER.with_borrow(Vec::len)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn state(d: &mut Demo) -> Value {
        serde_json::from_str(&d.request("/events", "").1).unwrap()
    }

    // one test, because the language belongs to the whole program
    #[test]
    fn visitor_plays_with_the_layout() {
        for language in [Language::Czech, Language::German, Language::English] {
            assert!(Demo::new(language)
                .request("/", "")
                .1
                .contains(language.id()));
        }
        let mut d = Demo::new(Language::English);
        // all trains of the example ride by themselves and none gets a fault
        let mut sections = std::collections::BTreeSet::new();
        for _ in 0..600 {
            d.advance(Duration::from_secs(1));
            sections.extend(d.world.occupied());
            for train in state(&mut d)["automation"]["trains"].as_array().unwrap() {
                assert!(train["on"] == true && train["stage"] != "faulty", "{train}");
            }
        }
        assert!(sections.len() > 10, "{sections:?}");

        assert_eq!(d.request("/command", "sim-home"), (200, String::new()));
        d.advance(Duration::from_secs(10));
        assert_eq!(d.request("/command", "acquire 3").0, 200);
        d.advance(Duration::from_secs(2));
        assert_eq!(d.request("/command", "nonsense 1").0, 409);

        // a changed plan is used at once, an old one is refused
        let version = d.controller.version;
        let mut plan: Value = serde_json::from_str(&d.controller.plan().json()).unwrap();
        plan["name"] = "Mine".into();
        let path = format!("/plan/{version}");
        assert_eq!(d.request(&path, &plan.to_string()), (200, String::new()));
        assert_eq!(d.controller.plan().name, "Mine");
        assert_eq!(d.request(&path, &plan.to_string()).0, 409);

        // the locomotives have icons from the beginning
        assert_eq!(state(&mut d)["upkeep"]["pictures"]["8"], 1);
        d.request("/picture/3", "7");
        assert_eq!(state(&mut d)["upkeep"]["pictures"]["3"], 7);
        d.request("/picture/3", "");
        assert!(state(&mut d)["upkeep"]["pictures"]["3"].is_null());

        let (status, about) = d.request("/about", "");
        assert!(status == 200 && about.contains("GNU GENERAL PUBLIC LICENSE"));

        // nothing for a real layout
        for path in ["/program", "/tablet", "/definitions/0", "/pair"] {
            assert_eq!(d.request(path, "{}").0, 404, "{path}");
        }

        // a long pause is not made up for
        let before = d.now;
        d.advance(Duration::from_secs(3600));
        assert_eq!(d.now - before, LONGEST);
    }
}
