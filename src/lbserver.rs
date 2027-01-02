//! Connection to the command station over LbServer: text lines `RECEIVE B2 0F 70 32`.
//!
//! Without a `Writer` nothing is ever written and the program only listens.

use crate::lang::pick;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Connected,
    Disconnected(String),
    Line(String),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    Message(Vec<u8>),
    Version(String),
    /// From the drivers of other systems: something for the user to read.
    Notice(String),
    /// From the drivers as well: the list of locomotives, see `stations::Report::Locomotives`.
    Locomotives(String),
    /// From the drivers as well: what really goes through the wire.
    Wire(String),
    Other,
    Invalid,
}

const MAX_LINE: usize = 1024;
/// How soon a quiet connection notices that it is not needed any more.
const READ_TIMEOUT: Duration = Duration::from_millis(200);

pub fn parse_line(line: &str) -> Line {
    let mut words = line.split_whitespace();
    match words.next().map(str::to_ascii_uppercase).as_deref() {
        Some("RECEIVE") => {
            let bytes: Result<Vec<u8>, _> = words.map(|s| u8::from_str_radix(s, 16)).collect();
            match bytes {
                Ok(b) if !b.is_empty() => Line::Message(b),
                _ => Line::Invalid,
            }
        }
        Some("VERSION") => Line::Version(words.collect::<Vec<_>>().join(" ")),
        Some("NOTICE") => Line::Notice(words.collect::<Vec<_>>().join(" ")),
        Some("LOCOMOTIVES") => Line::Locomotives(words.collect::<Vec<_>>().join(" ")),
        Some("WIRE") => Line::Wire(words.collect::<Vec<_>>().join(" ")),
        _ => Line::Other,
    }
}

/// Assembles lines from arbitrarily fragmented network data.
#[derive(Default)]
pub struct LineAssembler {
    rest: Vec<u8>,
}

impl LineAssembler {
    pub fn push(&mut self, data: &[u8]) -> Vec<String> {
        let mut lines = Vec::new();
        for &b in data {
            if b == b'\n' || b == b'\r' {
                if !self.rest.is_empty() {
                    lines.push(String::from_utf8_lossy(&self.rest).into_owned());
                    self.rest.clear();
                }
            } else if self.rest.len() < MAX_LINE {
                self.rest.push(b);
            }
        }
        lines
    }
}

fn connect(address: &str) -> io::Result<TcpStream> {
    let mut error = io::Error::new(
        ErrorKind::NotFound,
        pick(
            "address not found",
            "adresa nenalezena",
            "Adresse nicht gefunden",
        ),
    );
    for a in address.to_socket_addrs()? {
        match TcpStream::connect_timeout(&a, Duration::from_secs(4)) {
            Ok(s) => return Ok(s),
            Err(e) => error = e,
        }
    }
    Err(error)
}

/// Why a connection has ended that was never closed from the other side.
pub fn stopped_answering() -> &'static str {
    pick(
        "the command station stopped answering",
        "centrála přestala odpovídat",
        "die Zentrale antwortet nicht mehr",
    )
}

/// The writing side of the connection that is currently open.
#[derive(Clone, Default)]
pub struct Writer(Arc<Mutex<Option<TcpStream>>>);

impl Writer {
    fn set(&self, s: Option<TcpStream>) {
        *self.0.lock().unwrap() = s;
    }

    pub fn send(&self, message: &[u8]) -> io::Result<()> {
        let mut line = String::from("SEND");
        for b in message {
            line.push_str(&format!(" {b:02X}"));
        }
        line.push_str("\r\n");
        let mut connection = self.0.lock().unwrap();
        let Some(s) = connection.as_mut() else {
            return Err(io::Error::new(
                ErrorKind::NotConnected,
                pick("no connection", "bez spojení", "keine Verbindung"),
            ));
        };
        let result = s.write_all(line.as_bytes());
        if result.is_err() {
            // A part of the line may have gone out and the next one would only follow it.
            // The reading side opens a new connection, after which the trains are stopped.
            let _ = s.shutdown(std::net::Shutdown::Both);
            *connection = None;
        }
        result
    }
}

/// Ends the connection, for good when it is not needed any more. It can not write.
#[derive(Clone, Default)]
pub struct Closer(Arc<Mutex<Closing>>);

#[derive(Default)]
struct Closing {
    for_good: bool,
    connection: Option<TcpStream>,
    /// Nothing comes through the connection, so it has been closed from this side.
    silent: bool,
}

impl Closer {
    /// False = it is already closed.
    fn opened(&self, s: &TcpStream) -> bool {
        let mut state = self.0.lock().unwrap();
        state.connection = s.try_clone().ok();
        state.silent = false;
        !state.for_good
    }

    fn closed(&self) -> bool {
        self.0.lock().unwrap().for_good
    }

    fn silent(&self) -> bool {
        self.0.lock().unwrap().silent
    }

    pub fn close(&self) {
        self.0.lock().unwrap().for_good = true;
        self.shut();
    }

    /// The command station has stopped answering; a new connection is opened.
    pub fn reconnect(&self) {
        self.0.lock().unwrap().silent = true;
        self.shut();
    }

