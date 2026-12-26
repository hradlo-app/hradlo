//! Which devices in the network may open the panel. A new one enters a code shown on the
//! computer with Hradlo and gets a key, which its browser then sends with every request.
//! The key is remembered for the next runs, the code is a new one every time. A QR code
//! has both the address and the code, so the device only takes a picture of it.

use std::fmt::Write;
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use qrcodegen::{QrCode, QrCodeEcc};
use serde_json::{json, Value};

use crate::{settings, tr};

/// Name of the cookie with the key.
pub const COOKIE: &str = "hradlo-device";
const KEY: &str = "devices";
/// After so many wrong codes nobody can try another one for a while.
const ATTEMPTS: u32 = 5;
const PAUSE: Duration = Duration::from_secs(60);

pub struct Access {
    /// Settings where the key is remembered.
    file: Option<PathBuf>,
    inner: Mutex<Inner>,
}

struct Inner {
    code: String,
    /// None = no device has entered the code yet.
    key: Option<String>,
    wrong: u32,
    /// No code is accepted before this time.
    pause: Option<Instant>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    Wrong,
    /// Too many wrong codes, try again after this number of seconds.
    Wait(u64),
}

static SHARED: OnceLock<Arc<Access>> = OnceLock::new();

/// Uses the devices remembered in the settings.
pub fn start(file: Option<PathBuf>) {
    let _ = SHARED.set(Arc::new(Access::new(file)));
}

/// The one of the whole program: the start screen and the panel show the same code.
pub fn shared() -> Arc<Access> {
    SHARED.get_or_init(|| Arc::new(Access::new(None))).clone()
}

fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).expect("the system gives no random numbers");
    bytes
}

fn new_code() -> String {
    format!("{:06}", u64::from_le_bytes(random()) % 1_000_000)
}

fn new_key() -> String {
    random::<32>().iter().map(|b| format!("{b:02x}")).collect()
}

/// Takes the same time wherever the texts differ.
fn same(a: &str, b: &str) -> bool {
    let differences = a.bytes().zip(b.bytes()).fold(0, |d, (a, b)| d | (a ^ b));
    a.len() == b.len() && differences == 0
}

/// What another device needs to open the panel at `address`: the code and the QR code as
/// a path of squares 1 × 1. Without the IP address of this computer there is no picture.
pub fn invitation(address: &str, code: &str) -> Value {
    let host = address
        .trim_start_matches("http://")
        .split([':', '/'])
        .next();
    let known = host.is_some_and(|h| h.parse::<IpAddr>().is_ok());
    // what follows # stays in the device, see pair.html
    let text = format!("{address}#code={code}");
    let picture = known.then(|| QrCode::encode_text(&text, QrCodeEcc::Medium).ok());
    let picture = picture.flatten().map(|qr| {
        let squares = (0..qr.size()).flat_map(|y| (0..qr.size()).map(move |x| (x, y)));
        let mut path = String::new();
        for (x, y) in squares.filter(|&(x, y)| qr.get_module(x, y)) {
            let _ = write!(path, "M{x} {y}h1v1h-1z");
        }
        json!({"size": qr.size(), "path": path})
    });
    json!({"address": address, "code": code, "qr": picture})
}

impl Access {
    pub fn new(file: Option<PathBuf>) -> Self {
        let key = file.as_deref().and_then(|f| settings::get(f, KEY));
        let inner = Inner {
            code: new_code(),
            key: key.filter(|k| k.len() == 64),
            wrong: 0,
            pause: None,
        };
        Access {
            file,
            inner: Mutex::new(inner),
        }
    }

    pub fn code(&self) -> String {
        self.inner.lock().unwrap().code.clone()
    }

    /// Whether a device with this key has entered the code before.
    pub fn knows(&self, key: &str) -> bool {
        let inner = self.inner.lock().unwrap();
        inner.key.as_deref().is_some_and(|k| same(k, key))
    }

