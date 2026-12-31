//! Odyssey's outfits on 3D Land's Mario (European build), out of the player's own Odyssey files. The skeletons of both are
//! nearly the same, so the clothes hang on his own bones and the game moves them like his own body: its draw commands are
//! only pointed to other corners, triangles and pictures. His face, eyes and hands stay.
use std::path::Path;

use zakuro_common::memory_map::FCRAM_PADDR;
use zakuro_cpu::Bus;

use crate::System;
use crate::memory::{MemoryRegion, MemoryState, Permission};
use crate::smo::{Joint, Model};

type V = [f32; 3];

/// a corner: where it is while Mario stands w/ his arms out, where it looks, its place in the picture and what it hangs on
#[derive(Clone)]
pub(crate) struct Stitch {
    pub(crate) at: V,
    pub(crate) up: V,
    pub(crate) uv: [f32; 2],
    pub(crate) holds: Vec<(usize, f32)>,
}

/// clothes w/ one picture for all of them
#[derive(Clone, Default)]
pub(crate) struct Layer {
    pub(crate) corners: Vec<Stitch>,
    pub(crate) triangles: Vec<[usize; 3]>,
    pub(crate) picture: Vec<u8>,
    /// how wide and high the picture is
    pub(crate) side: usize,
    /// the first so many triangles are no hair
    cloth: usize,
}

pub(crate) struct Suit {
    pub(crate) joints: Vec<Joint>,
    pub(crate) body: Layer,
    pub(crate) cap: Option<Layer>,
    /// his hair without the cap, where it isn't his usual hair
    pub(crate) hair: Option<Layer>,
    /// the cap as Cappy
    pub(crate) hat: Option<Model>,
}

/// the side of a suit's picture
const SIDE: usize = 512;
/// clear glass there, which would hide his face here
const GLASS: [&str; 4] = ["MarioRacer", "MarioSpaceSuit", "MarioSwimwear", "MarioSatellite"];
const HAIR: [&str; 4] = ["MarioClown", "MarioZombie", "MarioPrimitiveMan", "MarioColorGold"];
const MAGIC: u32 = 0x5355_4954;
/// what's loose on an outfit: its file's ending and the bone it hangs on
const LOOSE: [(&str, &str); 9] = [("Under", "Spine1"), ("Skirt", "Hip"), ("Cape", "Spine2"), ("Shell", "Spine2"), ("Ruck", "Spine2"), ("Tail", "Hip"), ("Hakama", "Spine1"), ("Poncho", "Spine1"), ("Guitar", "Spine2")];

