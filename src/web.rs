//! Control panel in a browser: a small HTTP server that sends the state over SSE.

use crate::about;
use crate::access::{self, Access, Refusal, COOKIE};
use crate::lang::{self, pick};
use crate::{looks, tr};
use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::catalogue::Catalogue;
use crate::mistakes::mistakes;
use crate::pictures::{self, Pictures};
use crate::plan::Plan;
use crate::route_table;

pub const ICON: &str = include_str!("../tools/icon.svg");
const PAGE: &str = include_str!("web/panel.html");
pub const STYLE: &str = include_str!("web/panel.css");
pub const LOOKS: &str = include_str!("web/looks.css");
const SCRIPT: &str = include_str!("web/panel.js");
const EDITOR: &str = include_str!("web/editor.js");
const TRAINS: &str = include_str!("web/trains.js");
const DEFINITIONS: &str = include_str!("web/definitions.js");
const DECODERS: &str = include_str!("web/decoders.js");
const ZOOM: &str = include_str!("web/zoom.js");
const SIZES: &str = include_str!("web/sizes.js");
const COMPACT: &str = include_str!("web/compact.js");
const DRIVING: &str = include_str!("web/driving.js");
const RIDE: &str = include_str!("web/ride.js");
const JOURNEY: &str = include_str!("web/journey.js");
const CLOCK: &str = include_str!("web/clock.js");
const STATIONS: &str = include_str!("web/stations.js");
const SIGNALS: &str = include_str!("web/signals.js");
const SIGNAL_PICTURES: &str = include_str!("web/signal-pictures.js");
const GROUP: &str = include_str!("web/group.js");
const TABLET: &str = include_str!("web/tablet.js");
pub const ABOUT: &str = include_str!("web/about.js");
/// What a device sees before it enters the code.
const PAIR: &str = include_str!("web/pair.html");
const LISTS: &str = include_str!("web/lists.js");
const RULES: &str = include_str!("web/rules.js");
const TURNTABLES: &str = include_str!("web/turntables.js");
const ARROWS: &str = include_str!("web/arrows.js");
const MARKS: &str = include_str!("web/marks.js");
const WAGONS: &str = include_str!("web/wagons.js");
const SOUNDS: &str = include_str!("web/sounds.js");
const DRAWINGS: &str = include_str!("web/drawings.js");
const PANELS: &str = include_str!("web/panels.js");
const LEGEND: &str = include_str!("web/legend.js");
const ROUTE_TABLE: &str = include_str!("web/routetable.js");
const SERVICE: &str = include_str!("web/service.js");
const STATISTICS: &str = include_str!("web/statistics.js");
const GUIDE: &str = include_str!("web/guide.js");
const CHAPTERS: &str = include_str!("web/chapters.js");
const BOARD: &str = include_str!("web/board.html");
pub const LANG: &str = include_str!("web/lang.js");
/// Where the panel posts its requests, besides plans to be saved.
const REQUESTS: [&str; 8] = [
    "/mistakes",
    "/routes",
    "/command",
    "/measure",
    "/check",
    "/journey",
    "/journey/check",
    "/program",
];
const MAX_PLAN_SIZE: usize = 4 * 1024 * 1024;
/// Together for this computer, and together for all other devices.
const MAX_CONNECTIONS: usize = 64;
/// A browser opens 6 at once and every page keeps one.
const MAX_FROM_DEVICE: usize = 16;
/// All of the header has to come within this time, however slowly it is sent.
const HEADER_TIME: Duration = Duration::from_secs(5);
/// The same for the body from somebody who may control the layout.
const BODY_TIME: Duration = Duration::from_secs(30);

/// The page of the panel in the language of the program.
pub fn panel_page() -> String {
    looks::fill(&lang::page(PAGE))
}

/// The page of the departure board in the language of the program.
pub fn board_page() -> String {
    lang::page(BOARD)
}

pub enum Request {
    Command(String),
    /// Save a plan edited from the given version.
    Plan(u64, String),
    /// Check a timetable without saving it; the answer is JSON.
    Check(String),
    /// Find the way for a train without sending it there; the answer is JSON.
    CheckJourney(String),
    /// Send a train to a track (JSON).
    Journey(String),
    /// Measure the speed of a locomotive or use what is known about it (JSON).
    Measure(String),
    /// Picture of a locomotive as a PNG file; empty = remove it.
    Picture(u16, Vec<u8>),
    /// Program a decoder or handle its stored values (JSON).
    Program(String),
}

