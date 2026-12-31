//! The Lost and Found's first level, Button Canyon, in Super Mario 3D Land (European build): tables of cloth over a deep canyon,
//! and buttons as big as a room on them. A ground pound on a round one swaps red and blue, on a square one green and yellow:
//! what has the one color goes, what has the other comes. All drawn here, from nothing.
use crate::newworld::{mix, noise, put, Level, Own, Put, Rgb, LIKE};
use crate::solid::{Corner, Piece, V};
use crate::System;
use std::f32::consts::{FRAC_PI_2, TAU};
use zakuro_cpu::Bus;

pub const STAGE: &str = "ClaudeCanyonStage";
/// where the tailor stands
pub const KEEPER: V = [-560.0, 0.0, 3050.0];

const FELT: Rgb = [0.93, 0.74, 0.54];
const HEM: Rgb = [0.70, 0.42, 0.36];
const THREAD: Rgb = [0.99, 0.94, 0.84];
const RED: Rgb = [0.90, 0.30, 0.28];
const BLUE: Rgb = [0.26, 0.48, 0.86];
const GREEN: Rgb = [0.32, 0.68, 0.40];
const YELLOW: Rgb = [1.0, 0.86, 0.34];
const COLORS: [Rgb; 4] = [RED, BLUE, GREEN, YELLOW];
const PARTS: [&str; 4] = ["CanyonRed", "CanyonBlue", "CanyonGreen", "CanyonYellow"];

/// the tables: their middle, half as wide and as long, and their top in the middle's height
const TABLES: [(V, f32, f32); 7] = [
    ([0.0, 0.0, 3400.0], 900.0, 800.0),
    ([0.0, 330.0, 400.0], 900.0, 600.0),
    ([0.0, 520.0, -1400.0], 240.0, 240.0),
    ([0.0, 700.0, -3300.0], 900.0, 700.0),
    ([0.0, 1130.0, -6650.0], 950.0, 750.0),
    ([2500.0, 560.0, 400.0], 500.0, 600.0),
    ([-2500.0, 950.0, -3300.0], 500.0, 700.0),
];
/// the buttons, and which two colors each one swaps: 0 red and blue, 1 green and yellow
const BUTTONS: [(V, usize); 5] = [
    ([0.0, 0.0, 3150.0], 0),
    ([0.0, 330.0, 100.0], 0),
    ([0.0, 520.0, -1400.0], 0),
    ([-420.0, 700.0, -3550.0], 0),
    ([420.0, 700.0, -3550.0], 1),
];
/// half a block of color, and its steps: the color and the middle of its top
const HALF: f32 = 190.0;
const STEPS: [(usize, V); 17] = [
    // over to the second table: blue
    (1, [0.0, 90.0, 2250.0]),
    (1, [0.0, 180.0, 1800.0]),
    (1, [0.0, 270.0, 1350.0]),
    // to the third one: red, a button in the middle, then blue
    (0, [0.0, 390.0, -450.0]),
    (0, [0.0, 460.0, -920.0]),
    (1, [0.0, 590.0, -1900.0]),
    (1, [0.0, 650.0, -2360.0]),
    // to the last: two colors at once
    (0, [0.0, 790.0, -4260.0]),
    (2, [0.0, 870.0, -4730.0]),
    (0, [0.0, 960.0, -5200.0]),
    (2, [0.0, 1050.0, -5670.0]),
    // to the table in the east, blue, and the one in the west, yellow
    (1, [1210.0, 400.0, 400.0]),
    (1, [1680.0, 480.0, 400.0]),
    (3, [-1210.0, 780.0, -3300.0]),
    (3, [-1680.0, 865.0, -3300.0]),
    // and a high one over the first table for whoever looks back
    (0, [620.0, 170.0, 3750.0]),
    (0, [620.0, 340.0, 3300.0]),
];

fn felt(x: usize, y: usize) -> Rgb {
    let seam = x % 64 < 2 && y / 8 % 2 == 0;
    [if seam { 1.0 } else { 0.86 + noise(x, y, 2) * 0.08 + noise(x, y, 16) * 0.05 }; 3]
}
fn plain(_: usize, _: usize) -> Rgb {
    [1.0; 3]
}

