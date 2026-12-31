//! Super Mario 3D Land: pieces of a level that were never in the game. What one looks like goes into a model file and what
//! one stands on into a collision file, both the way the game reads its own. The materials come from one of the game's
//! simple models, out of the player's copy; shapes, colours and pictures are ours.
use std::f32::consts::TAU;

pub type V = [f32; 3];

pub fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn times(a: V, by: f32) -> V {
    a.map(|v| v * by)
}
pub fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn unit(a: V) -> V {
    times(a, 1.0 / dot(a, a).sqrt().max(1e-9))
}

#[derive(Debug, Clone, Copy)]
pub struct Corner {
    pub at: V,
    pub up: V,
    pub uv: [f32; 2],
    pub tint: [f32; 3],
}

/// a piece: triangles to see (each three corners) and triangles to touch
#[derive(Debug, Clone, Default)]
pub struct Piece {
    pub seen: Vec<[Corner; 3]>,
    pub felt: Vec<[V; 3]>,
}

impl Piece {
    pub fn tri(&mut self, three: [Corner; 3], solid: bool) {
        self.seen.push(three);
        if solid {
            self.felt.push(three.map(|corner| corner.at));
        }
    }

    /// four corners around, seen from where they go counterclockwise; the picture is `scale` wide
    pub fn quad(&mut self, at: [V; 4], scale: f32, tints: [[f32; 3]; 4], solid: bool) {
        let up = unit(cross(sub(at[1], at[0]), sub(at[2], at[0])));
        let corners = [0, 1, 2, 3].map(|i| Corner { at: at[i], up, uv: laid(at[i], up, scale), tint: tints[i] });
        self.tri([corners[0], corners[1], corners[2]], solid);
        self.tri([corners[0], corners[2], corners[3]], solid);
    }

    /// a box from its lowest corner to its highest, its sides darker towards the bottom. No bottom unless it's one to jump against
    pub fn cube(&mut self, low: V, high: V, scale: f32, top: [f32; 3], side: [f32; 3], bottom: bool) {
        let ([a, b, c], [x, y, z]) = (low, high);
        let dark = side.map(|v| v * 0.62);
        self.quad([[a, y, z], [x, y, z], [x, y, c], [a, y, c]], scale, [top; 4], true);
        for four in [[[a, b, z], [x, b, z], [x, y, z], [a, y, z]], [[x, b, z], [x, b, c], [x, y, c], [x, y, z]], [[x, b, c], [a, b, c], [a, y, c], [x, y, c]], [[a, b, c], [a, b, z], [a, y, z], [a, y, c]]] {
            self.quad(four, scale, [dark, dark, side, side], true);
        }
        if bottom {
            self.quad([[a, b, c], [x, b, c], [x, b, z], [a, b, z]], scale, [dark; 4], true);
        }
    }

    /// a round column or cone between two rings: middle, how wide, and what's above in tints
    #[allow(clippy::too_many_arguments)]
    pub fn ring(&mut self, low: V, wide_low: f32, high: V, wide_high: f32, sides: u32, scale: f32, tints: [[f32; 3]; 2], solid: bool) {
        let spot = |middle: V, wide: f32, i: u32| {
            let (s, c) = (TAU * i as f32 / sides as f32).sin_cos();
            [middle[0] + s * wide, middle[1], middle[2] + c * wide]
        };
        let around = (TAU * wide_low.max(wide_high) / scale).round().max(1.0);
        let tall = dot(sub(high, low), sub(high, low)).sqrt() / scale;
        for i in 0..sides {
            let at = [spot(low, wide_low, i), spot(low, wide_low, i + 1), spot(high, wide_high, i + 1), spot(high, wide_high, i)];
            let corner = |k: usize, j: u32, v: f32, tint: [f32; 3]| {
                let (s, c) = (TAU * j as f32 / sides as f32).sin_cos();
                let lean = (wide_low - wide_high) / (high[1] - low[1]).abs().max(1.0);
                Corner { at: at[k], up: unit([s, lean, c]), uv: [around * j as f32 / sides as f32, v], tint }
            };
            let four = [corner(0, i, 0.0, tints[0]), corner(1, i + 1, 0.0, tints[0]), corner(2, i + 1, tall, tints[1]), corner(3, i, tall, tints[1])];
            if wide_low > 0.0 {
                self.tri([four[0], four[1], four[2]], solid);
            }
            if wide_high > 0.0 {
                self.tri([four[0], four[2], four[3]], solid);
            }
        }
    }

