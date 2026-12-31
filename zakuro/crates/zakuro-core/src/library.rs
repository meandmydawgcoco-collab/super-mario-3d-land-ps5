//! The Lost and Found's second level, the Library of Loose Pages, in Super Mario 3D Land (European build): stacks of books as big
//! as houses. Throw Cappy at a tall shelf's gold bookmark and it tips over into a bridge, some only for a while. Loose pages carry
//! Mario for a moment, then they slip away and come back later. All drawn here, from nothing.
use crate::newworld::{mix, noise, put, Level, Own, Put, Rgb, LIKE};
use crate::solid::{Piece, V};
use crate::System;
use std::f32::consts::{FRAC_PI_2, TAU};
use zakuro_cpu::Bus;

pub const STAGE: &str = "ClaudeLibraryStage";
/// where the librarian stands
pub const KEEPER: V = [-520.0, 0.0, 3000.0];

const PAPER: Rgb = [0.98, 0.94, 0.82];
const WOOD: Rgb = [0.52, 0.32, 0.22];
const GOLD: Rgb = [1.0, 0.80, 0.30];
const NAVY: Rgb = [0.20, 0.26, 0.46];
const COVERS: [Rgb; 5] = [[0.62, 0.22, 0.24], [0.18, 0.42, 0.42], [0.76, 0.52, 0.22], [0.36, 0.28, 0.54], [0.26, 0.46, 0.28]];
const NAMES: [&str; 3] = ["LibraryPage", "LibraryStands", "LibraryLies"];

/// the stacks: the middle of their top, half as wide and as long
const STACKS: [(V, f32, f32); 6] = [
    ([0.0, 0.0, 3400.0], 900.0, 800.0),
    ([0.0, 200.0, 900.0], 700.0, 500.0),
    ([0.0, 260.0, -1000.0], 560.0, 500.0),
    ([0.0, 560.0, -3600.0], 700.0, 600.0),
    ([0.0, 900.0, -6400.0], 900.0, 800.0),
    ([2150.0, 760.0, -3600.0], 480.0, 480.0),
];
/// the shelves: where their foot is, at the near end, and the frames one lies there. 0: for good
const SHELVES: [(V, u32); 3] = [([0.0, 200.0, 395.0], 0), ([0.0, 260.0, -1505.0], 420), ([0.0, 600.0, -4205.0], 420)];
const LONG: f32 = 860.0;
const THICK: f32 = 130.0;
/// the pages: the middle of each
const PAGES: [V; 10] = [
    [0.0, 50.0, 2320.0], [0.0, 100.0, 1960.0], [0.0, 150.0, 1600.0],
    [0.0, 410.0, -2680.0],
    [0.0, 750.0, -5330.0],
    [930.0, 625.0, -3600.0], [1400.0, 690.0, -3600.0],
    // off the way, for whoever looks around
    [-900.0, 330.0, 900.0], [450.0, 440.0, -2680.0], [-450.0, 780.0, -5330.0],
];
const HALF: f32 = 150.0;

fn paper(x: usize, y: usize) -> Rgb {
    [if y % 32 < 2 && x % 128 > 12 { 0.86 } else { 0.95 + noise(x, y, 4) * 0.05 }; 3]
}
fn plain(_: usize, _: usize) -> Rgb {
    [1.0; 3]
}

/// a book lying there: its cover around the paper
fn book(piece: &mut Piece, [x, y, z]: V, wide: f32, long: f32, tall: f32, cover: Rgb, solid: bool) {
    let felt = piece.felt.len();
    piece.cube([x - wide, y - 30.0, z - long], [x + wide, y, z + long], 420.0, cover, cover, true);
    piece.cube([x - wide * 0.96, y - tall + 30.0, z - long * 0.96], [x + wide * 0.96, y - 30.0, z + long * 0.96], 420.0, PAPER, PAPER, true);
    // the cover below sticks out: he could stand on it and never get back
    let felt = if solid { piece.felt.len() } else { felt };
    piece.cube([x - wide, y - tall, z - long], [x + wide, y - tall + 30.0, z + long], 420.0, cover, cover, false);
    piece.felt.truncate(felt);
}

