//! a challenge without Cappy in the Cap Kingdom in Super Mario 3D Land (European build): a hat stand on the bridge. Throw him at
//! it and he takes a seat, and a row of small hat ships comes out of the mist for as long as he can sit still.
use crate::solid::{Piece, V};
use crate::talk::Words;
use crate::System;
use zakuro_cpu::Bus;

pub(crate) const STAND: V = [1560.0, -424.0, 15850.0];
/// where he sits, from its foot
const SEAT: f32 = 172.0;
/// how near he has to come, anywhere along the pole
const NEAR: f32 = 135.0;
pub(crate) const SHIPS: usize = 6;
/// how long he sits: frames
const SITS: u32 = 1200;
/// how long they take to come up out of the mist, and from how far below
const RISES: u32 = 50;
const BELOW: f32 = 700.0;

/// where each of them stands
pub(crate) fn ship(i: usize) -> V {
    let (far, aside) = (580.0 * i as f32, [0.0, 130.0, 0.0, -130.0][i % 4]);
    [2250.0 + far + aside, -330.0 + 90.0 * i as f32, 15160.0 - far + aside]
}

/// the stand: a foot, a pole and a round knob of gold
pub(crate) fn stand() -> Piece {
    let mut all = Piece::default();
    let (wood, gold) = ([0.36, 0.22, 0.16], [0.98, 0.80, 0.34]);
    all.cube([-52.0, -20.0, -52.0], [52.0, 14.0, 52.0], 100.0, gold, gold.map(|v| v * 0.8), false);
    all.cube([-11.0, 14.0, -11.0], [11.0, 128.0, 11.0], 100.0, wood, wood, false);
    all.cube([-30.0, 128.0, -30.0], [30.0, 158.0, 30.0], 100.0, gold, gold.map(|v| v * 0.8), false);
    all
}

#[derive(Default)]
pub struct Hatless {
    pub enabled: bool,
    look: u32,
    stand: Option<u32>,
    ships: Vec<u32>,
    /// frames he's been sitting there
    on: Option<u32>,
    /// frames till he can take a seat again
    rests: u32,
    off: Vec<(u32, u32)>,
}

impl Hatless {
    pub(crate) fn loaded(&mut self) {
        *self = Hatless { enabled: self.enabled, ..Default::default() };
    }

    pub fn words(&self) -> Option<Words> {
        let age = self.on?;
        let left = SITS.saturating_sub(age);
        let text = if age < 150 { "Cappy takes a break.\nYou're on your own. Hurry!".to_owned() } else { left.div_ceil(60).to_string() };
        Some(Words { who: Some("Hat stand"), text, seen: (age as f32 / 8.0).min(1.0), dark: 0.0, answers: None })
    }

    fn find(&mut self, system: &mut System) {
        let all: Vec<(u32, String)> = crate::pipes::actors(system).into_iter().map(|one| (one, crate::spark::called(system, one))).collect();
        self.ships = all.iter().filter(|(_, name)| name == crate::kingdom::HATLESS[0]).map(|one| one.0).collect();
        self.stand = all.iter().find(|(_, name)| name == crate::kingdom::HATLESS[1]).map(|one| one.0).filter(|_| self.ships.len() == SHIPS);
        let Some(stand) = self.stand else { return };
        // which one is which: by the place the game put it at
        self.ships.sort_by_key(|&one| crate::pipes::place(system, one).map_or(0, |at| at[0] as i32));
        log::info!("hatless: a stand and {} ships", self.ships.len());
        if !self.enabled {
            // no challenge, but there's a moon on the last one: they're always out
            crate::odyssey::put_away(system, stand);
            return;
        }
        for i in 0..SHIPS {
            crate::odyssey::put_away(system, self.ships[i]);
        }
    }

    /// Cappy gets up again, and the ships go
    fn ends(&mut self, system: &mut System) {
        log::debug!("hatless: over after {:?} frames", self.on);
        self.on = None;
        self.rests = 90;
        system.odyssey.parked = None;
        for i in 0..self.ships.len() {
            crate::odyssey::put_away(system, self.ships[i]);
        }
    }

    pub(crate) fn frame(&mut self, system: &mut System) {
        let Some((block, _, _)) = crate::odyssey::player(system) else {
            if self.look > 0 {
                system.odyssey.parked = None;
                self.loaded();
            }
            return;
        };
        self.look += 1;
        if self.stand.is_none() {
            if self.look > 30 && self.look % 20 == 0 && self.look < 600 && system.moons.stage() == Some(crate::kingdom::CAP) {
                self.find(system);
            }
            return;
        }
        if !self.enabled {
            return;
        }
        let seat = [STAND[0], STAND[1] + SEAT, STAND[2]];
        self.rests = self.rests.saturating_sub(1);
        let Some(age) = self.on else {
            let near = |at: V| (at[0] - STAND[0]).hypot(at[2] - STAND[2]) < NEAR && (-60.0..320.0).contains(&(at[1] - STAND[1]));
            if self.rests == 0 && system.odyssey.real.is_some() && system.odyssey.cappy_at(system).is_some_and(near) {
                log::debug!("hatless: Cappy sits down");
                system.odyssey.parked = Some(seat);
                self.on = Some(0);
                for i in 0..SHIPS {
                    crate::odyssey::bring_back(system, self.ships[i]);
                }
            }
            return;
        };
        let age = age + 1;
        self.on = Some(age);
        if age <= RISES {
            let left = (1.0 - age as f32 / RISES as f32).powi(2);
            for i in 0..SHIPS {
                let [x, y, z] = ship(i);
                crate::odyssey::move_to(system, self.ships[i], [x, y - BELOW * left, z]);
            }
        }
        let mario = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(block + k)));
        // he fell, or somebody fetched him
        let fell = mario[1] < STAND[1] - 900.0;
        if age >= SITS || fell || system.odyssey.parked.is_none() {
            self.ends(system);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ship_can_be_reached_without_him() {
        let from = [1680.0, -421.0, 15730.0];
        for i in 0..SHIPS {
            let (a, b) = (if i == 0 { from } else { ship(i - 1) }, ship(i));
            let far = (a[0] - b[0]).hypot(a[2] - b[2]);
            assert!(far < 960.0 && b[1] - a[1] < 200.0, "{i}: {far}");
        }
        // and they're sorted by that
        assert!((1..SHIPS).all(|i| ship(i)[0] > ship(i - 1)[0]));
    }
}
