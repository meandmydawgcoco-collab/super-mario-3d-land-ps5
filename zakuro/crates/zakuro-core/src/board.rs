//! the Claude world's last level, The Drawing Board: blank paper and blue pencil lines, and the lines turn solid where Mario
//! walks. At the end a fight of our own: a big eraser comes down on him, rubs squares out of the floor and wears down with
//! every ground pound on it. All drawn here, from nothing.
use crate::knuckle::{near, switch, LANDS};
use crate::newworld::{mix, noise, put, Level, Own, Put, Rgb, LIKE};
use crate::solid::{Piece, V};
use crate::System;
use zakuro_cpu::Bus as _;
use std::f32::consts::{FRAC_PI_2, TAU};

pub const STAGE: &str = "ClaudeBoardStage";
/// where the draftsman stands
pub const KEEPER: V = [700.0, 0.0, 3700.0];

const WHITE: Rgb = [1.0, 0.99, 0.96];
const BLUE: Rgb = [0.24, 0.42, 0.86];
const PALE: Rgb = [0.72, 0.82, 0.97];
const GREY: Rgb = [0.80, 0.82, 0.88];
const RUBBER: Rgb = [0.96, 0.56, 0.62];
const SLEEVE: Rgb = [0.26, 0.44, 0.80];

/// the sheets of paper: middle of the top, and half of how wide and deep each is
const SHEETS: [(V, [f32; 2]); 4] = [([0.0, 0.0, 3400.0], [1200.0, 900.0]), ([0.0, 400.0, 100.0], [1300.0, 800.0]), ([-3500.0, 800.0, 0.0], [700.0, 700.0]), ([-1000.0, 1620.0, -3000.0], [550.0, 550.0])];
/// where he fights, squares of the floor, and how wide one is
const RING: V = [-3500.0, 1200.0, -3000.0];
const TILE: f32 = 440.0;
/// each drawn step has a switch from here on, and the last ones share one
const FIRST: i32 = 60;
const STEPS: usize = 15;
const LAST: i32 = 75;

const ERASERS: [&str; 3] = ["BoardEraserA", "BoardEraserB", "BoardEraserC"];
/// what one stands on while each is stuck: nobody sees it, but it's as big
const BODIES: [&str; 3] = ["BoardBodyA", "BoardBodyB", "BoardBodyC"];
/// and how high each is
const HEIGHTS: [f32; 3] = [220.0, 160.0, 105.0];
const TILES: &str = "BoardTile";

fn step(which: usize) -> V {
    let (row, k) = (which / 5, (which % 5) as f32);
    match row {
        0 => [0.0, 70.0 * (k + 1.0), 2340.0 - k * 300.0],
        1 => [-1460.0 - k * 300.0, 400.0 + 70.0 * (k + 1.0), 100.0],
        _ => [-3500.0, 800.0 + 70.0 * (k + 1.0), -860.0 - k * 300.0],
    }
}
/// the way on once he's beaten
fn bridge(which: usize) -> V {
    [-2680.0 + which as f32 * 300.0, 1280.0 + which as f32 * 90.0, -3000.0]
}
fn tile(which: usize) -> V {
    [RING[0] + (which % 3) as f32 * TILE - TILE, RING[1], RING[2] + (which / 3) as f32 * TILE - TILE]
}

fn grid(x: usize, y: usize) -> Rgb {
    if x % 32 == 0 || y % 32 == 0 { [0.70, 0.80, 0.97] } else { [0.96 + noise(x, y, 4) * 0.04; 3] }
}
fn pencil(x: usize, y: usize) -> Rgb {
    [0.86 + noise(x, y, 2) * 0.14; 3]
}
fn plain(_: usize, _: usize) -> Rgb {
    [1.0; 3]
}

