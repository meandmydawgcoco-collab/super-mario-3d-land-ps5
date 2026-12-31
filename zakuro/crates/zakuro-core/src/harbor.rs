//! The Lost and Found's first level, Umbrella Harbor, in Super Mario 3D Land (European build): piers in a warm sea, and umbrellas as
//! big as carousels between them. It rains and stops by turns: the red ones are open in the rain, the yellow ones in the sun, and
//! for a moment both. Whoever falls only gets wet. All drawn here, from nothing.
use crate::newworld::{mix, noise, put, Level, Own, Put, Rgb, LIKE};
use crate::solid::{Corner, Piece, V};
use crate::System;
use std::f32::consts::{FRAC_PI_2, TAU};
use zakuro_cpu::Bus;

pub const STAGE: &str = "ClaudeHarborStage";
/// where the sailor stands
pub const KEEPER: V = [-600.0, 0.0, 3150.0];
/// how high the sea stands
const WATER: f32 = -130.0;

const PLANK: Rgb = [0.82, 0.70, 0.56];
const POST: Rgb = [0.50, 0.38, 0.34];
const RED: Rgb = [0.90, 0.30, 0.32];
const YELLOW: Rgb = [1.0, 0.82, 0.30];
const WHITE: Rgb = [0.98, 0.96, 0.92];
const SEA: Rgb = [0.20, 0.52, 0.62];
/// open and shut, for the rain's and the sun's
const PARTS: [[&str; 2]; 2] = [["HarborRainOpen", "HarborRainShut"], ["HarborSunOpen", "HarborSunShut"]];
const RAIN: &str = "HarborRain";

/// the piers: the middle of the top, half as wide and as long
const PIERS: [(V, f32, f32); 6] = [
    ([0.0, 0.0, 3400.0], 900.0, 800.0),
    ([0.0, 60.0, 700.0], 600.0, 500.0),
    ([0.0, 60.0, -1750.0], 350.0, 400.0),
    ([0.0, 420.0, -4600.0], 800.0, 800.0),
    ([1800.0, 120.0, 700.0], 300.0, 300.0),
    ([-1800.0, 520.0, -4600.0], 300.0, 300.0),
];
/// half an umbrella
const WIDE: f32 = 190.0;
/// the umbrellas: whose, 0 the rain's and 1 the sun's, and the middle of the top
const UMBRELLAS: [(usize, V); 13] = [
    // first only the rain's
    (0, [0.0, 20.0, 2350.0]),
    (0, [0.0, 40.0, 1890.0]),
    (0, [0.0, 60.0, 1430.0]),
    // then one of each kind by turns
    (0, [0.0, 70.0, -50.0]),
    (1, [0.0, 80.0, -510.0]),
    (0, [0.0, 80.0, -970.0]),
    // and up to the lighthouse
    (1, [0.0, 150.0, -2460.0]),
    (0, [0.0, 240.0, -2970.0]),
    (1, [0.0, 330.0, -3480.0]),
    // to the sides
    (1, [860.0, 80.0, 700.0]),
    (0, [1300.0, 100.0, 700.0]),
    (0, [-860.0, 80.0, 700.0]),
    (1, [-1150.0, 480.0, -4600.0]),
];
const CRATES: [(V, f32); 2] = [([700.0, 0.0, 3950.0], 170.0), ([600.0, 420.0, -4050.0], 190.0)];

/// rafts to get out of the water again
const RAFTS: [V; 4] = [[700.0, -95.0, 2470.0], [450.0, -95.0, 1330.0], [240.0, -95.0, -1220.0], [240.0, -95.0, -2280.0]];

fn planks(x: usize, y: usize) -> Rgb {
    [if y % 32 < 2 { 0.72 } else { 0.86 + noise(x / 6, y, 4) * 0.12 }; 3]
}
fn plain(_: usize, _: usize) -> Rgb {
    [1.0; 3]
}
fn waves(x: usize, y: usize) -> Rgb {
    [0.86 + noise(x, y, 16) * 0.10 + noise(x, y, 4) * 0.05; 3]
}