    /// a wall around everything that's felt only from inside, and never seen
    pub fn fence(&mut self, wide: f32, low: f32, high: f32) {
        let spot = |i: u32, y: f32| {
            let (s, c) = (TAU * i as f32 / 32.0).sin_cos();
            [s * wide, y, c * wide]
        };
        for i in 0..32 {
            let four = [spot(i + 1, low), spot(i, low), spot(i, high), spot(i + 1, high)];
            self.felt.extend([[four[0], four[1], four[2]], [four[0], four[2], four[3]]]);
        }
    }

    /// a round lid
    pub fn lid(&mut self, middle: V, wide: f32, sides: u32, scale: f32, tint: [f32; 3], solid: bool) {
        for i in 0..sides {
            let spot = |j: u32| {
                let (s, c) = (TAU * j as f32 / sides as f32).sin_cos();
                [middle[0] + s * wide, middle[1], middle[2] + c * wide]
            };
            let corner = |at: V| Corner { at, up: [0.0, 1.0, 0.0], uv: laid(at, [0.0, 1.0, 0.0], scale), tint };
            self.tri([corner(middle), corner(spot(i)), corner(spot(i + 1))], solid);
        }
    }

    /// ground over a field of `cells` squares, by how high it is there (None: a hole) and its tint
    pub fn field(&mut self, low: [f32; 2], cell: f32, cells: [usize; 2], scale: f32, high: &dyn Fn(f32, f32) -> Option<f32>, tint: &dyn Fn(f32, f32, V) -> [f32; 3]) {
        let steep = |x: f32, z: f32| {
            let middle = high(x, z).unwrap_or(0.0);
            let around = |dx: f32, dz: f32| high(x + dx, z + dz).unwrap_or(middle);
            unit([around(-40.0, 0.0) - around(40.0, 0.0), 80.0, around(0.0, -40.0) - around(0.0, 40.0)])
        };
        for i in 0..cells[0] {
            for j in 0..cells[1] {
                let spot = |a: usize, b: usize| (low[0] + cell * (i + a) as f32, low[1] + cell * (j + b) as f32);
                let four = [spot(0, 1), spot(1, 1), spot(1, 0), spot(0, 0)].map(|(x, z)| {
                    high(x, z).map(|y| {
                        let up = steep(x, z);
                        Corner { at: [x, y, z], up, uv: [x / scale, -z / scale], tint: tint(x, z, up) }
                    })
                });
                if let [Some(a), Some(b), Some(c), Some(d)] = four {
                    self.tri([a, b, c], true);
                    self.tri([a, c, d], true);
                }
            }
        }
    }

    pub fn join(&mut self, other: &Piece, turned: f32, by: V) {
        let (s, c) = turned.sin_cos();
        let turn = |v: V| [v[0] * c + v[2] * s, v[1], v[2] * c - v[0] * s];
        self.seen.extend(other.seen.iter().map(|three| three.map(|corner| Corner { at: add(turn(corner.at), by), up: turn(corner.up), ..corner })));
        self.felt.extend(other.felt.iter().map(|three| three.map(|at| add(turn(at), by))));
    }
}

/// where on the picture a spot is, looking along the way it faces
fn laid(at: V, up: V, scale: f32) -> [f32; 2] {
    let [x, y, z] = up.map(f32::abs);
    let (u, v) = if y >= x && y >= z { (at[0], -at[2]) } else if x > z { (at[2], at[1]) } else { (at[0], at[1]) };
    [u / scale, v / scale]
}

fn word(d: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?) as usize)
}
fn put(d: &mut [u8], at: usize, value: usize) {
    d[at..at + 4].copy_from_slice(&(value as u32).to_le_bytes());
}
/// where a pointer points: it says how far from itself
fn to(d: &[u8], at: usize) -> Option<usize> {
    word(d, at).filter(|&by| by != 0).map(|by| at + by)
}

/// a picture's side
pub const SIDE: usize = 128;

/// a model file like that one w/ this piece's triangles and a picture of ours. The old ones stay in it, unused
pub fn model(like: &[u8], piece: &Piece, picture: &dyn Fn(usize, usize) -> [f32; 3]) -> Option<Vec<u8>> {
    model_with(like, piece, SIDE, picture, false)
}

