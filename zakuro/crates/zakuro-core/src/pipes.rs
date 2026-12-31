//! Pipes the way Odyssey takes them: a ground pound over one goes straight in, a roll into one in a wall too.
//! The game lets Mario land, turns him round and sinks him slowly; here he keeps his speed and his pose and is gone.

use crate::odyssey::pointer;
use crate::System;
use zakuro_cpu::Bus;

const APPLICATION: u32 = 0x003E_23C4;
/// the table of the game's pipes
const PIPE: u32 = 0x003D_226C;
/// what a pipe does with Mario: he comes to it, he goes in, he comes out of the other one
const READY: u32 = 0x003F_270C;
const IN: u32 = 0x003F_2710;
const OUT: u32 = 0x003F_2714;
/// in a pipe: Mario, the pipe at the other end, steps left in which he stands on it, whether it's in a wall, whether it's only a way out
const MARIO: u32 = 0x60;
const OTHER: u32 = 0x64;
const TOUCH: u32 = 0xB4;
const SIDE: u32 = 0xB8;
const CLOSED: u32 = 0xBA;
/// how Mario is handed over to things that take him along
const BINDER: u32 = 0x003C_68F0;
const NOTE: u32 = 0x001B_46B0;
/// the game's function that sends something into its next phase
const PHASE: u32 = 0x0028_0610;
/// how high one is, how far from the middle a pound may be, and from how far up the next step reaches it
const TOP: f32 = 150.0;
/// how far from the place of one in a wall Mario stops
const RIM: f32 = 160.0;
/// how many steps the game may take to notice him there
const HOLD: u32 = 14;
const WIDE: f32 = 75.0;
const NEAR: f32 = 90.0;
/// Odyssey: 45 a frame down, 20 a frame rolling, out of sight at its foot, 40 frames from the opening to the change
const PLUNGE: f32 = 90.0;
const ROLL_IN: f32 = 40.0;
const DEEP: f32 = 150.0;
const STEPS: u32 = 19;
/// the table of the game's cannons Mario gets into, and what one does with him: he comes to its middle, he goes in, it turns
/// to where it shoots
const CANNON: u32 = 0x003C_7130;
const CANNON_READY: u32 = 0x003F_2834;
const CANNON_IN: u32 = 0x003F_2838;
const CANNON_TURNS: u32 = 0x003F_283C;
/// in a cannon: steps left in which he stands on it
const CANNON_TOUCH: u32 = 0x64;

#[derive(Debug, Clone, Default)]
pub struct Pipes {
    /// the pipe he's going into, and the steps so far
    inside: Option<(u32, u32)>,
    from: [f32; 3],
    /// where he was a step before
    last: [f32; 3],
    /// the pipe in a wall he's about to go into, whether he rolls, and the steps left for the game to notice
    near: Option<(u32, bool, u32)>,
    /// frames for which crouch is held for the player: the game asks for it
    crouch: u32,
}

impl Pipes {
    pub fn inside(&self) -> bool {
        self.inside.is_some()
    }

    pub fn crouch(&self) -> bool {
        self.crouch > 0
    }