/// a pencil line in the air from there to there, seen from both sides; nobody feels it
fn line(piece: &mut Piece, a: V, b: V, wide: f32) {
    let (x, y, z) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    let flat = x.hypot(z);
    let side = if flat < 1.0 { [wide, 0.0, 0.0] } else if y.abs() > flat { [x / flat * wide, 0.0, z / flat * wide] } else { [0.0, wide, 0.0] };
    let at = [a, b, crate::solid::add(b, side), crate::solid::add(a, side)];
    piece.quad(at, 200.0, [BLUE; 4], false);
    piece.quad([at[3], at[2], at[1], at[0]], 200.0, [BLUE; 4], false);
}
/// the edges of a box
fn outline(piece: &mut Piece, low: V, high: V, wide: f32) {
    for y in [low[1], high[1] - wide] {
        let corners = [[low[0], y, low[2]], [high[0], y, low[2]], [high[0], y, high[2]], [low[0], y, high[2]]];
        for i in 0..4 {
            line(piece, corners[i], corners[(i + 1) % 4], wide);
        }
    }
    for (x, z) in [(low[0], low[2]), (high[0] - wide, low[2]), (high[0] - wide, high[2]), (low[0], high[2])] {
        line(piece, [x, low[1], z], [x, high[1], z], wide);
    }
}
/// a sheet of paper on a thin board, its rim drawn in blue
fn sheet(piece: &mut Piece, at: V, half: [f32; 2]) {
    piece.cube([at[0] - half[0], at[1] - 70.0, at[2] - half[1]], [at[0] + half[0], at[1], at[2] + half[1]], 640.0, WHITE, GREY, true);
    let rim = |piece: &mut Piece, x: [f32; 2], z: [f32; 2]| piece.quad([[x[0], at[1] + 3.0, z[1]], [x[1], at[1] + 3.0, z[1]], [x[1], at[1] + 3.0, z[0]], [x[0], at[1] + 3.0, z[0]]], 200.0, [BLUE; 4], false);
    let (x, z) = ([at[0] - half[0], at[0] + half[0]], [at[2] - half[1], at[2] + half[1]]);
    rim(piece, x, [z[0], z[0] + 22.0]);
    rim(piece, x, [z[1] - 22.0, z[1]]);
    rim(piece, [x[0], x[0] + 22.0], z);
    rim(piece, [x[1] - 22.0, x[1]], z);
}

