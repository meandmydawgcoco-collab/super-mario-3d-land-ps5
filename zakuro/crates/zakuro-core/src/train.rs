//! The Lost and Found's fifth level, The Night Train, in Super Mario 3D Land (European build): over the roofs of a train that never
//! gets anywhere. The train stands still and the night goes by, so that Mario runs on solid ground. Now and then a signal bridge
//! comes along, low enough to sweep the roofs: whoever sits in an open goods wagon lets it pass. All drawn here, from nothing.
use crate::newworld::{mix, noise, put, Level, Own, Put, Rgb, LIKE};
use crate::solid::{Corner, Piece, V};
use crate::System;
use std::f32::consts::{FRAC_PI_2, TAU};
use zakuro_cpu::Bus;

pub const STAGE: &str = "ClaudeTrainStage";
/// where the conductor stands
pub const KEEPER: V = [-250.0, 0.0, 3400.0];

const BRASS: Rgb = [0.96, 0.76, 0.36];
const IRON: Rgb = [0.26, 0.26, 0.34];
const GLOW: Rgb = [1.0, 0.90, 0.58];
const PAINTS: [Rgb; 4] = [[0.60, 0.20, 0.26], [0.18, 0.36, 0.50], [0.28, 0.44, 0.32], [0.46, 0.30, 0.52]];
const PARTS: [&str; 2] = ["TrainLand", "TrainGate"];

/// the wagons: the middle of the roof or the floor, half as wide and as long, and whether it's an open one
const WAGONS: [(V, f32, f32, bool); 12] = [
    ([0.0, 0.0, 3700.0], 420.0, 600.0, false),
    ([0.0, 0.0, 2500.0], 260.0, 450.0, false),
    ([0.0, -180.0, 1450.0], 260.0, 450.0, true),
    ([0.0, 0.0, 400.0], 260.0, 450.0, false),
    ([0.0, 60.0, -650.0], 260.0, 450.0, false),
    ([0.0, -180.0, -1700.0], 260.0, 450.0, true),
    ([0.0, 0.0, -2750.0], 260.0, 450.0, false),
    ([0.0, -180.0, -3800.0], 260.0, 450.0, true),
    // the engine
    ([0.0, 0.0, -5000.0], 420.0, 600.0, false),
    // a second train beside it
    ([760.0, 0.0, -650.0], 260.0, 450.0, false),
    ([760.0, 0.0, -1700.0], 260.0, 450.0, false),
    ([-760.0, 0.0, 400.0], 260.0, 450.0, false),
];
/// trunks on the roofs: their middle on the ground, and how high
const TRUNKS: [(V, f32); 4] = [([300.0, 0.0, 4150.0], 170.0), ([150.0, 60.0, -900.0], 170.0), ([-760.0, 0.0, 150.0], 170.0), ([-250.0, 0.0, -5150.0], 170.0)];

fn boards(x: usize, y: usize) -> Rgb {
    [if y % 64 < 3 { 0.66 } else { 0.88 + noise(x, y, 8) * 0.10 }; 3]
}
fn plain(_: usize, _: usize) -> Rgb {
    [1.0; 3]
}

/// the conductor's thank-you: suitcases like a stair
fn pile(i: usize) -> V {
    [300.0, 0.0, 3880.0 - 190.0 * i as f32]
}

/// the night goes by: how long until it looks the same again, how fast, and how far it's there
const AGAIN: f32 = 2400.0;
const SPEED: f32 = 45.0;
/// the signal bridge: its speed, how low it hangs over the roofs, and the frames between two of them
const COMES: f32 = 27.0;
const LOW: f32 = 25.0;
const EVERY: u32 = 560;
const FROM: f32 = -9500.0;

