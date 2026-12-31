//! the Claude world's third level, the Clockwork Orchard: four round banks in an evening sky around a hub, and one bent row of
//! brass trees that leads over the gaps. Every switch turns that row by a quarter. All drawn here, from nothing.
use crate::newworld::{mix, noise, put, Level, Own, Put, Rgb, LIKE};
use crate::solid::{Piece, V};
use std::f32::consts::{FRAC_PI_2, TAU};

pub const STAGE: &str = "ClaudeOrchardStage";
/// where the orchard's keeper stands
pub const KEEPER: V = [-560.0, 0.0, 2850.0];

const SOIL: Rgb = [0.62, 0.36, 0.26];
const GRASS: Rgb = [0.86, 0.64, 0.30];
const BRASS: Rgb = [0.93, 0.72, 0.30];
const DARK: Rgb = [0.44, 0.26, 0.24];
const LEAF: Rgb = [0.86, 0.30, 0.22];
const PLUM: Rgb = [0.52, 0.22, 0.38];
const CREAM: Rgb = [1.0, 0.92, 0.74];

/// how far out the banks' middles are, how wide they are, and the hub
const OUT: f32 = 3100.0;
const WIDE: f32 = 1150.0;
const HUB: f32 = 820.0;
/// the tower of gears on the east bank: its top
const TOP: f32 = 1150.0;
/// the switches: on the west bank and on the north bank
const WEST: i32 = 60;
const NORTH: i32 = 61;

fn soil(x: usize, y: usize) -> Rgb {
    let v = if y % 16 < 3 { 0.74 } else { 0.86 } + noise(x, y, 5) * 0.14;
    [v; 3]
}
fn metal(x: usize, y: usize) -> Rgb {
    let v = if x % 32 == 0 || y % 32 == 0 { 0.70 } else { 0.90 + noise(x, y, 9) * 0.10 };
    [v; 3]
}
fn plain(_: usize, _: usize) -> Rgb {
    [1.0; 3]
}

/// a cog that lies flat, its top at the origin
fn cog(wide: f32, teeth: u32, tint: Rgb) -> Piece {
    let mut piece = Piece::default();
    let side = mix(tint, DARK, 0.5);
    piece.ring([0.0, -70.0, 0.0], wide, [0.0; 3], wide, 16, 200.0, [side, tint], true);
    piece.lid([0.0; 3], wide, 16, 200.0, tint, true);
    piece.lid([0.0, 3.0, 0.0], wide * 0.4, 12, 200.0, mix(tint, CREAM, 0.6), false);
    for i in 0..teeth {
        let mut tooth = Piece::default();
        let half = wide * 0.13;
        tooth.cube([-half, -60.0, wide * 0.9], [half, -8.0, wide * 1.13], 200.0, tint, side, true);
        piece.join(&tooth, TAU * i as f32 / teeth as f32, [0.0; 3]);
    }
    piece
}

/// a brass tree: a trunk, three crowns of copper leaves that can be stood on, and round fruit
fn tree(tall: f32, leaf: Rgb) -> Piece {
    let mut piece = Piece::default();
    piece.ring([0.0, -20.0, 0.0], 46.0, [0.0, tall, 0.0], 28.0, 8, 200.0, [DARK, BRASS], true);
    for (i, wide) in [240.0f32, 190.0, 130.0].into_iter().enumerate() {
        let y = tall * 0.62 + i as f32 * 150.0;
        piece.ring([0.0, y, 0.0], wide * 0.55, [0.0, y + 70.0, 0.0], wide, 9, 200.0, [mix(leaf, PLUM, 0.6), leaf], true);
        piece.ring([0.0, y + 70.0, 0.0], wide, [0.0, y + 130.0, 0.0], wide * 0.6, 9, 200.0, [leaf, mix(leaf, BRASS, 0.5)], true);
        piece.lid([0.0, y + 130.0, 0.0], wide * 0.6, 9, 200.0, mix(leaf, BRASS, 0.5), true);
    }
    for i in 0..5 {
        let (s, c) = (TAU * i as f32 / 5.0).sin_cos();
        let y = tall * 0.62;
        piece.ring([s * 170.0, y - 40.0, c * 170.0], 0.0, [s * 170.0, y, c * 170.0], 32.0, 6, 100.0, [BRASS, CREAM], false);
        piece.ring([s * 170.0, y, c * 170.0], 32.0, [s * 170.0, y + 40.0, c * 170.0], 0.0, 6, 100.0, [CREAM, BRASS], false);
    }
    piece
}