pub(crate) fn own() -> Vec<Own> {
    let one = |name, piece, picture| Own { name, like: LIKE, piece, picture };
    let mut paper = Piece::default();
    for (at, half) in SHEETS {
        sheet(&mut paper, at, half);
    }

    // sketches: houses, trees and a sun nobody finished
    let mut sketch = Piece::default();
    for (x, y, z, size) in [(-900.0, 0.0, 2750.0, 330.0), (900.0, 400.0, -500.0, 380.0), (-3900.0, 800.0, 400.0, 260.0)] {
        outline(&mut sketch, [x - size / 2.0, y, z - size / 2.0], [x + size / 2.0, y + size * 0.7, z + size / 2.0], 10.0);
        let top = [x, y + size * 1.15, z];
        for (a, b) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
            line(&mut sketch, [x + a * size, y + size * 0.7, z + b * size], top, 10.0);
        }
    }
    for (x, y, z, tall) in [(1000.0, 0.0, 2700.0, 420.0), (-1050.0, 0.0, 3950.0, 360.0), (-1000.0, 400.0, -350.0, 460.0), (-1000.0, 400.0, 700.0, 380.0), (-3050.0, 800.0, -500.0, 380.0), (-650.0, 1620.0, -3350.0, 340.0)] {
        line(&mut sketch, [x, y, z], [x, y + tall * 0.45, z], 12.0);
        for turn in [0.0f32, FRAC_PI_2] {
            let (s, c) = turn.sin_cos();
            let spot = |k: i32| {
                let (up, out) = (TAU * k as f32 / 10.0).sin_cos();
                [x + c * out * tall * 0.3, y + tall * 0.72 + up * tall * 0.3, z + s * out * tall * 0.3]
            };
            for k in 0..10 {
                line(&mut sketch, spot(k), spot(k + 1), 10.0);
            }
        }
    }

    let (low, high) = ([-130.0, -40.0, -130.0], [130.0, 0.0, 130.0]);
    let mut lines = Piece::default();
    outline(&mut lines, low, high, 9.0);
    let mut block = Piece::default();
    block.cube(low, high, 320.0, WHITE, PALE, true);
    outline(&mut block, [-131.0, -41.0, -131.0], [131.0, 1.0, 131.0], 9.0);
    let half = TILE / 2.0;
    let mut square = Piece::default();
    sheet(&mut square, [0.0; 3], [half - 3.0, half - 3.0]);
    let mut dots = Piece::default();
    outline(&mut dots, [-half + 6.0, -70.0, -half + 6.0], [half - 6.0, -4.0, half - 6.0], 7.0);

    // the eraser, new, worn and nearly gone: rubber below, its paper sleeve on top
    let eraser = |tall: f32| {
        let mut piece = Piece::default();
        piece.cube([-150.0, 0.0, -150.0], [150.0, 70.0, 150.0], 300.0, RUBBER, RUBBER, true);
        piece.cube([-156.0, 66.0, -156.0], [156.0, tall, 156.0], 300.0, mix(SLEEVE, WHITE, 0.3), SLEEVE, true);
        // cross eyes in front
        for x in [-62.0, 62.0] {
            let y = (tall * 0.5 + 40.0).min(tall - 26.0);
            piece.cube([x - 20.0, y - 22.0, 150.0], [x + 20.0, y + 22.0, 162.0], 300.0, WHITE, WHITE, true);
            piece.cube([x - 8.0, y - 14.0, 156.0], [x + 8.0, y + 8.0, 167.0], 300.0, [0.1, 0.12, 0.25], [0.1, 0.12, 0.25], true);
        }
        piece
    };

    // the draftsman's thank-you: a way up in warm yellow, the only color on the sheet
    let mut thanks = Piece::default();
    for k in 0..6 {
        let at = [1400.0 + k as f32 * 290.0, 110.0 + k as f32 * 115.0, 3200.0 - k as f32 * 130.0];
        thanks.cube([at[0] - 140.0, at[1] - 40.0, at[2] - 140.0], [at[0] + 140.0, at[1], at[2] + 140.0], 320.0, [1.0, 0.86, 0.42], [0.95, 0.68, 0.26], true);
    }

    // the sky from inside: more paper, and clouds in pencil
    let mut sky = Piece::default();
    let spot = |tilt: f32, turn: f32, far: f32| [turn.sin() * tilt.cos() * far, tilt.sin() * far, turn.cos() * tilt.cos() * far];
    let (low, over) = ([0.88, 0.92, 1.0], [1.0, 0.99, 0.96]);
    for two in [(-FRAC_PI_2, low), (-0.15, low), (0.25, over), (FRAC_PI_2, over)].windows(2) {
        let ((a, under), (b, above)) = (two[0], two[1]);
        for i in 0..24 {
            let turn = |j: i32| TAU * j as f32 / 24.0;
            sky.quad([spot(a, turn(i + 1), 24000.0), spot(a, turn(i), 24000.0), spot(b, turn(i), 24000.0), spot(b, turn(i + 1), 24000.0)], 9000.0, [under, under, above, above], false);
        }
    }
    for i in 0..11 {
        let (turn, tilt) = (i as f32 * TAU / 11.0, 0.10 + (i * 4 % 5) as f32 * 0.09);
        // a cloud: flat below, three bows above
        let rim = |k: i32| {
            let part = k as f32 / 18.0;
            (turn + (part - 0.5) * 0.36, tilt + (part * TAU * 1.5).sin().abs() * 0.045 + (part * TAU / 2.0).sin() * 0.03)
        };
        let mut stroke = |a: (f32, f32), b: (f32, f32)| {
            let w = 0.005;
            sky.quad([spot(b.1, b.0, 22500.0), spot(a.1, a.0, 22500.0), spot(a.1 + w, a.0, 22500.0), spot(b.1 + w, b.0, 22500.0)], 900.0, [mix(BLUE, WHITE, 0.45); 4], false);
        };
        for k in 0..18 {
            stroke(rim(k), rim(k + 1));
        }
        stroke((turn - 0.18, tilt), (turn + 0.18, tilt));
    }

    let mut all = vec![
        one("BoardPaper", paper, grid as fn(usize, usize) -> Rgb),
        one("BoardSketch", sketch, pencil),
        one("BoardLines", lines, pencil),
        one("BoardBlock", block, pencil),
        one(TILES, square, grid),
        one("BoardDots", dots, pencil),
        one("BoardThanks", thanks, pencil),
        Own { name: "BoardSky", like: "SkyCloudSea", piece: sky, picture: plain },
    ];
    for (name, tall) in ERASERS.into_iter().zip(HEIGHTS) {
        all.push(Own { name, like: crate::knuckle::LIKE, piece: eraser(tall), picture: plain });
    }
    for (name, tall) in BODIES.into_iter().zip(HEIGHTS) {
        let mut body = Piece::default();
        body.cube([-154.0, 2.0, -154.0], [154.0, tall, 154.0], 300.0, WHITE, WHITE, true);
        body.seen.clear();
        body.quad([[0.0, 30.0, 0.0], [1.0, 30.0, 0.0], [1.0, 30.0, 1.0], [0.0, 30.0, 1.0]], 100.0, [SLEEVE; 4], false);
        all.push(one(name, body, plain));
    }
    all
}

