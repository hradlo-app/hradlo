//! The application in its own window. The system WebView draws the panel and
//! control runs in another thread of the same program.

use hradlo::about;
use hradlo::access;
use hradlo::lang::{self, pick, Language};
use hradlo::looks;
use hradlo::tr;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use hradlo::plan;
use hradlo::profiles::{self, Profiles};
use hradlo::settings;
use hradlo::stations::link::serial_ports;
use hradlo::stations::{Address, SYSTEMS};
use hradlo::updates::{self, Release, Updates};
use hradlo::web;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget};
use tao::window::{Fullscreen, ResizeDirection, Theme, Window, WindowBuilder};
use wry::{BackgroundThrottlingPolicy, WebContext, WebViewBuilder};

use crate::{address_for_tablet, options, panel, Options, PORT};

const START_PAGE: &str = include_str!("web/start.html");
const START_STYLE: &str = include_str!("web/start.css");
const START_SCRIPT: &str = include_str!("web/start.js");
const INTRO: &str = include_str!("web/intro.js");
/// Lets the user move the window by the top of its pages; on Windows with the buttons of the window.
const TITLE_BAR: &str = include_str!("web/titlebar.js");
const TITLE_BAR_STYLE: &str = include_str!("web/titlebar.css");
/// Keeps printing, "Back" and the menu of a web page away from the windows.
const MENU: &str = include_str!("web/menu.js");
/// Does the page of the panel stand for the title bar? Linux keeps the one of the system.
const OWN_TITLE_BAR: bool = cfg!(any(target_os = "macos", windows));
const START_PICTURE: &str = include_str!("web/start.svg");

enum AppEvent {
    /// Choice made on the start screen: "mode system address".
    Selected(String),
    Language(Language),
    /// Request of the start screen about the layouts, see `profiles::request`.
    Layout(String),
    /// The start screen wants to know the serial ports.
    Ports,
    Running(String),
    Finished(Result<(), String>),
    #[cfg(target_os = "macos")]
    Quit,
    /// The look of the plan shown by the panel, see `looks::known`.
    Look(&'static str),
    /// Sizes of the parts of the panel, see `sizes`.
    Sizes(String),
    /// Finished steps of the guide, see `learned`.
    Learned(String),
    /// Whether the panel makes sounds.
    Sounds(bool),
    /// Show the departure board.
    Board,
    /// A link of the window "About Hradlo", see `about::link`.
    Open(String),
    /// The page is the title bar too, see `src/web/titlebar.js`.
    Bar(String),
    /// Stop the trains and go back to the start screen.
    Leave,
    /// Open the panel of another Hradlo in a browser: "host:port".
    Other(String),
    /// Request of the start screen: state, on, off, page, install.
    Update(String),
    /// Whether a tablet may open the panel, from the next start of it.
    Lan(bool),
    /// GitHub has answered: a newer version or none.
    Checked(Result<Option<Release>, String>),
    /// Percent of the new version downloaded.
    Downloaded(u64),
    /// The command that starts the new version.
    Installed(Result<Command, String>),
}

/// What the start screen says about new versions.
enum Version {
    Unknown,
    Newest,
    New { release: Release, install: bool },
    Installing { version: String, percent: u64 },
}

impl Version {
    fn json(&self) -> serde_json::Value {
        match self {
            Version::Unknown => serde_json::Value::Null,
            Version::Newest => serde_json::json!({"state": "newest"}),
            Version::New { release, install } => {
                let news = release.news.iter();
                let news =
                    news.map(|n| serde_json::json!({"version": n.version, "lines": n.lines()}));
                serde_json::json!({"state": "new", "version": release.version, "install": install,
                    "news": news.collect::<Vec<_>>()})
            }
            Version::Installing { version, percent } => {
                serde_json::json!({"state": "installing", "version": version, "percent": percent})
            }
        }
    }
}

const LOOK_KEY: &str = "look";

fn chosen_look(settings: &Option<PathBuf>) -> &'static str {
    let settings = settings.as_deref();
    looks::known(
        &settings
            .and_then(|f| settings::get(f, LOOK_KEY))
            .unwrap_or_default(),
    )
}

const SIZES_KEY: &str = "panel_sizes";

/// Numbers such as "400-0-330-0", see `src/web/sizes.js`. The last one came later.
fn sizes(text: &str) -> Option<String> {
    let numbers: Option<Vec<u16>> = text.split('-').map(|n| n.parse().ok()).collect();
    numbers
        .filter(|n| (3..=4).contains(&n.len()) && n.iter().all(|n| *n < 10_000))
        .map(|n| n.iter().map(u16::to_string).collect::<Vec<_>>().join("-"))
}

const SOUNDS_KEY: &str = "sounds";
const LEARNED_KEY: &str = "learned";

/// Steps of the guide that the user has finished, such as "power.speed", see `src/web/guide.js`.
fn learned(text: &str) -> Option<String> {
    let known = |c: char| c == '.' || c.is_ascii_lowercase();
    (text.len() <= 3000 && text.chars().all(known)).then(|| text.into())
}

const WINDOW_KEY: &str = "window";
const MIN_WINDOW: (u32, u32) = (640, 480);
/// The size counts when the window has kept it for this long.
const SETTLED: Duration = Duration::from_millis(700);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    Normal,
    Maximized,
    Full,
}

/// How big the window was when the program ended, for the next start.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Placement {
    /// In logical points, without the title bar of the system. A maximized window keeps the size to which
    /// it returns.
    size: (u32, u32),
    shape: Shape,
}

impl Placement {
    const FIRST: Placement = Placement {
        size: (1440, 940),
        shape: Shape::Normal,
    };

