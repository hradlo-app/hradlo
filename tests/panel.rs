//! The whole program with the simulator: commands over HTTP, driving, safeguards.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

/// Process, address of the panel, plan and whether to leave the files in place.
struct Program(Child, String, std::path::PathBuf, bool);

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
        if self.3 {
            return; // the files are for the next start
        }
        let _ = std::fs::remove_file(&self.2);
        for kind in [
            "backup",
            "decoders",
            "settings",
            "trains",
            "simulated-trains",
            "simulator",
        ] {
            let _ = std::fs::remove_file(self.2.with_extension(format!("{kind}.json")));
        }
        let _ = std::fs::remove_dir_all(self.2.with_extension("logs"));
    }
}

/// The layout for which these tests are written; the program itself has only an example.
const LAYOUT: &str = include_str!("data/layout.json");

fn layout() -> hradlo::plan::Plan {
    hradlo::plan::Plan::from_json(LAYOUT).unwrap()
}

impl Program {
    fn new(options: &[&str]) -> Self {
        // a separate file for every test, so that the user's plan is never touched
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let plan =
            std::env::temp_dir().join(format!("hradlo-panel-{}-{n}.json", std::process::id()));
        std::fs::write(&plan, LAYOUT).unwrap();
        Self::with_plan(options, plan)
    }

    fn with_plan(options: &[&str], plan: std::path::PathBuf) -> Self {
        // a language chosen before the restart is kept
        let chosen = plan.with_extension("settings.json").exists();
        let language: &[&str] = if chosen { &[] } else { &["--language", "en"] };
        let mut p = Command::new(env!("CARGO_BIN_EXE_hradlo"))
            .args(language)
            .args(options)
            .args(["--no-window", "--port", "0", "--plan"])
            .arg(&plan)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut r = BufReader::new(p.stdout.take().unwrap());
        let mut line = String::new();
        while !line.contains("http://") {
            line.clear();
            assert!(r.read_line(&mut line).unwrap() > 0);
        }
        let host = line.split("http://").nth(1).unwrap();
        let host = host.split('/').next().unwrap().to_string();
        Program(p, host, plan, false)
    }

