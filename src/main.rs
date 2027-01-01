use hradlo::lang::{self, pick, Language};
use hradlo::tr;
use std::any::Any;
use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, BufRead, BufReader, IsTerminal, Write};
use std::net::{SocketAddr, TcpListener, UdpSocket};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Deserialize;

use hradlo::access;
use hradlo::catalogue::Catalogue;
use hradlo::controller::positions::{self, Positions};
use hradlo::controller::{self as control, Controller};
use hradlo::decoders::{self, Owner};
use hradlo::journal::{Journal, Kind};
use hradlo::lbserver::Event;
use hradlo::overview::render;
use hradlo::pictures::Pictures;
use hradlo::plan::{self, Plan};
use hradlo::profiles::{self, Profiles};
use hradlo::service;
use hradlo::simulator::{self, World};
use hradlo::state::State;
use hradlo::stations::{link, Address, System, SYSTEMS};
use hradlo::web::{self, Board, Request, Tablet};

mod window;

/// Where the simulator keeps its trains: layout.json -> layout.simulator.json
fn simulated_layout(plan: &Path) -> PathBuf {
    plan.with_extension("simulator.json")
}

const HELP_ENGLISH: &str = "\
Control of a model railway.

Usage: hradlo [address] [options]
Without parameters it opens a window where you choose the mode.

  --simulator          control panel with a simulated command station and trains
  --control            control panel with a real command station
  --system KIND        kind of the command station (listed below), otherwise loconet
  --no-window          no window for the panel, only print its address for a browser
  --port N             port of the panel for a browser, 8050 by default
  --lan                let other devices in the network open the panel with a code
  --language en|cs|de  language, otherwise the one chosen in the application or of the system
  --layout NAME        profile to open, otherwise the one used last
  --plan FILE          use this file with a plan instead of the profiles of the user
  --sim-port N         fixed port of the simulated command station, e.g. for another program
  --sim-flicker N      simulate a bad contact at sensor N
  --version            print the version and end

Listening in a terminal, it sends no commands (just give the address or any of these options):

  address              command station, otherwise the one of the layout
  --messages           print the messages instead of the overview
  --record FILE        store the received messages (at the end of the file)
  --replay FILE        read a record instead of a command station and print a summary
  --seconds N          end after N seconds and print a summary

Kinds of command stations and their addresses:
";
const HELP_CZECH: &str = "\
Řízení modelové železnice.

Použití: hradlo [adresa] [volby]
Bez parametrů se otevře okno s výběrem režimu.

  --simulator          ovládací panel nad simulovanou centrálou a vlaky
  --control            ovládací panel nad skutečnou centrálou
  --system TYP         typ centrály (seznam je níž), jinak loconet
  --no-window          panel neotevírat v okně, jen vypsat adresu pro prohlížeč
  --port N             port panelu pro prohlížeč, výchozí 8050
  --lan                panel zpřístupnit i jiným zařízením v síti, na kód
  --language en|cs|de  jazyk, jinak ten zvolený v aplikaci nebo podle systému
  --layout NÁZEV       profil, který se otevře, jinak naposledy použitý
  --plan SOUBOR        použít tenhle soubor s plánem místo profilů uživatele
  --sim-port N         pevný port simulované centrály, např. pro jiný program
  --sim-flicker N      simulovat špatný kontakt u snímače N
  --version            vypsat verzi a skončit

Poslech v terminálu, žádné povely neposílá (stačí zadat adresu nebo kteroukoli z těchto voleb):

  adresa               centrála, jinak ta z kolejiště
  --messages           místo přehledu vypisovat jednotlivé zprávy
  --record SOUBOR      ukládat přijaté zprávy (na konec souboru)
  --replay SOUBOR      místo centrály přečíst záznam a vypsat souhrn
  --seconds N          skončit po N sekundách a vypsat souhrn

Typy centrál a jejich adresy:
";
const HELP_GERMAN: &str = "\
Steuerung einer Modelleisenbahn.

Aufruf: hradlo [Adresse] [Optionen]
Ohne Parameter öffnet sich ein Fenster zur Auswahl der Betriebsart.

  --simulator          Stellpult mit simulierter Zentrale und Zügen
  --control            Stellpult mit einer echten Zentrale
  --system TYP         Typ der Zentrale (Liste unten), sonst loconet
  --no-window          kein Fenster für das Stellpult, nur die Adresse für einen Browser ausgeben
  --port N             Port des Stellpults für einen Browser, sonst 8050
  --lan                andere Geräte im Netzwerk dürfen das Stellpult mit einem Code öffnen
  --language en|cs|de  Sprache, sonst die in der Anwendung gewählte oder die des Systems
  --layout NAME        Profil, das geöffnet wird, sonst das zuletzt benutzte
  --plan DATEI         diese Datei mit einem Gleisplan statt der Profile des Benutzers benutzen
  --sim-port N         fester Port der simulierten Zentrale, z. B. für ein anderes Programm
  --sim-flicker N      schlechten Kontakt an Melder N simulieren
  --version            Version ausgeben und beenden

Mithören im Terminal, es werden keine Befehle gesendet (nur die Adresse oder eine dieser Optionen angeben):

  Adresse              Zentrale, sonst die der Anlage
  --messages           statt der Übersicht die Meldungen ausgeben
  --record DATEI       empfangene Meldungen speichern (am Ende der Datei)
  --replay DATEI       statt einer Zentrale eine Aufzeichnung lesen und eine Zusammenfassung ausgeben
  --seconds N          nach N Sekunden beenden und eine Zusammenfassung ausgeben