impl Suit {
    pub(crate) fn open(objects: &Path, name: &str) -> Option<Suit> {
        let begun = std::time::Instant::now();
        let read = |name: &str| std::fs::read(objects.join(format!("{name}.szs"))).ok().and_then(|bytes| crate::smo::unpack(&bytes));
        let model = |name: &str| read(name).and_then(|bytes| crate::smo::file(&bytes, &format!("{name}.bfres")));
        let own = model(name)?;
        let joints = crate::smo::skeleton(&own)?;
        let spots = crate::smo::spots(&joints);
        let bone = |name: &str| joints.iter().position(|joint| joint.name == name);
        let mut files = vec![(own, None)];
        for (part, on) in LOOSE {
            if let (Some(file), Some(on)) = (model(&format!("{name}{part}")), bone(on)) {
                files.push((file, Some(on)));
            }
        }
        let pictures: Vec<Vec<u8>> = ["BodyTexture", "HeadTexture"].iter().filter_map(|part| model(&format!("{name}{part}"))).collect();
        // metal and dyed cloth, which have only a pale picture
        let tint = match name {
            "MarioColorGold" => [1.0, 0.79, 0.32],
            "MarioPeach" => [1.75; 3],
            _ => [1.0; 3],
        };
        let body = sewn(&files, &pictures, SIDE, tint, &|_| true, &|on, stitch: &mut Stitch| {
            let Some(on) = on else { return };
            stitch.at = [0, 1, 2].map(|k| stitch.at[k] + spots[on][k]);
            // a skirt goes along w/ the legs, the more the lower it is
            let (side, low) = (if stitch.at[0] < 0.0 { "LegR1" } else { "LegL1" }, ((50.0 - stitch.at[1]) / 40.0).clamp(0.0, 0.6));
            stitch.holds = match bone(side) {
                Some(leg) if ["Hip", "Spine1"].contains(&joints[on].name.as_str()) && low > 0.0 && stitch.at[0].abs() > 3.0 => vec![(on, 1.0 - low), (leg, low)],
                _ => vec![(on, 1.0)],
            };
        })?;
        let head = bone("Head")?;
        let heads: Vec<(Vec<u8>, Option<usize>)> = ["Head", "Hair"].iter().filter_map(|part| Some((model(&format!("{name}{part}"))?, Some(head)))).collect();
        let on_head = |_: Option<usize>, stitch: &mut Stitch| {
            stitch.at = [0, 1, 2].map(|k| stitch.at[k] + spots[head][k]);
            stitch.holds = vec![(head, 1.0)];
        };
        let tint = if name == "MarioPeach" { [1.0; 3] } else { tint };
        let cap = sewn(&heads, &pictures, SIDE, tint, &|shape| !shape.starts_with("Hair__") && !(shape.contains("Glass") && GLASS.contains(&name)), &on_head);
        let hair = HAIR.contains(&name).then(|| sewn(&heads, &pictures, SIDE / 2, tint, &|shape| shape.starts_with("Hair__"), &on_head)).flatten();
        let hat = crate::smo::hat(objects, &format!("{name}Cap"), &format!("{name}HeadTexture"), tint);
        log::info!("outfit: {name} has {} corners, {} triangles, cap {}, Cappy {}, {} ms", body.corners.len(), body.triangles.len(), cap.is_some(), hat.is_some(), begun.elapsed().as_millis());
        Some(Suit { joints, body, cap, hair, hat })
    }
}

/// how big the picture of an outfit is that hangs in the shop
pub const PORTRAIT: (usize, usize) = (192, 224);

