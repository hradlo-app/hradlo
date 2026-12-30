//! ESU ECoS: text commands like `set(1000, speed[50])`, answers in blocks from
//! `<REPLY ...>` or `<EVENT ...>` to `<END ...>`.

use crate::tr;
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use super::{LocoState, Outbox, Packet, Programmed, Report, Request, Station};
use crate::loconet::LAST_FUNCTION;

const ANSWER: Duration = Duration::from_secs(1);
const ASK: Duration = Duration::from_secs(3);
/// Objects of the command station.
const STATION: u32 = 1;
const PROGRAMMER: u32 = 5;
const PROGRAMMER_MAIN: u32 = 7;
const LOCOS: u32 = 10;
const SWITCHES: u32 = 11;
const INPUTS: u32 = 26;

#[derive(Default)]
pub struct Ecos {
    outbox: Outbox,
    rest: Vec<u8>,
    /// Lines of the block that is being received.
    block: Vec<String>,
    asked: Option<Instant>,
    /// Address -> object.
    locos: BTreeMap<u16, u32>,
    /// Object -> addresses with the output for each of its states.
    switches: BTreeMap<u32, Vec<(u16, bool)>>,
    /// Locomotives we are allowed to drive.
    controlled: BTreeSet<u32>,
    /// Those the user has already been told about.
    told: BTreeSet<u16>,
    task: Option<(u16, Option<u8>)>,
    /// Locomotives to be stopped as soon as the list tells their objects: after a lost
    /// connection the command may come before the list.
    to_stop: BTreeMap<u16, Request>,
}

/// `name[value]` in a line, for example `1000 speed[50]`.
pub(super) fn value<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = line;
    loop {
        let i = rest.find(name)?;
        let alone = i == 0 || !rest.as_bytes()[i - 1].is_ascii_alphanumeric();
        let after = &rest[i + name.len()..];
        if let (true, Some(v)) = (alone, after.strip_prefix('[')) {
            return Some(v.split(']').next().unwrap_or(v));
        }
        rest = after;
    }
}

fn object(line: &str) -> Option<u32> {
    line.split_whitespace().next()?.parse().ok()
}

impl Ecos {
    fn send(&mut self, text: String) {
        self.outbox
            .push(format!("{text}\n").into_bytes(), Some(ANSWER), 0);
    }

    /// A switch like `1g,1r` or `DCC5g,DCC5r`: address and whether it is the straight way.
    fn addresses(text: &str) -> Vec<(u16, bool)> {
        text.split(',')
            .filter_map(|a| {
                let a = a.trim().trim_start_matches(|c: char| !c.is_ascii_digit());
                let straight = a.ends_with('g');
                let n = a.trim_end_matches(['g', 'r']).parse().ok()?;
                Some((n, straight))
            })
            .collect()
    }

    fn switch_report(&self, id: u32, state: usize, out: &mut Vec<Report>) {
        let Some(outputs) = self.switches.get(&id) else {
            return;
        };
        // three-way switches have more states than outputs, those are left alone
        if let (2, Some(&(address, straight))) = (outputs.len(), outputs.get(state)) {
            out.push(Report::Switch { address, straight });
        }
    }

