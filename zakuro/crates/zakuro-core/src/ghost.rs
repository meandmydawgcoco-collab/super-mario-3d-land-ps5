//! The fastest run through each of Super Mario 3D Land's levels goes along as a ghost: where Mario was, a few times a second,
//! kept in a file for each level next to the saves. It goes by the speedrun clock, so a pause stops both.
use std::path::PathBuf;

use crate::System;

type V = [f32; 3];

/// pictures between two places
const EVERY: u32 = 4;
/// 25 minutes: longer ones aren't runs
const MOST: usize = 22_500;
/// a jump further than this is a pipe or a door, the ghost doesn't fly there
const FAR: f32 = 700.0;

#[derive(Debug, Clone, Default)]
pub struct Ghost {
    pub enabled: bool,
    level: Option<String>,
    /// this run and the best one
    run: Vec<V>,
    best: Vec<V>,
    now: Option<V>,
    kept: bool,
}

impl Ghost {
    fn file(system: &System, level: &str) -> Option<PathBuf> {
        let plain = !level.is_empty() && level.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        plain.then(|| Some(system.config.data_dir.as_ref()?.join("odyssey-ghosts").join(format!("{level}.bin"))))?
    }

    /// where it is
    pub fn at(&self) -> Option<V> {
        self.now.filter(|_| self.enabled)
    }

    /// after a saved state: neither a run to keep nor one to race
    pub(crate) fn loaded(&mut self) {
        *self = Ghost { enabled: self.enabled, kept: true, ..Default::default() };
    }

    /// once a picture, after the clock: the level, how long he's under way, and whether he has made it, fastest or not
    pub(crate) fn frame(&mut self, system: &mut System, clock: Option<(&str, u32, Option<bool>)>) {
        self.now = None;
        let Some((level, time, done)) = clock.filter(|_| self.enabled) else {
            (self.level, self.kept) = (None, false);
            return;
        };
        if self.level.as_deref() != Some(level) {
            self.best = Self::file(system, level).and_then(|file| std::fs::read(file).ok()).map(|bytes| read(&bytes)).unwrap_or_default();
            log::debug!("ghost: {level}, {} places known", self.best.len());
            (self.level, self.run) = (Some(level.to_owned()), Vec::new());
        }
        if self.kept {
            return;
        }
        if let Some(new) = done {
            self.kept = true;
            // the last run's clock may be from before there were ghosts
            if (new || self.best.is_empty()) && self.run.len() > 10 && self.run.len() < MOST {
                if let Some(file) = Self::file(system, level) {
                    let bytes: Vec<u8> = self.run.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
                    let kept = file.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&file, bytes));
                    match kept {
                        Ok(()) => log::info!("ghost: {level}, {} places kept", self.run.len()),
                        Err(error) => log::warn!("ghost: this run can't be saved, {error}"),
                    }
                }
            }
            return;
        }
        self.now = between(&self.best, time);
        if time as usize / EVERY as usize >= self.run.len() && self.run.len() < MOST {
            if let Some((block, ..)) = crate::odyssey::player(system) {
                use zakuro_cpu::Bus;
                self.run.push([0, 4, 8].map(|i| f32::from_bits(system.memory.read32(block + i))));
            }
        }
    }
}

fn read(bytes: &[u8]) -> Vec<V> {
    let places: Vec<V> = bytes.chunks_exact(12).map(|one| std::array::from_fn(|i| f32::from_le_bytes(std::array::from_fn(|k| one[4 * i + k])))).collect();
    if places.len() < MOST && places.iter().flatten().all(|v| v.is_finite()) { places } else { Vec::new() }
}

/// where it was that long after the start
fn between(places: &[V], time: u32) -> Option<V> {
    let which = (time / EVERY) as usize;
    let from = *places.get(which)?;
    let to = places.get(which + 1).copied().unwrap_or(from);
    if (0..3).any(|i| (to[i] - from[i]).abs() > FAR) {
        return Some(from);
    }
    let part = (time % EVERY) as f32 / EVERY as f32;
    Some([0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * part))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_where_the_run_went_but_not_through_walls() {
        let run = [[0.0, 0.0, 0.0], [40.0, 0.0, 0.0], [5000.0, 0.0, 0.0]];
        assert_eq!(between(&run, 0), Some([0.0; 3]));
        assert_eq!(between(&run, 2), Some([20.0, 0.0, 0.0]));
        assert_eq!(between(&run, 7), Some([40.0, 0.0, 0.0]));
        assert_eq!(between(&run, 12), None);
        let bytes: Vec<u8> = run.iter().flatten().flat_map(|v: &f32| v.to_le_bytes()).collect();
        assert_eq!(read(&bytes), run);
    }
}