/// a coat button lying there: a rim, a dish, and four holes w/ thread in them
fn button(piece: &mut Piece, at: V, wide: f32, square: bool, color: Rgb) {
    let sides = if square { 4 } else { 20 };
    let (dark, up) = (color.map(|v| v * 0.7), |y: f32| [at[0], at[1] + y, at[2]]);
    piece.ring(up(-4.0), wide, up(26.0), wide, sides, 200.0, [dark, color], true);
    piece.ring(up(26.0), wide, up(18.0), wide * 0.8, sides, 200.0, [mix(color, THREAD, 0.3), color], true);
    piece.lid(up(18.0), wide * 0.8, sides, 200.0, color, true);
    for (x, z) in [(-0.22, -0.22), (0.22, -0.22), (0.22, 0.22), (-0.22, 0.22)] {
        piece.lid([at[0] + x * wide, at[1] + 21.0, at[2] + z * wide], wide * 0.11, 8, 200.0, HEM.map(|v| v * 0.4), false);
    }
}

fn block(piece: &mut Piece, at: V, color: Rgb) {
    piece.cube([at[0] - HALF, at[1] - 120.0, at[2] - HALF], [at[0] + HALF, at[1], at[2] + HALF], 256.0, color, color.map(|v| v * 0.8), true);
}

/// the tailor's thank-you: buttons, piled up
fn pile(i: usize) -> V {
    let (s, c) = (i as f32 * 1.0).sin_cos();
    [-470.0 + s * 250.0, 130.0 + i as f32 * 125.0, 3850.0 + c * 250.0]
}

pub(crate) fn own() -> Vec<Own> {
    let one = |name, piece, picture| Own { name, like: LIKE, piece, picture };
    let mut ground = Piece::default();
    for (at, x, z) in TABLES {
        ground.cube([at[0] - x, at[1] - 40.0, at[2] - z], [at[0] + x, at[1], at[2] + z], 640.0, FELT, THREAD, true);
        ground.cube([at[0] - x * 0.93, -2300.0, at[2] - z * 0.93], [at[0] + x * 0.93, at[1] - 40.0, at[2] + z * 0.93], 640.0, HEM, HEM, false);
    }
    // spools and pins stand around
    let mut things = Piece::default();
    for (i, (x, y, z)) in [(-650.0, 330.0, 700.0), (650.0, 700.0, -2850.0), (-650.0, 1130.0, -6200.0), (700.0, 1130.0, -7150.0)].into_iter().enumerate() {
        for (low, high, wide, tint) in [(0.0, 26.0, 130.0, HEM), (26.0, 200.0, 95.0, COLORS[i]), (200.0, 226.0, 130.0, HEM)] {
            things.ring([x, y + low, z], wide, [x, y + high, z], wide, 14, 160.0, [tint.map(|v| v * 0.85), tint], true);
        }
        things.lid([x, y + 226.0, z], 130.0, 14, 160.0, mix(HEM, FELT, 0.4), true);
    }
    // the buttons. The square ones are turned by the ring's own corners
    for (i, (at, which)) in BUTTONS.into_iter().enumerate() {
        button(&mut things, at, 170.0, which == 1, if which == 1 { mix(GREEN, YELLOW, 0.5) } else if i % 2 == 0 { mix(RED, BLUE, 0.35) } else { mix(RED, BLUE, 0.65) });
    }
    // where the blocks will be: crosses of thread in their color
    for (color, [x, y, z]) in STEPS {
        for turned in [1.0f32, -1.0] {
            let (long, thin) = (70.0, 14.0);
            let four = [[-long, -long * turned + thin], [-long + thin, -long * turned], [long, long * turned - thin], [long - thin, long * turned]].map(|[a, b]| [x + a, y - 60.0, z + b]);
            for four in [four, [four[3], four[2], four[1], four[0]]] {
                things.quad(four, 100.0, [COLORS[color]; 4], false);
            }
        }
    }
    let mut blocks: [Piece; 4] = Default::default();
    for (color, at) in STEPS {
        block(&mut blocks[color], at, COLORS[color]);
    }
    let mut thanks = Piece::default();
    for i in 0..6 {
        button(&mut thanks, pile(i), 165.0, false, COLORS[i % 4]);
    }
    // the sky from inside: late light in a sewing room
    let mut sky = Piece::default();
    let (deep, rose, gold, mint, high) = ([0.42, 0.26, 0.38], [0.86, 0.52, 0.50], [0.99, 0.84, 0.62], [0.72, 0.86, 0.78], [0.40, 0.66, 0.72]);
    let spot = |tilt: f32, turn: f32| [turn.sin() * tilt.cos() * 24000.0, tilt.sin() * 24000.0, turn.cos() * tilt.cos() * 24000.0];
    for two in [(-FRAC_PI_2, deep), (-0.35, deep), (-0.05, rose), (0.12, gold), (0.5, mint), (FRAC_PI_2, high)].windows(2) {
        let ((a, low), (b, up)) = (two[0], two[1]);
        for i in 0..24 {
            let turn = |j: i32| TAU * j as f32 / 24.0;
            sky.quad([spot(a, turn(i + 1)), spot(a, turn(i)), spot(b, turn(i)), spot(b, turn(i + 1))], 9000.0, [low, low, up, up], false);
        }
    }
    // the bottom of the canyon, far down in the dark
    let corner = |x: f32, z: f32| Corner { at: [x, -2300.0, z], up: [0.0, 1.0, 0.0], uv: [0.0; 2], tint: deep };
    things.tri([corner(-9000.0, 9000.0), corner(9000.0, 9000.0), corner(9000.0, -12000.0)], false);
    things.tri([corner(-9000.0, 9000.0), corner(9000.0, -12000.0), corner(-9000.0, -12000.0)], false);
    let [red, blue, green, yellow] = blocks;
    vec![
        one("CanyonGround", ground, felt as fn(usize, usize) -> Rgb),
        one("CanyonThings", things, plain),
        one(PARTS[0], red, felt),
        one(PARTS[1], blue, felt),
        one(PARTS[2], green, felt),
        one(PARTS[3], yellow, felt),
        one("CanyonThanks", thanks, plain),
        Own { name: "CanyonSky", like: "SkyCloudSea", piece: sky, picture: plain },
    ]
}