impl Suit {
    /// the clothes alone, arms down, a little from the side, as RGBA
    pub(crate) fn portrait(&self, name: &str) -> Vec<u8> {
        let (wide, high) = PORTRAIT;
        let mut picture = vec![0u8; wide * high * 4];
        let mut near = vec![f32::MIN; wide * high];
        let spots = crate::smo::spots(&self.joints);
        let arms: Vec<Option<usize>> = self.joints.iter().map(|joint| {
            let part = ["Arm", "Hand"].iter().any(|part| joint.name.starts_with(part));
            let side = if joint.name.contains('L') { "ArmL1" } else { "ArmR1" };
            part.then(|| self.joints.iter().position(|joint| joint.name == side)).flatten()
        }).collect();
        let ((s, c), (down, along)) = (0.42f32.sin_cos(), 1.05f32.sin_cos());
        let layers = std::iter::once((&self.body, usize::MAX)).chain(self.cap.iter().map(|cap| (cap, if HAIR.contains(&name) || name == "MarioScientist" { usize::MAX } else { cap.cloth })));
        for (layer, most) in layers {
            let seen: Vec<([f32; 3], f32)> = layer.corners.iter().map(|stitch| {
                let mut at = [0.0f32; 3];
                let mut up = [0.0f32; 3];
                for &(joint, much) in &stitch.holds {
                    let (mut to, mut look) = (stitch.at, stitch.up);
                    if let Some(from) = arms[joint].map(|arm| spots[arm]) {
                        let turn = |x: f32, y: f32| if from[0] > 0.0 { [x * along + y * down, y * along - x * down] } else { [x * along - y * down, y * along + x * down] };
                        let [x, y] = turn(to[0] - from[0], to[1] - from[1]);
                        (to[0], to[1]) = (from[0] + x, from[1] + y);
                        let [x, y] = turn(look[0], look[1]);
                        (look[0], look[1]) = (x, y);
                    }
                    for k in 0..3 {
                        at[k] += to[k] * much;
                        up[k] += look[k] * much;
                    }
                }
                let (x, z) = (at[0] * c + at[2] * s, at[2] * c - at[0] * s);
                let bright = 0.62 + 0.38 * (up[1] * 0.45 + (up[2] * c - up[0] * s) * 0.75 + 0.1).clamp(0.0, 1.0);
                ([wide as f32 / 2.0 + x * 1.28, high as f32 - 8.0 - at[1] * 1.22, z], bright)
            }).collect();
            for three in layer.triangles.iter().take(most) {
                let at = three.map(|i| seen[i].0);
                let [a, b, d] = at;
                let area = (b[0] - a[0]) * (d[1] - a[1]) - (d[0] - a[0]) * (b[1] - a[1]);
                if area.abs() < 1e-6 {
                    continue;
                }
                let ends = |k: usize, most: usize| (at.iter().map(|p| p[k]).fold(f32::MAX, f32::min).max(0.0) as usize, (at.iter().map(|p| p[k]).fold(f32::MIN, f32::max).max(0.0) as usize + 1).min(most));
                let ((left, right), (top, bottom)) = (ends(0, wide), ends(1, high));
                for (y, x) in (top..bottom).flat_map(|y| (left..right).map(move |x| (y, x))) {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let v = ((px - a[0]) * (d[1] - a[1]) - (d[0] - a[0]) * (py - a[1])) / area;
                    let w = ((b[0] - a[0]) * (py - a[1]) - (px - a[0]) * (b[1] - a[1])) / area;
                    if v < 0.0 || w < 0.0 || v + w > 1.0 {
                        continue;
                    }
                    let mix = |of: &dyn Fn(usize) -> f32| of(0) + (of(1) - of(0)) * v + (of(2) - of(0)) * w;
                    let deep = mix(&|i| at[i][2]);
                    let i = y * wide + x;
                    if deep <= near[i] {
                        continue;
                    }
                    near[i] = deep;
                    let uv = [0, 1].map(|k| mix(&|i| layer.corners[three[i]].uv[k]));
                    let dot = |v: f32| ((v.rem_euclid(1.0)) * layer.side as f32) as usize % layer.side;
                    let (tx, ty) = (dot(uv[0]), dot(1.0 - uv[1]));
                    let inside = (0..3).map(|bit| (tx >> bit & 1) << (2 * bit) | (ty >> bit & 1) << (2 * bit + 1)).sum::<usize>();
                    let from = (((ty / 8) * (layer.side / 8) + tx / 8) * 64 + inside) * 2;
                    let word = u16::from_le_bytes([layer.picture[from], layer.picture[from + 1]]);
                    let bright = mix(&|i| seen[three[i]].1);
                    let color = [f32::from(word >> 11) / 31.0, f32::from(word >> 5 & 63) / 63.0, f32::from(word & 31) / 31.0];
                    for k in 0..3 {
                        picture[i * 4 + k] = (color[k] * bright * 255.0) as u8;
                    }
                    picture[i * 4 + 3] = 255;
                }
            }
        }
        picture
    }
}

/// all shapes of these files that begin so, in one layer w/ their pictures side by side
fn sewn(files: &[(Vec<u8>, Option<usize>)], more: &[Vec<u8>], side: usize, tint: V, wanted: &dyn Fn(&str) -> bool, place: &dyn Fn(Option<usize>, &mut Stitch)) -> Option<Layer> {
    let mut all = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for (file, on) in files {
        for (shape, picture) in crate::smo::shapes(file)? {
            if !wanted(&shape) {
                continue;
            }
            let picture = picture.unwrap_or_default();
            let at = names.iter().position(|name| *name == picture).unwrap_or_else(|| {
                names.push(picture);
                names.len() - 1
            });
            all.push((file, on, shape, at));
        }
    }
    if all.is_empty() || names.len() > 4 {
        return None;
    }
    let cells = if names.len() == 1 { 1 } else { 2 };
    let wide = side / cells;
    let found: Vec<Option<crate::smo::Picture>> = names.iter().map(|name| files.iter().map(|(file, _)| file).chain(more).find_map(|file| crate::smo::picture(file, name))).collect();
    for (name, _) in names.iter().zip(&found).filter(|(_, picture)| picture.is_none()) {
        log::info!("outfit: there is no picture \"{name}\", it gets the colour of skin");
    }
    let picture = crate::smo::tiled((side, side), |x, y| {
        let which = x / wide + y / wide * cells;
        match found.get(which).and_then(Option::as_ref) {
            Some(picture) => {
                let over = picture.size.0 as f32 / wide as f32;
                let c = picture.at(((x % wide) as f32 + 0.5) / wide as f32, ((y % wide) as f32 + 0.5) / wide as f32, over);
                // his hair there is lighter than here
                let much = if names[which].starts_with("MarioHair") { 0.72 } else { 1.0 } * crate::smo::BRIGHT;
                [0, 1, 2].map(|k| c[k] * much * tint[k])
            }
            None => [255.0, 206.0, 168.0],
        }
    });
    let mut layer = Layer { picture, side, ..Layer::default() };
    for (file, on, shape, which) in all {
        let (corners, triangles, holds) = crate::smo::worn(file, &shape)?;
        let first = layer.corners.len();
        let (left, top) = ((which % cells) as f32, (which / cells) as f32);
        // where pictures lie side by side none may go over its edge
        let inside = |v: f32| if cells == 1 { v } else if (0.0..=1.0).contains(&v) { v.clamp(0.004, 0.996) } else { v.rem_euclid(1.0).clamp(0.004, 0.996) };
        for (corner, holds) in corners.into_iter().zip(holds) {
            let uv = [(inside(corner.uv[0]) + left) / cells as f32, 1.0 - (inside(corner.uv[1]) + top) / cells as f32];
            let mut stitch = Stitch { at: corner.at, up: crate::solid::unit(corner.normal), uv, holds };
            place(*on, &mut stitch);
            layer.corners.push(stitch);
        }
        layer.triangles.extend(triangles.into_iter().map(|three| three.map(|i| i + first)));
        if !shape.starts_with("CapHair") {
            layer.cloth = layer.triangles.len();
        }
    }
    Some(layer)
}

