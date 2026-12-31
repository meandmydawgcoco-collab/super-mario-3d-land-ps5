//! Old-school walls like Super Mario Odyssey's for Super Mario 3D Land (European build): Mario walks into a pipe on a wall and is
//! on it, flat and in dots, in a small level of its own. The game in it is ours (`art.rs`) w/ Odyssey's speeds, and painted into
//! the wall's picture in the game's memory every step; Mario, the blocks, the sounds and the tune come from the player's Odyssey files.
use std::path::Path;
use std::sync::Arc;

use zakuro_cpu::Bus;

use crate::leftovers::Thing;
use crate::odyssey::pointer;
use crate::smo::ROUGH as SIDE;
use crate::solid::{add, times, Corner, Piece, V};
use crate::spark::Step;
use crate::System;

mod art;
mod table;
use art::{Did, Game, ARTS, BLOCK, COLUMNS, DOTS, HIGH, ROWS, WIDE};
pub(crate) use table::WALLS;

/// a wall: its level, its name, where its left edge meets the ground, which way it looks in degrees, and what's played on it
pub(crate) struct Wall {
    pub stage: &'static str,
    pub scenario: u8,
    name: &'static str,
    at: V,
    looks: f32,
    art: usize,
}

const PIPE: &str = "DotPipe";
const RUNNER: &str = "DotRunner";
/// what he walks on is that high up on it, so the ground there is the level's
const GROUND: f32 = BLOCK;
const THICK: f32 = 60.0;
/// how far in front of the pipe he is for the game all the while: along the wall there may be places that kill him
const FRONT: f32 = 150.0;
/// how he leaves: that far out, and at that speed out and up
const OUT: [f32; 3] = [330.0, 14.0, 24.0];
/// so near the wall he's at the pipe's mouth, which is 150 out
const DOOR: f32 = 245.0;
/// the parts of the picture that stay: the frame's colour, and what it's found by
const FRAME: usize = 250;
const MARK: usize = 255;

pub(crate) fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    WALLS.iter().map(|wall| (wall.name, "DesertRuinGround")).chain([PIPE, RUNNER].map(|name| (name, crate::knuckle::LIKE)))
}

/// the 3DS's 565
pub(crate) fn packed([r, g, b]: [u8; 3]) -> u16 {
    (r as u16 >> 3) << 11 | (g as u16 >> 2) << 5 | b as u16 >> 3
}

fn unpacked(dot: u16) -> [f32; 3] {
    [(dot >> 11) as f32 / 31.0, (dot >> 5 & 63) as f32 / 63.0, (dot & 31) as f32 / 31.0]
}

/// one of Odyssey's flat things in dots
#[derive(Clone, Default)]
pub(crate) struct Sprite {
    pub wide: i32,
    pub high: i32,
    /// its left and lower edge from the middle of its feet
    pub from: [i32; 2],
    pub dots: Vec<Option<u16>>,
}

impl Sprite {
    fn lay(&self, out: &mut [u16], x: f32, y: f32, mirrored: bool, over: bool) {
        let scale = DOTS as f32 / BLOCK;
        let left = (x * scale).round() as i32 + if mirrored { -(self.from[0] + self.wide) } else { self.from[0] };
        let top = HIGH as i32 - (y * scale).round() as i32 - self.from[1] - self.high;
        for (i, dot) in self.dots.iter().enumerate() {
            if let Some(dot) = dot {
                let (i, j) = (i as i32 % self.wide, i as i32 / self.wide);
                art::dot(out, left + if mirrored { self.wide - 1 - i } else { i }, top + if over { self.high - 1 - j } else { j }, *dot);
            }
        }
    }

    /// on its side: what was up is right, or left
    fn lies(&self, left: bool) -> Sprite {
        let at = |x: i32, y: i32| if left { (y, x) } else { (self.high - 1 - y, x) };
        let mut dots = vec![None; self.dots.len()];
        for (i, dot) in self.dots.iter().enumerate() {
            let (x, y) = at(i as i32 % self.wide, i as i32 / self.wide);
            dots[(y * self.high + x) as usize] = *dot;
        }
        Sprite { wide: self.high, high: self.wide, from: [-self.high / 2, 0], dots }
    }
}