fn land() -> Piece {
    let mut piece = Piece::default();
    for k in 0..8 {
        let z = -12000.0 + AGAIN * k as f32;
        // sleepers under the rails
        for i in 0..12 {
            let at = z + 200.0 * i as f32;
            let flat = |low: f32, high: f32, long: f32, tint: Rgb, piece: &mut Piece| piece.quad([[low, -480.0, at + long], [high, -480.0, at + long], [high, -480.0, at], [low, -480.0, at]], 300.0, [tint; 4], false);
            flat(-1200.0, 1200.0, 70.0, [0.20, 0.17, 0.24], &mut piece);
        }
        // fir trees, houses w/ a light on, and lamps
        for i in 0..6u32 {
            let some = |by: u32| ((i * by + 13) % 31) as f32 / 31.0;
            for side in [-1.0f32, 1.0] {
                let (x, at, tall) = (side * (1700.0 + 2600.0 * some(17)), z + 400.0 * i as f32 + 200.0 * some(11) + side * 90.0, 500.0 + 500.0 * some(7));
                if i == 3 {
                    piece.cube([x - 260.0, -520.0, at - 220.0], [x + 260.0, -160.0, at + 220.0], 300.0, [0.14, 0.13, 0.24], [0.16, 0.15, 0.28], false);
                    let wall = x - side * 262.0;
                    let (a, b) = (at - 60.0 * side, at + 60.0 * side);
                    piece.quad([[wall, -400.0, a], [wall, -400.0, b], [wall, -280.0, b], [wall, -280.0, a]], 300.0, [GLOW; 4], false);
                } else {
                    piece.ring([x, -520.0, at], 190.0, [x, -520.0 + tall, at], 0.0, 7, 300.0, [[0.08, 0.13, 0.20], [0.13, 0.22, 0.30]], false);
                }
            }
        }
        for side in [-1.0f32, 1.0] {
            let x = side * 1350.0;
            piece.ring([x, -520.0, z], 14.0, [x, 40.0, z], 10.0, 6, 300.0, [IRON, IRON], false);
            piece.ring([x, 40.0, z], 44.0, [x, 110.0, z], 20.0, 8, 300.0, [GLOW, BRASS], false);
        }
    }
    piece.felt.clear();
    piece
}

/// two legs, and a beam that sweeps the roofs, striped so that one sees it coming
fn gate() -> Piece {
    let mut piece = Piece::default();
    for side in [-1.0f32, 1.0] {
        let x = side * 1150.0;
        piece.cube([x - 40.0, -520.0, -40.0], [x + 40.0, 420.0, 40.0], 300.0, IRON, IRON, false);
    }
    for i in 0..10 {
        let tint = if i % 2 == 0 { [0.95, 0.30, 0.26] } else { [0.97, 0.95, 0.90] };
        let x = -1150.0 + 230.0 * i as f32;
        piece.cube([x, LOW, -45.0], [x + 230.0, 420.0, 45.0], 300.0, tint, tint, true);
    }
    for x in [-500.0f32, 0.0, 500.0] {
        piece.ring([x, 200.0, 46.0], 60.0, [x, 200.0, 47.0], 60.0, 10, 300.0, [GLOW, GLOW], false);
    }
    piece.felt.clear();
    piece
}

