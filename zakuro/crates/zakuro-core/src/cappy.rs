//! Cappy for the Odyssey-style movement: Mario's own cap out of the game's memory, w/ eyes, drawn in place of the boomerang
//! while the throw is Cappy's. The boomerang's model stays as it is: only where its draw commands lie and how long they are
//! changes, and both go back when Cappy returns. Mario is bareheaded meanwhile, the game has his hair ready and hidden.

use crate::System;
use crate::memory::{MemoryRegion, MemoryState, Permission};
use zakuro_common::memory_map::FCRAM_PADDR;
use zakuro_cpu::Bus;

/// room for the hat, in the part of memory games don't get
const ROOM: u32 = 0x10000;
/// how big the picture of the one of the player's own Odyssey files is, at its end
const REAL_PICTURE: u32 = 0x4_0000;
const MAGIC: u32 = 0x4341_5059;
/// what the GPU's addresses of vertices count from
pub(crate) const VERTEX_BASE: u32 = 0x1800_0000;
/// from a model's resource to the words saying where the first shape's draw commands lie, and their length
pub(crate) const COMMANDS: u32 = 0x0EA0 - 0x01CC;
pub(crate) const STRIDE: usize = 36;
/// thrown Cappy is a little bigger than the cap on the head
const SIZE: f32 = 1.15;

#[derive(Debug, Clone, Default)]
pub struct Hat {
    /// where the room is, to the game and to the GPU
    at: u32,
    paddr: u32,
    /// the cap's model it was made from
    from: u32,
    list: u32,
    room: u32,
    /// made from Odyssey's files
    real: bool,
    /// what the boomerang's own commands are: the words' place, where, how long
    own: Option<(u32, u32, u32)>,
    /// the parts of the head switched over: cap and hair
    head: Option<(u32, u32)>,
    /// how many corners he has, while a scene hides him
    hidden: u32,
}

#[derive(Clone, Copy)]
struct Vertex {
    at: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    colour: [u8; 4],
}

fn follow(system: &mut System, at: u32) -> u32 {
    let to = system.memory.read32(at);
    if to == 0 { 0 } else { at.wrapping_add(to) }
}

fn float(system: &mut System, at: u32) -> f32 {
    f32::from_bits(system.memory.read32(at))
}

fn mapped(system: &System, at: u32) -> bool {
    at & 3 == 0 && system.memory.mapping_at(at).is_some()
}

/// a model's resource (CMDL) and the list of its parts as the game shows them
pub(crate) fn model(system: &mut System, actor: u32) -> Option<(u32, u32)> {
    let mut at = actor + 0x78;
    for next in [0x1B4, 0] {
        at = system.memory.read32(at).wrapping_add(next);
        mapped(system, at).then_some(())?;
    }
    inside(system, at)
}

/// a model's file and its parts
fn inside(system: &mut System, at: u32) -> Option<(u32, u32)> {
    let (resource, parts) = (system.memory.read32(at + 8), system.memory.read32(at + 0x174));
    let right = mapped(system, resource) && mapped(system, parts) && system.memory.read32(resource + 4) == u32::from_le_bytes(*b"CMDL") && system.memory.read32(parts + 4) == u32::from_le_bytes(*b"SOBJ");
    right.then_some((resource, parts))
}

/// the class of a dark shape behind things; whose it is stands at 0x60
const SHAPE: u32 = 0x3D_64F8;
/// the class of a piece on him: a hand, or the Tanooki suit's tail
const PIECE: u32 = 0x3C_C900;
/// the game's own: a thing goes, a thing is there
const GO: u32 = 0x0027_D250;
const COME: u32 = 0x0027_EA40;

fn call(system: &mut System, function: u32, actor: u32) {
    if let Err(error) = system.call_guest(function, &[actor], 200_000) {
        log::warn!("cappy: {error}");
    }
}

/// the model any of the game's things has
pub(crate) fn of(system: &mut System, actor: u32) -> Option<(u32, u32)> {
    mapped(system, actor).then_some(())?;
    let mut at = actor + 0x28;
    for next in [0, 8, 0] {
        at = system.memory.read32(at).wrapping_add(next);
        mapped(system, at).then_some(())?;
    }
    inside(system, at)
}