/// an island: a lid of soil and a root that runs to a point below
fn island(piece: &mut Piece, at: V, wide: f32) {
    let below = |down: f32| [at[0], at[1] - down, at[2]];
    piece.lid(at, wide, 28, 500.0, GRASS, true);
    piece.ring(below(130.0), wide * 0.97, at, wide, 28, 500.0, [SOIL, GRASS], true);
    piece.ring(below(520.0), wide * 0.55, below(130.0), wide * 0.97, 28, 500.0, [PLUM, SOIL], true);
    piece.ring(below(1050.0), 0.0, below(520.0), wide * 0.55, 28, 500.0, [DARK, PLUM], true);
}

/// a gear of the tower, the lowest first
fn step(which: usize) -> V {
    let (s, c) = (-1.9 + which as f32 * TAU / 9.0).sin_cos();
    [OUT + s * 760.0, 120.0 + which as f32 * 112.0, c * 760.0]
}

/// between two banks: a part of the way from one middle to the other
fn between(from: [f32; 2], to: [f32; 2], part: f32) -> V {
    [from[0] + (to[0] - from[0]) * part, 0.0, from[1] + (to[1] - from[1]) * part]
}

/// where the cogs that never turn away are: south to east, and two that lead nowhere in the north-west
fn cogs() -> Vec<V> {
    let way = [0.32, 0.44, 0.56, 0.68].map(|part| between([0.0, OUT], [OUT, 0.0], part));
    way.into_iter().chain([0.32, 0.44].map(|part| between([-OUT, 0.0], [0.0, -OUT], part))).collect()
}

/// the row that turns: an arm to the south and one to the west, then turned by that many quarters
fn row(quarters: i32) -> Piece {
    let mut piece = Piece::default();
    for arm in 0..2 {
        let mut one = Piece::default();
        one.cube([-190.0, -70.0, HUB - 60.0], [190.0, 6.0, OUT - WIDE + 60.0], 380.0, BRASS, DARK, true);
        for (i, side) in [(0, -150.0), (1, 150.0), (2, -150.0)] {
            one.join(&tree(260.0, if i == 1 { BRASS } else { LEAF }), 0.0, [side * 2.2, -20.0, HUB + 230.0 + i as f32 * 340.0]);
            one.cube([side * 2.2 - 60.0, -70.0, HUB + 170.0 + i as f32 * 340.0], [side * 2.2 + 60.0, 0.0, HUB + 290.0 + i as f32 * 340.0], 300.0, BRASS, DARK, true);
        }
        // a quarter to the right as seen from above: south, west, north, east
        piece.join(&one, -FRAC_PI_2 * (arm + quarters) as f32, [0.0; 3]);
    }
    piece
}

