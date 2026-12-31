//! the Claude world's seventh level, Origami Heights: islands of folded paper in a pink sky. Flat sheets lie at their edges,
//! and every switch unfolds one of them into a stair to the next island. All drawn here, from nothing.
use crate::newworld::{mix, noise, put, Level, Own, Put, Rgb, LIKE};
use crate::solid::{Piece, V};
use std::f32::consts::{FRAC_PI_2, TAU};

pub const STAGE: &str = "ClaudeFoldsStage";
/// where the paper folder stands
pub const KEEPER: V = [620.0, 0.0, 3500.0];

const PAPER: Rgb = [1.0, 0.97, 0.90];
const ROSE: Rgb = [0.97, 0.62, 0.66];
const SAGE: Rgb = [0.62, 0.78, 0.54];
const SKY: Rgb = [0.56, 0.76, 0.86];
const SUN: Rgb = [0.99, 0.82, 0.46];
const INK: Rgb = [0.42, 0.36, 0.50];

/// the islands: middle and how wide they are
const ISLANDS: [(V, f32); 4] = [([0.0, 0.0, 3000.0], 1250.0), ([0.0, 330.0, 0.0], 1100.0), ([-2700.0, 660.0, -1500.0], 1000.0), ([0.0, 990.0, -3500.0], 1350.0)];
const TOP: f32 = 1640.0;
/// the switches: which one unfolds the way on from each of the first three
const FOLDS: [i32; 3] = [60, 61, 62];

fn fibers(x: usize, y: usize) -> Rgb {
    [0.93 + noise(x, y, 5) * 0.07; 3]
}
fn squared(x: usize, y: usize) -> Rgb {
    let line = x % 16 == 0 || y % 16 == 0;
    [if line { 0.82 } else { 0.95 + noise(x, y, 5) * 0.05 }; 3]
}
fn plain(_: usize, _: usize) -> Rgb {
    [1.0; 3]
}

/// from the edge of one island to the edge of the next: five steps, and which way they run
fn stair(from: usize) -> ([V; 5], f32) {
    let ((a, wide), (b, other)) = (ISLANDS[from], ISLANDS[from + 1]);
    let (x, z) = (b[0] - a[0], b[2] - a[2]);
    let far = x.hypot(z);
    let steps = [0, 1, 2, 3, 4].map(|i| {
        let part = (wide * 0.92 + (far - (wide + other) * 0.92) * (i as f32 + 0.5) / 5.0) / far;
        [a[0] + x * part, a[1] + 55.0 * (i + 1) as f32, a[2] + z * part]
    });
    (steps, x.atan2(z))
}
/// around the paper mountain on the last island
fn ledge(which: usize) -> V {
    let (s, c) = (0.3 + which as f32 * TAU / 10.0).sin_cos();
    [s * 910.0, 990.0 + 100.0 + which as f32 * 105.0, -3500.0 + c * 910.0]
}

/// an island with eight straight sides, folded to a point below
fn island(piece: &mut Piece, at: V, wide: f32, tint: Rgb) {
    let down = |by: f32| [at[0], at[1] - by, at[2]];
    piece.lid(at, wide, 8, 640.0, mix(tint, PAPER, 0.35), true);
    piece.ring(down(90.0), wide * 0.98, at, wide, 8, 640.0, [PAPER, PAPER], true);
    piece.ring(down(420.0), wide * 0.5, down(90.0), wide * 0.98, 8, 640.0, [mix(tint, INK, 0.45), tint], true);
    piece.ring(down(800.0), 0.0, down(420.0), wide * 0.5, 8, 640.0, [INK, mix(tint, INK, 0.45)], true);
}

/// a tree out of three folded cones
fn tree(tall: f32, tint: Rgb) -> Piece {
    let mut piece = Piece::default();
    piece.ring([0.0, -10.0, 0.0], 30.0, [0.0, tall * 0.4, 0.0], 30.0, 4, 200.0, [INK, INK], true);
    for i in 0..3 {
        let (y, wide) = (tall * (0.28 + i as f32 * 0.22), tall * (0.34 - i as f32 * 0.08));
        piece.ring([0.0, y, 0.0], wide, [0.0, y + tall * 0.34, 0.0], 0.0, 4, 200.0, [mix(tint, INK, 0.25), mix(tint, PAPER, 0.4)], true);
    }
    piece
}

