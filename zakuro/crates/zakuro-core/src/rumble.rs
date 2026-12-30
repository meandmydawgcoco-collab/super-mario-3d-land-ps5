//! When the controller shakes in Super Mario 3D Land: Mario gets hurt, lands hard, rolls, jumps on an enemy, reaches the
//! checkpoint or the goal, Bowser stomps or breathes fire. Read from what the game itself has going on (Mario's animation,
//! his power-up, where the others are), nothing in it is changed. The 3DS has no motors, so the game knows none of this

use crate::odyssey::{called, fits, player, pointer};
use crate::System;
use zakuro_cpu::Bus;

/// how strong the big and the small motor turn (0 to 255), and for how many milliseconds
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Shake {
    pub big: u8,
    pub small: u8,
    pub ms: u32,
}

const fn shake(big: u8, small: u8, ms: u32) -> Shake {
    Shake { big, small, ms }
}

const HURT: Shake = shake(230, 200, 260);
const HARD: Shake = shake(190, 80, 150);
const STOMP: Shake = shake(60, 170, 90);
const ROLL: Shake = shake(70, 70, 80);
const ROLLING: Shake = shake(0, 50, 60);
const PIPE: Shake = shake(80, 130, 200);
const DOOR: Shake = shake(120, 80, 160);
const FLAG: Shake = shake(60, 170, 220);
const GOAL: Shake = shake(130, 190, 320);
const FIRE: Shake = shake(150, 150, 450);
const QUAKE: Shake = shake(255, 160, 300);

/// what the kinds of things there are begin with
const BOWSER: u32 = 0x3D_24EC;
const FIREBALL: u32 = 0x3D_4E78;
const CHECKPOINT: u32 = 0x3C_5198;
/// where in the speed block what Mario wears is, and that he's small
const SUIT: u32 = 0x9C;
const SMALL: u32 = 1;

#[derive(Default)]
pub struct Rumble {
    pub enabled: bool,
    name: String,
    suit: Option<u32>,
    rolled: u32,
    /// each checkpoint, and whether he has been away from it, which one he starts at isn't
    flags: Vec<(u32, bool)>,
    /// each Bowser, how high he was, how fast he fell and for how many frames he hasn't moved
    bowsers: Vec<(u32, f32, f32, u32)>,
    /// the fires there were
    fires: Vec<u32>,
    now: Option<Shake>,
}

impl Rumble {
    /// what to do since the last time this was asked
    pub fn take(&mut self) -> Option<Shake> {
        self.now.take()
    }

    /// something's buried near by, 0 to 1
    pub(crate) fn knock(&mut self, near: f32) {
        if self.enabled {
            let part = |from: f32, to: f32| (from + (to - from) * near) as u8;
            self.feel(shake(part(0.0, 90.0), part(40.0, 190.0), 70));
        }
    }

    /// Mario is hit: w/ Odyssey's moves he takes that his own way, the game's animations say nothing of it
    pub(crate) fn hit(&mut self) {
        if self.enabled {
            self.feel(HURT);
        }
    }

    fn feel(&mut self, shake: Shake) {
        // the stronger one when two come together
        let weight = |shake: Shake| (u32::from(shake.big) + u32::from(shake.small)) * shake.ms;
        if self.now.map_or(0, weight) < weight(shake) {
            self.now = Some(shake);
        }
    }
}

/// once a frame of the game's, after its own
pub fn run(system: &mut System) {
    if !system.rumble.enabled {
        return;
    }
    let mut state = std::mem::take(&mut system.rumble);
    let there = if fits(system) { player(system) } else { None };
    match there {
        Some((block, _, name)) => level(system, &mut state, block, name),
        None => state = Rumble { enabled: true, now: state.now, ..Default::default() },
    }
    system.rumble = state;
}

/// what Mario's new animation feels like
fn felt(name: &str) -> Option<Shake> {
    Some(match name {
        "HipDropLand" | "LandStiffen" => HARD,
        "Rolling" => ROLL,
        // out of one, and the animations between them, aren't another
        "DokanIn" | "DokanSideIn" | "DokanOut" | "DokanSideOut" | "DokanPlayerOut" | "DokanPlayerOutSide" => PIPE,
        _ if name.starts_with("Door") => DOOR,
        _ if name.contains("Trample") => STOMP,
        _ if name.contains("Damage") || name == "WallHit" => HURT,
        _ => return None,
    })
}

