//! A free camera for Super Mario 3D Land (European build), like Odyssey's: the right stick turns it around Mario. An option,
//! off by default. Every camera of the game is an object saying where it stands and what it looks at, worked out by its own
//! `calc`. While this is on, the current one's table of functions is a copy whose `calc` is the game's empty one, and position
//! and target come from here. All the game does w/ them stays: easing from camera to camera, shaking, which way the stick runs.

use crate::System;
use crate::clip;
use crate::memory::{MemoryRegion, MemoryState, Permission};
use crate::odyssey;
use crate::services::hid::{InputState, PadState};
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
/// with a boss in the room, and over it
const FAR_FIGHT: f32 = 1800.0;
const FIGHT_TILT: (f32, f32) = (0.45, 0.75);
const ABOVE: f32 = 1.12;
/// nothing moves Mario this far in a frame but the game itself, to another place
const JUMPED: f32 = 2000.0;
/// how far up or down he gets from the middle of the picture
const LAG: f32 = 420.0;
/// what a camera sees from top to bottom, in degrees: most of them 45, some in the clouds 10. In the camera, where that is
pub(crate) const ANGLE: u32 = 0x3C;
pub(crate) const USUAL: f32 = 45.0;
/// ten seconds: narrow paths of clouds are run along sideways, a camera turning behind him would lead him off them
const SETTLE: u32 = 600;
/// how far things stay there while it's on, the game's own cameras show 2000
const SIGHT: f32 = 20000.0;
/// how far in front of a wall it stands
const MARGIN: f32 = 60.0;
/// between walls it can't be nearer than this, w/ this much room it stays as it is, and looks this far to its sides
const CLOSEST: f32 = 260.0;
const ENOUGH: f32 = 420.0;
const SIDE: f32 = 70.0;
/// going up over him: radians a step and how many
const RISE: f32 = 0.2;
const RISES: u32 = 5;
/// frames something has to be in the way before it looks for another side
const TIGHT: u32 = 12;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Off,
    /// starts from the level's own view and stays how the stick leaves it
    Free,
    /// swings behind Mario by itself when the stick's let go
    Behind,
}

/// the camera where a boss is fought
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Boss {
    /// like everywhere else, but as far away as the game's own
    #[default]
    Same,
    /// from high up, so all around Mario is in the picture
    Above,
    /// the game's own
    Own,
}

