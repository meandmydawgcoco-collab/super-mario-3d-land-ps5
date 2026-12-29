//! Super Mario 3D Land (European build): some levels only open w/ enough Star Medals. W/ this, enough Power Moons do it too:
//! either one is enough, as the player likes. The game's own list of levels says how many each needs, and that number goes
//! to none while there are enough moons. The save isn't touched.

use crate::odyssey::pointer;
use crate::System;
use zakuro_cpu::Bus;

/// from the game's own things to its list of levels: worlds, their levels, and in a level what it needs
const GAME: u32 = 0x0042_F264;
const LIST: (u32, u32) = (0xC, 0x38);
const NEEDS: u32 = 0x10;

#[derive(Debug, Clone, Default)]
pub struct Gates {
    pub enabled: bool,
    /// the levels w/ a gate, and how many it needs
    gates: Vec<(u32, u32)>,
    list: u32,
    wait: u32,
}

impl Gates {
    /// after a saved state: everything's looked up again. What was opened stays as the state has it
    pub(crate) fn loaded(&mut self) {
        (self.list, self.wait) = (0, 0);
    }

    pub(crate) fn frame(&mut self, system: &mut System, (moons, all): (u32, usize)) {
        self.wait += 1;
        if self.wait % 30 != 1 || !crate::odyssey::fits(system) {
            return;
        }
        let Some(list) = pointer(system, GAME).and_then(|game| pointer(system, game + LIST.0)).and_then(|own| pointer(system, own + LIST.1)).and_then(|at| pointer(system, at)) else { return };
        if list != self.list {
            let Some(found) = find(system, list) else { return };
            // a saved state w/ one open already: its number is known from before
            let known = std::mem::take(&mut self.gates);
            self.gates = found.into_iter().map(|(at, needs)| (at, if needs == 0 { known.iter().find(|(own, _)| *own == at).map_or(0, |(_, needs)| *needs) } else { needs })).filter(|(_, needs)| *needs > 0).collect();
            self.list = list;
            log::info!("gates: {:?}", self.gates.iter().map(|(_, needs)| needs).collect::<Vec<_>>());
        }
        for &(at, needs) in &self.gates {
            let now = if self.enabled && moons >= needs.min(all as u32) { 0 } else { needs };
            if system.memory.mapping_at(at).is_some() && system.memory.read32(at) != now {
                system.memory.write32(at, now);
                log::info!("gates: the one for {needs} is {}", if now == 0 { "open" } else { "the game's own again" });
            }
        }
    }
}

/// every level in the list w/ what it needs, or nothing when that isn't the list
fn find(system: &mut System, list: u32) -> Option<Vec<(u32, u32)>> {
    let (worlds, count) = (pointer(system, list)?, system.memory.read32(list + 4));
    let mut found = Vec::new();
    for world in 0..(8..=24).contains(&count).then_some(count)? {
        let world = pointer(system, worlds + 4 * world)?;
        let (levels, count) = (pointer(system, world)?, system.memory.read32(world + 4));
        for level in 0..(count <= 24).then_some(count)? {
            let Some(level) = pointer(system, levels + 4 * level) else { continue };
            let needs = system.memory.read32(level + NEEDS);
            if needs > 400 && needs != u32::MAX {
                return None;
            }
            if needs != u32::MAX {
                found.push((level + NEEDS, needs));
            }
        }
    }
    (found.len() > 50).then_some(found)
}