fn level(system: &mut System, state: &mut Rumble, block: u32, name: u32) {
    let name = called(system, name);
    if name != state.name {
        log::trace!("rumble: Mario does {name}");
        if let Some(shake) = felt(&name) {
            state.feel(shake);
        }
        // sliding down the pole is several of them, it's reached once
        if name.starts_with("GoalPole") && !state.name.starts_with("Goal") {
            state.feel(GOAL);
        }
        state.rolled = 0;
        state.name = name;
    }
    if state.name == "Rolling" {
        state.rolled += 1;
        if state.rolled % 14 == 0 {
            state.feel(ROLLING);
        }
    }
    if system.memory.mapping_at(block + SUIT).is_some() {
        let suit = system.memory.read32(block + SUIT);
        if suit == SMALL && state.suit.is_some_and(|before| before != SMALL) {
            state.feel(HURT);
        }
        state.suit = Some(suit);
    }
    let read = |system: &mut System, at: u32| [0, 4, 8].map(|i| f32::from_bits(system.memory.read32(at + i)));
    let mario = read(system, block);
    let (mut flags, mut bowsers, mut fires) = (Vec::new(), Vec::new(), Vec::new());
    for one in crate::pipes::actors(system) {
        let kind = system.memory.read32(one);
        if ![BOWSER, FIREBALL, CHECKPOINT].contains(&kind) || pointer(system, one + 0x14).is_none() {
            continue;
        }
        let Some(at) = crate::pipes::place(system, one) else { continue };
        let far = (0..3).map(|i| (at[i] - mario[i]).powi(2)).sum::<f32>().sqrt();
        match kind {
            CHECKPOINT => {
                let away = state.flags.iter().any(|&(flag, away)| flag == one && away);
                // reached once: no shaking each time he comes by again
                if away && far < 130.0 {
                    state.feel(FLAG);
                    flags.push((one, false));
                } else if state.flags.iter().any(|&(flag, _)| flag == one) {
                    flags.push((one, away));
                } else {
                    flags.push((one, far > 600.0));
                }
            }
            BOWSER => {
                let (high, fell, still) = state.bowsers.iter().find(|before| before.0 == one).map_or((at[1], 0.0, 0), |&(_, high, fell, still)| (high, fell, still));
                let fall = high - at[1];
                // the game doesn't move him in every picture, down is where he stays for a few
                bowsers.push(if fall.abs() >= 1.0 {
                    (one, at[1], fall, 0)
                } else if still < 4 {
                    (one, at[1], fell, still + 1)
                } else {
                    if fell > 8.0 && far < 3000.0 {
                        let much = 1.0 - far / 4000.0;
                        state.feel(shake((f32::from(QUAKE.big) * much) as u8, (f32::from(QUAKE.small) * much) as u8, QUAKE.ms));
                    }
                    (one, at[1], 0.0, 0)
                });
            }
            // one that isn't out lies in the middle of nowhere
            _ if at != [0.0; 3] && system.memory.read8(one + DEAD) == 0 => {
                if !state.fires.contains(&one) && far < 2000.0 {
                    state.feel(FIRE);
                }
                fires.push(one);
            }
            _ => {}
        }
    }
    (state.flags, state.bowsers, state.fires) = (flags, bowsers, fires);
}

/// where a thing says it's gone
const DEAD: u32 = 0x54;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stronger_one_is_felt() {
        let mut rumble = Rumble::default();
        rumble.feel(HURT);
        rumble.feel(ROLLING);
        assert_eq!(rumble.take(), Some(HURT));
        assert_eq!(rumble.take(), None);
    }

    #[test]
    fn walking_isnt_felt() {
        for name in ["Wait", "Run", "Jump", "Land", "GoalPole"] {
            assert_eq!(felt(name), None);
        }
        assert_eq!(felt("TrampleJump"), Some(STOMP));
    }
}
