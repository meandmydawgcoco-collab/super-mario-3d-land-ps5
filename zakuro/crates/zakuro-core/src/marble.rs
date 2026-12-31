//! The Lost and Found's fourth level, Marble Works, in Super Mario 3D Land (European build): wooden tracks w/ glass marbles as big as
//! cars on them. Two lanes roll towards Mario, one great marble fills a whole corridor and only the ledges beside it are safe, three cross his bridge, and pins as
//! tall as he is only fall when he rolls into them himself. All drawn here, from nothing.
use crate::newworld::{mix, noise, put, Level, Own, Put, Rgb, LIKE};
use crate::solid::{Piece, V};
use crate::System;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use zakuro_cpu::Bus;

pub const STAGE: &str = "ClaudeMarbleStage";
/// where the foreman stands
pub const KEEPER: V = [-540.0, 0.0, 3150.0];

const PINE: Rgb = [0.92, 0.72, 0.46];
const OAK: Rgb = [0.60, 0.38, 0.22];
const CREAM: Rgb = [0.99, 0.96, 0.88];
const TEAL: Rgb = [0.16, 0.58, 0.58];
const CORAL: Rgb = [0.94, 0.42, 0.34];
const PARTS: [&str; 3] = ["MarbleBall", "MarbleGiant", "MarblePins"];

/// everything to stand on: the middle of its top, half as wide and as long
const FLOORS: [(V, f32, f32); 14] = [
    ([0.0, 0.0, 3400.0], 900.0, 800.0),
    // the two lanes
    ([0.0, 0.0, 1600.0], 450.0, 1000.0),
    ([0.0, 0.0, 0.0], 700.0, 600.0),
    // the corridor, in three pieces
    ([0.0, 0.0, -1250.0], 350.0, 450.0),
    ([0.0, 0.0, -2450.0], 350.0, 560.0),
    ([0.0, 0.0, -3700.0], 350.0, 500.0),
    ([0.0, 0.0, -5000.0], 800.0, 640.0),
    // the bridge and the last table
    ([0.0, 0.0, -6540.0], 170.0, 900.0),
    ([0.0, 0.0, -8240.0], 900.0, 800.0),
    // ledges beside the way
    ([680.0, 60.0, 1600.0], 130.0, 160.0),
    ([-650.0, 60.0, -1350.0], 150.0, 170.0),
    ([650.0, 60.0, -2400.0], 150.0, 170.0),
    ([-650.0, 60.0, -3600.0], 150.0, 170.0),
    ([1900.0, 240.0, -5000.0], 420.0, 420.0),
];
/// crates to climb: their middle on the ground, and how high
const CRATES: [(V, f32); 5] = [([-660.0, 0.0, 3950.0], 170.0), ([560.0, 0.0, 330.0], 170.0), ([1000.0, 80.0, -5000.0], 40.0), ([1290.0, 160.0, -5000.0], 40.0), ([-650.0, 0.0, -8750.0], 190.0)];
const SMALL: f32 = 150.0;
const GIANT: f32 = 300.0;
/// where the bridge is crossed
const CROSSED: [f32; 3] = [-5950.0, -6500.0, -7050.0];
/// the pins: the middle of each group. The first bars the way, the second stands around a Star Coin
const PINS: [V; 2] = [[0.0, 0.0, -450.0], [520.0, 0.0, -8240.0]];

fn wood(x: usize, y: usize) -> Rgb {
    let board = if x % 64 < 2 { 0.78 } else { 1.0 };
    [board * (0.86 + noise(x, y / 6, 4) * 0.12); 3]
}
fn plain(_: usize, _: usize) -> Rgb {
    [1.0; 3]
}

/// a glass marble around the origin: bands in two colors, so that one sees it roll
fn ball(wide: f32, one: Rgb, two: Rgb) -> Piece {
    let mut piece = Piece::default();
    for i in 0..10 {
        let at = |i: usize| (PI * i as f32 / 10.0 - FRAC_PI_2).sin_cos();
        let ((low, a), (high, b)) = (at(i), at(i + 1));
        let tint = [one, CREAM, one, two, two, CREAM, two, one, CREAM, two][i];
        piece.ring([0.0, low * wide, 0.0], a.max(0.0) * wide, [0.0, high * wide, 0.0], b.max(0.0) * wide, 16, 300.0, [mix(tint, one, 0.25), tint], false);
    }
    piece
}