pub(crate) fn own() -> Vec<Own> {
    let one = |name, piece, picture| Own { name, like: LIKE, piece, picture };
    let mut train = Piece::default();
    for (i, ([x, y, z], wide, long, goods)) in WAGONS.into_iter().enumerate() {
        let paint = PAINTS[i * 3 % 4];
        let (low, high) = ([x - wide, y - 40.0, z - long], [x + wide, y, z + long]);
        if goods {
            train.cube(low, high, 300.0, [0.62, 0.48, 0.38], paint, true);
            // low walls at its sides
            for side in [-1.0f32, 1.0] {
                let (a, b) = (x + side * wide, x + side * (wide - 24.0));
                train.cube([a.min(b), y, z - long], [a.max(b), y + 70.0, z + long], 300.0, BRASS, paint, true);
            }
        } else {
            train.cube(low, high, 300.0, mix(paint, [0.8, 0.8, 0.9], 0.45), BRASS, true);
            let felt = train.felt.len();
            let (a, b) = (wide * 0.94, long * 0.98);
            train.cube([x - a, -400.0, z - b], [x + a, y - 40.0, z + b], 300.0, paint, paint, false);
            // lit windows on both sides, and one row where the player looks at it from behind
            for side in [-1.0f32, 1.0] {
                for k in 0..5 {
                    let (wall, at) = (x + side * (a + 3.0), z - b * 0.8 + b * 0.4 * k as f32);
                    let (p, q) = (at + 60.0 * side, at - 60.0 * side);
                    train.quad([[wall, y - 230.0, p], [wall, y - 230.0, q], [wall, y - 110.0, q], [wall, y - 110.0, p]], 300.0, [GLOW; 4], false);
                }
            }
            let back = z + b + 3.0;
            train.quad([[x - 90.0, y - 230.0, back], [x + 90.0, y - 230.0, back], [x + 90.0, y - 110.0, back], [x - 90.0, y - 110.0, back]], 300.0, [GLOW; 4], false);
            train.felt.truncate(felt);
        }
        // wheels, and the rod to the next one
        let felt = train.felt.len();
        train.cube([x - wide * 0.8, -470.0, z - long * 0.9], [x + wide * 0.8, if goods { y - 40.0 } else { -400.0 }, z + long * 0.9], 300.0, IRON, IRON, false);
        train.cube([x - 20.0, -330.0, z - long - 80.0], [x + 20.0, -300.0, z + long + 80.0], 300.0, IRON, IRON, false);
        train.felt.truncate(felt);
    }
    for ([x, y, z], tall) in TRUNKS {
        train.cube([x - 100.0, y, z - 100.0], [x + 100.0, y + tall, z + 100.0], 300.0, [0.66, 0.44, 0.30], [0.50, 0.30, 0.22], true);
    }
    // the engine's boiler, funnel and lamp
    train.ring([0.0, 0.0, -5420.0], 110.0, [0.0, 240.0, -5420.0], 90.0, 14, 300.0, [IRON, IRON], true);
    train.ring([0.0, 240.0, -5420.0], 90.0, [0.0, 320.0, -5420.0], 140.0, 14, 300.0, [BRASS, BRASS], true);
    train.lid([0.0, 320.0, -5420.0], 140.0, 14, 300.0, IRON, true);
    // the rails
    for x in [-890.0f32, -630.0, -150.0, 150.0, 630.0, 890.0] {
        train.quad([[x - 12.0, -474.0, 7000.0], [x + 12.0, -474.0, 7000.0], [x + 12.0, -474.0, -12000.0], [x - 12.0, -474.0, -12000.0]], 300.0, [[0.56, 0.58, 0.70]; 4], false);
    }
    // the ground of the night
    let corner = |x: f32, z: f32| Corner { at: [x, -520.0, z], up: [0.0, 1.0, 0.0], uv: [0.0; 2], tint: [0.10, 0.12, 0.20] };
    train.tri([corner(-16000.0, 16000.0), corner(16000.0, 16000.0), corner(16000.0, -18000.0)], false);
    train.tri([corner(-16000.0, 16000.0), corner(16000.0, -18000.0), corner(-16000.0, -18000.0)], false);
    let mut thanks = Piece::default();
    for i in 0..4 {
        let [x, y, z] = pile(i);
        thanks.cube([x - 95.0, y, z - 85.0], [x + 95.0, y + 125.0 * (i + 1) as f32, z + 85.0], 300.0, mix(PAINTS[i], [1.0; 3], 0.3), PAINTS[i], true);
    }
    let mut sky = Piece::default();
    let (deep, blue, glow, high) = ([0.06, 0.07, 0.14], [0.16, 0.18, 0.36], [0.46, 0.34, 0.50], [0.05, 0.06, 0.18]);
    let spot = |tilt: f32, turn: f32, far: f32| [turn.sin() * tilt.cos() * far, tilt.sin() * far, turn.cos() * tilt.cos() * far];
    for two in [(-FRAC_PI_2, deep), (-0.1, deep), (-0.02, glow), (0.18, blue), (0.6, high), (FRAC_PI_2, high)].windows(2) {
        let ((a, low), (b, up)) = (two[0], two[1]);
        for i in 0..24 {
            let turn = |j: i32| TAU * j as f32 / 24.0;
            sky.quad([spot(a, turn(i + 1), 24000.0), spot(a, turn(i), 24000.0), spot(b, turn(i), 24000.0), spot(b, turn(i + 1), 24000.0)], 9000.0, [low, low, up, up], false);
        }
    }
    // stars
    for i in 0..160u32 {
        let (tilt, turn) = (0.08 + ((i * 37) % 101) as f32 / 101.0 * 1.2, ((i * 59) % 163) as f32 / 163.0 * TAU);
        let by = 0.0016 + (i % 3) as f32 * 0.0008;
        sky.quad([spot(tilt - by, turn + by, 23500.0), spot(tilt - by, turn - by, 23500.0), spot(tilt + by, turn - by, 23500.0), spot(tilt + by, turn + by, 23500.0)], 9000.0, [[0.95, 0.95, 1.0]; 4], false);
    }
    vec![
        one("TrainWagons", train, boards as fn(usize, usize) -> Rgb),
        one(PARTS[0], land(), plain),
        one(PARTS[1], gate(), plain),
        one("TrainThanks", thanks, plain),
        Own { name: "TrainSky", like: "SkyCloudSea", piece: sky, picture: plain },
    ]
}

