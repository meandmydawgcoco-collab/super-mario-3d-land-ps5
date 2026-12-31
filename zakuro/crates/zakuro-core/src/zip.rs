//! Zippers like Super Mario Odyssey's Lake Kingdom's for Super Mario 3D Land (European build): a nook behind lace cloth. Cappy
//! lands on the tab, the stick pulls it along the teeth, and at their end the cloth folds in and lies there like a drawbridge.
//! How fast it goes, how it stops at a corner, how Mario pops out and how long the cloth takes was measured in Odyssey itself.
use std::path::Path;

use zakuro_cpu::Bus;

use crate::leftovers::Thing;
use crate::odyssey::pointer;
use crate::smo::ROUGH as SIDE;
use crate::solid::{add, dot, sub, times, Corner, Piece, V};
use crate::spark::Step;
use crate::System;

/// the cloth and the tab are Thwomps to the game, like the new bosses' parts
const FLAPS: [&str; 2] = ["ZipFlap", "ZipFlapSmall"];
const SMALL: f32 = 0.62;
const TAB: &str = "ZipTab";
/// a nook: its level, its name, the middle of its front on the ground, and which way that looks, in degrees
pub(crate) struct Nook {
    pub stage: &'static str,
    pub scenario: u8,
    name: &'static str,
    at: V,
    looks: f32,
    size: f32,
}

mod table;
pub(crate) use table::NOOKS;

/// half of its width, how high and how deep it is
const WIDE: f32 = 470.0;
const HIGH: f32 = 1240.0;
const DEEP: f32 = 1190.0;
/// the opening: half as wide, from there to there
const GAP: f32 = 290.0;
const LOW: f32 = 34.0;
const TOP: f32 = 1090.0;
/// where the tab starts and ends over the opening's lower edge, and how far in front it hangs
const START: f32 = 120.0;
const FRONT: f32 = 34.0;
/// what it goes in a step, and how he leaves: out, up
const QUICK: f32 = 80.0;
const OUT: [f32; 2] = [24.0, 33.0];
/// steps until the cloth is down, and how it lies there: flat would be 90 degrees, which the game can't turn it to
const FALLS: u32 = 43;
const LIES: f32 = 86.5;
/// where the game looks for a Thwomp when it judges whether it's in sight
const SEEN: u32 = 0x6C;

pub(crate) fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    NOOKS.iter().map(|nook| (nook.name, "DesertRuinGround")).chain([FLAPS[0], FLAPS[1], TAB].map(|name| (name, crate::knuckle::LIKE)))
}

impl Nook {
    /// out of it, and to the right for who looks at it
    fn axes(&self) -> (V, V) {
        let (sin, cos) = self.looks.to_radians().sin_cos();
        ([sin, 0.0, cos], [cos, 0.0, -sin])
    }

    fn place(&self, at: V) -> V {
        self.there(times(at, self.size))
    }

    /// and not smaller where the nook is
    fn there(&self, [x, y, z]: V) -> V {
        let (out, right) = self.axes();
        add(add(self.at, times(right, x)), add([0.0, y, 0.0], times(out, z)))
    }

    fn flap(&self) -> &'static str {
        FLAPS[usize::from(self.size < 1.0)]
    }

    /// along the teeth: up, across and down again
    fn way(&self) -> [V; 4] {
        {
            let (gap, top, low) = (GAP * self.size, TOP * self.size, LOW * self.size + START);
            [[-gap, low, FRONT], [-gap, top, FRONT], [gap, top, FRONT], [gap, low, FRONT]].map(|at| self.there(at))
        }
    }

    /// for the note of what was made
    pub fn what(&self) -> String {
        format!("{} {:?} {} {}", self.stage, self.at, self.looks, self.size)
    }

    pub fn things(&self) -> Vec<Thing> {
        let thing = |name: &'static str, at: V| Thing { name, at, arg0: None, arg1: None };
        let coins = (0..10).map(|i| thing("Coin", self.place([(i % 5) as f32 * 120.0 - 240.0, 150.0 / self.size + 60.0, -500.0 - (i / 5) as f32 * 300.0])));
        [thing(self.name, [0.0; 3]), thing(self.flap(), self.place([0.0, LOW, 0.0])), thing(TAB, self.way()[0])].into_iter().chain(coins).collect()
    }
}

