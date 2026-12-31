//! the Claude world's fifth level, Kiln Town: a town of glazed jars on a table of red rock. Two small ovens stand on its terraces;
//! lit, each one bakes soft clay into steps, first to the other terrace, then around the great kiln. All drawn here, from nothing.
use crate::newworld::{mix, noise, put, Level, Own, Put, Rgb, LIKE};
use crate::solid::{Piece, V};
use std::f32::consts::{FRAC_PI_2, TAU};

pub const STAGE: &str = "ClaudeKilnStage";
/// where the potter stands
pub const KEEPER: V = [650.0, 0.0, 2700.0];

const ROCK: Rgb = [0.62, 0.30, 0.26];
const PAVE: Rgb = [0.90, 0.66, 0.50];
const CLAY: Rgb = [0.84, 0.48, 0.34];
const GLAZE: Rgb = [0.18, 0.50, 0.56];
const HONEY: Rgb = [0.98, 0.76, 0.36];
const MILK: Rgb = [0.98, 0.92, 0.84];
const SOOT: Rgb = [0.30, 0.20, 0.22];
const EMBER: Rgb = [1.0, 0.52, 0.22];

/// the terraces' tops, the great kiln's middle and its top
const EAST: f32 = 350.0;
const WEST: f32 = 500.0;
const KILN: f32 = -1700.0;
const TOP: f32 = 1420.0;
const FIRST: i32 = 60;
const SECOND: i32 = 61;

fn tiles(x: usize, y: usize) -> Rgb {
    let edge = x % 16 == 0 || y % 16 == 0;
    [if edge { 0.72 } else { 0.90 + noise(x / 16, y / 16, 1) * 0.10 }; 3]
}
fn glazed(x: usize, y: usize) -> Rgb {
    [0.86 + noise(x, y / 4, 7) * 0.14; 3]
}
fn plain(_: usize, _: usize) -> Rgb {
    [1.0; 3]
}

/// a jar on the ground: how wide its belly is, how tall it is, its clay and the glaze that ran down from its rim
fn jar(wide: f32, tall: f32, clay: Rgb, glaze: Rgb) -> Piece {
    let mut piece = Piece::default();
    let rows = [(0.0, 0.62, clay), (0.30, 0.98, clay), (0.55, 1.0, mix(clay, glaze, 0.4)), (0.80, 0.72, glaze), (0.92, 0.60, glaze), (1.0, 0.74, MILK)];
    for two in rows.windows(2) {
        piece.ring([0.0, two[0].0 * tall, 0.0], two[0].1 * wide, [0.0, two[1].0 * tall, 0.0], two[1].1 * wide, 12, 260.0, [two[0].2, two[1].2], true);
    }
    piece.lid([0.0, tall, 0.0], wide * 0.74, 12, 260.0, mix(glaze, SOOT, 0.4), true);
    piece
}

/// a baked step: a flat pot, its rim at the given place
fn pot(piece: &mut Piece, at: V, wide: f32, glaze: Rgb) {
    piece.ring([at[0], at[1] - 110.0, at[2]], wide * 0.6, [at[0], at[1] - 24.0, at[2]], wide, 12, 220.0, [CLAY, glaze], true);
    piece.ring([at[0], at[1] - 24.0, at[2]], wide, at, wide, 12, 220.0, [glaze, MILK], true);
    piece.lid(at, wide, 12, 220.0, mix(glaze, MILK, 0.35), true);
}

/// up to the west terrace, and around the great kiln
fn west(which: usize) -> V {
    [-950.0 - which as f32 * 340.0, 120.0 + which as f32 * 108.0, 400.0]
}
fn around(which: usize) -> V {
    let (s, c) = (which as f32 * TAU / 14.0).sin_cos();
    [s * 1150.0, 120.0 + which as f32 * 106.0, KILN + c * 1150.0]
}

