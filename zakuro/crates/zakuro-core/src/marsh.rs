//! the Claude world's second level, the Lantern Marsh: a night marsh around a dark lamp tower. Three lamps stand on its islands,
//! and each one that's lit makes a third of the stair of light around the tower solid. All drawn here, from nothing.
use crate::newworld::{mix, noise, put, Level, Own, Put, Rgb, LIKE};
use crate::solid::{Corner, Piece, V};
use std::f32::consts::{FRAC_PI_2, TAU};

pub const STAGE: &str = "TestAoyagiBeatBlockStage";
/// where the lamplighter stands
pub const KEEPER: V = [500.0, 78.0, 4350.0];

const MOSS: Rgb = [0.26, 0.50, 0.46];
const MUD: Rgb = [0.24, 0.20, 0.36];
const WOOD: Rgb = [0.50, 0.34, 0.42];
const WOOD_SIDE: Rgb = [0.32, 0.22, 0.36];
const PAPER: Rgb = [1.0, 0.80, 0.44];
const ROSE: Rgb = [1.0, 0.52, 0.50];
const LIGHT: Rgb = [0.72, 1.0, 0.80];
const REED: Rgb = [0.36, 0.86, 0.70];

/// the islands: middle, how wide, how high
const ISLANDS: [[f32; 4]; 7] = [
    [0.0, 4700.0, 1100.0, 80.0],
    [-2700.0, 2500.0, 950.0, 110.0],
    [2900.0, 1500.0, 950.0, 140.0],
    [-2500.0, -1700.0, 950.0, 120.0],
    [0.0, 0.0, 1500.0, 150.0],
    [900.0, -3900.0, 1000.0, 100.0],
    [4400.0, -1700.0, 750.0, 220.0],
];
/// how high the water stands, the tower's top, and the lamps' switches
const WATER: f32 = -60.0;
const TOP: f32 = 1560.0;
const LAMPS: [([f32; 2], i32); 3] = [([-2700.0, 2500.0], 60), ([2900.0, 1500.0], 61), ([-2500.0, -1700.0], 62)];

fn high(x: f32, z: f32) -> f32 {
    let bed = -420.0 + (x * 0.0021).sin() * (z * 0.0017).cos() * 60.0;
    let land = ISLANDS.iter().map(|&[a, b, wide, up]| {
        let far = ((x - a).hypot(z - b) / wide).min(1.0);
        let soft = ((1.0 - far) * 2.6).min(1.0);
        bed + (up - bed) * soft * soft * (3.0 - 2.0 * soft)
    });
    let rim = ((x.hypot(z) - 5900.0) / 900.0).clamp(0.0, 1.0);
    land.fold(bed, f32::max).max(bed + (760.0 - bed) * rim * rim)
}

fn moss(x: usize, y: usize) -> Rgb {
    let v = 0.80 + noise(x, y, 8) * 0.14 + noise(x, y, 3) * 0.10;
    [v, v, v * 1.02]
}
fn planks(x: usize, y: usize) -> Rgb {
    let v = if x % 16 == 0 { 0.55 } else { 0.86 + noise(x / 3, y, 6) * 0.14 };
    [v, v * 0.97, v]
}
fn plain(_: usize, _: usize) -> Rgb {
    [1.0; 3]
}

/// a paper lantern, its middle at the origin
fn lantern(wide: f32, tint: Rgb) -> Piece {
    let mut piece = Piece::default();
    let glow = mix(tint, [1.0, 1.0, 0.9], 0.55);
    let rows = [(-0.9, 0.45), (-0.5, 0.92), (0.0, 1.05), (0.5, 0.92), (0.9, 0.45)];
    for two in rows.windows(2) {
        let of = |y: f32| if y.abs() < 0.1 { glow } else { tint };
        piece.ring([0.0, two[0].0 * wide, 0.0], two[0].1 * wide, [0.0, two[1].0 * wide, 0.0], two[1].1 * wide, 10, 200.0, [of(two[0].0), of(two[1].0)], true);
    }
    piece.lid([0.0, wide * 0.9, 0.0], wide * 0.45, 10, 200.0, WOOD, true);
    piece
}

/// a step of light, seen and felt from both sides
fn step(piece: &mut Piece, at: V, half: f32, tint: Rgb) {
    piece.cube([at[0] - half, at[1] - 36.0, at[2] - half], [at[0] + half, at[1], at[2] + half], 300.0, tint, mix(tint, REED, 0.6), true);
}

/// the stair around the tower: thirteen steps, a turn and a bit
fn stair(which: usize) -> V {
    let (s, c) = (0.5 + which as f32 * TAU / 12.0).sin_cos();
    [s * 900.0, 260.0 + which as f32 * 104.0, c * 900.0]
}