/// 3D Land's bone for one of Odyssey's: the same, or the next one up it has
pub(crate) fn onto(joints: &[Joint], own: &[Joint], mut at: usize) -> usize {
    loop {
        let name = match joints[at].name.as_str() {
            "Spine1" | "Spine2" => "Spine",
            name => name,
        };
        if let Some(found) = own.iter().position(|joint| joint.name == name) {
            return found;
        }
        match joints[at].parent {
            Some(parent) => at = parent,
            None => return 0,
        }
    }
}

/// where a corner on that bone of Odyssey's is on small Mario
fn shrunk(joints: &[Joint], theirs: &[V], own: &[Joint], his: &[V], joint: usize, at: V) -> V {
    let place = |name: &str| (joints.iter().position(|joint| joint.name == name).map_or([0.0; 3], |i| theirs[i]), own.iter().position(|joint| joint.name == name).map_or([0.0; 3], |i| his[i]));
    let name = joints[joint].name.as_str();
    let (head, head_his) = place("Head");
    if name == "Head" {
        return [0, 1, 2].map(|k| at[k] - head[k] + head_his[k]);
    }
    if ["Arm", "Hand"].iter().any(|part| name.starts_with(part)) {
        // from the shoulder to the hand as far as his arm is, not quite as thin as it's short
        let side = if name.starts_with("ArmL") || name.starts_with("HandL") { "L" } else { "R" };
        let ((from, to), (end, end_his)) = (place(&format!("Arm{side}1")), place(&format!("Hand{side}")));
        let long = (end_his[0] - to[0]) / (end[0] - from[0]);
        return [to[0] + (at[0] - from[0]) * long, to[1] + (at[1] - from[1]) * 0.72, to[2] + (at[2] - from[2]) * 0.72];
    }
    let foot = ["Foot", "Toe"].iter().any(|part| name.starts_with(part));
    let high = if foot { 0.62 } else { head_his[1] / head[1] };
    [at[0] * 0.86, at[1] * high, at[2] * 0.86]
}

/// the words of a shape that say where its draw commands are and how long, where they are, and its bones
struct Drawn {
    words: u32,
    list: u32,
    stride: u32,
    vertices: u32,
    bones: Vec<u32>,
    corners: Vec<usize>,
}

fn follow(system: &mut System, at: u32) -> u32 {
    let to = system.memory.read32(at);
    if to == 0 { 0 } else { at.wrapping_add(to) }
}

fn mapped(system: &System, at: u32) -> bool {
    at & 3 == 0 && system.memory.mapping_at(at).is_some()
}

const LONG: u32 = 0x70;

