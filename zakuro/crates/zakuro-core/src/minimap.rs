//! a map of Super Mario 3D Land's level (European build), from above: the floors as the game's own files have them, and what's
//! there now. Nothing in the game changes for it.
use std::collections::HashMap;
use std::sync::{mpsc, Arc};

use zakuro_cpu::Bus;

use crate::leftovers::{narc_files, stage_things, Placed};
use crate::System;

/// how far the map shows, from Mario to its edge
pub const REACH: f32 = 1900.0;
/// pictures between two looks at what's there
const OFTEN: u32 = 6;
/// floor that leans more than this isn't any
const FLAT: f32 = 0.45;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Coin,
    Medal,
    Moon,
    /// a moon that was found before
    OldMoon,
    Enemy,
    Block,
    Item,
    Pipe,
    Checkpoint,
    Goal,
}

/// what the game calls them, by how the names begin; the first that fits
const KINDS: [(&str, Kind); 46] = [
    ("CoinCollect", Kind::Medal), ("CoinSensor", Kind::Coin), ("CoinRedStarter", Kind::Item), ("Coin", Kind::Coin),
    ("BlockQuestion", Kind::Block), ("BlockRoulette", Kind::Block), ("BlockHelp", Kind::Item), ("BlockAssist", Kind::Item),
    ("Dokan", Kind::Pipe), ("WarpCube", Kind::Pipe), ("RestartObj", Kind::Checkpoint), ("PoleGoal", Kind::Goal),
    ("Kinoko", Kind::Item), ("SuperStar", Kind::Item), ("SuperLeaf", Kind::Item), ("FireFlower", Kind::Item), ("BoomerangFlower", Kind::Item), ("PeraKinoko", Kind::Item),
    ("KuriboGenerator", Kind::Pipe), ("Kuribo", Kind::Enemy), ("PataKuribo", Kind::Enemy), ("PeraKuribo", Kind::Enemy), ("Nokonoko", Kind::Enemy), ("Teresa", Kind::Enemy), ("Karon", Kind::Enemy),
    ("Togezo", Kind::Enemy), ("TogeMetbo", Kind::Enemy), ("Metbo", Kind::Enemy), ("Poo", Kind::Enemy), ("PackunFlower", Kind::Enemy), ("PackunFire", Kind::Enemy), ("PackunTrace", Kind::Enemy), ("Killer", Kind::Enemy),
    ("BombHei", Kind::Enemy), ("Pukupuku", Kind::Enemy), ("Gesso", Kind::Enemy), ("Kabehei", Kind::Enemy), ("Kameck", Kind::Enemy), ("Sambo", Kind::Enemy), ("Chorobon", Kind::Enemy),
    ("Tenten", Kind::Enemy), ("HammerBros", Kind::Enemy), ("BoomerangBros", Kind::Enemy), ("FireBros", Kind::Enemy), ("Garigari", Kind::Enemy), ("Bubble", Kind::Enemy),
];

fn kind(name: &str) -> Option<Kind> {
    if name.ends_with("Generator") || name.ends_with("Board") {
        return None;
    }
    KINDS.iter().find(|(begin, _)| name.starts_with(begin)).map(|(_, kind)| *kind)
}

/// the floor of one thing of the level, around where it is
#[derive(Debug)]
pub struct Piece {
    pub name: String,
    pub at: [f32; 3],
    /// x and z of the corners, and how high
    pub floors: Vec<([[f32; 2]; 3], f32)>,
    /// its edges: sides no other triangle has, and how high
    pub edges: Vec<([[f32; 2]; 2], f32)>,
    pub low: [f32; 2],
    pub high: [f32; 2],
}

/// what to draw
#[derive(Debug, Clone, Default)]
pub struct View {
    pub mario: [f32; 3],
    /// which way he went last, on the map
    pub front: [f32; 2],
    pub pieces: Arc<Vec<Piece>>,
    /// where each piece is now, None when it's gone
    pub places: Vec<Option<[f32; 3]>>,
    pub things: Vec<(Kind, [f32; 3])>,
}