    fn line(&mut self, about: u32, line: &str, out: &mut Vec<Report>) {
        let id = object(line).unwrap_or(about);
        match id {
            STATION => {
                match value(line, "status") {
                    Some("GO") => out.push(Report::Power(true)),
                    Some(s) if s.starts_with("STOP") || s == "SHUTDOWN" => {
                        out.push(Report::Power(false))
                    }
                    _ => {}
                }
                if let Some(v) = value(line, "ApplicationVersion") {
                    out.push(Report::Name(format!("ECoS {v}")));
                }
            }
            PROGRAMMER => {
                // `cv[29,6,ok]` or `cv[29,error]`
                let Some(v) = value(line, "cv") else { return };
                let words: Vec<&str> = v.split(',').map(str::trim).collect();
                let Some((cv, _)) = self
                    .task
                    .filter(|t| words[0].parse() == Ok(t.0) && words.len() > 1)
                else {
                    return;
                };
                self.task = None;
                let read = words[1]
                    .parse()
                    .ok()
                    .filter(|_| words.last() == Some(&"ok"));
                let result = read.map_or(Programmed::Silence, Programmed::Done);
                out.push(Report::Cv { cv, result });
                self.send(format!("release({PROGRAMMER}, view)"));
            }
            100..=299 => {
                let bits = value(line, "state").and_then(|s| {
                    let hex = s.trim_start_matches("0x");
                    u32::from_str_radix(hex, 16).ok()
                });
                let Some(bits) = bits else { return };
                let first = (id - 100) as u16 * 16 + 1;
                out.extend((0..16).map(|i| Report::Sensor {
                    address: first + i,
                    occupied: bits >> i & 1 != 0,
                }));
            }
            1000..=19_999 => {
                let Some(loco) = self.locos.iter().find(|l| *l.1 == id).map(|l| *l.0) else {
                    return;
                };
                if line.contains("msg[CONTROL_LOST]") {
                    self.controlled.remove(&id);
                }
                let mut state = LocoState {
                    loco,
                    ..LocoState::default()
                };
                let number = |name| value(line, name).and_then(|v| v.trim().parse::<u16>().ok());
                state.speed = number("speed").map(|v| match v {
                    0 => 0,
                    v => (v + 1).min(127) as u8,
                });
                state.forward = number("dir").map(|d| d == 0);
                state.functions = value(line, "func").and_then(|f| {
                    let (n, on) = f.split_once(',')?;
                    let n: u8 = n.trim().parse().ok().filter(|n| *n <= LAST_FUNCTION)?;
                    Some((1 << n, u32::from(on.trim() == "1") << n))
                });
                if state.speed.is_some() || state.forward.is_some() || state.functions.is_some() {
                    out.push(Report::Loco(state));
                }
            }
            20_000..=39_999 => {
                if let Some(a) = value(line, "addrext") {
                    self.switches.insert(id, Self::addresses(a));
                }
                if let Some(s) = value(line, "state").and_then(|s| s.trim().parse().ok()) {
                    self.switch_report(id, s, out);
                }
            }
            _ => {}
        }
    }

    /// Only a stop waits for the list, nothing may start a train later.
    fn drive(&mut self, r: Request) {
        let Request::Drive {
            loco,
            speed,
            forward,
        } = r
        else {
            return;
        };
        let Some(&id) = self.locos.get(&loco) else {
            if speed <= 1 {
                self.to_stop.insert(loco, r);
            }
            return;
        };
        if !self.controlled.contains(&id) {
            // the program has decided to take it over
            self.send(format!("request({id}, control, force)"));
        }
        if speed == 1 {
            return self.send(format!("set({id}, stop)"));
        }
        let direction = if forward { 0 } else { 1 };
        let speed = speed.saturating_sub(1);
        self.send(format!("set({id}, dir[{direction}], speed[{speed}])"));
    }