    /// "1440x940", "1440x940 maximized" or "1440x940 full"
    fn parse(text: &str) -> Option<Self> {
        let (size, shape) = text.split_once(' ').unwrap_or((text, ""));
        let (width, height) = size.split_once('x')?;
        let size: (u32, u32) = (width.parse().ok()?, height.parse().ok()?);
        let usable = |n: u32, least: u32| (least..20_000).contains(&n);
        let shape = match shape {
            "" => Shape::Normal,
            "maximized" => Shape::Maximized,
            "full" => Shape::Full,
            _ => return None,
        };
        (usable(size.0, MIN_WINDOW.0) && usable(size.1, MIN_WINDOW.1))
            .then_some(Placement { size, shape })
    }

    fn text(&self) -> String {
        let shape = match self.shape {
            Shape::Normal => "",
            Shape::Maximized => " maximized",
            Shape::Full => " full",
        };
        format!("{}x{}{shape}", self.size.0, self.size.1)
    }

    /// A smaller screen may be connected now.
    fn fitted(mut self, screen: Option<(u32, u32)>) -> Self {
        if let Some((width, height)) = screen {
            self.size.0 = self.size.0.min(width).max(MIN_WINDOW.0);
            self.size.1 = self.size.1.min(height).max(MIN_WINDOW.1);
        }
        self
    }

    fn save(&self, settings: &Option<PathBuf>) {
        let last = settings.as_deref();
        let last = last.and_then(|f| settings::get(f, WINDOW_KEY));
        if last.as_deref() != Some(&self.text()) {
            save(settings, WINDOW_KEY, &self.text());
        }
    }

    fn follow(&mut self, window: &Window) {
        // a minimized window has no size of its own
        if window.is_minimized() {
            return;
        }
        self.shape = if window.fullscreen().is_some() {
            Shape::Full
        } else if window.is_maximized() {
            Shape::Maximized
        } else {
            let size: LogicalSize<u32> = window.inner_size().to_logical(window.scale_factor());
            self.size = (size.width, size.height);
            Shape::Normal
        };
    }
}

/// The panel opened by the window has the last look of the plan, its last sizes and the
/// finished steps of the guide.
fn panel_address(url: &str, look: &str, sizes: Option<&str>, learned: Option<&str>) -> String {
    let sizes = sizes.map(|s| format!("&sizes={s}")).unwrap_or_default();
    let learned = learned.map(|l| format!("&learned={l}")).unwrap_or_default();
    format!("{url}#look={look}{sizes}{learned}")
}

fn save(settings: &Option<PathBuf>, key: &str, value: &str) {
    let file = settings.as_deref();
    if let Some(Err(e)) = file.map(|f| settings::set(f, key, value)) {
        eprintln!(
            "{}",
            tr!(
                "The choice could not be saved: {e}",
                "Volbu se nepodařilo uložit: {e}",
                "Die Auswahl konnte nicht gespeichert werden: {e}"
            )
        );
    }
}

const LAN_KEY: &str = "lan";

const UPDATES_KEY: &str = "updates";

/// Whether to ask for new versions; the user can turn it off.
fn wants_updates(settings: &Option<PathBuf>) -> bool {
    let choice = settings
        .as_deref()
        .and_then(|f| settings::get(f, UPDATES_KEY));
    choice.as_deref() != Some("off")
}

fn look_for_update(updates: &Arc<Updates>, p: EventLoopProxy<AppEvent>) {
    let updates = updates.clone();
    thread::spawn(move || {
        updates.clean();
        let _ = p.send_event(AppEvent::Checked(updates.check()));
    });
}

fn install_update(
    updates: &Arc<Updates>,
    release: Release,
    quit: Arc<AtomicBool>,
    p: EventLoopProxy<AppEvent>,
) -> JoinHandle<()> {
    let updates = updates.clone();
    thread::spawn(move || {
        let shown = AtomicU64::new(0);
        let result = updates.install(&release, &quit, &|percent| {
            if shown.swap(percent, Ordering::SeqCst) != percent {
                let _ = p.send_event(AppEvent::Downloaded(percent));
            }
        });
        let _ = p.send_event(AppEvent::Installed(result));
    })
}

fn spawn_control(
    v: Options,
    quit: Arc<AtomicBool>,
    leave: Arc<AtomicBool>,
    heartbeat: Arc<Mutex<Instant>>,
    p: EventLoopProxy<AppEvent>,
) -> JoinHandle<()> {
    thread::spawn(move || {
        let running = p.clone();
        let ended = || quit.load(Ordering::SeqCst) || leave.load(Ordering::SeqCst);
        let run = || {
            panel(&v, &ended, Some(&heartbeat), move |url| {
                let _ = running.send_event(AppEvent::Running(url));
            })
        };
        // the window waits for the end of the control, so it has to be told in any case
        let result = catch_unwind(AssertUnwindSafe(run));
        let result = result.map_or_else(
            |e| Err(super::fault_text(e)),
            |r| r.map_err(|e| e.to_string()),
        );
        let _ = p.send_event(AppEvent::Finished(result));
    })
}

/// What the start screen needs.
pub struct Start {
    pub profiles: Option<Profiles>,
    /// File with the choices of the user.
    pub settings: Option<PathBuf>,
    /// Something the user should know about.
    pub problem: Option<String>,
    /// Otherwise the command line has already chosen the mode.
    pub shown: bool,
}

/// Where the start screen takes the layout from.
struct Source {
    profiles: Option<Profiles>,
    settings: Option<PathBuf>,
    look: &'static str,
    /// Whether other devices may open the panel.
    lan: bool,
    /// Fixed port of the panel.
    port: Option<u16>,
    /// `--plan`, used when there are no layouts to choose from.
    file: Option<PathBuf>,
}

impl Source {
    fn file(&self) -> Option<PathBuf> {
        match &self.profiles {
            Some(p) => p.chosen().map(|id| p.file(&id)),
            None => self.file.clone(),
        }
    }

    /// The panel with everything the user chose the last time.
    fn address_of_panel(&self, url: &str) -> String {
        let stored = |key| settings::get(self.settings.as_deref()?, key);
        let sizes = stored(SIZES_KEY).and_then(|s| sizes(&s));
        let steps = stored(LEARNED_KEY).and_then(|s| learned(&s));
        let sounds = match stored(SOUNDS_KEY).as_deref() {
            Some("off") => "&sounds=off",
            _ => "",
        };
        panel_address(url, self.look, sizes.as_deref(), steps.as_deref()) + sounds
    }
}

