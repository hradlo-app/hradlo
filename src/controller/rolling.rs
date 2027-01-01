//! Trains that roll on after they have stopped at the end of their route. The section behind
//! the signal may not report them, for example because a leg of its switch is fed from
//! elsewhere, and the next section is the first one that does. Then the train stands over the
//! switches between them although their section looks free, and they must not be moved.

use std::time::{Duration, Instant};

use crate::tr;

use super::Controller;

/// How long after stopping a train may still get further. Longer than in the automatic
/// operation: a sensor may report the train only at the end of its way.
const LONGEST: Duration = Duration::from_secs(15);
/// A shorter report is only a flicker, nobody has to be told.
const FLICKER: Duration = Duration::from_secs(1);

#[derive(Debug)]
pub(super) struct Rolling {
    address: u16,
    /// The track where it should stand, the section behind the signal and the next one.
    track: usize,
    first: usize,
    over: usize,
    /// Switches on the way there.
    switches: Vec<u16>,
    /// None = it is still going to stop.
    until: Option<Instant>,
    /// Since when it has been in the last one.
    into: Option<Instant>,
    told: bool,
}

impl Controller {
    /// The train is on the track in front of the signal, where it stops.
    pub(super) fn watch_rolling(&mut self, address: u16, track: usize, signal: Option<usize>) {
        if self
            .rolling
            .iter()
            .any(|r| (r.address, r.track) == (address, track))
        {
            return;
        }
        self.rolling.retain(|r| r.address != address);
        let Some((first, over, switches)) = signal.and_then(|s| self.way_on(s)) else {
            return;
        };
        if track == over || self.occupied(over) || !self.belongs_to_nobody(over) {
            return;
        }
        self.rolling.push(Rolling {
            address,
            track,
            first,
            over,
            switches,
            until: None,
            into: None,
            told: false,
        });
    }

    /// The train has got the command to stop.
    pub(super) fn stops_rolling(&mut self, address: u16) {
        let until = self.auto.ticked.map(|t| t + LONGEST);
        let own = self.rolling.iter_mut().filter(|r| r.address == address);
        own.for_each(|r| r.until = until);
    }

    /// It is already in the second section behind the signal.
    pub(super) fn has_rolled(&self, address: u16) -> bool {
        self.rolling.iter().any(|r| r.address == address && r.told)
    }

    /// Two sections behind the signal as the switches are set now, and the switches on the way
    /// to the second one.
    fn way_on(&self, signal: usize) -> Option<(usize, usize, Vec<u16>)> {
        let mut step = self.tracks.at_signal(signal)?;
        let start = self.tracks.section_at(step.0);
        let mut switches = vec![];
        let mut first = None;
        for _ in self.tracks.edges() {
            let moved = self.tracks.moved_by_train(step);
            if let (Some(a), None) = (self.tracks.switch_after(step), moved) {
                // where it leads is not known
                self.state.switches.get(&a)?;
                switches.push(a);
            }
            let set = |a: u16| self.state.switches.get(&a) == Some(&true);
            step = self.tracks.onward(step, &set)?;
            let section = self.tracks.section_at(step.0);
            match first {
                None if section != start => first = Some(section),
                Some(f) if section != f => {
                    return (section != start).then_some((f, section, switches));
                }
                _ => {}
            }
        }
        None
    }

    pub(super) fn rolling_step(&mut self, now: Instant) {
        if self.rolling.is_empty() || !self.detection_valid(now) {
            return;
        }
        let mut all = std::mem::take(&mut self.rolling);
        all.retain_mut(|r| {
            let left = |s: usize| {
                let sensor = self.sensor(s);
                sensor.is_none_or(|x| self.not_free(now, x).is_none())
            };
            let Some(since) = r.into else {
                if left(r.track) {
                    return false;
                }
                if self.occupied(r.over) && self.belongs_to_nobody(r.over) {
                    r.into = Some(now);
                }
                return r.into.is_some() || r.until.is_none_or(|t| now < t);
            };
            // its end may still be on a switch in the silent section, also when the track is free
            if left(r.over) {
                return false;
            }
            let lasts = now.saturating_duration_since(since) >= FLICKER;
            // by hand somebody else may have come there
            let sure = lasts && self.occupied(r.over) && !self.others_move();
            if sure && !std::mem::replace(&mut r.told, true) {
                // otherwise the automatic operation has told it already
                if !self.occupied(r.first) {
                    self.tell_overrun(r.address, r.track, r.over);
                }
            }
            true
        });
        self.rolling = all;
    }

    pub(super) fn tell_overrun(&mut self, address: u16, track: usize, over: usize) {
        let (name, track) = (self.train_name(address), self.section_name(track));
        let over = self.section_name(over);
        self.notify(tr!(
            "{name} ran from track {track} into section {over}. Shorten its stopping time there",
            "{name} přejel z koleje {track} do úseku {over}. Zkraťte mu tam čas zastavení",
            "{name} ist von Gleis {track} in Abschnitt {over} weitergefahren. Verkürzen Sie dort die Anhaltezeit"
        ));
    }

    /// The train that stands over the switch although the section of the switch looks free.
    pub(super) fn rolled_over(&self, switch: u16) -> Option<u16> {
        let over = |r: &&Rolling| r.into.is_some() && r.switches.contains(&switch);
        self.rolling.iter().find(over).map(|r| r.address)
    }

    /// Why the switch should not be moved.
    pub(super) fn why_rolled(&self, switch: u16) -> Option<String> {
        let train = self.train_name(self.rolled_over(switch)?);
        Some(tr!(
            "{} is probably under {train}, which went too far when it stopped",
            "{} je asi pod vlakem {train}, který při zastavení přejel",
            "{} liegt vermutlich unter {train}, der Zug ist beim Anhalten zu weit gefahren",
            self.switch_name(switch)
        ))
    }
}