pub(crate) fn level() -> Level {
    let mut things: Vec<Put> = ["TrainWagons", PARTS[0], "TrainThanks", "TrainSky"].map(|name| put(name, [0.0; 3])).into();
    things.push(put(PARTS[1], [0.0, 0.0, FROM]));
    things.push(Put { args: &[("CameraId", 0)], from: "DesertRuinStage", ..put("EntranceCameraObj", [0.0; 3]) });
    for ([x, y, z], ..) in &WAGONS[1..8] {
        for off in [-250.0, 250.0] {
            things.push(put("Coin", [*x, y + 90.0, z + off]));
        }
    }
    for (x, y, z) in [(100.0, 10.0, 2300.0), (-100.0, 10.0, 500.0), (-100.0, 70.0, -500.0), (760.0, 10.0, -700.0), (100.0, 10.0, -2900.0), (-150.0, 10.0, -4800.0)] {
        things.push(put("Kuribo", [x, y, z]));
    }
    things.push(Put { args: &[("Arg0", 0)], ..put("CoinCollect", [-760.0, 150.0, 600.0]) });
    things.push(Put { args: &[("Arg0", 1)], ..put("CoinCollect", [760.0, 150.0, -950.0]) });
    things.push(Put { args: &[("Arg0", 2)], ..put("CoinCollect", [250.0, 150.0, -5400.0]) });
    things.push(Put { turned: 150.0, from: "BridgePukupukuStage", args: &[("SwitchAppear", -1)], ..put("Kinopio", KEEPER) });
    for (name, spot) in crate::moons::NAMES.iter().zip(crate::moons::SPOTS.iter().find(|level| level.stage == STAGE).map_or(&[][..], |level| level.spots)) {
        things.push(Put { args: &[("Arg1", crate::moons::TURN)], ..put(name, spot.map(f32::from)) });
    }
    things.push(Put { from: "DesertRuinStage", ..put("RestartObj", [150.0, -180.0, -1500.0]) });
    Level {
        start: [0.0, 20.0, 4150.0],
        faces: 180.0,
        goal: [0.0, 0.0, -5050.0],
        things,
        areas: vec![Put { scale: 40.0, ..put("DeathArea", [0.0, -41000.0, 0.0]) }],
    }
}

/// where the signal bridge is. One after the other, whatever he does
fn comes(beat: u32) -> f32 {
    FROM + (beat % EVERY) as f32 * COMES
}

/// how far it's lifted: it's out of the way over the first car, where he starts, and over the engine
fn lifted(z: f32) -> f32 {
    ((z - 2500.0).max(-4100.0 - z).max(0.0) * 1.1).min(700.0)
}

#[derive(Default)]
pub struct Train {
    look: u32,
    beat: u32,
    parts: Vec<u32>,
    calm: u32,
}

impl Train {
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
                if parts.len() == PARTS.len() {
                    self.parts = parts;
                    log::info!("train: off it goes");
                }
            }
            return;
        }
        self.beat += 1;
        self.calm = self.calm.saturating_sub(1);
        crate::odyssey::move_to(system, self.parts[0], [0.0, 0.0, self.beat as f32 * SPEED % AGAIN]);
        let z = comes(self.beat);
        crate::odyssey::move_to(system, self.parts[1], [0.0, lifted(z), z]);
        let me: V = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(block + k)));
        // the bridge goes on while he shows a moon: standing still it could hide him. It just doesn't hurt then
        if self.calm == 0 && system.odyssey.wins().is_none() && (me[2] - z).abs() < 45.0 + 35.0 && me[1] + 90.0 > LOW + lifted(z) && me[1] < 420.0 + lifted(z) {
            log::debug!("train: ouch");
            system.odyssey.struck();
            self.calm = 130;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_can_be_walked_and_ducked() {
        for two in WAGONS[..9].windows(2) {
            let gap = two[0].0[2] - two[0].2 - (two[1].0[2] + two[1].2);
            assert!((0.0..260.0).contains(&gap) && two[1].0[1] - two[0].0[1] < 200.0, "{gap}");
        }
        // in an open wagon he's under the beam, on every roof he isn't
        for (at, _, _, goods) in WAGONS {
            assert_eq!(at[1] + 90.0 > LOW, !goods);
        }
        // and nobody is hit where he starts, or at the flagpole
        assert!(lifted(3100.0) > 500.0 && lifted(-4600.0) > 500.0 && lifted(0.0) == 0.0);
        // from one open wagon to the next there's more than enough time between two bridges
        assert!(3150.0 / 14.0 < EVERY as f32 - 3150.0 / COMES);
    }
}