/// A request from the panel.
pub struct Submission {
    pub request: Request,
    /// How many stops the page knew about when it sent something that must not come after
    /// a later one (`Controller::stopped_since`).
    pub stops: Option<u64>,
    /// Which open page sent it (`Controller::command_from`).
    pub page: Option<String>,
    /// Where to send the result.
    pub reply: Sender<Result<String, String>>,
}

/// The page makes its name up itself, so anything else than a short word is ignored.
fn page_name(h: &str) -> Option<String> {
    let fits = (1..=32).contains(&h.len()) && h.bytes().all(|b| b.is_ascii_alphanumeric());
    fits.then(|| h.to_string())
}

/// Open connections by the address of the device.
#[derive(Default)]
struct Connections(Mutex<HashMap<IpAddr, usize>>);

/// One open connection, counted until it is dropped.
struct Place(Arc<Connections>, IpAddr);

impl Connections {
    /// The panel on this computer always has its places, whatever the others do.
    fn admit(self: &Arc<Self>, from: IpAddr) -> Option<Place> {
        let mut all = self.0.lock().unwrap();
        let own = from.is_loopback();
        let group = all.iter().filter(|(a, _)| a.is_loopback() == own);
        let together: usize = group.map(|(_, n)| n).sum();
        let count = all.get(&from).copied().unwrap_or(0);
        if together >= MAX_CONNECTIONS || !own && count >= MAX_FROM_DEVICE {
            return None;
        }
        all.insert(from, count + 1);
        Some(Place(self.clone(), from))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut all = self.0 .0.lock().unwrap();
        if let Some(n) = all.get_mut(&self.1) {
            *n -= 1;
            if *n == 0 {
                all.remove(&self.1);
            }
        }
    }
}

/// Reads a request only until the given time.
struct Timed {
    stream: TcpStream,
    until: Instant,
}

impl Read for Timed {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.stream.set_read_timeout(Some(left))?;
        self.stream.read(to)
    }
}

/// Access of other devices in the network.
pub struct Tablet {
    /// Where they open the panel.
    pub address: String,
    pub access: Arc<Access>,
}

impl Tablet {
    fn json(&self) -> String {
        access::invitation(&self.address, &self.access.code()).to_string()
    }
}

/// The latest state for all open pages.
#[derive(Default)]
pub struct Board {
    state: Mutex<(u64, String)>,
    changed: Condvar,
    /// The plan with everything derived from it, as JSON.
    pub plan: Mutex<String>,
    /// Known CV values of the decoders, as JSON.
    pub decoders: Mutex<String>,
    /// Messages exchanged with the command station, as JSON.
    pub traffic: Mutex<String>,
    /// Model time and departures, as JSON.
    pub departures: Mutex<String>,
    /// What has been counted on the layout, as JSON.
    pub statistics: Mutex<String>,
    /// Definitions of decoders, if they are installed.
    pub catalogue: Option<Catalogue>,
    /// None = the plan is not in any file, so there is no place for them.
    pub pictures: Option<Pictures>,
    /// None = only this computer may open the panel.
    pub tablet: Option<Tablet>,
    closed: AtomicBool,
}

/// Ends the server when it is dropped, so that its port is free again.
pub struct Server {
    board: Arc<Board>,
    address: SocketAddr,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.board.closed.store(true, Ordering::SeqCst);
        // the server waits for a connection
        let _ = TcpStream::connect_timeout(&self.address, Duration::from_secs(1));
    }
}

impl Board {
    pub fn new(
        catalogue: Option<Catalogue>,
        pictures: Option<Pictures>,
        tablet: Option<Tablet>,
    ) -> Self {
        Board {
            catalogue,
            pictures,
            tablet,
            ..Self::default()
        }
    }

    pub fn publish(&self, json: String) {
        let mut s = self.state.lock().unwrap();
        if s.1 != json {
            *s = (s.0 + 1, json);
            self.changed.notify_all();
        }
    }

    /// Waits for a newer state for at most a second (then returns even an unchanged one).
    fn next_state(&self, known: u64) -> (u64, String) {
        let s = self.state.lock().unwrap();
        let (s, _) = self
            .changed
            .wait_timeout_while(s, Duration::from_secs(1), |s| s.0 == known)
            .unwrap();
        s.clone()
    }
}