fn drawn(system: &mut System, shape: u32) -> Option<Drawn> {
    let first = |system: &mut System, at: u32| {
        let list = follow(system, at);
        follow(system, list)
    };
    let group = first(system, shape + 0x30);
    let (many, list) = (system.memory.read32(group), follow(system, group + 4));
    let bones = (0..many.min(20)).map(|i| system.memory.read32(list + 4 * i)).collect();
    let set = first(system, group + 0x10);
    let stream = first(system, set + 4);
    mapped(system, stream).then_some(())?;
    let (kind, length, indices) = (system.memory.read32(stream), system.memory.read32(stream + 8), follow(system, stream + 12));
    let words = (4..11).map(|i| stream + 4 * i).find(|&at| {
        let to = system.memory.read32(at);
        system.memory.read32(at + 4) == LONG && to != 0 && mapped(system, to) && system.memory.read32(to + 4) == 0x000F_0227
    })?;
    let buffer = first(system, shape + 0x3C);
    let corners = match kind {
        0x1401 => (0..length).map(|i| system.memory.read8(indices + i) as usize).collect(),
        0x1403 => (0..length / 2).map(|i| system.memory.read16(indices + 2 * i) as usize).collect(),
        _ => return None,
    };
    Some(Drawn { words, list: system.memory.read32(words), stride: system.memory.read32(buffer + 0x24), vertices: follow(system, buffer + 0x18), bones, corners })
}

/// clothes in the game's memory
#[derive(Default, Clone)]
struct Room {
    at: u32,
    paddr: u32,
    size: u32,
}

/// what Mario wears of Odyssey's
#[derive(Default)]
pub(crate) struct Dress {
    /// the outfit's name, once its files are read
    pub(crate) suit: Option<(String, Option<Suit>)>,
    comes: Option<(String, std::thread::JoinHandle<Option<Suit>>)>,
    rooms: [Room; 3],
    /// the commands as the game has them: the words' place, where, and what the words say now
    on: Vec<(u32, u32, u32)>,
    /// for which model
    of: u32,
    failed: u32,
}

impl Dress {
    /// he should wear that one, or his own
    pub(crate) fn frame(&mut self, system: &mut System, name: Option<&str>) {
        if self.suit.as_ref().map(|(name, _)| name.as_str()) != name && self.comes.is_none() {
            self.off(system);
            self.suit = None;
            system.odyssey.new_hat();
            if let (Some(name), Some(objects)) = (name, system.odyssey.folder()) {
                let own = name.to_string();
                let work = std::thread::Builder::new().name("outfit".into()).stack_size(1 << 20).spawn(move || Suit::open(&objects, &own));
                self.comes = work.ok().map(|work| (name.to_string(), work));
            }
        }
        if self.comes.as_ref().is_some_and(|(_, work)| work.is_finished() || system.wardrobe.tries.is_some()) {
            if let Some((name, work)) = self.comes.take() {
                let suit = work.join().ok().flatten();
                if suit.is_none() {
                    log::warn!("outfit: {name} can't be read from Odyssey's files");
                }
                (self.suit, self.failed) = (Some((name, suit)), 0);
                system.odyssey.new_hat();
            }
        }
        let Some(resource) = crate::odyssey::worn(system) else { return };
        if self.on.iter().any(|(words, _, says)| !mapped(system, *words) || system.memory.read32(*words) != *says) {
            // another level, another model
            self.on.clear();
        }
        if self.of != resource {
            (self.of, self.failed) = (resource, 0);
            self.off(system);
        }
        let Some((_, Some(suit))) = &self.suit else { return };
        if !self.on.is_empty() || self.failed == resource {
            return;
        }
        let suit: *const Suit = suit;
        // SAFETY: `puts` changes only the rooms and `on`, never the suit
        let done = self.puts(system, resource, unsafe { &*suit });
        if done.is_none() {
            log::info!("outfit: this model stays as it is");
            self.off(system);
            self.failed = resource;
        }
    }

    pub(crate) fn hat(&self) -> Option<&Model> {
        self.suit.as_ref()?.1.as_ref()?.hat.as_ref()
    }

    fn off(&mut self, system: &mut System) {
        for (words, list, says) in self.on.drain(..) {
            if mapped(system, words) && system.memory.read32(words) == says {
                system.memory.write32(words, list);
                system.memory.write32(words + 4, LONG);
            }
        }
    }