pub(crate) fn own() -> Vec<Own> {
    let one = |name, piece, picture| Own { name, like: LIKE, piece, picture };
    let mut ground = Piece::default();
    island(&mut ground, [0.0; 3], HUB);
    for at in [[0.0, 0.0, OUT], [-OUT, 0.0, 0.0], [0.0, 0.0, -OUT], [OUT, 0.0, 0.0]] {
        island(&mut ground, at, WIDE);
    }

    let mut trees = Piece::default();
    trees.join(&tree(620.0, LEAF), 0.0, [0.0; 3]);
    for (i, (x, z)) in [(-800.0, 3500.0), (760.0, 3600.0), (-3650.0, -600.0), (-3500.0, 640.0), (620.0, -3500.0), (-640.0, -3650.0), (-250.0, -3950.0)].into_iter().enumerate() {
        trees.join(&tree(300.0 + (i * 5 % 4) as f32 * 40.0, if i % 3 == 1 { BRASS } else { LEAF }), i as f32, [x, 0.0, z]);
    }

    let mut gears = Piece::default();
    for (i, at) in cogs().into_iter().enumerate() {
        gears.join(&cog(235.0, 10, if i % 2 == 0 { BRASS } else { CREAM }), i as f32 * 0.31, at);
        gears.ring([at[0], -900.0, at[2]], 0.0, [at[0], -70.0, at[2]], 60.0, 8, 200.0, [PLUM, DARK], false);
    }
    // the tower: a post, nine gears around it and a great one on top
    gears.ring([OUT, -20.0, 0.0], 190.0, [OUT, TOP - 60.0, 0.0], 130.0, 12, 300.0, [DARK, BRASS], true);
    for i in 0..9 {
        let at = step(i);
        gears.join(&cog(245.0, 9, if i % 2 == 0 { CREAM } else { BRASS }), i as f32 * 0.4, at);
        // an arm holds it
        let mut arm = Piece::default();
        arm.cube([-26.0, -60.0, 120.0], [26.0, -20.0, 600.0], 200.0, DARK, DARK, true);
        gears.join(&arm, (at[0] - OUT).atan2(at[2]), [OUT, at[1], 0.0]);
    }
    gears.join(&cog(560.0, 16, BRASS), 0.0, [OUT, TOP, 0.0]);

    // the thank-you: leaves that hang in the air west of the start
    let mut leaves = Piece::default();
    for i in 0..6 {
        let at = between([0.0, OUT], [-OUT, 0.0], 0.30 + i as f32 * 0.07);
        let y = 90.0 + i as f32 * 110.0;
        let tint = if i % 2 == 0 { LEAF } else { BRASS };
        leaves.ring([at[0], y - 30.0, at[2]], 60.0, [at[0], y, at[2]], 170.0, 7, 200.0, [PLUM, tint], true);
        leaves.lid([at[0], y, at[2]], 170.0, 7, 200.0, tint, true);
    }

    // the sky from inside: a long evening, w/ clouds of plum below
    let mut sky = Piece::default();
    let (below, glow, peach, high) = ([0.48, 0.26, 0.42], [1.0, 0.70, 0.38], [0.98, 0.84, 0.62], [0.54, 0.66, 0.72]);
    let far = 24000.0;
    let spot = |tilt: f32, turn: f32| [turn.sin() * tilt.cos() * far, tilt.sin() * far, turn.cos() * tilt.cos() * far];
    for two in [(-FRAC_PI_2, below), (-0.40, below), (-0.08, mix(below, glow, 0.6)), (0.05, glow), (0.28, peach), (0.80, high), (FRAC_PI_2, high)].windows(2) {
        let ((a, low), (b, up)) = (two[0], two[1]);
        for i in 0..24 {
            let turn = |j: i32| TAU * j as f32 / 24.0;
            sky.quad([spot(a, turn(i + 1)), spot(a, turn(i)), spot(b, turn(i)), spot(b, turn(i + 1))], 9000.0, [low, low, up, up], false);
        }
    }

    vec![
        one("OrchardGround", ground, soil as fn(usize, usize) -> Rgb),
        one("OrchardTrees", trees, metal),
        one("OrchardGears", gears, metal),
        one("OrchardRowA", row(0), metal),
        one("OrchardRowB", row(1), metal),
        one("OrchardRowC", row(2), metal),
        one("OrchardLeaves", leaves, plain),
        Own { name: "OrchardSky", like: "SkyCloudSea", piece: sky, picture: plain },
    ]
}

