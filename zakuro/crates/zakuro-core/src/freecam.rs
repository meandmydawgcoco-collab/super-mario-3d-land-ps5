//! A free camera for Super Mario 3D Land (European build), like Odyssey's: the right stick turns it around Mario. An option,
//! off by default. Every camera of the game is an object saying where it stands and what it looks at, worked out by its own
//! `calc`. While this is on, the current one's table of functions is a copy whose `calc` is the game's empty one, and position
//! and target come from here. All the game does w/ them stays: easing from camera to camera, shaking, which way the stick runs.

use crate::System;
use crate::clip;
use crate::memory::{MemoryRegion, MemoryState, Permission};
use crate::odyssey;
use crate::walls::Walls;
use zakuro_common::memory_map::{FCRAM_PADDR, PAGE_SIZE};
use zakuro_cpu::Bus;

/// the camera classes' tables of functions, and the function that does nothing where a class has no `calc`
const TABLES: std::ops::Range<u32> = 0x003C_0000..0x003E_0000;
const EMPTY: u32 = 0x0012_A6C0;
const DIRECTOR: u32 = 0x003C_8BC0;
/// the functions in a table, and which of them is `calc`
const FUNCTIONS: u32 = 8;
const CALC: u32 = 6;
/// Odyssey's camera looks a little over Mario's middle
const LOOK_AT: f32 = 130.0;
/// a full push turns this much a frame, radians
const TURN: f32 = 0.05;
const TILT: f32 = 0.032;
const TILT_LOW: f32 = -0.15;
const TILT_HIGH: f32 = 1.15;
const NEAR: f32 = 750.0;
const FAR: f32 = 1300.0;
/// how far things stay there while it's on, the game's own cameras show 2000
const SIGHT: f32 = 20000.0;
/// how far in front of a wall it stands
const MARGIN: f32 = 60.0;
/// between walls it can't be nearer than this, w/ this much room it stays as it is, and looks this far to its sides
const CLOSEST: f32 = 120.0;
const ENOUGH: f32 = 420.0;
const SIDE: f32 = 70.0;
/// going up over him: radians a step and how many
const RISE: f32 = 0.2;
const RISES: u32 = 5;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Off,
    /// starts from the level's own view and stays how the stick leaves it
    Free,
    /// swings behind Mario by itself when the stick's let go
    Behind,
}

#[derive(Debug, Clone, Default)]
pub struct FreeCamera {
    pub mode: Mode,
    /// the copied table's place, to the game
    pub(crate) room: u32,
    /// the camera taken over and its own table
    pub(crate) taken: Option<(u32, u32)>,
    /// things far away are shown too
    sees_far: bool,
    yaw: f32,
    /// how far it went up for want of room
    lifted: f32,
    tilt: f32,
    distance: f32,
    /// how fast it's turning, eases in and out
    turning: [f32; 2],
    /// what it looks at
    target: [f32; 3],
    /// frames since the stick was touched
    rest: u32,
    seen: String,
    /// frames a camera for playing has been there
    waited: u32,
    walls: Walls,
    /// how much of its distance walls leave it, eased
    room_left: Option<f32>,
    /// how much higher than the game has it the level's own camera is held, for Odyssey's high jumps
    lift: f32,
}

/// where the copied table's page has the lift: what's in the camera now, what's wanted, the game's `calc`, then the code
const LIFT: u32 = 0x20;
const LIFTING: u32 = 0x40;
/// takes the last lift off position and target, lets the game work them out, puts the new one on
const LIFTED: [u32; 22] = [
    0xE92D_4010, 0xE1A0_4000, 0xE24F_C030, 0xED9C_0A00, 0xEDD0_0A06, 0xEE70_0AC0, 0xEDC0_0A06, 0xEDD0_0A09, 0xEE70_0AC0, 0xEDC0_0A09, 0xE59C_C008,
    0xE12F_FF3C, 0xE24F_1058, 0xED91_0A01, 0xED81_0A00, 0xEDD4_0A06, 0xEE70_0A80, 0xEDC4_0A06, 0xEDD4_0A09, 0xEE70_0A80, 0xEDC4_0A09, 0xE8BD_8010,
];
/// how far over the middle of the picture Mario's cap may get, for each unit he's away
const HEADROOM: f32 = 0.27;

