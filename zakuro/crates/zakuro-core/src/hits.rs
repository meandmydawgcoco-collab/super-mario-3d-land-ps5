//! When Super Mario 3D Land (European build) hurts Mario. The player has an object for that whose first function plays the
//! sound, takes the power-up or marks him dead. Its table of functions is a copy here w/ one of ours in place of that,
//! which only counts: the rest is done like in Odyssey, w/o the game standing still.
use crate::System;
use crate::odyssey::pointer;
use zakuro_cpu::Bus;

/// in the player, the object, and its own table of functions: being hurt, his voice, and one nobody needs here
const OBJECT: u32 = 0x50;
const TABLE: u32 = 0x003C_D9A8;
const HURT: u32 = 0x0018_2360;
const SPARES: u32 = 0x0018_2330;
/// in the page handed over: the table, the count, who called, where to go on, the code
const AT: u32 = 0xE00;
const COUNT: u32 = AT + 0x10;
const CODE: u32 = AT + 0x20;
/// counts, keeps the caller, goes on to where the word after says: the last one, which just returns
const FRONT: [u32; 9] = [0xE59F_C014, 0xE59C_3000, 0xE283_3001, 0xE58C_3000, 0xE58C_E004, 0xE59C_2008, 0xE12F_FF12, 0, 0xE12F_FF1E];

/// the object's mark for "he dies of it", and what he has on after a hit by what he had on
const DEAD: u32 = 0x10;
const NEXT: u32 = 0x0042_4A1C;

#[derive(Debug, Clone, Default)]
pub struct Hits {
    /// how many there were so far, unknown at first
    count: Option<u32>,
    /// something of ours hit him
    pub ours: bool,
}

impl Hits {
    /// once a step: was he hurt since? The game doesn't do anything about it by itself then
    pub fn step(&mut self, system: &mut System, page: u32, player: u32) -> bool {
        let Some(object) = pointer(system, player + OBJECT) else { return false };
        if page == 0 || system.memory.read32(HURT) != 0xE92D_4030 {
            return false;
        }
        let mut table = system.memory.read32(object);
        if table != TABLE && table != page + AT {
            // one of ours from before, in another page: a saved state's
            if system.memory.mapping_at(table + CODE - AT).is_none() || system.memory.read32(table + CODE - AT) != FRONT[0] {
                return false;
            }
            table = TABLE;
        }
        if table == TABLE {
            for i in 0..3 {
                let function = system.memory.read32(TABLE + 4 * i);
                system.memory.write32(page + AT + 4 * i, function);
            }
            for (i, word) in FRONT.into_iter().enumerate() {
                system.memory.write32(page + CODE + 4 * i as u32, if word == 0 { page + COUNT } else { word });
            }
            system.memory.write32(page + COUNT, 0);
            system.memory.write32(page + COUNT + 8, page + CODE + 32);
            system.memory.write32(page + AT, page + CODE);
            system.memory.write32(object, page + AT);
            self.count = Some(0);
        }
        let count = system.memory.read32(page + COUNT);
        let hurt = self.count.replace(count).is_some_and(|before| before != count);
        let hurt = std::mem::take(&mut self.ours) && !safe(system, player) || hurt;
        if hurt {
            log::debug!("odyssey: hurt, from {:06X}", system.memory.read32(page + COUNT + 4));
        }
        hurt
    }

    /// the game's own again
    pub fn off(&mut self, system: &mut System, page: u32, player: u32) {
        self.count = None;
        if let Some(object) = pointer(system, player + OBJECT).filter(|_| page != 0) {
            if system.memory.read32(object) == page + AT {
                system.memory.write32(object, TABLE);
            }
        }
    }
}

/// nothing hurts him for so many steps, and he blinks: what the game does after a hit
pub fn spare(system: &mut System, player: u32, steps: u32) {
    // the game's own way there: his object for hits, what keeps the count in it, and that one's seventh function
    if system.memory.read32(SPARES) != 0xE92D_4010 || system.memory.read32(SPARES + 0x24) != 0xE592_2018 {
        return;
    }
    let Some(keeper) = pointer(system, player + OBJECT).and_then(|object| pointer(system, object + 8)) else { return };
    let Some(does) = pointer(system, keeper).map(|table| system.memory.read32(table + 0x18)) else { return };
    log::debug!("odyssey: spared for {steps} steps, {does:06X}");
    if (0x0010_0000..0x0040_0000).contains(&does) {
        if let Err(error) = system.call_guest(does, &[keeper, steps], 100_000) {
            log::warn!("odyssey: {error}");
        }
    }
}

/// nothing can hurt him right now, like the game asks it (32E3B0): one of three marks, or the count after a hit
fn safe(system: &mut System, player: u32) -> bool {
    let Some(keeper) = pointer(system, player + OBJECT).and_then(|object| pointer(system, object + 8)) else { return false };
    (4..7).any(|mark| system.memory.read8(keeper + mark) != 0) || system.memory.read32(keeper + 8) != 0
}

/// he dies, like the game does it
pub fn die(system: &mut System, player: u32) {
    if let Some(object) = pointer(system, player + OBJECT) {
        system.memory.write8(object + DEAD, 1);
    }
}

/// what he has on after a hit
pub fn next(system: &mut System, figure: u32) -> u32 {
    let next = if figure < 8 { system.memory.read32(NEXT + 4 * figure) } else { 0 };
    if next < 8 { next } else { 0 }
}