    fn block(&mut self, lines: Vec<String>, out: &mut Vec<Report>) {
        let head = lines[0].clone();
        let end = lines.last().cloned().unwrap_or_default();
        let ok = end.starts_with("<END 0");
        let command = head
            .strip_prefix("<REPLY ")
            .map(|c| c.trim_end_matches('>').to_string());
        let about = head
            .strip_prefix("<EVENT ")
            .and_then(|e| e.trim_end_matches('>').trim().parse().ok())
            .unwrap_or(0);
        if let Some(command) = &command {
            self.outbox.answered();
            let id = command
                .split_once('(')
                .and_then(|c| c.1.split([',', ')']).next()?.trim().parse::<u32>().ok())
                .unwrap_or(0);
            if command.starts_with("request(") && command.contains("control") {
                if ok {
                    self.controlled.insert(id);
                } else {
                    self.controlled.remove(&id);
                }
                let loco = self.locos.iter().find(|l| *l.1 == id).map(|l| *l.0);
                if let (Some(loco), false) = (loco, ok) {
                    out.push(Report::Loco(LocoState {
                        loco,
                        speed: Some(0),
                        foreign: Some(true),
                        ..LocoState::default()
                    }));
                }
            }
            if !ok {
                if let Some((cv, _)) = self.task.filter(|_| id == PROGRAMMER) {
                    self.task = None;
                    out.push(Report::Cv {
                        cv,
                        result: Programmed::Silence,
                    });
                }
                return;
            }
            if id == LOCOS && command.contains("addr") {
                self.locos.clear();
                for l in &lines[1..lines.len() - 1] {
                    let address = value(l, "addr").and_then(|a| a.trim().parse().ok());
                    if let (Some(id), Some(address)) = (object(l), address) {
                        self.locos.insert(address, id);
                    }
                }
                for (loco, stop) in std::mem::take(&mut self.to_stop) {
                    if self.locos.contains_key(&loco) {
                        self.drive(stop);
                    }
                }
                return;
            }
        }
        for l in &lines[1..lines.len() - 1] {
            self.line(about, l, out);
            let Some(id) = object(l).filter(|_| command.is_some()) else {
                continue;
            };
            // lists of objects: watch each of them from now on
            if value(l, "addrext").is_some() || value(l, "ports").is_some() {
                self.send(format!("request({id}, view)"));
                self.send(format!("get({id}, state)"));
            }
        }
    }
}

impl Station for Ecos {
    fn outbox(&mut self) -> &mut Outbox {
        &mut self.outbox
    }

    fn start(&mut self, now: Instant) {
        self.rest.clear();
        self.block.clear();
        self.locos.clear();
        self.switches.clear();
        self.controlled.clear();
        self.to_stop.clear();
        self.task = None;
        self.asked = Some(now);
        self.send(format!("get({STATION}, info)"));
        self.send(format!("request({STATION}, view)"));
        self.send(format!("get({STATION}, status)"));
        self.send(format!("queryObjects({LOCOS}, addr)"));
        self.send(format!("queryObjects({SWITCHES}, addrext)"));
        self.send(format!("queryObjects({INPUTS}, ports)"));
    }

    fn poll(&mut self, now: Instant) {
        let passed = |t: Instant| now.saturating_duration_since(t) > ASK;
        if self.asked.is_none_or(passed) && self.outbox.idle() {
            self.asked = Some(now);
            self.send(format!("get({STATION}, status)"));
        }
    }