    fn puts(&mut self, system: &mut System, resource: u32, suit: &Suit) -> Option<()> {
        let name = follow(system, resource + 0xC);
        if !["Mario", "MarioBoomerang", "MarioMini"].contains(&system.memory.read_cstring(name, 24).as_str()) {
            return None;
        }
        let own = crate::cappy::joints_of(system, resource)?;
        let head = own.iter().position(|joint| joint.name == "Head")? as u32;
        let (_, body, cloth) = crate::cappy::part(system, resource, "MarioBody")?;
        let drawn_body = drawn(system, body)?;
        if drawn_body.stride != 40 {
            return None;
        }
        // his face is of the same shape as his clothes, and all of it hangs on his head
        let on_head: Vec<bool> = (0..drawn_body.corners.iter().max()? + 1).map(|i| {
            let at = drawn_body.vertices + 40 * i as u32 + 36;
            (0..2).any(|k| system.memory.read8(at + 2 + k) > 55 && drawn_body.bones.get(system.memory.read8(at + k) as usize) == Some(&head))
        }).collect();
        let face: Vec<usize> = drawn_body.corners.chunks_exact(3).filter(|three| three.iter().all(|&i| on_head[i])).flatten().copied().collect();
        self.sews(system, 0, &suit.body, suit, &own, &drawn_body, cloth, &face)?;
        if let Some(cap) = &suit.cap {
            let (_, shape, stuff) = crate::cappy::part(system, resource, "MarioCapHead")?;
            let caps = crate::cappy::caps(system, shape)?;
            let gone: std::collections::HashSet<[usize; 3]> = caps.into_iter().collect();
            let drawn_cap = drawn(system, shape)?;
            let rest: Vec<usize> = drawn_cap.corners.chunks_exact(3).filter(|three| !gone.contains(&[three[0], three[1], three[2]])).flatten().copied().collect();
            self.sews(system, 1, cap, suit, &own, &drawn_cap, stuff, &rest)?;
        }
        if let (Some(hair), Some((_, shape, stuff))) = (&suit.hair, crate::cappy::part(system, resource, "MarioHairHead")) {
            let drawn_hair = drawn(system, shape)?;
            self.sews(system, 2, hair, suit, &own, &drawn_hair, stuff, &[])?;
        }
        Some(())
    }