/// an umbrella w/ its top at the origin, on a pole that goes down into the sea
fn open(cloth: Rgb) -> Piece {
    let mut piece = Piece::default();
    let sides = 12;
    let spot = |wide: f32, y: f32, i: u32| {
        let (s, c) = (TAU * i as f32 / sides as f32).sin_cos();
        [s * wide, y, c * wide]
    };
    for i in 0..sides {
        // a slice of cloth, a slice of white
        let tint = if i % 2 == 0 { cloth } else { WHITE };
        let up = |wide: f32, y: f32, i: u32| Corner { at: spot(wide, y, i), up: [0.0, 1.0, 0.0], uv: [0.0; 2], tint };
        piece.tri([up(WIDE, -26.0, i), up(WIDE, -26.0, i + 1), up(0.0, 0.0, i)], true);
        // from below, and the edge that hangs down
        let dark = tint.map(|v| v * 0.6);
        let down = |wide: f32, y: f32, i: u32| Corner { at: spot(wide, y, i), up: [0.0, -1.0, 0.0], uv: [0.0; 2], tint: dark };
        piece.tri([down(WIDE, -28.0, i + 1), down(WIDE, -28.0, i), down(0.0, -4.0, i)], true);
        piece.quad([spot(WIDE, -58.0, i), spot(WIDE, -58.0, i + 1), spot(WIDE, -26.0, i + 1), spot(WIDE, -26.0, i)], 300.0, [tint.map(|v| v * 0.85); 4], true);
    }
    piece.ring([0.0, 0.0, 0.0], 9.0, [0.0, 34.0, 0.0], 5.0, 8, 200.0, [POST, WHITE], false);
    piece.ring([0.0, -900.0, 0.0], 14.0, [0.0, -4.0, 0.0], 14.0, 8, 200.0, [POST, POST], false);
    piece
}

/// the same one, folded up along its pole
fn shut(cloth: Rgb) -> Piece {
    let mut piece = Piece::default();
    piece.ring([0.0, -900.0, 0.0], 14.0, [0.0, -200.0, 0.0], 14.0, 8, 200.0, [POST, POST], false);
    piece.ring([0.0, -200.0, 0.0], 44.0, [0.0, -10.0, 0.0], 14.0, 10, 200.0, [cloth.map(|v| v * 0.7), cloth], false);
    piece.ring([0.0, -10.0, 0.0], 14.0, [0.0, 34.0, 0.0], 5.0, 8, 200.0, [WHITE, WHITE], false);
    piece
}

/// how high and how wide the rain repeats itself, so that it can fall for ever and go along with Mario
const FALLS: f32 = 1200.0;
const CELL: f32 = 800.0;

fn rain() -> Piece {
    let mut piece = Piece::default();
    for i in 0..11u32 {
        let some = |by: u32| ((i * by + 37) % 101) as f32 / 101.0;
        let (x, z, y) = (some(47) * CELL, some(71) * CELL, some(29) * FALLS);
        for cell in 0..32 {
            let (a, b, c) = ((cell % 4) as f32 * CELL + x - 2.0 * CELL, (cell / 4 % 4) as f32 * CELL + z - 2.0 * CELL, (cell / 16) as f32 * FALLS + y);
            let tint = [[0.80, 0.90, 1.0]; 4];
            piece.quad([[a - 2.5, c, b], [a + 2.5, c, b], [a + 2.5, c + 90.0, b], [a - 2.5, c + 90.0, b]], 100.0, tint, false);
            piece.quad([[a, c, b + 2.5], [a, c, b - 2.5], [a, c + 90.0, b - 2.5], [a, c + 90.0, b + 2.5]], 100.0, tint, false);
        }
    }
    piece
}

/// the sailor's thank-you: barrels like a stair
fn pile(i: usize) -> V {
    [-650.0, 125.0 * (i + 1) as f32, 3950.0 - 230.0 * i as f32]
}

fn barrel(piece: &mut Piece, top: V, tall: f32) {
    let low = |y: f32| [top[0], top[1] - tall + y, top[2]];
    piece.ring(low(0.0), 95.0, low(tall), 105.0, 14, 200.0, [POST, PLANK], true);
    piece.lid(top, 105.0, 14, 200.0, PLANK, true);
}