    fn shut(&self) {
        if let Some(s) = self.0.lock().unwrap().connection.take() {
            let _ = s.shutdown(std::net::Shutdown::Both);
        }
    }
}

/// Listens until it is closed; reconnects after a loss.
pub fn keep_connected(
    address: String,
    events: Sender<(SystemTime, Event)>,
    writer: Option<Writer>,
    closer: Closer,
) {
    let mut pause = 1;
    while !closer.closed() {
        let reason = match connect(&address) {
            Err(e) => e.to_string(),
            Ok(connection) if !closer.opened(&connection) => return,
            Ok(mut connection) => {
                let since = Instant::now();
                let _ = connection.set_read_timeout(Some(READ_TIMEOUT));
                if let Some(z) = &writer {
                    let _ = connection.set_nodelay(true);
                    let _ = connection.set_write_timeout(Some(Duration::from_secs(1)));
                    z.set(connection.try_clone().ok());
                }
                if events.send((SystemTime::now(), Event::Connected)).is_err() {
                    return;
                }
                let reason = loop {
                    match read_all(&mut connection, &events, &closer) {
                        Ok(true) => {}
                        Ok(false) => return,
                        Err(_) if closer.silent() => break stopped_answering().into(),
                        Err(e) => break e.to_string(),
                    }
                };
                if let Some(z) = &writer {
                    z.set(None);
                }
                if since.elapsed() > Duration::from_secs(10) {
                    pause = 1;
                }
                reason
            }
        };
        if events
            .send((SystemTime::now(), Event::Disconnected(reason)))
            .is_err()
        {
            return;
        }
        thread::sleep(Duration::from_secs(pause));
        pause = (pause * 2).min(10);
    }
}

/// Reads until the connection ends. Ok(false) = nobody receives the events any more.
fn read_all(
    connection: &mut TcpStream,
    events: &Sender<(SystemTime, Event)>,
    closer: &Closer,
) -> io::Result<bool> {
    let mut assembler = LineAssembler::default();
    let mut buf = [0; 4096];
    loop {
        match connection.read(&mut buf) {
            Ok(0) => {
                return Err(io::Error::new(
                    ErrorKind::UnexpectedEof,
                    pick(
                        "the command station closed the connection",
                        "centrála zavřela spojení",
                        "die Zentrale hat die Verbindung beendet",
                    ),
                ))
            }
            Ok(n) => {
                let now = SystemTime::now();
                for r in assembler.push(&buf[..n]) {
                    if events.send((now, Event::Line(r))).is_err() {
                        return Ok(false);
                    }
                }
            }
            Err(e) => match e.kind() {
                ErrorKind::Interrupted => {}
                ErrorKind::WouldBlock | ErrorKind::TimedOut if closer.closed() => return Ok(false),
                ErrorKind::WouldBlock | ErrorKind::TimedOut => {}
                _ => return Err(e),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines() {
        assert_eq!(
            parse_line("RECEIVE B2 0F 70 32"),
            Line::Message(vec![0xB2, 0x0F, 0x70, 0x32])
        );
        assert_eq!(parse_line("receive 83 7c"), Line::Message(vec![0x83, 0x7C]));
        assert_eq!(parse_line("RECEIVE XY"), Line::Invalid);
        assert_eq!(parse_line("RECEIVE 100"), Line::Invalid);
        assert_eq!(parse_line("RECEIVE"), Line::Invalid);
        assert_eq!(
            parse_line("VERSION LbServer 1.0"),
            Line::Version("LbServer 1.0".into())
        );
        assert_eq!(parse_line("SENT OK"), Line::Other);
        assert_eq!(parse_line(""), Line::Other);
    }

    #[test]
    fn fragmented_data() {
        let mut s = LineAssembler::default();
        assert!(s.push(b"RECEI").is_empty());
        assert_eq!(s.push(b"VE 83 7C\r\nRECEIVE 8"), ["RECEIVE 83 7C"]);
        assert_eq!(s.push(b"2 7D\n"), ["RECEIVE 82 7D"]);
    }

    /// After a message that did not go out whole nothing may follow it.
    #[test]
    fn failed_message_ends_the_connection() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let s = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        // it accepts the connection and reads nothing
        let (_other, _) = l.accept().unwrap();
        s.set_write_timeout(Some(Duration::from_millis(50)))
            .unwrap();
        let mut reader = s.try_clone().unwrap();
        reader
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let writer = Writer::default();
        writer.set(Some(s));
        let message = [0; 50_000];
        let failed = (0..1000).find_map(|_| writer.send(&message).err());
        assert_ne!(failed.unwrap().kind(), ErrorKind::NotConnected);
        let next = writer.send(&message).unwrap_err();
        assert_eq!(next.kind(), ErrorKind::NotConnected);
        // the reading side finds out at once
        assert!(matches!(reader.read(&mut [0; 16]), Ok(0)));
    }

    #[test]
    fn endless_line_does_not_eat_memory() {
        let mut s = LineAssembler::default();
        s.push(&[b'A'; 100_000]);
        assert_eq!(s.rest.len(), MAX_LINE);
    }
}