/// a shelf w/ its foot at the origin, standing up or lying away to the north
fn shelf(lies: bool) -> Piece {
    let mut piece = Piece::default();
    // from a place along it, across it and through it
    let turn = |a: V, b: V| -> (V, V) {
        let one = |[x, up, deep]: V| if lies { [x, -deep, -up] } else { [x, up, -deep] };
        let (a, b) = (one(a), one(b));
        (std::array::from_fn(|k| a[k].min(b[k])), std::array::from_fn(|k| a[k].max(b[k])))
    };
    let (low, high) = turn([-170.0, 0.0, 0.0], [170.0, LONG, THICK]);
    piece.cube(low, high, 300.0, mix(WOOD, PAPER, 0.25), WOOD, true);
    if !lies {
        // rows of books on its front
        for row in 0..4 {
            for i in 0..7 {
                let (x, y) = (-150.0 + 43.0 * i as f32, 40.0 + 205.0 * row as f32);
                let tall = 120.0 + ((i * 7 + row * 5) % 4) as f32 * 14.0;
                piece.quad([[x, y, 3.0], [x + 38.0, y, 3.0], [x + 38.0, y + tall, 3.0], [x, y + tall, 3.0]], 300.0, [COVERS[(i * 3 + row) % 5]; 4], false);
            }
        }
        // the bookmark, right at the height Cappy flies
        piece.cube([-34.0, 40.0, 4.0], [34.0, 200.0, 30.0], 300.0, GOLD, GOLD, true);
    } else {
        piece.quad([[-34.0, 3.0, 0.0], [34.0, 3.0, 0.0], [34.0, 3.0, -160.0], [-34.0, 3.0, -160.0]], 300.0, [GOLD; 4], false);
    }
    piece
}

/// the librarian's thank-you: a stair of returned books
fn pile(i: usize) -> V {
    [600.0 - 40.0 * (i % 2) as f32, 125.0 * (i + 1) as f32, 3950.0 - 210.0 * i as f32]
}

pub(crate) fn own() -> Vec<Own> {
    let one = |name, piece, picture| Own { name, like: LIKE, piece, picture };
    let mut stacks = Piece::default();
    for (i, ([x, y, z], wide, long)) in STACKS.into_iter().enumerate() {
        // book upon book, none quite straight on the other, down into the dark
        let mut top = y;
        for k in 0..6 {
            let tall = 260.0 + ((i * 3 + k * 5) % 4) as f32 * 60.0;
            let off = if k == 0 { 0.0 } else { ((i + k * 2) % 3) as f32 * 30.0 - 30.0 };
            // only the one on top: nobody should get stuck on a rim further down
            book(&mut stacks, [x + off, top, z - off], wide - 14.0 * (k > 0) as u32 as f32, long, tall, COVERS[(i * 2 + k) % 5], k == 0);
            top -= tall;
        }
    }
    // lamps w/ green shades, and an inkwell to climb
    for (x, y, z) in [(-650.0, 0.0, 3900.0), (430.0, 560.0, -4000.0), (-650.0, 900.0, -6900.0), (650.0, 900.0, -5800.0)] {
        stacks.ring([x, y, z], 60.0, [x, y + 260.0, z], 14.0, 10, 200.0, [GOLD.map(|v| v * 0.7), GOLD], true);
        stacks.ring([x, y + 220.0, z], 120.0, [x, y + 320.0, z], 50.0, 12, 200.0, [[0.40, 0.80, 0.50], [0.16, 0.44, 0.28]], true);
        stacks.lid([x, y + 320.0, z], 50.0, 12, 200.0, GOLD, true);
    }
    let mut page = Piece::default();
    page.cube([-HALF, -14.0, -HALF], [HALF, 0.0, HALF], 300.0, PAPER, PAPER, true);
    let mut thanks = Piece::default();
    for i in 0..5 {
        book(&mut thanks, pile(i), 170.0, 120.0, 100.0, COVERS[i], true);
    }
    let mut sky = Piece::default();
    let (deep, dusk, lamp, high) = ([0.10, 0.10, 0.20], [0.34, 0.26, 0.40], [0.86, 0.62, 0.42], NAVY);
    let spot = |tilt: f32, turn: f32| [turn.sin() * tilt.cos() * 24000.0, tilt.sin() * 24000.0, turn.cos() * tilt.cos() * 24000.0];
    for two in [(-FRAC_PI_2, deep), (-0.4, deep), (-0.08, dusk), (0.10, lamp), (0.45, dusk), (FRAC_PI_2, high)].windows(2) {
        let ((a, low), (b, up)) = (two[0], two[1]);
        for i in 0..24 {
            let turn = |j: i32| TAU * j as f32 / 24.0;
            sky.quad([spot(a, turn(i + 1)), spot(a, turn(i)), spot(b, turn(i)), spot(b, turn(i + 1))], 9000.0, [low, low, up, up], false);
        }
    }
    vec![
        one("LibraryStacks", stacks, paper as fn(usize, usize) -> Rgb),
        one(NAMES[0], page, paper),
        one(NAMES[1], shelf(false), plain),
        one(NAMES[2], shelf(true), plain),
        one("LibraryThanks", thanks, paper),
        Own { name: "LibrarySky", like: "SkyCloudSea", piece: sky, picture: plain },
    ]
}