#[derive(Debug, Default)]
pub struct MiniMap {
    pub shown: bool,
    /// where in the game's files the level's list is that it read last
    list: Option<(u64, u32)>,
    /// what the pieces are from, and them, once they're ready
    from: Option<(u64, u32)>,
    coming: Option<mpsc::Receiver<Vec<Piece>>>,
    /// each piece's own thing in the game: found by its name and place
    own: Vec<Option<u32>>,
    names: HashMap<(u32, u32), Option<Kind>>,
    view: Option<View>,
    age: u32,
}

/// is what the game reads there a level's list of things. Its lights and sounds have lists too, w/o the files to load first
pub(crate) fn is_list(d: &[u8]) -> bool {
    // the start of the archive says what's in it
    d.get(..4) == Some(b"Yaz0") && crate::smo::unpack_some(d, 0x200).is_some_and(|start| start.starts_with(b"NARC") && start.windows(11).any(|name| name == b"PreLoadFile"))
}

impl MiniMap {
    /// the game read a level's list
    pub(crate) fn read(&mut self, offset: u64, size: u32) {
        self.list = Some((offset, size));
    }

    pub(crate) fn words(&self) -> Vec<u32> {
        self.list.map_or_else(Vec::new, |(offset, size)| vec![offset as u32, (offset >> 32) as u32, size])
    }

    pub(crate) fn loaded(&mut self, words: &[u32]) {
        let list = if let [low, high, size] = words { Some((u64::from(*low) | u64::from(*high) << 32, *size)) } else { None };
        *self = MiniMap { shown: self.shown, list, ..Default::default() };
    }

    /// the level's name, as its file has it
    pub(crate) fn level(&self, system: &System) -> String {
        let name = || {
            let ((offset, _), title) = (self.list?, system.title.as_ref()?);
            match &title.layered {
                Some(layered) => layered.name_at(offset),
                None => title.romfs.as_ref()?.name_at(offset),
            }
        };
        name().map_or_else(String::new, |name| name.trim_end_matches(".szs").to_owned())
    }

    pub fn view(&self) -> Option<&View> {
        self.view.as_ref().filter(|_| self.shown)
    }

