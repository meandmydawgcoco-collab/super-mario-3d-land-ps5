//! Odyssey's health in Super Mario 3D Land (European build): three hits, coins give one back each. Mario is never small then
//! and no power-up changes him, one he picks up gives him all three back. The star's invincibility isn't one of those.
use crate::System;
use crate::odyssey::pointer;
use zakuro_cpu::Bus;

/// as many as in Odyssey, and w/ a Life-Up Heart
pub const FULL: u8 = 3;
pub const MORE: u8 = 6;

/// in the player: what changes what he has on. In that: what does it, by a table of functions
const CHANGE: u32 = 0x40;
const DOES: u32 = 0x14;
/// where the game starts a change, and its first word there
const START: u32 = 0x0026_E144;
const START_IS: u32 = 0xE92D_4070;
/// in the page handed over: the code twice, the copy of the table, how many were refused and the game's own table
const CODE: u32 = 0xE50;
const TABLE: u32 = 0xF40;
const COUNT: u32 = 0xF70;
const WORDS: u32 = 12;
/// goes on to the game's own for anyone else, for the star and for plain Mario. Any other change is called off and counted.
/// After it: the game's own, the count, what changes him
const GATE: [u32; 21] = [
    0xE59F_C048, 0xE154_000C, 0x159F_C038, 0x112F_FF1C, 0xE594_3004, 0xE353_0000, 0x1353_0006, 0x059F_C024, 0x012F_FF1C,
    0xE594_3000, 0xE584_3004, 0xE3A0_3000, 0xE5C4_3010, 0xE59F_C010, 0xE59C_3000, 0xE283_3001, 0xE58C_3000, 0xE12F_FF1E, 0, 0, 0,
];
/// the way to how many coins he has: a pointer of the game's, and what to add on the way
const COINS: (u32, [u32; 2]) = (0x0042_F264, [0xC, 0x34]);

/// what the picture shows
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Health {
    pub left: u8,
    /// steps (30 a second) since that changed, and whether it was a hit
    pub age: u32,
    pub hit: bool,
    /// a Life-Up Heart is on: six until the other three are gone
    pub more: bool,
}

impl Health {
    pub fn most(&self) -> u8 {
        if self.more { MORE } else { FULL }
    }
}

#[derive(Debug, Clone)]
pub struct Hearts {
    health: Health,
    /// a cheat: hits cost nothing
    pub(crate) endless: bool,
    coins: Option<u32>,
}

impl Default for Hearts {
    fn default() -> Self {
        Hearts { health: Health { left: FULL, age: 1000, hit: false, more: false }, endless: false, coins: None }
    }
}

impl Hearts {
    /// where a level's states keep it: in the page
    const AT: u32 = 0xF20;
    const MARK: u32 = 0x4845_4152;

    pub fn health(&self) -> Health {
        self.health
    }

    fn set(&mut self, left: u8, hit: bool) {
        if left != self.health.left || hit {
            // the extra three are gone for good once they're used up
            self.health = Health { left, age: 0, hit, more: self.health.more && left > FULL };
            log::debug!("hearts: {left}");
        }
    }

    /// all of it back
    pub fn fill(&mut self) {
        self.set(self.health.most(), false);
    }

    /// a small heart
    pub fn one_up(&mut self) {
        self.set((self.health.left + 1).min(self.health.most()), false);
    }

    /// a Life-Up Heart: six
    pub fn life_up(&mut self) {
        self.health = Health { left: MORE, age: 0, hit: false, more: true };
        log::debug!("hearts: a Life-Up Heart");
    }

    /// a hit: true when it was the last one
    pub fn hit(&mut self) -> bool {
        if self.endless {
            self.set(self.health.left.max(1), true);
            return false;
        }
        self.set(self.health.left.saturating_sub(1), true);
        self.health.left == 0
    }

    /// back from a saved state
    pub fn loaded(system: &mut System, page: u32) -> Self {
        let mut hearts = Hearts::default();
        if page != 0 && system.memory.mapping_at(page).is_some() && system.memory.read32(page + Self::AT) == Self::MARK {
            hearts.health.left = (system.memory.read32(page + Self::AT + 4) as u8).clamp(1, MORE);
            hearts.health.more = hearts.health.left > FULL;
        }
        hearts
    }

    /// once a frame: puts ours between the game and what changes him, and heals him for each one refused
    pub fn frame(&mut self, system: &mut System, page: u32, player: u32) {
        let Some(change) = pointer(system, player + CHANGE).filter(|_| page != 0 && system.memory.read32(START) == START_IS) else { return };
        let Some(does) = pointer(system, change + DOES) else { return };
        let table = system.memory.read32(does);
        if table != page + TABLE {
            if system.memory.mapping_at(table).is_none() {
                return;
            }
            for i in 0..WORDS {
                let function = system.memory.read32(table + 4 * i);
                system.memory.write32(page + TABLE + 4 * i, function);
            }
            for (at, own) in [(CODE, 0x10), (CODE + 4 * GATE.len() as u32, 0x20)] {
                let function = system.memory.read32(table + own);
                for (i, word) in GATE.into_iter().enumerate() {
                    let word = match i { 18 => function, 19 => page + COUNT, 20 => change, _ => word };
                    system.memory.write32(page + at + 4 * i as u32, word);
                }
                system.memory.write32(page + TABLE + own, page + at);
            }
            system.memory.write32(page + COUNT, 0);
            system.memory.write32(page + COUNT + 4, table);
            system.memory.write32(does, page + TABLE);
        }
        let refused = system.memory.read32(page + COUNT);
        if refused != 0 {
            system.memory.write32(page + COUNT, 0);
            log::debug!("hearts: a power-up");
            self.fill();
        }
    }

    /// the game's own again
    pub fn off(system: &mut System, page: u32, player: u32) {
        let Some(does) = pointer(system, player + CHANGE).and_then(|change| pointer(system, change + DOES)).filter(|_| page != 0) else { return };
        if system.memory.read32(does) == page + TABLE {
            let table = system.memory.read32(page + COUNT + 4);
            system.memory.write32(does, table);
        }
    }

    /// once a step
    pub fn step(&mut self, system: &mut System, page: u32) {
        self.health.age = self.health.age.saturating_add(1);
        let at = COINS.1.iter().try_fold(pointer(system, COINS.0).unwrap_or(0), |at, next| pointer(system, at + next).filter(|_| at != 0));
        let now = at.map(|at| system.memory.read32(at)).filter(|&coins| coins < 100);
        log::trace!("hearts: left {} {now:?} coins at {at:X?}", self.health.left);
        if let (Some(was), Some(now)) = (self.coins, now) {
            // the hundredth starts from nothing again
            let more = (now + 100 - was) % 100;
            if (1..50).contains(&more) && self.health.left > 0 {
                self.set((self.health.left + more.min(3) as u8).min(self.health.most()), false);
            }
        }
        self.coins = now;
        if page != 0 {
            system.memory.write32(page + Self::AT, Self::MARK);
            system.memory.write32(page + Self::AT + 4, u32::from(self.health.left));
        }
    }
}