/// The start screen with the layouts and the command station of the chosen one.
/// `problem` = something the user should know about.
fn start_page(source: &Source, version: &Version, problem: Option<&str>) -> String {
    // nothing runs now, and the language may be another one
    let prepared = source.profiles.as_ref().map(Profiles::prepare);
    let refused = prepared.and_then(Result::err);
    let problem = problem.or(refused.as_deref());
    let file = source.file();
    let loaded = file.as_deref().map(plan::load).transpose();
    let problem = problem.map(String::from).or(loaded.as_ref().err().cloned());
    let plan = loaded.ok().flatten().unwrap_or_default();
    let layouts = source.profiles.as_ref().map(|p| {
        let chosen = p.chosen();
        let all = p.list().into_iter();
        all.map(|p| serde_json::json!({"chosen": chosen.as_ref() == Some(&p.id), "id": p.id, "name": p.name, "example": p.example}))
            .collect::<Vec<_>>()
    });
    let systems: Vec<_> = SYSTEMS
        .iter()
        .map(|i| {
            let (port, speeds) = match i.address {
                Address::Tcp(port) | Address::Udp(port) => (Some(port), &[][..]),
                Address::Serial(speeds) => (None, speeds),
            };
            serde_json::json!({
                "id": i.id, "name": i.name.get(), "port": port, "speeds": speeds,
            })
        })
        .collect();
    let tablet = address_for_tablet(&plan.command_station, source.port.unwrap_or(PORT));
    let start = serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "about": about::json(),
        "update": version.json(),
        "updates": wants_updates(&source.settings),
        "lan": source.lan,
        "tablet": access::invitation(&tablet, &access::shared().code()),
        "systems": systems,
        "system": plan.command_station_system,
        "address": plan.command_station,
        "ports": serial_ports(),
        "layouts": layouts,
        "problem": problem,
    });
    // nothing in the plan may end the script
    let start = start.to_string().replace('<', "\\u003c");
    // the page has no address to load other files from
    lang::page(START_PAGE)
        .replace("/*start.css*/", START_STYLE)
        .replace("/*start.js*/", START_SCRIPT)
        .replace("/*intro.js*/", INTRO)
        .replace("/*about.js*/", web::ABOUT)
        .replace("/*lang.js*/", web::LANG)
        .replace("<!--picture-->", START_PICTURE)
        .replace("<!--icon-->", web::ICON)
        .replace("/*start*/null", &start)
}

/// The first page after the start of the program shows the logo, see `src/web/intro.js`.
fn with_intro(page: &str) -> String {
    page.replacen("<body>", "<body class=\"intro\">", 1)
}

/// Turns the start screen choice into options, as if given on the command line.
fn parse_selection(text: &str) -> Result<Options, String> {
    let s: Vec<&str> = text.split_whitespace().collect();
    let a = match s[..] {
        ["simulator", ..] => vec!["--simulator"],
        ["control", system, address] => vec![address, "--control", "--system", system],
        ["control", _, _, _, ..] => {
            return Err(tr!(
                "the address of the command station must not contain a space",
                "v adrese centrály nesmí být mezera",
                "die Adresse der Zentrale darf kein Leerzeichen enthalten"
            ))
        }
        _ => {
            return Err(tr!(
                "fill in the address of the command station",
                "vyplňte adresu centrály",
                "geben Sie die Adresse der Zentrale ein"
            ))
        }
    };
    if a[0].starts_with('-') && a[0] != "--simulator" {
        return Err(tr!(
            "invalid address of the command station",
            "neplatná adresa centrály",
            "ungültige Adresse der Zentrale"
        ));
    }
    options(a.into_iter().map(String::from))
}

/// The menu bar in the language of the program. macOS needs it for the keys Cmd+Q, Cmd+C and
/// so on; everything of our own is on the pages, the same in all systems.
#[cfg(target_os = "macos")]
fn menu() -> Result<muda::Menu, Box<dyn std::error::Error>> {
    use muda::{Menu, MenuItem, PredefinedMenuItem as P, Submenu};
    // Our own item: trains have to be stopped before the program ends
    let quit = MenuItem::with_id(
        "quit",
        pick("Quit Hradlo", "Ukončit Hradlo", "Hradlo beenden"),
        true,
        Some("Cmd+Q".parse()?),
    );
    let app = Submenu::with_items(
        "Hradlo",
        true,
        &[
            &P::hide(Some(pick(
                "Hide Hradlo",
                "Skrýt Hradlo",
                "Hradlo ausblenden",
            ))),
            &quit,
        ],
    )?;
    let edit = Submenu::with_items(
        pick("Edit", "Úpravy", "Bearbeiten"),
        true,
        &[
            &P::cut(Some(pick("Cut", "Vyjmout", "Ausschneiden"))),
            &P::copy(Some(pick("Copy", "Kopírovat", "Kopieren"))),
            &P::paste(Some(pick("Paste", "Vložit", "Einfügen"))),
            &P::select_all(Some(pick("Select All", "Vybrat vše", "Alles auswählen"))),
        ],
    )?;
    let window = Submenu::with_items(
        pick("Window", "Okno", "Fenster"),
        true,
        &[
            &P::minimize(Some(pick("Minimize", "Minimalizovat", "Im Dock ablegen"))),
            &P::fullscreen(Some(pick("Full Screen", "Celá obrazovka", "Vollbild"))),
        ],
    )?;
    Ok(Menu::with_items(&[&app, &edit, &window])?)
}

/// Can be called only once, unlike `menu`.
#[cfg(target_os = "macos")]
fn listen_to_menu(p: EventLoopProxy<AppEvent>) {
    muda::MenuEvent::set_event_handler(Some(Arc::new(move |e: muda::MenuEvent| {
        if e.id().as_ref() == "quit" {
            let _ = p.send_event(AppEvent::Quit);
        }
    })));
}