/// the pictures' places in the one they share: the cloth, stone and metal
const CLOTH: [f32; 4] = [0.004, 0.004, 0.992, 0.742];
const STONE: [f32; 4] = [0.004, 0.754, 0.242, 0.242];
const METAL: [f32; 4] = [0.504, 0.754, 0.242, 0.242];

/// a flat piece in tiles: from a corner, to the right and up
#[allow(clippy::too_many_arguments)]
fn sheet(piece: &mut Piece, from: V, right: V, up: V, [wide, high]: [f32; 2], tile: f32, spot: [f32; 4], tint: [f32; 3], solid: bool) {
    let normal = crate::solid::unit(crate::solid::cross(right, up));
    let (across, over) = ((wide / tile).ceil().max(1.0) as u32, (high / tile).ceil().max(1.0) as u32);
    for (i, j) in (0..over).flat_map(|j| (0..across).map(move |i| (i as f32, j as f32))) {
        let corner = |x: f32, y: f32| {
            let (x, y) = ((x * tile).min(wide), (y * tile).min(high));
            let (u, v) = ((x / tile - i).clamp(0.0, 1.0), (y / tile - j).clamp(0.0, 1.0));
            Corner { at: add(from, add(times(right, x), times(up, y))), up: normal, uv: [spot[0] + u * spot[2], 1.0 - (spot[1] + (1.0 - v) * spot[3])], tint }
        };
        let [a, b, c, d] = [corner(i, j), corner(i + 1.0, j), corner(i + 1.0, j + 1.0), corner(i, j + 1.0)];
        piece.seen.push([a, b, c]);
        piece.seen.push([a, c, d]);
    }
    if solid {
        let four = [from, add(from, times(right, wide)), add(add(from, times(right, wide)), times(up, high)), add(from, times(up, high))];
        piece.felt.push([four[0], four[1], four[2]]);
        piece.felt.push([four[0], four[2], four[3]]);
    }
}

/// what makes them: the picture they share, the cloth, and the tab w/ its own
pub(crate) type Looks = [(Piece, Vec<[f32; 3]>); 2];

pub(crate) fn looks(folder: &Path) -> Result<Looks, String> {
    let read = |object: &str| std::fs::read(folder.join(format!("{object}.szs"))).map_err(|error| format!("{object}: {error}"));
    let mut whole = vec![[0.72, 0.74, 0.77]; SIDE * SIDE];
    for (object, picture, [x, y, w, h]) in [("FastenerBaseLake", "LaceCloth01_alb", [0, 0, SIDE, SIDE / 4 * 3]), ("FastenerExGround000", "MarbleWall01_alb", [0, SIDE / 4 * 3, SIDE / 4, SIDE / 4])] {
        let part = crate::smo::paints(&read(object)?, object, picture, [w, h]).ok_or(format!("{object} has no {picture}"))?;
        for (i, colour) in part.into_iter().enumerate() {
            whole[(y + i / w) * SIDE + x + i % w] = colour;
        }
    }
    let (mut tab, painted) = crate::smo::rough(&read("Fastener")?, "Fastener", &[("Fastener__BodyMT", "FastenerBody_alb"), ("Handle__BodyMT", "FastenerBody_alb")], 5.0).ok_or("Fastener isn't what it should be")?;
    let reach = [0, 1, 2].map(|k| tab.iter().flatten().map(|corner| corner.at[k]).fold([f32::MAX, f32::MIN], |[low, high], v| [low.min(v), high.max(v)]));
    log::debug!("zippers: the tab goes {reach:.0?}, {} triangles", tab.len());
    // in the game's light the metal is brighter than it is
    tab.iter_mut().flatten().for_each(|corner| corner.tint = [0.95, 0.96, 1.0]);
    Ok([(Piece::default(), whole), (Piece { seen: tab, felt: Vec::new() }, painted)])
}