    /// a shape gets other corners, and keeps some of its own triangles
    #[allow(clippy::too_many_arguments)]
    fn sews(&mut self, system: &mut System, which: usize, layer: &Layer, suit: &Suit, own: &[Joint], drawn: &Drawn, material: u32, keeps: &[usize]) -> Option<()> {
        let texture = crate::cappy::texture(system, material)?;
        let (theirs, his) = (crate::smo::spots(&suit.joints), crate::smo::spots(own));
        // small Mario: the same head on half a body
        let small = his.iter().zip(own).any(|(at, joint)| joint.name == "Head" && at[1] < 70.0);
        let arm = suit.joints.iter().position(|joint| joint.name == "ArmL1")?;
        let lower = his[onto(&suit.joints, own, arm)][1] - theirs[arm][1];
        // each of Odyssey's bones: his, its place among the shape's, and how far off his is
        let to: Vec<(u8, V)> = (0..suit.joints.len()).map(|i| {
            let mut at = onto(&suit.joints, own, i);
            while !drawn.bones.contains(&(at as u32)) {
                let Some(parent) = own[at].parent else { break };
                at = parent;
            }
            let place = drawn.bones.iter().position(|&bone| bone == at as u32).unwrap_or(0) as u8;
            let name = suit.joints[i].name.as_str();
            let off = if ["Arm", "Hand", "Shoulder", "Head"].iter().any(|part| name.starts_with(part)) && !name.starts_with("Shoulder") {
                let whole = suit.joints[i].name.trim_end_matches("Sub");
                let from = suit.joints.iter().position(|joint| joint.name == whole).unwrap_or(i);
                let mine = his[onto(&suit.joints, own, from)];
                [0, 1, 2].map(|k| mine[k] - theirs[from][k])
            } else if name == "Spine2" || name.starts_with("Shoulder") {
                [0.0, lower, 0.0]
            } else {
                [0.0; 3]
            };
            (place, off)
        }).collect();
        let stride = drawn.stride as usize;
        let mut corners = Vec::with_capacity(layer.corners.len() * stride);
        for stitch in &layer.corners {
            let mut at = [0.0f32; 3];
            let mut share: Vec<(u8, f32)> = Vec::new();
            for &(joint, much) in &stitch.holds {
                let (place, off) = to[joint];
                let to = if small { shrunk(&suit.joints, &theirs, own, &his, joint, stitch.at) } else { [0, 1, 2].map(|k| stitch.at[k] + off[k]) };
                at = [0, 1, 2].map(|k| at[k] + to[k] * much);
                match share.iter_mut().find(|one| one.0 == place) {
                    Some(one) => one.1 += much,
                    None => share.push((place, much)),
                }
            }
            for v in at.iter().chain(&stitch.up).chain(&stitch.uv) {
                corners.extend_from_slice(&v.to_le_bytes());
            }
            corners.extend_from_slice(&[255; 4]);
            if stride == 40 {
                share.sort_by(|a, b| b.1.total_cmp(&a.1));
                let (one, two) = (share[0], share.get(1).copied().unwrap_or((share[0].0, 0.0)));
                let first = (one.1 / (one.1 + two.1) * 100.0).round() as u8;
                corners.extend_from_slice(&[one.0, two.0, first, 100 - first]);
            }
        }
        let list: Vec<u8> = keeps.iter().chain(layer.triangles.iter().flatten()).flat_map(|&i| (i as u16).to_le_bytes()).collect();
        // commands, triangles, corners, picture
        let triangles = 0x400;
        let points = (triangles + list.len() as u32).next_multiple_of(16);
        let picture = (points + corners.len() as u32).next_multiple_of(128);
        let size = (picture + layer.picture.len() as u32).next_multiple_of(0x1000);
        let room = &mut self.rooms[which];
        if room.at == 0 || room.size < size || !mapped(system, room.at) || system.memory.read32(room.at) != MAGIC {
            let block = system.memory.phys.allocate_top(MemoryRegion::System, size)?;
            *room = Room { at: system.kernel.linear_base + (block.addr - FCRAM_PADDR), paddr: block.addr, size };
            system.memory.map(room.at, block.addr, size, Permission::RW, MemoryState::Continuous);
        }
        let (room, gpu) = (room.clone(), room.paddr - crate::cappy::VERTEX_BASE);
        system.memory.write_bytes(room.at + triangles, &list);
        system.memory.write_bytes(room.at + points, &corners);
        system.memory.write_bytes(room.at + picture, &layer.picture);
        let look = |[kind, border, extent, wrap, detail, address]: [u32; 6]| [border, 0x804F_0081, extent, wrap, detail, address, kind, 0x000F_008E];
        let own_list: Vec<u32> = (0..LONG / 4).map(|i| system.memory.read32(drawn.list + 4 * i)).collect();
        let draws = |from: u32, many: usize| {
            let mut list = own_list.clone();
            (list[0], list[2]) = ((gpu + triangles + from) | 1 << 31, many as u32);
            list
        };
        let mut commands = Vec::new();
        if !keeps.is_empty() {
            commands.extend(draws(0, keeps.len()));
        }
        commands.extend(look([3, 0, (layer.side as u32) << 16 | layer.side as u32, 0x2206, 0, (room.paddr + picture) >> 3]));
        commands.extend([gpu + points, 0x000F_0203]);
        commands.extend(draws(keeps.len() as u32 * 2, layer.triangles.len() * 3));
        commands.extend(look(texture));
        while commands.len() % 4 != 0 {
            commands.extend([0, 0x0000_0080]);
        }
        for (i, word) in commands.iter().enumerate() {
            system.memory.write32(room.at + 16 + 4 * i as u32, *word);
        }
        system.memory.write32(room.at, MAGIC);
        self.on.push((drawn.words, drawn.list, room.at + 16));
        system.memory.write32(drawn.words, room.at + 16);
        system.memory.write32(drawn.words + 4, commands.len() as u32 * 4);
        log::info!("outfit: {} corners sewn on, {} of his own triangles stay, {} KB", layer.corners.len(), keeps.len() / 3, size >> 10);
        Some(())
    }
}