    fn request(&self, headers: &str, body: &str) -> String {
        let mut s = TcpStream::connect(&self.1).unwrap();
        write!(s, "{headers}Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        let mut o = String::new();
        s.read_to_string(&mut o).unwrap();
        o
    }

    fn get(&self, path: &str) -> Vec<u8> {
        let mut s = TcpStream::connect(&self.1).unwrap();
        write!(s, "GET {path} HTTP/1.1\r\nHost: {}\r\n\r\n", self.1).unwrap();
        let mut o = vec![];
        s.read_to_end(&mut o).unwrap();
        o
    }

    fn get_text(&self, path: &str) -> String {
        String::from_utf8(self.get(path)).unwrap()
    }

    fn command(&self, p: &str) -> String {
        let h = &self.1;
        self.request(
            &format!(
                "POST /command HTTP/1.1\r\nHost: {h}\r\nOrigin: http://{h}\r\nX-Hradlo-Panel: 1\r\n"
            ),
            p,
        )
    }

    fn ok(&self, p: &str) {
        let o = self.command(p);
        assert!(o.starts_with("HTTP/1.1 200"), "{p}: {o}");
    }

    fn state(&self) -> String {
        let mut s = TcpStream::connect(&self.1).unwrap();
        write!(s, "GET /events HTTP/1.1\r\nHost: {}\r\n\r\n", self.1).unwrap();
        BufReader::new(s)
            .lines()
            .map(|r| r.unwrap())
            .find(|r| r.starts_with("data: {"))
            .unwrap()
    }

    /// Waits for a text in the state; `keep_alive` = behave like an open panel.
    fn wait_for(&self, text: &str, seconds: u64, keep_alive: bool) {
        let since = Instant::now();
        loop {
            if keep_alive {
                self.ok("alive");
            }
            let s = self.state();
            if s.contains(text) {
                return;
            }
            assert!(since.elapsed().as_secs() < seconds, "no {text}:\n{s}");
            sleep(Duration::from_millis(100));
        }
    }
}

#[test]
fn driving_and_lost_panel() {
    let p = Program::new(&["--simulator", "--sim-flicker", "32"]);
    p.wait_for("\"5\":[true", 5, true);
    p.wait_for("\"power\":true", 5, true);
    for lt in [200, 202, 203, 205, 206] {
        p.ok(&format!("switch {lt} 1"));
    }
    p.ok("acquire 11");
    p.wait_for(
        "\"address\":11,\"speed\":0,\"forward\":true,\"functions\":0,\"owned\":true",
        5,
        true,
    );
    p.ok("direction 11 0");
    p.ok("speed 11 126");
    p.wait_for("\"15\":[true", 15, true);
    assert!(p.command("switch 200 0").contains("OCCUPIED"));
    // the panel disappears: the program has to stop the train on its own
    p.wait_for("the trains were stopped", 12, false);
    p.wait_for("\"address\":11,\"speed\":0", 2, false);
    p.wait_for("\"32\":[true,true", 15, false);
}

/// The panel on the computer stays open, the device that drives the train falls asleep.
#[test]
fn train_stops_when_its_device_is_gone() {
    let p = Program::new(&["--simulator"]);
    p.wait_for("\"5\":[true", 5, true);
    p.ok("acquire 11");
    p.wait_for("\"owned\":true", 5, true);
    let h = &p.1;
    let head = format!(
        "POST /command HTTP/1.1\r\nHost: {h}\r\nX-Hradlo-Panel: 1\r\nX-Hradlo-Page: a1\r\n"
    );
    let o = p.request(&head, "speed 11 20");
    assert!(o.starts_with("HTTP/1.1 200"), "{o}");
    p.wait_for("\"address\":11,\"speed\":20", 3, true);
    p.wait_for("the panel that drove it does not respond", 10, true);
    p.wait_for("\"address\":11,\"speed\":0", 2, true);
}

/// Every command has a connection of its own, so an older one may come after Stop.
#[test]
fn late_command_does_not_undo_stop() {
    let p = Program::new(&["--simulator"]);
    p.wait_for("\"5\":[true", 5, true);
    p.ok("acquire 11");
    p.wait_for("\"owned\":true", 5, true);
    let stops = || {
        let s = p.state();
        let n = s.split("\"stops\":").nth(1).unwrap();
        n.split(',').next().unwrap().to_string()
    };
    let h = &p.1;
    let send = |path: &str, stops: &str, body: &str| {
        let headers = format!(
            "POST {path} HTTP/1.1\r\nHost: {h}\r\nX-Hradlo-Panel: 1\r\nX-Hradlo-Stops: {stops}\r\n"
        );
        p.request(&headers, body)
    };
    let before = stops();
    p.ok("stop");
    p.wait_for(
        &format!("\"stops\":{}", before.parse::<u64>().unwrap() + 1),
        5,
        true,
    );
    for (path, body) in [
        ("/command", "speed 11 60"),
        ("/journey", "{}"),
        ("/measure", "{}"),
    ] {
        let o = send(path, &before, body);
        assert!(
            o.contains("409") && o.contains("in the meantime"),
            "{path}: {o}"
        );
    }
    // what stops the train is never late
    assert!(send("/command", &before, "speed 11 0").starts_with("HTTP/1.1 200"));
    assert!(p.state().contains("\"address\":11,\"speed\":0"));
    assert!(send("/command", &stops(), "speed 11 60").starts_with("HTTP/1.1 200"));
}

#[test]
fn commands_only_from_panel() {
    let p = Program::new(&["--simulator"]);
    p.wait_for("\"connected\":true", 5, true);
    let h = p.1.clone();
    let head = format!("POST /command HTTP/1.1\r\nHost: {h}\r\n");
    for bad in [
        head.clone(),
        format!("{head}X-Hradlo-Panel: 1\r\nOrigin: http://evil.example\r\n"),
        "POST /command HTTP/1.1\r\nHost: evil.example\r\nX-Hradlo-Panel: 1\r\n".to_string(),
    ] {
        assert!(p.request(&bad, "stop").starts_with("HTTP/1.1 403"));
    }
    let page = p.request(&format!("GET / HTTP/1.1\r\nHost: {h}\r\n"), "");
    assert!(page.contains("Stop all trains"));
}

/// A program that acts as the command station, and its address. It chooses the port by itself:
/// a port found here in advance could be taken by somebody else in the meantime.
fn simulated_station() -> (Program, String) {
    let sim = Program::new(&["--simulator"]);
    sim.wait_for("\"connected\":true", 5, true);
    let state = sim.state();
    let address = state.split("\"address\":\"").nth(1).unwrap();
    let address = address.split('"').next().unwrap().to_string();
    (sim, address)
}

/// Ctrl+C while driving: the train is stopped first and the locomotive released.
#[cfg(unix)]
#[test]
fn quitting_stops_trains() {
    // one program acts as the command station, the other one controls it
    let (_sim, address) = simulated_station();
    let mut p = Program::new(&[&address, "--control"]);
    p.wait_for("\"power\":true", 5, true);
    p.wait_for("\"control\":\"own\"", 5, true);
    p.ok("acquire 11");
    p.wait_for("\"owned\":true", 5, true);
    p.ok("speed 11 60");
    let mut listener = TcpStream::connect(&address).unwrap();
    listener
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    sleep(Duration::from_millis(300));
    let id = p.0.id().to_string();
    assert!(Command::new("kill")
        .args(["-INT", &id])
        .status()
        .unwrap()
        .success());
    assert!(p.0.wait().unwrap().success());
    let mut b = [0; 4096];
    let mut text = String::new();
    while !text.contains("RECEIVE B5") {
        let n = listener.read(&mut b).expect("slot not released");
        text.push_str(&String::from_utf8_lossy(&b[..n]));
    }
    let stat = text.find("RECEIVE A0 01 00").expect("train not stopped");
    assert!(stat < text.find("RECEIVE B5 01").unwrap());
}

/// Two programs at one command station: the second one does nothing until the first one ends.
#[test]
fn second_program_stands_aside() {
    let (_sim, address) = simulated_station();
    let first = Program::new(&[&address, "--control"]);
    first.wait_for("\"control\":\"own\"", 5, true);
    let second = Program::new(&[&address, "--control"]);
    second.wait_for("\"control\":\"other\"", 5, true);
    second.wait_for("\"power\":true", 5, true);
    for request in ["stop", "acquire 11", "switch 200 0 1"] {
        let o = second.command(request);
        assert!(o.contains("another Hradlo controls"), "{request}: {o}");
    }
    second.ok("look-again");
    // the state still says "other" for a moment, so wait for the second answer itself
    let answers = || second.state().matches("Another Hradlo controls").count();
    let since = Instant::now();
    while answers() < 2 {
        assert!(since.elapsed().as_secs() < 5, "no second answer");
        sleep(Duration::from_millis(50));
    }
    second.wait_for("\"control\":\"other\"", 5, true);
    first.ok("switch 200 0 1");
    drop(first);
    second.ok("look-again");
    second.wait_for("\"control\":\"own\"", 5, true);
    second.ok("switch 200 1 1");
}

/// A program that acts as the command station, and one that controls it and drives
/// locomotive 11.
#[cfg(unix)]
fn station_and_control() -> (Program, Program, String) {
    let (sim, address) = simulated_station();
    let p = Program::new(&[&address, "--control"]);
    p.wait_for("\"power\":true", 5, true);
    p.wait_for("\"control\":\"own\"", 5, true);
    p.ok("acquire 11");
    p.wait_for("\"owned\":true", 5, true);
    p.ok("speed 11 60");
    p.wait_for("\"address\":11,\"speed\":60", 5, true);
    (sim, p, address)
}

#[cfg(unix)]
#[test]
fn fault_of_the_program_stops_trains() {
    let (_sim, mut p, address) = station_and_control();
    let mut listener = TcpStream::connect(address).unwrap();
    let limit = Some(Duration::from_secs(3));
    listener.set_read_timeout(limit).unwrap();
    sleep(Duration::from_millis(300));
    let _ = p.command("trial-fault");
    assert!(!p.0.wait().unwrap().success());
    let (mut b, mut text) = ([0; 4096], String::new());
    while !(text.contains("RECEIVE 85 7A") && text.contains("RECEIVE A0 01 01")) {
        let n = listener.read(&mut b).expect("trains not stopped");
        text.push_str(&String::from_utf8_lossy(&b[..n]));
    }
}

/// The connection stays open, but nothing comes through it any more.
#[cfg(unix)]
#[test]
fn silent_command_station() {
    let (sim, p, _) = station_and_control();
    let signal = |s: &str| {
        let id = sim.0.id().to_string();
        let sent = Command::new("kill").args([s, &id]).status().unwrap();
        assert!(sent.success());
    };
    signal("-STOP");
    p.wait_for("the command station stopped answering", 20, true);
    signal("-CONT");
    p.wait_for("\"connected\":true", 20, true);
    p.wait_for("\"address\":11,\"speed\":0", 5, true);
}

#[test]
fn saving_the_plan() {
    let p = Program::new(&["--simulator"]);
    p.wait_for("\"version\":1,\"connected\":true", 5, true);
    let h = p.1.clone();
    let save = |version: u32, body: &str| {
        p.request(
            &format!("POST /plan/{version} HTTP/1.1\r\nHost: {h}\r\nX-Hradlo-Panel: 1\r\n"),
            body,
        )
    };
    let mut new_plan = layout();
    assert!(p.command("switch 300 1").contains("is not in the plan"));
    new_plan.switches[0].address = 300;
    let sensors = std::mem::take(&mut new_plan.switches[0].sensors);
    assert!(save(1, &new_plan.json()).starts_with("HTTP/1.1 200"));
    p.wait_for("\"version\":2", 3, true);
    p.ok("switch 300 1");
    // neither an outdated version nor nonsense overwrites the plan
    assert!(save(1, &new_plan.json()).starts_with("HTTP/1.1 409"));
    assert!(save(2, "{}").starts_with("HTTP/1.1 409"));
    // a switch without sensors has got the one of its track
    new_plan.switches[0].sensors = sensors;
    assert_eq!(hradlo::plan::load(&p.2).unwrap(), new_plan.with_drives());
    let o = p.request(&format!("GET /plan HTTP/1.1\r\nHost: {h}\r\n"), "");
    assert!(o.contains("\"version\":2") && o.contains("\"address\": 300"));
}

#[test]
fn automatic_train() {
    let p = Program::new(&["--simulator"]);
    p.wait_for("\"power\":true", 5, true);
    p.wait_for("\"5\":[true", 5, true);
    p.ok("train 11 1");
    p.wait_for("\"text\":\"moving", 20, true);
    let o = p.command("speed 11 10");
    assert!(o.contains("runs automatically"), "{o}");
    p.ok("pause");
    p.wait_for("\"paused\":\"", 5, true);
    p.wait_for("\"address\":11,\"speed\":0,", 5, true);
    p.ok("resume");
    p.wait_for("\"paused\":null", 5, true);
    p.ok("train-take 11");
    p.wait_for("\"stage\":\"faulty\"", 5, true);
    let o = p.command("train-clear 11");
    assert!(o.contains("CONFIRM"), "{o}");
    p.ok("train-clear 11 1");
    p.wait_for("\"trains\":[]", 5, true);
}

#[cfg(unix)]
#[test]
fn language_can_be_changed() {
    let mut p = Program::new(&["--simulator"]);
    p.wait_for("{\"language\":\"en\"", 5, true);
    assert!(p.get_text("/").contains("<html lang=\"en\">"));
    assert!(p.get_text("/plan").contains("\"Switch 1\""));
    assert!(!p.command("language xx").starts_with("HTTP/1.1 200"));
    p.ok("language cs");
    p.wait_for("{\"language\":\"cs\"", 5, true);
    p.wait_for("LocoNet po síti", 5, true);
    // a plan that somebody is just editing can still be saved
    p.wait_for("\"version\":1,", 1, true);
    assert!(p.command("switch 9 0").contains("výhybka 9 není v plánu"));
    let kill = |p: &mut Program| {
        let id = p.0.id().to_string();
        let kill = Command::new("kill").args(["-INT", &id]).status().unwrap();
        assert!(kill.success() && p.0.wait().unwrap().success());
    };
    kill(&mut p);
    p.3 = true;
    // it is remembered, and the pages and the plan are in it from the beginning
    let p = Program::with_plan(&["--simulator"], p.2.clone());
    p.wait_for("{\"language\":\"cs\"", 5, true);
    for page in ["/", "/board"] {
        assert!(p.get_text(page).contains("<html lang=\"cs\">"), "{page}");
    }
    // names on the plan belong to the user
    assert!(p.get_text("/plan").contains("\"Switch 1\""));
}

/// After a restart the trains are offered where they stood, and nothing moves
/// before the user agrees.
#[cfg(unix)]
#[test]
fn trains_are_remembered() {
    const NOBODY: &str = "\"trains\":[]},\"detectors\"";
    let mut p = Program::new(&["--simulator"]);
    p.wait_for("\"power\":true", 5, true);
    p.wait_for("\"5\":[true", 5, true);
    // the panel knows how many sensors have reported
    p.wait_for("\"silent\":[],\"asking\":false", 15, true);
    p.wait_for("all sensors have reported their state: 40", 1, true);
    assert!(p.state().contains(NOBODY), "{}", p.state());
    p.ok("train 11 1");
    p.wait_for("\"text\":\"moving", 20, true);
    // on the line between the stations
    p.wait_for("\"29\":[true", 30, true);
    let id = p.0.id().to_string();
    let kill = Command::new("kill").args(["-INT", &id]).status().unwrap();
    assert!(kill.success() && p.0.wait().unwrap().success());
    p.3 = true;
    let p = Program::with_plan(&["--simulator"], p.2.clone());
    p.wait_for("\"29\":[true", 5, true);
    p.wait_for("\"trains\":[{\"address\":11,\"section\":28", 5, true);
    sleep(Duration::from_secs(1));
    assert!(p.state().contains("\"29\":[true"), "{}", p.state());
    p.ok("restore 11");
    p.wait_for(NOBODY, 5, true);
    p.wait_for("\"paused\":\"", 5, true);
    p.wait_for("\"address\":11,\"speed\":0,", 5, true);
    p.ok("resume");
    p.wait_for("\"text\":\"moving", 5, true);
}

/// Without the simulated layout nobody is offered to stand where it had been.
#[test]
fn unreadable_simulated_layout() {
    let file = std::env::temp_dir().join(format!("hradlo-panel-{}-bad.json", std::process::id()));
    std::fs::write(&file, LAYOUT).unwrap();
    std::fs::write(file.with_extension("simulator.json"), "{}").unwrap();
    let trains = r#"{"trains":[{"address":11,"section":28}]}"#;
    std::fs::write(file.with_extension("simulated-trains.json"), trains).unwrap();
    let p = Program::with_plan(&["--simulator"], file);
    p.wait_for("\"5\":[true", 5, true);
    assert!(
        p.state().contains("\"trains\":[]},\"detectors\""),
        "{}",
        p.state()
    );
}

#[test]
fn programming_a_decoder() {
    let p = Program::new(&["--simulator"]);
    p.wait_for("\"power\":true", 5, true);
    let h = p.1.clone();
    let program = |json: &str| {
        p.request(
            &format!("POST /program HTTP/1.1\r\nHost: {h}\r\nX-Hradlo-Panel: 1\r\n"),
            json,
        )
    };
    let stored = || p.request(&format!("GET /decoders HTTP/1.1\r\nHost: {h}\r\n"), "");
    let write = r#"{"action":"write","address":11,"values":[{"cv":3,"value":33}]"#;
    let o = program(&format!("{write}}}"));
    assert!(o.contains("CONFIRM"), "{o}");
    let o = program(&format!(r#"{write},"confirmed":true}}"#));
    assert!(o.starts_with("HTTP/1.1 200"), "{o}");
    p.wait_for("\"running\":false", 15, true);
    p.wait_for("\"power\":true", 1, true);
    let o = stored();
    assert!(o.contains("\"3\": 33"), "{o}");
    // kept in a file next to the plan
    let file = std::fs::read_to_string(p.2.with_extension("decoders.json")).unwrap();
    assert!(file.contains("\"3\": 33"), "{file}");
    // another page can not send it
    let o = p.request(&format!("POST /program HTTP/1.1\r\nHost: {h}\r\n"), "{}");
    assert!(o.starts_with("HTTP/1.1 403"), "{o}");
}

#[test]
fn model_time_and_departures() {
    let mut plan = layout();
    plan.trains[0].stops[0].departs = Some(14 * 60 + 20);
    let file = std::env::temp_dir().join(format!("hradlo-panel-{}-clock.json", std::process::id()));
    std::fs::write(&file, plan.json()).unwrap();
    let p = Program::with_plan(&["--simulator"], file);
    p.wait_for("\"power\":true", 5, true);
    assert!(p.get_text("/board").contains("<!DOCTYPE html>"));
    p.ok("clock-run 0");
    p.ok("clock 14 6");
    p.wait_for("\"clock\":{\"minute\":846,", 5, true);
    // published by the main loop a moment later
    let since = Instant::now();
    loop {
        let o = p.get_text("/departures");
        let clock = o.contains("\"clock\":{\"minute\":846,");
        if clock && o.contains("\"stations\":[\"") {
            break;
        }
        assert!(since.elapsed().as_secs() < 5, "{o}");
        sleep(Duration::from_millis(100));
    }
    for wrong in ["clock 24 0", "clock 5 60", "clock-rate 0", "clock-rate 11"] {
        let o = p.command(wrong);
        assert!(!o.starts_with("HTTP/1.1 200"), "{wrong}: {o}");
    }
}

#[test]
fn definitions_of_decoders() {
    let p = Program::new(&["--simulator"]);
    for part in ["/definitions/0", "/definitions/1", "/definitions/200"] {
        let o = p.get(part);
        let end = o.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let head = String::from_utf8_lossy(&o[..end]);
        assert!(head.starts_with("HTTP/1.1 200"), "{part}: {head}");
        assert!(head.contains("Content-Encoding: gzip"), "{head}");
        assert_eq!(o[end + 4..][..2], [0x1F, 0x8B]);
    }
    for part in ["/definitions/99999", "/definitions/", "/definitions/../x"] {
        let o = p.get_text(part);
        assert!(o.starts_with("HTTP/1.1 404"), "{part}: {o}");
    }
}

/// A station of another system (DCC-EX): what a program that only listens sends.
#[test]
fn another_system_is_only_asked() {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = l.local_addr().unwrap().to_string();
    let station = std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        s.set_read_timeout(Some(Duration::from_millis(200)))
            .unwrap();
        s.write_all(b"<iDCC-EX V-5.4.0 / MEGA / STANDARD_MOTOR_SHIELD G-1>\n<p1>\n<Q 5>\n")
            .unwrap();
        let (since, mut got) = (Instant::now(), vec![]);
        while since.elapsed() < Duration::from_secs(4) {
            let mut b = [0; 256];
            if let Ok(n) = s.read(&mut b) {
                got.extend_from_slice(&b[..n]);
            }
        }
        String::from_utf8(got).unwrap()
    });
    let listener = Command::new(env!("CARGO_BIN_EXE_hradlo"))
        .args(["--language", "en", "--messages", "--seconds", "4"])
        .args(["--system", "dcc-ex", &address])
        .output()
        .unwrap();
    let said = String::from_utf8(listener.stdout).unwrap();
    assert!(said.contains("track power on"), "{said}");
    let got = station.join().unwrap();
    assert!(got.contains("<s>"), "{got}");
    for asked in got.split_inclusive('>') {
        let asked = asked.trim();
        assert!(["<s>", "<Q>", "<#>", ""].contains(&asked), "sent {asked}");
    }
}

#[test]
fn train_sent_to_a_track() {
    let p = Program::new(&["--simulator"]);
    p.wait_for("\"power\":true", 5, true);
    p.wait_for("\"35\":[true", 5, true);
    let h = p.1.clone();
    let post = |path: &str, json: &str| {
        p.request(
            &format!("POST {path} HTTP/1.1\r\nHost: {h}\r\nX-Hradlo-Panel: 1\r\n"),
            json,
        )
    };
    let wish = r#"{"address":9,"from":35,"points":[{"sensor":7}],"station_speed":60,"line_speed":60,"functions":[0]}"#;
    let answer = post("/journey/check", wish);
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert!(answer.contains("\"ready\":true"), "{answer}");
    assert!(
        p.state().contains("\"trains\":[]},\"detectors\""),
        "only a check"
    );
    // not a track of the plan
    let o = post("/journey/check", &wish.replace("35", "99"));
    assert!(o.starts_with("HTTP/1.1 409"), "{o}");
    // another page can not send it
    let o = p.request(&format!("POST /journey HTTP/1.1\r\nHost: {h}\r\n"), wish);
    assert!(o.starts_with("HTTP/1.1 403"), "{o}");
    let o = post("/journey", wish);
    assert!(o.starts_with("HTTP/1.1 200"), "{o}");
    p.wait_for("\"journey\":\"end\"", 40, true);
    p.wait_for("\"7\":[true", 1, true);
}

#[test]
fn pictures_and_service_of_locomotives() {
    let p = Program::new(&["--simulator"]);
    p.wait_for("\"power\":true", 5, true);
    p.wait_for("\"35\":[true", 5, true);
    let h = p.1.clone();
    let post = |path: &str, body: &str| {
        p.request(
            &format!("POST {path} HTTP/1.1\r\nHost: {h}\r\nX-Hradlo-Panel: 1\r\n"),
            body,
        )
    };
    let refused = |o: String| assert!(o.starts_with("HTTP/1.1 4"), "{o}");
    // only a picture and only from the panel
    refused(post("/picture/9", "<svg>"));
    refused(p.request(&format!("POST /picture/9 HTTP/1.1\r\nHost: {h}\r\n"), ""));
    refused(p.get_text("/picture/9"));
    p.ok("cleaned 9");
    p.ok("clean-after 5");
    // the scale belongs to the plan
    let mut plan = hradlo::plan::load(&p.2).unwrap();
    plan.scale = Some(120);
    let o = post("/plan/1", &plan.json());
    assert!(o.starts_with("HTTP/1.1 200"), "{o}");
    p.wait_for("\"cleanAfter\":5", 5, true);
    p.wait_for("\"scale\":120", 5, true);
    // ending what has already ended is no fault
    refused(post("/measure", r#"{"do":"nonsense"}"#));
    let o = post("/measure", r#"{"do":"stop"}"#);
    assert!(o.starts_with("HTTP/1.1 200"), "{o}");
    refused(p.request(
        &format!("POST /measure HTTP/1.1\r\nHost: {h}\r\n"),
        r#"{"do":"stop"}"#,
    ));
}

#[cfg(unix)]
#[test]
fn switches_are_remembered() {
    let mut p = Program::new(&["--simulator"]);
    p.wait_for("\"power\":true", 5, true);
    p.ok("switch 205 0");
    p.wait_for("\"205\":false", 5, true);
    let id = p.0.id().to_string();
    let kill = Command::new("kill").args(["-INT", &id]).status().unwrap();
    assert!(kill.success() && p.0.wait().unwrap().success());
    p.3 = true;
    // the simulator says nothing about switches until they are moved
    let p = Program::with_plan(&["--simulator"], p.2.clone());
    p.wait_for("\"connected\":true", 5, true);
    let state = p.state();
    let last = state.split("\"lastSwitches\":").nth(1).unwrap();
    assert!(
        last[..last.find('}').unwrap()].contains("\"205\":false"),
        "{last}"
    );
}

/// Without `--plan` the layouts are in the folder of the user; here it is a temporary one.
#[test]
fn layouts_of_the_user() {
    let home = std::env::temp_dir().join(format!("hradlo-home-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let run = |options: &[&str]| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_hradlo"));
        c.env("HOME", &home)
            .env("APPDATA", &home)
            .env("XDG_CONFIG_HOME", &home)
            .args(["--language", "en", "--no-window", "--port", "0"])
            .args(options)
            .output()
            .unwrap()
    };
    // the first start creates the example
    let first = run(&["--simulator", "--seconds", "1"]);
    let said = String::from_utf8_lossy(&first.stderr).into_owned();
    assert!(first.status.success(), "{said}");
    let folder = match cfg!(target_os = "macos") {
        true => home.join("Library/Application Support/Hradlo"),
        false => home.join("Hradlo"),
    };
    let file = folder.join("profiles/example/layout.json");
    let example = hradlo::plan::load(&file).unwrap();
    assert_eq!(example.name, "Example");
    // trains of the simulator belong to the same layout
    assert!(file.with_extension("simulator.json").exists());
    let unknown = run(&["--simulator", "--layout", "Garden", "--seconds", "1"]);
    let said = String::from_utf8_lossy(&unknown.stderr).into_owned();
    assert!(
        !unknown.status.success() && said.contains("there is no profile Garden"),
        "{said}"
    );
    // nobody has filled in the command station yet
    let real = run(&["--control", "--layout", "Example", "--seconds", "1"]);
    let said = String::from_utf8_lossy(&real.stderr).into_owned();
    assert!(
        !real.status.success() && said.contains("add the address"),
        "{said}"
    );
    std::fs::remove_dir_all(home).unwrap();
}

/// What the user draws can be tried at once, without a restart.
#[test]
fn simulator_follows_the_plan() {
    use hradlo::plan::{Locomotive, Plan, Section};
    let file = std::env::temp_dir().join(format!("hradlo-panel-{}-new.json", std::process::id()));
    std::fs::write(&file, Plan::default().json()).unwrap();
    let p = Program::with_plan(&["--simulator"], file);
    p.wait_for("\"version\":1,\"connected\":true", 5, true);
    p.wait_for("\"power\":true", 5, true);
    let track = |sensor, from, to| Section {
        sensor: Some(sensor),
        name: format!("Track {sensor}"),
        lines: vec![vec![[from, 100.0], [to, 100.0]]],
        dead_end: true,
        slow: false,
        max_kmh: None,
        length: None,
        free_delay: 0.0,
        station: String::new(),
    };
    let plan = Plan {
        sections: vec![track(71, 0.0, 300.0), track(72, 300.0, 600.0)],
        locomotives: vec![Locomotive {
            address: 9,
            name: "First".into(),
            train_number: String::new(),
            functions: vec![String::new(); 9],
            helpers: vec![],
            details: Default::default(),
            drive: None,
        }],
        ..Plan::default()
    };
    let h = p.1.clone();
    let head = format!("POST /plan/1 HTTP/1.1\r\nHost: {h}\r\nX-Hradlo-Panel: 1\r\n");
    let answer = p.request(&head, &plan.json());
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    // both detectors answer and the locomotive stands on the first track
    p.wait_for("\"71\":[true", 10, true);
    p.wait_for("\"72\":[false", 10, true);
    p.ok("acquire 9");
    p.wait_for("\"address\":9,\"speed\":0", 5, true);
    p.wait_for("\"owned\":true", 5, true);
    p.ok("speed 9 126");
    p.wait_for("\"72\":[true", 20, true);
    p.wait_for("\"71\":[false", 20, true);
}

/// What happened can be read after the program has ended.
#[test]
fn record_of_the_operation() {
    let p = Program::new(&["--simulator"]);
    p.wait_for("\"connected\":true", 5, true);
    p.wait_for("\"power\":true", 5, true);
    p.ok("acquire 11");
    p.wait_for("\"owned\":true", 5, true);
    p.ok("function 11 10 1");
    assert!(p.command("speed 12 50").contains("409"));
    let folder = p.2.with_extension("logs");
    let read = || {
        let all = std::fs::read_dir(&folder).unwrap().flatten();
        let mut files = all.map(|f| f.path()).filter(|f| f.is_file());
        std::fs::read_to_string(files.next().unwrap()).unwrap()
    };
    // a slow computer sends the function only after the next request
    let since = Instant::now();
    while !read().contains("on: F10") {
        assert!(since.elapsed().as_secs() < 5, "{}", read());
        sleep(Duration::from_millis(50));
    }
    let answer = p.command("report");
    let file = answer.lines().last().unwrap();
    let report = std::fs::read_to_string(file).unwrap();
    for text in [
        "* connected",
        "$ acquire 11",
        "on: F10 [ED 0B 7F 23 02 0B 22",
        "$ speed 12 50: you do not control locomotive 12",
        "=== state ===",
        "\"sections\"",
    ] {
        assert!(report.contains(text), "no {text}:\n{report}");
    }
    assert!(!report.contains("alive"));
    // a fault of the program is the last thing in the record
    p.command("trial-fault");
    let since = Instant::now();
    while !read().contains("Hradlo has failed") {
        assert!(since.elapsed().as_secs() < 5, "{}", read());
        sleep(Duration::from_millis(50));
    }
}
