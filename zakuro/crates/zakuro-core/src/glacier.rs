//! the Claude world's sixth level, the Glass Glacier: three great shelves of mint ice under a low aurora. One switch freezes a
//! fall into a bridge over the rift, the other melts the pane before a stair in the ice. All drawn here, from nothing.
use crate::newworld::{mix, noise, put, Level, Own, Put, Rgb, LIKE};
use crate::solid::{Piece, V};
use std::f32::consts::{FRAC_PI_2, TAU};

pub const STAGE: &str = "ClaudeGlacierStage";
/// where the glassblower stands
pub const KEEPER: V = [-650.0, 0.0, 3000.0];

const SNOW: Rgb = [0.92, 1.0, 0.97];
const MINT: Rgb = [0.62, 0.92, 0.84];
const TEAL: Rgb = [0.22, 0.56, 0.62];
const NIGHT: Rgb = [0.16, 0.26, 0.44];
const LILAC: Rgb = [0.76, 0.66, 0.94];
const AMBER: Rgb = [1.0, 0.78, 0.46];

/// the shelves' tops, and the deck of the spire on the last one
const MIDDLE: f32 = 250.0;
const UPPER: f32 = 900.0;
const TOP: f32 = 1560.0;
const SPIRE: f32 = -3500.0;
const FREEZE: i32 = 60;
const THAW: i32 = 61;

fn ice(x: usize, y: usize) -> Rgb {
    let crack = (x + 2 * y) % 61 == 0 || (3 * x + 64 - y % 64) % 83 == 0;
    [if crack { 1.0 } else { 0.84 + noise(x, y, 9) * 0.12 }; 3]
}
fn snow(x: usize, y: usize) -> Rgb {
    [0.92 + noise(x, y, 7) * 0.08; 3]
}
fn plain(_: usize, _: usize) -> Rgb {
    [1.0; 3]
}

/// a six-sided crystal with a flat top to stand on
fn crystal(piece: &mut Piece, at: V, wide: f32, deep: f32, tint: Rgb) {
    piece.ring([at[0], at[1] - deep, at[2]], wide * 0.7, at, wide, 6, 320.0, [mix(tint, NIGHT, 0.55), tint], true);
    piece.lid(at, wide, 6, 320.0, mix(tint, SNOW, 0.6), true);
}
/// and one with a point
fn shard(piece: &mut Piece, at: V, wide: f32, tall: f32, tint: Rgb) {
    piece.ring([at[0], at[1] - 40.0, at[2]], wide * 0.75, [at[0], at[1] + tall * 0.7, at[2]], wide, 6, 320.0, [mix(tint, TEAL, 0.5), tint], true);
    piece.ring([at[0], at[1] + tall * 0.7, at[2]], wide, [at[0], at[1] + tall, at[2]], 0.0, 6, 320.0, [tint, SNOW], true);
}

/// the columns up to the first switch, and the crystals around the spire
fn column(which: usize) -> V {
    [1100.0 + which as f32 * 400.0, 110.0 + which as f32 * 108.0, 2500.0 - which as f32 * 120.0]
}
fn around(which: usize) -> V {
    let (s, c) = (0.35 + which as f32 * TAU / 10.0).sin_cos();
    [s * 760.0, UPPER + 110.0 + which as f32 * 107.0, SPIRE + c * 760.0]
}