/// is it Mario's or Luigi's, by the name of its model?
fn his(system: &mut System, actor: u32) -> bool {
    let Some((resource, _)) = of(system, actor) else { return false };
    let name = follow(system, resource + 0xC);
    mapped(system, name) && [*b"Mari", *b"Luig"].iter().any(|own| (0..4).all(|i| system.memory.read8(name + i) == own[i as usize]))
}

/// every part of the model a player wears out of sight, for this picture. `hidden` keeps which ones were to be seen
pub(crate) fn hide(system: &mut System, actor: u32, hidden: &mut Vec<u32>) {
    let mut all: Vec<(u32, u32)> = model(system, actor).into_iter().collect();
    for one in crate::pipes::actors(system) {
        let class = system.memory.read32(one);
        if class != SHAPE && class != PIECE || system.memory.read16(one + 0x54) != 0 || !his(system, one) {
            continue;
        }
        all.extend(of(system, one));
        // the dark shape shown where something stands before him is a model of its own, one for each suit, and knows the suit
        let owner = system.memory.read32(one + 0x60);
        if class == SHAPE && mapped(system, owner) {
            all.extend(of(system, owner));
            // his hands hang on that one
            let (count, hands) = (system.memory.read32(owner + 0x64).min(8), system.memory.read32(owner + 0x68));
            for at in (0..count).map(|i| hands + 4 * i) {
                if mapped(system, at) {
                    let hand = system.memory.read32(at);
                    // an animation picks one of three shapes for each at every step, so the whole thing goes
                    if mapped(system, hand) && system.memory.read32(hand) == PIECE && system.memory.read8(hand + 0x54) == 0 && system.memory.read32(GO) == 0xE92D_4010 {
                        call(system, GO, hand);
                        if !hidden.contains(&hand) {
                            hidden.push(hand);
                        }
                    }
                }
            }
        }
    }
    for at in all.into_iter().flat_map(|(resource, parts)| (0..system.memory.read32(resource + 0xB4).min(16)).map(move |i| parts + 0x88 * i + 0x24)).collect::<Vec<_>>() {
        if mapped(system, at) && system.memory.read32(at - 0x20) == u32::from_le_bytes(*b"SOBJ") && system.memory.read8(at) == 1 {
            system.memory.write8(at, 0);
            if !hidden.contains(&at) {
                hidden.push(at);
            }
        }
    }
}

/// a shadow is a thing of its own: a dark shape reaching down from what throws it
const SHADE: u32 = 0x003D_6C48;

/// the shadows of whatever is that near to a place
pub(crate) fn shades(system: &mut System, at: [f32; 3], near: f32) -> Vec<u32> {
    let all: Vec<u32> = crate::pipes::actors(system).into_iter().filter(|&one| system.memory.read32(one) == SHADE).collect();
    all.into_iter().filter(|&one| crate::pipes::place(system, one).is_some_and(|own| (own[0] - at[0]).hypot(own[2] - at[2]) < near && (own[1] - at[1]).abs() < 220.0)).collect()
}

/// these out of sight
pub(crate) fn dims(system: &mut System, shades: &[u32], hidden: &mut Vec<u32>) {
    for (resource, parts) in shades.iter().filter_map(|&one| of(system, one)).collect::<Vec<_>>() {
        for at in (0..system.memory.read32(resource + 0xB4).min(16)).map(|i| parts + 0x88 * i + 0x24) {
            if mapped(system, at) && system.memory.read32(at - 0x20) == u32::from_le_bytes(*b"SOBJ") && system.memory.read8(at) == 1 {
                system.memory.write8(at, 0);
                if !hidden.contains(&at) {
                    hidden.push(at);
                }
            }
        }
    }
}

/// and back
pub(crate) fn show_again(system: &mut System, hidden: &mut Vec<u32>) {
    for at in hidden.drain(..) {
        if !mapped(system, at) {
            continue;
        }
        if system.memory.read32(at) == PIECE {
            if system.memory.read8(at + 0x54) == 1 && system.memory.read32(COME) == 0xE92D_4010 {
                call(system, COME, at);
            }
        } else if system.memory.read32(at - 0x20) == u32::from_le_bytes(*b"SOBJ") {
            system.memory.write8(at, 1);
        }
    }
}