    fn request(&mut self, _now: Instant, r: Request, out: &mut Vec<Report>) {
        match r {
            Request::Inner(_) => {}
            Request::Power(on) => {
                let what = if on { "go" } else { "stop" };
                self.send(format!("set({STATION}, {what})"));
            }
            // the only way to stop also the trains of others is to cut the power
            Request::EmergencyStop => {
                let stop = format!("set({STATION}, stop)\n");
                self.outbox.urgent(stop.into_bytes());
            }
            Request::Drive { .. } => self.drive(r),
            Request::Functions { loco, on, changed } => {
                let Some(&id) = self.locos.get(&loco) else {
                    return;
                };
                for f in (0..=LAST_FUNCTION).filter(|f| changed >> f & 1 != 0) {
                    self.send(format!("set({id}, func[{f},{}])", on >> f & 1));
                }
            }
            Request::Switch {
                address,
                straight,
                active,
            } => {
                if !active {
                    return;
                }
                let found = self.switches.iter().find_map(|(id, outputs)| {
                    let state = outputs.iter().position(|o| *o == (address, straight))?;
                    (outputs.len() == 2).then_some((*id, state))
                });
                if let Some((id, state)) = found {
                    self.send(format!("request({id}, control)"));
                    self.send(format!("set({id}, state[{state}])"));
                    self.send(format!("release({id}, control)"));
                } else {
                    // not in the list of the command station
                    let output = if straight { 'g' } else { 'r' };
                    self.send(format!("set({SWITCHES}, switch[DCC{address}{output}])"));
                }
            }
            Request::Acquire(loco) => {
                let Some(&id) = self.locos.get(&loco) else {
                    out.push(Report::UnknownLoco(loco));
                    // it may have been added meanwhile, the program asks several times
                    self.send(format!("queryObjects({LOCOS}, addr)"));
                    if self.told.insert(loco) {
                        out.push(Report::Notice(tr!(
                            "ECoS does not have locomotive {loco} in its list, add it on the command \
                             station first", "lokomotivu {loco} nemá ECoS v seznamu, přidejte ji nejdřív na centrále", "die ECoS hat Lok {loco} nicht in ihrer Liste, fügen Sie sie zuerst in der Zentrale hinzu"
                        )));
                    }
                    return;
                };
                self.send(format!("request({id}, view)"));
                self.send(format!("get({id}, dir)"));
                for f in 0..=LAST_FUNCTION {
                    self.send(format!("get({id}, func[{f}])"));
                }
                // the speed ends the answer, so it has to come last
                self.send(format!("request({id}, control)"));
                self.send(format!("get({id}, speed)"));
            }
            Request::Release(loco) => {
                if let Some(&id) = self.locos.get(&loco) {
                    self.controlled.remove(&id);
                    self.send(format!("release({id}, control, view)"));
                }
            }
            Request::ReadCv(cv) => {
                self.task = Some((cv, None));
                self.send(format!("request({PROGRAMMER}, view)"));
                self.send(format!("set({PROGRAMMER}, mode[readdccdirect],cv[{cv}])"));
            }
            Request::WriteCv(cv, value) => {
                self.task = Some((cv, Some(value)));
                self.send(format!("request({PROGRAMMER}, view)"));
                self.send(format!(
                    "set({PROGRAMMER}, mode[writedccdirect],cv[{cv},{value}])"
                ));
            }
            Request::WriteMain { loco, cv, value } => self.send(format!(
                "set({PROGRAMMER_MAIN}, mode[writedccpomloco],addr[{loco}],cv[{cv},{value}])"
            )),
            Request::QuerySensors => self.send(format!("queryObjects({INPUTS}, ports)")),
            Request::QueryPower => self.send(format!("get({STATION}, status)")),
        }
    }

    fn receive(&mut self, _now: Instant, data: &[u8], out: &mut Vec<Report>) -> bool {
        let mut heard = false;
        for &b in data {
            if b != b'\n' && b != b'\r' {
                if self.rest.len() < 4096 {
                    self.rest.push(b);
                }
                continue;
            }
            let line = String::from_utf8_lossy(&self.rest).trim().to_string();
            self.rest.clear();
            if line.starts_with("<REPLY") || line.starts_with("<EVENT") {
                self.block = vec![line];
            } else if !line.is_empty() && !self.block.is_empty() {
                let end = line.starts_with("<END");
                self.block.push(line);
                if end {
                    heard = true;
                    let block = std::mem::take(&mut self.block);
                    self.block(block, out);
                }
            }
        }
        heard
    }

    fn lost(&mut self, _p: &Packet, _out: &mut Vec<Report>) {
        self.block.clear();
    }

    fn is_text(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_waits_for_the_list_of_locomotives() {
        let now = Instant::now();
        let mut e = Ecos::default();
        let mut out = Vec::new();
        e.start(now);
        for (loco, speed) in [(11, 0), (12, 40)] {
            let drive = Request::Drive {
                loco,
                speed,
                forward: true,
            };
            e.request(now, drive, &mut out);
        }
        let sent = |e: &mut Ecos| {
            let mut all = String::new();
            while let Some(p) = e.outbox.next(now) {
                all += std::str::from_utf8(&p.bytes).unwrap();
                e.outbox.answered();
            }
            all
        };
        assert!(!sent(&mut e).contains("speed"));
        let list = "<REPLY queryObjects(10, addr)>\n1000 addr[11]\n1001 addr[12]\n<END 0 (OK)>\n";
        e.receive(now, list.as_bytes(), &mut out);
        let wanted = "request(1000, control, force)\nset(1000, dir[0], speed[0])\n";
        assert_eq!(sent(&mut e), wanted, "and no late start of the other one");
    }
}
