//! Super Mario 3D Land: a world that was never in the game. Its levels are laid out here, in our own shapes, colours and
//! pictures. The game's own things in them (coins, blocks, creatures, the flagpole) come from the player's copy, and
//! everything is made on the player's own machine. Nothing of the game's own files changes.
use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;

use zakuro_fs::Title;

use crate::leftovers::{narc, narc_files, pack, read, things, write, Node, Text};
use crate::solid::{collision, model, Piece, V};

/// a test stage the code still knows but the game came without
pub const STAGE: &str = "TestGoharaBeat04Stage";
const BASE: &str = "DesertRuinStage";
/// the model ours are made like
pub(crate) const LIKE: &str = "DesertRuinGround";
/// for things nobody can touch: a speck far below
pub(crate) const NOWHERE: [[V; 3]; 1] = [[[0.0, -30000.0, 0.0], [0.0, -30000.0, 10.0], [10.0, -30000.0, 0.0]]];
/// another number makes the world anew
/// the table of names in it has the things of all worlds, bosses and lines: when one of them gets another name, all of them need another number
const VERSION: &str = "40";

/// the edge of a level w/ open ground: nobody walks off it
pub(crate) fn edge(name: &'static str) -> Own {
    let mut piece = Piece::default();
    piece.fence(6500.0, -2000.0, 7000.0);
    // a thing has to have something to see: a speck deep in the ground
    piece.tri([[0.0, 0.0], [0.0, 1.0], [1.0, 0.0]].map(|[x, z]| crate::solid::Corner { at: [x, -1900.0, z], up: [0.0, 1.0, 0.0], uv: [0.0; 2], tint: SAND }), false);
    Own { name, like: LIKE, piece, picture: plain }
}

/// what the ground is made of, by the game's numbers: how steps sound and what they stir up. The desert's own list
/// starts w/ the bottom of a puddle
pub(crate) fn dry(list: &mut [u8], floor: u8) -> Option<()> {
    let word = |at: usize| Some(u32::from_le_bytes(list.get(at..at + 4)?.try_into().ok()?) as usize);
    let (count, from, each) = (word(0)?, word(8)?, word(12)?);
    for i in 0..count {
        let one = list.get_mut(from + each * i)?;
        *one = *one & 0x80 | floor;
    }
    Some(())
}

/// where the first of the list is: after its head and five kinds of numbers
const WALLS: usize = 76;

fn floor(name: &str) -> u8 {
    const LAWN: u8 = 2;
    const STONE: u8 = 4;
    const SAND: u8 = 5;
    const METAL: u8 = 6;
    const WOOD: u8 = 7;
    const SNOW: u8 = 9;
    const CARPET: u8 = 15;
    match name {
        "ClaudeSand" | "ClaudeQuick" | "ReefGround" => SAND,
        "MarshGround" | "OrchardGround" => LAWN,
        "OrchardGears" | "OrchardRowA" | "OrchardRowB" | "OrchardRowC" | "ClaudeCannon" => METAL,
        "GlacierShelves" => SNOW,
        "CanyonGround" => CARPET,
        "MarshWalks" | "MarshTower" | "MarshHut" | "HarborPiers" | "MarbleTracks" | "LibraryStacks" | "TrainWagons" => WOOD,
        _ => STONE,
    }
}

pub(crate) type Rgb = [f32; 3];

/// one of our own things: its name in the game, its shape and its picture
pub(crate) struct Own {
    pub name: &'static str,
    /// whose files go with it: what it does in the game is theirs
    pub like: &'static str,
    pub piece: Piece,
    pub picture: fn(usize, usize) -> Rgb,
}

/// one of the game's things (or ours) in a level
#[derive(Clone)]
pub(crate) struct Put {
    pub name: &'static str,
    pub at: V,
    pub turned: f32,
    pub scale: f32,
    pub args: &'static [(&'static str, i32)],
    /// a stage where the game has one like it: its numbers are taken over. Nothing: a plain one
    pub from: &'static str,
}

pub(crate) const fn put(name: &'static str, at: V) -> Put {
    Put { name, at, turned: 0.0, scale: 1.0, args: &[], from: "" }
}

/// noise that's the same every time and goes on over the picture's edge
pub(crate) fn noise(x: usize, y: usize, step: usize) -> f32 {
    let side = crate::solid::SIDE / step;
    let spot = |i: usize, j: usize| {
        let mut h = ((i % side) as u32).wrapping_mul(0x9E37_79B1) ^ ((j % side) as u32).wrapping_mul(0x85EB_CA77) ^ (step as u32).wrapping_mul(0xC2B2_AE3D);
        h = (h ^ h >> 15).wrapping_mul(0x2C1B_3C6D);
        h = (h ^ h >> 12).wrapping_mul(0x297A_2D39);
        ((h ^ h >> 15) & 0xFFFF) as f32 / 65535.0
    };
    let (i, j, u, v) = (x / step, y / step, (x % step) as f32 / step as f32, (y % step) as f32 / step as f32);
    let (u, v) = (u * u * (3.0 - 2.0 * u), v * v * (3.0 - 2.0 * v));
    let (a, b) = (spot(i, j) * (1.0 - u) + spot(i + 1, j) * u, spot(i, j + 1) * (1.0 - u) + spot(i + 1, j + 1) * u);
    a * (1.0 - v) + b * v
}

/// sand: soft ripples from the wind
fn sand(x: usize, y: usize) -> Rgb {
    let bend = noise(x, y, 32) * 9.0;
    let ripple = ((y as f32 + bend) * std::f32::consts::TAU / 16.0).sin() * 0.035;
    let v = 0.90 + ripple + (noise(x, y, 4) - 0.5) * 0.05 + (noise(x, y, 1) - 0.5) * 0.05;
    [v, v, v]
}

/// big cut stones, each a little other than the next
fn stone(x: usize, y: usize) -> Rgb {
    let row = y / 32;
    let along = (x + row % 2 * 32) % 128;
    let (i, j) = (along % 64, y % 32);
    let edge = i.min(63 - i).min(j.min(31 - j));
    let own = noise((along / 64) * 32 + 16, row * 32 + 16, 16) * 0.10;
    let worn = (noise(x, y, 8) - 0.5) * 0.10 + (noise(x, y, 2) - 0.5) * 0.07;
    let v = 0.86 + own - 0.05 + worn;
    let v = match edge {
        0 => v * 0.62,
        1 => v * if j < 16 { 1.08 } else { 0.86 },
        _ => v,
    };
    [v, v, v]
}

/// woven cloth, and leaves
fn cloth(x: usize, y: usize) -> Rgb {
    let v = 0.90 + if (x / 2 + y / 2) % 2 == 0 { 0.03 } else { -0.02 } + (noise(x, y, 16) - 0.5) * 0.08;
    [v; 3]
}

/// water: slow light lines
fn water(x: usize, y: usize) -> Rgb {
    let line = ((noise(x, y, 32) + noise(x, y, 16) * 0.5) * 14.0).sin();
    let v = 0.86 + line.max(0.0).powi(6) * 0.14;
    [v, v, v]
}

fn plain(_: usize, _: usize) -> Rgb {
    [1.0; 3]
}