pub(crate) fn own() -> Vec<Own> {
    let one = |name, piece, picture| Own { name, like: LIKE, piece, picture };
    let mut land = Piece::default();
    for ((at, wide), tint) in ISLANDS.into_iter().zip([SAGE, ROSE, SKY, SUN]) {
        island(&mut land, at, wide, tint);
    }
    // the mountain on the last island: a folded cone, cut flat for the flagpole
    land.ring([0.0, 980.0, -3500.0], 560.0, [0.0, TOP - 90.0, -3500.0], 300.0, 8, 640.0, [ROSE, PAPER], true);
    land.ring([0.0, TOP - 90.0, -3500.0], 300.0, [0.0, TOP, -3500.0], 580.0, 8, 640.0, [INK, PAPER], true);
    land.lid([0.0, TOP, -3500.0], 580.0, 8, 640.0, PAPER, true);

    let mut trees = Piece::default();
    for (i, (x, y, z)) in [(-850.0, 0.0, 3400.0), (-700.0, 0.0, 2500.0), (850.0, 0.0, 2700.0), (-650.0, 330.0, 450.0), (700.0, 330.0, -350.0), (-3200.0, 660.0, -1900.0), (-2300.0, 660.0, -950.0), (-1000.0, 990.0, -3950.0), (950.0, 990.0, -4000.0)].into_iter().enumerate() {
        trees.join(&tree(360.0 + (i * 5 % 4) as f32 * 70.0, [ROSE, SAGE, SUN][i % 3]), i as f32 * 0.7, [x, y, z]);
    }

    // what's folded still lies flat: a sheet at the edge where each stair will be
    let mut sheets = Piece::default();
    for from in 0..3 {
        let (steps, towards) = stair(from);
        let mut sheet = Piece::default();
        sheet.quad([[-150.0, 5.0, 60.0], [150.0, 5.0, 60.0], [150.0, 5.0, -260.0], [-150.0, 5.0, -260.0]], 300.0, [PAPER, PAPER, ROSE, ROSE], false);
        sheets.join(&sheet, towards, [steps[0][0], ISLANDS[from].0[1], steps[0][2]]);
    }
    let unfolded = |from: usize, tint: Rgb| {
        let mut piece = Piece::default();
        let (steps, towards) = stair(from);
        for (i, at) in steps.into_iter().enumerate() {
            let mut one = Piece::default();
            one.cube([-210.0, -34.0, -118.0], [210.0, 0.0, 118.0], 420.0, if i % 2 == 0 { PAPER } else { mix(tint, PAPER, 0.4) }, tint, true);
            piece.join(&one, towards, at);
        }
        piece
    };
    let mut ledges = Piece::default();
    for i in 0..6 {
        let at = ledge(i);
        ledges.ring([at[0], at[1] - 50.0, at[2]], 190.0, at, 280.0, 8, 420.0, [INK, [ROSE, SUN, SKY][i % 3]], true);
        ledges.lid(at, 280.0, 8, 420.0, PAPER, true);
    }

    // the folder's thank-you: a flock of paper birds that hold still
    let mut birds = Piece::default();
    for i in 0..6 {
        let k = i as f32;
        let mut bird = Piece::default();
        bird.cube([-150.0, -20.0, -150.0], [150.0, 0.0, 150.0], 300.0, PAPER, SKY, true);
        for side in [-1.0f32, 1.0] {
            let wing = [[side * 150.0, 0.0, 120.0], [side * 330.0, 130.0, 0.0], [side * 330.0, 130.0, -30.0], [side * 150.0, 0.0, -140.0]];
            bird.quad(wing, 300.0, [SKY; 4], false);
            bird.quad([wing[3], wing[2], wing[1], wing[0]], 300.0, [ROSE; 4], false);
        }
        birds.join(&bird, 0.4, [1150.0 + k * 300.0, 110.0 + k * 115.0, 3000.0 - k * 130.0]);
    }

    // the sky from inside: pink paper, and clouds cut out of white
    let mut sky = Piece::default();
    let (low, pink, blue) = ([1.0, 0.92, 0.84], [0.98, 0.76, 0.78], [0.70, 0.80, 0.90]);
    let spot = |tilt: f32, turn: f32, far: f32| [turn.sin() * tilt.cos() * far, tilt.sin() * far, turn.cos() * tilt.cos() * far];
    for two in [(-FRAC_PI_2, low), (-0.20, low), (0.12, pink), (0.70, blue), (FRAC_PI_2, blue)].windows(2) {
        let ((a, under), (b, over)) = (two[0], two[1]);
        for i in 0..24 {
            let turn = |j: i32| TAU * j as f32 / 24.0;
            sky.quad([spot(a, turn(i + 1), 24000.0), spot(a, turn(i), 24000.0), spot(b, turn(i), 24000.0), spot(b, turn(i + 1), 24000.0)], 9000.0, [under, under, over, over], false);
        }
    }
    for i in 0..14 {
        let (turn, tilt) = (i as f32 * TAU / 14.0, 0.05 + (i * 5 % 7) as f32 * 0.07);
        for (k, (wide, tall)) in [(0.15f32, 0.030f32), (0.09, 0.062), (0.045, 0.085)].into_iter().enumerate() {
            let far = 22500.0 - k as f32 * 200.0;
            sky.quad([spot(tilt, turn + wide, far), spot(tilt, turn - wide, far), spot(tilt + tall, turn - wide * 0.8, far), spot(tilt + tall, turn + wide * 0.8, far)], 900.0, [mix(PAPER, pink, k as f32 * 0.15); 4], false);
        }
    }

    vec![
        one("FoldsLand", land, squared as fn(usize, usize) -> Rgb),
        one("FoldsTrees", trees, fibers),
        one("FoldsSheets", sheets, fibers),
        one("FoldsLedges", ledges, fibers),
        one("FoldsStairA", unfolded(0, ROSE), fibers),
        one("FoldsStairB", unfolded(1, SKY), fibers),
        one("FoldsStairC", unfolded(2, SUN), fibers),
        one("FoldsBirds", birds, fibers),
        Own { name: "FoldsSky", like: "SkyCloudSea", piece: sky, picture: plain },
    ]
}