Typen von Zentralen und ihre Adressen:
";

fn help() -> String {
    let mut text = pick(HELP_ENGLISH, HELP_CZECH, HELP_GERMAN).to_string();
    for i in SYSTEMS {
        let address = match i.address {
            Address::Tcp(port) | Address::Udp(port) => {
                tr!(
                    "IP address[:{port}]",
                    "IP adresa[:{port}]",
                    "IP-Adresse[:{port}]"
                )
            }
            Address::Serial(speeds) => tr!(
                "serial port[@{}]",
                "sériový port[@{}]",
                "serieller Anschluss[@{}]",
                speeds[0]
            ),
        };
        text.push_str(&format!(
            "\n  {:<15}{}\n{:17}{address}",
            i.id,
            i.name.get(),
            ""
        ));
    }
    text + "\n"
}

struct Options {
    /// Empty = the one from the plan
    address: String,
    /// None = the one from the plan
    system: Option<System>,
    messages: bool,
    record: Option<String>,
    replay: Option<String>,
    seconds: Option<u64>,
    simulator: bool,
    control: bool,
    lan: bool,
    window: bool,
    /// The chosen layout, unless `--plan` names a file.
    plan: Option<PathBuf>,
    layout: Option<String>,
    language: Option<Language>,
    /// the command station address comes from the command line, not from the plan
    explicit: bool,
    port: Option<u16>,
    sim_port: u16,
    sim_flicker: Option<u16>,
}

fn options(mut a: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut v = Options {
        address: String::new(),
        system: None,
        messages: false,
        record: None,
        replay: None,
        seconds: None,
        simulator: false,
        control: false,
        lan: false,
        window: true,
        plan: None,
        layout: None,
        language: None,
        explicit: false,
        port: None,
        sim_port: 0,
        sim_flicker: None,
    };
    while let Some(x) = a.next() {
        let mut value = || {
            a.next().ok_or(tr!(
                "a value is missing after {x}",
                "za {x} chybí hodnota",
                "nach {x} fehlt ein Wert"
            ))
        };
        match x.as_str() {
            "--simulator" => v.simulator = true,
            "--control" => v.control = true,
            "--system" => {
                let id = value()?;
                let system = System::from_id(&id);
                v.system = Some(system.ok_or(tr!(
                    "unknown kind of command station {id}",
                    "neznámý typ centrály {id}",
                    "unbekannter Zentralentyp {id}"
                ))?);
            }
            "--lan" => v.lan = true,
            "--language" => {
                let id = value()?;
                let language = Language::from_id(&id);
                v.language = Some(language.ok_or(tr!(
                    "--language can be en, cs or de, not {id}",
                    "--language může být en, cs nebo de, ne {id}",
                    "--language kann en, cs oder de sein, nicht {id}"
                ))?);
            }
            "--plan" => v.plan = Some(value()?.into()),
            "--layout" => v.layout = Some(value()?),
            "--no-window" => v.window = false,
            "--port" => {
                v.port = Some(value()?.parse().map_err(|_| {
                    pick(
                        "--port needs a port number",
                        "--port chce číslo portu",
                        "--port braucht eine Portnummer",
                    )
                })?)
            }
            "--sim-port" => {
                v.sim_port = value()?.parse().map_err(|_| {
                    pick(
                        "--sim-port needs a port number",
                        "--sim-port chce číslo portu",
                        "--sim-port braucht eine Portnummer",
                    )
                })?
            }
            "--sim-flicker" => {
                v.sim_flicker = Some(value()?.parse().map_err(|_| {
                    pick(
                        "--sim-flicker needs the number of a sensor",
                        "--sim-flicker chce číslo snímače",
                        "--sim-flicker braucht die Nummer eines Melders",
                    )
                })?)
            }
            "--messages" => v.messages = true,
            "--record" => v.record = Some(value()?),
            "--replay" => v.replay = Some(value()?),
            "--seconds" => {
                v.seconds = Some(value()?.parse().map_err(|_| {
                    pick(
                        "--seconds needs a number",
                        "--seconds chce číslo",
                        "--seconds braucht eine Zahl",
                    )
                })?)
            }
            _ if x.starts_with('-') => {
                return Err(tr!(
                    "unknown option {x}",
                    "neznámá volba {x}",
                    "unbekannte Option {x}"
                ))
            }
            _ => {
                v.explicit = true;
                v.address = x;
            }
        }
    }
    if v.explicit {
        let system = *v.system.get_or_insert(System::LbServer);
        v.address = system.complete(&v.address)?;
    } else if v.system.is_some() && !v.control {
        return Err(tr!(
            "add the address of the command station to --system",
            "k --system zadejte i adresu centrály",
            "geben Sie bei --system auch die Adresse der Zentrale an"
        ));
    }
    if v.simulator && (v.explicit || v.control) {
        return Err(tr!(
            "--simulator can not be combined with a real command station",
            "--simulator nejde kombinovat se skutečnou centrálou",
            "--simulator lässt sich nicht mit einer echten Zentrale kombinieren"
        ));
    }
    if v.plan.is_some() && v.layout.is_some() {
        return Err(tr!(
            "--plan can not be combined with --layout",
            "--plan nejde kombinovat s --layout",
            "--plan lässt sich nicht mit --layout kombinieren"
        ));
    }
    if (v.simulator || v.control) && (v.messages || v.record.is_some() || v.replay.is_some()) {
        return Err(tr!(
            "--messages, --record and --replay are only for listening without the panel",
            "--messages, --record a --replay jsou jen pro poslech bez panelu",
            "--messages, --record und --replay sind nur zum Mithören ohne Stellpult"
        ));
    }
    Ok(v)
}