    /// the animation to show over the game's, None when he isn't going in. Once a step, with the name of the move Mario
    /// is in and the one before
    pub fn step(&mut self, system: &mut System, page: u32, at: [f32; 3], before: &str, now: &str, [through, cannons]: [bool; 2]) -> Option<&'static str> {
        self.crouch = self.crouch.saturating_sub(1);
        if let Some((cannon, _)) = self.inside.filter(|&(one, _)| system.memory.mapping_at(one).is_some() && system.memory.read32(one) == CANNON) {
            return self.loads(system, page, cannon);
        }
        if cannons {
            if let Some(shows) = self.cannon(system, page, at, before, now) {
                return Some(shows);
            }
        }
        if !through && self.inside.is_none() {
            return None;
        }
        if let Some((pipe, steps)) = self.inside {
            if system.memory.mapping_at(pipe + CLOSED).is_none() || system.memory.read32(pipe) != PIPE {
                self.inside = None;
                return None;
            }
            let side = system.memory.read8(pipe + SIDE) != 0;
            // on his way out he's the game's again
            if !matches!(keeper(system, pipe), Some(READY | IN)) || steps > STEPS {
                self.inside = None;
                return None;
            }
            self.inside = Some((pipe, steps + 1));
            if steps == STEPS {
                // like the game at the end of its animation: out of sight, then to the other one
                if let Some(mario) = pointer(system, pipe + MARIO) {
                    call(system, mario, 0x6C, &[mario]);
                }
                phase(system, pipe, OUT);
                return Some(if side { "Rolling" } else { "HipDrop" });
            }
            self.place(system, page, pipe, steps + 1, side);
            return Some(if side { "Rolling" } else { "HipDrop" });
        }
        if let Some(shows) = self.beside(system, page, at, now) {
            return shows;
        }
        // the same under water, there the game calls it something else
        let pounds = matches!(now, "HipDrop" | "HipDropLand" | "SwimHipDrop" | "SwimHipDropLand");
        if matches!(now, "HipDrop" | "SwimHipDrop") {
            for pipe in pipes(system) {
                if system.memory.read8(pipe + SIDE) != 0 || system.memory.read8(pipe + CLOSED) != 0 || system.memory.read32(pipe + OTHER) == 0 {
                    continue;
                }
                let Some(place) = place(system, pipe) else { continue };
                let up = at[1] - place[1] - TOP;
                if (at[0] - place[0]).hypot(at[2] - place[2]) < WIDE && (-10.0..NEAR).contains(&up) {
                    log::debug!("pipes: pounding into {pipe:x}, {up:.0} over it");
                    system.memory.write32(pipe + TOUCH, 3);
                    self.crouch = 4;
                }
            }
        }
        if !pounds && now.starts_with("Dokan") && (before.starts_with("HipDrop") || before.starts_with("SwimHipDrop") || before == "Rolling") {
            let pipe = pipes(system).into_iter().find(|&pipe| system.memory.read32(pipe + MARIO) != 0 && keeper(system, pipe).is_some_and(|phase| phase == READY || phase == IN))?;
            let side = system.memory.read8(pipe + SIDE) != 0;
            log::debug!("pipes: in at once, {pipe:x}{}", if side { " in a wall" } else { "" });
            self.inside = Some((pipe, 1));
            self.from = at;
            self.crouch = 0;
            phase(system, pipe, IN);
            self.place(system, page, pipe, 1, side);
            return Some(if side { "Rolling" } else { "HipDrop" });
        }
        None
    }

    /// a pound over a cannon: the game is told that he crouches on it, and as soon as it takes him he goes on down
    fn cannon(&mut self, system: &mut System, page: u32, at: [f32; 3], before: &str, now: &str) -> Option<&'static str> {
        if self.inside.is_some() {
            return None;
        }
        if now == "HipDrop" {
            for cannon in cannons(system) {
                let Some(place) = place(system, cannon) else { continue };
                let up = at[1] - place[1] - TOP;
                if system.memory.read32(cannon + MARIO) == 0 && (at[0] - place[0]).hypot(at[2] - place[2]) < WIDE && (-10.0..NEAR).contains(&up) {
                    log::debug!("pipes: pounding into the cannon {cannon:x}, {up:.0} over it");
                    system.memory.write32(cannon + CANNON_TOUCH, 3);
                    self.crouch = 4;
                }
            }
        }
        if now.starts_with("Dokan") && before.starts_with("HipDrop") {
            let cannon = cannons(system).into_iter().find(|&one| system.memory.read32(one + MARIO) != 0 && matches!(keeper(system, one), Some(CANNON_READY | CANNON_IN)))?;
            log::debug!("pipes: in at once, the cannon {cannon:x}");
            self.inside = Some((cannon, 0));
            self.from = at;
            self.crouch = 0;
            return self.loads(system, page, cannon);
        }
        None
    }

    /// on his way down in a cannon
    fn loads(&mut self, system: &mut System, page: u32, cannon: u32) -> Option<&'static str> {
        let steps = self.inside.map_or(0, |(_, steps)| steps) + 1;
        if !matches!(keeper(system, cannon), Some(CANNON_READY | CANNON_IN)) || system.memory.read32(cannon + MARIO) == 0 || steps > STEPS {
            self.inside = None;
            return None;
        }
        self.inside = Some((cannon, steps));
        self.place(system, page, cannon, steps, false);
        // the game notes how he stands in the first step, the rest of that phase would only hold him at the rim
        if steps == 2 && keeper(system, cannon) == Some(CANNON_READY) {
            phase(system, cannon, CANNON_IN);
        }
        // he's in, like at the end of the game's animation
        if keeper(system, cannon) == Some(CANNON_IN) && steps as f32 * PLUNGE > DEEP + NEAR {
            if let Some(mario) = pointer(system, cannon + MARIO) {
                call(system, mario, 0x6C, &[mario]);
            }
            phase(system, cannon, CANNON_TURNS);
            self.inside = None;
        }
        Some("HipDrop")
    }

    /// a pipe in a wall: the game has him push against it and stand there for a moment, Odyssey takes him in as he comes
    fn beside(&mut self, system: &mut System, page: u32, at: [f32; 3], now: &str) -> Option<Option<&'static str>> {
        let last = std::mem::replace(&mut self.last, at);
        let went = (at[0] - last[0], at[2] - last[2]);
        let rolls = now == "Rolling" || now.starts_with("HeadSliding");
        if let Some((pipe, rolling, left)) = self.near {
            if system.memory.mapping_at(pipe + CLOSED).is_none() || system.memory.read32(pipe) != PIPE || left == 0 {
                self.near = None;
                return None;
            }
            self.near = Some((pipe, rolling, left - 1));
            if system.memory.read32(pipe + MARIO) != 0 && matches!(keeper(system, pipe), Some(READY | IN)) {
                log::debug!("pipes: in at once, {pipe:x} in a wall{}", if rolling { ", rolling" } else { "" });
                self.near = None;
                phase(system, pipe, IN);
                if rolling {
                    self.inside = Some((pipe, 1));
                    self.from = at;
                    self.place(system, page, pipe, 1, true);
                    return Some(Some("Rolling"));
                }
                return Some(None);
            }
            system.memory.write32(pipe + TOUCH, 3);
            take(system, pipe);
            return Some(rolling.then_some("Rolling"));
        }
        if !(rolls || ["Move", "Run", "Walk", "Dash"].iter().any(|own| now.starts_with(own))) || went.0.hypot(went.1) > 200.0 {
            return None;
        }
        for pipe in pipes(system) {
            if system.memory.read8(pipe + SIDE) == 0 || system.memory.read8(pipe + CLOSED) != 0 || system.memory.read32(pipe + OTHER) == 0 || system.memory.read32(pipe + MARIO) != 0 {
                continue;
            }
            let (Some(place), Some(pose)) = (place(system, pipe), pointer(system, pipe + 0x14)) else { continue };
            let [x, y, z, w] = [0x10, 0x14, 0x18, 0x1C].map(|o| f32::from_bits(system.memory.read32(pose + o)));
            let front = (2.0 * (x * z + w * y), 1.0 - 2.0 * (x * x + y * y));
            let from = (at[0] - place[0], at[2] - place[2]);
            let (ahead, across) = (from.0 * front.0 + from.1 * front.1, from.0 * front.1 - from.1 * front.0);
            let comes = -(went.0 * front.0 + went.1 * front.1);
            // up to its rim with the next step, and straight at it
            if (90.0..RIM + comes.clamp(0.0, 60.0) + 12.0).contains(&ahead) && across.abs() < 70.0 && (at[1] - place[1]).abs() < 60.0 && comes > 6.0 && comes > went.0.hypot(went.1) * 0.7 {
                log::debug!("pipes: comes to {pipe:x} in a wall, {ahead:.0} off, {comes:.0} a step, {now}");
                system.memory.write32(pipe + TOUCH, 3);
                self.near = Some((pipe, rolls, HOLD));
                take(system, pipe);
                return Some(rolls.then_some("Rolling"));
            }
        }
        None
    }

    /// puts him where he is after so many steps of going in
    fn place(&self, system: &mut System, page: u32, pipe: u32, steps: u32, side: bool) {
        let (Some(mario), Some(place)) = (pointer(system, pipe + MARIO), place(system, pipe)) else { return };
        let to = if side {
            let (x, z) = (place[0] - self.from[0], place[2] - self.from[2]);
            let far = x.hypot(z).max(0.01);
            let on = (ROLL_IN * steps as f32).min(far + 60.0);
            [self.from[0] + x / far * on, self.from[1], self.from[2] + z / far * on]
        } else {
            let start = self.from[1].min(place[1] + TOP + NEAR);
            [place[0], (start - PLUNGE * steps as f32).max(place[1] + TOP - DEEP), place[2]]
        };
        for (i, v) in to.iter().enumerate() {
            system.memory.write32(page + 0x80 + i as u32 * 4, v.to_bits());
        }
        call(system, mario, 8, &[mario, page + 0x80]);
    }
}