/// seven pins, close enough together that nobody slips through
fn pins() -> Piece {
    let mut piece = Piece::default();
    for (x, z) in [(-165.0, 0.0), (-55.0, 0.0), (55.0, 0.0), (165.0, 0.0), (-110.0, -100.0), (0.0, -100.0), (110.0, -100.0)] {
        let mut up = 0.0;
        for (tall, low, high, tint) in [(60.0, 34.0, 50.0, CREAM), (60.0, 50.0, 40.0, CREAM), (50.0, 40.0, 22.0, CREAM), (24.0, 22.0, 22.0, CORAL), (40.0, 22.0, 32.0, CREAM), (24.0, 32.0, 6.0, CREAM)] {
            piece.ring([x, up, z], low, [x, up + tall, z], high, 10, 200.0, [tint.map(|v| v * 0.92), tint], true);
            up += tall;
        }
    }
    piece
}

fn crate_box(piece: &mut Piece, [x, y, z]: V, wide: f32, tall: f32) {
    piece.cube([x - wide, y, z - wide], [x + wide, y + tall, z + wide], 256.0, PINE, OAK, true);
}

/// the foreman's thank-you: crates like a stair
fn pile(i: usize) -> V {
    [650.0, 0.0, 3950.0 - 230.0 * i as f32]
}

pub(crate) fn own() -> Vec<Own> {
    let one = |name, piece, picture| Own { name, like: LIKE, piece, picture };
    let mut works = Piece::default();
    for ([x, y, z], wide, long) in FLOORS {
        works.cube([x - wide, y - 60.0, z - long], [x + wide, y, z + long], 512.0, PINE, OAK, true);
        // it stands on posts
        let felt = works.felt.len();
        for (a, b) in [(-0.8, -0.8), (0.8, -0.8), (0.8, 0.8), (-0.8, 0.8)] {
            let (px, pz) = (x + a * wide, z + b * long);
            works.cube([px - 45.0, -2300.0, pz - 45.0], [px + 45.0, y - 60.0, pz + 45.0], 512.0, OAK, OAK, false);
        }
        works.felt.truncate(felt);
    }
    for (at, tall) in CRATES {
        crate_box(&mut works, at, 110.0, tall);
    }
    // the gate the first pins stand in
    for side in [-1.0f32, 1.0] {
        let (a, b) = (side * 220.0, side * 700.0);
        works.cube([a.min(b), 0.0, -520.0], [a.max(b), 420.0, -400.0], 512.0, CORAL, TEAL, true);
    }
    // grooves in the two lanes, and rails across the bridge
    for x in [-225.0f32, 225.0] {
        works.quad([[x - 60.0, 2.0, 2600.0], [x + 60.0, 2.0, 2600.0], [x + 60.0, 2.0, 600.0], [x - 60.0, 2.0, 600.0]], 512.0, [OAK; 4], false);
        // and the pipe the marbles come out of
        works.ring([x, 0.0, 560.0], 190.0, [x, 380.0, 560.0], 190.0, 14, 300.0, [TEAL.map(|v| v * 0.7), TEAL], false);
        works.lid([x, 380.0, 560.0], 190.0, 14, 300.0, CORAL, false);
    }
    for z in CROSSED {
        for off in [-70.0, 70.0] {
            works.cube([-900.0, -30.0, z + off - 22.0], [900.0, -2.0, z + off + 22.0], 512.0, TEAL, TEAL, true);
        }
        works.cube([-1150.0, -60.0, z - 130.0], [-900.0, 0.0, z + 130.0], 512.0, PINE, OAK, true);
        works.cube([900.0, -60.0, z - 130.0], [1150.0, 0.0, z + 130.0], 512.0, PINE, OAK, true);
    }
    let mut thanks = Piece::default();
    for i in 0..5 {
        crate_box(&mut thanks, pile(i), 105.0, 125.0 * (i + 1) as f32);
    }
    let mut sky = Piece::default();
    let (deep, green, light, high) = ([0.20, 0.30, 0.34], [0.36, 0.62, 0.60], [0.98, 0.92, 0.74], [0.52, 0.80, 0.84]);
    let spot = |tilt: f32, turn: f32| [turn.sin() * tilt.cos() * 24000.0, tilt.sin() * 24000.0, turn.cos() * tilt.cos() * 24000.0];
    for two in [(-FRAC_PI_2, deep), (-0.4, deep), (-0.06, green), (0.12, light), (0.5, high), (FRAC_PI_2, high)].windows(2) {
        let ((a, low), (b, up)) = (two[0], two[1]);
        for i in 0..24 {
            let turn = |j: i32| TAU * j as f32 / 24.0;
            sky.quad([spot(a, turn(i + 1)), spot(a, turn(i)), spot(b, turn(i)), spot(b, turn(i + 1))], 9000.0, [low, low, up, up], false);
        }
    }
    vec![
        one("MarbleTracks", works, wood as fn(usize, usize) -> Rgb),
        one(PARTS[0], ball(SMALL, [0.20, 0.46, 0.86], [0.40, 0.78, 0.90]), plain),
        one(PARTS[1], ball(GIANT, [0.80, 0.22, 0.30], [0.98, 0.62, 0.26]), plain),
        one(PARTS[2], pins(), plain),
        one("MarbleThanks", thanks, wood),
        Own { name: "MarbleSky", like: "SkyCloudSea", piece: sky, picture: plain },
    ]
}