pub(crate) fn own() -> Vec<Own> {
    let one = |name, piece, picture| Own { name, like: LIKE, piece, picture };
    let mut shelves = Piece::default();
    let edge = mix(MINT, TEAL, 0.5);
    shelves.cube([-3300.0, -1500.0, 1300.0], [3300.0, 0.0, 3900.0], 900.0, SNOW, edge, false);
    shelves.cube([-3300.0, -1500.0, -1900.0], [3300.0, MIDDLE, 300.0], 900.0, SNOW, edge, false);
    // the last shelf is open where the stair runs up through it
    shelves.cube([-3300.0, -1500.0, -4700.0], [-330.0, UPPER, -1900.0], 900.0, SNOW, edge, false);
    shelves.cube([330.0, -1500.0, -4700.0], [3300.0, UPPER, -1900.0], 900.0, SNOW, edge, false);
    shelves.cube([-330.0, -1500.0, -4700.0], [330.0, UPPER, -2860.0], 900.0, SNOW, edge, false);
    for i in 0..6 {
        let z = -1900.0 - i as f32 * 160.0;
        shelves.cube([-330.0, -1500.0, z - 160.0], [330.0, MIDDLE + 108.0 * (i + 1) as f32 - 8.0, z], 400.0, mix(MINT, SNOW, 0.4), LILAC, false);
    }

    let mut crystals = Piece::default();
    for i in 0..4 {
        crystal(&mut crystals, column(i), 190.0, 90.0 + column(i)[1], if i % 2 == 0 { MINT } else { LILAC });
    }
    // the switch's own tower, and the spire
    crystal(&mut crystals, [2750.0, 540.0, 2050.0], 380.0, 580.0, MINT);
    crystal(&mut crystals, [0.0, TOP + 330.0, SPIRE - 300.0], 110.0, 340.0, LILAC);
    crystals.ring([0.0, UPPER - 20.0, SPIRE], 330.0, [0.0, TOP - 120.0, SPIRE], 250.0, 6, 420.0, [TEAL, MINT], true);
    crystals.ring([0.0, TOP - 120.0, SPIRE], 250.0, [0.0, TOP, SPIRE], 520.0, 6, 420.0, [LILAC, SNOW], true);
    crystals.lid([0.0, TOP, SPIRE], 520.0, 6, 420.0, SNOW, true);
    for i in 0..7 {
        crystal(&mut crystals, around(i), 262.0, 60.0, if i % 2 == 0 { LILAC } else { MINT });
    }
    for (i, (x, y, z)) in [(-2900.0, 0.0, 3500.0), (-2600.0, 0.0, 1700.0), (-1700.0, 0.0, 2000.0), (2900.0, 0.0, 3500.0), (1600.0, 0.0, 3500.0), (2700.0, MIDDLE, -500.0), (2400.0, MIDDLE, -1500.0), (-1500.0, MIDDLE, -1600.0), (-2900.0, UPPER, -2300.0), (2800.0, UPPER, -2500.0), (-2300.0, UPPER, -4200.0), (2300.0, UPPER, -4300.0)].into_iter().enumerate() {
        shard(&mut crystals, [x, y, z], 130.0 + (i * 5 % 4) as f32 * 30.0, 420.0 + (i * 7 % 5) as f32 * 90.0, if i % 3 == 0 { LILAC } else { MINT });
    }

    // the fall in the rift: as it runs, and as it stands when it's frozen
    let mut runs = Piece::default();
    for (x, wide) in [(-260.0, 120.0), (0.0, 170.0), (260.0, 120.0)] {
        runs.quad([[x - wide, -1500.0, 306.0], [x + wide, -1500.0, 306.0], [x + wide, MIDDLE + 2.0, 306.0], [x - wide, MIDDLE + 2.0, 306.0]], 500.0, [TEAL, TEAL, SNOW, SNOW], false);
    }
    let mut stands = Piece::default();
    for i in 0..5 {
        let (z, y) = (1310.0 - i as f32 * 205.0, 8.0 + i as f32 * 52.0);
        stands.cube([-420.0, y - 120.0, z - 215.0], [420.0, y, z], 400.0, mix(MINT, SNOW, 0.3), TEAL, true);
        for x in [-340.0, 0.0, 340.0] {
            stands.ring([x, y - 520.0, z - 100.0], 0.0, [x, y - 120.0, z - 100.0], 70.0, 6, 200.0, [SNOW, MINT], false);
        }
    }

    // the pane before the stair, and warm lamps on both sides of it
    let mut pane = Piece::default();
    pane.cube([-340.0, MIDDLE - 10.0, -1896.0], [340.0, UPPER + 60.0, -1836.0], 420.0, SNOW, mix(LILAC, SNOW, 0.3), false);
    let mut lamps = Piece::default();
    for (x, y, z) in [(-480.0, MIDDLE, -1780.0), (480.0, MIDDLE, -1780.0), (3050.0, 540.0, 2050.0), (-2500.0, MIDDLE, -1150.0)] {
        lamps.ring([x, y - 10.0, z], 34.0, [x, y + 170.0, z], 26.0, 6, 200.0, [NIGHT, TEAL], true);
        lamps.ring([x, y + 170.0, z], 20.0, [x, y + 240.0, z], 70.0, 6, 200.0, [AMBER, AMBER], false);
        lamps.ring([x, y + 240.0, z], 70.0, [x, y + 330.0, z], 0.0, 6, 200.0, [AMBER, SNOW], false);
    }

    // the glassblower's thank-you: discs of blown glass
    let mut discs = Piece::default();
    for i in 0..6 {
        crystal(&mut discs, [-1100.0 - i as f32 * 290.0, 120.0 + i as f32 * 118.0, 2900.0 + (i % 2) as f32 * 170.0], 175.0, 50.0, if i % 2 == 0 { AMBER } else { LILAC });
    }

    // the sky from inside: polar night, and two ribbons of light that wander around it
    let mut sky = Piece::default();
    let (low, blue, dark) = ([0.34, 0.56, 0.66], [0.18, 0.30, 0.50], [0.05, 0.08, 0.20]);
    let spot = |tilt: f32, turn: f32, far: f32| [turn.sin() * tilt.cos() * far, tilt.sin() * far, turn.cos() * tilt.cos() * far];
    let turn = |j: i32| TAU * j as f32 / 48.0;
    for two in [(-FRAC_PI_2, low), (-0.10, low), (0.16, mix(low, blue, 0.6)), (0.50, blue), (1.0, dark), (FRAC_PI_2, dark)].windows(2) {
        let ((a, under), (b, over)) = (two[0], two[1]);
        for i in 0..24 {
            let (from, to) = (turn(2 * i), turn(2 * i + 2));
            sky.quad([spot(a, to, 24000.0), spot(a, from, 24000.0), spot(b, from, 24000.0), spot(b, to, 24000.0)], 9000.0, [under, under, over, over], false);
        }
    }
    for (base, tint, waves) in [(0.24, MINT, 3.0), (0.46, LILAC, 2.0)] {
        let height = |j: i32| base + (turn(j) * waves).sin() * 0.07;
        for j in 0..48 {
            let foot = mix(blue, tint, 0.8);
            sky.quad([spot(height(j + 1), turn(j + 1), 23000.0), spot(height(j), turn(j), 23000.0), spot(height(j) + 0.13, turn(j), 23000.0), spot(height(j + 1) + 0.13, turn(j + 1), 23000.0)], 9000.0, [foot, foot, blue, blue], false);
        }
    }

    vec![
        one("GlacierShelves", shelves, snow as fn(usize, usize) -> Rgb),
        one("GlacierCrystals", crystals, ice),
        one("GlacierRuns", runs, ice),
        one("GlacierStands", stands, ice),
        one("GlacierPane", pane, ice),
        one("GlacierLamps", lamps, plain),
        one("GlacierDiscs", discs, plain),
        Own { name: "GlacierSky", like: "SkyCloudSea", piece: sky, picture: plain },
    ]
}