pub(crate) fn own() -> Vec<Own> {
    let one = |name, piece, picture| Own { name, like: LIKE, piece, picture };
    let mut piers = Piece::default();
    for ([x, y, z], wide, long) in PIERS {
        piers.cube([x - wide, y - 60.0, z - long], [x + wide, y, z + long], 512.0, PLANK, POST, true);
        let felt = piers.felt.len();
        for (a, b) in [(-0.85, -0.85), (0.85, -0.85), (0.85, 0.85), (-0.85, 0.85)] {
            piers.ring([x + a * wide, -1300.0, z + b * long], 40.0, [x + a * wide, y - 60.0, z + b * long], 40.0, 10, 256.0, [POST, POST], false);
        }
        piers.felt.truncate(felt);
    }
    for ([x, y, z], tall) in CRATES {
        piers.cube([x - 110.0, y, z - 110.0], [x + 110.0, y + tall, z + 110.0], 256.0, PLANK, POST, true);
    }
    for [x, y, z] in RAFTS {
        piers.cube([x - 110.0, y - 50.0, z - 110.0], [x + 110.0, y, z + 110.0], 256.0, PLANK, POST, true);
    }
    // the lighthouse, in stripes
    let tower = [-520.0, 420.0, -5150.0];
    let up = |y: f32| [tower[0], tower[1] + y, tower[2]];
    for i in 0..5 {
        let (y, wide) = (i as f32 * 170.0, 170.0 - i as f32 * 12.0);
        let tint = if i % 2 == 0 { WHITE } else { RED };
        piers.ring(up(y), wide, up(y + 170.0), wide - 12.0, 16, 300.0, [tint.map(|v| v * 0.85), tint], true);
    }
    piers.lid(up(850.0), 110.0, 16, 300.0, POST, true);
    piers.ring(up(850.0), 60.0, up(960.0), 60.0, 12, 300.0, [YELLOW, [1.0, 0.95, 0.7]], true);
    piers.ring(up(960.0), 90.0, up(1040.0), 4.0, 12, 300.0, [RED, RED], true);
    // the sailor's boat. It's right behind him
    let hull = |x: f32, y: f32, z: f32| [-1250.0 + x, WATER + y, 3200.0 + z];
    for side in [-1.0f32, 1.0] {
        let (a, b, c, d) = (hull(side * 60.0, -60.0, 230.0), hull(side * 60.0, -60.0, -230.0), hull(side * 130.0, 90.0, -260.0), hull(side * 130.0, 90.0, 260.0));
        for four in [[a, b, c, d], [d, c, b, a]] {
            piers.quad(four, 300.0, [RED.map(|v| v * 0.6), RED.map(|v| v * 0.6), RED, RED], false);
        }
    }
    piers.cube(hull(-125.0, 20.0, -250.0), hull(125.0, 40.0, 250.0), 256.0, PLANK, RED, false);
    piers.ring(hull(0.0, 40.0, 0.0), 10.0, hull(0.0, 480.0, 0.0), 8.0, 8, 200.0, [POST, POST], false);
    for four in [[hull(0.0, 120.0, -10.0), hull(0.0, 120.0, -210.0), hull(0.0, 470.0, -14.0), hull(0.0, 470.0, -10.0)], [hull(0.0, 470.0, -10.0), hull(0.0, 470.0, -14.0), hull(0.0, 120.0, -210.0), hull(0.0, 120.0, -10.0)]] {
        piers.quad(four, 300.0, [WHITE; 4], false);
    }
    // the sea, seen from above and from below, and its ground
    let mut water = Piece::default();
    water.lid([0.0, WATER, 0.0], 14000.0, 28, 900.0, SEA, false);
    let under: Vec<_> = water.seen.iter().map(|&[a, b, c]| [a, c, b].map(|corner| Corner { tint: mix(SEA, WHITE, 0.3), ..corner })).collect();
    water.seen.extend(under);
    water.lid([0.0, -1300.0, 0.0], 14000.0, 28, 900.0, [0.62, 0.62, 0.50], true);
    let mut thanks = Piece::default();
    for i in 0..5 {
        barrel(&mut thanks, pile(i), 125.0 * (i + 1) as f32);
    }
    let mut sky = Piece::default();
    let (deep, sea, light, high) = ([0.16, 0.40, 0.50], [0.46, 0.70, 0.74], [0.96, 0.86, 0.80], [0.52, 0.62, 0.78]);
    let spot = |tilt: f32, turn: f32| [turn.sin() * tilt.cos() * 24000.0, tilt.sin() * 24000.0, turn.cos() * tilt.cos() * 24000.0];
    for two in [(-FRAC_PI_2, deep), (-0.1, deep), (-0.01, sea), (0.12, light), (0.5, high), (FRAC_PI_2, high)].windows(2) {
        let ((a, low), (b, up)) = (two[0], two[1]);
        for i in 0..24 {
            let turn = |j: i32| TAU * j as f32 / 24.0;
            sky.quad([spot(a, turn(i + 1)), spot(a, turn(i)), spot(b, turn(i)), spot(b, turn(i + 1))], 9000.0, [low, low, up, up], false);
        }
    }
    vec![
        one("HarborPiers", piers, planks as fn(usize, usize) -> Rgb),
        one("HarborWater", water, waves),
        one(PARTS[0][0], open(RED), plain),
        one(PARTS[0][1], shut(RED), plain),
        one(PARTS[1][0], open(YELLOW), plain),
        one(PARTS[1][1], shut(YELLOW), plain),
        one(RAIN, rain(), plain),
        one("HarborThanks", thanks, planks),
        Own { name: "HarborSky", like: "SkyCloudSea", piece: sky, picture: plain },
    ]
}

