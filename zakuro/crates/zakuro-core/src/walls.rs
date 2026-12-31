//! Super Mario 3D Land's walls (European build), for the free camera: how far it can stand from Mario before something solid
//! is between them. Every solid thing is a `KCollisionParts` w/ its own KCL (Nintendo's collision format: triangles as a point,
//! the way they face, and three edges), kept in an octree the game sorts them into.

use std::collections::HashMap;

use crate::System;
use crate::memory::MemoryState;
use zakuro_cpu::Bus;

/// the octree's table of functions, in front of its root, and the one an attribute file's object has
const DIRECTOR: u32 = 0x003D_7558;
const ATTRIBUTES: u32 = 0x001E_B7B0;
/// things smaller than this (blocks, coins, enemies) never push the camera
const SMALL: f32 = 420.0;

type V = [f32; 3];

#[derive(Debug, Clone, Copy)]
struct Triangle {
    at: V,
    front: V,
    edges: [V; 3],
    height: f32,
    /// what kind of floor: 1 hurts, 2 is lava
    floor: u32,
}

const LAVA: u32 = 2;

#[derive(Debug, Clone, Default)]
pub struct Walls {
    /// the octree's root, once found, and the triangles by their file's place
    root: u32,
    /// w/ whether it's a large thing
    solids: HashMap<u32, (u32, bool, Vec<Triangle>)>,
}

/// what's solid near a point: how the part it belongs to sees the world, and the triangle
#[derive(Debug, Clone, Default)]
pub struct Around(Vec<([[f32; 4]; 3], Triangle)>);

impl Around {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// the first thing on a line: how much of the way it's at, and which way it faces in the world
    pub fn hit(&self, from: V, along: V) -> Option<(f32, V)> {
        self.first(from, along).map(|(near, front, _)| (near, front))
    }

    /// is lava the first thing on a line?
    pub fn lava(&self, from: V, along: V) -> bool {
        self.first(from, along).is_some_and(|(.., floor)| floor == LAVA)
    }

    /// and how far along that line it is
    pub fn to_lava(&self, from: V, along: V) -> Option<f32> {
        self.first(from, along).filter(|(.., floor)| *floor == LAVA).map(|(near, ..)| near)
    }

    fn first(&self, from: V, along: V) -> Option<(f32, V, u32)> {
        let (mut near, mut front) = (1.0, None);
        for (rows, t) in &self.0 {
            let turned = |v: V| rows.map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2]);
            let (at, way) = (turned(from), turned(along));
            if let Some(on) = t.on(std::array::from_fn(|i| at[i] + rows[i][3]), way, near) {
                near = on;
                let n = t.front;
                let world: V = std::array::from_fn(|c| (0..3).map(|r| rows[r][c] * n[r]).sum());
                let long = dot(world, world).sqrt().max(1e-6);
                front = Some((world.map(|v| v / long), t.floor));
            }
        }
        front.map(|(front, floor)| (near, front, floor))
    }
}

impl Triangle {
    /// how much of a line it leaves, if that's less than `near`
    fn on(&self, at: V, along: V, near: f32) -> Option<f32> {
        let facing = dot(along, self.front);
        if facing >= -1e-3 {
            return None;
        }
        let q: V = std::array::from_fn(|i| at[i] - self.at[i]);
        let way = -dot(q, self.front) / facing;
        if !(0.0..near).contains(&way) {
            return None;
        }
        let q: V = std::array::from_fn(|i| q[i] + along[i] * way);
        (dot(q, self.edges[0]) <= 1.0 && dot(q, self.edges[1]) <= 1.0 && dot(q, self.edges[2]) <= self.height + 1.0).then_some(way)
    }
}

fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn heap(system: &System, at: u32) -> bool {
    at & 3 == 0 && at >= 0x1400_0000 && system.memory.mapping_at(at).is_some_and(|mapping| mapping.state != MemoryState::Free)
}

fn vector(system: &mut System, at: u32) -> V {
    [0, 4, 8].map(|o| f32::from_bits(system.memory.read32(at + o)))
}

impl Walls {
    /// finds the level's walls while he stands on one of them, for when he's in the air later
    pub fn know(&mut self, system: &mut System, collider: u32) {
        self.found(system, collider);
    }

