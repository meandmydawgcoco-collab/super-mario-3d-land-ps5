//! the Claude world's fourth level, the Upside Reef: a quiet lagoon with a second sea hanging over it. Coral grows down out of
//! that one; Mario climbs it, jumps into the water from below and swims up to its surface. All drawn here, from nothing.
use crate::newworld::{mix, noise, put, Level, Own, Put, Rgb, LIKE};
use crate::solid::{Corner, Piece, V};
use std::f32::consts::{FRAC_PI_2, TAU};

pub const STAGE: &str = "ClaudeReefStage";
/// where the shell collector stands
pub const KEEPER: V = [620.0, 60.0, 3700.0];

const SHORE: Rgb = [1.0, 0.86, 0.74];
const DEEP: Rgb = [0.16, 0.46, 0.60];
const CORAL: Rgb = [0.98, 0.46, 0.44];
const VIOLET: Rgb = [0.60, 0.40, 0.76];
const LIME: Rgb = [0.70, 0.86, 0.42];
const PEARL: Rgb = [1.0, 0.96, 0.92];
const SEA: Rgb = [0.30, 0.78, 0.80];

/// the lagoon's surface; the sky sea from its underside to its own surface, and half its width
const LOW: f32 = -40.0;
const UNDER: f32 = 1500.0;
const OVER: f32 = 4000.0;
const HALF: f32 = 1250.0;

const ISLANDS: [[f32; 4]; 5] = [[0.0, 4000.0, 1000.0, 60.0], [-2400.0, 2200.0, 800.0, 70.0], [2500.0, 1500.0, 850.0, 90.0], [0.0, 0.0, 1750.0, 80.0], [-900.0, -3300.0, 850.0, 60.0]];

fn high(x: f32, z: f32) -> f32 {
    let bed = -620.0 + (x * 0.0018).cos() * (z * 0.0023).sin() * 70.0;
    let rim = ((x.hypot(z) - 5500.0) / 1000.0).clamp(0.0, 1.0);
    ISLANDS.iter().map(|&[a, b, wide, up]| {
        let soft = ((1.0 - ((x - a).hypot(z - b) / wide).min(1.0)) * 2.4).min(1.0);
        bed + (up - bed) * soft * soft * (3.0 - 2.0 * soft)
    }).fold(bed + (420.0 - bed) * rim * rim, f32::max)
}

fn grain(x: usize, y: usize) -> Rgb {
    [0.88 + noise(x, y, 6) * 0.12; 3]
}
fn dots(x: usize, y: usize) -> Rgb {
    let far = ((x % 16) as f32 - 8.0).hypot((y % 16) as f32 - 8.0);
    [if far < 3.4 { 1.0 } else { 0.84 }; 3]
}
fn plain(_: usize, _: usize) -> Rgb {
    [1.0; 3]
}

/// a round shelf of coral to stand on
fn shelf(piece: &mut Piece, at: V, wide: f32, tint: Rgb) {
    let dark = mix(tint, VIOLET, 0.6);
    piece.ring([at[0], at[1] - 110.0, at[2]], wide * 0.35, [at[0], at[1] - 30.0, at[2]], wide, 12, 200.0, [dark, tint], true);
    piece.ring([at[0], at[1] - 30.0, at[2]], wide, at, wide, 12, 200.0, [tint, PEARL], true);
    piece.lid(at, wide, 12, 200.0, mix(tint, PEARL, 0.35), true);
}

/// the way up around the hanging trunk
fn step(which: usize) -> V {
    let (s, c) = (which as f32 * TAU / 8.0).sin_cos();
    [s * 640.0, 200.0 + which as f32 * 112.0, c * 640.0]
}