fn ms(t: SystemTime) -> u128 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

/// Line of a recording: milliseconds since 1970, space, mark (C/D/L), space, text.
fn to_record(t: SystemTime, u: &Event) -> String {
    match u {
        Event::Connected => format!("{} C ", ms(t)),
        Event::Disconnected(d) => format!("{} D {d}", ms(t)),
        Event::Line(r) => format!("{} L {r}", ms(t)),
    }
}

fn from_record(line: &str) -> Option<(SystemTime, Event)> {
    let mut c = line.splitn(3, ' ');
    let t = UNIX_EPOCH.checked_add(Duration::from_millis(c.next()?.parse().ok()?))?;
    let mark = c.next()?;
    let text = c.next().unwrap_or("").to_string();
    let u = match mark {
        "C" => Event::Connected,
        "D" => Event::Disconnected(text),
        "L" => Event::Line(text),
        _ => return None,
    };
    Some((t, u))
}

/// For listening, where a damaged plan only means less information.
fn plan_to_read(v: &Options) -> Plan {
    let plan = v.plan.as_deref().and_then(|s| plan::load(s).ok());
    plan.unwrap_or_default()
}

/// The address and the kind of the command station from the plan, for the panel as well
/// as for listening. Err = the user has to add it.
fn station_of(plan: &Plan) -> Result<(System, String), String> {
    let system = plan.system()?;
    if plan.command_station.is_empty() {
        return Err(tr!(
            "add the address of the command station, the layout does not have it yet",
            "přidejte adresu centrály, u kolejiště ještě není",
            "geben Sie die Adresse der Zentrale an, die Anlage hat noch keine"
        ));
    }
    Ok((system, system.complete(&plan.command_station)?))
}

fn replay(v: &Options, file: &str) -> io::Result<()> {
    let mut state = State::default();
    state.follow(&plan_to_read(v));
    let mut now = UNIX_EPOCH;
    let mut first = None;
    let mut out = io::stdout().lock();
    for (i, line) in BufReader::new(File::open(file)?).lines().enumerate() {
        let line = line?;
        let Some((t, u)) = from_record(&line) else {
            eprintln!(
                "{}",
                tr!(
                    "line {} of the record can not be read",
                    "řádek {} záznamu nejde přečíst",
                    "Zeile {} der Aufzeichnung kann nicht gelesen werden",
                    i + 1
                )
            );
            continue;
        };
        now = t;
        let since = *first.get_or_insert(t);
        state.settle(t);
        if let (Some(text), true) = (state.handle_event(t, &u), v.messages) {
            let s = t.duration_since(since).map_or(0.0, |d| d.as_secs_f64());
            writeln!(out, "{s:>9.3} s  {text}")?;
        }
    }
    write!(
        out,
        "{}",
        render(
            &state,
            pick("(record)", "(záznam)", "(Aufzeichnung)"),
            now,
            false
        )
    )
}