    /// once a frame, after the game's own
    pub(crate) fn frame(&mut self, system: &mut System) {
        if !self.shown || !crate::odyssey::fits(system) {
            (self.view, self.from) = (None, None);
            return;
        }
        let Some((mario, _, _)) = crate::odyssey::player(system) else {
            (self.view, self.from, self.age) = (None, None, 0);
            self.names.clear();
            self.own.clear();
            return;
        };
        if self.from != self.list {
            self.from = self.list;
            self.own.clear();
            self.view = None;
            self.coming = self.list.and_then(|list| ask(system, list));
        }
        if let Some(pieces) = self.coming.as_ref().and_then(|coming| coming.try_recv().ok()) {
            log::debug!("mini map: {} pieces, {} floors", pieces.len(), pieces.iter().map(|piece| piece.floors.len()).sum::<usize>());
            self.view = Some(View { front: [0.0, -1.0], places: pieces.iter().map(|piece| Some(piece.at)).collect(), pieces: Arc::new(pieces), ..Default::default() });
            (self.coming, self.age) = (None, 0);
            self.own.clear();
        }
        let Some(view) = &mut self.view else { return };
        let at: [f32; 3] = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(mario + k)));
        let went = [at[0] - view.mario[0], at[2] - view.mario[2]];
        let far = went[0].hypot(went[1]);
        if (2.0..200.0).contains(&far) {
            view.front = [went[0] / far, went[1] / far];
        }
        view.mario = at;
        self.age += 1;
        if self.age % OFTEN != 1 {
            return;
        }
        let near = |p: [f32; 3]| (p[0] - at[0]).abs() < REACH * 1.5 && (p[2] - at[2]).abs() < REACH * 1.5;
        let actors = crate::pipes::actors(system);
        // the pieces' own things, looked for in the first moments
        if self.own.len() != view.pieces.len() {
            self.own = vec![None; view.pieces.len()];
        }
        if self.age < 90 && self.own.iter().any(Option::is_none) {
            for &actor in &actors {
                let Some((name, place)) = crate::pipes::place(system, actor).and_then(|place| Some((called(system, actor)?.1, place))) else { continue };
                let there = |piece: &Piece| piece.name == name && (0..3).all(|k| (piece.at[k] - place[k]).abs() < 60.0);
                if let Some(which) = (0..view.pieces.len()).find(|&i| self.own[i].is_none() && there(&view.pieces[i])) {
                    self.own[which] = Some(actor);
                }
            }
        }
        for (which, own) in self.own.iter().enumerate() {
            let Some(actor) = *own else { continue };
            view.places[which] = if !actors.contains(&actor) || system.memory.read8(actor + 0x54) != 0 { None } else { crate::pipes::place(system, actor) };
        }
        view.things.clear();
        for &actor in &actors {
            if system.memory.read8(actor + 0x54) != 0 {
                continue;
            }
            let named = system.memory.read32(actor + 0x10);
            let kind = match self.names.get(&(actor, named)) {
                Some(kind) => *kind,
                None => {
                    let kind = called(system, actor).and_then(|(_, name)| kind(&name));
                    self.names.insert((actor, named), kind);
                    kind
                }
            };
            let Some(place) = kind.and_then(|_| crate::pipes::place(system, actor)).filter(|&place| near(place)) else { continue };
            view.things.extend(kind.map(|kind| (kind, place)));
        }
        view.things.extend(system.moons.left().map(|(place, before)| (if before { Kind::OldMoon } else { Kind::Moon }, place)));
    }
}

fn called(system: &mut System, actor: u32) -> Option<(u32, String)> {
    let name = system.memory.read32(actor + 0x10);
    system.memory.mapping_at(name)?;
    Some((name, system.memory.read_cstring(name, 40)))
}

/// has the level's floors read by a thread of their own
fn ask(system: &System, (offset, size): (u64, u32)) -> Option<mpsc::Receiver<Vec<Piece>>> {
    let title = system.title.as_ref()?;
    let (romfs, image) = (title.romfs.clone()?, title.shared_image());
    let layered = title.layered.clone();
    let (send, coming) = mpsc::channel();
    std::thread::Builder::new()
        .name("mini map".into())
        .stack_size(1 << 20)
        .spawn(move || {
            let mut list = vec![0; size as usize];
            match &layered {
                Some(layered) => {
                    layered.read(image.data(), offset, &mut list);
                }
                None => {
                    let from = (romfs.base + offset) as usize;
                    let Some(bytes) = image.data().get(from..from + list.len()) else { return };
                    list.copy_from_slice(bytes);
                }
            }
            let Some(things) = crate::smo::unpack(&list).and_then(|d| stage_things(&d)) else { return };
            let mut shapes: HashMap<String, Option<Vec<[[f32; 3]; 3]>>> = HashMap::new();
            let mut pieces = Vec::new();
            for thing in &things {
                let shape = shapes.entry(thing.name.clone()).or_insert_with(|| {
                    let file = romfs.lookup(&format!("ObjectData/{}.szs", thing.name)).ok()?;
                    let from = romfs.file_data_offset(&file) as usize;
                    let files = narc_files(&crate::smo::unpack(image.data().get(from..from + file.data_size as usize)?)?)?;
                    let own = format!("{}.kcl", thing.name);
                    floors(&files.iter().find(|(name, _)| *name == own)?.1)
                });
                if let Some(shape) = shape.as_ref().filter(|shape| !shape.is_empty()) {
                    pieces.push(piece(thing, shape));
                }
            }
            send.send(pieces).ok();
        })
        .ok()?;
    Some(coming)
}

