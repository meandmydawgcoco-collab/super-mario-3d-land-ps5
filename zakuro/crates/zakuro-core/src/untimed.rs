//! no timer: the level's clock is neither seen nor counts down, as in Odyssey

use crate::System;
use zakuro_cpu::Bus;

/// a piece of the screen's layout: its class, where it says how it's shown, and its name
const PANE: u32 = 0x003D_87A8;
const SHOWN: u32 = 0xB7;
const NAME: u32 = 0xB8;
const CALLED: &[u8; 17] = b"CounterTimeLimit\0";
/// where the game keeps those, and how much of it is looked through on a frame
const FROM: u32 = 0x1600_0000;
const TO: u32 = 0x1740_0000;
const PART: u32 = 0x10_0000;

#[derive(Debug, Clone, Default)]
pub struct Untimed {
    pub enabled: bool,
    /// the timers found, and whether this hid them
    panes: Vec<(u32, bool)>,
    at: u32,
    held: Option<u32>,
    bytes: Vec<u8>,
}

fn is_one(system: &mut System, at: u32) -> bool {
    let mut name = [0; CALLED.len()];
    if system.memory.mapping_at(at).is_none() || system.memory.mapping_at(at + NAME + 16).is_none() || system.memory.read32(at) != PANE {
        return false;
    }
    system.memory.read_bytes(at + NAME, &mut name);
    name == *CALLED
}

/// what of `bytes` are timers
fn find(bytes: &[u8]) -> impl Iterator<Item = u32> + '_ {
    let name = NAME as usize;
    (0..bytes.len().saturating_sub(name + CALLED.len() - 1)).step_by(4).filter(move |&i| bytes[i..i + 4] == PANE.to_le_bytes() && bytes[i + name..i + name + CALLED.len()] == CALLED[..]).map(|i| i as u32)
}

impl Untimed {
    pub(crate) fn frame(&mut self, system: &mut System) {
        if !self.enabled {
            for (at, hidden) in std::mem::take(&mut self.panes) {
                if hidden && is_one(system, at) {
                    let shown = system.memory.read8(at + SHOWN);
                    system.memory.write8(at + SHOWN, shown | 1);
                }
            }
            self.held = None;
            return;
        }
        let Some(clock) = crate::backstage::clock(system) else {
            self.held = None;
            return;
        };
        let now = system.memory.read32(clock);
        match self.held {
            // a second or less gone by: put back. anything else is another level's, or more time
            Some(held) if now < held && held - now <= 30 => system.memory.write32(clock, held),
            _ => self.held = Some(now),
        }
        // a level makes its own, so there's no end to looking
        let at = if (FROM..TO).contains(&self.at) { self.at } else { FROM };
        self.at = at + PART;
        // one over the edge of a part is in both
        let size = PART + 0x100;
        if system.memory.mapping_at(at).is_some() && system.memory.mapping_at(at + size - 1).is_some() {
            self.bytes.resize(size as usize, 0);
            system.memory.read_bytes(at, &mut self.bytes);
            for one in find(&self.bytes) {
                if !self.panes.iter().any(|(own, _)| *own == at + one) {
                    log::debug!("untimed: a timer at {:#x}", at + one);
                    self.panes.push((at + one, false));
                }
            }
        }
        self.panes.retain(|(at, _)| is_one(system, *at));
        for (at, hidden) in &mut self.panes {
            let shown = system.memory.read8(*at + SHOWN);
            if shown & 1 == 1 {
                system.memory.write8(*at + SHOWN, shown & !1);
                *hidden = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timers_are_found_by_class_and_name() {
        let mut bytes = vec![0; 0x400];
        for (at, name) in [(0x20, &CALLED[..]), (0x200, b"TimeScale\0")] {
            bytes[at..at + 4].copy_from_slice(&PANE.to_le_bytes());
            bytes[at + NAME as usize..][..name.len()].copy_from_slice(name);
        }
        assert_eq!(find(&bytes).collect::<Vec<_>>(), [0x20]);
        assert_eq!(find(&bytes[..0x80]).count(), 0);
    }
}