pub(crate) fn level() -> Level {
    let mut things: Vec<Put> = ["CanyonGround", "CanyonThings", PARTS[0], PARTS[1], PARTS[2], PARTS[3], "CanyonThanks", "CanyonSky"].map(|name| put(name, [0.0; 3])).into();
    things.push(Put { args: &[("CameraId", 0)], from: "DesertRuinStage", ..put("EntranceCameraObj", [0.0; 3]) });
    for (color, [x, y, z]) in STEPS {
        if color != 3 && z < 2500.0 {
            things.push(put("Coin", [x, y + 90.0, z]));
        }
    }
    for (x, y, z) in [(500.0, 340.0, 600.0), (-500.0, 340.0, 200.0), (500.0, 710.0, -3000.0), (-300.0, 710.0, -2900.0), (400.0, 1140.0, -6400.0), (2500.0, 570.0, 200.0), (-2500.0, 960.0, -3500.0)] {
        things.push(put("Kuribo", [x, y, z]));
    }
    for (x, y, z) in [(-300.0, 1140.0, -6700.0), (2350.0, 570.0, 700.0)] {
        things.push(put("Nokonoko", [x, y, z]));
    }
    things.push(Put { args: &[("Arg0", 0)], ..put("CoinCollect", [2800.0, 700.0, 0.0]) });
    things.push(Put { args: &[("Arg0", 1)], ..put("CoinCollect", [-2800.0, 1090.0, -3800.0]) });
    things.push(Put { args: &[("Arg0", 2)], ..put("CoinCollect", [-650.0, 1500.0, -6200.0]) });
    things.push(Put { turned: 150.0, from: "BridgePukupukuStage", args: &[("SwitchAppear", -1)], ..put("Kinopio", KEEPER) });
    for (name, spot) in crate::moons::NAMES.iter().zip(crate::moons::SPOTS.iter().find(|level| level.stage == STAGE).map_or(&[][..], |level| level.spots)) {
        things.push(Put { args: &[("Arg1", crate::moons::TURN)], ..put(name, spot.map(f32::from)) });
    }
    things.push(Put { from: "DesertRuinStage", ..put("RestartObj", [500.0, 700.0, -2750.0]) });
    Level {
        start: [0.0, 20.0, 4000.0],
        faces: 180.0,
        goal: [0.0, 1130.0, -7000.0],
        things,
        areas: vec![Put { scale: 40.0, ..put("DeathArea", [0.0, -41800.0, 0.0]) }],
    }
}

