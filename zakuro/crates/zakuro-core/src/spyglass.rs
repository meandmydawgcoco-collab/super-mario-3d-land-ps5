//! hints: while the player looks through Mario's eyes, what's left to find lights up in the picture, walls or not.
//! What's under the ground isn't told
use zakuro_cpu::Bus;

use crate::shown::Bubble;
use crate::System;

/// something left to find: where it is in the picture, whether it's a moon, and how many steps away
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hint {
    pub at: Bubble,
    pub moon: bool,
    pub far: u32,
}

/// how far from the picture's middle its side is, in halves of its height
const EDGE: f32 = 1.68;

#[derive(Debug, Default)]
pub struct Hints {
    pub enabled: bool,
    age: u32,
    medals: Vec<[f32; 3]>,
    list: Vec<Hint>,
    /// how many are out of the picture to the left and to the right
    sides: [u32; 2],
}

impl Hints {
    pub fn list(&self) -> &[Hint] {
        &self.list
    }

    pub fn sides(&self) -> [u32; 2] {
        self.sides
    }

    /// once a frame, after the picture's own camera
    pub(crate) fn frame(&mut self, system: &mut System) {
        self.list.clear();
        self.sides = [0; 2];
        let seen = system.freecam.through_his_eyes();
        let Some((mario, _, _)) = Some(()).filter(|()| self.enabled && seen > 0.0 && crate::odyssey::fits(system)).and_then(|()| crate::odyssey::player(system)) else {
            self.age = 0;
            return;
        };
        if self.age % 30 == 0 {
            self.medals.clear();
            // when he has all three there's nothing to say about them
            if system.medals.count().is_none_or(|medals| medals.found.contains(&false)) {
                for actor in crate::pipes::actors(system) {
                    let name = system.memory.read32(actor + 0x10);
                    if system.memory.mapping_at(name).is_some() && system.memory.read8(actor + 0x54) == 0 && system.memory.read_cstring(name, 24) == "CoinCollect" {
                        self.medals.extend(crate::pipes::place(system, actor));
                    }
                }
            }
        }
        self.age += 1;
        let own: [f32; 3] = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(mario + k)));
        let moons: Vec<_> = system.moons.left().filter(|(_, before)| !before).map(|(at, _)| (at, true)).collect();
        for (at, moon) in self.medals.iter().map(|&at| (at, false)).chain(moons) {
            let far = (0..3).map(|k| (at[k] - own[k]).powi(2)).sum::<f32>().sqrt();
            match Bubble::at(system, at, 60.0, seen).filter(|place| place.at[0].abs() < EDGE) {
                Some(place) => self.list.push(Hint { at: place, moon, far: (far / 100.0).round() as u32 }),
                None => {
                    let Some(camera) = crate::snapshot::camera(system) else { continue };
                    self.sides[usize::from(crate::snapshot::to_the_right(camera, at) != system.mirror)] += 1;
                }
            }
        }
        // the nearest on top
        self.list.sort_by_key(|hint| std::cmp::Reverse(hint.far));
        if self.age == 60 {
            log::debug!("hints: {:?}", self.list.iter().map(|hint| (hint.moon, hint.far, hint.at.at)).collect::<Vec<_>>());
        }
    }
}