pub(crate) struct Sprites {
    /// stands, runs (two), jumps, runs, turns
    mario: Vec<Sprite>,
    /// two steps and flat
    goomba: Vec<Sprite>,
    /// two steps and its shell
    koopa: Vec<Sprite>,
    brick: [Sprite; 2],
    ground: [Sprite; 2],
    question: Vec<Sprite>,
    empty: Sprite,
    coin: Vec<Sprite>,
    heart: Sprite,
    pipe: [Sprite; 2],
}

impl Sprites {
    pub(crate) fn read(folder: &Path, luigi: bool) -> Result<Sprites, String> {
        let get = |object: &str, base: &str, which: &[&str], picture: usize| -> Result<Vec<Sprite>, String> {
            let bytes = std::fs::read(folder.join(format!("{object}.szs"))).map_err(|error| format!("{object}: {error}"))?;
            let names: Vec<String> = which.iter().map(|which| format!("{base}{which}__BodyMT")).collect();
            crate::smo::flat(&bytes, object, &names, picture, BLOCK / DOTS as f32).ok_or(format!("{object} isn't what it should be"))
        };
        let one = |object: &str, base: &str, which: &str, picture: usize| get(object, base, &[which], picture).map(|mut all| all.remove(0));
        let floor = std::fs::read(folder.join("Theater2DExGround000.szs")).map_err(|error| format!("Theater2DExGround000: {error}"))?;
        let floor = crate::smo::paints(&floor, "Theater2DExGround000", "BlockFloor00_alb", [DOTS; 2]).ok_or("no floor")?;
        let ground = |tint: &dyn Fn([f32; 3]) -> [f32; 3]| Sprite { wide: DOTS as i32, high: DOTS as i32, from: [-(DOTS as i32) / 2, 0], dots: floor.iter().map(|&dot| Some(packed(tint(dot).map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8)))).collect() };
        let pipe = one("Dokan2D", "Dokan2D", "00", 0).or_else(|_| one("Dokan2D", "Dokan2D", "", 0))?;
        Ok(Sprites {
            mario: get(if luigi { "MarioColorLuigi2D" } else { "Mario2D" }, "MarioDot", &["00", "01", "02", "03", "04", "07"], 0)?,
            goomba: get("Kuribo2D", "Kuribo2D", &["01", "02", "04"], 0)?,
            koopa: get("NokonokoGreen2D", "Nokonoko2D", &["00", "01", "02"], 0)?,
            brick: [one("BlockBrick2D", "BlockBrick2D", "", 0)?, one("BlockBrick2D", "BlockBrick2D", "", 1)?],
            // darker and blue under ground
            ground: [ground(&|dot| dot), ground(&|[r, g, b]| [b * 0.4, (r + g) * 0.33, r * 0.75])],
            question: get("BlockQuestion2D", "BlockQuestion2D", &["00", "01", "02"], 0)?,
            empty: one("BlockEmpty2D", "BlockEmpty2D", "", 0)?,
            coin: get("CoinDot", "Coin2D", &["00", "01", "02", "03", "04", "05", "06"], 0)?,
            heart: one("LifeUpItem2D", "LifeUpItem2D", "00", 0)?,
            pipe: [pipe.lies(false), pipe.lies(true)],
        })
    }
}

/// the wall's picture as the 3DS keeps it: each block's dots in a square of its own, in the order they're on the wall
fn spread(dots: &[u16], seed: usize) -> Vec<u16> {
    let mut whole = vec![0; SIDE * SIDE];
    let cells = SIDE / DOTS;
    for cell in 0..cells * cells {
        let (x, y) = (cell % cells * DOTS, cell / cells * DOTS);
        for (i, j) in (0..DOTS).flat_map(|j| (0..DOTS).map(move |i| (i, j))) {
            whole[(y + j) * SIDE + x + i] = match cell {
                MARK => ((i * 7919 + j * 104_729 + seed * 1299) as u32).wrapping_mul(2_654_435_761).to_be_bytes().iter().fold(0u16, |a, &b| a.rotate_left(5) ^ b as u16),
                _ if cell >= COLUMNS * ROWS => packed(if (i + j) % 8 < 1 { [196, 150, 62] } else { [226, 184, 88] }),
                _ => dots[(cell / COLUMNS * DOTS + j) * WIDE + cell % COLUMNS * DOTS + i],
            };
        }
    }
    whole
}