pub fn start(
    l: TcpListener,
    board: Arc<Board>,
    commands: Sender<Submission>,
) -> io::Result<Server> {
    let server = Server {
        board: board.clone(),
        address: (Ipv4Addr::LOCALHOST, l.local_addr()?.port()).into(),
    };
    let connections = Arc::new(Connections::default());
    thread::spawn(move || {
        for s in l.incoming().flatten() {
            if board.closed.load(Ordering::SeqCst) {
                return;
            }
            let from = s.peer_addr().map(|a| a.ip());
            let Some(place) = from.ok().and_then(|a| connections.admit(a)) else {
                continue;
            };
            let (t, p) = (board.clone(), commands.clone());
            thread::spawn(move || {
                // whoever sits at this computer needs no code
                let _ = serve(s, &t, &p, place.1.is_loopback());
            });
        }
    });
    Ok(server)
}

/// Only an IP address or localhost: a foreign site can not get here through its own domain.
fn own_host(host: &str) -> bool {
    let name = match host.rsplit_once(':') {
        Some((j, port)) if port.bytes().all(|b| b.is_ascii_digit()) => j,
        _ => host,
    };
    name == "localhost"
        || name
            .trim_start_matches('[')
            .trim_end_matches(']')
            .parse::<IpAddr>()
            .is_ok()
}

fn respond(s: &mut TcpStream, code: &str, typ: &str, body: &str) -> io::Result<()> {
    respond_with(s, code, typ, "", body)
}

/// `header` = one more line of the header with its end, or nothing.
fn respond_with(
    s: &mut TcpStream,
    code: &str,
    typ: &str,
    header: &str,
    body: &str,
) -> io::Result<()> {
    write!(
        s,
        "HTTP/1.1 {code}\r\nContent-Type: {typ}; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\n\
         {header}Connection: close\r\n\r\n{body}",
        body.len()
    )
}

/// A part of the catalogue of decoders, compressed already in its file.
fn respond_packed(s: &mut TcpStream, data: &[u8]) -> io::Result<()> {
    write!(
        s,
        "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\n\
         Content-Encoding: gzip\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        data.len()
    )?;
    s.write_all(data)
}

/// A picture has another address after every change, so the browser may keep it.
fn respond_picture(s: &mut TcpStream, data: &[u8]) -> io::Result<()> {
    write!(
        s,
        "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\n\
         Cache-Control: private, max-age=31536000, immutable\r\n\
         X-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        data.len()
    )?;
    s.write_all(data)
}

/// Reads the rest of a refused request first: closing the connection with unread
/// data would reset it, and the reason might never arrive.
fn refuse(
    s: &mut TcpStream,
    rest: &mut impl Read,
    length: usize,
    code: &str,
    why: &str,
) -> io::Result<()> {
    let _ = io::copy(&mut rest.take(length as u64), &mut io::sink());
    respond(s, code, "text/plain", why)
}