    /// The key for a device that has sent the right code.
    pub fn pair(&self, now: Instant, code: &str) -> Result<String, Refusal> {
        let mut inner = self.inner.lock().unwrap();
        if let Some(rest) = inner.pause.and_then(|p| p.checked_duration_since(now)) {
            if !rest.is_zero() {
                return Err(Refusal::Wait(rest.as_secs() + 1));
            }
        }
        let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
        if !same(&inner.code, &code) {
            inner.wrong += 1;
            if inner.wrong < ATTEMPTS {
                return Err(Refusal::Wrong);
            }
            inner.wrong = 0;
            inner.pause = Some(now + PAUSE);
            return Err(Refusal::Wait(PAUSE.as_secs()));
        }
        inner.wrong = 0;
        if let Some(key) = &inner.key {
            return Ok(key.clone());
        }
        let key = new_key();
        inner.key = Some(key.clone());
        self.save(&key);
        Ok(key)
    }

    /// Every device has to enter the code again, and it is a new one.
    pub fn forget(&self) {
        let mut inner = self.inner.lock().unwrap();
        inner.key = None;
        inner.code = new_code();
        self.save("");
    }

    fn save(&self, key: &str) {
        let file = self.file.as_deref();
        if let Some(Err(e)) = file.map(|f| settings::set(f, KEY, key)) {
            eprintln!(
                "{}",
                tr!(
                    "The devices could not be remembered: {e}",
                    "Zařízení se nepodařilo zapamatovat: {e}",
                    "Die Geräte konnten nicht gespeichert werden: {e}"
                )
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrong(a: &Access) -> String {
        format!("{:06}", (a.code().parse::<u32>().unwrap() + 1) % 1_000_000)
    }

    #[test]
    fn device_enters_the_code_once() {
        let folder = std::env::temp_dir().join(format!("hradlo-access-{}", std::process::id()));
        let file = folder.join("settings.json");
        let a = Access::new(Some(file.clone()));
        let now = Instant::now();
        assert!(!a.knows("") && !a.knows(&new_key()));
        let code = a.code();
        assert!(code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()));
        let key = a.pair(now, &format!("{} {}", &code[..3], &code[3..]));
        let key = key.unwrap();
        assert!(a.knows(&key) && !a.knows(&key[1..]) && !a.knows(""));
        // another device does not end the first one
        assert_eq!(a.pair(now, &code), Ok(key.clone()));

        // the next run
        let next = Access::new(Some(file.clone()));
        assert!(next.knows(&key));
        next.forget();
        assert!(!next.knows(&key) && !next.knows(""));
        assert!(!Access::new(Some(file)).knows(&key));
        assert_ne!(next.pair(now, &next.code()), Ok(key));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn invitation_has_a_picture() {
        let i = invitation("http://192.168.1.5:8050/", "012345");
        assert_eq!(
            (&i["code"], &i["qr"]["size"]),
            (&json!("012345"), &json!(29))
        );
        // the corner of a QR code is a square of 7 × 7
        let path = i["qr"]["path"].as_str().unwrap();
        assert!((0..7).all(|x| path.contains(&format!("M{x} 0h1v1h-1z"))));
        assert!(!path.contains("M7 0h"));
        let unknown = invitation("http://IP-address-of-the-computer:8050/", "012345");
        assert!(unknown["qr"].is_null() && unknown["code"] == "012345");
    }

    #[test]
    fn code_can_not_be_guessed() {
        let a = Access::new(None);
        let now = Instant::now();
        for _ in 1..ATTEMPTS {
            assert_eq!(a.pair(now, &wrong(&a)), Err(Refusal::Wrong));
        }
        assert_eq!(a.pair(now, ""), Err(Refusal::Wait(60)));
        // not even the right one
        let soon = now + PAUSE - Duration::from_secs(1);
        assert_eq!(a.pair(soon, &a.code()), Err(Refusal::Wait(2)));
        assert!(a.pair(now + PAUSE, &a.code()).is_ok());
    }
}