pub(crate) fn own() -> Vec<Own> {
    let one = |name, piece, picture| Own { name, like: LIKE, piece, picture };
    // the table: the square, its two terraces and a step down to the south where he arrives
    let mut ground = Piece::default();
    ground.cube([-3500.0, -1300.0, -3500.0], [3500.0, 0.0, 3400.0], 640.0, PAVE, ROCK, false);
    ground.cube([-3500.0, -10.0, -700.0], [-2200.0, WEST, 1500.0], 640.0, mix(PAVE, HONEY, 0.4), ROCK, false);
    ground.cube([2200.0, -10.0, -700.0], [3500.0, EAST, 1500.0], 640.0, mix(PAVE, HONEY, 0.4), ROCK, false);
    // a low wall along the edge, open in the south
    for (a, b) in [([-3500.0, -3500.0], [3500.0, -3380.0]), ([-3500.0, -3380.0], [-3380.0, -700.0]), ([3380.0, -3380.0], [3500.0, -700.0]), ([-3500.0, 1500.0], [-3380.0, 3400.0]), ([3380.0, 1500.0], [3500.0, 3400.0])] {
        ground.cube([a[0], -10.0, a[1]], [b[0], 110.0, b[1]], 320.0, GLAZE, mix(GLAZE, ROCK, 0.4), false);
    }

    // the great kiln, like a bottle: its flagpole is on the shoulder that goes around the neck
    let mut kiln = Piece::default();
    kiln.ring([0.0, -10.0, KILN], 860.0, [0.0, 700.0, KILN], 820.0, 18, 420.0, [mix(CLAY, SOOT, 0.4), CLAY], true);
    kiln.ring([0.0, 700.0, KILN], 820.0, [0.0, TOP, KILN], 780.0, 18, 420.0, [CLAY, HONEY], true);
    kiln.lid([0.0, TOP, KILN], 780.0, 18, 420.0, mix(PAVE, MILK, 0.4), true);
    kiln.ring([0.0, TOP, KILN - 330.0], 300.0, [0.0, TOP + 520.0, KILN - 330.0], 190.0, 14, 420.0, [CLAY, SOOT], true);
    kiln.lid([0.0, TOP + 520.0, KILN - 330.0], 190.0, 14, 420.0, EMBER, true);
    // its mouth glows to the south
    for (wide, out, tint) in [(260.0, 866.0, SOOT), (190.0, 870.0, EMBER)] {
        kiln.quad([[-wide, 0.0, KILN + out], [wide, 0.0, KILN + out], [wide * 0.8, wide * 1.7, KILN + out - 14.0], [-wide * 0.8, wide * 1.7, KILN + out - 14.0]], 420.0, [tint; 4], false);
    }

    // the houses: great jars with doors
    let mut town = Piece::default();
    for (i, (x, z, up)) in [(-2700.0, 2500.0, 0.0), (-1500.0, 2900.0, 0.0), (2500.0, 2600.0, 0.0), (1550.0, 1900.0, 0.0), (-2950.0, 1050.0, WEST), (2950.0, -250.0, EAST), (2500.0, -2400.0, 0.0), (-2500.0, -2500.0, 0.0)].into_iter().enumerate() {
        let (wide, tall) = (330.0 + (i * 3 % 4) as f32 * 40.0, 560.0 + (i * 5 % 4) as f32 * 90.0);
        town.join(&jar(wide, tall, [CLAY, MILK, HONEY][i % 3], [GLAZE, HONEY, GLAZE][i % 3]), i as f32, [x, up - 6.0, z]);
        town.quad([[x - 80.0, up, z + wide * 0.99], [x + 80.0, up, z + wide * 0.99], [x + 80.0, up + 210.0, z + wide * 1.04], [x - 80.0, up + 210.0, z + wide * 1.04]], 260.0, [SOOT; 4], false);
    }
    // pots to climb that were baked long ago, up to the east terrace
    for i in 0..3 {
        pot(&mut town, [1150.0 + i as f32 * 340.0, 110.0 + i as f32 * 105.0, 400.0], 180.0, HONEY);
    }
    // the two small ovens, each behind its switch
    for (x, up) in [(2850.0, EAST), (-2850.0, WEST)] {
        town.join(&jar(190.0, 330.0, CLAY, SOOT), 0.0, [x, up - 6.0, 750.0]);
    }

    // where the steps will be: puddles of soft clay
    let mut soft = Piece::default();
    for [x, y, z] in (0..4).map(west).chain((0..13).map(around)) {
        if y < 240.0 {
            soft.lid([x, 4.0, z], 190.0, 12, 220.0, mix(CLAY, ROCK, 0.5), false);
        }
    }

    let mut first = Piece::default();
    (0..4).for_each(|i| pot(&mut first, west(i), 185.0, if i % 2 == 0 { GLAZE } else { HONEY }));
    let mut second = Piece::default();
    (0..13).for_each(|i| pot(&mut second, around(i), 240.0, [GLAZE, HONEY, MILK][i % 3]));

    // the potter's thank-you: a stack of bowls that got out of hand
    let mut bowls = Piece::default();
    for i in 0..6 {
        let (s, c) = (i as f32 * 1.05).sin_cos();
        pot(&mut bowls, [-700.0 + s * 420.0, 120.0 + i as f32 * 118.0, 2300.0 + c * 420.0], 165.0, [MILK, GLAZE][i % 2]);
    }

    // the sky from inside: smoke and gold, dark at the top
    let mut sky = Piece::default();
    let (haze, gold, smoke, dark) = ([0.84, 0.46, 0.36], [0.98, 0.70, 0.44], [0.66, 0.44, 0.46], [0.34, 0.26, 0.38]);
    let spot = |tilt: f32, turn: f32| [turn.sin() * tilt.cos() * 24000.0, tilt.sin() * 24000.0, turn.cos() * tilt.cos() * 24000.0];
    for two in [(-FRAC_PI_2, haze), (-0.25, haze), (0.06, gold), (0.34, smoke), (0.95, dark), (FRAC_PI_2, dark)].windows(2) {
        let ((a, low), (b, up)) = (two[0], two[1]);
        for i in 0..24 {
            let turn = |j: i32| TAU * j as f32 / 24.0;
            sky.quad([spot(a, turn(i + 1)), spot(a, turn(i)), spot(b, turn(i)), spot(b, turn(i + 1))], 9000.0, [low, low, up, up], false);
        }
    }

    vec![
        one("KilnGround", ground, tiles as fn(usize, usize) -> Rgb),
        one("KilnGreat", kiln, tiles),
        one("KilnTown", town, glazed),
        one("KilnSoft", soft, plain),
        one("KilnStepsA", first, glazed),
        one("KilnStepsB", second, glazed),
        one("KilnBowls", bowls, glazed),
        Own { name: "KilnSky", like: "SkyCloudSea", piece: sky, picture: plain },
    ]
}