    /// how much of the way from a point along a line is free, 1 for all of it
    /// `collider` is what knows the part Mario stands on, the way into the octree
    pub fn free(&mut self, system: &mut System, collider: u32, from: V, along: V) -> f32 {
        if !self.found(system, collider) {
            return 1.0;
        }
        let mut near = 1.0f32;
        for part in self.parts(system) {
            near = near.min(self.part(system, part, from, along, near));
        }
        near
    }

    /// everything solid within so far of a point, small things too
    pub fn around(&mut self, system: &mut System, collider: u32, at: V, reach: f32) -> Around {
        let mut found = Vec::new();
        if !self.found(system, collider) {
            return Around(found);
        }
        for part in self.parts(system) {
            let Some((file, rows)) = self.solid(system, part) else { continue };
            let own: V = rows.map(|r| r[0] * at[0] + r[1] * at[1] + r[2] * at[2] + r[3]);
            for t in &self.solids[&file].2 {
                let q: V = std::array::from_fn(|i| own[i] - t.at[i]);
                if dot(q, t.front).abs() < reach && dot(q, t.edges[0]) < reach && dot(q, t.edges[1]) < reach && dot(q, t.edges[2]) < t.height + reach {
                    found.push((rows, *t));
                }
            }
        }
        Around(found)
    }

    /// all of the level's solid triangles as they are now: what kind of floor, and the corners. For tests
    pub fn everything(&mut self, system: &mut System) -> Vec<(u32, [V; 3])> {
        let Some((_, ground, _)) = crate::odyssey::player(system) else { return Vec::new() };
        let collider = system.memory.read32(ground - 0x4B0 + 8);
        self.around(system, collider, [0.0; 3], 1e9).0.into_iter().filter_map(|(rows, t)| {
            let cross = |a: V, b: V| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
            let (one, two) = (cross(t.edges[0], t.front), cross(t.edges[1], t.front));
            let to = |way: V| {
                let part = t.height / dot(way, t.edges[2]);
                std::array::from_fn::<f32, 3, _>(|i| t.at[i] + way[i] * part)
            };
            // back into the world: the rows are a turn and one size for all, moved along
            let size = dot([rows[0][0], rows[0][1], rows[0][2]], [rows[0][0], rows[0][1], rows[0][2]]);
            let out = |p: V| -> V {
                let q: V = std::array::from_fn(|i| p[i] - rows[i][3]);
                std::array::from_fn(|c| (0..3).map(|r| rows[r][c] * q[r]).sum::<f32>() / size)
            };
            let corners = [out(t.at), out(to(two)), out(to(one))];
            corners.iter().flatten().all(|v| v.is_finite()).then_some((t.floor, corners))
        }).collect()
    }

    fn parts(&self, system: &mut System) -> Vec<u32> {
        let mut nodes = vec![self.root];
        let (mut seen, mut parts) = (0, Vec::new());
        while let Some(node) = nodes.pop() {
            seen += 1;
            if seen > 4000 {
                break;
            }
            for i in 1..=8 {
                let child = system.memory.read32(node + 4 * i);
                if child != 0 && heap(system, child) {
                    nodes.push(child);
                }
            }
            let list = node + 0x40;
            let mut part = system.memory.read32(list + 4);
            while part != list && heap(system, part) && parts.len() < 3000 {
                parts.push(part);
                part = system.memory.read32(part + 4);
            }
        }
        parts
    }

    fn found(&mut self, system: &mut System, collider: u32) -> bool {
        let root = |system: &mut System, at: u32| heap(system, at.wrapping_sub(0x20)) && heap(system, at) && system.memory.read32(at - 0x20) == DIRECTOR && system.memory.read32(at) == 0;
        if self.root != 0 && root(system, self.root) {
            return true;
        }
        *self = Walls::default();
        // the part he stands on, its list, and up from there
        if !heap(system, collider) {
            return false;
        }
        let part = system.memory.read32(collider + 0x18);
        if !heap(system, part) || system.memory.read32(part + 8) != part {
            return false;
        }
        let list = system.memory.read32(part + 0xC);
        if !heap(system, list) {
            return false;
        }
        let mut node = list - 0x40;
        for _ in 0..32 {
            if !heap(system, node) {
                return false;
            }
            match system.memory.read32(node) {
                0 => break,
                parent => node = parent,
            }
        }
        if !root(system, node) {
            return false;
        }
        self.root = node;
        true
    }