/// 8 by 8 dots of it, in the chip's order
fn tile(whole: &[u16], tile: usize) -> [u8; 128] {
    let (x, y) = (tile % (SIDE / 8) * 8, tile / (SIDE / 8) * 8);
    let mut out = [0; 128];
    for i in 0..64usize {
        let (dx, dy) = ((i & 1) | (i >> 1 & 2) | (i >> 2 & 4), (i >> 1 & 1) | (i >> 2 & 2) | (i >> 3 & 4));
        out[2 * i..2 * i + 2].copy_from_slice(&whole[(y + dy) * SIDE + x + dx].to_le_bytes());
    }
    out
}

/// the tile its mark is in
const MARKED: usize = (MARK / (SIDE / DOTS) * 2) * (SIDE / 8) + MARK % (SIDE / DOTS) * 2;

pub(crate) fn make(folder: &Path, put: &dyn Fn(&str, &str, &Piece, &[[f32; 3]]) -> Result<(), String>) -> Result<(), String> {
    let sprites = Sprites::read(folder, false)?;
    let bytes = std::fs::read(folder.join("DokanChange2D.szs")).map_err(|error| format!("DokanChange2D: {error}"))?;
    let (mut pipe, painted) = crate::smo::rough(&bytes, "DokanChange2D", &[("Dokan__BodyMT", "DokanChange2DBody_alb")], 2.0).ok_or("DokanChange2D isn't what it should be")?;
    let reach = [0, 1, 2].map(|k| pipe.iter().flatten().map(|corner| corner.at[k]).fold([f32::MAX, f32::MIN], |[low, high], v| [low.min(v), high.max(v)]));
    log::debug!("walls: the pipe goes {reach:.0?}, {} triangles", pipe.len());
    // Odyssey's levels turn it over: it sticks out of the wall, its mouth to the front, and lies on the ground
    let lies = |[x, y, z]: V| [x, -z, y];
    for corner in pipe.iter_mut().flatten() {
        (corner.at, corner.up) = (add(lies(corner.at), [0.0, reach[2][1], 0.0]), lies(corner.up));
    }
    let mut felt = Piece::default();
    felt.cube([-90.0, 0.0, 0.0], [90.0, 200.0, reach[1][1]], 1.0, [1.0; 3], [1.0; 3], true);
    put(crate::knuckle::LIKE, PIPE, &Piece { seen: pipe, felt: felt.felt }, &painted)?;
    let speck = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]].map(|at| Corner { at, up: [0.0, 1.0, 0.0], uv: [0.5; 2], tint: [1.0; 3] });
    put(crate::knuckle::LIKE, RUNNER, &Piece { seen: vec![speck], felt: Vec::new() }, &painted)?;
    for (seed, wall) in WALLS.iter().enumerate() {
        let mut dots = vec![0; WIDE * HIGH];
        Game::new(&ARTS[wall.art]).paint(&sprites, false, &mut dots);
        let whole: Vec<[f32; 3]> = spread(&dots, seed).into_iter().map(unpacked).collect();
        put("DesertRuinGround", wall.name, &wall.build(), &whole)?;
    }
    Ok(())
}

impl Wall {
    pub fn what(&self) -> String {
        format!("{} {:?} {} {} {:?}", self.stage, self.at, self.looks, self.art, ARTS[self.art].rows)
    }

    pub fn things(&self) -> Vec<Thing> {
        let thing = |name: &'static str, at: V| Thing { name, at, arg0: None, arg1: None };
        vec![thing(self.name, [0.0; 3]), thing(PIPE, self.door()), thing(RUNNER, self.door())]
    }

    fn axes(&self) -> (V, V) {
        let (sin, cos) = self.looks.to_radians().sin_cos();
        ([sin, 0.0, cos], [cos, 0.0, -sin])
    }