fn live(v: &Options) -> io::Result<()> {
    let mut record = match &v.record {
        Some(s) => Some(File::options().create(true).append(true).open(s)?),
        None => None,
    };
    let (tx, rx) = channel();
    let plan = plan_to_read(v);
    let (system, address) = match v.explicit {
        true => (v.system.unwrap_or(System::LbServer), v.address.clone()),
        false => station_of(&plan).map_err(io::Error::other)?,
    };
    let remote = link::connect(system, address.clone(), false, tx);
    remote.follow(plan.settings());

    let mut state = State::default();
    state.bridged = !system.is_loconet();
    state.follow(&plan);
    let mut recent: VecDeque<String> = VecDeque::new();
    let start = Instant::now();
    let on_screen = !v.messages && io::stdout().is_terminal();
    let mut redraw_at = Instant::now();
    let mut out = io::stdout().lock();
    loop {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok((t, u)) => {
                if let Some(z) = &mut record {
                    writeln!(z, "{}", to_record(t, &u))?;
                }
                if let Some(text) = state.handle_event(t, &u) {
                    let text = format!("{:>9.3} s  {text}", start.elapsed().as_secs_f64());
                    if v.messages {
                        writeln!(out, "{text}")?;
                    } else {
                        recent.push_back(text);
                        if recent.len() > 8 {
                            recent.pop_front();
                        }
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if v.seconds.is_some_and(|s| start.elapsed().as_secs() >= s) {
            break;
        }
        state.settle(SystemTime::now());
        if on_screen && redraw_at <= Instant::now() {
            redraw_at = Instant::now() + Duration::from_millis(250);
            let mut text = render(&state, &address, SystemTime::now(), true);
            text.push_str(pick(
                "\nLast messages (quit: Ctrl+C):\n",
                "\nPoslední zprávy (konec: Ctrl+C):\n",
                "\nLetzte Meldungen (Beenden: Ctrl+C):\n",
            ));
            recent.iter().for_each(|p| {
                text.push_str(p);
                text.push('\n');
            });
            // overwrite in place, clear the rest of every line and of the screen
            write!(out, "\x1b[H{}\x1b[J", text.replace('\n', "\x1b[K\n"))?;
            out.flush()?;
        }
    }
    if !on_screen {
        write!(
            out,
            "\n{}",
            render(&state, &address, SystemTime::now(), false)
        )?;
    }
    Ok(())
}

/// Port of the panel for a browser and a tablet.
const PORT: u16 = 8050;

/// Where a tablet opens the panel: the address of this computer in the network with the
/// command station. Sends nothing, only picks the interface.
fn address_for_tablet(station: &str, port: u16) -> String {
    let station = station
        .parse()
        .ok()
        .filter(|a: &SocketAddr| !a.ip().is_loopback());
    let towards = station.unwrap_or(([192, 168, 1, 1], 80).into());
    let own = || {
        let s = UdpSocket::bind("0.0.0.0:0").ok()?;
        s.connect(towards).ok()?;
        Some(s.local_addr().ok()?.ip().to_string())
    };
    let ip = own().unwrap_or(tr!(
        "IP-address-of-the-computer",
        "IP-adresa-počítače",
        "IP-Adresse-des-Computers"
    ));
    format!("http://{ip}:{port}/")
}

/// What a request wants to have on the programming track.
fn on_track(json: &str) -> Option<Owner> {
    let o: serde_json::Value = serde_json::from_str(json).ok()?;
    let elsewhere = o["main"] == true || o["any"] == true;
    let programs =
        ["identify", "read", "write", "address", "reset"].contains(&o["action"].as_str()?);
    let owner = Owner::deserialize(&o["address"]).ok()?;
    (programs && !elsewhere).then_some(owner)
}

/// Control and the panel server; runs until `quit` says so. `window` = when the application's
/// own window was last heard from, `running` receives the panel URL.
fn panel(
    v: &Options,
    quit: &dyn Fn() -> bool,
    window: Option<&Mutex<Instant>>,
    running: impl FnOnce(String),
) -> io::Result<()> {
    let ip = if v.lan { "0.0.0.0" } else { "127.0.0.1" };
    let file = v.plan.clone();
    let mut p = match &file {
        Some(s) => plan::load(s).map_err(io::Error::other)?,
        // nowhere to save anything
        None => profiles::example(),
    };
    // Remember the command station we connect to for the next time
    let mut system = p.system().map_err(io::Error::other)?;
    if let Some(chosen) = v.system.filter(|_| v.control) {
        if !v.explicit && chosen != system {
            return Err(io::Error::other(pick(
                "add the address of the command station to --system",
                "k --system zadejte i adresu centrály",
                "geben Sie bei --system auch die Adresse der Zentrale an",
            )));
        }
        if v.explicit && (p.command_station != v.address || chosen != system) {
            p.command_station = v.address.clone();
            p.command_station_system = chosen.info().id.into();
            if let Some(s) = &file {
                plan::save(s, &p)?;
            }
        }
        system = chosen;
    }

    // our own window does not need a fixed port, a browser and a tablet do
    let port = v
        .port
        .unwrap_or(if window.is_some() && !v.lan { 0 } else { PORT });
    let l = TcpListener::bind((ip, port))
        .map_err(|e| io::Error::new(e.kind(), format!("port {port}: {e}")))?;
    let port = l.local_addr()?.port();

    let world = Arc::new(Mutex::new(World::new(&p)));
    // positions of simulated trains make sense only with the layout they belong to
    let mut trains_moved = false;
    let address = if !v.simulator {
        station_of(&p).map_err(io::Error::other)?.1
    } else {
        let mut w = world.lock().unwrap();
        if let Some(s) = v.sim_flicker.filter(|s| !w.sensors().contains(s)) {
            return Err(io::Error::other(tr!(
                "sensor {s} is not in the plan",
                "snímač {s} není v plánu",
                "Melder {s} ist nicht im Gleisplan"
            )));
        }
        w.flickers = v.sim_flicker;
        // trains stay where they were, like on a real layout
        let stored = file.as_deref().map(simulated_layout);
        if let Some(Ok(text)) = stored.map(std::fs::read_to_string) {
            if let Err(e) = w.restore(&text) {
                trains_moved = true;
                eprintln!(
                    "{}",
                    tr!(
                        "Trains in the simulator begin at home: {e}",
                        "Vlaky v simulátoru začínají doma: {e}",
                        "Die Züge im Simulator beginnen zu Hause: {e}"
                    )
                );
            }
        }
        drop(w);
        let address = simulator::start(v.sim_port, &world)?.to_string();
        system = System::LbServer;
        println!(
            "{}",
            tr!(
                "Simulated command station: {address}",
                "Simulovaná centrála: {address}",
                "Simulierte Zentrale: {address}"
            )
        );
        address
    };
    let (tx, events) = channel();
    let remote = link::connect(system, address.clone(), true, tx);
    remote.follow(p.settings());

    let tablet = v.lan.then(|| Tablet {
        address: address_for_tablet(&address, port),
        access: access::shared(),
    });
    let tablet_address = tablet.as_ref().map(|t| t.address.clone());
    let pictures = || file.as_deref().map(Pictures::of);
    let board = Arc::new(Board::new(Catalogue::find(), pictures(), tablet));
    let pictures = pictures();
    let list_pictures = || pictures.as_ref().map(Pictures::list).unwrap_or_default();
    let (tx, commands) = channel();
    let _server = web::start(l, board.clone(), tx)?;
    println!(
        "{}",
        tr!(
            "Control panel: http://127.0.0.1:{port}/  (quit: Ctrl+C)",
            "Ovládací panel: http://127.0.0.1:{port}/  (konec: Ctrl+C)",
            "Stellpult: http://127.0.0.1:{port}/  (Beenden: Ctrl+C)"
        )
    );
    io::stdout().flush()?;
    running(format!("http://127.0.0.1:{port}/"));

    let mut journal = file.as_deref().map(|s| {
        let about = format!(
            "Hradlo {}, {} {}, {}, {} {address}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            if v.simulator { "simulator" } else { "control" },
            system.info().id,
        );
        Journal::new(s, v.simulator, about)
    });
    let start = Instant::now();
    let mut controller = Controller::new(address, v.simulator, start);
    controller.set_system(system);
    if journal.is_some() {
        controller.keep_records();
    }
    if let Some(tablet) = tablet_address {
        // the code must not get into the record of the operation
        let code = access::shared().code();
        println!(
            "{}",
            tr!(
                "Panel for other devices: {tablet}  (code {code})",
                "Panel pro další zařízení: {tablet}  (kód {code})",
                "Stellpult für weitere Geräte: {tablet}  (Code {code})"
            )
        );
        controller.notify(tr!(
            "panel for other devices: {tablet}, the code is under the button Other devices",
            "panel pro další zařízení: {tablet}, kód je pod tlačítkem Další zařízení",
            "Stellpult für weitere Geräte: {tablet}, den Code zeigt die Schaltfläche Weitere Geräte"
        ));
    }
    let service_file = file.as_deref().map(|f| service::file_for(f, v.simulator));
    if let Some(s) = &service_file {
        controller.set_service(service::load(s).map_err(io::Error::other)?);
    }
    controller.pictures = list_pictures();
    controller.set_plan(p);
    controller.remind_of_times();
    *board.plan.lock().unwrap() = controller.published_plan();
    let decoders_file = file.as_deref().map(decoders::file_for);
    if let Some(s) = &decoders_file {
        controller.set_decoders(decoders::load(s).map_err(io::Error::other)?);
    }
    let positions_file = file.as_deref().map(|p| positions::file_for(p, v.simulator));
    if let Some(s) = positions_file.as_ref().filter(|_| !trains_moved) {
        controller.set_positions(positions::load(s).unwrap_or_else(|e| {
            eprintln!(
                "{}",
                tr!(
                    "The remembered positions of trains can not be read: {e}",
                    "Zapamatované polohy vlaků nejdou přečíst: {e}",
                    "Die gespeicherten Positionen der Züge können nicht gelesen werden: {e}"
                )
            );
            Positions::default()
        }));
    }
    if v.simulator {
        controller.trains_placed(world.lock().unwrap().places());
    }
    let mut positions_saved = (controller.positions_version(), start);
    let mut decoders_saved = controller.decoders_version();
    let mut service_saved = controller.service_version();
    *board.decoders.lock().unwrap() = controller.decoders().json();
    let mut traffic_published = None;
    let mut language = lang::get();
    let mut publish_at = start;
    let mut stopping_since: Option<Instant> = None;
    // a changed plan belongs to the simulator, to the pictures and to the page too
    let use_plan = |controller: &mut Controller, p: Plan| {
        if v.simulator {
            world.lock().unwrap().set_plan(&p);
        }
        if let Some(all) = &pictures {
            all.follow(controller.plan(), &p);
            controller.pictures = all.list();
        }
        controller.set_plan(p);
        if v.simulator {
            controller.trains_placed(world.lock().unwrap().places());
        }
        *board.plan.lock().unwrap() = controller.published_plan();
    };
    let run = || -> io::Result<()> {
        loop {
            let now = Instant::now();
            // waiting for the network sets the pace of the loop
            let mut received = events.recv_timeout(Duration::from_millis(5)).ok();
            while let Some((t, u)) = received {
                controller.handle_event(t, Instant::now(), &u);
                received = events.try_recv().ok();
            }
            while let Ok(s) = commands.try_recv() {
                let (p, stops, reply) = (s.request, s.stops, s.reply);
                let now = Instant::now();
                let asked = asked_by_user(&p);
                if let Some(asked) = &asked {
                    controller.record(Kind::User, asked.as_str());
                }
                let late = if may_start(&p) {
                    controller.stopped_since(stops)
                } else {
                    Ok(())
                };
                let result = match p {
                    _ if late.is_err() => late.map(|()| String::new()),
                    Request::Command(p) if p == "report" => {
                        save_report(journal.as_mut(), &mut controller, window.is_some())
                    }
                    Request::Command(p) if v.simulator && p == "sim-home" => {
                        world.lock().unwrap().place_home();
                        controller.forget_positions(None);
                        controller.forget_directions();
                        controller.end_automation();
                        controller.drop_routes(now);
                        controller.trains_placed(world.lock().unwrap().places());
                        controller.command(now, "stop").map(|()| String::new())
                    }
                    Request::Command(p) if v.simulator && p.starts_with("sim-stick ") => {
                        let address = p["sim-stick ".len()..].parse().unwrap_or(0);
                        controller.notify(world.lock().unwrap().stick(address));
                        Ok(String::new())
                    }
                    // for the tests of what happens then
                    Request::Command(p) if cfg!(debug_assertions) && p == "trial-fault" => {
                        panic!("trial fault")
                    }
                    Request::Command(p) if p.starts_with("language ") => {
                        let known = Language::from_id(&p["language ".len()..]);
                        let known = known.ok_or(tr!("unknown language", "neznámý jazyk", "unbekannte Sprache"));
                        known.map(|l| {
                            lang::choose(l);
                            String::new()
                        })
                    }
                    Request::Command(p) => {
                        let put = match v.simulator {
                            true => controller.put_simulated(&mut world.lock().unwrap(), &p),
                            false => None,
                        };
                        let result = put.unwrap_or_else(|| {
                            controller.command_from(now, s.page.as_deref(), &p)
                        });
                        // the simulator has more locomotives than home tracks
                        let words: Vec<&str> = p.split_whitespace().collect();
                        if let (true, Ok(()), ["train", a, "1"]) =
                            (v.simulator, &result, &words[..])
                        {
                            world.lock().unwrap().place(a.parse().unwrap_or(0), None);
                        }
                        result.map(|()| String::new())
                    }
                    Request::Check(json) => controller.check_timetable(&json),
                    Request::CheckJourney(json) => controller.check_journey(&json),
                    Request::Journey(json) => {
                        let result = controller.send_journey(now, &json);
                        // the user says where the locomotive stands
                        if let (true, Ok(())) = (v.simulator, &result) {
                            let j: serde_json::Value =
                                serde_json::from_str(&json).unwrap_or_default();
                            let number = |key: &str| j[key].as_u64()?.try_into().ok();
                            if let (Some(address), from) = (number("address"), number("from")) {
                                world.lock().unwrap().place(address, from);
                            }
                        }
                        result.map(|()| String::new())
                    }
                    Request::Measure(json) => controller.measure(now, &json),
                    Request::Picture(address, data) => match &pictures {
                        Some(all) => all.save(address, &data).map(|()| {
                            controller.pictures = all.list();
                            String::new()
                        }),
                        None => Err(tr!(
                            "this plan is not in any file",
                            "tenhle plán není v žádném souboru", "dieser Gleisplan ist in keiner Datei"
                        )),
                    },
                    Request::Program(json) => {
                        let result = controller.program(now, &json);
                        // in the simulator it is put on the programming track
                        if let (true, Ok(()), Some(a)) = (v.simulator, &result, on_track(&json)) {
                            world.lock().unwrap().place_for_programming(a);
                        }
                        result.map(|()| String::new())
                    }
                    Request::Plan(z, _) if z != controller.version => Err(tr!(
                        "somebody else has changed the plan in the meantime, reload the page",
                        "plán mezitím změnil někdo jiný, načtěte stránku znovu", "jemand anderes hat den Gleisplan inzwischen geändert, laden Sie die Seite neu"
                    )),
                    Request::Plan(_, json) => Plan::from_json(&json).map(Plan::with_drives).and_then(|p| {
                        controller.can_change_plan(&p)?;
                        if let Some(s) = &file {
                            if p.name != controller.plan().name {
                                profiles::check_new_name(s, &p.name)?;
                            }
                            plan::save(s, &p).map_err(|e| {
                                tr!("it can not be saved: {e}", "nejde uložit: {e}", "Speichern nicht möglich: {e}")
                            })?;
                        }
                        remote.follow(p.settings());
                        use_plan(&mut controller, p);
                        Ok(String::new())
                    }),
                };
                if let (Some(asked), Err(e)) = (asked, &result) {
                    controller.record(Kind::User, format!("{asked}: {e}"));
                }
                let _ = reply.send(result);
            }
            if language != lang::get() {
                language = lang::get();
                controller.set_plan(controller.plan().clone());
                *board.plan.lock().unwrap() = controller.published_plan();
            }
            if v.simulator {
                for h in std::mem::take(&mut world.lock().unwrap().notices) {
                    controller.notify(h);
                }
            }
            if window.is_some_and(|o| o.lock().unwrap().elapsed() < Duration::from_secs(3)) {
                let _ = controller.command(Instant::now(), "alive");
            }
            controller.tick(Instant::now());
            if controller.take_silence() {
                remote.reconnect();
            }
            if let Some(p) = controller.take_renamed() {
                // the decoder already has the new address, so the list has to follow
                match (&file, controller.can_change_plan(&p)) {
                    (_, Err(e)) => controller.notify(tr!(
                        "Change the address in the list by hand: {e}",
                        "Adresu v seznamu změňte ručně: {e}",
                        "Ändern Sie die Adresse in der Liste von Hand: {e}"
                    )),
                    (file, Ok(())) => {
                        if let Some(Err(e)) = file.as_ref().map(|s| plan::save(s, &p)) {
                            controller.notify(tr!(
                                "the plan could not be saved: {e}",
                                "plán se nepodařilo uložit: {e}",
                                "der Gleisplan konnte nicht gespeichert werden: {e}"
                            ));
                        }
                        use_plan(&mut controller, p);
                    }
                }
            }
            if service_saved != controller.service_version() {
                service_saved = controller.service_version();
                let saved = service_file
                    .as_ref()
                    .map(|s| service::save(s, controller.service()));
                if let Some(Err(e)) = saved {
                    controller.notify(tr!(
                        "the data about locomotives could not be saved: {e}",
                        "údaje o lokomotivách se nepodařilo uložit: {e}",
                        "die Daten der Loks konnten nicht gespeichert werden: {e}"
                    ));
                }
            }
            if decoders_saved != controller.decoders_version() {
                decoders_saved = controller.decoders_version();
                *board.decoders.lock().unwrap() = controller.decoders().json();
                let saved = decoders_file
                    .as_ref()
                    .map(|s| decoders::save(s, controller.decoders()));
                if let Some(Err(e)) = saved {
                    controller.notify(tr!(
                        "the values of decoders could not be saved: {e}",
                        "hodnoty dekodérů se nepodařilo uložit: {e}",
                        "die Werte der Decoder konnten nicht gespeichert werden: {e}"
                    ));
                }
            }
            let (version, saved_at) = positions_saved;
            let wait = stopping_since.is_none() && saved_at.elapsed() < Duration::from_secs(1);
            if version != controller.positions_version() && !wait {
                positions_saved = (controller.positions_version(), Instant::now());
                let saved = positions_file
                    .as_ref()
                    .map(|s| positions::save(s, controller.positions()));
                if let Some(Err(e)) = saved {
                    controller.notify(tr!(
                        "the positions of trains could not be saved: {e}",
                        "polohy vlaků se nepodařilo uložit: {e}",
                        "die Positionen der Züge konnten nicht gespeichert werden: {e}"
                    ));
                }
            }
            if let Some(z) = controller.next_to_send(Instant::now()) {
                if let Err(e) = remote.send(&z) {
                    controller.notify(tr!(
                        "the command could not be sent: {e}",
                        "povel se nepodařilo odeslat: {e}",
                        "der Befehl konnte nicht gesendet werden: {e}"
                    ));
                }
            }
            write_records(&mut journal, &mut controller);
            if now >= publish_at {
                publish_at = now + Duration::from_millis(100);
                board.publish(controller.json(SystemTime::now()));
                *board.departures.lock().unwrap() = controller.departures_json();
                *board.statistics.lock().unwrap() = controller.statistics_json();
                if traffic_published != Some(controller.traffic_version()) {
                    traffic_published = Some(controller.traffic_version());
                    *board.traffic.lock().unwrap() = controller.traffic_json();
                }
            }
            let expired = v.seconds.is_some_and(|s| start.elapsed().as_secs() >= s);
            match stopping_since {
                None if expired || quit() => {
                    controller.shut_down(Instant::now());
                    stopping_since = Some(Instant::now());
                }
                Some(since)
                    if controller.queue_empty() || since.elapsed() > Duration::from_secs(2) =>
                {
                    // give the last message time to arrive
                    thread::sleep(Duration::from_millis(200));
                    if !controller.queue_empty() {
                        let text = tr!(
                            "Attention: the stop could not be sent, check the trains",
                            "Pozor: nepodařilo se odeslat zastavení, zkontrolujte vlaky", "Achtung: Der Haltbefehl konnte nicht gesendet werden, prüfen Sie die Züge"
                        );
                        eprintln!("{text}");
                        controller.record(Kind::Notice, text);
                    }
                    controller.record(
                        Kind::Notice,
                        tr!(
                            "the program ended",
                            "program skončil",
                            "das Programm wurde beendet"
                        ),
                    );
                    // the last minute of running
                    if let Some(Err(e)) = service_file
                        .as_ref()
                        .filter(|_| *controller.service() != Default::default())
                        .map(|s| service::save(s, controller.service()))
                    {
                        eprintln!("{e}");
                    }
                    write_records(&mut journal, &mut controller);
                    if let Some(s) = file.as_deref().filter(|_| v.simulator) {
                        let layout = world.lock().unwrap().store();
                        if let Err(e) = std::fs::write(simulated_layout(s), layout) {
                            eprintln!(
                                "{}",
                                tr!(
                                    "The simulated layout could not be saved: {e}",
                                    "Simulované kolejiště se nepodařilo uložit: {e}",
                                    "Die simulierte Anlage konnte nicht gespeichert werden: {e}"
                                )
                            );
                        }
                    }
                    return Ok(());
                }
                _ => {}
            }
        }
    };
    // a fault of the program must not leave the trains going
    catch_unwind(AssertUnwindSafe(run)).unwrap_or_else(|cause| {
        let sent = controller.last_messages();
        let sent = sent.iter().try_for_each(|m| remote.send(m));
        // time for the messages to leave
        thread::sleep(Duration::from_millis(300));
        let why = fault_text(cause);
        let text = match sent {
            Ok(()) => tr!(
                "Hradlo has failed and has sent a stop to all trains, check them ({why})",
                "Hradlo selhalo a všem vlakům poslalo zastavení, zkontrolujte je ({why})", "Hradlo ist abgestürzt und hat allen Zügen einen Haltbefehl gesendet, prüfen Sie sie ({why})"
            ),
            Err(_) => tr!(
                "Hradlo has failed, stop the trains by the button on the command station ({why})",
                "Hradlo selhalo, zastavte vlaky tlačítkem na centrále ({why})", "Hradlo ist abgestürzt, halten Sie die Züge mit der Taste an der Zentrale an ({why})"
            ),
        };
        controller.record(Kind::Notice, text.as_str());
        write_records(&mut journal, &mut controller);
        Err(io::Error::other(text))
    })
}

/// What a request looks like in the record of the day; None = it changes nothing.
/// Could the request set a train in motion?
fn may_start(r: &Request) -> bool {
    match r {
        Request::Command(p) => control::may_start(p),
        Request::Journey(_) | Request::Measure(_) => true,
        _ => false,
    }
}

fn asked_by_user(r: &Request) -> Option<String> {
    match r {
        Request::Command(p) if p == "alive" || p == "report" => None,
        Request::Command(p) => Some(p.clone()),
        Request::Journey(json) => Some(format!("journey {json}")),
        Request::Program(json) => Some(format!("program {json}")),
        Request::Plan(..) => Some("save the plan".into()),
        Request::Measure(json) => Some(format!("measure {json}")),
        Request::Picture(address, _) => Some(format!("picture of {address}")),
        Request::Check(_) | Request::CheckJourney(_) => None,
    }
}

/// A record that can not be written must not get in the way of the trains.
fn write_records(journal: &mut Option<Journal>, controller: &mut Controller) {
    let records = controller.take_records();
    if let Some(Err(e)) = journal.as_mut().map(|j| j.write(&records)) {
        *journal = None;
        controller.notify(tr!(
            "the record of the operation can not be written: {e}",
            "záznam provozu nejde zapisovat: {e}",
            "die Betriebsaufzeichnung kann nicht geschrieben werden: {e}"
        ));
    }
}

/// One file with everything needed to look for a fault; the answer says where it is.
fn save_report(
    journal: Option<&mut Journal>,
    controller: &mut Controller,
    show: bool,
) -> Result<String, String> {
    let failed = |e: io::Error| {
        tr!(
            "it can not be saved: {e}",
            "nejde uložit: {e}",
            "Speichern nicht möglich: {e}"
        )
    };
    let journal = journal.ok_or(tr!(
        "there is no record of the operation",
        "záznam provozu není k dispozici",
        "es gibt keine Betriebsaufzeichnung"
    ))?;
    journal.write(&controller.take_records()).map_err(failed)?;
    let now = SystemTime::now();
    let state = controller.json(now);
    let file = journal
        .report(now, &state, controller.plan())
        .map_err(failed)?;
    if let (true, Some(folder)) = (show, file.parent()) {
        // the page says where the file is, so nothing is lost when this fails
        let _ = profiles::open(folder.as_os_str());
    }
    Ok(file.display().to_string())
}

/// What a fault of the program (a panic) says about itself.
fn fault_text(cause: Box<dyn Any + Send>) -> String {
    let text = cause.downcast_ref::<String>().cloned();
    let text = text.or_else(|| cause.downcast_ref::<&str>().map(|s| s.to_string()));
    text.unwrap_or_default()
}

/// Started by a double click in Windows, the program gets a console only for itself.
/// The one of a terminal stays.
#[cfg(windows)]
fn close_own_console() {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
        fn FreeConsole() -> i32;
        fn SetStdHandle(which: u32, handle: *mut std::ffi::c_void) -> i32;
    }
    let mut list = [0; 2];
    // SAFETY: the list has room for as many numbers as it says and nothing uses the console yet
    unsafe {
        if GetConsoleProcessList(list.as_mut_ptr(), list.len() as u32) == 1 {
            FreeConsole();
            // The numbers of the closed console may soon belong to something else, and then
            // no other program can be started with them, the installer of an update included.
            for which in [-10, -11, -12] {
                SetStdHandle(which as u32, std::ptr::null_mut());
            }
        }
    }
}

fn main() -> ExitCode {
    lang::set(lang::of_system());
    if std::env::args().any(|a| a == "-h" || a == "--help") {
        print!("{}", help());
        return ExitCode::SUCCESS;
    }
    // an update tries the new program this way
    if std::env::args().any(|a| a == "--version") {
        println!("Hradlo {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let quit = Arc::new(AtomicBool::new(false));
    let mut v = match options(std::env::args().skip(1)) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}\n\n{}", help());
            return ExitCode::from(2);
        }
    };
    let profiles = match v.plan {
        Some(_) => None,
        None => Profiles::of_user(),
    };
    // a named file has its settings next to it
    let settings = match (&v.plan, &profiles) {
        (Some(file), _) => Some(file.with_extension("settings.json")),
        (None, Some(p)) => {
            p.take_over_settings();
            Some(p.settings())
        }
        _ => None,
    };
    lang::start(settings.clone());
    access::start(settings.clone());
    if let Some(chosen) = v.language {
        lang::set(chosen);
    }
    // neither a mode nor a command station given: offer the start screen
    let listening = v.explicit || v.messages || v.record.is_some() || v.seconds.is_some();
    let show_start = v.window && !v.simulator && !v.control && !listening;
    let runs = show_start || v.simulator || v.control;
    let mut problem = None;
    if let Some(p) = &profiles {
        if runs {
            problem = p.prepare().err();
        }
        let chosen = match &v.layout {
            None => Ok(()),
            Some(name) => p.find(name).and_then(|id| p.choose(&id)),
        };
        if let Err(e) = chosen {
            eprintln!("{}", tr!("error: {e}", "chyba: {e}", "Fehler: {e}"));
            return ExitCode::FAILURE;
        }
        v.plan = p.chosen().map(|id| p.file(&id));
    }
    let result = match v.replay.clone() {
        Some(s) => replay(&v, &s),
        None if runs => {
            let k = quit.clone();
            #[cfg(windows)]
            if v.window {
                close_own_console();
            }
            if let Err(e) = ctrlc::set_handler(move || k.store(true, Ordering::SeqCst)) {
                eprintln!(
                    "{}",
                    tr!(
                        "Ctrl+C will not work: {e}",
                        "Ctrl+C nepůjde použít: {e}",
                        "Ctrl+C wird nicht funktionieren: {e}"
                    )
                );
            }
            if v.window {
                let start = window::Start {
                    profiles,
                    settings,
                    problem,
                    shown: show_start,
                };
                window::start(v, start, quit).map_err(|e| io::Error::other(e.to_string()))
            } else {
                if let Some(e) = problem {
                    eprintln!("{e}");
                }
                panel(&v, &|| quit.load(Ordering::SeqCst), None, |_| {})
            }
        }
        None => live(&v),
    };
    match result {
        // output closed for example by `head` is not an error
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => {
            eprintln!("{}", tr!("error: {e}", "chyba: {e}", "Fehler: {e}"));
            ExitCode::FAILURE
        }
        _ => ExitCode::SUCCESS,
    }
}