pub(crate) fn own() -> Vec<Own> {
    let one = |name, piece, picture| Own { name, like: LIKE, piece, picture };
    let mut ground = Piece::default();
    ground.field([-7000.0, -7000.0], 350.0, [40, 40], 800.0, &|x, z| Some(high(x, z)), &|x, z, up| mix(DEEP, SHORE, ((high(x, z) + 420.0) / 420.0).clamp(0.0, 1.0) * up[1]));

    // the lagoon, and the sea overhead: its underside, its sides and its surface, seen from both sides
    let mut water = Piece::default();
    water.lid([0.0, LOW, 0.0], 6300.0, 28, 900.0, mix(SEA, DEEP, 0.35), false);
    let mut above = Piece::default();
    for (a, b) in [([-HALF, HALF], [HALF, HALF]), ([HALF, HALF], [HALF, -HALF]), ([HALF, -HALF], [-HALF, -HALF]), ([-HALF, -HALF], [-HALF, HALF])] {
        above.quad([[a[0], UNDER, a[1]], [b[0], UNDER, b[1]], [b[0], OVER, b[1]], [a[0], OVER, a[1]]], 900.0, [mix(SEA, DEEP, 0.5), mix(SEA, DEEP, 0.5), SEA, SEA], false);
    }
    above.quad([[-HALF, OVER, HALF], [HALF, OVER, HALF], [HALF, OVER, -HALF], [-HALF, OVER, -HALF]], 900.0, [mix(SEA, PEARL, 0.3); 4], false);
    above.quad([[-HALF, UNDER, -HALF], [HALF, UNDER, -HALF], [HALF, UNDER, HALF], [-HALF, UNDER, HALF]], 900.0, [mix(SEA, DEEP, 0.4); 4], false);
    for piece in [&mut water, &mut above] {
        let back: Vec<_> = piece.seen.iter().map(|&[a, b, c]| [a, c, b].map(|corner| Corner { up: corner.up.map(|v| -v), tint: mix(corner.tint, DEEP, 0.2), ..corner })).collect();
        piece.seen.extend(back);
    }

    // the trunk that hangs out of the sky sea, the shelves around it, and the ones in the water above
    let mut coral = Piece::default();
    coral.ring([0.0, 360.0, 0.0], 60.0, [0.0, UNDER + 200.0, 0.0], 230.0, 12, 260.0, [CORAL, VIOLET], true);
    coral.ring([0.0, UNDER + 200.0, 0.0], 230.0, [0.0, OVER - 60.0, 0.0], 330.0, 12, 260.0, [VIOLET, CORAL], true);
    for i in 0..11 {
        shelf(&mut coral, step(i), 245.0, [CORAL, LIME, VIOLET][i % 3]);
    }
    // the island on the sky sea's surface
    shelf(&mut coral, [0.0, OVER + 70.0, 0.0], 760.0, SHORE);

    // fans of coral: on the lagoon's floor they grow up, on the underside of the sky sea they grow down
    let mut fans = Piece::default();
    for i in 0..26 {
        let (s, c) = (i as f32 * 2.4).sin_cos();
        let (far, tint) = (if i % 2 == 0 { 1500.0 + i as f32 * 130.0 } else { 420.0 + i as f32 * 26.0 }, [CORAL, LIME, VIOLET][i % 3]);
        let (x, z) = (s * far, c * far);
        for k in 0..3 {
            let lean = (k as f32 - 1.0) * 120.0;
            if i % 2 == 0 {
                let y = high(x, z) - 20.0;
                fans.ring([x, y, z], 34.0, [x + lean, y + 300.0, z], 14.0, 6, 200.0, [mix(tint, VIOLET, 0.5), tint], false);
            } else {
                fans.ring([x + lean, UNDER - 280.0, z], 12.0, [x, UNDER + 10.0, z], 34.0, 6, 200.0, [tint, mix(tint, VIOLET, 0.5)], false);
            }
        }
    }

    // the collector's thank-you: great shells, set in the lagoon like steps
    let mut shells = Piece::default();
    for i in 0..6 {
        let k = i as f32;
        shelf(&mut shells, [-700.0 - k * 330.0, 110.0 + k * 118.0, 3700.0 - k * 60.0], 170.0, if i % 2 == 0 { PEARL } else { CORAL });
    }

    // the sky from inside: a clear morning, turquoise at the edge, rose overhead
    let mut sky = Piece::default();
    let (edge, pale, rose) = ([0.62, 0.90, 0.88], [0.92, 0.94, 0.88], [0.98, 0.72, 0.74]);
    let spot = |tilt: f32, turn: f32| [turn.sin() * tilt.cos() * 24000.0, tilt.sin() * 24000.0, turn.cos() * tilt.cos() * 24000.0];
    for two in [(-FRAC_PI_2, edge), (-0.35, edge), (0.03, edge), (0.30, pale), (0.85, rose), (FRAC_PI_2, rose)].windows(2) {
        let ((a, low), (b, up)) = (two[0], two[1]);
        for i in 0..24 {
            let turn = |j: i32| TAU * j as f32 / 24.0;
            sky.quad([spot(a, turn(i + 1)), spot(a, turn(i)), spot(b, turn(i)), spot(b, turn(i + 1))], 9000.0, [low, low, up, up], false);
        }
    }

    vec![
        one("ReefGround", ground, grain as fn(usize, usize) -> Rgb),
        crate::newworld::edge("ReefLimit"),
        one("ReefWater", water, grain),
        one("ReefAbove", above, grain),
        one("ReefCoral", coral, dots),
        one("ReefFans", fans, dots),
        one("ReefShells", shells, plain),
        Own { name: "ReefSky", like: "SkyCloudSea", piece: sky, picture: plain },
    ]
}