    /// a place on it, by how far along, how high and how far in front
    fn place(&self, x: f32, y: f32, z: f32) -> V {
        let (out, right) = self.axes();
        add(add(self.at, times(right, x)), add([0.0, y - GROUND, 0.0], times(out, z)))
    }

    /// where the pipe is
    fn door(&self) -> V {
        self.place(BLOCK, GROUND, 0.0)
    }

    fn build(&self) -> Piece {
        let mut piece = Piece::default();
        let (out, right) = self.axes();
        let cells = (SIDE / DOTS) as f32;
        let mut quad = |four: [V; 4], up: V, cell: usize, tint: [f32; 3], solid: bool| {
            let (u, v) = ((cell % (SIDE / DOTS)) as f32 / cells, (cell / (SIDE / DOTS)) as f32 / cells);
            let inset = 0.25 / SIDE as f32;
            let (u, v, w) = (u + inset, v + inset, 1.0 / cells - 2.0 * inset);
            let uvs = [[u, v + w], [u + w, v + w], [u + w, v], [u, v]];
            let corners: [Corner; 4] = std::array::from_fn(|i| Corner { at: four[i], up, uv: [uvs[i][0], 1.0 - uvs[i][1]], tint });
            piece.seen.extend([[corners[0], corners[1], corners[2]], [corners[0], corners[2], corners[3]]]);
            if solid {
                piece.felt.extend([[four[0], four[1], four[2]], [four[0], four[2], four[3]]]);
            }
        };
        for (row, column) in (0..ROWS).flat_map(|row| (0..COLUMNS).map(move |column| (row, column))) {
            let (x, y) = (column as f32 * BLOCK, (ROWS - 1 - row) as f32 * BLOCK);
            quad([[x, y], [x + BLOCK, y], [x + BLOCK, y + BLOCK], [x, y + BLOCK]].map(|[x, y]| self.place(x, y, 0.0)), out, row * COLUMNS + column, [1.0; 3], false);
        }
        // the frame: a box around it, a little in front, and its back
        const RIM: f32 = 45.0;
        let (wide, high) = (COLUMNS as f32 * BLOCK, ROWS as f32 * BLOCK);
        let mut cube = |x: [f32; 2], y: [f32; 2], z: [f32; 2]| {
            let at = |x: f32, y: f32, z: f32| self.place(x, y, z);
            let ([a, b], [c, d], [e, f]) = (x, y, z);
            quad([at(a, c, f), at(b, c, f), at(b, d, f), at(a, d, f)], out, FRAME, [1.0; 3], false);
            quad([at(b, c, e), at(a, c, e), at(a, d, e), at(b, d, e)], times(out, -1.0), FRAME, [0.7; 3], false);
            quad([at(a, d, f), at(b, d, f), at(b, d, e), at(a, d, e)], [0.0, 1.0, 0.0], FRAME, [1.0; 3], false);
            quad([at(a, c, e), at(b, c, e), at(b, c, f), at(a, c, f)], [0.0, -1.0, 0.0], FRAME, [0.6; 3], false);
            quad([at(b, c, f), at(b, c, e), at(b, d, e), at(b, d, f)], right, FRAME, [0.85; 3], false);
            quad([at(a, c, e), at(a, c, f), at(a, d, f), at(a, d, e)], times(right, -1.0), FRAME, [0.85; 3], false);
        };
        cube([-RIM, 0.0], [-RIM, high + RIM], [-THICK, 18.0]);
        cube([wide, wide + RIM], [-RIM, high + RIM], [-THICK, 18.0]);
        cube([0.0, wide], [high, high + RIM], [-THICK, 18.0]);
        cube([0.0, wide], [-RIM, 0.0], [-THICK, 18.0]);
        cube([0.0, wide], [0.0, high], [-THICK, -10.0]);
        // one box to touch
        let corner = |i: usize| self.place(if i & 1 == 0 { -RIM } else { wide + RIM }, if i & 2 == 0 { -RIM } else { high + RIM }, if i & 4 == 0 { -THICK } else { 0.0 });
        for [a, b, c, d] in [[4, 5, 7, 6], [1, 0, 2, 3], [6, 7, 3, 2], [0, 1, 5, 4], [5, 1, 3, 7], [0, 4, 6, 2]] {
            piece.felt.extend([[a, b, c], [a, c, d]].map(|three| three.map(corner)));
        }
        piece
    }
}