pub(crate) fn level() -> Level {
    let mut things: Vec<Put> = ["KilnGround", "KilnGreat", "KilnTown", "KilnSoft", "KilnBowls", "KilnSky"].map(|name| put(name, [0.0; 3])).into();
    things.push(Put { args: &[("SwitchAppear", FIRST)], ..put("KilnStepsA", [0.0; 3]) });
    things.push(Put { args: &[("SwitchAppear", SECOND)], ..put("KilnStepsB", [0.0; 3]) });
    things.push(Put { args: &[("CameraId", 0)], from: "DesertRuinStage", ..put("EntranceCameraObj", [0.0; 3]) });
    things.push(Put { args: &[("SwitchA", FIRST)], from: "DesertRuinStage", ..put("TrampleSwitch", [2850.0, EAST, 1150.0]) });
    things.push(Put { args: &[("SwitchA", SECOND)], from: "DesertRuinStage", ..put("TrampleSwitch", [-2650.0, WEST, 300.0]) });
    for i in 0..3 {
        things.push(put("Coin", [1150.0 + i as f32 * 340.0, 240.0 + i as f32 * 105.0, 400.0]));
        things.push(put("Coin", [0.0, 130.0, 2000.0 - i as f32 * 300.0]));
    }
    for i in [2, 5, 8, 11] {
        let [x, y, z] = around(i);
        things.push(put("Coin", [x, y + 130.0, z]));
    }
    for (x, up, z) in [(300.0, 0.0, 900.0), (-500.0, 0.0, 1100.0), (2600.0, EAST, 300.0), (-2900.0, WEST, -200.0), (1900.0, 0.0, -1800.0), (-1900.0, 0.0, -1500.0), (-2000.0, 0.0, 2100.0)] {
        things.push(put("Kuribo", [x, up + 10.0, z]));
    }
    things.push(Put { args: &[("Arg0", 0)], ..put("CoinCollect", [1550.0, 940.0, 1900.0]) });
    things.push(Put { args: &[("Arg0", 1)], ..put("CoinCollect", [0.0, 140.0, -3000.0]) });
    things.push(Put { args: &[("Arg0", 2)], ..put("CoinCollect", [-3200.0, WEST + 140.0, -450.0]) });
    // Bob-ombs, straight from the oven
    for (x, y, z) in [(900.0, 10.0, -900.0), (-1300.0, 10.0, 400.0), (2500.0, 360.0, 900.0), (-2300.0, 510.0, -300.0)] {
        things.push(put("BombHei", [x, y, z]));
    }
    things.push(Put { turned: 200.0, from: "BridgePukupukuStage", args: &[("SwitchAppear", -1)], ..put("Kinopio", KEEPER) });
    for (name, spot) in crate::moons::NAMES.iter().zip(crate::moons::SPOTS.iter().find(|level| level.stage == STAGE).map_or(&[][..], |level| level.spots)) {
        things.push(Put { args: &[("Arg1", crate::moons::TURN)], ..put(name, spot.map(f32::from)) });
    }
    things.push(Put { from: "DesertRuinStage", ..put("RestartObj", [500.0, 0.0, 300.0]) });
    Level {
        start: [0.0, 20.0, 3000.0],
        faces: 180.0,
        goal: [0.0, TOP, KILN + 260.0],
        things,
        areas: vec![Put { scale: 40.0, ..put("DeathArea", [0.0, -41800.0, 0.0]) }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_baked_steps_can_be_climbed() {
        for i in 1..13 {
            let (a, b) = (around(i - 1), around(i));
            assert!(b[1] - a[1] < 220.0 && (b[0] - a[0]).hypot(b[2] - a[2]) - 430.0 < 260.0);
        }
        assert!(TOP - around(12)[1] < 220.0 && WEST - west(3)[1] < 220.0);
    }
}