/// The choice "language cs" from the start screen.
fn chosen_language(text: &str) -> Option<Language> {
    text.strip_prefix("language ").and_then(Language::from_id)
}

/// What a page asks for by `window.ipc.postMessage`.
fn message_of_page(text: String) -> AppEvent {
    match text.as_str() {
        "board" => return AppEvent::Board,
        "ports" => return AppEvent::Ports,
        "leave" => return AppEvent::Leave,
        _ => {}
    }
    if let Some(l) = chosen_language(&text) {
        return AppEvent::Language(l);
    }
    match text.split_once(' ') {
        Some(("layout", request)) => AppEvent::Layout(request.into()),
        Some(("update", choice)) => AppEvent::Update(choice.into()),
        Some(("lan", choice)) => AppEvent::Lan(choice == "on"),
        Some(("look", id)) => AppEvent::Look(looks::known(id)),
        Some(("sizes", s)) => AppEvent::Sizes(s.into()),
        Some(("learned", s)) => AppEvent::Learned(s.into()),
        Some(("sounds", s)) => AppEvent::Sounds(s == "on"),
        Some(("open", name)) => AppEvent::Open(name.into()),
        Some(("bar", what)) => AppEvent::Bar(what.into()),
        Some(("other", address)) => AppEvent::Other(address.into()),
        _ => AppEvent::Selected(text),
    }
}