/// the joints of the model a player wears, by name: turned and placed against the one each hangs on
pub fn joints(system: &mut System, actor: u32) -> Option<Vec<crate::smo::Joint>> {
    let (resource, _) = model(system, actor)?;
    joints_of(system, resource)
}

/// the joints in a model's file
pub(crate) fn joints_of(system: &mut System, resource: u32) -> Option<Vec<crate::smo::Joint>> {
    let skeleton = (0xB0..0x100).step_by(4).find_map(|at| {
        let at = follow(system, resource + at);
        let right = at != 0 && mapped(system, at) && system.memory.read32(at + 4) == u32::from_le_bytes(*b"SOBJ") && system.memory.read32(at) & 0x0200_0000 != 0;
        right.then_some(at)
    })?;
    let list = follow(system, skeleton + 0x1C);
    let count = system.memory.read32(list + 8);
    let mut joints: Vec<(u32, crate::smo::Joint)> = (0..count.min(64))
        .map(|i| {
            let node = list + 0x1C + 16 * i;
            let (name, bone) = (follow(system, node + 8), follow(system, node + 12));
            let name: String = (0..32).map(|i| system.memory.read8(name + i)).take_while(|&c| c != 0).map(char::from).collect();
            let three = |system: &mut System, at: u32| [0, 4, 8].map(|k| float(system, bone + at + k));
            let parent = usize::try_from(system.memory.read32(bone + 12) as i32).ok();
            let joint = crate::smo::Joint { name, parent, turn: crate::smo::from_angles(three(system, 0x2C)), place: three(system, 0x38) };
            (system.memory.read32(bone + 8), joint)
        })
        .collect();
    joints.sort_by_key(|(index, _)| *index);
    let right = joints.iter().enumerate().all(|(i, (index, joint))| *index == i as u32 && joint.parent.is_none_or(|parent| parent < i));
    right.then(|| joints.into_iter().map(|(_, joint)| joint).collect())
}

/// the parts of the head by their materials: what's under each name, by its place in the list
pub(crate) fn part(system: &mut System, resource: u32, material: &str) -> Option<(u32, u32, u32)> {
    let materials = follow(system, resource + 0xC0);
    let (count, meshes) = (system.memory.read32(resource + 0xB4), follow(system, resource + 0xB8));
    for i in 0..count.min(16) {
        let mesh = follow(system, meshes + 4 * i);
        let (shape, index) = (system.memory.read32(mesh + 0x18), system.memory.read32(mesh + 0x1C));
        let entry = materials + 0x1C + 16 * index;
        let name = follow(system, entry + 8);
        if system.memory.read_cstring(name, 32) == material {
            let shapes = follow(system, resource + 0xC8);
            return Some((i, follow(system, shapes + 4 * shape), follow(system, entry + 12)));
        }
    }
    None
}

/// the cap's triangles, without the head under it
pub(crate) fn caps(system: &mut System, shape: u32) -> Option<Vec<[usize; 3]>> {
    cap(system, shape).map(|(_, triangles)| triangles)
}