// Sundial Oasis: apricot sand, shade that leans to violet, turquoise water, a pale green sky
const SAND: Rgb = [0.98, 0.70, 0.42];
const SHADE: Rgb = [0.66, 0.40, 0.56];
const STONE: Rgb = [0.97, 0.86, 0.66];
const STONE_SIDE: Rgb = [0.84, 0.62, 0.58];
const GOLD: Rgb = [1.0, 0.80, 0.25];
const TEAL: Rgb = [0.16, 0.66, 0.66];
const CORAL: Rgb = [0.94, 0.38, 0.32];
const CREAM: Rgb = [0.99, 0.94, 0.82];
const LEAF: Rgb = [0.24, 0.60, 0.34];
const BARK: Rgb = [0.62, 0.40, 0.28];

pub(crate) fn mix(a: Rgb, b: Rgb, by: f32) -> Rgb {
    let by = by.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * by)
}

const POOL: [f32; 2] = [-3500.0, 3500.0];
/// the quicksand: from x, z to x, z
const MOAT: [f32; 4] = [-4000.0, -2000.0, -2000.0, 1000.0];
/// the sundial's stones stand around the pyramid
const ROUND: f32 = 2900.0;

/// how high the sand is
fn dunes(x: f32, z: f32) -> Option<f32> {
    if x > MOAT[0] && x < MOAT[2] && z > MOAT[1] && z < MOAT[3] {
        return None;
    }
    let far = x.hypot(z);
    let rim = ((far - 5200.0) / 1700.0).clamp(0.0, 1.0);
    let wave = (x * 0.0011 + (z * 0.0007).sin() * 1.3).sin() * 80.0 + (z * 0.0016 + x * 0.0004).sin() * 50.0;
    // flat where there's something to do
    let quiet = ((far - 3300.0) / 1300.0).clamp(0.0, 1.0);
    let wet = (x - POOL[0]).hypot(z - POOL[1]);
    let pool = (1.0 - wet / 1050.0).clamp(0.0, 1.0);
    let flat = (wet / 1700.0).min(1.0).powi(2);
    Some((rim * rim * 900.0 + wave * quiet) * flat - (pool * 1.7).min(1.0) * 520.0)
}

fn high(x: f32, z: f32) -> f32 {
    dunes(x, z).unwrap_or(0.0)
}

fn palm(tall: f32) -> Piece {
    let mut palm = Piece::default();
    let bend = |t: f32| [t * t * 110.0, t * tall, t * 30.0];
    for i in 0..5 {
        let (low, high) = (i as f32 / 5.0, (i + 1) as f32 / 5.0);
        palm.ring(bend(low), 34.0 - low * 12.0, bend(high), 40.0 - high * 12.0, 6, 120.0, [BARK, mix(BARK, SAND, 0.4)], true);
    }
    let top = bend(1.0);
    for i in 0..8 {
        let (s, c) = (std::f32::consts::TAU * (i as f32 + 0.3) / 8.0).sin_cos();
        let leaf = |far: f32, drop: f32, side: f32| [top[0] + s * far + c * side, top[1] + drop, top[2] + c * far - s * side];
        let steps = [(20.0, 6.0, 14.0), (150.0, 46.0, 46.0), (270.0, 10.0, 40.0), (360.0, -96.0, 4.0)];
        for two in steps.windows(2) {
            let ((a, b, w), (x, y, z)) = (two[0], two[1]);
            let tints = [mix(LEAF, SHADE, 0.3), mix(LEAF, SHADE, 0.3), mix(LEAF, GOLD, 0.35), mix(LEAF, GOLD, 0.35)];
            // both sides are seen
            palm.quad([leaf(a, b, -w), leaf(a, b, w), leaf(x, y, z), leaf(x, y, -z)], 100.0, tints, false);
            palm.quad([leaf(a, b, w), leaf(a, b, -w), leaf(x, y, -z), leaf(x, y, z)], 100.0, tints, false);
        }
    }
    for (x, z) in [(26.0, 18.0), (-22.0, 24.0), (2.0, -28.0)] {
        palm.ring([top[0] + x, top[1] - 46.0, top[2] + z], 4.0, [top[0] + x, top[1] - 24.0, top[2] + z], 24.0, 6, 60.0, [BARK, BARK], false);
        palm.ring([top[0] + x, top[1] - 24.0, top[2] + z], 24.0, [top[0] + x, top[1], top[2] + z], 4.0, 6, 60.0, [BARK, GOLD], false);
    }
    palm
}

/// one of the sundial's stones
fn hour() -> Piece {
    let mut stone = Piece::default();
    stone.ring([0.0, -60.0, 0.0], 250.0, [0.0, 90.0, 0.0], 220.0, 8, 260.0, [STONE_SIDE, STONE], true);
    stone.lid([0.0, 90.0, 0.0], 220.0, 8, 260.0, STONE, true);
    stone.ring([0.0, 91.0, 0.0], 150.0, [0.0, 96.0, 0.0], 140.0, 8, 260.0, [GOLD, GOLD], false);
    stone.lid([0.0, 96.0, 0.0], 140.0, 8, 260.0, GOLD, false);
    stone
}

/// the shade of the pyramid over the sand: a long arrow from its foot to a stone
fn shade(towards: f32) -> Piece {
    let mut piece = Piece::default();
    let (s, c) = towards.sin_cos();
    let spot = |far: f32, side: f32| {
        let (x, z) = (s * far + c * side, c * far - s * side);
        [x, 7.0, z]
    };
    let dark = mix(SHADE, [0.36, 0.22, 0.42], 0.5);
    let ends = [(1300.0, 1500.0), (1750.0, 900.0), (2150.0, 420.0), (2560.0, 0.0)];
    for two in ends.windows(2) {
        let ((a, w), (b, n)) = (two[0], two[1]);
        piece.quad([spot(a, -w), spot(a, w), spot(b, n), spot(b, -n)].map(|v| v), 600.0, [dark; 4], false);
        piece.quad([spot(a, w), spot(a, -w), spot(b, -n), spot(b, n)].map(|v| v), 600.0, [dark; 4], false);
    }
    piece
}

/// where the Bullet Bills come from: they fly north from here
const CANNON: [f32; 2] = [-3000.0, 1500.0];

/// what the Bullet Bills come out of: an iron barrel w/ gold bands on a block of stone. The game's launcher itself is never seen
fn cannon() -> Piece {
    let mut piece = Piece::default();
    let ([x, z], foot) = (CANNON, high(CANNON[0], CANNON[1]));
    let middle = foot + 112.0;
    let (iron, night) = ([0.20, 0.20, 0.27], [0.05, 0.05, 0.08]);
    let spot = |i: usize, wide: f32, far: f32| {
        let (s, c) = (std::f32::consts::TAU * i as f32 / 16.0).sin_cos();
        [x + c * wide, middle + s * wide, z + far]
    };
    // from the mouth to the back: how far behind, how wide, which color
    let rows = [(60.0, 78.0, 60.0, 112.0, GOLD), (60.0, 112.0, 104.0, 112.0, GOLD), (104.0, 112.0, 104.0, 96.0, GOLD), (104.0, 96.0, 220.0, 104.0, iron), (220.0, 114.0, 252.0, 114.0, CORAL), (252.0, 106.0, 340.0, 92.0, iron), (340.0, 92.0, 392.0, 46.0, iron), (392.0, 46.0, 404.0, 0.0, GOLD), (150.0, 78.0, 60.0, 78.0, night), (150.0, 0.0, 150.0, 78.0, night), (220.0, 100.0, 220.0, 114.0, CORAL), (252.0, 114.0, 252.0, 100.0, CORAL)];
    for (a, wide, b, other, tint) in rows {
        for i in 0..16 {
            let lit = |i: usize| mix(mix(tint, SHADE, 0.45), mix(tint, CREAM, 0.22), 0.5 + 0.5 * (std::f32::consts::TAU * i as f32 / 16.0).sin());
            let (one, two) = if tint == night { (night, night) } else { (lit(i), lit(i + 1)) };
            piece.quad([spot(i, wide, a), spot(i, other, b), spot(i + 1, other, b), spot(i + 1, wide, a)], 200.0, [one, one, two, two], false);
        }
    }
    // one leans on it and stands on it
    let felt = piece.seen.len();
    piece.cube([x - 88.0, middle - 88.0, z + 90.0], [x + 88.0, middle + 100.0, z + 350.0], 200.0, iron, iron, true);
    piece.seen.truncate(felt);
    piece.cube([x - 130.0, foot - 90.0, z + 130.0], [x + 130.0, foot + 44.0, z + 330.0], 200.0, STONE, STONE_SIDE, false);
    piece
}