/// the floors in one of the game's collision files: where the lists of its corners, directions and triangles are, then those
fn floors(d: &[u8]) -> Option<Vec<[[f32; 3]; 3]>> {
    let word = |at: usize| Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?));
    let half = |at: usize| Some(usize::from(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?)));
    let three = |list: usize, i: usize| -> Option<[f32; 3]> { Some([f32::from_bits(word(list + 12 * i)?), f32::from_bits(word(list + 12 * i + 4)?), f32::from_bits(word(list + 12 * i + 8)?)]) };
    let (corners, ways, triangles, end) = (word(0)? as usize, word(4)? as usize, word(8)? as usize, word(12)? as usize);
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let mut found = Vec::new();
    for at in (triangles..end.min(d.len())).step_by(16) {
        let one = || -> Option<[[f32; 3]; 3]> {
            let long = f32::from_bits(word(at)?);
            let (corner, up) = (half(at + 4)?, half(at + 6)?);
            if corners + 12 * corner >= ways || ways + 12 * up >= triangles {
                return None;
            }
            let (corner, up) = (three(corners, corner)?, three(ways, up)?);
            let [a, b, c] = [three(ways, half(at + 8)?)?, three(ways, half(at + 10)?)?, three(ways, half(at + 12)?)?];
            let along = |side: [f32; 3]| {
                let way = cross(side, up);
                let part = long / dot(way, c);
                std::array::from_fn(|k| corner[k] + way[k] * part)
            };
            let all = [corner, along(b), along(a)];
            all.iter().flatten().all(|v| v.is_finite() && v.abs() < 1e5).then_some(all)
        };
        found.extend(one());
    }
    Some(found)
}

fn piece(thing: &Placed, shape: &[[[f32; 3]; 3]]) -> Piece {
    let [(xs, xc), (ys, yc), (zs, zc)] = thing.turned.map(|angle| angle.to_radians().sin_cos());
    let placed = |p: [f32; 3]| {
        let [x, y, z] = [p[0] * thing.scale[0], p[1] * thing.scale[1], p[2] * thing.scale[2]];
        let (y, z) = (y * xc - z * xs, y * xs + z * xc);
        let (x, z) = (x * yc + z * ys, z * yc - x * ys);
        [x * zc - y * zs, x * zs + y * zc, z]
    };
    let mut floors = Vec::new();
    // each side by its corners, whichever way round, and how many have it
    let mut sides: HashMap<[(i32, i32, i32); 2], (u32, [[f32; 2]; 2], f32)> = HashMap::new();
    for triangle in shape {
        let [a, b, c] = triangle.map(placed);
        let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
        let way = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let long = way.iter().map(|v| v * v).sum::<f32>().sqrt();
        if long < 1.0 || way[1] / long < FLAT {
            continue;
        }
        let high = (a[1] + b[1] + c[1]) / 3.0;
        floors.push(([a, b, c].map(|p| [p[0], p[2]]), high));
        let key = |p: [f32; 3]| ((p[0] / 2.0).round() as i32, (p[1] / 2.0).round() as i32, (p[2] / 2.0).round() as i32);
        for (p, q) in [(a, b), (b, c), (c, a)] {
            let mut both = [key(p), key(q)];
            both.sort_unstable();
            sides.entry(both).or_insert((0, [[p[0], p[2]], [q[0], q[2]]], (p[1] + q[1]) / 2.0)).0 += 1;
        }
    }
    floors.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut edges: Vec<_> = sides.into_values().filter(|side| side.0 == 1).map(|side| (side.1, side.2)).collect();
    edges.sort_by(|a, b| a.1.total_cmp(&b.1));
    let corners = || floors.iter().flat_map(|floor| floor.0);
    let low = std::array::from_fn(|k| corners().map(|p| p[k]).fold(f32::MAX, f32::min));
    let high = std::array::from_fn(|k| corners().map(|p| p[k]).fold(f32::MIN, f32::max));
    Piece { name: thing.name.clone(), at: thing.at, floors, edges, low, high }
}