/// where the marbles wait at first, to tell them apart
fn waits(i: usize) -> V {
    match i {
        0 | 1 => [450.0 * i as f32 - 225.0, SMALL, 560.0],
        _ => [0.0, SMALL, CROSSED[i - 2]],
    }
}
const DEN: V = [0.0, GIANT - 900.0, -300.0];

pub(crate) fn level() -> Level {
    let mut things: Vec<Put> = ["MarbleTracks", "MarbleThanks", "MarbleSky"].map(|name| put(name, [0.0; 3])).into();
    things.extend((0..5).map(|i| put(PARTS[0], waits(i))));
    things.push(put(PARTS[1], DEN));
    things.extend(PINS.map(|at| put(PARTS[2], at)));
    things.push(Put { args: &[("CameraId", 0)], from: "DesertRuinStage", ..put("EntranceCameraObj", [0.0; 3]) });
    for z in [2300.0, 1900.0, 1200.0, 850.0, -1300.0, -1750.0, -2450.0, -3100.0, -3700.0, -5700.0, -6225.0, -6775.0, -7300.0] {
        things.push(put("Coin", [0.0, 90.0, z]));
    }
    for (x, z) in [(400.0, 200.0), (-400.0, -4800.0), (350.0, -5300.0), (-450.0, -8000.0), (300.0, -8800.0)] {
        things.push(put("Kuribo", [x, 10.0, z]));
    }
    things.push(Put { args: &[("Arg0", 0)], ..put("CoinCollect", [680.0, 210.0, 1600.0]) });
    things.push(Put { args: &[("Arg0", 1)], ..put("CoinCollect", [-650.0, 210.0, -3600.0]) });
    things.push(Put { args: &[("Arg0", 2)], ..put("CoinCollect", [520.0, 130.0, -8480.0]) });
    things.push(Put { turned: 150.0, from: "BridgePukupukuStage", args: &[("SwitchAppear", -1)], ..put("Kinopio", KEEPER) });
    for (name, spot) in crate::moons::NAMES.iter().zip(crate::moons::SPOTS.iter().find(|level| level.stage == STAGE).map_or(&[][..], |level| level.spots)) {
        things.push(Put { args: &[("Arg1", crate::moons::TURN)], ..put(name, spot.map(f32::from)) });
    }
    things.push(Put { from: "DesertRuinStage", ..put("RestartObj", [450.0, 0.0, -4700.0]) });
    Level {
        start: [0.0, 20.0, 4000.0],
        faces: 180.0,
        goal: [0.0, 0.0, -8650.0],
        things,
        areas: vec![Put { scale: 40.0, ..put("DeathArea", [0.0, -41800.0, 0.0]) }],
    }
}

/// how fast they roll. Mario runs 14 a frame
const LANE: f32 = 13.0;
const CROSS: f32 = 11.0;
/// the great one: slower, up out of the gap at the corridor's end, down into the one at its start, then a while of nothing
const GREAT: f32 = 9.0;
const AGAIN: u32 = 520;

fn great(look: u32) -> (V, f32) {
    let beat = (look % AGAIN) as f32;
    let far = beat * GREAT;
    let (up, over) = ((24.0 - beat).max(0.0), (far - 3380.0).max(0.0) / GREAT);
    ([0.0, GIANT - up * up * 1.4 - over * over * 0.9, -4300.0 + far], far)
}

/// where a small one is at some frame, and how far it has rolled
fn rolls(i: usize, look: u32) -> (V, f32) {
    if i < 2 {
        // out of its pipe, down the lane, over the edge
        let far = ((look + i as u32 * 105) % 210) as f32 * LANE;
        let over = (far - 2060.0).max(0.0) / LANE;
        ([waits(i)[0], SMALL - over * over * 0.8, 560.0 + far], far)
    } else {
        // to and fro, slower at the ends
        let far = ((look as f32 * CROSS / 850.0) + i as f32 * 2.1).sin() * 850.0;
        ([far, SMALL, CROSSED[i - 2]], far)
    }
}

