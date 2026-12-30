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
/// what a level is: 0 for the ones with a number
const KIND: u32 = 0;
/// from the game's own things to the world the map shows: an object that starts like this, and the number in it
const WORLD: ([u32; 4], u32, u32) = ([0xC, 0x18, 0xCC, 0x88], 0x003D_059C, 4);

#[derive(Debug, Clone, Default)]
pub struct Gates {
    pub enabled: bool,
    /// the levels w/ a gate, and how many it needs
    gates: Vec<(u32, u32)>,
    /// and which those are: the world, the level's name on the map, and the number
    names: Vec<(u32, String, u32)>,
    /// the world the map shows
    world: Option<u32>,
    moons: u32,
    list: u32,
    wait: u32,
}

impl Gates {
    /// after a saved state: everything's looked up again. What was opened stays as the state has it
    pub(crate) fn loaded(&mut self) {
        (self.list, self.wait) = (0, 0);
    }

    /// for the map: the gates of the world it shows, how many each needs, and the moons there are
    pub fn here(&self) -> Option<Here> {
        let world = self.world.filter(|_| self.enabled)?;
        // the eighth has two parts
        let part = |own: u32| if own == 8 { 7 } else { own };
        let gates: Vec<_> = self.names.iter().filter(|(own, ..)| part(*own) == part(world)).map(|(_, name, needs)| (name.clone(), *needs)).collect();
        (!gates.is_empty()).then_some(Here { gates, moons: self.moons })
    }

    pub(crate) fn frame(&mut self, system: &mut System, (moons, all): (u32, usize)) {
        self.wait += 1;
        self.moons = moons;
        if self.wait % 6 == 0 && crate::odyssey::fits(system) {
            let own = pointer(system, GAME).and_then(|at| WORLD.0.iter().try_fold(at, |at, next| pointer(system, at + next)));
            self.world = own.filter(|&at| system.memory.mapping_at(at + WORLD.2).is_some() && system.memory.read32(at) == WORLD.1).map(|at| system.memory.read32(at + WORLD.2)).filter(|&world| world < 24);
        }
        if self.wait % 30 != 1 || !crate::odyssey::fits(system) {
            return;
        }
        let Some(list) = pointer(system, GAME).and_then(|game| pointer(system, game + LIST.0)).and_then(|own| pointer(system, own + LIST.1)).and_then(|at| pointer(system, at)) else { return };
        if list != self.list {
            let Some((found, places)) = find(system, list) else { return };
            // a saved state w/ one open already: its number is known from before
            let known = std::mem::take(&mut self.gates);
            self.gates = found.into_iter().map(|(at, needs)| (at, if needs == 0 { known.iter().find(|(own, _)| *own == at).map_or(0, |(_, needs)| *needs) } else { needs })).filter(|(_, needs)| *needs > 0).collect();
            self.list = list;
            self.names = self.gates.iter().map(|&(at, needs)| (places.iter().find(|(own, ..)| *own == at), needs)).filter_map(|(place, needs)| place.map(|(_, world, level)| (*world, level.clone(), needs))).collect();
            log::info!("gates (world, level, needs): {:?}", self.names);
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

/// what the world map shows for the world it's on
#[derive(Debug, Clone, Default)]
pub struct Here {
    pub gates: Vec<(String, u32)>,
    pub moons: u32,
}

/// a level's name like on the map: 3-5, S1-Castle
fn named(world: u32, level: Option<u32>) -> String {
    let world = match world {
        0..=7 => (world + 1).to_string(),
        8 => "8".into(),
        _ => format!("S{}", world - 8),
    };
    level.map_or_else(|| format!("{world}-Castle"), |level| format!("{world}-{level}"))
}

/// every level in the list w/ what it needs, or nothing when that isn't the list
fn find(system: &mut System, list: u32) -> Option<(Vec<(u32, u32)>, Vec<(u32, u32, String)>)> {
    let (worlds, count) = (pointer(system, list)?, system.memory.read32(list + 4));
    let (mut found, mut places, mut numbered) = (Vec::new(), Vec::new(), 0);
    for number in 0..(8..=24).contains(&count).then_some(count)? {
        let world = pointer(system, worlds + 4 * number)?;
        let (levels, count) = (pointer(system, world)?, system.memory.read32(world + 4));
        if number != 8 {
            numbered = 0;
        }
        for level in 0..(count <= 24).then_some(count)? {
            let Some(at) = pointer(system, levels + 4 * level) else { continue };
            let needs = system.memory.read32(at + NEEDS);
            let plain = system.memory.read32(at + KIND) == 0;
            numbered += u32::from(plain);
            if needs > 400 && needs != u32::MAX {
                return None;
            }
            if needs != u32::MAX {
                found.push((at + NEEDS, needs));
                places.push((at + NEEDS, number, named(number, plain.then_some(numbered))));
            }
        }
    }
    (found.len() > 50).then_some((found, places))
}
