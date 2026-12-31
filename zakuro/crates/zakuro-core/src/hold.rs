//! Super Mario 3D Land (European build): while Mario shows a Power Moon the level waits for him, like in Odyssey: enemies,
//! platforms and what scrolls stand still, and so does the clock. Everything in a level takes its step through the same entry
//! of its table; for that time the entry leads to a few instructions that let only Mario, Cappy and the moon through.

use crate::odyssey::pointer;
use crate::System;
use zakuro_cpu::Bus;

/// the step nearly everything in a level takes, and how it begins
const STEP: u32 = 0x0026_DF44;
const STEP_STARTS: u32 = 0xE92D_4010;
/// where the tables are
const TABLES: (u32, u32) = (0x003C_0000, 0x003E_0000);
/// from the application to the level's clock, and what's left on it
const CLOCK: [u32; 5] = [0x10, 0x30, 0xC, 0x4C, 0x34];
const LEFT: u32 = 0x18;
/// at the end of the list or not in it: back. In it: on to the real one
const ONLY: [u32; 8] = [0xE28F_1018, 0xE491_2004, 0xE352_0000, 0x012F_FF1E, 0xE152_0000, 0x1AFF_FFFA, 0xE51F_F004, STEP];
/// in Mario: the nearest thing worth looking at
const SEES: u32 = 0x124;
const MOST: usize = 24;
/// the shadow Mario of some levels goes where Mario went a while ago. What writes that down can be stopped by the game itself;
/// while the level waits it is, or the shadow would be on top of Mario right after
const TRAIL: u32 = 0x003C_E760;
const TRAIL_STOPS: u32 = 0x18;

#[derive(Default)]
pub struct Hold {
    slots: Vec<u32>,
    page: u32,
    on: bool,
    /// a state came in, maybe one from the middle of it
    anew: bool,
    left: Option<u32>,
}

impl Hold {
    /// after a saved state: the tables are what they were then, they're looked at anew
    pub(crate) fn loaded(&mut self) {
        *self = Hold { anew: true, ..Default::default() };
    }
}

fn clock(system: &mut System) -> Option<u32> {
    let mut at = pointer(system, crate::odyssey::APPLICATION)?;
    for step in CLOCK {
        at = pointer(system, at + step)?;
    }
    system.memory.mapping_at(at + LEFT).map(|_| at + LEFT)
}

fn trail(system: &mut System, stops: bool) -> Option<()> {
    let application = pointer(system, crate::odyssey::APPLICATION)?;
    let kept = pointer(system, application + 0x50)?;
    let list = pointer(system, kept + 4)?;
    let trail = pointer(system, list + 20 * 4)?;
    if system.memory.read32(trail) == TRAIL && system.memory.read32(trail + TRAIL_STOPS) == u32::from(!stops) {
        system.memory.write32(trail + TRAIL_STOPS, stops.into());
        log::debug!("hold: the shadow's trail {}", if stops { "stops" } else { "goes on" });
    }
    Some(())
}

fn page(system: &mut System, hold: &mut Hold) -> bool {
    if hold.page == 0 || system.memory.mapping_at(hold.page).is_none() {
        let Some(block) = system.memory.phys.allocate_top(crate::memory::MemoryRegion::System, 0x1000) else {
            hold.page = 0;
            return false;
        };
        hold.page = system.kernel.linear_base + (block.addr - zakuro_common::memory_map::FCRAM_PADDR);
        system.memory.map(hold.page, block.addr, 0x1000, crate::memory::Permission::RW, crate::memory::MemoryState::Continuous);
    }
    true
}

/// once a frame, after the moons
pub fn run(system: &mut System) {
    if !crate::odyssey::fits(system) {
        return;
    }
    let mut hold = std::mem::take(&mut system.hold);
    if std::mem::take(&mut hold.anew) {
        // the entries that lead to those instructions, wherever they were then
        let ours = |system: &mut System, to: u32| to & 3 == 0 && system.memory.mapping_at(to).is_some() && (0..4).all(|i| system.memory.read32(to + 4 * i) == ONLY[i as usize]);
        let found: Vec<u32> = (TABLES.0..TABLES.1).step_by(4).filter(|&at| {
            let to = system.memory.read32(at);
            to >= 0x0800_0000 && ours(system, to)
        }).collect();
        if !found.is_empty() {
            log::info!("hold: a state from the middle of it, {} kinds of things", found.len());
            // all of them again, the ones it knows and these are the same
            (hold.slots, hold.on) = (found, true);
        }
    }
    let wants = system.odyssey.wins().is_some() || system.moons.count().is_some_and(|count| count.alone()) || system.talk.holds() || system.riddle.holds();
    if wants && hold.slots.is_empty() && system.memory.read32(STEP) == STEP_STARTS {
        hold.slots = (TABLES.0..TABLES.1).step_by(4).filter(|&at| system.memory.read32(at) == STEP).collect();
    }
    if wants && !hold.slots.is_empty() && page(system, &mut hold) {
        let mut free = crate::odyssey::own(system);
        free.extend(system.moons.actors());
        free.truncate(MOST);
        for (i, word) in ONLY.into_iter().chain(free).chain([0]).enumerate() {
            system.memory.write32(hold.page + i as u32 * 4, word);
        }
        if !hold.on {
            log::debug!("hold: the level waits, {} kinds of things", hold.slots.len());
            for &slot in &hold.slots {
                system.memory.write32_privileged(slot, hold.page);
            }
            trail(system, true);
            hold.on = true;
        }
        // nor does he turn his head to what's next to him
        if let Some(actor) = crate::odyssey::actor(system).filter(|&actor| system.memory.mapping_at(actor + SEES).is_some()) {
            system.memory.write32(actor + SEES, 0);
        }
    } else if hold.on {
        for &slot in &hold.slots {
            system.memory.write32_privileged(slot, STEP);
        }
        trail(system, false);
        hold.on = false;
        log::debug!("hold: the level goes on");
    }
    // nor does time go by while someone talks to him
    let still = hold.on || system.talk.waits() || system.riddle.holds();
    if let Some(clock) = clock(system).filter(|_| still) {
        let now = system.memory.read32(clock);
        let left = *hold.left.get_or_insert(now);
        // only what it lost by itself comes back
        if now < left && left - now < 60 {
            system.memory.write32(clock, left);
        } else {
            hold.left = Some(now);
        }
    } else {
        hold.left = None;
    }
    system.hold = hold;
}