pub(crate) fn own() -> Vec<Own> {
    let one = |name, piece, picture| Own { name, like: LIKE, piece, picture };
    let mut ground = Piece::default();
    ground.field([-7000.0, -7000.0], 350.0, [40, 40], 700.0, &|x, z| Some(high(x, z)), &|x, z, up| {
        mix(MUD, mix(MOSS, REED, 0.25), ((high(x, z) + 90.0) / 170.0).clamp(0.0, 1.0) * up[1])
    });

    let mut water = Piece::default();
    water.lid([0.0, WATER, 0.0], 6700.0, 28, 900.0, [0.30, 0.24, 0.56], false);
    let under: Vec<_> = water.seen.iter().map(|&[a, b, c]| [a, c, b].map(|corner| Corner { tint: [0.44, 0.40, 0.74], ..corner })).collect();
    water.seen.extend(under);

    // walks on stilts from island to island, w/ boards missing
    let mut walks = Piece::default();
    for (from, to, missing) in [([0.0, 3900.0], [0.0, 1250.0], 3), ([-700.0, 4250.0], [-2150.0, 3050.0], 9), ([950.0, 700.0], [2250.0, 1200.0], 9), ([-1000.0, -700.0], [-1850.0, -1250.0], 9), ([300.0, -1300.0], [750.0, -3100.0], 4), ([3400.0, 800.0], [4150.0, -1150.0], 5)] {
        let (dx, dz): (f32, f32) = (to[0] - from[0], to[1] - from[1]);
        let count = (dx.hypot(dz) / 330.0) as usize;
        for i in (0..=count).filter(|i| *i != missing) {
            let by = i as f32 / count as f32;
            let (x, z, y) = (from[0] + dx * by, from[1] + dz * by, 70.0 + (i % 2) as f32 * 14.0);
            walks.cube([x - 170.0, y - 30.0, z - 170.0], [x + 170.0, y, z + 170.0], 340.0, WOOD, WOOD_SIDE, true);
            for side in [-130.0, 130.0] {
                walks.ring([x + side, -420.0, z], 20.0, [x + side, y - 30.0, z], 20.0, 6, 200.0, [WOOD_SIDE, WOOD], false);
            }
        }
    }

    // the tower: a tall round trunk of boards, its deck, and the dark lamp over it on four posts
    let mut tower = Piece::default();
    tower.ring([0.0, 100.0, 0.0], 430.0, [0.0, 900.0, 0.0], 300.0, 14, 500.0, [WOOD_SIDE, WOOD], true);
    tower.ring([0.0, 900.0, 0.0], 300.0, [0.0, TOP - 160.0, 0.0], 340.0, 14, 500.0, [WOOD, WOOD], true);
    tower.ring([0.0, TOP - 160.0, 0.0], 340.0, [0.0, TOP, 0.0], 660.0, 14, 500.0, [WOOD_SIDE, ROSE], true);
    tower.lid([0.0, TOP, 0.0], 660.0, 14, 340.0, mix(WOOD, PAPER, 0.3), true);
    for i in 0..4 {
        // none stands where the stairs arrive
        let (s, c) = (0.5 + TAU * (i as f32 + 0.5) / 4.0).sin_cos();
        tower.ring([s * 560.0, TOP, c * 560.0], 34.0, [s * 440.0, TOP + 900.0, c * 440.0], 26.0, 8, 200.0, [WOOD_SIDE, WOOD], true);
    }
    tower.ring([0.0, TOP + 880.0, 0.0], 760.0, [0.0, TOP + 1240.0, 0.0], 0.0, 14, 500.0, [ROSE, mix(ROSE, MUD, 0.5)], true);
    tower.join(&lantern(230.0, mix(PAPER, MUD, 0.45)), 0.0, [0.0, TOP + 650.0, 0.0]);

    // a lamp on every one of the three islands: the post beside the switch
    let mut lamps = Piece::default();
    for ([x, z], _) in LAMPS {
        let y = high(x, z);
        lamps.ring([x + 330.0, y - 40.0, z], 40.0, [x + 330.0, y + 620.0, z], 26.0, 8, 200.0, [WOOD_SIDE, WOOD], true);
        lamps.cube([x - 30.0, y + 590.0, z - 24.0], [x + 370.0, y + 630.0, z + 24.0], 200.0, WOOD, WOOD_SIDE, true);
        lamps.join(&lantern(120.0, PAPER), 0.0, [x, y + 460.0, z]);
    }

    // reeds that glow at their tips, in bunches along the shores
    let mut reeds = Piece::default();
    for (n, &[a, b, wide, _]) in ISLANDS.iter().enumerate() {
        for i in 0..11 {
            let turn = TAU * i as f32 / 11.0 + n as f32;
            let far = wide * (0.74 + (i * 7 % 5) as f32 * 0.035);
            let (x, z) = (a + turn.sin() * far, b + turn.cos() * far);
            let (y, tall) = (high(x, z) - 20.0, 190.0 + (i * 37 % 90) as f32);
            reeds.ring([x, y, z], 13.0, [x + 24.0, y + tall, z], 7.0, 4, 100.0, [MOSS, REED], false);
            reeds.ring([x + 24.0, y + tall, z], 17.0, [x + 30.0, y + tall + 70.0, z], 5.0, 5, 100.0, [LIGHT, [1.0; 3]], false);
        }
    }

    // the lamplighter's hut on stilts, in the east
    let mut hut = Piece::default();
    let (x, z) = (4400.0, -1700.0);
    hut.cube([x - 330.0, 200.0, z - 330.0], [x + 330.0, 620.0, z + 330.0], 330.0, WOOD, WOOD_SIDE, false);
    hut.ring([x, 600.0, z], 640.0, [x, 1040.0, z], 0.0, 4, 400.0, [ROSE, mix(ROSE, PAPER, 0.4)], true);
    hut.quad([[x - 90.0, 330.0, z + 334.0], [x + 90.0, 330.0, z + 334.0], [x + 90.0, 500.0, z + 334.0], [x - 90.0, 500.0, z + 334.0]], 200.0, [PAPER; 4], false);

    let third = |from: usize, to: usize| {
        let mut piece = Piece::default();
        (from..to).for_each(|i| step(&mut piece, stair(i), 165.0, mix(LIGHT, PAPER, i as f32 / 13.0)));
        piece
    };

    // the lamplighter's thank-you: paper lanterns that rise over the start, one after the other
    let mut floats = Piece::default();
    for i in 0..6 {
        let i = i as f32;
        floats.join(&lantern(150.0, if i as u32 % 2 == 0 { PAPER } else { ROSE }), i, [-350.0 - i * 330.0, 120.0 + i * 125.0, 4500.0 + (i * 1.3).sin() * 160.0]);
    }

    // the sky from inside: violet fog that thins out into a deep blue, w/ far lanterns for stars
    let mut sky = Piece::default();
    let (fog, dusk, deep) = ([0.44, 0.30, 0.58], [0.24, 0.18, 0.46], [0.07, 0.07, 0.22]);
    let far = 24000.0;
    let spot = |tilt: f32, turn: f32| [turn.sin() * tilt.cos() * far, tilt.sin() * far, turn.cos() * tilt.cos() * far];
    for two in [(-FRAC_PI_2, fog), (-0.35, fog), (0.04, fog), (0.22, mix(fog, dusk, 0.6)), (0.50, dusk), (0.95, deep), (FRAC_PI_2, deep)].windows(2) {
        let ((a, low), (b, up)) = (two[0], two[1]);
        for i in 0..24 {
            let turn = |j: i32| TAU * j as f32 / 24.0;
            sky.quad([spot(a, turn(i + 1)), spot(a, turn(i)), spot(b, turn(i)), spot(b, turn(i + 1))], 9000.0, [low, low, up, up], false);
        }
    }
    for i in 0..46 {
        let (tilt, turn, wide) = (0.16 + (i * 29 % 46) as f32 * 0.021, i as f32 * 2.4, 90.0 + (i * 13 % 7) as f32 * 26.0);
        let mid = spot(tilt, turn).map(|v| v * 0.95);
        let (side, tint) = ([turn.cos(), 0.0, -turn.sin()], if i % 3 == 0 { ROSE } else { PAPER });
        let four = [(-1.0, 0.0), (0.0, 1.3), (1.0, 0.0), (0.0, -1.3)].map(|(a, b)| [mid[0] + side[0] * a * wide, mid[1] + b * wide, mid[2] + side[2] * a * wide]);
        sky.quad(four, 500.0, [tint; 4], false);
        sky.quad([four[3], four[2], four[1], four[0]], 500.0, [tint; 4], false);
    }

    vec![
        one("MarshGround", ground, moss as fn(usize, usize) -> Rgb),
        crate::newworld::edge("MarshLimit"),
        one("MarshWater", water, moss),
        one("MarshWalks", walks, planks),
        one("MarshTower", tower, planks),
        one("MarshLamps", lamps, plain),
        one("MarshReeds", reeds, plain),
        one("MarshHut", hut, planks),
        one("MarshStairA", third(0, 5), plain),
        one("MarshStairB", third(5, 9), plain),
        one("MarshStairC", third(9, 13), plain),
        one("MarshFloats", floats, plain),
        Own { name: "MarshSky", like: "SkyCloudSea", piece: sky, picture: plain },
    ]
}