/// Opens the window with the start screen or with the panel. Returns only when starting fails.
pub fn start(
    options: Options,
    start: Start,
    quit: Arc<AtomicBool>,
) -> Result<(), Box<dyn std::error::Error>> {
    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    // otherwise macOS slows down a program in the background, train control included
    #[cfg(target_os = "macos")]
    let _awake = {
        use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};
        NSProcessInfo::processInfo().beginActivityWithOptions_reason(
            NSActivityOptions::UserInitiated,
            &NSString::from_str("Train control"),
        )
    };

    let last = start.settings.as_deref();
    let last = last.and_then(|f| Placement::parse(&settings::get(f, WINDOW_KEY)?));
    let screen = event_loop.primary_monitor().map(|m| {
        let size: LogicalSize<u32> = m.size().to_logical(m.scale_factor());
        (size.width, size.height)
    });
    let mut placement = last.unwrap_or(Placement::FIRST).fitted(screen);
    let window = without_title_bar(window_builder())
        .with_title("Hradlo")
        .with_inner_size(LogicalSize::new(placement.size.0, placement.size.1))
        .with_min_inner_size(LogicalSize::new(MIN_WINDOW.0, MIN_WINDOW.1))
        .with_maximized(placement.shape == Shape::Maximized)
        .with_fullscreen((placement.shape == Shape::Full).then_some(Fullscreen::Borderless(None)))
        .build(&event_loop)?;

    let (show_start, problem) = (start.shown, start.problem);
    let lan = |s: &Path| settings::get(s, LAN_KEY).as_deref() == Some("on");
    let mut source = Source {
        profiles: start.profiles,
        look: chosen_look(&start.settings),
        lan: options.lan || start.settings.as_deref().is_some_and(lan),
        port: options.port,
        settings: start.settings,
        file: options.plan.clone(),
    };
    #[cfg(target_os = "macos")]
    let (mut bar, mut bar_language) = {
        listen_to_menu(proxy.clone());
        let menu = menu()?;
        menu.init_for_nsapp();
        // it has to live as long as it is shown
        (vec![menu], lang::get())
    };
    let updates = Updates::of_program().map(Arc::new);
    let mut version = Version::Unknown;
    let mut installing: Option<JoinHandle<()>> = None;
    let ipc = proxy.clone();
    // the panel, otherwise the start screen
    let on_panel = Arc::new(AtomicBool::new(false));
    let shown = on_panel.clone();
    let mut context = web_context();
    let builder = view_builder(&mut context)
        .with_background_color((0, 0, 0, 255))
        .with_background_throttling(BackgroundThrottlingPolicy::Disabled)
        .with_navigation_handler(move |u| may_open(&u, shown.load(Ordering::SeqCst)))
        .with_html(if show_start {
            let page = start_page(&source, &version, problem.as_deref());
            // a problem must be seen at once
            if problem.is_none() {
                with_intro(&page)
            } else {
                page
            }
        } else {
            String::new()
        })
        .with_ipc_handler(move |r| {
            let _ = ipc.send_event(message_of_page(r.into_body()));
        })
        .with_initialization_script("window.hasBoard = true;")
        .with_initialization_script(MENU);
    #[cfg(target_os = "macos")]
    let builder = {
        use wry::WebViewBuilderExtDarwin;
        // the page covers the view of the window that would keep the buttons in their place
        builder.with_traffic_light_inset(BUTTONS_AT)
    };
    let builder = if OWN_TITLE_BAR {
        builder.with_initialization_script(title_bar_script(std::env::consts::OS))
    } else {
        builder
    };
    let web = build_view(builder, &window)?;
    let mut panel_url = String::new();
    let mut board: Option<(wry::WebView, Window)> = None;
    let mut language = lang::get();

    let heartbeat = Arc::new(Mutex::new(Instant::now()));
    let mut from_cli = !show_start;
    // a new one for every run of the control
    let mut leave = Arc::new(AtomicBool::new(false));
    let mut worker = from_cli.then(|| {
        let (q, l) = (quit.clone(), leave.clone());
        spawn_control(options, q, l, heartbeat.clone(), proxy.clone())
    });
    // only once, when the start screen is shown for the first time
    let mut looked = false;
    let (mut resized, mut checked) = (Instant::now(), Instant::now());

    event_loop.run(move |event, target, flow| {
        // the window is alive even when minimized with its page asleep
        *heartbeat.lock().unwrap() = Instant::now();
        if *flow != ControlFlow::Exit {
            *flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_secs(1));
        }
        // not in the middle of the animation when it is being maximized
        if checked.elapsed() > SETTLED
            && resized.elapsed() > SETTLED
            && !quit.load(Ordering::SeqCst)
        {
            checked = Instant::now();
            placement.follow(&window);
        }
        let mut quitting = false;
        if !looked && !from_cli {
            looked = true;
            if let (Some(u), true) = (&updates, wants_updates(&source.settings)) {
                look_for_update(u, proxy.clone());
            }
        }
        // chosen here or on a page of the panel
        if language != lang::get() {
            language = lang::get();
            if !from_cli && panel_url.is_empty() {
                let _ = web.load_html(&start_page(&source, &version, None));
            }
            if let Some((_, window)) = &board {
                window.set_title(board_title());
            }
        }
        #[cfg(target_os = "macos")]
        if language != bar_language {
            bar_language = language;
            if let Ok(menu) = menu() {
                menu.init_for_nsapp();
                bar.clear();
                bar.push(menu);
            }
        }
        match event {
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => {
                resized = Instant::now();
                show_bar(&web, &window);
            }
            Event::UserEvent(AppEvent::Bar(what)) => match what.as_str() {
                "drag" => {
                    let _ = window.drag_window();
                }
                "zoom" => window.set_maximized(!window.is_maximized()),
                "minimize" => window.set_minimized(true),
                "close" => quitting = true,
                edge => match edge_of_window(edge) {
                    Some(edge) => {
                        let _ = window.drag_resize_window(edge);
                    }
                    None => show_bar(&web, &window),
                },
            },
            Event::UserEvent(AppEvent::Language(l)) => {
                lang::choose(l);
            }
            Event::UserEvent(AppEvent::Selected(text))
                if worker.is_none() && installing.is_none() =>
            {
                match parse_selection(&text) {
                    Ok(mut v) => {
                        v.plan = source.file();
                        v.port = source.port;
                        v.lan = source.lan;
                        leave = Arc::new(AtomicBool::new(false));
                        worker = Some(spawn_control(
                            v,
                            quit.clone(),
                            leave.clone(),
                            heartbeat.clone(),
                            proxy.clone(),
                        ));
                    }
                    Err(e) => error(&web, &e),
                }
            }
            // not while one of them is in use
            Event::UserEvent(AppEvent::Layout(request))
                if worker.is_none() && installing.is_none() =>
            {
                let profiles = source.profiles.as_ref();
                match profiles.map(|p| profiles::request(p, &request)) {
                    Some(Err(e)) => {
                        let _ = web.evaluate_script(&format!("showProblem({e:?})"));
                    }
                    _ => {
                        let _ = web.load_html(&start_page(&source, &version, None));
                    }
                }
            }
            Event::UserEvent(AppEvent::Lan(allowed)) => {
                source.lan = allowed;
                save(
                    &source.settings,
                    LAN_KEY,
                    if allowed { "on" } else { "off" },
                );
            }
            Event::UserEvent(AppEvent::Update(choice)) => match (choice.as_str(), &updates) {
                ("on" | "off", _) => {
                    save(&source.settings, UPDATES_KEY, &choice);
                    if let (Some(u), "on", Version::Unknown) = (&updates, &*choice, &version) {
                        look_for_update(u, proxy.clone());
                    }
                }
                ("state", _) => show_version(&web, &version),
                ("page", _) => {
                    if let Err(e) = profiles::open(updates::PAGE.as_ref()) {
                        eprintln!("{}: {e}", updates::PAGE);
                    }
                }
                // nothing may be running, so no train can be left without control
                ("install", Some(u)) if worker.is_none() && installing.is_none() => {
                    if let Version::New { release, .. } = &version {
                        let release = release.clone();
                        version = Version::Installing {
                            version: release.version.clone(),
                            percent: 0,
                        };
                        show_version(&web, &version);
                        installing = Some(install_update(u, release, quit.clone(), proxy.clone()));
                    }
                }
                _ => {}
            },
            // without a network it is not worth a message, the program works without it
            Event::UserEvent(AppEvent::Checked(result)) => {
                version = match result {
                    Ok(Some(release)) => Version::New {
                        install: updates.as_ref().is_some_and(|u| u.can_install(&release)),
                        release,
                    },
                    Ok(None) => Version::Newest,
                    Err(_) => Version::Unknown,
                };
                if panel_url.is_empty() {
                    show_version(&web, &version);
                }
            }
            Event::UserEvent(AppEvent::Downloaded(p)) => {
                if let Version::Installing { percent, .. } = &mut version {
                    *percent = p;
                }
                show_version(&web, &version);
            }
            Event::UserEvent(AppEvent::Installed(result)) => {
                installing = None;
                version = Version::Unknown;
                // the new version may read it before this one ends
                placement.save(&source.settings);
                let started = match result.map(|mut c| c.spawn().map_err(|e| e.to_string())) {
                    // here it was the installer that has not started
                    Ok(Err(e)) if cfg!(windows) => Err(e),
                    r => r,
                };
                match started {
                    Ok(Ok(_)) => *flow = ControlFlow::Exit,
                    Ok(Err(e)) => {
                        let text = tr!(
                            "The new version is installed, start Hradlo again: {e}",
                            "Nová verze je nainstalovaná, spusťte Hradlo znovu: {e}",
                            "Die neue Version ist installiert, starten Sie Hradlo erneut: {e}"
                        );
                        let _ = web.load_html(&start_page(&source, &version, Some(&text)));
                    }
                    Err(e) => {
                        let text = tr!(
                            "The new version was not installed: {e}",
                            "Nová verze se nenainstalovala: {e}",
                            "Die neue Version wurde nicht installiert: {e}"
                        );
                        let _ = web.load_html(&start_page(&source, &version, Some(&text)));
                        // offer it again
                        if let Some(u) = &updates {
                            look_for_update(u, proxy.clone());
                        }
                    }
                }
            }
            Event::UserEvent(AppEvent::Ports) => {
                let ports = serde_json::json!(serial_ports());
                let _ = web.evaluate_script(&format!("setPorts({ports})"));
            }
            // the panel repeats it every time it is opened
            Event::UserEvent(AppEvent::Look(look)) if source.look != look => {
                source.look = look;
                save(&source.settings, LOOK_KEY, look);
            }
            Event::UserEvent(AppEvent::Sizes(text)) => {
                if let Some(s) = sizes(&text) {
                    save(&source.settings, SIZES_KEY, &s);
                }
            }
            Event::UserEvent(AppEvent::Learned(text)) => {
                if let Some(s) = learned(&text) {
                    save(&source.settings, LEARNED_KEY, &s);
                }
            }
            // the panel repeats it every time it is opened
            Event::UserEvent(AppEvent::Sounds(on)) => {
                let file = source.settings.as_deref();
                let last = file.and_then(|f| settings::get(f, SOUNDS_KEY));
                if on != (last.as_deref() != Some("off")) {
                    save(&source.settings, SOUNDS_KEY, if on { "on" } else { "off" });
                }
            }
            Event::UserEvent(AppEvent::Running(url)) => {
                on_panel.store(true, Ordering::SeqCst);
                let address = source.address_of_panel(&url);
                let _ = web.load_url(&address);
                panel_url = url;
            }
            Event::UserEvent(AppEvent::Board) if !panel_url.is_empty() => match &board {
                Some((_, window)) => window.set_focus(),
                None => match board_window(target, &mut context, &panel_url) {
                    Ok(b) => board = Some(b),
                    Err(e) => eprintln!(
                        "{}",
                        tr!(
                            "The departure board can not be opened: {e}",
                            "Odjezdovou tabuli nejde otevřít: {e}",
                            "Die Abfahrtstafel kann nicht geöffnet werden: {e}"
                        )
                    ),
                },
            },
            Event::UserEvent(AppEvent::Leave) => leave.store(true, Ordering::SeqCst),
            Event::UserEvent(AppEvent::Open(name)) => {
                if let Some(address) = about::link(&name) {
                    if let Err(e) = profiles::open(address.as_ref()) {
                        eprintln!("{address}: {e}");
                    }
                }
            }
            Event::UserEvent(AppEvent::Other(address)) => {
                if let Some(page) = other_panel(&address) {
                    if let Err(e) = profiles::open(page.as_ref()) {
                        eprintln!("{page}: {e}");
                    }
                }
            }
            // the trains stand and everything is closed
            Event::UserEvent(AppEvent::Finished(Ok(())))
                if leave.load(Ordering::SeqCst) && !quit.load(Ordering::SeqCst) =>
            {
                worker = None;
                from_cli = false;
                board = None;
                panel_url.clear();
                on_panel.store(false, Ordering::SeqCst);
                let _ = web.load_html(&start_page(&source, &version, None));
            }
            // the panel was already open, and its page is of no use any more
            Event::UserEvent(AppEvent::Finished(Err(e))) if !panel_url.is_empty() => {
                worker = None;
                from_cli = false;
                board = None;
                panel_url.clear();
                on_panel.store(false, Ordering::SeqCst);
                eprintln!("{}", tr!("error: {e}", "chyba: {e}", "Fehler: {e}"));
                let _ = web.load_html(&start_page(&source, &version, Some(&e)));
            }
            Event::UserEvent(AppEvent::Finished(Err(e))) if !from_cli => {
                worker = None;
                error(&web, &e);
            }
            Event::UserEvent(AppEvent::Finished(v)) => {
                if let Err(e) = v {
                    eprintln!("{}", tr!("error: {e}", "chyba: {e}", "Fehler: {e}"));
                    std::process::exit(1);
                }
                *flow = ControlFlow::Exit;
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                window_id,
                ..
            } => {
                if board.as_ref().is_some_and(|b| b.1.id() == window_id) {
                    board = None;
                } else {
                    quitting = true;
                }
            }
            #[cfg(target_os = "macos")]
            Event::UserEvent(AppEvent::Quit) => quitting = true,
            // also when quitting from the Dock or logging out: wait until the trains stop
            Event::LoopDestroyed => {
                // a window hidden while quitting has been asked already
                if !quit.load(Ordering::SeqCst) {
                    placement.follow(&window);
                }
                placement.save(&source.settings);
                quit.store(true, Ordering::SeqCst);
                // an installation must not be cut in the middle either
                for v in [worker.take(), installing.take()].into_iter().flatten() {
                    let _ = v.join();
                }
            }
            _ => {}
        }
        if quitting {
            board = None;
            if !quit.load(Ordering::SeqCst) {
                placement.follow(&window);
            }
            window.set_visible(false);
            quit.store(true, Ordering::SeqCst);
        }
        // Ctrl+C or closing on the start screen, when nothing runs yet
        if worker.is_none() && quit.load(Ordering::SeqCst) {
            *flow = ControlFlow::Exit;
        }
    })
}