    /// a part's file, read by then, and how it sees the world. None when it isn't there now
    fn solid(&mut self, system: &mut System, part: u32) -> Option<(u32, [[f32; 4]; 3])> {
        let flags = system.memory.read32(part + 0x140);
        if system.memory.read32(part + 8) != part || flags & 0xFF == 0 || flags >> 16 & 0xFF == 0 {
            return None;
        }
        let server = system.memory.read32(part + 0x11C);
        if !heap(system, server) {
            return None;
        }
        let file = system.memory.read32(server);
        if !heap(system, file) {
            return None;
        }
        let triangles = system.memory.read32(file + 8);
        if self.solids.get(&file).is_none_or(|(known, ..)| *known != triangles) {
            let (large, solid) = read_solid(system, server, file).unwrap_or_default();
            self.solids.insert(file, (triangles, large, solid));
        }
        Some((file, std::array::from_fn(|r| std::array::from_fn(|c| f32::from_bits(system.memory.read32(part + 0x74 + 16 * r as u32 + 4 * c as u32))))))
    }

    fn part(&mut self, system: &mut System, part: u32, from: V, along: V, mut near: f32) -> f32 {
        let Some((file, rows)) = self.solid(system, part) else { return near };
        let (_, large, solid) = &self.solids[&file];
        if !large {
            return near;
        }
        // the line as the part sees it
        let turned = |v: V| rows.map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2]);
        let (at, along) = (turned(from), turned(along));
        let at: V = std::array::from_fn(|i| at[i] + rows[i][3]);
        for t in solid {
            near = t.on(at, along, near).unwrap_or(near);
        }
        near
    }
}

/// a file's triangles that are really there: not the ones marked for the camera to see through, and not the walls
/// Mario can't jump off, which is what the invisible ones around a level are
fn read_solid(system: &mut System, server: u32, file: u32) -> Option<(bool, Vec<Triangle>)> {
    let [points, ways, triangles, end] = [0, 4, 8, 12].map(|o| system.memory.read32(file + o));
    if ![points, ways, triangles, end].iter().all(|&at| heap(system, at)) || end <= triangles || end - triangles > 0x8_0000 {
        return None;
    }
    // the attributes: a row for each kind of triangle, after 16 bytes and 12 for each of its columns
    let info = system.memory.read32(server + 4);
    let rows = if heap(system, info) && system.memory.read32(info + 4) == ATTRIBUTES { system.memory.read32(info) } else { 0 };
    let (count, first, size) = if heap(system, rows) && system.memory.read32(rows + 4) == 5 {
        (system.memory.read32(rows), system.memory.read32(rows + 8), system.memory.read32(rows + 12))
    } else {
        (0, 0, 0)
    };
    let mut found = Vec::new();
    let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
    for i in 1..(end - triangles) / 16 {
        let at = triangles + 16 * i;
        let half = |system: &mut System, o: u32| u32::from(system.memory.read16(at + o));
        let kind = half(system, 14);
        let row = if kind < count { system.memory.read32(rows + first + size * kind) } else { 0 };
        let n = half(system, 4);
        let point = vector(system, points + 12 * n);
        for i in 0..3 {
            low[i] = low[i].min(point[i]);
            high[i] = high[i].max(point[i]);
        }
        if row >> 19 & 0x1F != 0 {
            continue;
        }
        let way = |system: &mut System, o: u32| {
            let n = half(system, o);
            vector(system, ways + 12 * n)
        };
        found.push(Triangle {
            at: point,
            front: way(system, 6),
            edges: [way(system, 8), way(system, 10), way(system, 12)],
            height: f32::from_bits(system.memory.read32(at)),
            floor: row >> 7 & 0x3F,
        });
    }
    let large = (0..3).any(|i| high[i] - low[i] > SMALL);
    Some((large, found))
}