/// the pieces of the level, for its model on the level select
pub(crate) fn shapes() -> Vec<(&'static str, Piece)> {
    own().into_iter().map(|one| (one.name, one.piece)).collect()
}

fn own() -> Vec<Own> {
    use std::f32::consts::{FRAC_PI_2, TAU};
    let one = |name, piece, picture| Own { name, like: LIKE, piece, picture };
    let mut ground = Piece::default();
    ground.field([-7000.0, -7000.0], 500.0, [28, 28], 700.0, &dunes, &|x, z, up| {
        let far = (x - POOL[0]).hypot(z - POOL[1]);
        let tint = mix(SHADE, SAND, (up[1] - 0.80) * 5.0);
        mix(mix(LEAF, SAND, 0.35), tint, (far - 900.0) / 500.0)
    });
    let [a, b, c, d] = MOAT;
    let wall = mix(SAND, SHADE, 0.55);
    // the pit's sides go up to the sand wherever that ends
    let mut edge = |from: [f32; 2], to: [f32; 2]| {
        let four = [[to[0], -900.0, to[1]], [from[0], -900.0, from[1]], [from[0], high(from[0], from[1]), from[1]], [to[0], high(to[0], to[1]), to[1]]];
        ground.quad(four, 700.0, [SHADE, SHADE, wall, wall], true);
    };
    for i in 0..4 {
        let x = |i: i32| a + 500.0 * i as f32;
        edge([x(i), b], [x(i + 1), b]);
        edge([x(i + 1), d], [x(i), d]);
    }
    for i in 0..6 {
        let z = |i: i32| b + 500.0 * i as f32;
        edge([c, z(i)], [c, z(i + 1)]);
        edge([a, z(i + 1)], [a, z(i)]);
    }

    let mut pyramid = Piece::default();
    for step in 0..6 {
        let (wide, low) = (1700.0 - step as f32 * 260.0, step as f32 * 260.0);
        pyramid.cube([-wide, low - 60.0, -wide], [wide, low + 260.0, wide], 500.0, STONE, mix(STONE_SIDE, CORAL, step as f32 * 0.05), false);
        // a band of tiles along each step
        let (w, y) = (wide + 4.0, low + 200.0);
        for four in [[[-w, y, w], [w, y, w], [w, y + 34.0, w], [-w, y + 34.0, w]], [[w, y, w], [w, y, -w], [w, y + 34.0, -w], [w, y + 34.0, w]], [[w, y, -w], [-w, y, -w], [-w, y + 34.0, -w], [w, y + 34.0, -w]], [[-w, y, -w], [-w, y, w], [-w, y + 34.0, w], [-w, y + 34.0, -w]]] {
            pyramid.quad(four, 500.0, [if step % 2 == 0 { TEAL } else { CORAL }; 4], false);
        }
    }
    // the slide on the north side, from the top down to the sand
    for (left, right, tint) in [(-200.0, 200.0, SAND)] {
        pyramid.quad([[right, 0.0, -3150.0], [left, 0.0, -3150.0], [left, 1566.0, -390.0], [right, 1566.0, -390.0]], 500.0, [mix(tint, SHADE, 0.3), mix(tint, SHADE, 0.3), tint, tint], true);
        pyramid.quad([[left, 0.0, -1700.0], [left, 0.0, -3150.0], [left, 1566.0, -390.0], [left, 0.0, -390.0]], 500.0, [STONE_SIDE; 4], true);
        pyramid.quad([[right, 0.0, -3150.0], [right, 0.0, -1700.0], [right, 0.0, -390.0], [right, 1566.0, -390.0]], 500.0, [STONE_SIDE; 4], true);
    }

    // two old walls in the north-west: up between them by jumping from one to the other
    for x in [-1810.0, -1310.0] {
        pyramid.cube([x, -60.0, -2560.0], [x + 120.0, 900.0, -2140.0], 500.0, STONE, STONE_SIDE, false);
    }

    let mut stones = Piece::default();
    for i in 0..12 {
        let turn = TAU * i as f32 / 12.0;
        // west stands in the quicksand's place: its stone is on the near side
        if i != 9 {
            stones.join(&hour(), turn, [turn.sin() * ROUND, high(turn.sin() * ROUND, turn.cos() * ROUND), turn.cos() * ROUND]);
        }
    }

    let mut trees = Piece::default();
    for (i, (x, z)) in [(-4700.0, 3300.0), (-4400.0, 4400.0), (-3300.0, 4750.0), (-2300.0, 4300.0), (-2350.0, 2850.0), (-4600.0, 2500.0), (3900.0, 3900.0), (4300.0, 1200.0), (3300.0, -3700.0)].into_iter().enumerate() {
        trees.join(&palm(560.0 + (i * 137 % 5) as f32 * 70.0), i as f32 * 1.9, [x, high(x, z) - 20.0, z]);
    }

    let mut lake = Piece::default();
    lake.lid([POOL[0], -70.0, POOL[1]], 1000.0, 20, 500.0, [0.30, 0.86, 0.84], false);
    // and from below
    let under: Vec<_> = lake.seen.iter().map(|&[a, b, c]| [a, c, b].map(|corner| crate::solid::Corner { up: [0.0, 1.0, 0.0], tint: [0.60, 0.98, 0.94], ..corner })).collect();
    lake.seen.extend(under);

    let mut quick = Piece::default();
    for (i, j) in (0..4).flat_map(|i| (0..6).map(move |j| (i, j))) {
        let (x, z) = (a + 500.0 * i as f32, b + 500.0 * j as f32);
        let sink = |x: f32, z: f32| [x, -150.0 - (((x - a) / (c - a) * std::f32::consts::PI).sin() * ((z - b) / (d - b) * std::f32::consts::PI).sin()) * 260.0, z];
        let tint = |v: V| mix([0.90, 0.56, 0.38], [0.52, 0.28, 0.36], (-150.0 - v[1]) / 260.0);
        let four = [sink(x, z + 500.0), sink(x + 500.0, z + 500.0), sink(x + 500.0, z), sink(x, z)];
        quick.quad(four, 400.0, four.map(tint), false);
    }

    // what the cool shade lifts out of the quicksand: a sunken colonnade
    let mut hall = Piece::default();
    hall.cube([-3900.0, -400.0, -800.0], [-2000.0, -20.0, -200.0], 400.0, STONE, STONE_SIDE, false);
    for i in 0..4 {
        for z in [-740.0, -260.0] {
            let (x, broken) = (-3750.0 + i as f32 * 520.0, if (i + (z > -500.0) as usize) % 3 == 0 { 210.0 } else { 520.0 });
            hall.ring([x, -20.0, z], 62.0, [x, broken, z], 52.0, 8, 260.0, [STONE_SIDE, STONE], true);
            hall.lid([x, broken, z], 52.0, 8, 260.0, STONE, true);
        }
    }
    hall.cube([-3850.0, 520.0, -830.0], [-2100.0, 610.0, -650.0], 400.0, TEAL, STONE_SIDE, true);

    // steps of light, up the pyramid's east side
    let mut light = Piece::default();
    for i in 0..12 {
        let y = 130.0 * (i + 1) as f32;
        let x = 1700.0 - (i / 2) as f32 * 260.0 + if i % 2 == 0 { 170.0 } else { -90.0 };
        let z = 900.0 - i as f32 * 150.0;
        light.cube([x - 110.0, y - 34.0, z - 130.0], [x + 110.0, y, z + 130.0], 400.0, [1.0, 0.96, 0.62], GOLD, true);
    }

    // and one farther out, for a leap
    light.cube([1180.0, 1526.0, -920.0], [1420.0, 1560.0, -680.0], 400.0, [1.0, 0.96, 0.62], GOLD, true);

    let mut camp = Piece::default();
    for (x, z, wide, tint) in [(3300.0, 4300.0, 330.0, CORAL), (4000.0, 3300.0, 270.0, TEAL)] {
        let y = high(x, z);
        for i in 0..8 {
            let spot = |j: usize| (TAU * j as f32 / 8.0).sin_cos();
            let ((s, c), (t, d)) = (spot(i), spot(i + 1));
            let tint = if i % 2 == 0 { tint } else { CREAM };
            let foot = |s: f32, c: f32, by: f32, up: f32| [x + s * wide * by, y + up, z + c * wide * by];
            camp.quad([foot(s, c, 1.0, -30.0), foot(t, d, 1.0, -30.0), foot(t, d, 0.92, 190.0), foot(s, c, 0.92, 190.0)], 200.0, [mix(tint, SHADE, 0.4), mix(tint, SHADE, 0.4), tint, tint], true);
            camp.quad([foot(s, c, 1.12, 175.0), foot(t, d, 1.12, 175.0), foot(t, d, 0.04, 470.0), foot(s, c, 0.04, 470.0)], 200.0, [tint; 4], true);
        }
        camp.ring([x, y + 440.0, z], 8.0, [x, y + 640.0, z], 6.0, 6, 100.0, [BARK, BARK], false);
    }
    // crates to climb on
    camp.cube([3650.0, high(3700.0, 4000.0) - 30.0, 3950.0], [3800.0, high(3700.0, 4000.0) + 150.0, 4100.0], 150.0, mix(BARK, SAND, 0.5), BARK, false);
    camp.cube([3670.0, high(3700.0, 4000.0) - 30.0, 3780.0], [3820.0, high(3700.0, 4000.0) + 80.0, 3930.0], 150.0, mix(BARK, SAND, 0.4), BARK, false);

    // the windmill behind the camp: its tower stands, its four wings turn and can be ridden
    let foot = high(MILL[0], MILL[2]) - 40.0;
    camp.ring([MILL[0], foot, MILL[2]], 230.0, [MILL[0], MILL[1] + 60.0, MILL[2]], 130.0, 10, 300.0, [mix(STONE, SHADE, 0.35), STONE], true);
    camp.ring([MILL[0], MILL[1] + 60.0, MILL[2]], 170.0, [MILL[0], MILL[1] + 260.0, MILL[2]], 10.0, 10, 200.0, [CORAL, mix(CORAL, GOLD, 0.4)], true);
    let mut wings = Piece::default();
    wings.cube([-46.0, -46.0, -40.0], [46.0, 46.0, 60.0], 200.0, BARK, BARK, true);
    for (x, y) in [(1.0f32, 0.0f32), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)] {
        // a beam out to a sail, and at its end a board
        let span = |a: f32, b: f32, side: f32, z: [f32; 2]| ([(x * a).min(x * b) - y.abs() * side, (y * a).min(y * b) - x.abs() * side, z[0]], [(x * a).max(x * b) + y.abs() * side, (y * a).max(y * b) + x.abs() * side, z[1]]);
        let (low, high) = span(40.0, 520.0, 12.0, [0.0, 24.0]);
        wings.cube(low, high, 200.0, BARK, BARK, true);
        let (low, high) = span(170.0, 500.0, 78.0, [24.0, 32.0]);
        wings.cube(low, high, 200.0, CREAM, if x == 0.0 { CREAM } else { TEAL }, true);
        let (low, high) = span(500.0, 540.0, 90.0, [-20.0, 190.0]);
        wings.cube(low, high, 200.0, GOLD, CORAL, true);
    }

    // the explorer's kites: they hang over the camp once he has his moonlight
    let mut kites = Piece::default();
    for (i, (x, y, z)) in [(2750.0, 230.0, 3500.0), (2500.0, 450.0, 3050.0), (2800.0, 670.0, 2650.0), (3250.0, 890.0, 2500.0), (3650.0, 1110.0, 2800.0), (3300.0, 1330.0, 3300.0)].into_iter().enumerate() {
        let tint = [CORAL, TEAL, GOLD][i % 3];
        kites.cube([x - 135.0, y - 26.0, z - 135.0], [x + 135.0, y, z + 135.0], 200.0, tint, mix(tint, SHADE, 0.35), true);
        kites.cube([x - 135.0, y, z - 14.0], [x + 135.0, y + 2.0, z + 14.0], 200.0, CREAM, CREAM, false);
        // its tail
        for j in 0..5 {
            let (down, sway) = (y - 40.0 - 46.0 * j as f32, (j as f32 * 1.1 + i as f32).sin() * 26.0);
            let four = [[x + sway - 20.0, down - 34.0, z], [x + sway + 20.0, down - 34.0, z], [x + sway + 20.0, down, z], [x + sway - 20.0, down, z]];
            let tint = [[if j % 2 == 0 { CREAM } else { tint }; 4]; 1][0];
            kites.quad(four, 100.0, tint, false);
            kites.quad([four[1], four[0], four[3], four[2]], 100.0, tint, false);
        }
    }

    // the needle on top: a gold pointer
    let mut needle = Piece::default();
    needle.quad([[-60.0, 1561.0, 330.0], [60.0, 1561.0, 330.0], [60.0, 1561.0, -200.0], [-60.0, 1561.0, -200.0]], 200.0, [GOLD; 4], false);
    for side in [-1.0, 1.0] {
        let four = [[side * 26.0, 1560.0, 330.0], [side * 26.0, 1560.0, 40.0], [side * 26.0, 1900.0, 40.0], [side * 26.0, 1590.0, 330.0]];
        needle.quad(if side > 0.0 { four } else { [four[1], four[0], four[3], four[2]] }, 200.0, [GOLD; 4], true);
    }
    needle.quad([[-26.0, 1590.0, 330.0], [26.0, 1590.0, 330.0], [26.0, 1900.0, 40.0], [-26.0, 1900.0, 40.0]], 200.0, [mix(GOLD, CREAM, 0.4); 4], true);
    needle.quad([[26.0, 1560.0, 40.0], [-26.0, 1560.0, 40.0], [-26.0, 1900.0, 40.0], [26.0, 1900.0, 40.0]], 200.0, [mix(GOLD, CORAL, 0.4); 4], true);

    // the sky, seen from inside: pale green overhead, apricot where it meets the sand, and a low sun as big as a hill
    let mut sky = Piece::default();
    let (deep, pale, warm, haze) = ([0.36, 0.72, 0.66], [0.72, 0.90, 0.72], [1.0, 0.86, 0.62], [0.99, 0.72, 0.50]);
    let rings = [(-FRAC_PI_2, haze), (-0.35, haze), (0.0, haze), (0.10, warm), (0.30, pale), (0.65, mix(pale, deep, 0.6)), (1.05, deep), (FRAC_PI_2, deep)];
    let far = 24000.0;
    for two in rings.windows(2) {
        let ((a, low), (b, up)) = (two[0], two[1]);
        for i in 0..24 {
            let spot = |tilt: f32, j: usize| {
                let (s, c) = (TAU * j as f32 / 24.0).sin_cos();
                [s * tilt.cos() * far, tilt.sin() * far, c * tilt.cos() * far]
            };
            sky.quad([spot(a, i + 1), spot(a, i), spot(b, i), spot(b, i + 1)], 9000.0, [low, low, up, up], false);
        }
    }
    let sun = |wide: f32, near: f32, middle: Rgb, edge: Rgb, sky: &mut Piece| {
        let (towards, up) = (0.42f32, 0.17f32);
        let mid = [towards.sin() * up.cos() * near, up.sin() * near, -towards.cos() * up.cos() * near];
        let (right, over) = ([towards.cos(), 0.0, towards.sin()], [0.0, 1.0, 0.0]);
        for i in 0..24 {
            let spot = |j: usize| {
                let (s, c) = (TAU * j as f32 / 24.0).sin_cos();
                [0, 1, 2].map(|k| mid[k] + (right[k] * c + over[k] * s) * wide)
            };
            let corner = |at: V, tint: Rgb| crate::solid::Corner { at, up: [0.0, 1.0, 0.0], uv: [0.0; 2], tint };
            sky.tri([corner(mid, middle), corner(spot(i), edge), corner(spot(i + 1), edge)], false);
        }
    };
    sun(5200.0, 23000.0, [1.0, 0.93, 0.70], warm, &mut sky);
    sun(3000.0, 22500.0, [1.0, 1.0, 0.92], [1.0, 0.97, 0.80], &mut sky);

    vec![
        one("ClaudeSand", ground, sand as fn(usize, usize) -> Rgb),
        one("ClaudePyramid", pyramid, stone),
        one("ClaudeStones", stones, stone),
        one("ClaudeCannon", cannon(), plain),
        crate::newworld::edge("ClaudeLimit"),
        one("ClaudePalms", trees, cloth),
        one("ClaudeLake", lake, water),
        one("ClaudeQuick", quick, sand),
        one("ClaudeHall", hall, stone),
        one("ClaudeLight", light, plain),
        one("ClaudeCamp", camp, cloth),
        one("ClaudeNeedle", needle, plain),
        one("ClaudeKites", kites, cloth),
        Own { name: "ClaudeWings", like: "InsideClockGearA", piece: wings, picture: cloth },
        one("ClaudeShadeA", shade(0.0), plain),
        one("ClaudeShadeB", shade(-FRAC_PI_2), plain),
        one("ClaudeShadeC", shade(FRAC_PI_2), plain),
        Own { name: "ClaudeSky", like: "SkyCloudSea", piece: sky, picture: plain },
    ]
}