/// Where Windows keeps the data of the pages. It would put them next to the program, but the
/// program may be in a folder where it is not allowed to write, and then it would not start.
fn web_context() -> Option<WebContext> {
    let folder = std::env::var_os("LOCALAPPDATA").filter(|_| cfg!(windows))?;
    let folder = Path::new(&folder).join("Hradlo").join("WebView2");
    Some(WebContext::new(Some(folder)))
}

fn view_builder(context: &mut Option<WebContext>) -> WebViewBuilder<'_> {
    let builder = match context {
        Some(c) => WebViewBuilder::new_with_web_context(c),
        None => WebViewBuilder::new(),
    };
    // F5 would throw unfinished work away, Alt and an arrow would leave the panel; copying and pasting stay
    #[cfg(windows)]
    let builder = {
        use wry::WebViewBuilderExtWindows;
        builder.with_browser_accelerator_keys(false)
    };
    builder
}

fn build_view(
    builder: WebViewBuilder,
    window: &Window,
) -> Result<wry::WebView, Box<dyn std::error::Error>> {
    #[cfg(not(target_os = "linux"))]
    return Ok(builder.build(window)?);
    #[cfg(target_os = "linux")]
    {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        Ok(builder.build_gtk(window.default_vbox().ok_or(pick(
            "a window without contents",
            "okno bez obsahu",
            "ein Fenster ohne Inhalt",
        ))?)?)
    }
}