/// one of the functions something in the game brings along
fn call(system: &mut System, one: u32, which: u32, with: &[u32]) {
    let table = system.memory.read32(one);
    if system.memory.mapping_at(table + which).is_some() {
        let function = system.memory.read32(table + which);
        if let Err(error) = system.call_guest(function, with, 200_000) {
            log::warn!("pipes: {error}");
        }
    }
}

/// has the game's own binder ask the pipe for Mario, as if he had pushed against it long enough
fn take(system: &mut System, pipe: u32) -> Option<()> {
    if system.memory.read32(NOTE) != 0xE590_2004 {
        return None;
    }
    let (application, sensors) = (pointer(system, APPLICATION)?, pointer(system, pipe + 0x30)?);
    let actor = pointer(system, application + 0x5C)?;
    let player = pointer(system, actor + 0x74)?;
    let sensor = (sensors..sensors + 0x100).step_by(4).find(|&one| system.memory.read32(one + 0x28) == pipe)?;
    let binder = (player..player + 0x400).step_by(4).find_map(|at| {
        pointer(system, at).filter(|&one| system.memory.mapping_at(one + 0x9C).is_some() && system.memory.read32(one) == BINDER)
    });
    let Some(binder) = binder else {
        log::warn!("pipes: no binder");
        return None;
    };
    let list = pointer(system, binder + 0x28)?;
    // the game's next step finds it there and does the rest
    if let Err(error) = system.call_guest(NOTE, &[list, sensor], 200_000) {
        log::warn!("pipes: {error}");
    }
    Some(())
}