fn key(name: &str) -> Text {
    name.as_bytes().into()
}
fn whole(value: i32) -> Rc<Node> {
    Rc::new(Node::Plain(0xD1, value as u32))
}
fn part(value: f32) -> Rc<Node> {
    Rc::new(Node::Plain(0xD2, value.to_bits()))
}

/// the windmill's hub
const MILL: V = [4500.0, 640.0, 2400.0];
/// where the one with the kites stands
pub const EXPLORER: V = [2500.0, 32.0, 3900.0];

pub(crate) struct Level {
    pub start: V,
    pub faces: f32,
    pub goal: V,
    pub things: Vec<Put>,
    /// water, and where one is lost
    pub areas: Vec<Put>,
}

/// the switches: the stones of nine and three o'clock
const NINE: i32 = 60;
const THREE: i32 = 61;

fn level() -> Level {
    let on = |name: &'static str, x: f32, up: f32, z: f32| put(name, [x, high(x, z) + up, z]);
    let mut things: Vec<Put> = ["ClaudeSand", "ClaudePyramid", "ClaudeStones", "ClaudePalms", "ClaudeLake", "ClaudeQuick", "ClaudeCamp", "ClaudeNeedle", "ClaudeKites", "ClaudeCannon", "ClaudeLimit", "ClaudeSky"].map(|name| put(name, [0.0; 3])).into();
    things.push(Put { args: &[("SwitchKill", NINE)], ..put("ClaudeShadeA", [0.0; 3]) });
    things.push(Put { args: &[("SwitchAppear", NINE)], ..put("ClaudeShadeB", [0.0; 3]) });
    things.push(Put { args: &[("SwitchAppear", THREE)], ..put("ClaudeShadeC", [0.0; 3]) });
    things.push(Put { args: &[("SwitchAppear", NINE)], ..put("ClaudeHall", [0.0; 3]) });
    things.push(Put { args: &[("SwitchAppear", THREE)], ..put("ClaudeLight", [0.0; 3]) });
    things.push(Put { args: &[("CameraId", 0)], from: "DesertRuinStage", ..put("EntranceCameraObj", [0.0; 3]) });
    // the two stones that can be struck
    things.push(Put { args: &[("SwitchA", NINE)], from: "DesertRuinStage", ..on("TrampleSwitch", -1700.0, 0.0, 2300.0) });
    things.push(Put { args: &[("SwitchA", THREE)], from: "DesertRuinStage", ..on("TrampleSwitch", ROUND, 96.0, 0.0) });
    // coins: on the stones, over the pool, around the needle
    for i in [0, 1, 2, 4, 5, 7, 8, 10, 11] {
        let (s, c) = (std::f32::consts::TAU * i as f32 / 12.0).sin_cos();
        things.push(on("Coin", s * ROUND, 150.0, c * ROUND));
    }
    for (x, z) in [(-3500.0, 3500.0), (-3200.0, 3650.0), (-3800.0, 3350.0)] {
        things.push(put("Coin", [x, -330.0, z]));
    }
    for x in [-3500.0, -3000.0, -2500.0] {
        things.push(Put { args: &[("SwitchAppear", NINE)], from: "BattleShipKillerStage", ..put("Coin", [x, 60.0, -500.0]) });
    }
    for (x, z) in [(2300.0, 2900.0), (2600.0, 3000.0), (-1200.0, 3900.0), (-900.0, 4000.0), (3000.0, -2600.0), (3300.0, -2500.0)] {
        things.push(on("Kuribo", x, 10.0, z));
    }
    for (x, z) in [(-700.0, 2250.0), (800.0, 2300.0), (0.0, -3600.0)] {
        things.push(Put { from: "BoomerangMountainStage", ..on("SamboHead", x, 10.0, z) });
    }
    things.push(Put { args: &[("Arg0", 2), ("Arg1", 200)], from: "InsideClockSpStage", ..put("ClaudeWings", [MILL[0], MILL[1], MILL[2] + 190.0]) });
    // a launcher at the quicksand's south end: whoever is a Bullet Bill crosses it
    things.push(Put { turned: 180.0, args: &[("SwitchAppear", -1)], from: "BalanceTruckSp2Stage", ..on("KillerGenerator", CANNON[0], 60.0, CANNON[1]) });
    things.push(Put { args: &[("Arg0", 0)], ..put("CoinCollect", [-3700.0, 720.0, -740.0]) });
    things.push(Put { args: &[("Arg0", 1)], ..on("CoinCollect", 3725.0, 260.0, 4025.0) });
    things.push(Put { args: &[("Arg0", 2)], ..put("CoinCollect", [0.0, 940.0, -1250.0]) });
    things.push(Put { turned: 215.0, from: "BridgePukupukuStage", args: &[("SwitchAppear", -1)], ..put("Kinopio", EXPLORER) });
    for (name, spot) in crate::moons::NAMES.iter().zip(crate::moons::SPOTS.iter().find(|level| level.stage == STAGE).map_or(&[][..], |level| level.spots)) {
        things.push(Put { args: &[("Arg1", crate::moons::TURN)], ..put(name, spot.map(f32::from)) });
    }
    things.push(Put { from: "DesertRuinStage", ..on("RestartObj", 1500.0, 0.0, 2900.0) });
    Level {
        start: [0.0, high(0.0, 4600.0) + 20.0, 4600.0],
        faces: 180.0,
        goal: [0.0, 1560.0, -230.0],
        things,
        areas: vec![Put { scale: 2.0, ..put("WaterArea", [POOL[0], -2070.0, POOL[1]]) }, Put { scale: 40.0, ..put("DeathArea", [0.0, -40700.0, 0.0]) }],
    }
}