/// w/ a picture that big
pub fn model_with(like: &[u8], piece: &Piece, side: usize, picture: &dyn Fn(usize, usize) -> [f32; 3], sharp: bool) -> Option<Vec<u8>> {
    let mut d = like.to_vec();
    if d.get(..4)? != b"CGFX" {
        return None;
    }
    let first = |d: &[u8], kind: usize| to(d, to(d, 0x20 + 8 * kind)? + 0x1C + 12);
    let (cmdl, txob) = (first(&d, 0)?, first(&d, 1)?);
    let shapes = to(&d, cmdl + 0xC8)?;
    let shape = to(&d, shapes)?;
    let group = to(&d, to(&d, shape + 0x30)?)?;
    let run = to(&d, to(&d, group + 0x10)?)?;
    let stream = to(&d, to(&d, run + 4)?)?;
    let vertices = to(&d, to(&d, shape + 0x3C)?)?;
    if word(&d, vertices)? != 0x4000_0002 || word(&d, vertices + 0x24)? != 36 {
        return None;
    }
    // no colours of its own: what's seen is our tint and picture, in the level's light
    let material = to(&d, to(&d, cmdl + 0xC0)? + 0x1C + 12)?;
    for (which, tint) in [(0, [0.10, 0.09, 0.12]), (3, [0.0; 3]), (4, [0.0; 3]), (5, [1.0; 3])] {
        for (i, value) in tint.into_iter().enumerate() {
            d.get_mut(material + 0x24 + 16 * which + 4 * i..)?.get_mut(..4)?.copy_from_slice(&f32::to_le_bytes(value));
            *d.get_mut(material + 0x24 + 176 + 4 * which + i)? = (value * 255.0) as u8;
        }
    }
    // same corners once
    let mut known = std::collections::HashMap::new();
    let (mut corners, mut order) = (Vec::<u8>::new(), Vec::<u8>::new());
    for corner in piece.seen.iter().flatten() {
        let mut one = Vec::with_capacity(36);
        for v in corner.at.iter().chain(&corner.up).chain(&corner.uv) {
            one.extend(v.to_le_bytes());
        }
        one.extend(corner.tint.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
        one.push(255);
        let next = known.len() as u16;
        let number = *known.entry(one.clone()).or_insert_with(|| {
            corners.extend(&one);
            next
        });
        order.extend(number.to_le_bytes());
    }
    if known.len() > 65_000 {
        return None;
    }
    let mut lay = |bytes: &[u8]| {
        d.resize(d.len().next_multiple_of(128), 0);
        let at = d.len();
        d.extend(bytes);
        at
    };
    let (order_at, corners_at, picture_at) = (lay(&order), lay(&corners), lay(&painted(side, picture)));
    let picture_long = d.len() - picture_at;
    d.resize(d.len().next_multiple_of(128), 0);
    for (at, value) in [(stream, 0x1403), (stream + 8, order.len()), (vertices + 0x14, corners.len())] {
        put(&mut d, at, value);
    }
    put(&mut d, stream + 12, order_at - stream - 12);
    put(&mut d, vertices + 0x18, corners_at - vertices - 0x18);
    // height, width, GL's names for the format, how many sizes, the chip's number for it, then the bytes
    let image = to(&d, txob + 0x38)?;
    for (at, value) in [(txob + 0x18, side), (txob + 0x1C, side), (txob + 0x20, 0x6754), (txob + 0x24, 0x8363), (txob + 0x28, if sharp { 1 } else { SIZES }), (txob + 0x34, 3), (image, side), (image + 4, side), (image + 8, picture_long), (image + 20, 16)] {
        put(&mut d, at, value);
    }
    put(&mut d, image + 12, picture_at - image - 12);
    if sharp {
        // dots stay dots from near: what the chip is told about the picture's edges and between its dots
        let words = [0xFF00_0000u32, 0x809F_0081, 0, 0x2206].map(u32::to_le_bytes).concat();
        let at = d.windows(16).position(|part| part == words)?;
        put(&mut d, at + 12, 0x2204);
    }
    let long = d.len();
    put(&mut d, 12, long);
    let blocks = 0x14 + word(&d, 0x18)?;
    if d.get(blocks..blocks + 4) == Some(b"IMAG") {
        put(&mut d, blocks + 4, long - blocks);
    }
    Some(d)
}

const SIZES: usize = 5;

/// the picture as the 3DS keeps it: RGB565, in blocks of 8, each half size after the last
fn painted(side: usize, picture: &dyn Fn(usize, usize) -> [f32; 3]) -> Vec<u8> {
    let mut now: Vec<Vec<[f32; 3]>> = (0..side).map(|y| (0..side).map(|x| picture(x, y)).collect()).collect();
    let mut out = Vec::new();
    for _ in 0..SIZES {
        let side = now.len();
        for block in 0..side * side / 64 {
            let (bx, by) = (block % (side / 8) * 8, block / (side / 8) * 8);
            for i in 0..64usize {
                let (x, y) = ((i & 1) | (i >> 1 & 2) | (i >> 2 & 4), (i >> 1 & 1) | (i >> 2 & 2) | (i >> 3 & 4));
                let [r, g, b] = now[by + y][bx + x].map(|v| v.clamp(0.0, 1.0));
                out.extend((((r * 31.0 + 0.5) as u16) << 11 | ((g * 63.0 + 0.5) as u16) << 5 | (b * 31.0 + 0.5) as u16).to_le_bytes());
            }
        }
        now = (0..side / 2).map(|y| (0..side / 2).map(|x| [0, 1, 2].map(|c| (now[2 * y][2 * x][c] + now[2 * y + 1][2 * x][c] + now[2 * y][2 * x + 1][c] + now[2 * y + 1][2 * x + 1][c]) / 4.0)).collect()).collect();
    }
    out
}

/// how far under a triangle one still stands on it
const THICK: f32 = 40.0;

/// the collision file for those triangles, all of the same kind
pub fn collision(felt: &[[V; 3]]) -> Option<Vec<u8>> {
    let (mut spots, mut ways) = (Vec::<V>::new(), Vec::<V>::new());
    let mut known = [std::collections::HashMap::new(), std::collections::HashMap::new()];
    let mut number = |which: usize, v: V, all: &mut Vec<V>| -> u16 {
        *known[which].entry(v.map(|v| (v * if which == 0 { 16.0 } else { 16384.0 }).round() as i64)).or_insert_with(|| {
            all.push(v);
            (all.len() - 1) as u16
        })
    };
    let (mut prisms, mut kept) = (Vec::<u8>::new(), Vec::new());
    for &[a, b, c] in felt {
        let up = cross(sub(b, a), sub(c, a));
        if dot(up, up) < 1.0 {
            continue;
        }
        let up = unit(up);
        // the way out over each side, and how far the far side is from the first corner
        let (out_ca, out_ab, out_bc) = (unit(cross(sub(a, c), up)), unit(cross(sub(b, a), up)), unit(cross(sub(c, b), up)));
        prisms.extend(dot(sub(b, a), out_bc).to_le_bytes());
        prisms.extend(number(0, a, &mut spots).to_le_bytes());
        for way in [up, out_ca, out_ab, out_bc] {
            prisms.extend(number(1, way, &mut ways).to_le_bytes());
        }
        prisms.extend(0u16.to_le_bytes());
        kept.push([a, b, c]);
    }
    if kept.is_empty() || kept.len() > 65_000 || spots.len() > 65_000 || ways.len() > 65_000 {
        return None;
    }
    let edge = |far: fn(f32, f32) -> f32, from: f32| [0, 1, 2].map(|k| kept.iter().flatten().fold(from, |v, at| far(v, at[k])));
    let (low, high) = (edge(f32::min, f32::MAX).map(|v| (v - THICK).floor()), edge(f32::max, f32::MIN).map(|v| (v + THICK).ceil()));
    // each way's a power of two, cut into cubes
    let bits = [0, 1, 2].map(|k| ((high[k] - low[k]).max(256.0) as u32).next_power_of_two().trailing_zeros());
    let cube = bits.into_iter().min()?.min(10);
    let mut tree = Tree { felt: &kept, low };
    let across = bits.map(|bits| 1u32 << (bits - cube));
    let mut roots = Vec::new();
    let all: Vec<u16> = (0..kept.len() as u16).collect();
    for z in 0..across[2] {
        for y in 0..across[1] {
            for x in 0..across[0] {
                roots.push(tree.cut([x, y, z].map(|v| (v << cube) as f32), (1u32 << cube) as f32, &all));
            }
        }
    }
    let octree = Tree::written(roots);
    let mut d = vec![0u8; 0x38];
    let spots_at = d.len();
    for v in spots.iter().flatten() {
        d.extend(v.to_le_bytes());
    }
    let ways_at = d.len();
    for v in ways.iter().flatten() {
        d.extend(v.to_le_bytes());
    }
    let prisms_at = d.len();
    d.extend(prisms);
    let octree_at = d.len();
    d.extend(octree);
    for (at, value) in [(0, spots_at), (4, ways_at), (8, prisms_at - 0x10), (12, octree_at), (0x2C, cube as usize), (0x30, (bits[0] - cube) as usize), (0x34, (bits[0] - cube + bits[1] - cube) as usize)] {
        put(&mut d, at, value);
    }
    for (at, value) in [(0x10, THICK), (0x14, low[0]), (0x18, low[1]), (0x1C, low[2])] {
        d[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    for k in 0..3 {
        d[0x20 + 4 * k..0x24 + 4 * k].copy_from_slice(&(!0u32 << bits[k]).to_le_bytes());
    }
    Some(d)
}

enum Cell {
    Cut(Vec<Cell>),
    Whole(Vec<u16>),
}
struct Tree<'a> {
    felt: &'a [[V; 3]],
    low: V,
}
impl Tree<'_> {
    fn cut(&mut self, at: V, side: f32, some: &[u16]) -> Cell {
        let half = side / 2.0;
        let middle = add(add(self.low, at), [half; 3]);
        let some: Vec<u16> = some.iter().copied().filter(|&i| meets(self.felt[usize::from(i)], middle, half + THICK)).collect();
        // a whole land's lists would be longer than the land
        let (few, small) = if self.felt.len() > 800 { (24, 256.0) } else { (12, 128.0) };
        if some.len() <= few || side <= small {
            return Cell::Whole(some);
        }
        Cell::Cut((0..8).map(|i| self.cut(add(at, [i & 1, i >> 1 & 1, i >> 2 & 1].map(|v| v as f32 * half)), half, &some)).collect())
    }

    /// groups of cells first, then the lists they say. Where one is counts from the group that says so
    fn written(roots: Vec<Cell>) -> Vec<u8> {
        let mut groups = vec![(0usize, roots)];
        let (mut out, mut lists) = (Vec::<u8>::new(), Vec::<(usize, usize, Vec<u16>)>::new());
        out.resize(4 * groups[0].1.len(), 0);
        while let Some((start, cells)) = groups.pop() {
            for (i, cell) in cells.into_iter().enumerate() {
                match cell {
                    Cell::Whole(some) => lists.push((start, start + 4 * i, some)),
                    Cell::Cut(inner) => {
                        let at = out.len();
                        out.resize(at + 4 * inner.len(), 0);
                        put(&mut out, start + 4 * i, at - start);
                        groups.push((at, inner));
                    }
                }
            }
        }
        let mut same = std::collections::HashMap::<Vec<u16>, usize>::new();
        out.extend([0, 0]);
        for (start, at, some) in lists {
            let place = *same.entry(some).or_insert_with_key(|some| {
                let place = out.len() - 2;
                for i in some {
                    out.extend((i + 1).to_le_bytes());
                }
                out.extend([0, 0]);
                place
            });
            put(&mut out, at, (place - start) | 0x8000_0000);
        }
        out.resize(out.len().next_multiple_of(4), 0);
        out
    }
}

/// whether a triangle and a cube meet
fn meets(three: [V; 3], middle: V, half: f32) -> bool {
    let [a, b, c] = three.map(|at| sub(at, middle));
    let apart = |way: V| {
        let far = [a, b, c].map(|at| dot(at, way));
        let wide = half * (way[0].abs() + way[1].abs() + way[2].abs());
        far.iter().all(|&v| v > wide) || far.iter().all(|&v| v < -wide)
    };
    let sides = [sub(b, a), sub(c, b), sub(a, c)];
    let along = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    !(along.iter().any(|&way| apart(way)) || apart(cross(sides[0], sides[1])) || sides.iter().any(|&side| along.iter().any(|&way| apart(cross(side, way)))))
}