/// the game's camera stays the game's, but goes up with Mario when he'd leave the picture at the top
fn lift(system: &mut System, state: &mut FreeCamera) -> Option<()> {
    let actor = odyssey::actor(system)?;
    let (block, ..) = odyssey::player(system)?;
    let camera = current(system, actor)?;
    if state.taken.is_none_or(|(taken, _)| taken != camera) {
        give_back(system, state);
        let table = system.memory.read32(camera);
        if !TABLES.contains(&table) {
            return None;
        }
        let name = system.memory.read32(camera + 4);
        let name = if mapped(system, name & !3) { system.memory.read_cstring(name, 64) } else { String::new() };
        let calc = system.memory.read32(table + 4 * CALC);
        if !playing(&name) || system.memory.read32(table + 4 * (FUNCTIONS - 1)) >> 20 == 0 || calc == EMPTY {
            return None;
        }
        copy(system, state, table)?;
        for (i, word) in [0, 0, calc].into_iter().enumerate() {
            system.memory.write32(state.room + LIFT + 4 * i as u32, word);
        }
        for (i, word) in LIFTED.into_iter().enumerate() {
            system.memory.write32(state.room + LIFTING + 4 * i as u32, word);
        }
        system.memory.write32(state.room + 4 * CALC, state.room + LIFTING);
        system.memory.write32(camera, state.room);
        state.taken = Some((camera, table));
        state.lift = 0.0;
    }
    let (from, to, mario) = (read(system, camera + 0x14), read(system, camera + 0x20), read(system, block));
    let on = f32::from_bits(system.memory.read32(state.room + LIFT));
    let ahead: [f32; 3] = std::array::from_fn(|i| to[i] - from[i]);
    let flat = ahead[0].hypot(ahead[2]);
    let long = flat.hypot(ahead[1]);
    let goal = if flat > 1.0 && long < 20000.0 {
        // his cap from where the game has the camera: along its view and over it
        let cap = [mario[0] - from[0], mario[1] + 170.0 - (from[1] - on), mario[2] - from[2]];
        let ground = (cap[0] * ahead[0] + cap[2] * ahead[2]) / flat;
        let (along, over) = ((ground * flat + cap[1] * ahead[1]) / long, (cap[1] * flat - ground * ahead[1]) / long);
        log::trace!("free camera: cap {along:.0} ahead, {over:.0} over the middle, lift {on:.0}");
        ((over - along.max(0.0) * HEADROOM) * long / flat).clamp(0.0, 3000.0)
    } else {
        0.0
    };
    // up with him, down again gently
    state.lift += (goal - state.lift) * if goal > state.lift { 0.3 } else { 0.1 };
    if state.lift < 0.5 {
        state.lift = 0.0;
    }
    system.memory.write32(state.room + LIFT + 4, state.lift.to_bits());
    Some(())
}

fn read(system: &mut System, at: u32) -> [f32; 3] {
    [0, 4, 8].map(|o| f32::from_bits(system.memory.read32(at + o)))
}

fn write(system: &mut System, at: u32, v: [f32; 3]) {
    for (i, v) in v.iter().enumerate() {
        system.memory.write32(at + 4 * i as u32, v.to_bits());
    }
}

fn mapped(system: &System, at: u32) -> bool {
    at & 3 == 0 && at >= 0x0010_0000 && system.memory.mapping_at(at).is_some()
}

/// the camera the game's looking through now
fn current(system: &mut System, actor: u32) -> Option<u32> {
    let view = system.memory.read32(actor + 0x84);
    let director = view.wrapping_sub(0x9C);
    if !mapped(system, view) || !mapped(system, director) || system.memory.read32(director) != DIRECTOR {
        return None;
    }
    let mut at = director + 0x24;
    for next in [0, 4, 0] {
        at = system.memory.read32(at).wrapping_add(next);
        mapped(system, at).then_some(())?;
    }
    Some(at)
}

/// which way the game's camera looks, along the ground
pub(crate) fn looking(system: &mut System, actor: u32) -> Option<(f32, f32)> {
    let camera = current(system, actor)?;
    let (from, to) = (read(system, camera + 0x14), read(system, camera + 0x20));
    let (x, z) = (to[0] - from[0], to[2] - from[2]);
    let long = x.hypot(z);
    (long > 1.0).then(|| (x / long, z / long))
}

/// cameras for playing, not the ones of starts, goals and scenes: those end when their own work is done
fn playing(name: &str) -> bool {
    matches!(name, "Parallel" | "RailTower" | "ParallelVersus" | "ParallelTarget" | "TowerTarget" | "Follow")
}

fn give_back(system: &mut System, state: &mut FreeCamera) {
    if let Some((camera, table)) = state.taken.take() {
        if mapped(system, camera) && system.memory.read32(camera) == state.room {
            system.memory.write32(camera, table);
            let on = f32::from_bits(system.memory.read32(state.room + LIFT));
            if system.memory.read32(state.room + 4 * CALC) == state.room + LIFTING && on != 0.0 {
                for at in [camera + 0x18, camera + 0x24] {
                    let high = f32::from_bits(system.memory.read32(at));
                    system.memory.write32(at, (high - on).to_bits());
                }
            }
        }
    }
}