fn placed(like: &BTreeMap<Text, Rc<Node>>, at: V, turned: f32, scale: f32) -> BTreeMap<Text, Rc<Node>> {
    let mut thing = like.clone();
    let turn = [0.0, turned, 0.0];
    for i in 0..3 {
        thing.insert(key(["pos_x", "pos_y", "pos_z"][i]), part(at[i]));
        thing.insert(key(["dir_x", "dir_y", "dir_z"][i]), part(turn[i]));
        thing.insert(key(["scale_x", "scale_y", "scale_z"][i]), part(scale));
    }
    thing
}

/// a number of a thing's
fn number(parts: &BTreeMap<Text, Rc<Node>>, name: &str) -> Option<i32> {
    if let Node::Plain(0xD1, value) = &**parts.get(name.as_bytes())? { Some(*value as i32) } else { None }
}
fn size(parts: &BTreeMap<Text, Rc<Node>>) -> f32 {
    if let Some(Node::Plain(0xD2, value)) = parts.get(b"scale_x".as_slice()).map(|part| &**part) { f32::from_bits(*value) } else { 0.0 }
}

/// the lists of a stage, now those of this level. What each kind is made like is looked for in `like`, and only `full` gets things
fn furnish(infos: &mut BTreeMap<Text, Rc<Node>>, like: &BTreeMap<Text, Rc<Node>>, level: &Level, others: &Others, full: bool) -> Option<()> {
    let find = |list: &str, fits: &dyn Fn(&BTreeMap<Text, Rc<Node>>) -> bool| -> Option<BTreeMap<Text, Rc<Node>>> {
        let Node::List(all) = &**like.get(list.as_bytes())? else { return None };
        all.iter().find_map(|one| if let Node::Parts(parts) = &**one { fits(parts).then(|| parts.clone()) } else { None })
    };
    let called = |parts: &BTreeMap<Text, Rc<Node>>, is: &str| matches!(parts.get(b"name".as_slice()).map(|name| &**name), Some(Node::Text(name)) if **name == *is.as_bytes());
    let list = |all: Vec<BTreeMap<Text, Rc<Node>>>| Rc::new(Node::List(if full { all.into_iter().map(|one| Rc::new(Node::Parts(one))).collect() } else { Vec::new() }));
    let start = placed(&find("StartInfo", &|one| number(one, "MarioNo") == Some(0))?, level.start, level.faces, 1.0);
    let pole = placed(&find("GoalObjInfo", &|_| true)?, level.goal, 0.0, 1.0);
    let camera = placed(&find("CameraAreaInfo", &|one| number(one, "CameraId") == Some(1))?, [0.0, -8000.0, 0.0], 0.0, 60.0);
    let mut coin = find("ObjInfo", &|one| called(one, "Coin"))?;
    for (name, value) in &mut coin {
        *value = match &**value {
            Node::Plain(0xD1, _) if name.starts_with(b"Arg") || name.starts_with(b"Switch") || name.ends_with(b"Id") || name.starts_with(b"Shape") || name.starts_with(b"Generate") => whole(-1),
            Node::List(_) | Node::Parts(_) => whole(0),
            other => Rc::new(other.clone()),
        };
    }
    let things = (9000..).zip(&level.things).map(|(count, one)| {
        let mut thing = placed(others.get(&(one.from, one.name)).unwrap_or(&coin), one.at, one.turned, one.scale);
        for own in ["SwitchA", "SwitchB", "SwitchAppear", "SwitchKill", "SwitchDeadOn", "ViewId", "CameraId", "ClippingGroupId", "GenerateParent"] {
            thing.insert(key(own), whole(-1));
        }
        for own in ["LayerName", "MultiFileName", "Rail"] {
            thing.insert(key(own), coin.get(own.as_bytes()).cloned().unwrap_or(whole(0)));
        }
        thing.insert(key("name"), Rc::new(Node::Text(key(one.name))));
        thing.insert(key("l_id"), whole(count));
        for (name, value) in one.args {
            thing.insert(key(name), whole(*value));
        }
        thing
    }).collect();
    let areas = (9900..).zip(&level.areas).map(|(count, one)| {
        let mut area = placed(&find("AreaObjInfo", &|parts| called(parts, one.name))?, one.at, 0.0, one.scale);
        area.insert(key("l_id"), whole(count));
        Some(area)
    }).collect::<Option<Vec<_>>>()?;
    *infos = BTreeMap::from([(key("AreaObjInfo"), list(areas)), (key("CameraAreaInfo"), list(vec![camera])), (key("StartInfo"), list(vec![start])), (key("GoalObjInfo"), list(vec![pole])), (key("ObjInfo"), list(things))]);
    Some(())
}