/// the things of all of them, by `put`: what it's like, its name, how it looks and its picture
pub(crate) fn make(looks: &Looks, put: &dyn Fn(&str, &str, &Piece, &[[f32; 3]]) -> Result<(), String>) -> Result<(), String> {
    let [(_, whole), (tab, painted)] = looks;
    for (name, size) in FLAPS.into_iter().zip([1.0, SMALL]) {
        let mut flap = Piece::default();
        let (gap, high) = (GAP * size, (TOP - LOW) * size);
        sheet(&mut flap, [-gap, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [gap * 2.0, high], 520.0, CLOTH, [1.0; 3], true);
        sheet(&mut flap, [gap, 0.0, -14.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [gap * 2.0, high], 520.0, CLOTH, [0.62, 0.62, 0.72], true);
        put(crate::knuckle::LIKE, name, &flap, whole)?;
    }
    put(crate::knuckle::LIKE, TAB, tab, painted)?;
    for nook in NOOKS {
        put("DesertRuinGround", nook.name, &nook.build(), whole)?;
    }
    Ok(())
}

impl Nook {
    fn build(&self) -> Piece {
        let mut piece = Piece::default();
        let (out, right) = self.axes();
        let (left, back) = (times(right, -1.0), times(out, -1.0));
        let up = [0.0, 1.0, 0.0];
        let stone = [0.97, 0.96, 0.98];
        let dark = stone.map(|v: f32| v * 0.8);
        let mut put = |from: V, right: V, up: V, size: [f32; 2], tile: f32, spot: [f32; 4], tint: [f32; 3], solid: bool| sheet(&mut piece, self.place(from), right, up, size.map(|v| v * self.size), tile, spot, tint, solid);
        // the cloth around the opening, and the same from behind
        for (z, turned, tint) in [(0.0, false, [1.0; 3]), (-16.0, true, [0.62, 0.62, 0.72])] {
            for (x, y, w, h) in [(-WIDE, 0.0, WIDE - GAP, HIGH), (GAP, 0.0, WIDE - GAP, HIGH), (-GAP, TOP, GAP * 2.0, HIGH - TOP), (-GAP, 0.0, GAP * 2.0, LOW)] {
                if turned {
                    put([x + w, y, z], left, up, [w, h], 520.0, CLOTH, tint, true);
                } else {
                    put([x, y, z], right, up, [w, h], 520.0, CLOTH, tint, true);
                }
            }
        }
        // three walls of stone, seen from both sides, a rim on them, and two posts in front
        const THICK: f32 = 70.0;
        for side in [-1.0f32, 1.0] {
            let (inner, outer) = (side * WIDE, side * (WIDE + THICK));
            let (first, second) = if side < 0.0 { ((outer, -DEEP - THICK, out), (inner, 40.0, back)) } else { ((outer, 40.0, back), (inner, -DEEP - THICK, out)) };
            for ((x, z, along), tint) in [(first, stone), (second, dark)] {
                put([x, 0.0, z], along, up, [DEEP + THICK + 40.0, HIGH + 60.0], 420.0, STONE, tint, true);
            }
            put([inner.min(outer), HIGH + 60.0, 40.0], right, back, [THICK, DEEP + THICK + 40.0], 420.0, STONE, [1.0; 3], true);
            put([inner.min(outer), 0.0, 40.0], right, up, [THICK, HIGH + 60.0], 420.0, STONE, stone, true);
        }
        put([WIDE, 0.0, -DEEP - THICK], left, up, [WIDE * 2.0, HIGH + 60.0], 420.0, STONE, stone, true);
        put([-WIDE, 0.0, -DEEP], right, up, [WIDE * 2.0, HIGH + 60.0], 420.0, STONE, dark, true);
        put([-WIDE, HIGH + 60.0, -DEEP], right, back, [WIDE * 2.0, THICK], 420.0, STONE, [1.0; 3], true);
        // the teeth, light and dark
        const BAND: f32 = 38.0;
        let way = [[-GAP, LOW, 0.0], [-GAP, TOP, 0.0], [GAP, TOP, 0.0], [GAP, LOW, 0.0]];
        for two in way.windows(2) {
            let run = sub(two[1], two[0]);
            let long = dot(run, run).sqrt();
            let count = (long / 30.0) as u32;
            for i in 0..count {
                let at = add(two[0], times(run, (i as f32 + 0.5) / count as f32));
                let tint = if i % 2 == 0 { [1.05, 1.06, 1.1] } else { [0.66, 0.67, 0.71] };
                let size = if run[1] == 0.0 { [long / count as f32, BAND] } else { [BAND, long / count as f32] };
                put([at[0] - size[0] / 2.0, at[1] - size[1] / 2.0, if i % 2 == 0 { 9.0 } else { 5.0 }], right, up, size, 60.0, METAL, tint, false);
            }
        }
        piece
    }
}

#[derive(Debug)]
struct Live {
    nook: usize,
    flap: u32,
    tab: u32,
    /// how far along the teeth the tab is
    along: f32,
    /// steps since it was open
    open: Option<u32>,
}

#[derive(Default)]
pub struct Zips {
    all: Vec<Live>,
    look: u32,
    off: Vec<(u32, u32)>,
    /// the one he's on, and which way it goes: 1, -1, or 0
    on: Option<(usize, i32)>,
    lasts: u32,
    way: V,
    /// frames until it rattles
    rattles: Option<u32>,
}

fn called(system: &mut System, actor: u32) -> String {
    let name = system.memory.read32(actor + 0x10);
    if system.memory.mapping_at(name).is_some() { system.memory.read_cstring(name, 24) } else { String::new() }
}

/// where along the teeth that is, and the corners there
fn at(way: &[V; 4], along: f32) -> V {
    let mut left = along;
    for two in way.windows(2) {
        let run = sub(two[1], two[0]);
        let far = dot(run, run).sqrt();
        if left <= far {
            return add(two[0], times(run, left / far));
        }
        left -= far;
    }
    way[3]
}

fn corners(way: &[V; 4]) -> [f32; 4] {
    let far = |i: usize| dot(sub(way[i + 1], way[i]), sub(way[i + 1], way[i])).sqrt();
    [0.0, far(0), far(0) + far(1), far(0) + far(1) + far(2)]
}

/// a Thwomp's place, for the game too
pub(crate) fn puts(system: &mut System, actor: u32, at: V) {
    crate::odyssey::move_to(system, actor, at);
    for (k, v) in at.into_iter().enumerate() {
        for from in [SEEN, crate::knuckle::LANDS] {
            system.memory.write32(actor + from + 4 * k as u32, v.to_bits());
        }
    }
}

/// leaned back that far, in degrees
pub(crate) fn leans(system: &mut System, actor: u32, looks: f32, back: f32) {
    let Some(pose) = pointer(system, actor + 0x14) else { return };
    let ((sin, cos), (high, flat)) = (looks.to_radians().sin_cos(), back.to_radians().sin_cos());
    for (k, v) in [sin * flat, high, cos * flat].into_iter().enumerate() {
        system.memory.write32(pose + 0x10 + 4 * k as u32, v.to_bits());
    }
}

/// the cloth so many steps after: it falls in, springs up again and comes to rest
fn hangs(steps: u32) -> f32 {
    if steps <= FALLS {
        let part = steps as f32 / FALLS as f32;
        return LIES * part * part * (1.5 - 0.5 * part);
    }
    let on = (steps - FALLS) as f32;
    LIES - 30.0 * (on * std::f32::consts::PI / 40.0).sin().abs() * (-on / 34.0).exp()
}

impl Zips {
    /// one of the tabs that can still be pulled
    pub(crate) fn open(&self, actor: u32) -> bool {
        self.all.iter().any(|one| one.tab == actor && one.open.is_none())
    }

    pub(crate) fn has_him(&self) -> bool {
        self.on.is_some()
    }

    /// where the camera should look meanwhile
    pub(crate) fn goes(&self) -> Option<V> {
        (self.lasts > 0).then_some(self.way)
    }

    pub(crate) fn frame(&mut self, system: &mut System) {
        if NOOKS.is_empty() || crate::odyssey::player(system).is_none() || system.odyssey.real.is_none() {
            *self = Zips::default();
            return;
        }
        self.look += 1;
        self.lasts = self.lasts.saturating_sub(1);
        self.rattles = self.rattles.and_then(|left| left.checked_sub(1));
        if self.rattles == Some(0) {
            crate::knuckle::sound(system, &["Zip:Start"]);
        }
        if self.all.first().is_some_and(|one| system.memory.mapping_at(one.tab).is_none() || called(system, one.tab) != TAB) {
            *self = Zips::default();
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
        if self.on.is_some_and(|(which, _)| !system.odyssey.has(self.all[which].tab)) {
            self.on = None;
            crate::sounds::boss_stops(&mut system.mixer);
        }
        for (which, one) in self.all.iter_mut().enumerate() {
            let nook = &NOOKS[one.nook];
            puts(system, one.flap, nook.place([0.0, LOW, 0.0]));
            if let Some(steps) = &mut one.open {
                *steps += self.look % 2;
            }
            leans(system, one.flap, nook.looks, one.open.map_or(0.0, hangs));
            if self.on.is_none_or(|(on, _)| on != which) {
                puts(system, one.tab, at(&nook.way(), one.along));
                leans(system, one.tab, nook.looks, 0.0);
            }
            self.off.clear();
            crate::odyssey::pass_through(system, &mut self.off, one.tab);
            // the cloth stays solid, but a Thwomp's touch hurts
            crate::odyssey::pass_through(system, &mut self.off, one.flap);
        }
    }

    fn find(&mut self, system: &mut System, page: u32) {
        let all: Vec<(u32, String)> = crate::pipes::actors(system).into_iter().map(|one| (one, called(system, one))).filter(|(_, name)| name == TAB || FLAPS.contains(&name.as_str())).collect();
        for (nook, one) in NOOKS.iter().enumerate() {
            let mut near = |name: &str, to: V| all.iter().find(|(actor, own)| own == name && crate::pipes::place(system, *actor).is_some_and(|at| (at[0] - to[0]).hypot(at[2] - to[2]) < 60.0)).map(|(actor, _)| *actor);
            let (Some(flap), Some(tab)) = (near(one.flap(), one.place([0.0, LOW, 0.0])), near(TAB, one.way()[0])) else { continue };
            for actor in [flap, tab] {
                crate::capture::still(system, page, actor, &mut self.off);
            }
            log::debug!("zippers: {}", one.name);
            self.all.push(Live { nook, flap, tab, along: 0.0, open: None });
        }
    }

    /// a step of Mario's in it, by where the stick points
    pub(crate) fn step(&mut self, system: &mut System, tab: u32, stick: (f32, f32)) -> Option<Step> {
        let which = self.all.iter().position(|one| one.tab == tab && one.open.is_none())?;
        let nook = &NOOKS[self.all[which].nook];
        let (out, right) = nook.axes();
        if self.on.is_none_or(|(on, _)| on != which) {
            self.on = Some((which, 0));
            self.rattles = Some(11);
        }
        (self.way, self.lasts) = (times(out, -1.0), 40);
        let one = &mut self.all[which];
        let way = nook.way();
        let stops = corners(&way);
        // toward the wall is up on it
        let push = [stick.0 * right[0] + stick.1 * right[2], -(stick.0 * out[0] + stick.1 * out[2])];
        let pushed = push[0].hypot(push[1]);
        let mut goes = 0;
        if pushed > 0.3 {
            for (i, two) in way.windows(2).enumerate() {
                let run = crate::solid::unit(sub(two[1], two[0]));
                let along = (push[0] * dot(run, right) + push[1] * run[1]) / pushed;
                if one.along >= stops[i] && one.along < stops[i + 1] && along > 0.5 {
                    goes = 1;
                } else if goes == 0 && one.along > stops[i] && one.along <= stops[i + 1] && along < -0.5 {
                    goes = -1;
                }
            }
        }
        let before = self.on.map_or(0, |(_, goes)| goes);
        if goes != before {
            crate::sounds::boss_stops(&mut system.mixer);
            crate::knuckle::sound_at(system, match goes {
                1 => &["Zip:MoveBase", "Zip:MoveOpen"],
                -1 => &["Zip:MoveBase", "Zip:MoveClose"],
                _ => &["Zip:MoveEnd"],
            }, QUICK / 2.0);
        }
        // it stops at each corner
        if goes > 0 {
            let to = stops.into_iter().find(|stop| *stop > one.along).unwrap_or(stops[3]);
            one.along = (one.along + QUICK).min(to);
        } else if goes < 0 {
            let to = stops.into_iter().rev().find(|stop| *stop < one.along).unwrap_or(0.0);
            one.along = (one.along - QUICK).max(to);
        }
        self.on = Some((which, goes));
        let place = at(&way, one.along);
        puts(system, tab, place);
        leans(system, tab, nook.looks, 0.0);
        if one.along >= stops[3] {
            log::debug!("zippers: {} is open", nook.name);
            one.open = Some(0);
            self.ends(system);
            let from = add(place, add(times(out, 120.0), [0.0, 40.0, 0.0]));
            return Some(Step::Out(from, add(times(out, OUT[0]), [0.0, OUT[1], 0.0])));
        }
        Some(Step::At(place))
    }

    /// he's out of it
    pub(crate) fn ends(&mut self, system: &mut System) {
        self.on = None;
        crate::sounds::boss_stops(&mut system.mixer);
        crate::knuckle::sound(system, &["Zip:MoveEnd"]);
        self.rattles = Some(12);
    }

    /// he lets go: away from the wall
    pub(crate) fn lets_go(&self) -> Option<V> {
        let (which, _) = self.on?;
        let (out, _) = NOOKS[self.all[which].nook].axes();
        Some(add(times(out, OUT[0]), [0.0, OUT[1], 0.0]))
    }

    /// for tests, a player: where to on the ground, and throwing
    pub fn wants(&self, system: &mut System) -> Option<([f32; 2], bool, bool)> {
        let one = self.all.first()?;
        let nook = &NOOKS[one.nook];
        let (out, right) = nook.axes();
        let (block, _, _) = crate::odyssey::player(system)?;
        let me = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(block + k)));
        if self.on.is_some() {
            let stops = corners(&nook.way());
            let to = if self.look % 40 < 12 { [0.0; 3] } else if one.along < stops[1] { times(out, -1.0) } else if one.along < stops[2] { right } else { out };
            return Some(([to[0], to[2]], false, false));
        }
        let to = if one.open.is_some_and(|steps| steps > 150) { nook.place([0.0, 0.0, -700.0]) } else { nook.there([-GAP * nook.size, 0.0, 330.0]) };
        let way = [to[0] - me[0], to[2] - me[2]];
        let away = way[0].hypot(way[1]);
        if away > 1500.0 || one.open.is_some_and(|steps| steps <= 150) {
            return Some(([0.0; 2], false, false));
        }
        let beat = self.look % 100;
        if one.open.is_some() || away > 90.0 {
            return Some((way.map(|v| v / away * 0.7), one.open.is_some() && (30..40).contains(&beat), false));
        }
        Some((if beat < 10 { [-out[0] * 0.4, -out[2] * 0.4] } else { [0.0; 2] }, false, (24..27).contains(&beat)))
    }
}
