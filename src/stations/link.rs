//! Connections to command stations: TCP, UDP and serial ports, kept open for ever.

use crate::lang::pick;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use serialport::{FlowControl, SerialPort};

use super::{protocol, Address, Out, Protocol, Settings, System};
use crate::lbserver::{self, Closer, Event, Writer};

const READ_TIMEOUT: Duration = Duration::from_millis(200);
const WRITE_TIMEOUT: Duration = Duration::from_secs(1);
/// An Arduino restarts when its port is opened, so the first answer takes a while.
const FIRST_ANSWER: Duration = Duration::from_secs(8);

enum Input {
    /// Number of the connection and what came through it.
    Data(u32, io::Result<Vec<u8>>),
    Command(Vec<u8>),
    Follow(Settings),
    /// Nothing comes through the connection, open a new one.
    Reconnect,
    Close,
}

/// The program's end of the connection, which is closed together with it.
pub struct Remote(Kind);

enum Kind {
    LbServer(Option<Writer>, Closer),
    Other(Sender<Input>, bool),
}

impl Remote {
    /// Sends a LocoNet message.
    pub fn send(&self, message: &[u8]) -> io::Result<()> {
        let refused = || {
            io::Error::new(
                ErrorKind::PermissionDenied,
                pick(
                    "the program only listens",
                    "program jen poslouchá",
                    "das Programm hört nur mit",
                ),
            )
        };
        match &self.0 {
            Kind::LbServer(Some(w), _) => w.send(message),
            Kind::Other(tx, true) => tx.send(Input::Command(message.to_vec())).map_err(|_| {
                io::Error::new(
                    ErrorKind::NotConnected,
                    pick("no connection", "bez spojení", "keine Verbindung"),
                )
            }),
            _ => Err(refused()),
        }
    }

    pub fn follow(&self, plan: Settings) {
        if let Kind::Other(tx, _) = &self.0 {
            let _ = tx.send(Input::Follow(plan));
        }
    }

    /// Gives up a connection through which nothing comes any more, and opens a new one.
    pub fn reconnect(&self) {
        match &self.0 {
            Kind::LbServer(_, closer) => closer.reconnect(),
            Kind::Other(tx, _) => drop(tx.send(Input::Reconnect)),
        }
    }
}

impl Drop for Remote {
    fn drop(&mut self) {
        match &self.0 {
            Kind::LbServer(_, closer) => closer.close(),
            Kind::Other(tx, _) => {
                let _ = tx.send(Input::Close);
            }
        }
    }
}