/// every list of a stage: first all of them together, then layer by layer
fn lists(stage: &[u8], change: &dyn Fn(&mut BTreeMap<Text, Rc<Node>>, &BTreeMap<Text, Rc<Node>>, bool) -> Option<()>) -> Option<Vec<u8>> {
    let mut root = read(stage)?;
    let Node::Parts(parts) = &mut root else { return None };
    let Node::Parts(all) = Rc::make_mut(parts.get_mut(b"AllInfos".as_slice())?) else { return None };
    let like = all.clone();
    change(all, &like, true)?;
    if let Node::List(layers) = Rc::make_mut(parts.get_mut(b"LayerInfos".as_slice())?) {
        for (which, layer) in layers.iter_mut().enumerate() {
            if let Node::Parts(layer) = Rc::make_mut(layer) {
                if let Some(Node::Parts(infos)) = layer.get_mut(b"Infos".as_slice()).map(Rc::make_mut) {
                    change(infos, &like, which == 0)?;
                }
            }
        }
    }
    Some(write(root))
}

/// what the game has in other stages: by stage and name
type Others = BTreeMap<(&'static str, &'static str), BTreeMap<Text, Rc<Node>>>;

/// the first thing of a name in a stage
fn first(stage: &[u8], is: &str) -> Option<BTreeMap<Text, Rc<Node>>> {
    let Node::Parts(root) = read(stage)? else { return None };
    let Node::Parts(all) = &**root.get(b"AllInfos".as_slice())? else { return None };
    let Node::List(all) = &**all.get(b"ObjInfo".as_slice())? else { return None };
    all.iter().find_map(|one| match &**one {
        Node::Parts(parts) if matches!(parts.get(b"name".as_slice()).map(|name| &**name), Some(Node::Text(name)) if **name == *is.as_bytes()) => Some(parts.clone()),
        _ => None,
    })
}