pub(crate) fn level() -> Level {
    let mut things: Vec<Put> = ["FoldsLand", "FoldsTrees", "FoldsSheets", "FoldsLedges", "FoldsBirds", "FoldsSky"].map(|name| put(name, [0.0; 3])).into();
    let appear: [&'static [(&str, i32)]; 3] = [&[("SwitchAppear", FOLDS[0])], &[("SwitchAppear", FOLDS[1])], &[("SwitchAppear", FOLDS[2])]];
    let press: [&'static [(&str, i32)]; 3] = [&[("SwitchA", FOLDS[0])], &[("SwitchA", FOLDS[1])], &[("SwitchA", FOLDS[2])]];
    for (name, args) in ["FoldsStairA", "FoldsStairB", "FoldsStairC"].into_iter().zip(appear) {
        things.push(Put { args, ..put(name, [0.0; 3]) });
    }
    for (at, args) in [[-550.0, 0.0, 2950.0], [450.0, 330.0, 250.0], [-2900.0, 660.0, -1300.0]].into_iter().zip(press) {
        things.push(Put { args, from: "DesertRuinStage", ..put("TrampleSwitch", at) });
    }
    things.push(Put { args: &[("CameraId", 0)], from: "DesertRuinStage", ..put("EntranceCameraObj", [0.0; 3]) });
    for from in 0..3 {
        for i in [1, 3] {
            let [x, y, z] = stair(from).0[i];
            things.push(put("Coin", [x, y + 130.0, z]));
        }
    }
    for i in [1, 3, 5] {
        let [x, y, z] = ledge(i);
        things.push(put("Coin", [x, y + 130.0, z]));
    }
    for (x, y, z) in [(300.0, 0.0, 2500.0), (-300.0, 330.0, -300.0), (350.0, 330.0, -500.0), (-2500.0, 660.0, -1800.0), (-2800.0, 660.0, -2000.0), (-700.0, 990.0, -2900.0), (1000.0, 990.0, -3300.0)] {
        things.push(put("Kuribo", [x, y + 10.0, z]));
    }
    things.push(Put { args: &[("Arg0", 0)], ..put("CoinCollect", [0.0, 140.0, 4050.0]) });
    things.push(Put { args: &[("Arg0", 1)], ..put("CoinCollect", [-3450.0, 800.0, -1500.0]) });
    things.push(Put { args: &[("Arg0", 2)], ..put("CoinCollect", [0.0, 1130.0, -4600.0]) });
    // Paragoombas between the pages
    for (x, y, z) in [(700.0, 480.0, 1500.0), (-1500.0, 800.0, -700.0), (-1400.0, 1130.0, -2600.0)] {
        things.push(put("PataKuribo", [x, y, z]));
    }
    // and Piranha Plants, pressed but not dead
    for (x, y, z) in [(-500.0, 330.0, -500.0), (-3100.0, 660.0, -1100.0), (700.0, 990.0, -4100.0)] {
        things.push(put("PackunFlower", [x, y, z]));
    }
    things.push(Put { turned: 200.0, from: "BridgePukupukuStage", args: &[("SwitchAppear", -1)], ..put("Kinopio", KEEPER) });
    for (name, spot) in crate::moons::NAMES.iter().zip(crate::moons::SPOTS.iter().find(|level| level.stage == STAGE).map_or(&[][..], |level| level.spots)) {
        things.push(Put { args: &[("Arg1", crate::moons::TURN)], ..put(name, spot.map(f32::from)) });
    }
    things.push(Put { from: "DesertRuinStage", ..put("RestartObj", [-500.0, 330.0, 100.0]) });
    Level {
        start: [0.0, 20.0, 3700.0],
        faces: 180.0,
        goal: [0.0, TOP, -3400.0],
        things,
        areas: vec![Put { scale: 40.0, ..put("DeathArea", [0.0, -41300.0, 0.0]) }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folds_can_be_climbed() {
        for from in 0..3 {
            let steps = stair(from).0;
            for two in steps.windows(2) {
                assert!((two[1][0] - two[0][0]).hypot(two[1][2] - two[0][2]) - 236.0 < 200.0, "{two:?}");
            }
            assert!(ISLANDS[from + 1].0[1] - steps[4][1] < 220.0);
        }
        for i in 1..6 {
            let (a, b) = (ledge(i - 1), ledge(i));
            assert!(b[1] - a[1] < 220.0 && (b[0] - a[0]).hypot(b[2] - a[2]) - 516.0 < 120.0);
        }
        assert!(TOP - ledge(5)[1] < 220.0);
    }
}