/// the cap alone, without the head under it: vertices and triangles
fn cap(system: &mut System, shape: u32) -> Option<(Vec<Vertex>, Vec<[usize; 3]>)> {
    let first = |system: &mut System, at: u32| {
        let list = follow(system, at);
        follow(system, list)
    };
    let group = first(system, shape + 0x30);
    let set = first(system, group + 0x10);
    let stream = first(system, set + 4);
    let (kind, length, indices) = (system.memory.read32(stream), system.memory.read32(stream + 8), follow(system, stream + 12));
    let buffer = first(system, shape + 0x3C);
    let (size, data, stride) = (system.memory.read32(buffer + 0x14), follow(system, buffer + 0x18), system.memory.read32(buffer + 0x24));
    if stride as usize != STRIDE || size > 0x8000 || length > 0x4000 || !mapped(system, data) {
        return None;
    }
    let vertices: Vec<Vertex> = (0..size / stride)
        .map(|i| {
            let at = data + i * stride;
            let mut f = [0.0; 8];
            for (k, v) in f.iter_mut().enumerate() {
                *v = float(system, at + 4 * k as u32);
            }
            Vertex { at: [f[0], f[1], f[2]], normal: [f[3], f[4], f[5]], uv: [f[6], f[7]], colour: system.memory.read32(at + 32).to_le_bytes() }
        })
        .collect();
    let indices: Vec<usize> = match kind {
        0x1401 => (0..length).map(|i| system.memory.read8(indices + i) as usize).collect(),
        0x1403 => (0..length / 2).map(|i| system.memory.read16(indices + 2 * i) as usize).collect(),
        _ => return None,
    };
    if indices.iter().any(|&i| i >= vertices.len()) {
        return None;
    }
    // what hangs together belongs together: join corners that meet, keep the piece that reaches highest
    let mut piece: Vec<usize> = (0..vertices.len()).collect();
    fn root(piece: &mut [usize], mut i: usize) -> usize {
        while piece[i] != i {
            piece[i] = piece[piece[i]];
            i = piece[i];
        }
        i
    }
    for i in 0..vertices.len() {
        if let Some(same) = (0..i).find(|&j| vertices[j].at == vertices[i].at) {
            let (a, b) = (root(&mut piece, i), root(&mut piece, same));
            piece[a] = b;
        }
    }
    for t in indices.chunks_exact(3) {
        for k in 1..3 {
            let (a, b) = (root(&mut piece, t[0]), root(&mut piece, t[k]));
            piece[a] = b;
        }
    }
    let highest = indices.iter().copied().max_by(|&a, &b| vertices[a].at[1].total_cmp(&vertices[b].at[1]))?;
    let highest = root(&mut piece, highest);
    let triangles = indices.chunks_exact(3).filter(|t| root(&mut piece, t[0]) == highest).map(|t| [t[0], t[1], t[2]]).collect();
    Some((vertices, triangles))
}

/// how far front the cap is at a place seen from the front
fn front(vertices: &[Vertex], triangles: &[[usize; 3]], x: f32, y: f32) -> Option<f32> {
    let mut best: Option<f32> = None;
    for t in triangles {
        let [a, b, c] = t.map(|i| vertices[i].at);
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
        if area <= 1e-6 {
            continue;
        }
        let u = ((x - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (y - a[1])) / area;
        let v = ((b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1])) / area;
        if u < 0.0 || v < 0.0 || u + v > 1.0 {
            continue;
        }
        let z = a[2] + u * (b[2] - a[2]) + v * (c[2] - a[2]);
        best = Some(best.map_or(z, |best| best.max(z)));
    }
    best
}

fn unit(v: [f32; 3]) -> [f32; 3] {
    let long = v.iter().map(|c| c * c).sum::<f32>().sqrt().max(1e-6);
    v.map(|c| c / long)
}