fn staged(stage: &[u8], level: &Level, others: &Others) -> Option<Vec<u8>> {
    lists(stage, &|infos, like, full| furnish(infos, like, level, others, full))
}

/// the camera of the whole level: lower and farther away than the game's in the desert, for the view
pub(crate) fn seen_from(params: &[u8]) -> Option<Vec<u8>> {
    let mut root = read(params)?;
    let Node::Parts(parts) = &mut root else { return None };
    let Node::List(all) = Rc::make_mut(parts.get_mut(b"CameraParams".as_slice())?) else { return None };
    for one in all {
        let Node::Parts(one) = Rc::make_mut(one) else { continue };
        if matches!(one.get(b"UserName".as_slice()).map(|name| &**name), Some(Node::Text(name)) if **name == *b"Entrance") {
            for (name, value) in [("AngleH", 0.0), ("AngleV", 6.0), ("Distance", 1250.0), ("UpOffset", 260.0)] {
                one.insert(key(name), part(value));
            }
        } else if number(one, "UserGroupId") == Some(1) {
            for (name, value) in [("HighAngle", 17.0), ("LowAngle", 9.0), ("PullDistance", 1050.0), ("PushDistance", 950.0), ("UpOffset", 170.0)] {
                one.insert(key(name), part(value));
            }
        }
    }
    Some(write(root))
}

/// the lights and the haze: those of the whole level stay, the small ones were for places that aren't here
fn lit(stage: &[u8]) -> Option<Vec<u8>> {
    lists(stage, &|infos, like, full| {
        let Some(Node::List(all)) = like.get(b"AreaObjInfo".as_slice()).map(|list| &**list) else { return None };
        let wide = all.iter().filter(|one| full && matches!(&***one, Node::Parts(parts) if size(parts) > 40.0 && number(parts, "Arg0") == Some(1))).cloned().collect();
        *infos = BTreeMap::from([(key("AreaObjInfo"), Rc::new(Node::List(wide)))]);
        Some(())
    })
}

/// the table of what the game's names are made of, w/ ours in it
/// that table w/ all of our names in it: the new bosses' too, whichever of both is on
pub(crate) fn table(packed: &[u8]) -> Option<Vec<u8>> {
    let mut files = narc_files(packed)?;
    let new: Vec<_> = own().iter().chain(&crate::marsh::own()).chain(&crate::orchard::own()).chain(&crate::reef::own()).chain(&crate::kiln::own()).chain(&crate::glacier::own()).chain(&crate::folds::own()).chain(&crate::board::own()).chain(&crate::canyon::own()).chain(&crate::library::own()).chain(&crate::marble::own()).chain(&crate::harbor::own()).chain(&crate::train::own()).map(|one| (one.name, one.like)).chain(crate::knuckle::NAMES.into_iter().chain(crate::broode::NAMES).map(|name| (name, crate::knuckle::LIKE))).chain(crate::spark::names()).chain(crate::zip::names()).chain(crate::dots::names()).chain(crate::kingdom::names()).chain(crate::alive::names()).collect();
    for (_, bytes) in &mut files {
        *bytes = names(bytes, &new)?;
    }
    Some(narc(&files))
}

fn names(table: &[u8], new: &[(&str, &str)]) -> Option<Vec<u8>> {
    let mut root = read(table)?;
    let all = things(&mut root, &[])?;
    for (name, like) in new {
        let class = all.iter().find_map(|thing| {
            let Node::Parts(parts) = &**thing else { return None };
            matches!(&**parts.get(b"ObjectName".as_slice())?, Node::Text(name) if **name == *like.as_bytes()).then(|| parts.get(b"ClassName".as_slice()).cloned()).flatten()
        })?;
        all.push(Rc::new(Node::Parts(BTreeMap::from([(key("ClassName"), class), (key("ObjectName"), Rc::new(Node::Text(key(name))))]))));
    }
    // the game may look names up by halves
    all.sort_by_key(|one| if let Node::Parts(parts) = &**one { parts.get(b"ObjectName".as_slice()).and_then(|name| if let Node::Text(name) = &**name { Some(name.clone()) } else { None }) } else { None });
    Some(write(root))
}

/// a level's three files, w/ the haze and lights of a stage of the game's
#[allow(clippy::type_complexity)]
pub(crate) fn stage(stage_name: &str, level: &Level, design: &str, file: &dyn Fn(String) -> Result<Vec<u8>, String>, lay: &dyn Fn(String, Vec<u8>) -> Result<(), String>, view: &dyn Fn(&[u8]) -> Option<Vec<u8>>) -> Result<(), String> {
    let mut others = Others::new();
    for one in level.things.iter().filter(|one| !one.from.is_empty()) {
        if !others.contains_key(&(one.from, one.name)) {
            let files = narc_files(&file(format!("StageData/{}Map1.szs", one.from))?).ok_or("no archive")?;
            let found = files.iter().find(|(name, _)| name == "StageData.byml").and_then(|(_, bytes)| first(bytes, if one.name == "ClaudeWings" { "InsideClockGearA" } else { one.name })).ok_or(format!("{} has no {}", one.from, one.name))?;
            others.insert((one.from, one.name), found);
        }
    }
    for part in ["Map1", "Design1", "Sound1"] {
        let mut files = narc_files(&file(format!("StageData/{}{part}.szs", if part == "Design1" { design } else { BASE }))?).ok_or("no archive")?;
        for (name, bytes) in &mut files {
            if name == "CameraParam.byml" {
                *bytes = view(bytes).ok_or("no camera")?;
            }
            if name == "StageData.byml" {
                *bytes = match part {
                    "Map1" => staged(bytes, level, &others),
                    "Design1" => lit(bytes),
                    _ => lists(bytes, &|infos, _, _| {
                        infos.clear();
                        Some(())
                    }),
                }
                .ok_or(format!("{BASE}{part} isn't what it should be"))?;
            }
        }
        lay(format!("StageData/{stage_name}{part}.szs"), narc(&files))?;
    }
    Ok(())
}

