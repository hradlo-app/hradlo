//! Which open page drives a train by hand. `Controller::tick` stops everything when no page
//! responds; here a train stops when only its own page is gone, such as on a device that fell
//! asleep while the panel stays open on the computer.

use crate::tr;
use std::collections::BTreeMap;
use std::time::Instant;

use super::{Controller, PANEL_TIMEOUT};

/// The page that gave a train its speed, and when it was last heard.
pub(super) struct Driver {
    page: String,
    heard: Instant,
}

/// By the address of the leading locomotive.
pub(super) type Drivers = BTreeMap<u16, Driver>;

impl Controller {
    /// A command from an open page. One that does not say its name is not watched by itself.
    pub fn command_from(
        &mut self,
        now: Instant,
        page: Option<&str>,
        text: &str,
    ) -> Result<(), String> {
        let own = |d: &&mut Driver| Some(d.page.as_str()) == page;
        for d in self.drivers.values_mut().filter(own) {
            d.heard = now;
        }
        self.command(now, text)?;
        let mut words = text.split_whitespace();
        if let (Some("speed" | "direction"), Some(a)) = (words.next(), words.next()) {
            let Ok(address) = a.parse() else {
                return Ok(());
            };
            // whoever gave the last command drives the train
            self.drivers.remove(&address);
            if let (Some(page), true) = (page, self.moves_by_hand(address)) {
                let page = page.to_string();
                self.drivers.insert(address, Driver { page, heard: now });
            }
        }
        Ok(())
    }

    fn moves_by_hand(&self, address: u16) -> bool {
        let moves = self.throttles.get(&address).is_some_and(|l| l.speed > 0);
        moves && !self.automated(address)
    }

    /// Stops the trains whose page does not respond any more.
    pub(super) fn watch_drivers(&mut self, now: Instant) {
        let mut drivers = std::mem::take(&mut self.drivers);
        drivers.retain(|a, d| {
            if !self.moves_by_hand(*a) {
                return false;
            }
            if now.saturating_duration_since(d.heard) <= PANEL_TIMEOUT {
                return true;
            }
            self.speed(now, *a, 0);
            self.notify(tr!(
                "{}: the panel that drove it does not respond, the train was stopped",
                "{}: panel, který vlak řídil, se neozývá, vlak zastaven",
                "{}: Das Stellpult, das den Zug steuerte, antwortet nicht, der Zug wurde angehalten",
                self.train_name(*a)
            ));
            false
        });
        self.drivers = drivers;
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Bench;

    /// The panel on the computer stays open all the time (`Bench::run`).
    fn driven(page: &str) -> Bench {
        let mut z = Bench::new();
        z.command("acquire 11").unwrap();
        let t = z.t;
        z.r.command_from(t, Some(page), "speed 11 50").unwrap();
        z
    }

    fn alive(z: &mut Bench, page: &str, seconds: usize) {
        for _ in 0..seconds {
            let t = z.t;
            z.r.command_from(t, Some(page), "alive").unwrap();
            z.run(1.0);
        }
    }

    #[test]
    fn train_stops_without_its_own_page() {
        let mut z = driven("a");
        z.command("acquire 18").unwrap();
        let t = z.t;
        z.r.command_from(t, Some("b"), "speed 18 40").unwrap();
        alive(&mut z, "b", 5);
        assert_eq!(z.speed(11), 51);
        alive(&mut z, "b", 3);
        assert_eq!(z.speed(11), 0);
        // the other one goes on
        assert_eq!(z.speed(18), 41);
    }

    #[test]
    fn train_goes_while_its_page_responds() {
        let mut z = driven("a");
        alive(&mut z, "a", 20);
        assert_eq!(z.speed(11), 51);
    }

    #[test]
    fn last_command_decides_who_drives() {
        let mut z = driven("a");
        z.run(3.0);
        let t = z.t;
        z.r.command_from(t, Some("b"), "direction 11 0").unwrap();
        alive(&mut z, "b", 10);
        assert_eq!(z.speed(11), 51);
        z.run(8.0);
        assert_eq!(z.speed(11), 0);
        // started again by a page without a name, only the common check holds
        z.command("speed 11 30").unwrap();
        z.run(10.0);
        assert_eq!(z.speed(11), 31);
    }
}