/// Cappy's eyes, eggs that sit in the cap left and right of the emblem
fn eyes(vertices: &mut Vec<Vertex>, triangles: &mut Vec<[usize; 3]>) -> Option<()> {
    const EGG: [f32; 3] = [5.4, 7.6, 3.2];
    const AROUND: usize = 18;
    let lowest = triangles.iter().flatten().map(|&i| vertices[i].at[1]).fold(f32::MAX, f32::min);
    // Luigi's cap sits higher, and the white in his cap's texture is elsewhere
    let (height, white) = if lowest > 110.0 { (142.0, [0.809, 0.816]) } else { (133.5, [0.668, 0.824]) };
    let cap = triangles.clone();
    for side in [-1.0f32, 1.0] {
        let x = 15.5 * side;
        let look = |x: f32, y: f32| front(vertices, &cap, x, y);
        let z = look(x, height)?;
        let across = (look(x + 2.5, height)? - look(x - 2.5, height)?) / 5.0;
        let up = (look(x, height + 2.5)? - look(x, height - 2.5)?) / 5.0;
        let n = unit([-across, -up * 0.6, 1.0]);
        let r = unit([n[2], 0.0, -n[0]]);
        let u = [n[1] * r[2] - n[2] * r[1], n[2] * r[0] - n[0] * r[2], n[0] * r[1] - n[1] * r[0]];
        // round patches on the egg: middle and size in its own circle, how far off it, rings, colour
        let patches = [
            ([0.0, 0.0], [1.0, 1.0], 0.0, 3, 255),
            ([-0.22 * side, -0.05], [0.55, 0.62], 0.35, 2, 14),
            ([-0.22 * side + 0.16, 0.24], [0.17, 0.17], 0.6, 1, 255),
        ];
        for (middle, size, off, rings, shade) in patches {
            let start = vertices.len();
            for ring in 0..=rings {
                for i in 0..if ring == 0 { 1 } else { AROUND } {
                    let (sin, cos) = (std::f32::consts::TAU * i as f32 / AROUND as f32).sin_cos();
                    let part = ring as f32 / rings as f32;
                    let (a, b) = (middle[0] + size[0] * part * cos, middle[1] + size[1] * part * sin);
                    let deep = (1.0 - a * a - b * b).max(0.0).sqrt();
                    let from = [a * EGG[0], b * EGG[1], deep * EGG[2] + off];
                    let place = [x, height, z - 0.8];
                    vertices.push(Vertex {
                        at: std::array::from_fn(|k| place[k] + r[k] * from[0] + u[k] * from[1] + n[k] * from[2]),
                        normal: unit(std::array::from_fn(|k| r[k] * a + u[k] * b + n[k] * deep.max(0.2))),
                        uv: white,
                        colour: [shade, shade, shade, 255],
                    });
                }
            }
            for i in 0..AROUND {
                let next = (i + 1) % AROUND;
                triangles.push([start, start + 1 + i, start + 1 + next]);
                for ring in 1..rings {
                    let (inner, outer) = (start + 1 + (ring - 1) * AROUND, start + 1 + ring * AROUND);
                    triangles.push([inner + i, outer + i, outer + next]);
                    triangles.push([inner + i, outer + next, inner + next]);
                }
            }
        }
    }
    Some(())
}

/// the texture's registers from a material's own commands: its kind, then border, size, wrapping, detail and address
pub(crate) fn texture(system: &mut System, material: u32) -> Option<[u32; 6]> {
    for at in (material..material + 0x4E0).step_by(4) {
        if system.memory.read32(at) == 0x000F_008E && system.memory.read32(at + 8) == 0x804F_0081 {
            return Some([-4i32, 4, 12, 16, 20, 24].map(|o| system.memory.read32(at.wrapping_add_signed(o))));
        }
    }
    None
}

/// the pictures of Mario's cloth, where and how long: his eyes' are flat, and what isn't his plain or small self stays
pub(crate) fn pictures(system: &mut System, actor: u32) -> Vec<(u32, usize)> {
    let mut found = Vec::new();
    let Some((resource, _)) = model(system, actor) else { return found };
    let name = follow(system, resource + 0xC);
    if name == 0 || !["Mario", "MarioMini", "MarioBoomerang"].contains(&system.memory.read_cstring(name, 24).as_str()) {
        return found;
    }
    let materials = follow(system, resource + 0xC0);
    if !mapped(system, materials) {
        return found;
    }
    for i in 0..system.memory.read32(materials + 8).min(24) {
        let material = follow(system, materials + 0x1C + 16 * i + 12);
        let Some([kind, _, extent, _, _, address]) = (mapped(system, material) && mapped(system, material + 0x4E0)).then(|| texture(system, material)).flatten() else { continue };
        let (mut wide, mut high) = (extent >> 16, extent & 0xFFFF);
        if kind & 0xF != 12 || wide != high || !(32..=256).contains(&wide) {
            continue;
        }
        let mut size = 0;
        while wide.min(high) >= 16 {
            size += wide * high / 2;
            (wide, high) = (wide / 2, high / 2);
        }
        let at = crate::outfit::seen(system, address << 3);
        if mapped(system, at) && mapped(system, at + size - 4) && !found.contains(&(at, size as usize)) {
            found.push((at, size as usize));
        }
    }
    found
}