/// Windows would show a general icon in the title bar.
/// The pages are always dark, so the title of the window is too.
fn window_builder() -> WindowBuilder {
    let builder = WindowBuilder::new().with_theme(Some(Theme::Dark));
    #[cfg(windows)]
    {
        use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows};
        // the number is from build.rs
        let icon = tao::window::Icon::from_resource(1, None).ok();
        builder
            .with_window_icon(icon.clone())
            .with_taskbar_icon(icon)
    }
    #[cfg(not(windows))]
    builder
}

/// Where the buttons of the window are, in the middle of the header of the panel.
#[cfg(target_os = "macos")]
const BUTTONS_AT: tao::dpi::LogicalPosition<f64> = tao::dpi::LogicalPosition::new(14.0, 24.0);

/// The header of the panel is the title bar too, the buttons of the window are in it. On Windows the
/// window keeps its shadow and the edges by which it is resized, except the top one.
fn without_title_bar(builder: WindowBuilder) -> WindowBuilder {
    #[cfg(target_os = "macos")]
    {
        use tao::platform::macos::WindowBuilderExtMacOS;
        builder
            .with_titlebar_transparent(true)
            .with_title_hidden(true)
            .with_fullsize_content_view(true)
            .with_traffic_light_inset(BUTTONS_AT)
    }
    #[cfg(not(target_os = "macos"))]
    builder.with_decorations(!OWN_TITLE_BAR)
}

/// `system` = "macos" or "windows"
fn title_bar_script(system: &str) -> String {
    let style = serde_json::json!(TITLE_BAR_STYLE).to_string();
    TITLE_BAR
        .replace("/*system*/", system)
        .replace("\"/*titlebar.css*/\"", &style)
}

/// In full screen there are no buttons, so the page needs no room for them.
fn show_bar(web: &wry::WebView, window: &Window) {
    if OWN_TITLE_BAR {
        let (shown, maximized) = (window.fullscreen().is_none(), window.is_maximized());
        let call = format!("window.showTitleBar && showTitleBar({shown}, {maximized})");
        let _ = web.evaluate_script(&call);
    }
}

/// The edge that the page covers, so it has to say when somebody drags it.
fn edge_of_window(name: &str) -> Option<ResizeDirection> {
    match name {
        "north" => Some(ResizeDirection::North),
        "northwest" => Some(ResizeDirection::NorthWest),
        "northeast" => Some(ResizeDirection::NorthEast),
        _ => None,
    }
}

fn board_title() -> &'static str {
    pick("Departures", "Odjezdy", "Abfahrt")
}