pub(crate) fn level() -> Level {
    let mut things: Vec<Put> = ["HarborPiers", "HarborWater", RAIN, "HarborThanks", "HarborSky"].map(|name| put(name, [0.0; 3])).into();
    for (whose, at) in UMBRELLAS {
        things.push(put(PARTS[whose][0], at));
        things.push(put(PARTS[whose][1], at));
        things.push(put("Coin", [at[0], at[1] + 100.0, at[2]]));
    }
    things.push(Put { args: &[("CameraId", 0)], from: "DesertRuinStage", ..put("EntranceCameraObj", [0.0; 3]) });
    for (x, y, z) in [(350.0, 70.0, 900.0), (-350.0, 70.0, 450.0), (400.0, 430.0, -4400.0), (-300.0, 430.0, -4500.0)] {
        things.push(put("Kuribo", [x, y, z]));
    }
    things.push(Put { args: &[("Arg0", 0)], ..put("CoinCollect", [-860.0, 260.0, 700.0]) });
    things.push(Put { args: &[("Arg0", 1)], ..put("CoinCollect", [0.0, -420.0, -1750.0]) });
    things.push(Put { args: &[("Arg0", 2)], ..put("CoinCollect", [-1150.0, 680.0, -4600.0]) });
    things.push(Put { turned: 150.0, from: "BridgePukupukuStage", args: &[("SwitchAppear", -1)], ..put("Kinopio", KEEPER) });
    for (name, spot) in crate::moons::NAMES.iter().zip(crate::moons::SPOTS.iter().find(|level| level.stage == STAGE).map_or(&[][..], |level| level.spots)) {
        things.push(Put { args: &[("Arg1", crate::moons::TURN)], ..put(name, spot.map(f32::from)) });
    }
    things.push(Put { from: "DesertRuinStage", ..put("RestartObj", [220.0, 60.0, -1600.0]) });
    Level {
        start: [0.0, 20.0, 4000.0],
        faces: 180.0,
        goal: [0.0, 420.0, -5000.0],
        things,
        areas: vec![Put { scale: 28.0, ..put("WaterArea", [0.0, WATER - 28000.0, 0.0]) }, Put { scale: 60.0, ..put("DeathArea", [0.0, -61900.0, 0.0]) }],
    }
}

/// frames of rain, frames of sun, and how long both kinds are open in between
const WET: u32 = 240;
const DRY: u32 = 210;
const BOTH: u32 = 70;

/// it rains, and which umbrellas are open and which of them shiver because they're about to close
fn weather(beat: u32) -> (bool, [bool; 2], [bool; 2]) {
    let at = beat % (WET + DRY);
    let wet = at < WET;
    // what comes opens when the weather turns, what goes holds on a little
    let open = [wet || at < WET + BOTH, !wet || at < BOTH];
    (wet, open, [!wet && open[0], wet && open[1]])
}