pub(crate) fn make(title: &Title, mods: &Path) {
    let note = mods.join("new-world.txt");
    if std::fs::read_to_string(&note).is_ok_and(|have| have.trim() == VERSION) {
        return;
    }
    let file = |name: String| -> Result<Vec<u8>, String> {
        let romfs = title.romfs.as_ref().ok_or("no files")?;
        let file = romfs.lookup(&name).map_err(|error| format!("{name}: {error}"))?;
        let bytes = title.read_romfs(&file, 0, file.data_size as usize).ok_or("a file ends early")?;
        crate::smo::unpack(bytes).ok_or(format!("{name} isn't packed"))
    };
    let made = || -> Result<(), String> {
        let romfs = mods.join("romfs");
        let lay = |name: String, bytes: Vec<u8>| -> Result<(), String> {
            let to = romfs.join(name);
            std::fs::create_dir_all(to.parent().ok_or("no folder")?).map_err(|error| error.to_string())?;
            std::fs::write(to, pack(&bytes)).map_err(|error| error.to_string())
        };
        let own: Vec<_> = own().into_iter().chain(crate::marsh::own()).chain(crate::orchard::own()).chain(crate::reef::own()).chain(crate::kiln::own()).chain(crate::glacier::own()).chain(crate::folds::own()).chain(crate::board::own()).chain(crate::canyon::own()).chain(crate::library::own()).chain(crate::marble::own()).chain(crate::harbor::own()).chain(crate::train::own()).collect();
        let look = std::env::var("NW_LIKE").unwrap_or("LiftTeresaPushWallLarge".to_owned());
        let look = narc_files(&file(format!("ObjectData/{look}.szs"))?).ok_or("no archive")?.into_iter().find(|(name, _)| name.ends_with(".bcmdl")).ok_or("no model")?.1;
        for one in &own {
            let mut files = narc_files(&file(format!("ObjectData/{}.szs", one.like))?).ok_or("no archive")?;
            for (name, bytes) in &mut files {
                match name.rsplit('.').next() {
                    Some("bcmdl") => *bytes = model(&look, &one.piece, &one.picture).ok_or(format!("{}: no model", one.name))?,
                    // what the game's own see-through walls say: nobody jumps off them
                    Some("pa") if one.name.ends_with("Limit") => bytes.get_mut(WALLS..WALLS + 4).ok_or("no walls")?.copy_from_slice(&0x8_0000u32.to_le_bytes()),
                    Some("pa") if one.like == LIKE => dry(bytes, floor(one.name)).ok_or(format!("{}: no floors", one.name))?,
                    Some("kcl") => *bytes = collision(if one.piece.felt.is_empty() { &NOWHERE } else { &one.piece.felt }).ok_or(format!("{}: nothing to stand on", one.name))?,
                    _ => {}
                }
                *name = name.replace(one.like, one.name);
            }
            files.sort_by(|a, b| a.0.cmp(&b.0));
            lay(format!("ObjectData/{}.szs", one.name), narc(&files))?;
        }
        lay("SystemData/CreatorClassNameTable.szs".to_owned(), table(&file("SystemData/CreatorClassNameTable.szs".to_owned())?).ok_or("the table of names isn't what it should be")?)?;
        let name = std::env::var("ZAKURO_CLAUDE").ok().filter(|name| name.ends_with("Stage") && !mods.ends_with("claude-world")).unwrap_or(STAGE.to_owned());
        stage(&name, &level(), BASE, &file, &lay, &seen_from)?;
        let marsh = std::env::var("ZAKURO_MARSH").ok().filter(|name| name.ends_with("Stage") && !mods.ends_with("claude-world")).unwrap_or(crate::marsh::STAGE.to_owned());
        stage(&marsh, &crate::marsh::level(), BASE, &file, &lay, &seen_from)?;
        let orchard = std::env::var("ZAKURO_ORCHARD").ok().filter(|name| name.ends_with("Stage") && !mods.ends_with("claude-world")).unwrap_or(crate::orchard::STAGE.to_owned());
        stage(&orchard, &crate::orchard::level(), BASE, &file, &lay, &seen_from)?;
        let reef = std::env::var("ZAKURO_REEF").ok().filter(|name| name.ends_with("Stage") && !mods.ends_with("claude-world")).unwrap_or(crate::reef::STAGE.to_owned());
        stage(&reef, &crate::reef::level(), BASE, &file, &lay, &seen_from)?;
        let kiln = std::env::var("ZAKURO_KILN").ok().filter(|name| name.ends_with("Stage") && !mods.ends_with("claude-world")).unwrap_or(crate::kiln::STAGE.to_owned());
        stage(&kiln, &crate::kiln::level(), BASE, &file, &lay, &seen_from)?;
        let glacier = std::env::var("ZAKURO_GLACIER").ok().filter(|name| name.ends_with("Stage") && !mods.ends_with("claude-world")).unwrap_or(crate::glacier::STAGE.to_owned());
        stage(&glacier, &crate::glacier::level(), BASE, &file, &lay, &seen_from)?;
        let folds = std::env::var("ZAKURO_FOLDS").ok().filter(|name| name.ends_with("Stage") && !mods.ends_with("claude-world")).unwrap_or(crate::folds::STAGE.to_owned());
        stage(&folds, &crate::folds::level(), BASE, &file, &lay, &seen_from)?;
        let board = std::env::var("ZAKURO_BOARD").ok().filter(|name| name.ends_with("Stage") && !mods.ends_with("claude-world")).unwrap_or(crate::board::STAGE.to_owned());
        stage(&board, &crate::board::level(), BASE, &file, &lay, &seen_from)?;
        let canyon = std::env::var("ZAKURO_CANYON").ok().filter(|name| name.ends_with("Stage") && !mods.ends_with("claude-world")).unwrap_or(crate::canyon::STAGE.to_owned());
        stage(&canyon, &crate::canyon::level(), BASE, &file, &lay, &seen_from)?;
        let library = std::env::var("ZAKURO_LIBRARY").ok().filter(|name| name.ends_with("Stage") && !mods.ends_with("claude-world")).unwrap_or(crate::library::STAGE.to_owned());
        stage(&library, &crate::library::level(), BASE, &file, &lay, &seen_from)?;
        let marble = std::env::var("ZAKURO_MARBLE").ok().filter(|name| name.ends_with("Stage") && !mods.ends_with("claude-world")).unwrap_or(crate::marble::STAGE.to_owned());
        stage(&marble, &crate::marble::level(), BASE, &file, &lay, &seen_from)?;
        let harbor = std::env::var("ZAKURO_HARBOR").ok().filter(|name| name.ends_with("Stage") && !mods.ends_with("claude-world")).unwrap_or(crate::harbor::STAGE.to_owned());
        stage(&harbor, &crate::harbor::level(), BASE, &file, &lay, &seen_from)?;
        let train = std::env::var("ZAKURO_TRAIN").ok().filter(|name| name.ends_with("Stage") && !mods.ends_with("claude-world")).unwrap_or(crate::train::STAGE.to_owned());
        stage(&train, &crate::train::level(), BASE, &file, &lay, &seen_from)?;
        let levels = [&name, &marsh, &orchard, &reef, &kiln, &glacier, &folds, &board, &canyon, &library, &marble, &harbor, &train].map(|name| name.as_str());
        lay("SoundData/BgmTable.szs".to_owned(), crate::tunes::table(&file("SoundData/BgmTable.szs".to_owned())?, &levels, crate::kingdom::CAP).ok_or("the list of music isn't what it should be")?)?;
        crate::tunes::lay(mods)?;
        std::fs::write(&note, VERSION).map_err(|error| error.to_string())
    };
    match made() {
        Ok(()) => log::info!("new world: made"),
        Err(error) => log::warn!("new world: not made, {error}"),
    }
}