/// Keeps the connection open until the returned value is dropped. Without `control` nothing that changes the layout can be sent.
pub fn connect(
    system: System,
    address: String,
    control: bool,
    events: Sender<(SystemTime, Event)>,
) -> Remote {
    if system == System::LbServer {
        let writer = control.then(Writer::default);
        let closer = Closer::default();
        let (w, c) = (writer.clone(), closer.clone());
        thread::spawn(move || lbserver::keep_connected(address, events, w, c));
        return Remote(Kind::LbServer(writer, closer));
    }
    let (tx, rx) = channel();
    let data = tx.clone();
    thread::spawn(move || {
        let speed = address.rsplit_once('@').and_then(|a| a.1.parse().ok());
        let mut line = Line {
            system,
            address,
            control,
            events,
            data,
            number: 0,
        };
        let mut protocol = protocol(system, speed);
        let mut pause = 1;
        loop {
            let since = Instant::now();
            let reason = match line.run(protocol.as_mut(), &rx) {
                Ok(()) => return,
                Err(e) => e.to_string(),
            };
            protocol.closed();
            if !line.event(Event::Disconnected(reason)) {
                return;
            }
            if since.elapsed() > Duration::from_secs(20) {
                pause = 1;
            }
            // what was meant for the lost connection is not sent any more
            let until = Instant::now() + Duration::from_secs(pause);
            while let Some(rest) = until.checked_duration_since(Instant::now()) {
                match rx.recv_timeout(rest) {
                    Ok(Input::Follow(s)) => protocol.follow(&s),
                    Ok(Input::Close) => return,
                    Ok(_) => {}
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            pause = (pause * 2).min(10);
        }
    });
    Remote(Kind::Other(tx, control))
}

struct Line {
    system: System,
    address: String,
    control: bool,
    events: Sender<(SystemTime, Event)>,
    data: Sender<Input>,
    number: u32,
}

/// The writing side and the flag that ends the reading thread.
struct Open {
    port: Port,
    ended: Arc<AtomicBool>,
}

enum Port {
    Tcp(TcpStream),
    Udp(UdpSocket, SocketAddr),
    Serial(Box<dyn SerialPort>),
}

impl Drop for Open {
    fn drop(&mut self) {
        self.ended.store(true, Ordering::SeqCst);
        if let Port::Tcp(s) = &self.port {
            let _ = s.shutdown(std::net::Shutdown::Both);
        }
    }
}

impl Port {
    fn write(&mut self, b: &[u8]) -> io::Result<()> {
        match self {
            Port::Tcp(s) => s.write_all(b),
            Port::Udp(s, to) => s.send_to(b, *to).map(|_| ()),
            Port::Serial(s) => s.write_all(b),
        }
    }
}

fn resolve(address: &str) -> io::Result<SocketAddr> {
    let mut all = address.to_socket_addrs()?;
    let error = || {
        io::Error::new(
            ErrorKind::NotFound,
            pick(
                "address not found",
                "adresa nenalezena",
                "Adresse nicht gefunden",
            ),
        )
    };
    all.next().ok_or_else(error)
}

/// Waits a moment for data, as `Read::read` with a timeout does.
type Reader = Box<dyn FnMut(&mut [u8]) -> io::Result<usize> + Send>;

impl Line {
    fn event(&self, e: Event) -> bool {
        self.events.send((SystemTime::now(), e)).is_ok()
    }

    fn open(&mut self) -> io::Result<Open> {
        self.number += 1;
        let ended = Arc::new(AtomicBool::new(false));
        let (port, read): (Port, Reader) = match self.system.info().address {
            Address::Tcp(_) => {
                let to = resolve(&self.address)?;
                let s = TcpStream::connect_timeout(&to, Duration::from_secs(4))?;
                s.set_nodelay(true)?;
                s.set_write_timeout(Some(WRITE_TIMEOUT))?;
                let mut r = s.try_clone()?;
                r.set_read_timeout(Some(READ_TIMEOUT))?;
                let read = move |b: &mut [u8]| match r.read(b) {
                    Ok(0) => Err(io::Error::new(
                        ErrorKind::UnexpectedEof,
                        pick(
                            "the command station closed the connection",
                            "centrála zavřela spojení",
                            "die Zentrale hat die Verbindung beendet",
                        ),
                    )),
                    other => other,
                };
                (Port::Tcp(s), Box::new(read))
            }
            Address::Udp(_) => {
                let to = resolve(&self.address)?;
                // the Central Station answers to a fixed port, one lower than its own
                let local = match self.system {
                    System::Marklin => to.port().saturating_sub(1),
                    _ => 0,
                };
                let any: IpAddr = match to {
                    SocketAddr::V4(_) => [0, 0, 0, 0].into(),
                    SocketAddr::V6(_) => [0u16; 8].into(),
                };
                let s = UdpSocket::bind((any, local))?;
                let r = s.try_clone()?;
                r.set_read_timeout(Some(READ_TIMEOUT))?;
                let read = move |b: &mut [u8]| {
                    let (n, from) = r.recv_from(b)?;
                    // nobody else in the network may pretend to be the command station
                    Ok(if from.ip() == to.ip() { n } else { 0 })
                };
                (Port::Udp(s, to), Box::new(read))
            }
            Address::Serial(_) => {
                let wrong = || {
                    io::Error::new(
                        ErrorKind::InvalidInput,
                        pick(
                            "invalid serial port",
                            "neplatný sériový port",
                            "ungültiger serieller Anschluss",
                        ),
                    )
                };
                let (path, speed) = self.address.rsplit_once('@').ok_or_else(wrong)?;
                let flow = match self.system {
                    System::LocoNetSerial | System::XpressNetSerial => FlowControl::Hardware,
                    _ => FlowControl::None,
                };
                let s = serialport::new(path, speed.parse().map_err(|_| wrong())?)
                    .flow_control(flow)
                    .timeout(READ_TIMEOUT)
                    .open()?;
                let mut r = s.try_clone()?;
                let mut w = s;
                w.set_timeout(WRITE_TIMEOUT)?;
                r.set_timeout(READ_TIMEOUT)?;
                (Port::Serial(w), Box::new(move |b: &mut [u8]| r.read(b)))
            }
        };
        self.read(read, ended.clone());
        Ok(Open { port, ended })
    }

    /// Reads in its own thread until the connection ends.
    fn read(
        &self,
        mut read: impl FnMut(&mut [u8]) -> io::Result<usize> + Send + 'static,
        ended: Arc<AtomicBool>,
    ) {
        let (tx, number) = (self.data.clone(), self.number);
        thread::spawn(move || {
            let mut b = [0; 4096];
            while !ended.load(Ordering::SeqCst) {
                let data = match read(&mut b) {
                    Ok(0) => continue,
                    Ok(n) => Ok(b[..n].to_vec()),
                    Err(e) => match e.kind() {
                        ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted => {
                            continue
                        }
                        _ => Err(e),
                    },
                };
                let failed = data.is_err();
                if tx.send(Input::Data(number, data)).is_err() || failed {
                    return;
                }
            }
        });
    }

    /// One connection from its opening to its loss. Ok = the program is over.
    fn run(&mut self, p: &mut dyn Protocol, inputs: &Receiver<Input>) -> io::Result<()> {
        let mut open = self.open()?;
        let opened = Instant::now();
        let mut heard: Option<Instant> = None;
        // lines that came before we were sure that it is the right command station
        let mut waiting: Vec<String> = vec![];
        let mut o = Out::default();
        p.start(opened, &mut o);
        loop {
            for b in o.wire.drain(..) {
                open.port.write(&b)?;
            }
            if std::mem::take(&mut o.heard) && heard.replace(Instant::now()).is_none() {
                let mut all = vec![Event::Connected];
                all.extend(waiting.drain(..).map(Event::Line));
                if !all.into_iter().all(|e| self.event(e)) {
                    return Ok(());
                }
            }
            for line in o.lines.drain(..) {
                if heard.is_none() {
                    waiting.push(line);
                } else if !self.event(Event::Line(line)) {
                    return Ok(());
                }
            }
            let silent = |t: Instant, limit| t.elapsed() > limit;
            let problem = match (heard, p.patience()) {
                (None, _) if silent(opened, FIRST_ANSWER) => Some(pick(
                    "the chosen kind of command station does not answer at this address",
                    "na téhle adrese neodpovídá vybraný typ centrály",
                    "der gewählte Zentralentyp antwortet unter dieser Adresse nicht",
                )),
                (Some(t), Some(limit)) if silent(t, limit) => Some(lbserver::stopped_answering()),
                _ => None,
            };
            if let Some(text) = problem {
                return Err(io::Error::new(ErrorKind::TimedOut, text));
            }
            let mut input = inputs.recv_timeout(Duration::from_millis(10)).ok();
            let now = Instant::now();
            while let Some(i) = input {
                match i {
                    Input::Data(n, data) if n == self.number => p.receive(now, &data?, &mut o),
                    Input::Command(b) if self.control && heard.is_some() => {
                        p.command(now, &b, &mut o)
                    }
                    Input::Follow(s) => p.follow(&s),
                    Input::Reconnect => {
                        let text = lbserver::stopped_answering();
                        return Err(io::Error::new(ErrorKind::TimedOut, text));
                    }
                    Input::Close => return Ok(()),
                    _ => {}
                }
                input = inputs.try_recv().ok();
            }
            p.tick(now, &mut o);
        }
    }
}

/// Serial ports of this computer, those of USB first.
pub fn serial_ports() -> Vec<String> {
    let mut ports: Vec<String> = serialport::available_ports()
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.port_name)
        // every port on macOS has two names, `tty` waits for a modem
        .filter(|p| !p.starts_with("/dev/tty.") && !p.contains("Bluetooth"))
        .collect();
    ports.sort_by_key(|p| (!p.to_lowercase().contains("usb"), p.clone()));
    ports
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;
    use std::sync::Mutex;

    use super::*;
    use crate::controller::Controller;
    use crate::plan::Plan;
    use crate::simulator::World;
    use crate::state::State;
    use crate::stations::emulators::{emulator, Emulator};

    /// A command station behind a real socket or port.
    struct Station {
        address: String,
        world: Arc<Mutex<World>>,
        /// Closes TCP connections, or keeps silent on UDP.
        broken: Arc<AtomicBool>,
    }

    /// Splits a stream into messages, as the real command stations do.
    fn message_end(system: System, b: &[u8]) -> Option<usize> {
        match system {
            System::DccExTcp | System::DccExSerial | System::Ecos => {
                b.iter().position(|c| *c == b'\n').map(|i| i + 1)
            }
            System::XpressNetTcp => {
                let end = usize::from(b.get(2)? & 0x0F) + 4;
                (b.len() >= end).then_some(end)
            }
            _ => (!b.is_empty()).then_some(b.len()),
        }
    }

    fn serve(
        system: System,
        mut read: impl FnMut(&mut [u8]) -> io::Result<usize>,
        mut write: impl FnMut(&[u8]) -> io::Result<()>,
        world: &Mutex<World>,
        broken: &AtomicBool,
    ) -> io::Result<()> {
        let mut e: Box<dyn Emulator> = emulator(system.like_tcp(), false);
        let (mut rest, mut last) = (vec![], Instant::now());
        let mut b = [0; 2048];
        loop {
            match read(&mut b) {
                Ok(0) => return Ok(()),
                Ok(n) => rest.extend(&b[..n]),
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(e) => return Err(e),
            }
            let udp = matches!(system.info().address, Address::Udp(_));
            let silent = broken.load(Ordering::SeqCst);
            if silent && !udp {
                return Ok(());
            }
            let mut w = world.lock().unwrap();
            let mut answers = vec![];
            while let Some(end) = message_end(system, &rest) {
                let message: Vec<u8> = rest.drain(..end).collect();
                answers.extend(e.hear(&mut w, &message));
            }
            let passed = last.elapsed().as_secs_f64();
            last = Instant::now();
            for m in w.step(passed) {
                if let (Ok(m), true) = (crate::loconet::decode(&m), !silent) {
                    answers.extend(e.event(&mut w, &m));
                }
            }
            drop(w);
            for a in answers.iter().filter(|_| !silent) {
                write(a)?;
            }
        }
    }

    impl System {
        fn like_tcp(self) -> System {
            match self {
                System::DccExSerial => System::DccExTcp,
                s => s,
            }
        }
    }

    /// The Central Station answers to the port below its own. The ports that the system
    /// chooses may be next to each other, so another station could be there; it never
    /// chooses ports under 30000.
    fn with_free_port_below() -> UdpSocket {
        let first = 20000 + (std::process::id() % 4000) as u16 * 2;
        let pair = |port| {
            UdpSocket::bind(("127.0.0.1", port)).ok()?;
            UdpSocket::bind(("127.0.0.1", port + 1)).ok()
        };
        (first..30000).step_by(2).find_map(pair).unwrap()
    }

    fn station(system: System) -> Station {
        let world = Arc::new(Mutex::new(World::new(&crate::plan::Plan::test())));
        let broken = Arc::new(AtomicBool::new(false));
        let (w, b) = (world.clone(), broken.clone());
        let pause = Some(Duration::from_millis(10));
        let address = match system.info().address {
            Address::Tcp(_) => {
                let l = TcpListener::bind("127.0.0.1:0").unwrap();
                let address = l.local_addr().unwrap().to_string();
                thread::spawn(move || {
                    for mut s in l.incoming().flatten() {
                        s.set_read_timeout(pause).unwrap();
                        let mut out = s.try_clone().unwrap();
                        let write = |a: &[u8]| out.write_all(a);
                        let _ = serve(system, |b| s.read(b), write, &w, &b);
                    }
                });
                address
            }
            Address::Udp(_) => {
                let s = match system {
                    System::Marklin => with_free_port_below(),
                    _ => UdpSocket::bind("127.0.0.1:0").unwrap(),
                };
                s.set_read_timeout(pause).unwrap();
                let address = s.local_addr().unwrap().to_string();
                thread::spawn(move || {
                    let peer = Mutex::new(None);
                    let read = |b: &mut [u8]| {
                        let (n, from) = s.recv_from(b)?;
                        *peer.lock().unwrap() = Some(from);
                        Ok(n)
                    };
                    let write = |a: &[u8]| match *peer.lock().unwrap() {
                        Some(to) => s.send_to(a, to).map(|_| ()),
                        None => Ok(()),
                    };
                    let _ = serve(system, read, write, &w, &b);
                });
                address
            }
            #[cfg(unix)]
            Address::Serial(_) => {
                let (mut master, slave) = serialport::TTYPort::pair().unwrap();
                // speed 0 = do not set it, a pretended port has none
                let address = format!("{}@0", slave.name().unwrap());
                master.set_timeout(Duration::from_millis(10)).unwrap();
                let mut out = master.try_clone_native().unwrap();
                thread::spawn(move || {
                    let _other_end = slave;
                    let write = |a: &[u8]| out.write_all(a);
                    let _ = serve(system, |b| master.read(b), write, &w, &b);
                });
                address
            }
            #[cfg(not(unix))]
            Address::Serial(_) => unreachable!(),
        };
        Station {
            address,
            world,
            broken,
        }
    }

    /// The program with an open panel.
    struct Session {
        controller: Controller,
        remote: Remote,
        events: Receiver<(SystemTime, Event)>,
    }

    impl Session {
        fn new(system: System, address: &str) -> Session {
            let (tx, events) = channel();
            let remote = connect(system, address.into(), true, tx);
            let plan = Plan::test();
            remote.follow(plan.settings());
            let now = Instant::now();
            let mut controller = Controller::new(address.into(), false, now);
            controller.set_system(system);
            controller.set_plan(plan);
            Session {
                controller,
                remote,
                events,
            }
        }

        fn wait(&mut self, what: &str, seconds: u64, f: impl Fn(&serde_json::Value) -> bool) {
            let since = Instant::now();
            loop {
                while let Ok((t, e)) = self.events.recv_timeout(Duration::from_millis(5)) {
                    self.controller.handle_event(t, Instant::now(), &e);
                }
                let now = Instant::now();
                self.controller.command(now, "alive").unwrap();
                self.controller.tick(now);
                while let Some(b) = self.controller.next_to_send(now) {
                    self.remote.send(&b).unwrap();
                }
                let state = self.controller.json(SystemTime::now());
                if f(&serde_json::from_str(&state).unwrap()) {
                    return;
                }
                let late = since.elapsed().as_secs() >= seconds;
                assert!(!late, "{what}: {state}");
            }
        }

        fn command(&mut self, p: &str) {
            self.controller.command(Instant::now(), p).unwrap();
        }
    }

    /// Everything over a real connection, including its loss.
    fn over_the_wire(system: System) {
        let station = station(system);
        let mut s = Session::new(system, &station.address);
        s.wait("connection", 5, |v| {
            v["connected"] == true && v["sensors"]["5"][0] == true
        });
        s.command("power 1");
        s.wait("power", 3, |v| v["power"] == true);
        s.command("acquire 11");
        s.wait("locomotive", 3, |v| v["throttles"][0]["owned"] == true);
        s.command("speed 11 40");
        s.command("switch 200 0 1");
        s.wait("switch", 3, |v| v["switches"]["200"] == false);
        let world = station.world.lock().unwrap();
        assert_eq!(world.slots.values().next().unwrap().speed, 41);
        drop(world);

        station.broken.store(true, Ordering::SeqCst);
        s.wait("loss", 15, |v| {
            v["connected"] == false && !v["error"].is_null()
        });
        station.broken.store(false, Ordering::SeqCst);
        // the locomotive is stopped after the connection is restored
        s.wait("new connection", 25, |v| v["connected"] == true);
        s.wait("stopping", 5, |v| v["throttles"][0]["speed"] == 0);
        s.wait("time for the message", 3, |_| {
            station
                .world
                .lock()
                .unwrap()
                .slots
                .values()
                .all(|s| s.speed < 2)
        });
    }

    #[test]
    fn real_connections() {
        let systems = [
            System::Z21,
            System::XpressNetTcp,
            System::DccExTcp,
            System::Ecos,
            System::Marklin,
        ];
        let runs = systems.map(|s| thread::spawn(move || over_the_wire(s)));
        for (run, system) in runs.into_iter().zip(systems) {
            assert!(run.join().is_ok(), "{system:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn serial_port() {
        let station = station(System::DccExSerial);
        let mut s = Session::new(System::DccExSerial, &station.address);
        s.wait("connection", 8, |v| v["sensors"]["5"][0] == true);
        s.command("switch 200 0 1");
        s.wait("switch", 3, |v| v["switches"]["200"] == false);
        assert!(!station.world.lock().unwrap().switches[&200]);
    }

    /// A quiet command station gives no reason to notice that nobody listens any more.
    #[test]
    fn connection_ends_with_its_owner() {
        for (system, control) in [
            (System::LbServer, false),
            (System::LbServer, true),
            (System::DccExTcp, false),
        ] {
            let l = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = l.local_addr().unwrap().to_string();
            let (tx, _events) = channel();
            let remote = connect(system, address, control, tx);
            let mut s = l.accept().unwrap().0;
            s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            thread::sleep(Duration::from_millis(100));
            drop(remote);
            s.read_to_end(&mut vec![]).unwrap();
            // and nobody comes back
            l.set_nonblocking(true).unwrap();
            thread::sleep(Duration::from_millis(1300));
            assert!(l.accept().is_err(), "{system:?}");
        }
    }

    #[test]
    fn only_listening() {
        let station = station(System::Z21);
        let (tx, events) = channel();
        let remote = connect(System::Z21, station.address.clone(), false, tx);
        remote.follow(Plan::test().settings());
        let mut state = State::default();
        state.bridged = true;
        let occupied = |s: &State| s.sensors.get(&5).and_then(|s| s.occupied);
        while (occupied(&state), state.power) != (Some(true), Some(true)) {
            let (t, e) = events.recv_timeout(Duration::from_secs(5)).unwrap();
            state.handle_event(t, &e);
        }
        let e = remote.send(&crate::encode::power(false)).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::PermissionDenied);
    }

    #[test]
    fn something_else_answers() {
        // a web server, for example
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = l.local_addr().unwrap().to_string();
        thread::spawn(move || {
            let mut all = vec![];
            for mut s in l.incoming().flatten() {
                let _ = s.write_all(b"HTTP/1.1 400 Bad Request\r\n\r\n");
                all.push(s);
            }
        });
        let (tx, events) = channel();
        let _remote = connect(System::DccExTcp, address, true, tx);
        let (_, e) = events.recv_timeout(Duration::from_secs(12)).unwrap();
        assert!(
            matches!(&e, Event::Disconnected(r) if r.contains("the chosen kind")),
            "{e:?}"
        );
    }
}