/// a 565 picture w/ other colors for its cloth
fn dyed(picture: &[u8], colors: &[[f32; 3]; 2]) -> Vec<u8> {
    let one = |pair: &[u8]| {
        let v = u16::from_le_bytes([pair[0], pair[1]]);
        let [r, g, b] = crate::outfit::dyed([f32::from(v >> 11) / 31.0, f32::from(v >> 5 & 63) / 63.0, f32::from(v & 31) / 31.0], colors);
        (((r * 31.0).round() as u16) << 11 | ((g * 63.0).round() as u16) << 5 | (b * 31.0).round() as u16).to_le_bytes()
    };
    picture.chunks_exact(2).flat_map(one).collect()
}

/// a 565 picture w/ its reds turned into the green of Luigi's cap; white, black and the eyes stay
fn greened(picture: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(picture.len());
    for pair in picture.chunks_exact(2) {
        let v = u16::from_le_bytes([pair[0], pair[1]]);
        let (r, g, b) = (f32::from(v >> 11) / 31.0, f32::from(v >> 5 & 63) / 63.0, f32::from(v & 31) / 31.0);
        let red = if r > 0.0 { ((r - g.max(b)) / r * 1.6).clamp(0.0, 1.0) } else { 0.0 };
        let mix = |from: f32, to: f32| (from + (to - from) * red).clamp(0.0, 1.0);
        let (r, g, b) = (mix(r, r * 0.05 + g * 0.8), mix(g, r * 0.74 + g * 0.2), mix(b, r * 0.08 + b * 0.5));
        let v = ((r * 31.0).round() as u16) << 11 | ((g * 63.0).round() as u16) << 5 | (b * 31.0).round() as u16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

/// where the hat's commands say how many corners to draw: after its texture's and vertices' twelve words
const CORNERS: u32 = 4 * (12 + 2);

impl Hat {
    /// he looks another way from the next throw on
    pub(crate) fn changes(&mut self) {
        self.from = 0;
    }

    /// Cappy leaves: he's made if he isn't yet, takes the boomerang's place and leaves Mario's head
    pub fn put_on(&mut self, system: &mut System, actor: u32, real: Option<&crate::smo::Model>) {
        self.take_off(system);
        let Some((resource, parts)) = model(system, actor) else { return };
        let Some((cap_part, shape, material)) = part(system, resource, "MarioCapHead") else { return };
        let Some(thrown) = Some(system.memory.read32(actor + 0xE4)).filter(|&t| mapped(system, t)) else { return };
        let boomerang = system.memory.read32(thrown + 0x13C);
        if !mapped(system, boomerang) || system.memory.read32(boomerang + 4) != u32::from_le_bytes(*b"CMDL") {
            return;
        }
        let words = boomerang + COMMANDS;
        let (list, length) = (system.memory.read32(words), system.memory.read32(words + 4));
        if length != 0x70 || !mapped(system, list) || system.memory.read32(list + 4) != 0x000F_0227 {
            log::warn!("odyssey: the boomerang isn't drawn the way it's known, it stays a boomerang");
            return;
        }
        let made = self.real == real.is_some() && self.at != 0 && self.from == resource && mapped(system, self.at) && system.memory.read32(self.at) == MAGIC;
        if !made && self.make(system, resource, shape, material, list, real).is_none() {
            log::warn!("odyssey: no hat could be made from this model");
            return;
        }
        self.own = Some((words, list, length));
        system.memory.write32(words, self.at + 16);
        system.memory.write32(words + 4, self.list);
        // bareheaded only when the model has the hair for it and wears the cap now
        if let Some((hair, ..)) = part(system, resource, "MarioHairHead") {
            let [cap, hair] = [cap_part, hair].map(|i| parts + 0x88 * i + 0x24);
            if system.memory.read8(cap) == 1 && system.memory.read8(hair) == 0 {
                system.memory.write8(cap, 0);
                system.memory.write8(hair, 1);
                self.head = Some((cap, hair));
            }
        }
    }

    /// Cappy is back, or gone: everything as the game had it
    /// what a saved state has to know about it
    pub(crate) fn words(&self) -> [u32; 12] {
        let (own, head) = (self.own.unwrap_or_default(), self.head.unwrap_or_default());
        [self.at, self.paddr, self.from, self.list, self.room, u32::from(self.real), own.0, own.1, own.2, head.0, head.1, self.hidden]
    }

    pub(crate) fn from_words(w: &[u32; 12]) -> Hat {
        Hat { at: w[0], paddr: w[1], from: w[2], list: w[3], room: w[4], real: w[5] != 0, own: (w[6] != 0).then_some((w[6], w[7], w[8])), head: (w[9] != 0).then_some((w[9], w[10])), hidden: w[11] }
    }

    /// out of sight and on Mario's head for as long as a scene runs
    pub fn away(&mut self, system: &mut System, scene: bool) {
        let Some((words, ..)) = self.own else { return };
        if scene == (self.hidden != 0) || !mapped(system, words) || system.memory.read32(words) != self.at + 16 {
            return;
        }
        let corners = self.at + 16 + CORNERS;
        if scene {
            self.hidden = system.memory.read32(corners);
            system.memory.write32(corners, 0);
        } else {
            system.memory.write32(corners, std::mem::take(&mut self.hidden));
        }
        if let Some((cap, hair)) = self.head {
            if [cap, hair].iter().all(|&at| mapped(system, at) && system.memory.read32(at - 0x20) == u32::from_le_bytes(*b"SOBJ")) {
                system.memory.write8(cap, u8::from(scene));
                system.memory.write8(hair, u8::from(!scene));
            }
        }
    }

    pub fn take_off(&mut self, system: &mut System) {
        self.away(system, false);
        if let Some((words, list, length)) = self.own.take() {
            if mapped(system, words) && system.memory.read32(words) == self.at + 16 {
                system.memory.write32(words, list);
                system.memory.write32(words + 4, length);
            }
        }
        if let Some((cap, hair)) = self.head.take() {
            // the model may be another by now
            let part = |system: &mut System, at: u32| mapped(system, at) && system.memory.read32(at - 0x20) == u32::from_le_bytes(*b"SOBJ");
            if part(system, cap) && part(system, hair) && system.memory.read8(cap) == 0 && system.memory.read8(hair) == 1 {
                system.memory.write8(cap, 1);
                system.memory.write8(hair, 0);
            }
        }
    }

    fn make(&mut self, system: &mut System, resource: u32, shape: u32, material: u32, list: u32, real: Option<&crate::smo::Model>) -> Option<()> {
        let own_colours = system.wardrobe.dressed();
        let (vertices, mut triangles) = cap(system, shape)?;
        let mut vertices = vertices;
        let mut texture = texture(system, material)?;
        let mut size = SIZE;
        let luigi = crate::sounds::luigi(system);
        let own = real.and_then(|model| model.luigi.as_deref()).filter(|_| luigi);
        let (real, green) = (own.or(real), luigi && own.is_none());
        if let Some(model) = real {
            let wide = |all: &mut dyn Iterator<Item = f32>| all.fold(0.0f32, |most, x| most.max(x.abs()));
            // as wide as the cap on this Mario's head
            size *= wide(&mut triangles.iter().flatten().map(|&i| vertices[i].at[0])) / wide(&mut model.corners.iter().map(|c| c.at[0]));
            vertices = model.corners.iter().map(|c| Vertex { at: c.at, normal: c.normal, uv: c.uv, colour: [255; 4] }).collect();
            triangles = model.triangles.clone();
        } else {
            eyes(&mut vertices, &mut triangles);
        }
        // the middle of the cap goes where the boomerang's is
        let used: Vec<[f32; 3]> = triangles.iter().flatten().map(|&i| vertices[i].at).collect();
        let middle: [f32; 3] = std::array::from_fn(|k| {
            let (low, high) = used.iter().fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v[k]), h.max(v[k])));
            (low + high) / 2.0
        });
        // Odyssey's have as much as they need: triangles, corners, picture
        let (corners, points, end, room) = if real.is_some() {
            let points = (0x200 + triangles.len() as u32 * 6).next_multiple_of(16);
            let end = (points + (vertices.len() * STRIDE) as u32).next_multiple_of(128);
            (0x200, points, end, (end + REAL_PICTURE).next_multiple_of(0x1000))
        } else {
            (0x200u32, 0x2000u32, ROOM, ROOM)
        };
        if !(self.room >= room && self.at != 0 && mapped(system, self.at) && system.memory.read32(self.at) == MAGIC) {
            let block = system.memory.phys.allocate_top(MemoryRegion::System, room)?;
            self.room = room;
            self.paddr = block.addr;
            self.at = system.kernel.linear_base + (block.addr - FCRAM_PADDR);
            system.memory.map(self.at, block.addr, room, Permission::RW, MemoryState::Continuous);
        }
        if triangles.len() * 6 > (points - corners) as usize || vertices.len() * STRIDE > (end - points) as usize {
            return None;
        }
        let mut bytes = Vec::with_capacity(vertices.len() * STRIDE);
        for v in &vertices {
            let at: [f32; 3] = std::array::from_fn(|k| (v.at[k] - middle[k]) * size);
            for f in at.iter().chain(&v.normal).chain(&v.uv) {
                bytes.extend_from_slice(&f.to_le_bytes());
            }
            bytes.extend_from_slice(&v.colour);
        }
        system.memory.write_bytes(self.at + points, &bytes);
        let bytes: Vec<u8> = triangles.iter().flatten().flat_map(|&i| (i as u16).to_le_bytes()).collect();
        system.memory.write_bytes(self.at + corners, &bytes);
        if let Some(model) = real {
            let outfit = if own_colours { 0 } else { system.wardrobe.wearing };
            let green = if green { Some(greened(&model.texture)) } else { (outfit > 0 && !luigi).then(|| dyed(&model.texture, &crate::outfit::OUTFITS[outfit].colors)) };
            system.memory.write_bytes(self.at + end, green.as_ref().unwrap_or(&model.texture));
            let (wide, high) = crate::smo::PICTURE;
            // 565, repeating both ways, smooth, no smaller copies
            texture = [3, 0, (wide as u32) << 16 | high as u32, 0x2206, 0, (self.paddr + end) >> 3];
        }
        // the hat's own commands: its texture, its vertices, then the boomerang's w/ the hat's triangles
        let gpu = self.paddr - VERTEX_BASE;
        let [kind, border, extent, wrap, detail, address] = texture;
        let mut commands = vec![border, 0x804F_0081, extent, wrap, detail, address, kind, 0x000F_008E];
        commands.extend([gpu + points, 0x802F_0203, 0x0000_3210, 0x4024_0000]);
        let start = commands.len();
        commands.extend((0..0x70 / 4).map(|i| system.memory.read32(list + 4 * i)));
        commands[start] = (gpu + corners) | 1 << 31;
        commands[start + 2] = triangles.len() as u32 * 3;
        for (i, word) in commands.iter().enumerate() {
            system.memory.write32(self.at + 16 + 4 * i as u32, *word);
        }
        self.list = commands.len() as u32 * 4;
        self.from = resource;
        self.real = real.is_some();
        system.memory.write32(self.at, MAGIC);
        log::info!("odyssey: made Cappy, {} vertices, {} triangles", vertices.len(), triangles.len());
        Some(())
    }
}
/// where the hand that throws is in the world, close to the player at `near`
pub fn hand(system: &mut System, actor: u32, near: [f32; 3]) -> Option<[f32; 3]> {
    let index = joints(system, actor)?.iter().position(|joint| joint.name == "HandR0")? as u32;
    let mut at = actor + 0x78;
    for next in [0x1B4, 0x220, 0x34, 48 * index] {
        at = system.memory.read32(at).wrapping_add(next);
        mapped(system, at).then_some(())?;
    }
    let place = [12, 28, 44].map(|i| float(system, at + i));
    place.iter().zip(near).all(|(a, b)| (a - b).abs() < 300.0).then_some(place)
}