pub(crate) fn level() -> Level {
    let mut things: Vec<Put> = ["OrchardGround", "OrchardTrees", "OrchardGears", "OrchardLeaves", "OrchardSky"].map(|name| put(name, [0.0; 3])).into();
    things.push(Put { args: &[("SwitchKill", WEST)], ..put("OrchardRowA", [0.0; 3]) });
    things.push(Put { args: &[("SwitchAppear", WEST), ("SwitchKill", NORTH)], ..put("OrchardRowB", [0.0; 3]) });
    things.push(Put { args: &[("SwitchAppear", NORTH)], ..put("OrchardRowC", [0.0; 3]) });
    things.push(Put { args: &[("CameraId", 0)], from: "DesertRuinStage", ..put("EntranceCameraObj", [0.0; 3]) });
    things.push(Put { args: &[("SwitchA", WEST)], from: "DesertRuinStage", ..put("TrampleSwitch", [-OUT, 0.0, 0.0]) });
    things.push(Put { args: &[("SwitchA", NORTH)], from: "DesertRuinStage", ..put("TrampleSwitch", [0.0, 0.0, -OUT]) });
    for i in 0..4 {
        let far = HUB + 150.0 + i as f32 * 280.0;
        for (x, z) in [(0.0, far), (-far, 0.0), (0.0, -far), (far, 0.0)] {
            things.push(put("Coin", [x, 130.0, z]));
        }
    }
    for i in [2, 5, 8] {
        let [x, y, z] = step(i);
        things.push(put("Coin", [x, y + 130.0, z]));
    }
    for (x, z) in [(500.0, 100.0), (-500.0, 200.0), (-2500.0, 500.0), (-2600.0, -450.0), (450.0, -2700.0), (-450.0, -2650.0), (2500.0, 300.0), (3700.0, 500.0)] {
        things.push(put("Kuribo", [x, 10.0, z]));
    }
    // on the hub's tree, on the way back from the east, and behind the gears
    things.push(Put { args: &[("Arg0", 0)], ..put("CoinCollect", [-3650.0, 830.0, -600.0]) });
    let [x, _, z] = cogs()[1];
    things.push(Put { args: &[("Arg0", 1)], ..put("CoinCollect", [x, 150.0, z]) });
    things.push(Put { args: &[("Arg0", 2)], ..put("CoinCollect", [OUT + 200.0, 150.0, 950.0]) });
    // Paragoombas know a shorter way between the banks
    for (x, y, z) in [(-1500.0, 260.0, 900.0), (1500.0, 260.0, -1200.0), (1600.0, 260.0, 700.0)] {
        things.push(put("PataKuribo", [x, y, z]));
    }
    // and Koopas rest in the shade
    for (x, y, z) in [(-3400.0, 10.0, 300.0), (400.0, 10.0, -3500.0)] {
        things.push(put("Nokonoko", [x, y, z]));
    }
    things.push(Put { turned: 160.0, from: "BridgePukupukuStage", args: &[("SwitchAppear", -1)], ..put("Kinopio", KEEPER) });
    for (name, spot) in crate::moons::NAMES.iter().zip(crate::moons::SPOTS.iter().find(|level| level.stage == STAGE).map_or(&[][..], |level| level.spots)) {
        things.push(Put { args: &[("Arg1", crate::moons::TURN)], ..put(name, spot.map(f32::from)) });
    }
    things.push(Put { from: "DesertRuinStage", ..put("RestartObj", [400.0, 0.0, -450.0]) });
    Level {
        start: [0.0, 20.0, OUT + 500.0],
        faces: 180.0,
        goal: [OUT, TOP, -150.0],
        things,
        areas: vec![Put { scale: 40.0, ..put("DeathArea", [0.0, -42200.0, 0.0]) }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// the way over the row leads where it should: both banks of an arm are there, whichever way it's turned
    #[test]
    fn the_row_joins_two_banks() {
        for quarters in 0..3 {
            let felt = row(quarters).felt;
            for arm in 0..2 {
                let (s, c) = (-FRAC_PI_2 * (arm + quarters) as f32).sin_cos();
                let along = |v: &V| v[0] * s + v[2] * c;
                let most = felt.iter().flatten().filter(|v| (v[1] - 6.0).abs() < 1.0).map(along).fold(0.0, f32::max);
                assert!(most > OUT - WIDE, "{quarters} {arm} {most}");
            }
        }
    }

    #[test]
    fn the_gears_can_be_climbed() {
        for i in 1..9 {
            let (a, b) = (step(i - 1), step(i));
            assert!(b[1] - a[1] < 220.0 && (b[0] - a[0]).hypot(b[2] - a[2]) - 420.0 < 260.0);
        }
        assert!(TOP - step(8)[1] < 220.0 && step(0)[1] < 220.0);
    }
}
