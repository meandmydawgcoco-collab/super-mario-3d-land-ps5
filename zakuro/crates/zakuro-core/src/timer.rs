//! A speedrun clock for Super Mario 3D Land's levels, counted in the game's own pictures, so a slow computer costs nobody
//! time. Pauses don't count. The best time of each level is kept in a file next to the saves.
use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::System;

/// how long the game may stand still (a pipe, a power-up) before that's a pause, in pictures
const STILL: u32 = 90;

/// what the picture shows, times in pictures: 60 a second
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clock {
    pub now: u32,
    pub best: Option<u32>,
    /// he's at the flagpole: it stands still, and whether that's a new best time
    pub done: Option<bool>,
}

#[derive(Debug, Clone, Default)]
pub struct Timer {
    pub enabled: bool,
    /// runs unseen, for the ghost
    pub follow: bool,
    level: Option<String>,
    now: u32,
    still: u32,
    count: u32,
    done: Option<bool>,
    best: Option<BTreeMap<String, u32>>,
    before: Option<u32>,
}

impl Timer {
    fn file(system: &System) -> Option<PathBuf> {
        Some(system.config.data_dir.as_ref()?.join("odyssey-times.txt"))
    }

    pub fn clock(&self) -> Option<Clock> {
        (self.enabled && self.level.is_some()).then_some(Clock { now: self.now, best: self.before, done: self.done })
    }

    /// the level, how long he's under way there, and once he's at the flagpole whether that was the fastest
    pub(crate) fn run(&self) -> Option<(&str, u32, Option<bool>)> {
        Some((self.level.as_deref()?, self.now, self.done))
    }

    /// after a saved state: this isn't a run to keep
    pub(crate) fn loaded(&mut self) {
        *self = Timer { enabled: self.enabled, follow: self.follow, best: self.best.take(), ..Default::default() };
    }

    pub(crate) fn frame(&mut self, system: &mut System) {
        if !self.enabled && !self.follow || !crate::odyssey::fits(system) {
            self.level = None;
            return;
        }
        let Some((doing, count)) = crate::odyssey::doing(system) else {
            (self.level, self.done) = (None, None);
            return;
        };
        if self.level.is_none() {
            let level = system.minimap.level(system);
            let best = self.best.get_or_insert_with(|| {
                let text = Self::file(system).and_then(|file| std::fs::read_to_string(file).ok()).unwrap_or_default();
                text.lines().filter_map(|line| line.split_once('=')).filter_map(|(name, time)| Some((name.trim().to_owned(), time.trim().parse().ok()?))).collect()
            });
            self.before = best.get(&level).copied();
            (self.now, self.still, self.done, self.level) = (0, 0, None, Some(level));
        }
        self.still = if count == self.count { self.still + 1 } else { 0 };
        self.count = count;
        if self.done.is_some() || self.still > STILL {
            return;
        }
        self.now += 1;
        // what has been still too long wasn't time
        if self.still == STILL {
            self.now = self.now.saturating_sub(STILL);
        }
        if doing.starts_with("Goal") {
            let new = self.before.is_none_or(|best| self.now < best);
            self.done = Some(new);
            if let (true, Some(level), Some(best)) = (new, self.level.clone().filter(|level| !level.is_empty()), self.best.as_mut()) {
                log::info!("timer: {level} in {}", text(self.now));
                best.insert(level, self.now);
                let list: String = best.iter().map(|(name, time)| format!("{name} = {time}\n")).collect();
                if let Some(Err(error)) = Self::file(system).map(|file| std::fs::write(file, list)) {
                    log::warn!("timer: the best times can't be saved, {error}");
                }
            }
        }
    }
}

/// 1:23.45
pub fn text(time: u32) -> String {
    format!("{}:{:02}.{:02}", time / 3600, time / 60 % 60, time % 60 * 100 / 60)
}

#[cfg(test)]
mod tests {
    #[test]
    fn times_read_like_times() {
        assert_eq!(super::text(0), "0:00.00");
        assert_eq!(super::text(60 * 83 + 27), "1:23.45");
        assert_eq!(super::text(3600 * 12 + 59), "12:00.98");
    }
}