pub(crate) fn level() -> Level {
    let mut things: Vec<Put> = ["GlacierShelves", "GlacierCrystals", "GlacierLamps", "GlacierDiscs", "GlacierSky"].map(|name| put(name, [0.0; 3])).into();
    things.push(Put { args: &[("SwitchKill", FREEZE)], ..put("GlacierRuns", [0.0; 3]) });
    things.push(Put { args: &[("SwitchAppear", FREEZE)], ..put("GlacierStands", [0.0; 3]) });
    things.push(Put { args: &[("SwitchKill", THAW)], ..put("GlacierPane", [0.0; 3]) });
    things.push(Put { args: &[("CameraId", 0)], from: "DesertRuinStage", ..put("EntranceCameraObj", [0.0; 3]) });
    things.push(Put { args: &[("SwitchA", FREEZE)], from: "DesertRuinStage", ..put("TrampleSwitch", [2750.0, 540.0, 2050.0]) });
    things.push(Put { args: &[("SwitchA", THAW)], from: "DesertRuinStage", ..put("TrampleSwitch", [-2500.0, MIDDLE, -900.0]) });
    for i in 0..4 {
        let [x, y, z] = column(i);
        things.push(put("Coin", [x, y + 130.0, z]));
        things.push(put("Coin", [0.0, 400.0 + i as f32 * 216.0 - 20.0, -1980.0 - i as f32 * 320.0]));
    }
    for i in [1, 3, 5] {
        let [x, y, z] = around(i);
        things.push(put("Coin", [x, y + 130.0, z]));
    }
    for (x, y, z) in [(-300.0, 0.0, 1900.0), (400.0, 0.0, 2100.0), (900.0, MIDDLE, -500.0), (-1100.0, MIDDLE, -700.0), (-1700.0, MIDDLE, -1000.0), (1400.0, UPPER, -3000.0), (-1400.0, UPPER, -3200.0)] {
        things.push(put("Kuribo", [x, y + 10.0, z]));
    }
    things.push(Put { args: &[("Arg0", 0)], ..put("CoinCollect", [-3000.0, 140.0, 1600.0]) });
    things.push(Put { args: &[("Arg0", 1)], ..put("CoinCollect", [2900.0, MIDDLE + 140.0, -1650.0]) });
    things.push(Put { args: &[("Arg0", 2)], ..put("CoinCollect", [0.0, UPPER + 140.0, -4500.0]) });
    // Spinies on the ice, and Dry Bones who mind the cold least
    for (x, y, z) in [(-1400.0, 10.0, 2600.0), (1500.0, 260.0, -900.0), (-600.0, 260.0, -1300.0)] {
        things.push(put("Togezo", [x, y, z]));
    }
    // up on the last shelf
    for (x, y, z) in [(1600.0, 910.0, -3700.0), (-1700.0, 910.0, -2700.0)] {
        things.push(put("Karon", [x, y, z]));
    }
    things.push(Put { turned: 160.0, from: "BridgePukupukuStage", args: &[("SwitchAppear", -1)], ..put("Kinopio", KEEPER) });
    for (name, spot) in crate::moons::NAMES.iter().zip(crate::moons::SPOTS.iter().find(|level| level.stage == STAGE).map_or(&[][..], |level| level.spots)) {
        things.push(Put { args: &[("Arg1", crate::moons::TURN)], ..put(name, spot.map(f32::from)) });
    }
    things.push(Put { from: "DesertRuinStage", ..put("RestartObj", [500.0, MIDDLE, 0.0]) });
    Level {
        start: [0.0, 20.0, 3500.0],
        faces: 180.0,
        goal: [0.0, TOP, SPIRE + 200.0],
        things,
        areas: vec![Put { scale: 40.0, ..put("DeathArea", [0.0, -41300.0, 0.0]) }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crystals_can_be_climbed() {
        for (steps, wide) in [((0..4).map(column).collect::<Vec<_>>(), 380.0), ((0..7).map(around).collect(), 450.0)] {
            for two in steps.windows(2) {
                let (a, b) = (two[0], two[1]);
                assert!(b[1] - a[1] < 220.0 && (b[0] - a[0]).hypot(b[2] - a[2]) - wide < 260.0);
            }
        }
        assert!(TOP - around(6)[1] < 220.0 && 540.0 - column(3)[1] < 220.0);
    }
}