pub(crate) fn level() -> Level {
    let mut things: Vec<Put> = ["LibraryStacks", "LibraryThanks", "LibrarySky"].map(|name| put(name, [0.0; 3])).into();
    things.extend(PAGES.map(|at| put(NAMES[0], at)));
    for (at, _) in SHELVES {
        things.push(put(NAMES[1], at));
        things.push(put(NAMES[2], at));
    }
    things.push(Put { args: &[("CameraId", 0)], from: "DesertRuinStage", ..put("EntranceCameraObj", [0.0; 3]) });
    for [x, y, z] in PAGES {
        things.push(put("Coin", [x, y + 90.0, z]));
    }
    for (x, y, z) in [(400.0, 210.0, 1100.0), (300.0, 270.0, -1100.0), (-400.0, 570.0, -3300.0), (300.0, 910.0, -6000.0), (2200.0, 770.0, -3500.0)] {
        things.push(put("Kuribo", [x, y, z]));
    }
    for (x, y, z) in [(-300.0, 700.0, -3900.0), (-300.0, 1040.0, -6500.0)] {
        things.push(put("Teresa", [x, y, z]));
    }
    things.push(Put { args: &[("Arg0", 0)], ..put("CoinCollect", [-900.0, 480.0, 900.0]) });
    things.push(Put { args: &[("Arg0", 1)], ..put("CoinCollect", [2400.0, 900.0, -3850.0]) });
    things.push(Put { args: &[("Arg0", 2)], ..put("CoinCollect", [650.0, 1350.0, -5800.0]) });
    things.push(Put { turned: 150.0, from: "BridgePukupukuStage", args: &[("SwitchAppear", -1)], ..put("Kinopio", KEEPER) });
    for (name, spot) in crate::moons::NAMES.iter().zip(crate::moons::SPOTS.iter().find(|level| level.stage == STAGE).map_or(&[][..], |level| level.spots)) {
        things.push(Put { args: &[("Arg1", crate::moons::TURN)], ..put(name, spot.map(f32::from)) });
    }
    things.push(Put { from: "DesertRuinStage", ..put("RestartObj", [400.0, 560.0, -3250.0]) });
    Level {
        start: [0.0, 20.0, 4000.0],
        faces: 180.0,
        goal: [0.0, 900.0, -6750.0],
        things,
        areas: vec![Put { scale: 40.0, ..put("DeathArea", [0.0, -41800.0, 0.0]) }],
    }
}

/// frames a page holds, and how long it's gone
const HOLDS: u32 = 80;
/// frames it flutters before that
const FLUTTERS: u32 = 40;
const GONE: u32 = 150;

#[derive(Default)]
pub struct Library {
    look: u32,
    pages: Vec<(u32, V, u32)>,
    /// standing, lying, and frames it still lies: 0 it stands
    shelves: Vec<(u32, u32, u32)>,
}