/// after a saved state: a camera taken over in it is the game's again, and taken over anew from where it stands if wanted
pub(crate) fn loaded(system: &mut System, room: u32, taken: Option<(u32, u32)>) {
    let mut state = FreeCamera { mode: system.freecam.mode, room, taken, sees_far: true, ..Default::default() };
    give_back(system, &mut state);
    system.freecam = state;
}

/// a copy of a camera's table w/ nothing for `calc`
fn copy(system: &mut System, state: &mut FreeCamera, table: u32) -> Option<()> {
    if state.room == 0 || !mapped(system, state.room) {
        let block = system.memory.phys.allocate_top(MemoryRegion::System, PAGE_SIZE)?;
        state.room = system.kernel.linear_base + (block.addr - FCRAM_PADDR);
        system.memory.map(state.room, block.addr, PAGE_SIZE, Permission::RW, MemoryState::Continuous);
    }
    for i in 0..FUNCTIONS {
        let function = if i == CALC { EMPTY } else { system.memory.read32(table + 4 * i) };
        system.memory.write32(state.room + 4 * i, function);
    }
    Some(())
}

/// the shortest way from one direction to another
fn between(from: f32, to: f32) -> f32 {
    (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// once a frame, after the game's own
pub fn run(system: &mut System) {
    let far = system.freecam.taken.filter(|_| system.freecam.mode != Mode::Off).map(|_| SIGHT);
    if far.is_some() || system.freecam.sees_far {
        clip::run(system, far);
        system.freecam.sees_far = far.is_some();
    }
    let lifts = system.freecam.mode == Mode::Off && system.odyssey.enabled;
    if system.freecam.mode == Mode::Off && !lifts && system.freecam.taken.is_none() {
        return;
    }
    let mut state = std::mem::take(&mut system.freecam);
    // from one way of doing it to the other the game gets it back in between
    if state.taken.is_some() && lifts != (system.memory.read32(state.room + 4 * CALC) == state.room + LIFTING) {
        give_back(system, &mut state);
    }
    if lifts {
        if lift(system, &mut state).is_none() {
            give_back(system, &mut state);
        }
        system.freecam = state;
        return;
    }
    if state.mode == Mode::Off || follow(system, &mut state).is_none() {
        give_back(system, &mut state);
    }
    // the next level starts from its own view
    if state.mode == Mode::Off || odyssey::actor(system).is_none() {
        state = FreeCamera { mode: state.mode, room: state.room, seen: state.seen, sees_far: state.sees_far, ..Default::default() };
    }
    system.freecam = state;
}

fn length(v: [f32; 3]) -> f32 {
    v.iter().map(|v| v * v).sum::<f32>().sqrt().max(1.0)
}

impl FreeCamera {
    /// from what it looks at to where it would stand, tilted like that and w/o any walls
    fn away(&self, tilt: f32) -> [f32; 3] {
        let (sin, cos) = self.yaw.sin_cos();
        let (high, flat) = tilt.min(TILT_HIGH + 0.2).sin_cos();
        // lower down it comes nearer, like Odyssey's
        let distance = self.distance * (1.0 + (tilt - 0.35).clamp(-0.5, 0.5) * 0.4);
        let mut away = [sin * flat * distance, high * distance, cos * flat * distance];
        // not under the floor Mario stands on: it comes in along the ground instead
        let floor = 45.0 - LOOK_AT;
        if away[1] < floor {
            let near = (floor / away[1]).max(0.35);
            away = away.map(|v| v * near);
            away[1] = away[1].max(floor);
        }
        away
    }

    /// how much of that way is free, w/ some room to its sides too
    fn room(&mut self, system: &mut System, collider: u32, away: [f32; 3]) -> f32 {
        let long = length(away);
        let (sin, cos) = self.yaw.sin_cos();
        let mut free = 1.0f32;
        for side in [0.0, -SIDE, SIDE] {
            let to = [away[0] + cos * side, away[1], away[2] - sin * side].map(|v| v * (1.0 + MARGIN / long));
            free = free.min(self.walls.free(system, collider, self.target, to));
        }
        if free < 1.0 { (free * (1.0 + MARGIN / long) - MARGIN / long).max(0.0) } else { 1.0 }
    }
}

fn follow(system: &mut System, state: &mut FreeCamera) -> Option<()> {
    let actor = odyssey::actor(system)?;
    let (block, ground, _) = odyssey::player(system)?;
    let camera = current(system, actor)?;
    let mut table = system.memory.read32(camera);
    if state.taken.is_none_or(|(taken, _)| taken != camera) {
        give_back(system, state);
        if !TABLES.contains(&table) {
            return None;
        }
        let name = system.memory.read32(camera + 4);
        let name = if mapped(system, name & !3) { system.memory.read_cstring(name, 64) } else { String::new() };
        if name != state.seen {
            log::info!("free camera: {name:?}, a {table:06X}");
            state.seen.clone_from(&name);
        }
        if !playing(&name) || system.memory.read32(table + 4 * (FUNCTIONS - 1)) >> 20 == 0 {
            state.waited = 0;
            return None;
        }
        // the first one needs a moment to know where it stands
        state.waited += 1;
        if state.distance == 0.0 && state.waited < 20 {
            return None;
        }
        copy(system, state, table)?;
        // on from where this one stood
        let (from, to) = (read(system, camera + 0x14), read(system, camera + 0x20));
        let away: [f32; 3] = std::array::from_fn(|i| from[i] - to[i]);
        let flat = away[0].hypot(away[2]);
        let long = flat.hypot(away[1]);
        if !(1.0..20000.0).contains(&long) {
            return None;
        }
        if state.distance == 0.0 {
            state.yaw = away[0].atan2(away[2]);
            state.tilt = away[1].atan2(flat).clamp(TILT_LOW, TILT_HIGH);
            state.distance = long.clamp(NEAR, FAR);
            state.target = to;
        }
        system.memory.write32(camera, state.room);
        state.taken = Some((camera, table));
    } else {
        table = state.taken?.1;
    }
    let _ = table;
    let input = system.services.hid.input;
    let mario = read(system, block);
    let speed = read(system, block + 0x24);
    let grounded = system.memory.read8(ground) == 1;
    // a stick at rest is never quite still; pushed further it turns more than twice as fast
    let axis = |v: f32| if v.abs() < 0.15 { 0.0 } else { ((v.abs() - 0.15) / 0.85).min(1.0).powf(1.5) * v.signum() };
    let push = [axis(input.c_stick_x), axis(input.c_stick_y)];
    for (turning, goal) in state.turning.iter_mut().zip([-push[0] * TURN, -push[1] * TILT]) {
        *turning += (goal - *turning) * 0.25;
    }
    state.rest = if push == [0.0; 2] { state.rest.saturating_add(1) } else { 0 };
    state.yaw += state.turning[0];
    state.tilt = (state.tilt + state.turning[1]).clamp(TILT_LOW, TILT_HIGH);
    let running = speed[0].hypot(speed[2]);
    if state.mode == Mode::Behind && state.rest > 30 && running > 4.0 {
        // behind his back, slower the more he runs toward the camera: that way is how one looks back
        let behind = (-speed[0]).atan2(-speed[2]);
        let off = between(state.yaw, behind);
        let ease = (off.abs() / 2.0).cos().max(0.0) * (running / 28.0).min(1.0);
        state.yaw += off * 0.02 * ease;
    }
    // along w/ Mario at once, up and down gently so jumps don't rock the picture, unless he leaves it
    let goal = [mario[0], mario[1] + LOOK_AT, mario[2]];
    let far = (0..3).any(|i| (goal[i] - state.target[i]).abs() > 2500.0);
    if far {
        state.target = goal;
    }
    for i in [0, 2] {
        state.target[i] += (goal[i] - state.target[i]) * 0.3;
    }
    let up = goal[1] - state.target[1];
    let pace = if grounded { 0.12 } else if up < 0.0 || up > 250.0 { 0.1 } else { 0.02 };
    state.target[1] += up * pace;
    let player = system.memory.read32(actor + 0x74);
    let collider = system.memory.read32(player + 8);
    // no room behind him: it goes up over him until there is, as far as needed, and slowly down again
    let mut best = (0, 0.0);
    for up in 0..RISES {
        let away = state.away(state.tilt + up as f32 * RISE);
        let room = state.room(system, collider, away) * length(away);
        if room > best.1 + 40.0 {
            best = (up, room);
        }
        if room >= ENOUGH.min(length(away)) {
            break;
        }
    }
    let goal = best.0 as f32 * RISE;
    state.lifted += (goal - state.lifted) * if goal > state.lifted { 0.15 } else { 0.04 };
    let away = state.away(state.tilt + state.lifted);
    // a wall between: in front of it at once, and back out slowly
    let goal = state.room(system, collider, away).max(CLOSEST / length(away)).min(1.0);
    let left = state.room_left.unwrap_or(goal);
    let left = left + (goal - left) * if goal < left { 0.35 } else { 0.06 };
    state.room_left = Some(left);
    let from: [f32; 3] = std::array::from_fn(|i| state.target[i] + away[i] * left);
    write(system, camera + 0x14, from);
    write(system, camera + 0x20, state.target);
    write(system, camera + 0x2C, [0.0, 1.0, 0.0]);
    Some(())
}