#[derive(Default)]
pub struct Marbles {
    look: u32,
    /// frames since they were found
    beat: u32,
    small: Vec<u32>,
    giant: u32,
    pins: Vec<(u32, bool)>,
    calm: u32,
}

/// puts a marble somewhere, turned by how far it has rolled, along x or along z
fn lay(system: &mut System, one: u32, at: V, by: f32, across: bool) {
    crate::odyssey::move_to(system, one, at);
    if let Some(pose) = crate::odyssey::pointer(system, one + 0x14) {
        let (s, c) = (by / 2.0).sin_cos();
        let turn = if across { [0.0, 0.0, -s, c] } else { [s, 0.0, 0.0, c] };
        for (k, value) in turn.into_iter().enumerate() {
            system.memory.write32(pose + 0x10 + 4 * k as u32, value.to_bits());
        }
    }
}

impl Marbles {
    pub(crate) fn loaded(&mut self) {
        *self = Default::default();
    }

    fn find(&mut self, system: &mut System) {
        let all: Vec<(u32, String)> = crate::pipes::actors(system).into_iter().map(|one| (one, crate::spark::called(system, one))).collect();
        let near = |system: &mut System, name: &str, to: V| all.iter().filter(|one| one.1 == name).map(|one| one.0).find(|&one| crate::pipes::place(system, one).is_some_and(|at| (0..3).all(|k| (at[k] - to[k]).abs() < 20.0)));
        let small: Vec<u32> = (0..5).filter_map(|i| near(system, PARTS[0], waits(i))).collect();
        let pins: Vec<(u32, bool)> = PINS.iter().filter_map(|&at| Some((near(system, PARTS[2], at)?, true))).collect();
        if let (5, 2, Some(giant)) = (small.len(), pins.len(), near(system, PARTS[1], DEN)) {
            (self.small, self.pins, self.giant) = (small, pins, giant);
            log::info!("marbles: all there");
        }
    }

    pub(crate) fn frame(&mut self, system: &mut System) {
        let Some((block, _, _)) = crate::odyssey::player(system) else {
            if self.look > 0 {
                self.loaded();
            }
            return;
        };
        self.look += 1;
        if self.small.is_empty() {
            if self.look > 5 && self.look % 5 == 0 && self.look < 600 && system.moons.stage() == Some(STAGE) {
                self.find(system);
            }
            return;
        }
        // they stand still while he shows a moon
        if system.odyssey.wins().is_some() {
            return;
        }
        self.beat += 1;
        self.calm = self.calm.saturating_sub(1);
        let me: V = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(block + k)));
        let mut hit = false;
        let touches = |at: V, wide: f32| (me[0] - at[0]).hypot(me[2] - at[2]).hypot(me[1] + 60.0 - at[1]) < wide + 40.0;
        for i in 0..5 {
            let (at, far) = rolls(i, self.beat);
            lay(system, self.small[i], at, far / SMALL, i >= 2);
            hit |= touches(at, SMALL);
        }
        let (at, far) = great(self.beat);
        lay(system, self.giant, at, far / GIANT, false);
        hit |= touches(at, GIANT);
        if hit && self.calm == 0 {
            log::debug!("marbles: ouch");
            system.odyssey.struck();
            self.calm = 130;
        }
        if system.odyssey.balls() {
            for (at, (one, stands)) in PINS.iter().zip(self.pins.iter_mut()) {
                if *stands && (me[0] - at[0]).hypot(me[2] - at[2] + 50.0) < 300.0 {
                    *stands = false;
                    crate::odyssey::put_away(system, *one);
                    log::debug!("marbles: strike");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_can_be_walked_and_dodged() {
        // one floor after the other, no gap wider than a jump
        for two in FLOORS[..9].windows(2) {
            let gap = two[0].0[2] - two[0].2 - (two[1].0[2] + two[1].2);
            assert!((0.0..260.0).contains(&gap), "{gap} {:?}", two[1].0);
        }
        // the two in the lanes are never side by side
        for look in 0..210 {
            let (a, b) = (rolls(0, look).0, rolls(1, look).0);
            assert!((a[2] - b[2]).abs() > 2.0 * SMALL + 200.0);
        }
        // from ledge to ledge there's time enough once the great one is past
        let free = AGAIN as f32 - 3700.0 / GREAT + 1250.0 / GREAT;
        assert!(1250.0 / 14.0 < free);
    }
}