fn phase(system: &mut System, pipe: u32, to: u32) {
    // only when it looks like it
    if system.memory.read32(PHASE) == 0xE92D_4010 {
        if let Err(error) = system.call_guest(PHASE, &[pipe, to], 200_000) {
            log::warn!("pipes: {error}");
        }
    }
}

fn keeper(system: &mut System, pipe: u32) -> Option<u32> {
    let keeper = pointer(system, pipe + 0x2C)?;
    Some(match system.memory.read32(keeper + 8) {
        0 => system.memory.read32(keeper + 4),
        next => next,
    })
}

pub(crate) fn place(system: &mut System, one: u32) -> Option<[f32; 3]> {
    let pose = pointer(system, one + 0x14)?;
    Some([4, 8, 12].map(|o| f32::from_bits(system.memory.read32(pose + o))))
}

/// everything in the level that moves or does something
pub(crate) fn actors(system: &mut System) -> Vec<u32> {
    let list = |system: &mut System| {
        let application = pointer(system, APPLICATION)?;
        let scene = pointer(system, application + 0x54)?;
        let actors = pointer(system, scene + 0x3C)?;
        system.memory.mapping_at(actors + 0x10)?;
        Some((system.memory.read32(actors + 0xC).min(0x600), pointer(system, actors + 0x10)?))
    };
    let Some((count, at)) = list(system) else { return Vec::new() };
    let mut found = Vec::new();
    for i in 0..count {
        if let Some(one) = pointer(system, at + i * 4) {
            found.push(one);
        }
    }
    found
}

/// the cannons of the level
fn cannons(system: &mut System) -> Vec<u32> {
    let mut all = actors(system);
    all.retain(|&one| system.memory.read32(one) == CANNON && system.memory.read8(one + 0x54) == 0);
    all
}

/// the pipes of the level
fn pipes(system: &mut System) -> Vec<u32> {
    let mut all = actors(system);
    all.retain(|&one| system.memory.read32(one) == PIPE && system.memory.read8(one + 0x54) == 0);
    all
}