pub(crate) fn level() -> Level {
    let with = |name: &'static str, which: i32| -> &'static [(&'static str, i32)] { Box::leak(Box::new([(name, which)])) };
    let mut things: Vec<Put> = ["BoardPaper", "BoardSketch", "BoardThanks", "BoardSky"].map(|name| put(name, [0.0; 3])).into();
    for (at, which) in (0..STEPS).map(|i| (step(i), FIRST + i as i32)).chain((0..4).map(|i| (bridge(i), LAST))) {
        things.push(Put { args: with("SwitchKill", which), ..put("BoardLines", at) });
        things.push(Put { args: with("SwitchAppear", which), ..put("BoardBlock", at) });
    }
    for i in 0..9 {
        things.push(put(TILES, tile(i)));
        things.push(put("BoardDots", tile(i)));
    }
    for name in ERASERS {
        things.push(put(name, [RING[0], RING[1] + 20.0, RING[2]]));
    }
    for name in BODIES {
        things.push(put(name, [RING[0], RING[1] - 3000.0, RING[2]]));
    }
    things.push(Put { args: &[("CameraId", 0)], from: "DesertRuinStage", ..put("EntranceCameraObj", [0.0; 3]) });
    for i in (1..STEPS).step_by(2) {
        let [x, y, z] = step(i);
        things.push(put("Coin", [x, y + 130.0, z]));
    }
    for (x, y, z) in [(-500.0, 0.0, 3000.0), (500.0, 0.0, 2900.0), (500.0, 400.0, 300.0), (-600.0, 400.0, -300.0), (300.0, 400.0, -400.0), (-3700.0, 800.0, -300.0)] {
        things.push(put("Kuribo", [x, y + 10.0, z]));
    }
    things.push(Put { args: &[("Arg0", 0)], ..put("CoinCollect", [0.0, 140.0, 4150.0]) });
    things.push(Put { args: &[("Arg0", 1)], ..put("CoinCollect", [0.0, 540.0, -550.0]) });
    things.push(Put { args: &[("Arg0", 2)], ..put("CoinCollect", [-3000.0, 940.0, 500.0]) });
    // somebody sketched a few Paragoombas, too
    for (x, y, z) in [(700.0, 280.0, 1700.0), (-2100.0, 860.0, 600.0), (-3000.0, 1180.0, -1500.0)] {
        things.push(put("PataKuribo", [x, y, z]));
    }
    things.push(Put { turned: 200.0, from: "BridgePukupukuStage", args: &[("SwitchAppear", -1)], ..put("Kinopio", KEEPER) });
    for (name, spot) in crate::moons::NAMES.iter().zip(crate::moons::SPOTS.iter().find(|level| level.stage == STAGE).map_or(&[][..], |level| level.spots)) {
        things.push(Put { args: &[("Arg1", crate::moons::TURN)], ..put(name, spot.map(f32::from)) });
    }
    things.push(Put { from: "DesertRuinStage", ..put("RestartObj", [-3500.0, 800.0, 200.0]) });
    Level {
        start: [0.0, 20.0, 3950.0],
        faces: 180.0,
        goal: [-900.0, 1620.0, -3000.0],
        things,
        areas: vec![Put { scale: 40.0, ..put("DeathArea", [0.0, -41000.0, 0.0]) }],
    }
}

/// frames the eraser follows him before it comes down, and is stuck; and until a square is drawn again
const FOLLOWS: u32 = 96;
const STICKS: u32 = 230;
const REDRAWN: u32 = 420;
/// what a Thwomp does: about to fall
const SIGN: u32 = 0x003F_1F8C;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Does {
    #[default]
    Sleeps,
    Follows,
    Falls,
    Sticks,
    Rises,
    Beaten,
}

/// the level's own rules
#[derive(Default)]
pub struct Board {
    look: u32,
    /// the squares of the floor, and how long each stays rubbed out
    tiles: Vec<(u32, u32)>,
    erasers: [u32; 3],
    bodies: [u32; 3],
    /// which steps are solid already
    drawn: u32,
    does: Does,
    age: u32,
    hits: usize,
    at: V,
    off: Vec<(u32, u32)>,
    /// frames he isn't on its floor
    away: u32,
}

impl Board {
    fn goes(&mut self, does: Does) {
        log::debug!("board: {does:?} after {} frames, {} hits", self.age, self.hits);
        (self.does, self.age) = (does, 0);
    }

    /// is the eraser after him?
    pub fn fights(&self) -> bool {
        !self.tiles.is_empty() && !matches!(self.does, Does::Sleeps | Does::Beaten)
    }

    /// does he wait for Mario, for the first time or again?
    pub(crate) fn waits(&self) -> bool {
        !self.tiles.is_empty() && matches!(self.does, Does::Sleeps)
    }

    /// for tests on a console: puts Mario beside the eraser ten seconds after the level's things are found, and plays the fight for him
    pub fn plays_itself(system: &mut System, input: &mut crate::InputState) {
        let board = std::mem::take(&mut system.board);
        if !board.tiles.is_empty() {
            if matches!(board.does, Does::Sleeps) && (600..604).contains(&(board.look % 900)) {
                if let Some((block, _, _)) = crate::odyssey::player(system) {
                    for (k, value) in [RING[0], RING[1] + 300.0, RING[2]].into_iter().enumerate() {
                        system.memory.write32(block + 4 * k as u32, value.to_bits());
                    }
                }
            }
            if board.look % 60 == 0 && board.fights() {
                crate::odyssey::spared(system);
            }
            if let Some(([x, z], jump, crouch)) = board.player(system).and_then(|wants| crate::spark::steers(system, wants)) {
                input.buttons.set(crate::services::hid::PadState::A, jump);
                input.buttons.set(crate::services::hid::PadState::L, crouch);
                (input.circle_x, input.circle_y) = (x, -z);
            }
        }
        system.board = board;
    }

    /// for tests: where somebody who knows how pushes the stick, and whether he jumps or crouches
    pub fn player(&self, system: &mut System) -> Option<([f32; 2], bool, bool)> {
        if self.tiles.is_empty() || matches!(self.does, Does::Sleeps | Does::Beaten) {
            return None;
        }
        let (block, _, _) = crate::odyssey::player(system)?;
        let mario = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(block + k)));
        let to = |at: V| {
            let (x, z) = (at[0] - mario[0], at[2] - mario[2]);
            let far = x.hypot(z).max(1.0);
            [x / far * (far / 80.0).min(1.0), z / far * (far / 80.0).min(1.0)]
        };
        // or somebody who just stands there
        if std::env::var("ZAKURO_LAZY").is_ok() {
            return Some(([0.0; 2], false, false));
        }
        Some(match self.does {
            Does::Sticks if self.age > 12 => {
                let (far, up) = (near(mario, self.at), mario[1] - RING[1]);
                let over = far < 120.0 && up > HEIGHTS[self.hits.min(2)] + 40.0;
                (to(self.at), !over && far < 420.0 && self.age % 50 < 26, over)
            }
            // to the solid square farthest from the eraser, but near enough
            _ => {
                let best = (0..9).filter(|&i| self.tiles[i].1 == 0).map(tile).filter(|at| near(*at, self.at) > 380.0).min_by(|a, b| near(*a, mario).total_cmp(&near(*b, mario)))?;
                (if self.does == Does::Follows && self.age < FOLLOWS - 26 { [0.0; 2] } else { to(best) }, false, false)
            }
        })
    }

    pub(crate) fn frame(&mut self, system: &mut System) {
        let Some((block, _, _)) = crate::odyssey::player(system) else {
            if !self.tiles.is_empty() {
                *self = Board::default();
            }
            return;
        };
        self.look += 1;
        let Some(&(first, _)) = self.tiles.first() else {
            if self.look % 30 == 1 {
                self.find(system);
            }
            return;
        };
        if system.memory.mapping_at(first).is_none() || system.memory.mapping_at(self.erasers[0]).is_none() {
            *self = Board::default();
            return;
        }
        let mario = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(block + k)));
        // a line he comes near is drawn out
        for i in 0..STEPS {
            let at = step(i);
            if self.drawn >> i & 1 == 0 && near(mario, at) < 470.0 && (mario[1] - at[1]).abs() < 500.0 {
                self.drawn |= 1 << i;
                switch(system, FIRST + i as i32);
            }
        }
        self.fight(system, mario);
    }

    fn find(&mut self, system: &mut System) {
        let (mut tiles, mut erasers, mut bodies) = (vec![0; 9], [0; 3], [0; 3]);
        for actor in crate::pipes::actors(system) {
            let name = system.memory.read32(actor + 0x10);
            if system.memory.mapping_at(name).is_none() {
                continue;
            }
            let name = system.memory.read_cstring(name, 24);
            if let Some(which) = ERASERS.iter().position(|own| *own == name) {
                erasers[which] = actor;
            } else if let Some(which) = BODIES.iter().position(|own| *own == name) {
                bodies[which] = actor;
            } else if name == TILES {
                let at = crate::pipes::place(system, actor).unwrap_or_default();
                if let Some(which) = (0..9).find(|&i| near(tile(i), at) < 50.0) {
                    tiles[which] = actor;
                }
            }
        }
        if tiles.contains(&0) || erasers.contains(&0) || bodies.contains(&0) {
            return;
        }
        log::info!("board: the eraser waits");
        *self = Board { look: self.look, tiles: tiles.into_iter().map(|one| (one, 0)).collect(), erasers, bodies, ..Board::default() };
        let page = system.odyssey.at_page();
        for one in erasers {
            if page != 0 {
                crate::capture::still(system, page, one, &mut self.off);
            }
            crate::odyssey::put_away(system, one);
        }
        for one in bodies {
            crate::odyssey::put_away(system, one);
        }
    }

    fn fight(&mut self, system: &mut System, mario: V) {
        let page = system.odyssey.at_page();
        self.age += 1;
        // what was rubbed out is drawn again after a while
        for i in 0..self.tiles.len() {
            let (actor, left) = self.tiles[i];
            if left > 0 {
                self.tiles[i].1 = if self.does == Does::Beaten { 0 } else { left - 1 };
                if self.tiles[i].1 == 0 {
                    crate::odyssey::bring_back(system, actor);
                }
            }
        }
        let inside = (mario[0] - RING[0]).abs() < TILE * 1.5 && (mario[2] - RING[2]).abs() < TILE * 1.5 && (-40.0..900.0).contains(&(mario[1] - RING[1]));
        let now = self.erasers[self.hits.min(2)];
        // he fell or went away: it waits for him, as worn as it is
        self.away = if inside || !self.fights() { 0 } else { self.away + 1 };
        if self.away > 100 && near(mario, RING) > 1100.0 && self.does != Does::Falls {
            crate::odyssey::put_away(system, now);
            self.body(system, false);
            self.away = 0;
            for one in &mut self.tiles {
                one.1 = one.1.min(1);
            }
            return self.goes(Does::Sleeps);
        }
        match self.does {
            Does::Sleeps if inside => {
                if page == 0 {
                    // without the new moves there's no fight, the way is open
                    switch(system, LAST);
                    return self.goes(Does::Beaten);
                }
                self.at = [RING[0], RING[1] + 900.0, RING[2] - 200.0];
                self.show(system, page, now);
                self.goes(Does::Follows);
            }
            Does::Follows => {
                // it stays over the floor; nobody there: it waits
                let hold = |k: usize| mario[k].clamp(RING[k] - TILE, RING[k] + TILE);
                let to = [hold(0), RING[1] + 560.0, hold(2)];
                self.at = [0, 1, 2].map(|k| self.at[k] + (to[k] - self.at[k]) * (0.09 + 0.02 * self.hits as f32));
                if !inside {
                    self.age = self.age.min(30);
                }
                if self.age > FOLLOWS - 16 * self.hits as u32 {
                    crate::odyssey::move_to(system, now, self.at);
                    crate::odyssey::let_feel(system, &mut self.off);
                    for (k, v) in [self.at[0], RING[1], self.at[2]].into_iter().enumerate() {
                        system.memory.write32(now + LANDS + 4 * k as u32, v.to_bits());
                    }
                    crate::capture::does(system, now, SIGN);
                    self.goes(Does::Falls);
                }
            }
            Does::Falls => {
                self.at = crate::pipes::place(system, now).unwrap_or(self.at);
                if self.at[1] < RING[1] + 6.0 || self.age > 300 {
                    crate::capture::still(system, page, now, &mut self.off);
                    crate::odyssey::emit(system, page, now, "Land");
                    self.at[1] = RING[1];
                    self.body(system, true);
                    self.goes(Does::Sticks);
                }
            }
            Does::Sticks => {
                let on = near(mario, self.at) < 230.0 && mario[1] > RING[1] + HEIGHTS[self.hits.min(2)] - 40.0;
                if on && system.odyssey.pounds() {
                    crate::odyssey::emit(system, page, now, "Explosion");
                    crate::odyssey::put_away(system, now);
                    self.body(system, false);
                    self.hits += 1;
                    if self.hits == ERASERS.len() {
                        switch(system, LAST);
                        log::info!("board: the eraser is worn down");
                        self.goes(Does::Beaten);
                    } else {
                        self.at[1] += 60.0;
                        self.show(system, page, self.erasers[self.hits]);
                        self.goes(Does::Rises);
                    }
                    return;
                }
                if self.age > STICKS - 50 {
                    self.at[0] += (self.age as f32 * 2.1).sin() * 6.0;
                }
                if self.age > STICKS {
                    self.body(system, false);
                    // off it goes, and takes the square it lay on with it
                    if let Some(which) = (0..9).min_by(|&a, &b| near(tile(a), self.at).total_cmp(&near(tile(b), self.at))) {
                        if self.tiles[which].1 == 0 {
                            crate::odyssey::put_away(system, self.tiles[which].0);
                        }
                        self.tiles[which].1 = REDRAWN;
                    }
                    self.goes(Does::Rises);
                }
            }
            Does::Rises => {
                self.at[1] += (RING[1] + 620.0 - self.at[1]) * 0.07;
                if self.age > 50 {
                    self.goes(Does::Follows);
                }
            }
            _ => {}
        }
        if matches!(self.does, Does::Follows | Does::Sticks | Does::Rises) {
            crate::odyssey::move_to(system, self.erasers[self.hits.min(2)], self.at);
        }
    }

    fn body(&mut self, system: &mut System, there: bool) {
        let one = self.bodies[self.hits.min(2)];
        if there {
            crate::odyssey::move_to(system, one, self.at);
            crate::odyssey::bring_back(system, one);
            crate::odyssey::move_to(system, one, self.at);
        } else {
            crate::odyssey::put_away(system, one);
        }
    }

    fn show(&mut self, system: &mut System, page: u32, one: u32) {
        crate::odyssey::bring_back(system, one);
        self.off.clear();
        crate::capture::still(system, page, one, &mut self.off);
        crate::odyssey::move_to(system, one, self.at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_can_be_climbed() {
        let steps: Vec<V> = (0..STEPS).map(step).collect();
        for two in steps.chunks(5).chain([&(0..4).map(bridge).collect::<Vec<_>>()[..]]).flat_map(|row| row.windows(2)) {
            assert!(two[1][1] - two[0][1] < 150.0 && near(two[0], two[1]) - 260.0 < 100.0);
        }
        // one is solid before he has to jump to it
        assert!(steps.windows(2).all(|two| near(two[0], two[1]) < 470.0 || two[1][1] - two[0][1] > 70.0));
        assert!(HEIGHTS.iter().all(|tall| *tall < 240.0));
    }
}