/// frames between the pound and the swap: time to see what will go
const WAITS: u32 = 14;

#[derive(Default)]
pub struct Canyon {
    look: u32,
    parts: Vec<u32>,
    /// red and green are there, or blue and yellow
    second: [bool; 2],
    /// what's about to swap, in how many frames
    swaps: Option<(usize, u32)>,
    pressed: bool,
}

impl Canyon {
    pub(crate) fn loaded(&mut self) {
        *self = Default::default();
    }

    pub(crate) fn frame(&mut self, system: &mut System) {
        let Some((block, _, _)) = crate::odyssey::player(system) else {
            if self.look > 0 {
                self.loaded();
            }
            return;
        };
        self.look += 1;
        if self.parts.is_empty() {
            if self.look > 5 && self.look % 5 == 0 && self.look < 600 && system.moons.stage() == Some(STAGE) {
                let all: Vec<(u32, String)> = crate::pipes::actors(system).into_iter().map(|one| (one, crate::spark::called(system, one))).collect();
                let parts: Vec<u32> = PARTS.iter().filter_map(|part| all.iter().find(|(_, name)| name == part).map(|one| one.0)).collect();
                if parts.len() == 4 {
                    // red and yellow are there at first
                    self.second = [false, true];
                    crate::odyssey::put_away(system, parts[1]);
                    crate::odyssey::put_away(system, parts[2]);
                    self.parts = parts;
                    log::info!("canyon: its four colors are there");
                }
            }
            return;
        }
        if let Some((pair, left)) = self.swaps {
            self.swaps = (left > 0).then(|| (pair, left - 1));
            if left == 0 {
                self.second[pair] = !self.second[pair];
                let (goes, comes) = if self.second[pair] { (0, 1) } else { (1, 0) };
                crate::odyssey::put_away(system, self.parts[pair * 2 + goes]);
                crate::odyssey::bring_back(system, self.parts[pair * 2 + comes]);
                log::debug!("canyon: {} now", PARTS[pair * 2 + comes]);
            }
        }
        let pounds = system.odyssey.pounds();
        if pounds && !self.pressed && self.swaps.is_none() {
            let me = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(block + k)));
            if let Some((_, pair)) = BUTTONS.iter().find(|(at, _)| (me[0] - at[0]).hypot(me[2] - at[2]) < 190.0 && (me[1] - at[1]).abs() < 90.0) {
                self.swaps = Some((*pair, WAITS));
            }
        }
        self.pressed = pounds;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_can_be_reached() {
        // from edge to edge along the way north, then to both sides
        let table = |i: usize| (TABLES[i].0, TABLES[i].2);
        let step = |i: usize| (STEPS[i].1, HALF);
        let way = [table(0), step(0), step(1), step(2), table(1), step(3), step(4), table(2), step(5), step(6), table(3), step(7), step(8), step(9), step(10), table(4)];
        for two in way.windows(2) {
            let ((a, along), (b, other)) = (two[0], two[1]);
            let gap = a[2] - along - (b[2] + other);
            assert!((0.0..260.0).contains(&gap) && b[1] - a[1] < 200.0, "{a:?} {b:?} {gap}");
        }
        for (from, first, second, to) in [(1, 11, 12, 5), (3, 13, 14, 6)] {
            let (a, b, c, d) = (TABLES[from], STEPS[first].1, STEPS[second].1, TABLES[to]);
            assert!(b[0].abs() - HALF - a.1 < 260.0 && c[0].abs() - b[0].abs() - 2.0 * HALF < 260.0 && d.0[0].abs() - d.1 - c[0].abs() - HALF < 260.0);
        }
    }

    #[test]
    fn both_colors_are_needed_at_the_end() {
        assert_eq!(STEPS[7..11].iter().map(|step| step.0).collect::<Vec<_>>(), [0, 2, 0, 2]);
    }
}