/// The windows show only the pages of this program. In `http://127.0.0.1:80@example.com/` the
/// beginning is only a user name for another computer.
fn is_panel(address: &str) -> bool {
    let rest = address.strip_prefix("http://127.0.0.1:");
    let port = rest.and_then(|r| r.split(['/', '?', '#']).next());
    port.is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

/// While the panel is shown, nothing may bring the start screen back: trains would run without Stop.
/// The start screen opens the panel only by `on_panel`. Windows opens it as a data address.
fn may_open(address: &str, on_panel: bool) -> bool {
    if on_panel {
        return is_panel(address);
    }
    address.starts_with("about:") || cfg!(windows) && address.starts_with("data:text/html")
}

/// The page of another Hradlo. The address is given to a program of the system, so it may be
/// nothing else than a computer and a port.
fn other_panel(address: &str) -> Option<String> {
    let (host, port) = address.split_once(':')?;
    let port: u16 = port.parse().ok()?;
    let known = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-');
    let good = host.starts_with(|c: char| c.is_ascii_alphanumeric()) && host.bytes().all(known);
    good.then(|| format!("http://{host}:{port}/"))
}

/// The departure board, so that it can be on another screen. It only shows things;
/// closing it changes nothing.
fn board_window(
    target: &EventLoopWindowTarget<AppEvent>,
    context: &mut Option<WebContext>,
    panel: &str,
) -> Result<(wry::WebView, Window), Box<dyn std::error::Error>> {
    let window = window_builder()
        .with_title(board_title())
        .with_inner_size(LogicalSize::new(1100.0, 620.0))
        .with_min_inner_size(LogicalSize::new(480.0, 300.0))
        .build(target)?;
    let builder = view_builder(context)
        .with_background_color((7, 26, 51, 255))
        .with_navigation_handler(|u| is_panel(&u))
        .with_initialization_script(MENU)
        .with_url(format!("{panel}board"));
    Ok((build_view(builder, &window)?, window))
}

fn show_version(web: &wry::WebView, version: &Version) {
    let _ = web.evaluate_script(&format!("showUpdate({})", version.json()));
}

fn error(web: &wry::WebView, text: &str) {
    // {:?} is a valid JavaScript string too, quotes and backslashes are escaped
    let _ = web.evaluate_script(&format!("showError({text:?})"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use hradlo::stations::System;

    #[test]
    fn panel_of_another_hradlo() {
        let page = |a: &str| other_panel(a);
        assert_eq!(page("10.0.0.5:8080").unwrap(), "http://10.0.0.5:8080/");
        assert_eq!(page("my-pc.local:80").unwrap(), "http://my-pc.local:80/");
        for wrong in [
            "",
            "10.0.0.5",
            "-a:80",
            ":80",
            "a b:80",
            "a:99999",
            "a/b:80",
            "file:///x",
        ] {
            assert_eq!(page(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn messages_of_pages() {
        let m = |t: &str| message_of_page(t.into());
        assert!(matches!(m("leave"), AppEvent::Leave));
        assert!(matches!(m("lan on"), AppEvent::Lan(true)));
        assert!(matches!(m("sounds off"), AppEvent::Sounds(false)));
        assert!(matches!(
            m("language cs"),
            AppEvent::Language(Language::Czech)
        ));
        assert!(matches!(m("sizes 1-2-3"), AppEvent::Sizes(s) if s == "1-2-3"));
        assert!(matches!(m("other pc:8080"), AppEvent::Other(s) if s == "pc:8080"));
        assert!(matches!(m("open website"), AppEvent::Open(s) if s == "website"));
        assert!(matches!(m("bar drag"), AppEvent::Bar(s) if s == "drag"));
        // everything else is the choice of a mode
        assert!(matches!(m("simulator"), AppEvent::Selected(s) if s == "simulator"));
        assert!(matches!(m("control lbserver x"), AppEvent::Selected(_)));
    }

    #[test]
    fn only_pages_of_the_program() {
        for u in [
            "http://127.0.0.1:8050/",
            "http://127.0.0.1:8050",
            "http://127.0.0.1:1/board?a",
        ] {
            assert!(is_panel(u), "{u}");
        }
        for u in [
            "http://127.0.0.1:80@example.com/",
            "http://127.0.0.1:80\\@example.com/",
            "http://127.0.0.1:/",
            "http://127.0.0.1.example.com:80/",
            "https://example.com/http://127.0.0.1:80/",
        ] {
            assert!(!is_panel(u), "{u}");
        }
    }

    #[test]
    fn panel_stays_in_the_window() {
        let (start, panel) = ("about:blank", "http://127.0.0.1:8050/#look=jop");
        assert!(may_open(start, false) && !may_open(start, true));
        assert!(may_open(panel, true) && !may_open(panel, false));
        assert!(!may_open("data:text/html,x", true));
    }

    #[test]
    fn start_selection() {
        let v = parse_selection("simulator loconet -").unwrap();
        assert!(v.simulator && !v.control && !v.lan);
        let v = parse_selection("control loconet 10.0.0.5").unwrap();
        assert!(v.control && !v.simulator && v.address == "10.0.0.5:5550");
        let v = parse_selection("control z21 10.0.0.5").unwrap();
        assert!(v.control && v.address == "10.0.0.5:21105");
        assert_eq!(v.system, Some(System::Z21));
        let v = parse_selection("control dcc-ex-usb /dev/cu.usbmodem1").unwrap();
        assert_eq!(v.address, "/dev/cu.usbmodem1@115200");
        for bad in [
            "",
            "control",
            "control z21",
            "control z21 --simulator",
            "control z21 a b",
            "control none a:1",
            "control nce 10.0.0.5",
            "gui z21 10.0.0.5",
            "x z21 a:1",
        ] {
            assert!(parse_selection(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn page_with_systems() {
        let nothing = Source {
            profiles: None,
            settings: None,
            look: "jop",
            lan: true,
            port: Some(8123),
            file: None,
        };
        let page = start_page(&nothing, &Version::Newest, None);
        assert!(page.contains(r#""update":{"state":"newest"},"updates":true"#));
        assert!(page.contains(r#""layouts":null"#));
        assert!(page.contains(r#""lan":true"#) && page.contains(r#":8123/""#));
        let code = format!(r#""code":"{}","qr":"#, access::shared().code());
        assert!(page.contains(&code));
        assert!(page.contains("<svg id=\"picture\""));
        assert!(
            !page.contains("<body class=") && with_intro(&page).contains("<body class=\"intro\">")
        );
        assert!(page.contains(r#""id":"z21""#) && !page.contains("/*start*/"));
        assert!(page.contains("const say =") && page.contains("<html lang=\"en\">"));
        for empty in ["/*start.", "/*intro", "/*about", "/*lang", "<!--"] {
            assert!(!page.contains(empty), "{empty}");
        }
    }

    #[test]
    fn title_bar_of_our_own() {
        let script = title_bar_script("windows");
        assert!(script.contains("SYSTEM = \"windows\""));
        assert!(script.contains("#windowButtons{") && !script.contains("/*titlebar.css*/"));
        for what in ["drag", "zoom", "minimize", "close", "state"] {
            assert_eq!(edge_of_window(what), None, "{what}");
        }
        assert_eq!(edge_of_window("north"), Some(ResizeDirection::North));
    }

    #[test]
    fn placement_of_the_window() {
        for text in ["1440x940", "900x600 maximized", "1200x800 full"] {
            assert_eq!(Placement::parse(text).unwrap().text(), text);
        }
        for bad in [
            "",
            "900",
            "900x",
            "0x0",
            "900x100",
            "900x600 other",
            "99999x600",
        ] {
            assert_eq!(Placement::parse(bad), None, "{bad}");
        }
        let big = Placement::parse("2500x1300 full").unwrap();
        assert_eq!(big.fitted(Some((1512, 982))).text(), "1512x982 full");
        assert_eq!(big.fitted(None), big);
    }

    #[test]
    fn sizes_of_the_panel() {
        let last = sizes("400-0-250");
        assert_eq!(last.as_deref(), Some("400-0-250"));
        assert_eq!(sizes("400-0-250-480").as_deref(), Some("400-0-250-480"));
        assert_eq!(
            panel_address("http://127.0.0.1:1/", "estw", last.as_deref(), None),
            "http://127.0.0.1:1/#look=estw&sizes=400-0-250"
        );
        assert_eq!(
            panel_address(
                "http://127.0.0.1:1/",
                "jop",
                None,
                learned("power.speed").as_deref()
            ),
            "http://127.0.0.1:1/#look=jop&learned=power.speed"
        );
        assert_eq!(learned("power&look=x"), None);
        for bad in [
            "",
            "400",
            "400-0",
            "400-0-250-1-1",
            "a-0-0",
            "400-0-12345",
            "-1-0-0",
        ] {
            assert_eq!(sizes(bad), None, "{bad}");
        }
    }
}