/// `own` = the request comes from this computer.
fn serve(
    mut s: TcpStream,
    board: &Board,
    commands: &Sender<Submission>,
    own: bool,
) -> io::Result<()> {
    s.set_write_timeout(Some(Duration::from_secs(5)))?;
    s.set_nodelay(true)?;
    let source = Timed {
        stream: s.try_clone()?,
        until: Instant::now() + HEADER_TIME,
    };
    let mut reader = BufReader::new(source).take((MAX_PLAN_SIZE + 16 * 1024) as u64);
    let mut first = String::new();
    (&mut reader).take(8 * 1024).read_line(&mut first)?;
    let mut words = first.split_whitespace();
    let (method, path) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
    let (mut host, mut origin, mut marked, mut length) = (String::new(), None, false, 0usize);
    let (mut key, mut stops, mut page) = (String::new(), None, None);
    loop {
        let mut r = String::new();
        if (&mut reader).take(8 * 1024).read_line(&mut r)? == 0 {
            return Ok(());
        }
        let r = r.trim_end();
        if r.is_empty() {
            break;
        }
        let Some((k, h)) = r.split_once(':') else {
            continue;
        };
        let h = h.trim();
        match k.to_ascii_lowercase().as_str() {
            "host" => host = h.to_string(),
            "origin" => origin = Some(h.to_string()),
            "x-hradlo-panel" => marked = true,
            "x-hradlo-stops" => stops = h.parse().ok(),
            "x-hradlo-page" => page = page_name(h),
            "cookie" => {
                let mut all = h.split(';').filter_map(|c| c.trim().split_once('='));
                if let Some((_, k)) = all.find(|(name, _)| *name == COOKIE) {
                    key = k.to_string();
                }
            }
            "content-length" => length = h.parse().unwrap_or(usize::MAX),
            _ => {}
        }
    }
    let text = "text/plain";
    if !own_host(&host) {
        let why = pick(
            "open the panel by the IP address",
            "otevřete panel přes IP adresu",
            "öffnen Sie das Stellpult über die IP-Adresse",
        );
        return refuse(&mut s, &mut reader, length, "403 Forbidden", why);
    }
    let foreign = origin.is_some_and(|p| p != format!("http://{host}"));
    if method == "POST" && (!marked || foreign) {
        let why = pick(
            "the command did not come from the panel",
            "povel nepřišel z panelu",
            "der Befehl kam nicht vom Stellpult",
        );
        return refuse(&mut s, &mut reader, length, "403 Forbidden", why);
    }
    let tablet = board.tablet.as_ref();
    let allowed = || own || tablet.is_some_and(|t| t.access.knows(&key));
    if allowed() {
        reader.get_mut().get_mut().until = Instant::now() + BODY_TIME;
    }
    match (method, path) {
        ("GET", "/icon.svg") => respond(&mut s, "200 OK", "image/svg+xml", ICON),
        ("GET", "/lang.js") => respond(&mut s, "200 OK", "text/javascript", LANG),
        ("POST", "/pair") if tablet.is_some() && length <= 20 => {
            let mut code = vec![0; length];
            reader.read_exact(&mut code)?;
            let code = String::from_utf8_lossy(&code);
            let answer = tablet.map(|t| t.access.pair(Instant::now(), &code));
            match answer {
                Some(Ok(key)) => {
                    // no script can read it
                    let cookie = format!(
                        "Set-Cookie: {COOKIE}={key}; Path=/; Max-Age=31536000; HttpOnly; \
                         SameSite=Lax\r\n"
                    );
                    respond_with(&mut s, "200 OK", text, &cookie, "")
                }
                Some(Err(Refusal::Wait(seconds))) => {
                    let why = tr!(
                        "too many wrong codes, try again in {seconds} s",
                        "příliš mnoho chybných kódů, zkuste to za {seconds} s",
                        "zu viele falsche Codes, versuchen Sie es in {seconds} s erneut"
                    );
                    respond(&mut s, "429 Too Many Requests", text, &why)
                }
                _ => {
                    let why = pick("the code is wrong", "kód nesouhlasí", "der Code ist falsch");
                    respond(&mut s, "403 Forbidden", text, why)
                }
            }
        }
        // nothing else gets out to a device that has not entered the code
        ("GET", "/" | "/board") if !allowed() => {
            respond(&mut s, "401 Unauthorized", "text/html", &lang::page(PAIR))
        }
        _ if !allowed() => {
            let why = pick(
                "enter the code first",
                "nejdřív zadejte kód",
                "geben Sie zuerst den Code ein",
            );
            refuse(&mut s, &mut reader, length, "401 Unauthorized", why)
        }
        ("GET", "/") => respond(&mut s, "200 OK", "text/html", &panel_page()),
        // only this computer shows the code
        ("GET", "/tablet") if own && tablet.is_some() => {
            let body = tablet.map(Tablet::json).unwrap_or_default();
            respond(&mut s, "200 OK", "application/json", &body)
        }
        ("POST", "/tablet") if own && tablet.is_some() => {
            let _ = io::copy(&mut reader.take(length as u64), &mut io::sink());
            let body = tablet.map(|t| {
                t.access.forget();
                t.json()
            });
            respond(
                &mut s,
                "200 OK",
                "application/json",
                &body.unwrap_or_default(),
            )
        }
        ("GET", "/about") => respond(
            &mut s,
            "200 OK",
            "application/json",
            &about::json().to_string(),
        ),
        ("GET", "/about.js") => respond(&mut s, "200 OK", "text/javascript", ABOUT),
        ("GET", "/tablet.js") => respond(&mut s, "200 OK", "text/javascript", TABLET),
        ("GET", "/panel.css") => respond(&mut s, "200 OK", "text/css", STYLE),
        ("GET", "/looks.css") => respond(&mut s, "200 OK", "text/css", LOOKS),
        ("GET", "/panel.js") => respond(&mut s, "200 OK", "text/javascript", SCRIPT),
        ("GET", "/editor.js") => respond(&mut s, "200 OK", "text/javascript", EDITOR),
        ("GET", "/trains.js") => respond(&mut s, "200 OK", "text/javascript", TRAINS),
        ("GET", "/definitions.js") => respond(&mut s, "200 OK", "text/javascript", DEFINITIONS),
        ("GET", "/decoders.js") => respond(&mut s, "200 OK", "text/javascript", DECODERS),
        ("GET", "/ride.js") => respond(&mut s, "200 OK", "text/javascript", RIDE),
        ("GET", "/journey.js") => respond(&mut s, "200 OK", "text/javascript", JOURNEY),
        ("GET", "/clock.js") => respond(&mut s, "200 OK", "text/javascript", CLOCK),
        ("GET", "/stations.js") => respond(&mut s, "200 OK", "text/javascript", STATIONS),
        ("GET", "/signals.js") => respond(&mut s, "200 OK", "text/javascript", SIGNALS),
        ("GET", "/signal-pictures.js") => {
            respond(&mut s, "200 OK", "text/javascript", SIGNAL_PICTURES)
        }
        ("GET", "/group.js") => respond(&mut s, "200 OK", "text/javascript", GROUP),
        ("GET", "/panels.js") => respond(&mut s, "200 OK", "text/javascript", PANELS),
        ("GET", "/legend.js") => respond(&mut s, "200 OK", "text/javascript", LEGEND),
        ("GET", "/routetable.js") => respond(&mut s, "200 OK", "text/javascript", ROUTE_TABLE),
        ("GET", "/lists.js") => respond(&mut s, "200 OK", "text/javascript", LISTS),
        ("GET", "/rules.js") => respond(&mut s, "200 OK", "text/javascript", RULES),
        ("GET", "/turntables.js") => respond(&mut s, "200 OK", "text/javascript", TURNTABLES),
        ("GET", "/arrows.js") => respond(&mut s, "200 OK", "text/javascript", ARROWS),
        ("GET", "/marks.js") => respond(&mut s, "200 OK", "text/javascript", MARKS),
        ("GET", "/wagons.js") => respond(&mut s, "200 OK", "text/javascript", WAGONS),
        ("GET", "/sounds.js") => respond(&mut s, "200 OK", "text/javascript", SOUNDS),
        ("GET", "/drawings.js") => respond(&mut s, "200 OK", "text/javascript", DRAWINGS),
        ("GET", "/service.js") => respond(&mut s, "200 OK", "text/javascript", SERVICE),
        ("GET", "/statistics.js") => respond(&mut s, "200 OK", "text/javascript", STATISTICS),
        ("GET", "/statistics") => {
            let body = board.statistics.lock().unwrap().clone();
            respond(&mut s, "200 OK", "application/json", &body)
        }
        ("GET", "/guide.js") => respond(&mut s, "200 OK", "text/javascript", GUIDE),
        ("GET", "/chapters.js") => respond(&mut s, "200 OK", "text/javascript", CHAPTERS),
        ("GET", "/zoom.js") => respond(&mut s, "200 OK", "text/javascript", ZOOM),
        ("GET", "/sizes.js") => respond(&mut s, "200 OK", "text/javascript", SIZES),
        ("GET", "/driving.js") => respond(&mut s, "200 OK", "text/javascript", DRIVING),
        ("GET", "/compact.js") => respond(&mut s, "200 OK", "text/javascript", COMPACT),
        ("GET", "/decoders") => {
            let body = board.decoders.lock().unwrap().clone();
            respond(&mut s, "200 OK", "application/json", &body)
        }
        ("GET", p) if p.starts_with("/definitions/") => {
            let n = p.trim_start_matches("/definitions/").parse().ok();
            let part = match (&board.catalogue, n) {
                (Some(c), Some(n)) => c.part(n)?,
                _ => None,
            };
            match part {
                Some(data) => respond_packed(&mut s, &data),
                None => respond(
                    &mut s,
                    "404 Not Found",
                    text,
                    pick(
                        "the definitions of decoders are missing",
                        "definice dekodérů chybí",
                        "die Decoderdefinitionen fehlen",
                    ),
                ),
            }
        }
        // /picture/ADDRESS/CHANGE
        ("GET", p) if p.starts_with("/picture/") => {
            let address = p.split('/').nth(2).and_then(|a| a.parse().ok());
            let picture = board.pictures.as_ref().zip(address);
            match picture.and_then(|(all, a)| all.load(a)) {
                Some(data) => respond_picture(&mut s, &data),
                None => respond(
                    &mut s,
                    "404 Not Found",
                    text,
                    pick("there is no picture", "obrázek není", "es gibt kein Bild"),
                ),
            }
        }
        ("GET", "/traffic") => {
            let body = board.traffic.lock().unwrap().clone();
            respond(&mut s, "200 OK", "application/json", &body)
        }
        ("GET", "/board") => respond(&mut s, "200 OK", "text/html", &board_page()),
        ("GET", "/departures") => {
            let body = board.departures.lock().unwrap().clone();
            respond(&mut s, "200 OK", "application/json", &body)
        }
        ("GET", "/plan") => {
            let body = board.plan.lock().unwrap().clone();
            respond(&mut s, "200 OK", "application/json", &body)
        }
        ("GET", "/events") => {
            write!(
                s,
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\
                 Cache-Control: no-store\r\nConnection: close\r\n\r\n"
            )?;
            let mut known = 0;
            // a device that has been signed out gets nothing more
            while !board.closed.load(Ordering::SeqCst) && allowed() {
                let (n, json) = board.next_state(known);
                known = n;
                write!(s, "data: {json}\n\n")?;
                // do not flood a slow tablet
                thread::sleep(Duration::from_millis(80));
            }
            Ok(())
        }
        ("POST", c)
            if REQUESTS.contains(&c) || c.starts_with("/plan/") || c.starts_with("/picture/") =>
        {
            let version: Option<u64> = c.strip_prefix("/plan/").map(|v| v.parse().unwrap_or(0));
            let picture: Option<u16> = c.strip_prefix("/picture/").map(|a| a.parse().unwrap_or(0));
            if length
                > match c {
                    // the text of an entry about maintenance
                    "/command" => 1024,
                    "/check" | "/journey" | "/journey/check" | "/measure" => 64 * 1024,
                    _ if picture.is_some() => pictures::MAX_SIZE,
                    // a backup of a decoder with thousands of CVs
                    "/program" => 1024 * 1024,
                    _ => MAX_PLAN_SIZE,
                }
            {
                let code = "413 Payload Too Large";
                return refuse(
                    &mut s,
                    &mut reader,
                    length,
                    code,
                    pick(
                        "the command is too long",
                        "dlouhý povel",
                        "der Befehl ist zu lang",
                    ),
                );
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body)?;
            if c == "/mistakes" || c == "/routes" {
                // a plan that is just being edited: nothing is changed or stored
                let plan = Plan::from_json(&String::from_utf8_lossy(&body));
                let found = plan.map(Plan::with_track_ends).map(|p| match c {
                    "/routes" => route_table::published(&p),
                    _ => serde_json::to_string(&mistakes(&p)).expect("mistakes are plain data"),
                });
                return match found {
                    Ok(json) => respond(&mut s, "200 OK", "application/json", &json),
                    Err(e) => respond(&mut s, "409 Conflict", text, &e),
                };
            }
            let (reply, rx) = channel();
            let request = if let Some(address) = picture {
                Request::Picture(address, body)
            } else {
                let body = String::from_utf8_lossy(&body).into_owned();
                match version {
                    Some(v) => Request::Plan(v, body),
                    None if c == "/check" => Request::Check(body),
                    None if c == "/journey" => Request::Journey(body),
                    None if c == "/journey/check" => Request::CheckJourney(body),
                    None if c == "/program" => Request::Program(body),
                    None if c == "/measure" => Request::Measure(body),
                    None => Request::Command(body),
                }
            };
            let _ = commands.send(Submission {
                request,
                stops,
                page,
                reply,
            });
            match rx.recv_timeout(Duration::from_secs(3)) {
                Ok(Ok(answer)) => respond(&mut s, "200 OK", text, &answer),
                Ok(Err(e)) => respond(&mut s, "409 Conflict", text, &e),
                Err(_) => respond(
                    &mut s,
                    "503 Service Unavailable",
                    text,
                    pick(
                        "the program does not respond",
                        "program neodpovídá",
                        "das Programm antwortet nicht",
                    ),
                ),
            }
        }
        _ => refuse(
            &mut s,
            &mut reader,
            length,
            "404 Not Found",
            pick("nothing here", "nic tu není", "hier ist nichts"),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The scripts of the panel share their names: a second function with the same name would replace
    /// the first one without a word.
    #[test]
    fn scripts_have_different_names() {
        let mut names = std::collections::HashMap::new();
        for part in PAGE.split("<script src=\"/").skip(1) {
            let file = part.split('"').next().unwrap();
            let path = format!("{}/src/web/{file}", env!("CARGO_MANIFEST_DIR"));
            for line in std::fs::read_to_string(path).unwrap().lines() {
                let line = line.strip_prefix("async ").unwrap_or(line);
                let kinds = ["function ", "const ", "let ", "class "];
                let Some(rest) = kinds.iter().find_map(|k| line.strip_prefix(k)) else {
                    continue;
                };
                let name = rest.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '$');
                let name = name.into_iter().next().unwrap().to_string();
                if name.is_empty() {
                    continue;
                }
                if let Some(other) = names.insert(name.clone(), file.to_string()) {
                    panic!("{name} is in {other} and in {file}");
                }
            }
        }
        assert!(names.len() > 300);
    }

    /// The guide speaks about buttons by their names and marks them by their ids.
    #[test]
    fn guide_knows_the_panel() {
        let start = include_str!("web/start.html");
        let scripts = [
            SCRIPT, EDITOR, TRAINS, DECODERS, JOURNEY, CLOCK, SIGNALS, LISTS, SERVICE, PANELS,
            RULES, TURNTABLES, ARROWS, MARKS, WAGONS, SOUNDS, ABOUT, STATIONS, LEGEND, COMPACT,
            DRIVING,
        ];
        let all = format!("{PAGE}{start}{}", scripts.concat());
        for (mark, end) in [("\\\"", "\\\""), ("„", "“")] {
            let mut rest = CHAPTERS;
            while let Some((_, after)) = rest.split_once(mark) {
                let (name, after) = after.split_once(end).unwrap();
                assert!(all.contains(name), "no button {name}");
                rest = after;
            }
        }
        for part in CHAPTERS.split("\"#").skip(1) {
            let id = part.split(['"', ' ']).next().unwrap();
            assert!(PAGE.contains(&format!("id=\"{id}\"")), "no place {id}");
        }
        let ids: Vec<_> = CHAPTERS
            .split("{id:\"")
            .skip(1)
            .map(|p| p.split('"').next().unwrap())
            .collect();
        let mut different = ids.clone();
        different.sort();
        different.dedup();
        assert_eq!(different.len(), ids.len());
        // they are remembered in the settings and in the address of the panel
        assert!(ids.join(".").len() < 1500);
        let letters = |i: &&str| i.bytes().all(|c| c.is_ascii_lowercase());
        assert!(ids.iter().all(letters));
    }

    #[test]
    fn server_ends() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = l.local_addr().unwrap();
        let board = Arc::new(Board::new(None, None, None));
        let (tx, _rx) = channel();
        let server = start(l, board.clone(), tx).unwrap();
        board.publish("{}".into());
        // an open page is let go too
        let mut page = TcpStream::connect(address).unwrap();
        let host = "GET /events HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n";
        page.write_all(host.as_bytes()).unwrap();
        let limit = Some(Duration::from_secs(5));
        page.set_read_timeout(limit).unwrap();
        assert!(page.read(&mut [0; 10]).unwrap() > 0);
        drop(server);
        page.read_to_end(&mut vec![]).unwrap();
        let free = (0..50).any(|_| {
            thread::sleep(Duration::from_millis(20));
            TcpListener::bind(address).is_ok()
        });
        assert!(free);
    }

    #[test]
    fn others_do_not_take_all_connections() {
        let all = Arc::new(Connections::default());
        let device = |n| IpAddr::from([192, 168, 1, n]);
        let mut places = vec![];
        for n in 0..10 {
            places.extend((0..100).map_while(|_| all.admit(device(n))));
            assert_eq!(
                places.len(),
                MAX_CONNECTIONS.min((n as usize + 1) * MAX_FROM_DEVICE)
            );
        }
        let own = IpAddr::from([127, 0, 0, 1]);
        let panel: Vec<_> = (0..100).map_while(|_| all.admit(own)).collect();
        assert_eq!(panel.len(), MAX_CONNECTIONS);
        places.clear();
        assert!(all.admit(device(5)).is_some() && all.admit(own).is_none());
        drop(panel);
        assert!(all.0.lock().unwrap().is_empty());
    }

    #[test]
    fn slow_requests_end() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut sender = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let mut reader = Timed {
            stream: l.accept().unwrap().0,
            until: Instant::now() + Duration::from_millis(300),
        };
        let since = Instant::now();
        thread::scope(|t| {
            // it sends all the time, but never the end
            t.spawn(|| {
                while since.elapsed() < Duration::from_secs(1) && sender.write_all(b"x").is_ok() {
                    thread::sleep(Duration::from_millis(20));
                }
            });
            assert!(reader.read_to_end(&mut vec![]).is_err());
            assert!(since.elapsed() < Duration::from_millis(900));
        });
    }

    /// Sends a request to the board; `own` = from the computer with Hradlo.
    fn ask(board: &Board, own: bool, first: &str, headers: &str, body: &str) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut s = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let length = body.len();
        write!(
            s,
            "{first} HTTP/1.1\r\nHost: 192.168.1.5:8050\r\n{headers}\
             Content-Length: {length}\r\n\r\n{body}"
        )
        .unwrap();
        let (tx, rx) = channel::<Submission>();
        thread::spawn(move || {
            for s in rx {
                let _ = s.reply.send(Ok("done".into()));
            }
        });
        thread::scope(|t| {
            t.spawn(|| serve(l.accept().unwrap().0, board, &tx, own));
            let mut o = String::new();
            s.read_to_string(&mut o).unwrap();
            o
        })
    }

    #[test]
    fn other_devices_need_the_code() {
        let access = Arc::new(Access::new(None));
        let board = Board::new(
            None,
            None,
            Some(Tablet {
                address: "http://192.168.1.5:8050/".into(),
                access: access.clone(),
            }),
        );
        *board.plan.lock().unwrap() = "the plan".into();
        let marked = "X-Hradlo-Panel: 1\r\n";
        let refused = |o: &str| o.starts_with("HTTP/1.1 401");

        // the computer itself needs no code and is the only one to show it
        assert!(ask(&board, true, "GET /plan", "", "").contains("the plan"));
        assert!(ask(&board, true, "POST /command", marked, "stop").ends_with("done"));
        assert!(ask(&board, true, "GET /tablet", "", "").contains(&access.code()));

        for path in ["/", "/board"] {
            let page = ask(&board, false, &format!("GET {path}"), "", "");
            assert!(refused(&page) && page.contains("id=\"code\""), "{path}");
        }
        for path in [
            "/plan",
            "/events",
            "/traffic",
            "/decoders",
            "/departures",
            "/statistics",
            "/tablet",
            "/about",
            "/panel.js",
            "/definitions/0",
            "/nothing",
        ] {
            let o = ask(&board, false, &format!("GET {path}"), "", "");
            assert!(refused(&o) && !o.contains("the plan"), "{path}: {o}");
        }
        for path in REQUESTS.into_iter().chain(["/plan/1", "/tablet"]) {
            let o = ask(&board, false, &format!("POST {path}"), marked, "stop");
            assert!(refused(&o), "{path}: {o}");
        }

        // a foreign page can not try the codes
        let code = access.code();
        let o = ask(&board, false, "POST /pair", "", &code);
        assert!(o.starts_with("HTTP/1.1 403") && !o.contains("Set-Cookie"));
        let o = ask(&board, false, "POST /pair", marked, "no");
        assert!(o.starts_with("HTTP/1.1 403") && !o.contains("Set-Cookie"));
        let o = ask(&board, false, "POST /pair", marked, &code);
        let cookie = o.split("Set-Cookie: ").nth(1).expect("no key");
        assert!(cookie.contains("; HttpOnly; SameSite=Lax\r\n"));
        let cookie = cookie.split(';').next().unwrap();
        let cookie = format!("Cookie: sizes=400-0-250; {cookie}\r\n");
        assert!(ask(&board, false, "GET /plan", &cookie, "").contains("the plan"));
        let both = format!("{cookie}{marked}");
        assert!(ask(&board, false, "POST /command", &both, "stop").ends_with("done"));
        // still not the code
        assert!(ask(&board, false, "GET /tablet", &cookie, "").starts_with("HTTP/1.1 404"));

        // signing out ends even an open page
        thread::scope(|t| {
            let page = t.spawn(|| ask(&board, false, "GET /events", &cookie, ""));
            thread::sleep(Duration::from_millis(200));
            assert!(!page.is_finished());
            let o = ask(&board, true, "POST /tablet", marked, "forget");
            assert!(o.contains(&access.code()) && !o.contains(&code));
            page.join().unwrap();
        });
        assert!(refused(&ask(&board, false, "GET /plan", &cookie, "")));
    }

    #[test]
    fn nobody_else_without_permission() {
        let board = Board::new(None, None, None);
        for first in ["GET /plan", "POST /pair", "POST /command"] {
            let o = ask(&board, false, first, "X-Hradlo-Panel: 1\r\n", "");
            assert!(o.starts_with("HTTP/1.1 401"), "{o}");
        }
        assert!(ask(&board, true, "GET /tablet", "", "").starts_with("HTTP/1.1 404"));
    }

    #[test]
    fn hosts() {
        for h in [
            "localhost:8050",
            "127.0.0.1:8050",
            "192.168.1.5",
            "[::1]:8050",
        ] {
            assert!(own_host(h), "{h}");
        }
        for h in [
            "",
            "evil.example:8050",
            "localhost.evil.example",
            "127.0.0.1.evil.example",
        ] {
            assert!(!own_host(h), "{h}");
        }
    }
}