impl Library {
    pub(crate) fn loaded(&mut self) {
        *self = Default::default();
    }

    fn find(&mut self, system: &mut System) {
        let all: Vec<(u32, String)> = crate::pipes::actors(system).into_iter().map(|one| (one, crate::spark::called(system, one))).collect();
        let near = |system: &mut System, name: &str, to: V| all.iter().filter(|one| one.1 == name).map(|one| one.0).find(|&one| crate::pipes::place(system, one).is_some_and(|at| (0..3).all(|k| (at[k] - to[k]).abs() < 20.0)));
        let pages: Vec<_> = PAGES.iter().filter_map(|&at| near(system, NAMES[0], at).map(|one| (one, at, 0))).collect();
        let shelves: Vec<_> = SHELVES.iter().filter_map(|&(at, _)| Some((near(system, NAMES[1], at)?, near(system, NAMES[2], at)?, 0))).collect();
        if pages.len() == PAGES.len() && shelves.len() == SHELVES.len() {
            shelves.iter().for_each(|shelf| crate::odyssey::put_away(system, shelf.1));
            (self.pages, self.shelves) = (pages, shelves);
            log::info!("library: its pages and shelves are there");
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
        if self.pages.is_empty() {
            if self.look > 5 && self.look % 5 == 0 && self.look < 600 && system.moons.stage() == Some(STAGE) {
                self.find(system);
            }
            return;
        }
        let me: V = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(block + k)));
        for i in 0..self.pages.len() {
            let (one, at, age) = self.pages[i];
            let on = (me[0] - at[0]).abs() < HALF + 20.0 && (me[2] - at[2]).abs() < HALF + 20.0 && (-10.0..12.0).contains(&(me[1] - at[1]));
            // once he stood on it, it goes, whether he's still there or not
            let next = if age > 0 || on { age + 1 } else { 0 };
            if (HOLDS - FLUTTERS..HOLDS).contains(&next) {
                let up = (next as f32 * 0.9).sin() * 5.0 - 5.0;
                crate::odyssey::move_to(system, one, [at[0], at[1] + up, at[2]]);
            }
            if next == HOLDS {
                crate::odyssey::move_to(system, one, at);
                crate::odyssey::put_away(system, one);
            } else if next == HOLDS + GONE {
                crate::odyssey::bring_back(system, one);
            }
            self.pages[i].2 = if next >= HOLDS + GONE { 0 } else { next };
        }
        let cappy = system.odyssey.cappy_at(system);
        for i in 0..self.shelves.len() {
            let ((stands, lies, left), (at, long)) = (self.shelves[i], SHELVES[i]);
            if left == 0 {
                if cappy.is_some_and(|cap| (cap[0] - at[0]).abs() < 190.0 && (-160.0..110.0).contains(&(cap[2] - at[2])) && (-30.0..420.0).contains(&(cap[1] - at[1]))) {
                    crate::odyssey::put_away(system, stands);
                    crate::odyssey::bring_back(system, lies);
                    self.shelves[i].2 = long.max(1);
                    log::debug!("library: shelf {i} is a bridge");
                }
            } else if long > 0 {
                self.shelves[i].2 = left - 1;
                if left == 1 {
                    crate::odyssey::put_away(system, lies);
                    crate::odyssey::bring_back(system, stands);
                    log::debug!("library: shelf {i} stands again");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_north_can_be_walked() {
        let stack = |i: usize| (STACKS[i].0, STACKS[i].2);
        let page = |i: usize| (PAGES[i], HALF);
        let bridge = |i: usize| ([0.0, SHELVES[i].0[1], SHELVES[i].0[2] - LONG / 2.0], LONG / 2.0);
        let way = [stack(0), page(0), page(1), page(2), stack(1), bridge(0), stack(2), bridge(1), page(3), stack(3), bridge(2), page(4), stack(4)];
        for two in way.windows(2) {
            let ((a, along), (b, other)) = (two[0], two[1]);
            // and no page over another one, where he'd bump his head
            assert!((0.0..260.0).contains(&(a[2] - along - (b[2] + other))) && b[1] - a[1] < 200.0, "{a:?} {b:?}");
        }
    }
}