struct Live {
    wall: usize,
    pipe: u32,
    runner: u32,
    /// the pipe's and the runner's shadows: square ones, as they are blocks to the game
    shade: Vec<u32>,
    game: Game,
    /// where its picture is in the game's memory, and what's there now
    pictures: Vec<u32>,
    whole: Vec<u16>,
}

#[derive(Default)]
pub struct Walls {
    all: Vec<Live>,
    look: u32,
    off: Vec<(u32, u32)>,
    sprites: Option<(bool, Option<Arc<Sprites>>)>,
    on: Option<usize>,
    seen: Option<V>,
    lasts: u32,
    way: V,
    /// frames until he can go in again
    waits: u32,
    hurt: bool,
    heart: bool,
    /// the tunes, read once
    tunes: std::collections::HashMap<&'static str, Arc<crate::sounds::Wave>>,
}

fn called(system: &mut System, actor: u32) -> String {
    let name = system.memory.read32(actor + 0x10);
    if system.memory.mapping_at(name).is_some() { system.memory.read_cstring(name, 24) } else { String::new() }
}

/// where in the game's memory the picture is: there may be the file's and the chip's
fn pictures(system: &mut System, mark: &[u8; 128]) -> Vec<u32> {
    let all: Vec<(u32, u32)> = system.memory.mappings().map(|one| (one.base, one.size)).collect();
    let mut found = Vec::new();
    let mut bytes = Vec::new();
    for (base, size) in all {
        if size < 0x20000 || !system.memory.is_writable(base, 4) {
            continue;
        }
        bytes.resize(size as usize, 0);
        system.memory.read_bytes(base, &mut bytes);
        for at in (0..bytes.len().saturating_sub(127)).step_by(16) {
            if bytes[at..at + 128] == mark[..] {
                found.push((base + at as u32).wrapping_sub(MARKED as u32 * 128));
            }
        }
    }
    found
}

impl Walls {
    pub(crate) fn open(&self, actor: u32) -> bool {
        self.all.iter().any(|one| one.runner == actor)
    }

    /// where the camera should see him
    pub(crate) fn seen(&self) -> Option<V> {
        self.seen.filter(|_| self.on.is_some())
    }

    pub(crate) fn has_him(&self) -> bool {
        self.on.is_some()
    }

    /// so far away the camera goes
    pub(crate) fn far(&self) -> Option<f32> {
        (self.lasts > 0).then_some(1650.0)
    }

    pub(crate) fn goes(&self) -> Option<V> {
        (self.lasts > 0).then_some(self.way)
    }

    /// he walks into a pipe
    pub(crate) fn door(&self, system: &mut System, at: V, stick: (f32, f32)) -> Option<u32> {
        if self.waits > 0 || self.on.is_some() {
            return None;
        }
        self.all.iter().find(|one| {
            let wall = &WALLS[one.wall];
            let (out, right) = wall.axes();
            let from = crate::solid::sub(at, wall.door());
            let (x, z) = (crate::solid::dot(from, right), crate::solid::dot(from, out));
            !one.pictures.is_empty() && x.abs() < 75.0 && (60.0..DOOR).contains(&z) && (-30.0..90.0).contains(&from[1]) && -(stick.0 * out[0] + stick.1 * out[2]) > 0.6
        }).map(|one| one.runner).filter(|&runner| system.memory.mapping_at(runner).is_some())
    }