pub(crate) fn level() -> Level {
    let on = |name: &'static str, x: f32, up: f32, z: f32| put(name, [x, high(x, z) + up, z]);
    let mut things: Vec<Put> = ["ReefGround", "ReefWater", "ReefAbove", "ReefCoral", "ReefFans", "ReefShells", "ReefLimit", "ReefSky"].map(|name| put(name, [0.0; 3])).into();
    things.push(Put { args: &[("CameraId", 0)], from: "DesertRuinStage", ..put("EntranceCameraObj", [0.0; 3]) });
    for i in [1, 4, 7, 10] {
        let [x, y, z] = step(i);
        things.push(put("Coin", [x, y + 130.0, z]));
    }
    for i in 0..8 {
        let (s, c) = (i as f32 * TAU / 8.0).sin_cos();
        things.push(put("Coin", [s * 800.0, UNDER + 500.0 + i as f32 * 220.0, c * 800.0]));
    }
    for (x, z) in [(-2300.0, 2100.0), (-2600.0, 2400.0), (2500.0, 1300.0), (2700.0, 1700.0), (-700.0, -3200.0)] {
        things.push(on("Kuribo", x, 10.0, z));
    }
    things.push(Put { args: &[("Arg0", 0)], ..on("CoinCollect", -1300.0, 160.0, 3200.0) });
    things.push(Put { args: &[("Arg0", 1)], ..put("CoinCollect", [900.0, UNDER + 1300.0, -900.0]) });
    things.push(Put { args: &[("Arg0", 2)], ..on("CoinCollect", -900.0, 140.0, -3700.0) });
    // fish in both seas, Bloopers only in the upper one
    for (x, y, z) in [(1300.0, -250.0, 2900.0), (-1500.0, -250.0, 600.0), (-1200.0, 2300.0, 700.0), (1300.0, 3100.0, -600.0)] {
        things.push(put("Pukupuku", [x, y, z]));
    }
    // they look down on everybody
    for (x, y, z) in [(-900.0, 2900.0, -1100.0), (1000.0, 2100.0, 1000.0)] {
        things.push(put("Gesso", [x, y, z]));
    }
    things.push(Put { turned: 200.0, from: "BridgePukupukuStage", args: &[("SwitchAppear", -1)], ..put("Kinopio", KEEPER) });
    for (name, spot) in crate::moons::NAMES.iter().zip(crate::moons::SPOTS.iter().find(|level| level.stage == STAGE).map_or(&[][..], |level| level.spots)) {
        things.push(Put { args: &[("Arg1", crate::moons::TURN)], ..put(name, spot.map(f32::from)) });
    }
    things.push(Put { from: "DesertRuinStage", ..on("RestartObj", 300.0, 0.0, 560.0) });
    Level {
        start: [0.0, high(0.0, 4200.0) + 20.0, 4200.0],
        faces: 180.0,
        goal: [0.0, OVER + 70.0, -200.0],
        things,
        areas: vec![
            Put { scale: 12.6, ..put("WaterArea", [0.0, LOW - 12600.0, 0.0]) },
            Put { scale: (OVER - UNDER) / 1000.0, ..put("WaterArea", [0.0, UNDER, 0.0]) },
            Put { scale: 40.0, ..put("DeathArea", [0.0, -41200.0, 0.0]) },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// up the shelves with plain jumps, and from the last one into the water
    #[test]
    fn the_coral_can_be_climbed() {
        for i in 1..11 {
            let (a, b) = (step(i - 1), step(i));
            assert!(b[1] - a[1] < 220.0 && (b[0] - a[0]).hypot(b[2] - a[2]) - 400.0 < 260.0);
        }
        assert!(UNDER - step(10)[1] < 200.0 && step(0)[1] - high(step(0)[0], step(0)[2]) < 220.0);
    }
}
