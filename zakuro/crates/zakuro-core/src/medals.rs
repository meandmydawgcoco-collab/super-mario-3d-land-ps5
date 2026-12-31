//! Super Mario 3D Land's three Star Medals of a level. The game shows which ones Mario has on the bottom screen only, so
//! with the top screen alone they're drawn there by the program's own window. Nothing in the game changes.

use crate::System;
use zakuro_cpu::Bus;

/// from the game's own things to its coin counter, and from there to a byte for each medal
const COINS: (u32, [u32; 2]) = (0x0042_F264, [0xC, 0x34]);
const MEDALS: u32 = 0xC;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Medals {
    pub found: [bool; 3],
    /// the one Mario took last, and how many frames ago
    pub taken: Option<(usize, u32)>,
    there: bool,
}

/// one more on the game's own counter, whose hundredth is a life
pub(crate) fn coin(system: &mut System) {
    let coins = COINS.1.iter().try_fold(COINS.0, |at, next| crate::odyssey::pointer(system, at).map(|at| at + next)).and_then(|at| crate::odyssey::pointer(system, at));
    if let Some((at, now)) = coins.map(|at| (at, system.memory.read32(at))).filter(|&(_, now)| now < 99) {
        system.memory.write32(at, now + 1);
    }
}

impl Medals {
    /// what he has in the level he's in
    pub fn count(&self) -> Option<Medals> {
        self.there.then_some(*self)
    }

    /// once a frame, after the game's own
    pub(crate) fn frame(&mut self, system: &mut System) {
        if !crate::odyssey::fits(system) || crate::odyssey::player(system).is_none() {
            *self = Medals::default();
            return;
        }
        let coins = COINS.1.iter().try_fold(COINS.0, |at, next| crate::odyssey::pointer(system, at).map(|at| at + next)).and_then(|at| crate::odyssey::pointer(system, at));
        let Some(at) = coins.filter(|&at| system.memory.mapping_at(at + MEDALS + 3).is_some()) else {
            *self = Medals::default();
            return;
        };
        let bytes = [0, 1, 2].map(|i| system.memory.read8(at + MEDALS + i));
        if bytes.iter().any(|&byte| byte > 3) {
            *self = Medals::default();
            return;
        }
        let found = bytes.map(|byte| byte != 0);
        if let Some((_, age)) = &mut self.taken {
            *age = age.saturating_add(1);
        }
        if self.there {
            if let Some(new) = (0..3).find(|&i| found[i] && !self.found[i]) {
                self.taken = Some((new, 0));
            }
        }
        (self.found, self.there) = (found, true);
    }
}