pub(crate) fn level() -> Level {
    let on = |name: &'static str, x: f32, up: f32, z: f32| put(name, [x, high(x, z) + up, z]);
    let mut things: Vec<Put> = ["MarshGround", "MarshWater", "MarshWalks", "MarshTower", "MarshLamps", "MarshReeds", "MarshHut", "MarshFloats", "MarshLimit", "MarshSky"].map(|name| put(name, [0.0; 3])).into();
    things.push(Put { args: &[("SwitchAppear", 60)], ..put("MarshStairA", [0.0; 3]) });
    things.push(Put { args: &[("SwitchAppear", 61)], ..put("MarshStairB", [0.0; 3]) });
    things.push(Put { args: &[("SwitchAppear", 62)], ..put("MarshStairC", [0.0; 3]) });
    things.push(Put { args: &[("CameraId", 0)], from: "DesertRuinStage", ..put("EntranceCameraObj", [0.0; 3]) });
    let [a, b, c]: [&'static [(&str, i32)]; 3] = [&[("SwitchA", 60)], &[("SwitchA", 61)], &[("SwitchA", 62)]];
    for (([x, z], _), args) in LAMPS.into_iter().zip([a, b, c]) {
        things.push(Put { args, from: "DesertRuinStage", ..on("TrampleSwitch", x, 0.0, z) });
    }
    // coins along the walks, and one over every fourth step of the stair
    for (x, z) in [(0.0, 3400.0), (0.0, 3070.0), (0.0, 2080.0), (-1200.0, 3830.0), (-1650.0, 3460.0), (1600.0, 950.0), (-1430.0, -980.0), (520.0, -2200.0), (3780.0, -180.0)] {
        things.push(put("Coin", [x, 200.0, z]));
    }
    for i in [3, 7, 11] {
        let [x, y, z] = stair(i);
        things.push(put("Coin", [x, y + 130.0, z]));
    }
    for (x, z) in [(-2300.0, 2200.0), (2500.0, 1800.0), (3200.0, 1200.0), (-2800.0, -1300.0), (700.0, 500.0), (700.0, -3700.0), (1200.0, -4100.0)] {
        things.push(on("Kuribo", x, 10.0, z));
    }
    // on the hut's roof, under the first gap in the walk, and behind the lamp in the north
    things.push(Put { args: &[("Arg0", 0)], ..put("CoinCollect", [4400.0, 1120.0, -1700.0]) });
    things.push(Put { args: &[("Arg0", 1)], ..put("CoinCollect", [0.0, -270.0, 2900.0]) });
    things.push(Put { args: &[("Arg0", 2)], ..on("CoinCollect", 1300.0, 120.0, -4300.0) });
    // Boos around the dark tower, and Bloopers between the islands
    for (x, y, z) in [(-600.0, 160.0, -900.0), (900.0, 160.0, -500.0), (-2700.0, 160.0, -1900.0), (1100.0, 160.0, -3600.0)] {
        things.push(on("Teresa", x, y, z));
    }
    // the water is theirs
    for (x, y, z) in [(1700.0, -220.0, 3300.0), (-1500.0, -220.0, 800.0), (2300.0, -220.0, -2400.0)] {
        things.push(put("Gesso", [x, y, z]));
    }
    things.push(Put { turned: 200.0, from: "BridgePukupukuStage", args: &[("SwitchAppear", -1)], ..put("Kinopio", KEEPER) });
    for (name, spot) in crate::moons::NAMES.iter().zip(crate::moons::SPOTS.iter().find(|level| level.stage == STAGE).map_or(&[][..], |level| level.spots)) {
        things.push(Put { args: &[("Arg1", crate::moons::TURN)], ..put(name, spot.map(f32::from)) });
    }
    things.push(Put { from: "DesertRuinStage", ..on("RestartObj", 700.0, 0.0, 900.0) });
    Level {
        start: [0.0, high(0.0, 4900.0) + 20.0, 4900.0],
        faces: 180.0,
        goal: [0.0, TOP, -200.0],
        things,
        areas: vec![Put { scale: 13.4, ..put("WaterArea", [0.0, WATER - 13400.0, 0.0]) }, Put { scale: 40.0, ..put("DeathArea", [0.0, -40900.0, 0.0]) }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// every step of the stair is a plain jump from the one before, and the deck from the last
    #[test]
    fn the_stair_can_be_climbed() {
        for i in 1..13 {
            let (a, b) = (stair(i - 1), stair(i));
            assert!(b[1] - a[1] < 220.0 && (b[0] - a[0]).hypot(b[2] - a[2]) - 330.0 < 260.0);
        }
        assert!(TOP - stair(12)[1] < 220.0 && stair(0)[1] - high(stair(0)[0], stair(0)[2]) < 220.0);
    }
}
