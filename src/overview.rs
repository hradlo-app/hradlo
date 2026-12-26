//! Text overview for the terminal.

use crate::lang::pick;
use crate::tr;
use std::collections::BTreeSet;
use std::fmt::Write;
use std::time::SystemTime;

use crate::state::State;

fn seconds_since(since: SystemTime, now: SystemTime) -> u64 {
    now.duration_since(since).map_or(0, |d| d.as_secs())
}

/// State of the layout as lines of text. `colors` = use ANSI colors.
pub fn render(s: &State, address: &str, now: SystemTime, colors: bool) -> String {
    let b = |code: &str, text: String| {
        if colors {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text
        }
    };
    let mut o = String::new();
    let connection = if s.connected {
        b("32", tr!("connected", "připojeno", "verbunden"))
    } else {
        b(
            "31",
            tr!(
                "no connection ({})",
                "bez spojení ({})",
                "keine Verbindung ({})",
                s.last_error.as_deref().unwrap_or(pick(
                    "connecting",
                    "připojuji",
                    "Verbindung wird aufgebaut"
                ))
            ),
        )
    };
    let power = match s.power {
        Some(true) => b("32", tr!("on", "zapnuto", "ein")),
        Some(false) => b("31", tr!("off", "vypnuto", "aus")),
        None => tr!("not known yet", "zatím neznámé", "noch nicht bekannt"),
    };
    let silence = s
        .last_message
        .map_or(tr!("none yet", "zatím žádná", "noch keine"), |t| {
            tr!("{} s ago", "před {} s", "vor {} s", seconds_since(t, now))
        });
    let _ = writeln!(
        o,
        "{}",
        tr!(
            "Command station {address}: {connection}   Track power: {power}",
            "Centrála {address}: {connection}   Napájení: {power}",
            "Zentrale {address}: {connection}   Gleisspannung: {power}"
        )
    );
    let _ = writeln!(
        o,
        "{}",
        tr!(
            "Messages: {}   bad: {}   lost connections: {}   last: {silence}\n",
            "Zpráv: {}   vadných: {}   výpadků spojení: {}   poslední: {silence}\n",
            "Meldungen: {}   fehlerhaft: {}   Verbindungsausfälle: {}   letzte: {silence}\n",
            s.received,
            s.invalid,
            s.disconnects
        )
    );

    // two columns
    let all: BTreeSet<u16> = s.names.keys().chain(s.sensors.keys()).copied().collect();
    let all: Vec<u16> = all.into_iter().collect();
    let rows = all.len().div_ceil(2);
    let name = |sensor: &u16| s.names.get(sensor).map_or("", |n| n);
    for i in 0..rows {
        for &block in all[i..].iter().step_by(rows).take(2) {
            let (mark, state) = match s.sensors.get(&block).and_then(|x| x.occupied) {
                Some(true) => (b("31", "●".into()), pick("occupied", "obsazeno", "besetzt")),
                Some(false) => (b("32", "○".into()), pick("free", "volno", "frei")),
                None => ("·".into(), "?"),
            };
            let flickers = s.sensors.get(&block).is_some_and(|x| x.flickers(now));
            let note = if flickers {
                b(
                    "1;33",
                    format!("{:<9}", pick("flickers", "kmitá", "flackert")),
                )
            } else {
                " ".repeat(9)
            };
            let _ = write!(o, "{mark} {block:>2} {:<33}{state:<9}{note}", name(&block));
        }
        o.push('\n');
    }

    let suspicious: Vec<_> = s
        .sensors
        .iter()
        .filter(|(_, x)| x.dropouts > 0 || x.flickered())
        .collect();
    if !suspicious.is_empty() {
        o.push_str(pick(
            "\nSuspicious sensors:\n",
            "\nPodezřelé snímače:\n",
            "\nVerdächtige Melder:\n",
        ));
        for (a, x) in suspicious {
            let _ = writeln!(
                o,
                "{}",
                tr!(
                    "  LS{a:<4} dropouts {:<5} changes {:<6} most in a minute {:<4} {}",
                    "  LS{a:<4} výpadků {:<5} změn {:<6} nejvíc za minutu {:<4} {}",
                    "  LS{a:<4} Aussetzer {:<5} Änderungen {:<6} höchstens pro Minute {:<4} {}",
                    x.dropouts,
                    x.changes,
                    x.max_per_minute,
                    name(a)
                )
            );
        }
    }

    if !s.slots.is_empty() {
        o.push_str(pick("\nLocomotives:\n", "\nLokomotivy:\n", "\nLoks:\n"));
        for (slot, l) in &s.slots {
            let who = l.address.map_or(format!("slot {slot}"), |a| {
                tr!("address {a}", "adresa {a}", "Adresse {a}")
            });
            let moving = match l.speed {
                0 | 1 => tr!("stands", "stojí", "steht"),
                r => tr!(
                    "speed {r} {}",
                    "speed {r} {}",
                    "Geschwindigkeit {r} {}",
                    if l.forward {
                        pick("forward", "vpřed", "vorwärts")
                    } else {
                        pick("backward", "vzad", "rückwärts")
                    }
                ),
            };
            let _ = writeln!(o, "  {who:<12} {moving}");
        }
    }
    o
}