#[derive(Debug, Clone, Default)]
pub struct FreeCamera {
    pub mode: Mode,
    pub boss: Boss,
    /// levels that scroll by themselves don't: the camera goes along w/ Mario there too
    pub waits: bool,
    /// a click of the left stick shows the level through Mario's eyes, like in Odyssey
    pub first_person: bool,
    /// that click, held now, and a frame before
    pub click: bool,
    clicked: bool,
    eyes: Option<Eyes>,
    /// frames till a level may take a life again for him not being in the picture
    unseen: u32,
    /// where the game has the angle the camera sees, and what it was before that view
    angle: Option<(u32, f32)>,
    /// how far it should be, it gets there gently
    wide: f32,
    /// the copied table's place, to the game
    pub(crate) room: u32,
    /// the camera taken over and its own table
    pub(crate) taken: Option<(u32, u32)>,
    /// things far away are shown too
    /// the large parts that count as larger: what they had and have by their record
    pub(crate) grown: std::collections::HashMap<u32, (u32, u32)>,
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
    /// a boss is in the picture
    fight: bool,
    /// frames since the stick was touched
    rest: u32,
    seen: String,
    /// frames a camera for playing has been there
    waited: u32,
    /// where Mario was a frame ago
    mario: Option<[f32; 3]>,
    /// the game put him somewhere else: that many steps on the ground until it swings behind him again, or a touch of the stick
    settling: u32,
    /// how much further off it stands, for a camera that sees a narrower angle
    lens: f32,
    walls: Walls,
    /// how much of its distance walls leave it, eased
    room_left: Option<f32>,
    /// steps it still counts as flying w/ a Propeller Box on: a moment longer than he does
    flies: u32,
    /// for how long something has been close behind it, and the side it swings to for that
    tight: u32,
    swing: Option<f32>,
    /// how much higher than the game has it the level's own camera is held, for Odyssey's high jumps
    lift: f32,
    show: Option<Show>,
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
        let name = named(system, camera);
        let calc = system.memory.read32(table + 4 * CALC);
        if !(playing(&name) || state.waits && name == SCROLLS || system.dots.has_him()) || system.memory.read32(table + 4 * (FUNCTIONS - 1)) >> 20 == 0 || calc == EMPTY {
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
pub(crate) fn current(system: &mut System, actor: u32) -> Option<u32> {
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

/// through his eyes: how fast it turns, how far up and down, the frames to get there, and how high they are
const LOOKS: (f32, f32, f32) = (0.04, 0.03, 1.2);
const LOOKS_IN: f32 = 14.0;
const EYES: f32 = 120.0;
const WIDE_EYES: f32 = 48.0;

/// the ones that stand still in a room, theirs until the player turns the stick
fn still(name: &str) -> bool {
    matches!(name, "FixAll" | "FixAllSpot" | "FixPos" | "FixPosSpot")
}

/// the one of the levels that scroll by themselves
const SCROLLS: &str = "Rail";

/// the ones that also keep somebody else in the picture
fn fighting(name: &str) -> bool {
    matches!(name, "ParallelVersus" | "ParallelTarget" | "TowerTarget")
}

fn named(system: &mut System, camera: u32) -> String {
    let name = system.memory.read32(camera + 4);
    if mapped(system, name & !3) { system.memory.read_cstring(name, 64) } else { String::new() }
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
    let mut state = FreeCamera { mode: system.freecam.mode, boss: system.freecam.boss, room, taken, sees_far: true, ..Default::default() };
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

/// he shows a moon he got: from in front of him and nearer, like Odyssey's
const SHOW_FAR: f32 = 640.0;
const SHOW_TILT: f32 = 0.12;
/// frames to there and back again
const SHOW_IN: f32 = 24.0;

/// the picture where he shows a moon: his view when it began, how far it is on its way there, and where it goes
#[derive(Debug, Clone, Copy)]
struct Show {
    from: [f32; 3],
    target: [f32; 3],
    way: f32,
    to: Option<([f32; 3], [f32; 3])>,
}

/// true while it's at it
fn show(system: &mut System, state: &mut FreeCamera) -> Option<bool> {
    let wins = system.odyssey.wins().is_some();
    if !wins && state.show.is_none() {
        return Some(false);
    }
    let actor = odyssey::actor(system)?;
    let (block, _, _) = odyssey::player(system)?;
    let camera = current(system, actor)?;
    if state.show.is_none() || state.taken.is_none_or(|(taken, _)| taken != camera) {
        if state.show.is_some() {
            // another camera of the game's: that one's turn
            state.show = None;
            return Some(false);
        }
        give_back(system, state);
        let table = system.memory.read32(camera);
        if !TABLES.contains(&table) {
            return Some(false);
        }
        copy(system, state, table)?;
        system.memory.write32(camera, state.room);
        state.taken = Some((camera, table));
        let (from, target) = (read(system, camera + 0x14), read(system, camera + 0x20));
        let mario = read(system, block);
        let to = [mario[0], mario[1] + LOOK_AT + 25.0, mario[2]];
        let angle = system.memory.read32(camera + ANGLE);
        let angle = if mapped(system, angle) { f32::from_bits(system.memory.read32(angle)) } else { USUAL };
        let lens = if (5.0..=90.0).contains(&angle) { (USUAL.to_radians() / 2.0).tan() / (angle.to_radians() / 2.0).tan() } else { 1.0 };
        let way = [from[0] - target[0], from[2] - target[2]];
        let flat = way[0].hypot(way[1]).max(1.0);
        let far = SHOW_FAR * lens;
        let player = system.memory.read32(actor + 0x74);
        let collider = system.memory.read32(player + 8);
        let yaw = way[0].atan2(way[1]);
        // from where it is, or the nearest side there's room on
        let mut best = (0.0f32, [0.0f32; 3]);
        for turn in [0.0f32, 40.0, -40.0, 80.0, -80.0, 120.0, -120.0, 160.0, -160.0] {
            let yaw = yaw + if flat > 1.0 { turn.to_radians() } else { 0.0 };
            let away = [yaw.sin() * SHOW_TILT.cos() * far, SHOW_TILT.sin() * far, yaw.cos() * SHOW_TILT.cos() * far];
            let free = state.walls.free(system, collider, to, away.map(|v| v * (1.0 + MARGIN / far))).min(1.0);
            if free > best.0 + 0.1 {
                best = (free, away);
            }
            if best.0 >= 0.95 {
                break;
            }
        }
        // nowhere, or a good look at him already: he does it where he is
        let now = length(std::array::from_fn(|i| from[i] - to[i]));
        let to = (!(now <= far && now > far * 0.55) && best.0 > 0.45).then(|| (std::array::from_fn(|i| to[i] + best.1[i] * best.0), to));
        state.show = Some(Show { from, target, way: 0.0, to });
    }
    let mut show = state.show?;
    show.way = (show.way + if wins { 1.0 / SHOW_IN } else { -1.0 / SHOW_IN }).clamp(0.0, 1.0);
    let ease = show.way * show.way * (3.0 - 2.0 * show.way);
    if let Some((from, target)) = show.to {
        let part = |a: [f32; 3], b: [f32; 3]| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * ease);
        write(system, camera + 0x14, part(show.from, from));
        write(system, camera + 0x20, part(show.target, target));
        write(system, camera + 0x2C, [0.0, 1.0, 0.0]);
    }
    state.show = (wins || show.way > 0.0).then_some(show);
    if state.show.is_none() {
        give_back(system, state);
    }
    Some(true)
}

/// how much from above it looks along a wire
const WIRE_TILT: f32 = 0.42;

/// once a frame, after the game's own
pub fn run(system: &mut System) {
    if system.odyssey.wins().is_some() || system.freecam.show.is_some() {
        let mut state = std::mem::take(&mut system.freecam);
        let shows = show(system, &mut state);
        if shows.is_none() {
            state.show = None;
        }
        system.freecam = state;
        if shows == Some(true) {
            return;
        }
    }
    let fight = system.freecam.boss != Boss::Same && odyssey::actor(system).and_then(|actor| current(system, actor)).is_some_and(|camera| fighting(&named(system, camera)));
    let scrolls = system.freecam.waits && odyssey::actor(system).and_then(|actor| current(system, actor)).is_some_and(|camera| named(system, camera) == SCROLLS);
    let mode = match system.freecam.boss {
        _ if system.freecam.eyes.is_some() && system.freecam.mode == Mode::Off => Mode::Free,
        _ if scrolls && system.freecam.mode == Mode::Off => Mode::Free,
        // no camera of the game's keeps up w/ a spark
        _ if system.wired().is_some() && system.freecam.mode == Mode::Off => Mode::Free,
        Boss::Above if fight => if system.freecam.mode == Mode::Off { Mode::Free } else { system.freecam.mode },
        Boss::Own if fight => Mode::Off,
        _ => system.freecam.mode,
    };
    let far = system.freecam.taken.filter(|_| mode != Mode::Off).map(|_| SIGHT);
    if far.is_some() || system.freecam.sees_far {
        clip::run(system, far);
        system.freecam.sees_far = far.is_some();
    }
    let lifts = mode == Mode::Off && system.odyssey.enabled;
    if mode == Mode::Off && !lifts && system.freecam.taken.is_none() {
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
    if mode == Mode::Off || follow(system, &mut state).is_none() {
        give_back(system, &mut state);
    }
    eyes(system, &mut state);
    // the next level starts from its own view
    if mode == Mode::Off || odyssey::actor(system).is_none() {
        state = FreeCamera { waits: state.waits, first_person: state.first_person, angle: state.angle, click: state.click, clicked: state.clicked, mode: state.mode, boss: state.boss, room: state.room, seen: state.seen, sees_far: state.sees_far, ..Default::default() };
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
        let distance = self.distance * self.lens.max(0.5) * (1.0 + (tilt - 0.35).clamp(-0.5, 0.5) * 0.4);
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
        // the rooms of the bosses are made to be looked into through their walls
        if self.fight {
            return 1.0;
        }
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

/// where the game keeps what FrameOutChecker does each step, it kills Mario when he's outside of the picture, and what that is
const IN_THE_PICTURE: (u32, u32) = (0x3BDB1C, 0x35EE74);

/// through Mario's eyes
#[derive(Debug, Clone, Copy)]
struct Eyes {
    yaw: f32,
    pitch: f32,
    turning: [f32; 2],
    /// 0 the camera's own place, 1 his eyes
    way: f32,
    leaves: bool,
    /// the buttons held when it began
    down: PadState,
}

impl FreeCamera {
    /// how far the picture is his own view: 0 not at all, 1 all of it
    pub(crate) fn through_his_eyes(&self) -> f32 {
        self.eyes.map_or(0.0, |eyes| eyes.way)
    }
}

/// before a frame, w/ what the player holds: the click begins and ends it, and while it lasts Mario stands still
pub fn look(system: &mut System) {
    // airships take a life when Mario isn't in the picture, and he never is in his own view: their check rests meanwhile
    system.freecam.unseen = if system.freecam.eyes.is_some() { 20 } else { system.freecam.unseen.saturating_sub(1) };
    let (now, goal) = (system.memory.read32(IN_THE_PICTURE.0), if system.freecam.unseen > 0 { EMPTY } else { IN_THE_PICTURE.1 });
    if now != goal && (now == EMPTY || now == IN_THE_PICTURE.1) {
        system.memory.write32_privileged(IN_THE_PICTURE.0, goal);
    }
    let click = system.freecam.click && !system.freecam.clicked;
    system.freecam.clicked = system.freecam.click;
    if system.freecam.eyes.is_none() && !(click && system.freecam.first_person) {
        return;
    }
    let input = system.services.hid.input;
    let still = stands(system);
    let Some(eyes) = system.freecam.eyes else {
        let Some((x, z)) = odyssey::actor(system).filter(|_| still).and_then(|actor| looking(system, actor)) else { return };
        system.freecam.eyes = Some(Eyes { yaw: x.atan2(z), pitch: 0.0, turning: [0.0; 2], way: 0.0, leaves: false, down: input.buttons });
        log::debug!("free camera: through Mario's eyes");
        return look(system);
    };
    let mut eyes = eyes;
    let new = input.buttons - eyes.down;
    eyes.down = input.buttons;
    eyes.leaves |= !still || click && eyes.way > 0.0 || new.intersects(PadState::A | PadState::B | PadState::START) || !system.freecam.first_person;
    if !eyes.leaves {
        let axis = |v: f32| if v.abs() < 0.15 { 0.0 } else { ((v.abs() - 0.15) / 0.85).min(1.0).powf(1.5) * v.signum() };
        let push = [axis(input.c_stick_x) + axis(input.circle_x), axis(input.c_stick_y) + axis(input.circle_y)].map(|v| v.clamp(-1.0, 1.0));
        for (turning, goal) in eyes.turning.iter_mut().zip([push[0] * LOOKS.0, push[1] * LOOKS.1]) {
            *turning += (goal - *turning) * 0.25;
        }
        eyes.yaw += eyes.turning[0];
        eyes.pitch = (eyes.pitch + eyes.turning[1]).clamp(-LOOKS.2, LOOKS.2);
        // the pause menu opens like always
        system.services.hid.input = InputState { buttons: PadState::empty(), circle_x: 0.0, circle_y: 0.0, c_stick_x: 0.0, c_stick_y: 0.0, ..input };
    }
    eyes.way = (eyes.way + if eyes.leaves { -1.0 / LOOKS_IN } else { 1.0 / LOOKS_IN }).clamp(0.0, 1.0);
    system.freecam.eyes = (!eyes.leaves || eyes.way > 0.0).then_some(eyes);
}

/// is he on the ground and nothing going on?
fn stands(system: &mut System) -> bool {
    let Some((_, ground, name)) = odyssey::player(system) else { return false };
    if system.memory.read8(ground) != 1 || system.odyssey.wins().is_some() || system.snapshot.busy() {
        return false;
    }
    // only where the camera is one that can be taken over
    let Some(camera) = odyssey::actor(system).and_then(|actor| current(system, actor)) else { return false };
    let name_ = named(system, camera);
    if !(playing(&name_) || system.freecam.waits && name_ == SCROLLS) {
        return false;
    }
    let move_ = odyssey::called(system, name);
    ["Wait", "Move", "Land", "Run", "Walk", "Dash", "Brake", "Turn"].iter().any(|own| move_.starts_with(own))
}

/// the picture from where his eyes are, on top of what the camera does by itself
fn eyes(system: &mut System, state: &mut FreeCamera) -> Option<()> {
    let Some(eyes) = state.eyes.filter(|_| state.taken.is_some()) else {
        if let Some((at, own)) = state.angle.take().filter(|&(at, _)| mapped(system, at)) {
            system.memory.write32(at, own.to_bits());
        }
        return None;
    };
    let (camera, _) = state.taken?;
    let (block, ..) = odyssey::player(system)?;
    let mario = read(system, block);
    let dir = [eyes.yaw.sin() * eyes.pitch.cos(), eyes.pitch.sin(), -eyes.yaw.cos() * eyes.pitch.cos()];
    let ease = eyes.way * eyes.way * (3.0 - 2.0 * eyes.way);
    let at = system.memory.read32(camera + ANGLE);
    if mapped(system, at) {
        let own = match state.angle {
            Some((was, own)) if was == at => own,
            _ => f32::from_bits(system.memory.read32(at)),
        };
        if (5.0..=90.0).contains(&own) {
            state.angle = Some((at, own));
            system.memory.write32(at, (own + (WIDE_EYES.max(own) - own) * ease).to_bits());
        }
    }
    let head = [mario[0] + dir[0] * 20.0, mario[1] + EYES, mario[2] + dir[2] * 20.0];
    let (from, to) = (read(system, camera + 0x14), read(system, camera + 0x20));
    write(system, camera + 0x14, std::array::from_fn(|i| from[i] + (head[i] - from[i]) * ease));
    write(system, camera + 0x20, std::array::from_fn(|i| to[i] + (head[i] + dir[i] * 500.0 - to[i]) * ease));
    Some(())
}

/// how long it goes on like in flight after he lands: steps
const FLIES: u32 = 12;

fn follow(system: &mut System, state: &mut FreeCamera) -> Option<()> {
    let actor = odyssey::actor(system)?;
    let (block, ground, _) = odyssey::player(system)?;
    // put somewhere far away at once (a launch into the clouds, a box w/ a room in it): the level has a view of its own there,
    // the one that shows where to go. It starts from that
    let mario = system.dots.seen().unwrap_or(read(system, block));
    if state.mario.replace(mario).is_some_and(|was| (0..3).any(|i| (was[i] - mario[i]).abs() > JUMPED)) {
        give_back(system, state);
        (state.distance, state.waited, state.lifted, state.room_left, state.settling) = (0.0, 0, 0.0, None, SETTLE);
    }
    let camera = current(system, actor)?;
    let mut table = system.memory.read32(camera);
    if state.taken.is_none_or(|(taken, _)| taken != camera) {
        give_back(system, state);
        if !TABLES.contains(&table) {
            return None;
        }
        let name = named(system, camera);
        if name != state.seen {
            log::info!("free camera: {name:?}, a {table:06X}");
            state.seen.clone_from(&name);
        }
        let stick = system.services.hid.input;
        let turned = still(&name) && stick.c_stick_x.hypot(stick.c_stick_y) > 0.3;
        if !(playing(&name) || turned || state.waits && name == SCROLLS || system.dots.has_him()) || system.memory.read32(table + 4 * (FUNCTIONS - 1)) >> 20 == 0 {
            state.waited = 0;
            return None;
        }
        // the first one needs a moment to know where it stands
        state.waited += 1;
        if state.distance == 0.0 && state.waited < 20 && !turned {
            return None;
        }
        // and one for a fight goes to its place after the boss has shown itself
        let fight = fighting(&name);
        if fight && state.waited < 45 {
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
            state.distance = long.clamp(if state.settling > 0 { FAR } else { NEAR }, FAR);
            state.target = to;
        }
        // back from a fight it comes nearer again
        state.fight = fight;
        state.wide = if fight { FAR_FIGHT } else { state.distance.min(FAR) };
        if fight {
            state.tilt = if state.boss == Boss::Above { ABOVE } else { state.tilt.clamp(FIGHT_TILT.0, FIGHT_TILT.1) };
        }
        log::debug!("free camera: {name} {long:.0} away, tilt {:.2}, fight {fight}", state.tilt);
        system.memory.write32(camera, state.room);
        state.taken = Some((camera, table));
    } else {
        table = state.taken?.1;
        state.waited = state.waited.saturating_add(1);
    }
    let _ = table;
    let angle = system.memory.read32(camera + ANGLE);
    let angle = if mapped(system, angle) { f32::from_bits(system.memory.read32(angle)) } else { USUAL };
    if state.waited % 60 == 0 {
        log::trace!("free camera: sees {angle} degrees, {:.0} away", state.distance * state.lens);
    }
    state.lens = if (5.0..=90.0).contains(&angle) { (USUAL.to_radians() / 2.0).tan() / (angle.to_radians() / 2.0).tan() } else { 1.0 };
    let input = system.services.hid.input;
    let speed = read(system, block + 0x24);
    let grounded = system.memory.read8(ground) == 1;
    // a stick at rest is never quite still; pushed further it turns more than twice as fast
    let axis = |v: f32| if v.abs() < 0.15 { 0.0 } else { ((v.abs() - 0.15) / 0.85).min(1.0).powf(1.5) * v.signum() };
    let push = [axis(input.c_stick_x), axis(input.c_stick_y)];
    for (turning, goal) in state.turning.iter_mut().zip([-push[0] * TURN, -push[1] * TILT]) {
        *turning += (goal - *turning) * 0.25;
    }
    state.rest = if push == [0.0; 2] { state.rest.saturating_add(1) } else { 0 };
    if push != [0.0; 2] {
        state.settling = 0;
    } else if grounded {
        state.settling = state.settling.saturating_sub(1);
    }
    state.yaw += state.turning[0];
    if let Some(way) = system.wired().filter(|way| way[0].hypot(way[2]) > 0.2) {
        // along a wire it looks where that goes, like Odyssey's
        state.yaw += between(state.yaw, (-way[0]).atan2(-way[2])) * 0.05;
        state.tilt += (if system.dots.has_him() { 0.05 } else { WIRE_TILT } - state.tilt) * 0.04;
        state.turning = [0.0; 2];
    }
    state.tilt = (state.tilt + state.turning[1]).clamp(TILT_LOW, TILT_HIGH);
    state.distance += (system.dots.far().unwrap_or(state.wide) - state.distance) * 0.05;
    // flying w/ a Propeller Box on: at his height at once, and no dodging of what he flies past, like the game's own camera
    state.flies = if grounded { state.flies.saturating_sub(1) } else if odyssey::helmet(system, ground).is_some() { FLIES } else { 0 };
    let flies = state.flies > 0;
    let running = speed[0].hypot(speed[2]);
    if state.mode == Mode::Behind && !state.fight && state.settling == 0 && state.rest > 30 && running > 4.0 {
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
    if system.wired().is_some() {
        state.target[1] += (goal[1] - state.target[1]) * 0.25;
    }
    let up = goal[1] - state.target[1];
    let pace = if flies { 0.25 } else if grounded { 0.12 } else if up < 0.0 || up > 250.0 { 0.1 } else { 0.02 };
    state.target[1] += up * pace;
    // shot up into the sky he would leave the picture
    state.target[1] = state.target[1].clamp(goal[1] - LAG, goal[1] + LAG);
    let player = system.memory.read32(actor + 0x74);
    let collider = system.memory.read32(player + 8);
    // no room behind him: it goes up over him until there is, as far as needed, and slowly down again
    let mut best = (0, 0.0);
    for up in 0..if flies { 1 } else { RISES } {
        let away = state.away(state.tilt + up as f32 * RISE);
        let room = state.room(system, collider, away) * length(away);
        if room > best.1 + 40.0 {
            best = (up, room);
        }
        if room >= ENOUGH.min(length(away)) {
            break;
        }
    }
    // a wall right behind it that stays, like on the ledges round a tower: it swings to the nearest side w/ room, unless the
    // player is turning it
    state.tight = if best.0 > 0 && !flies && state.rest > 30 && !state.fight { state.tight + 1 } else { 0 };
    if state.tight % TIGHT == TIGHT - 1 {
        let (own, here) = (state.yaw, best.1);
        let mut side = None;
        let mut most = (here * 1.4).max(ENOUGH);
        for step in 1..=9 {
            for off in [step as f32, -(step as f32)].map(|step| step * 0.35) {
                state.yaw = own + off;
                let away = state.away(state.tilt);
                let long = length(away);
                let room = state.room(system, collider, away) * long;
                if !side.is_some_and(|(_, wide)| wide) && room > here * 1.2 && room > long * 0.75 {
                    side = Some((own + off, true));
                } else if room > most && !side.is_some_and(|(_, wide)| wide) {
                    // a narrow way: along it is where the most room is
                    most = room * 1.1;
                    side = Some((own + off, false));
                }
            }
            if side.is_some_and(|(_, wide)| wide) {
                break;
            }
        }
        state.yaw = own;
        if let Some((side, _)) = side {
            log::debug!("free camera: no room behind Mario, swings {:.0} degrees", (side - own).to_degrees());
            state.swing = Some(side);
        }
    }
    if state.rest == 0 || state.fight || flies {
        state.swing = None;
    }
    if let Some(side) = state.swing {
        let off = between(state.yaw, side);
        state.yaw += (off * 0.07).clamp(-TURN, TURN);
        if off.abs() < 0.03 {
            state.swing = None;
        }
    }
    if state.waited % 10 == 0 {
        log::trace!("free camera: up {} w/ room {:.0}, turned {:.2}, tilt {:.2} + {:.2}, target {:.0?}, Mario {mario:.0?}, left {:?}", best.0, best.1, state.yaw, state.tilt, state.lifted, state.target, state.room_left);
    }
    let goal = best.0 as f32 * RISE;
    state.lifted += (goal - state.lifted) * if goal > state.lifted { 0.15 } else { 0.04 };
    let away = state.away(state.tilt + state.lifted);
    // a wall between: in front of it at once, and back out slowly
    let goal = if flies { 1.0 } else { state.room(system, collider, away).max(CLOSEST / length(away)).min(1.0) };
    let left = state.room_left.unwrap_or(goal);
    let left = left + (goal - left) * if goal < left { 0.35 } else { 0.06 };
    state.room_left = Some(left);
    let target = state.target;
    let from: [f32; 3] = std::array::from_fn(|i| target[i] + away[i] * left);
    write(system, camera + 0x14, from);
    write(system, camera + 0x20, target);
    write(system, camera + 0x2C, [0.0, 1.0, 0.0]);
    Some(())
}