#[derive(Default)]
pub struct Harbor {
    look: u32,
    beat: u32,
    rain: u32,
    wet: Option<bool>,
    /// open, shut, whose, where
    umbrellas: Vec<([u32; 2], usize, V)>,
    was: [Option<bool>; 2],
}

impl Harbor {
    pub(crate) fn loaded(&mut self) {
        *self = Default::default();
    }

    /// for tests: the weather turns, both kinds are open
    pub fn turns(&self) -> bool {
        let at = self.beat % (WET + DRY);
        self.was == [Some(true); 2] && (at < 25 || (WET..WET + 25).contains(&at))
    }

    fn find(&mut self, system: &mut System) {
        let all: Vec<(u32, String)> = crate::pipes::actors(system).into_iter().map(|one| (one, crate::spark::called(system, one))).collect();
        let near = |system: &mut System, name: &str, to: V| all.iter().filter(|one| one.1 == name).map(|one| one.0).find(|&one| crate::pipes::place(system, one).is_some_and(|at| (0..3).all(|k| (at[k] - to[k]).abs() < 20.0)));
        let found: Vec<_> = UMBRELLAS.iter().filter_map(|&(whose, at)| Some(([near(system, PARTS[whose][0], at)?, near(system, PARTS[whose][1], at)?], whose, at))).collect();
        if let (UMBRELLAS_LEN, Some(rain)) = (found.len(), near(system, RAIN, [0.0; 3])) {
            (self.umbrellas, self.rain) = (found, rain);
            log::info!("harbor: its umbrellas are there");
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
        if self.umbrellas.is_empty() {
            if self.look > 5 && self.look % 5 == 0 && self.look < 600 && system.moons.stage() == Some(STAGE) {
                self.find(system);
            }
            return;
        }
        // the weather waits while he shows a moon
        if system.odyssey.wins().is_some() {
            return;
        }
        let (wet, open, shiver) = weather(self.beat);
        self.beat += 1;
        for &(both, whose, at) in &self.umbrellas {
            if self.was[whose] != Some(open[whose]) {
                let [comes, goes] = if open[whose] { both } else { [both[1], both[0]] };
                crate::odyssey::put_away(system, goes);
                crate::odyssey::bring_back(system, comes);
                crate::odyssey::move_to(system, comes, at);
            } else if shiver[whose] {
                let side = (self.beat as f32 * 1.3).sin() * 5.0;
                crate::odyssey::move_to(system, both[0], [at[0] + side, at[1], at[2]]);
            }
        }
        self.was = open.map(Some);
        if self.wet != Some(wet) {
            log::debug!("harbor: {}", if wet { "it rains" } else { "the sun is out" });
            if wet {
                crate::odyssey::bring_back(system, self.rain);
            } else {
                crate::odyssey::put_away(system, self.rain);
            }
            self.wet = Some(wet);
        }
        if wet {
            let me: V = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(block + k)));
            let falls = (self.beat as f32 * 42.0) % FALLS;
            // no rain under the sea: it's hidden by the water anyway
            crate::odyssey::move_to(system, self.rain, [(me[0] / CELL).round() * CELL, me[1] - 300.0 - falls, (me[2] / CELL).round() * CELL]);
        }
    }
}
const UMBRELLAS_LEN: usize = UMBRELLAS.len();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_always_a_way_on() {
        // both kinds are open whenever the weather has just turned, and one always is
        for beat in 0..WET + DRY {
            let (_, open, _) = weather(beat);
            assert!(open[0] || open[1]);
        }
        assert!((0..WET + DRY).filter(|&beat| weather(beat).1 == [true; 2]).count() as u32 == 2 * BOTH);
        // gaps and heights along the way
        let pier = |i: usize| (PIERS[i].0, PIERS[i].2);
        let one = |i: usize| (UMBRELLAS[i].1, WIDE);
        let way = [pier(0), one(0), one(1), one(2), pier(1), one(3), one(4), one(5), pier(2), one(6), one(7), one(8), pier(3)];
        for two in way.windows(2) {
            let ((a, along), (b, other)) = (two[0], two[1]);
            assert!((0.0..260.0).contains(&(a[2] - along - (b[2] + other))) && b[1] - a[1] < 200.0, "{a:?} {b:?}");
        }
    }
}