    pub(crate) fn frame(&mut self, system: &mut System) {
        if WALLS.is_empty() || crate::odyssey::player(system).is_none() || system.odyssey.real.is_none() {
            if self.on.is_some() || !self.all.is_empty() {
                system.mixer.tune(None);
            }
            *self = Walls { sprites: self.sprites.take(), tunes: std::mem::take(&mut self.tunes), ..Walls::default() };
            return;
        }
        self.look += 1;
        self.lasts = self.lasts.saturating_sub(1);
        self.waits = self.waits.saturating_sub(1);
        if self.all.first().is_some_and(|one| system.memory.mapping_at(one.runner).is_none() || called(system, one.runner) != RUNNER) {
            system.mixer.tune(None);
            *self = Walls { sprites: self.sprites.take(), tunes: std::mem::take(&mut self.tunes), ..Walls::default() };
        }
        let page = system.odyssey.at_page();
        if page == 0 {
            return;
        }
        if self.all.is_empty() {
            if self.look % 30 == 1 {
                self.find(system, page);
            }
            return;
        }
        if self.on.is_some_and(|on| !system.odyssey.has(self.all[on].runner)) {
            self.on = None;
            system.mixer.tune(None);
        }
        if std::mem::take(&mut self.hurt) {
            system.odyssey.struck();
        }
        if std::mem::take(&mut self.heart) {
            system.odyssey.heals();
        }
        let mario = crate::odyssey::player(system).map(|(block, _, _)| [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(block + k)))).unwrap_or_default();
        let Some((_, Some(sprites))) = &self.sprites else { return };
        for (which, one) in self.all.iter_mut().enumerate() {
            let wall = &WALLS[one.wall];
            crate::zip::puts(system, one.pipe, wall.door());
            crate::zip::leans(system, one.pipe, wall.looks, 0.0);
            self.off.clear();
            for actor in [one.pipe, one.runner] {
                crate::odyssey::pass_through(system, &mut self.off, actor);
            }
            let on = self.on == Some(which);
            crate::cappy::dims(system, &one.shade, &mut Vec::new());
            if !on {
                crate::zip::puts(system, one.runner, wall.place(BLOCK, GROUND, 60.0));
            }
            let near = crate::solid::sub(mario, wall.door());
            if self.look % 2 == 0 && (on || crate::solid::dot(near, near) < 5000.0 * 5000.0) {
                if !on {
                    one.game.idle();
                }
                let mut dots = vec![0; WIDE * HIGH];
                one.game.paint(sprites, on, &mut dots);
                let whole = spread(&dots, one.wall);
                for at in 0..(SIDE / 8) * (SIDE / 8) {
                    let row = |whole: &[u16], y: usize| {
                        let from = (at / (SIDE / 8) * 8 + y) * SIDE + at % (SIDE / 8) * 8;
                        whole[from..from + 8].to_vec()
                    };
                    if (0..8).any(|y| row(&whole, y) != row(&one.whole, y)) {
                        let bytes = tile(&whole, at);
                        for picture in &one.pictures {
                            system.memory.write_bytes(picture + at as u32 * 128, &bytes);
                        }
                    }
                }
                one.whole = whole;
            }
        }
    }

    fn find(&mut self, system: &mut System, page: u32) {
        let all: Vec<(u32, String)> = crate::pipes::actors(system).into_iter().map(|one| (one, called(system, one))).filter(|(_, name)| name == PIPE || name == RUNNER).collect();
        if all.is_empty() {
            return;
        }
        let luigi = crate::sounds::luigi(system);
        if self.sprites.as_ref().is_none_or(|(own, _)| *own != luigi) {
            let read = system.odyssey.folder().ok_or("no folder".to_owned()).and_then(|folder| Sprites::read(&folder, luigi));
            self.sprites = Some((luigi, read.map_err(|error| log::warn!("walls: {error}")).ok().map(Arc::new)));
        }
        for (number, wall) in WALLS.iter().enumerate() {
            let mut near = |name: &str| all.iter().find(|(actor, own)| own == name && crate::pipes::place(system, *actor).is_some_and(|at| (at[0] - wall.door()[0]).hypot(at[2] - wall.door()[2]) < 60.0)).map(|(actor, _)| *actor);
            let (Some(pipe), Some(runner)) = (near(PIPE), near(RUNNER)) else { continue };
            let tune = ARTS[wall.art].tune;
            if !self.tunes.contains_key(tune) {
                match system.odyssey.folder().and_then(|folder| crate::sounds::stream(&folder, tune)) {
                    Some(wave) => drop(self.tunes.insert(tune, wave)),
                    None => log::warn!("walls: no {tune}"),
                }
            }
            for actor in [pipe, runner] {
                crate::capture::still(system, page, actor, &mut self.off);
            }
            let whole = spread(&vec![0; WIDE * HIGH], number);
            let pictures = pictures(system, &tile(&whole, MARKED));
            log::debug!("walls: {}, its picture is at {pictures:X?}", wall.name);
            // all of it is painted anew
            let mut shade = Vec::new();
            for own in [pipe, runner] {
                let one = crate::cappy::shades(system, wall.door(), 60.0).into_iter().filter(|&one| one > own && !shade.contains(&one)).min();
                shade.extend(one);
            }
            log::debug!("walls: {} shadows hidden", shade.len());
            self.all.push(Live { wall: number, pipe, runner, shade, game: Game::new(&ARTS[wall.art]), pictures, whole: vec![0; SIDE * SIDE] });
        }
    }

    /// a step of Mario's on it
    pub(crate) fn step(&mut self, system: &mut System, runner: u32, jump: bool, fast: bool) -> Option<Step> {
        let which = self.all.iter().position(|one| one.runner == runner)?;
        let wall = &WALLS[self.all[which].wall];
        let (out, _) = wall.axes();
        if self.on != Some(which) {
            (self.on, self.seen) = (Some(which), None);
            self.all[which].game.enter();
            system.mixer.tune(self.tunes.get(ARTS[wall.art].tune).cloned());
        }
        (self.way, self.lasts) = (times(out, -1.0), 30);
        let one = &mut self.all[which];
        let to = system.services.hid.input.circle_x;
        let mut did = Did::default();
        for _ in 0..2 {
            if !did.out && !did.hurt {
                one.game.frame(to, jump, fast, &mut did);
            }
        }
        let place = wall.place(one.game.x, one.game.y.max(0.0), FRONT);
        crate::knuckle::sound(system, &did.sounds);
        for _ in 0..did.coins {
            crate::medals::coin(system);
        }
        self.heart |= did.heart;
        if did.out || did.hurt {
            log::debug!("walls: out of {}, hurt {}", wall.name, did.hurt);
            self.hurt = did.hurt;
            self.leaves(system);
            return Some(self.goes_out(which));
        }
        self.seen = Some(place);
        let safe = wall.place(BLOCK, GROUND, FRONT);
        crate::zip::puts(system, runner, safe);
        Some(Step::At(safe))
    }

    fn goes_out(&self, which: usize) -> Step {
        let wall = &WALLS[self.all[which].wall];
        let (out, _) = wall.axes();
        Step::Out(wall.place(BLOCK, GROUND + 60.0, OUT[0]), add(times(out, OUT[1]), [0.0, OUT[2], 0.0]))
    }

    fn leaves(&mut self, system: &mut System) {
        (self.on, self.waits) = (None, 60);
        system.mixer.tune(None);
    }

    /// for tests: where the stick goes, and the buttons (jump, throw)
    pub fn wants(&self, system: &mut System) -> Option<([f32; 2], bool, bool)> {
        let one = self.all.first()?;
        let wall = &WALLS[one.wall];
        let (out, right) = wall.axes();
        if self.on.is_some() {
            let way = if one.game.back() { -1.0 } else { 1.0 };
            return Some(([right[0] * way, right[2] * way], way > 0.0 && one.game.leaps(), one.game.x < 6.0 * BLOCK));
        }
        let (block, _, _) = crate::odyssey::player(system)?;
        let me = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(block + k)));
        let to = wall.place(BLOCK, GROUND, 420.0);
        let from = crate::solid::sub(me, wall.door());
        let (x, z) = (crate::solid::dot(from, right), crate::solid::dot(from, out));
        if z.hypot(x) > 1500.0 || self.waits > 0 {
            return Some(([0.0; 2], false, false));
        }
        if x.abs() > 40.0 && z < 460.0 || z > 460.0 {
            let way = [to[0] - me[0], to[2] - me[2]];
            let far = way[0].hypot(way[1]).max(1.0);
            return Some((way.map(|v| v / far * 0.6), false, false));
        }
        Some(([-out[0] * 0.8, -out[2] * 0.8], false, false))
    }
}
