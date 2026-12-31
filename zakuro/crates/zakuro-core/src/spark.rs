//! Power lines like Super Mario Odyssey's for Super Mario 3D Land (European build): Cappy lands on the light at the end of one,
//! Mario is a spark, and a push of the stick sends it along the wire to the other end. How long each part takes, how fast it
//! goes and how he comes out was measured in Odyssey itself, whose numbers fit here as they are: he runs as fast in both.
use std::path::{Path, PathBuf};

use zakuro_cpu::Bus;
use zakuro_fs::Title;

use crate::leftovers::{narc, narc_files, pack, refill, Thing};
use crate::odyssey::pointer;
use crate::smo::ROUGH as SIDE;
use crate::solid::{add, cross, sub, times, unit, Corner, Piece, V};
use crate::System;

/// another number makes the files anew
/// the table of names in it has the things of all worlds, bosses and lines: when one of them gets another name, all of them need another number
const VERSION: &str = "26";
const LIKE: &str = "DesertRuinGround";
/// the light, one for each line, is a Thwomp to the game like the new bosses' parts
const LIGHT: &str = "SparkLight";
/// a line: its level, its name, and the points of its wire, over the ground where it ends
pub(crate) struct Line {
    stage: &'static str,
    scenario: u8,
    name: &'static str,
    way: &'static [V],
    /// beside it, for the leap
    coins: &'static [V],
}

mod table;
use table::{KINGDOMS, LINES};

/// a pole's point is that far over the ground
const POLE: f32 = 149.0;
/// steps to get in, what a spark does in a step, and w/ what he leaves: at the end, and by crouching
pub const DIVES: u32 = 12;
const QUICK: f32 = 120.0;
const OUT: [f32; 2] = [28.0, 28.0];
const LETS_GO: [f32; 2] = [10.0, 44.0];
/// how far it leaps off the wire for a coin, and for the one after that, and for how many
const LEAPS: f32 = 900.0;
const NEXT: f32 = 420.0;
const MOST: usize = 10;

pub(crate) fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    LINES.iter().chain(KINGDOMS).map(|line| (line.name, LIKE)).chain([(LIGHT, crate::knuckle::LIKE)])
}

pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("power-lines")
}

/// where its points are, the ends on their poles
fn points(line: &Line) -> Vec<V> {
    let last = line.way.len() - 1;
    line.way.iter().enumerate().map(|(i, at)| if i == 0 || i == last { [at[0], at[1] + POLE, at[2]] } else { *at }).collect()
}

/// puts them into their levels, once, over what's in those already
pub(crate) fn make(title: &Title, dir: &Path, odyssey: &Path, under: &[&Path], [wires, zippers, walls]: [bool; 3]) -> Result<(), String> {
    let note = dir.join("made.txt");
    let below: Vec<String> = under.iter().map(|dir| std::fs::read_to_string(dir.join("made.txt")).unwrap_or_default().trim().to_owned()).collect();
    let places: Vec<String> = LINES.iter().map(|line| format!("{} {:?} {:?}", line.stage, line.way, line.coins)).collect();
    let places: Vec<String> = places.into_iter().filter(|_| wires).chain(crate::zip::NOOKS.iter().filter(|_| zippers).map(|nook| nook.what())).chain(crate::dots::WALLS.iter().filter(|_| walls).map(|wall| wall.what())).collect();
    let what = format!("{VERSION} {} / {}", places.join(" "), below.join(" / "));
    if std::fs::read_to_string(&note).is_ok_and(|have| have == what) {
        return Ok(());
    }
    let _ = std::fs::remove_file(&note);
    let file = |name: &str| -> Result<Vec<u8>, String> {
        let bytes = match under.iter().rev().find_map(|dir| std::fs::read(dir.join("romfs").join(name)).ok()) {
            Some(bytes) => bytes,
            None => {
                let file = title.romfs.as_ref().ok_or("no files")?.lookup(name).map_err(|error| format!("{name}: {error}"))?;
                title.read_romfs(&file, 0, file.data_size as usize).ok_or("a file ends early")?.to_vec()
            }
        };
        crate::smo::unpack(&bytes).ok_or(format!("{name} isn't packed"))
    };
    let lay = |name: String, bytes: Vec<u8>| -> Result<(), String> {
        let to = dir.join("romfs").join(name);
        std::fs::create_dir_all(to.parent().ok_or("no folder")?).map_err(|error| error.to_string())?;
        std::fs::write(to, pack(&bytes)).map_err(|error| error.to_string())
    };
    let look = narc_files(&file("ObjectData/LiftTeresaPushWallLarge.szs")?).ok_or("no archive")?.into_iter().find(|(name, _)| name.ends_with(".bcmdl")).ok_or("no model")?.1;
    let thing = |like: &str, name: &str, piece: &Piece, painted: &[[f32; 3]]| -> Result<(), String> {
        let mut files = narc_files(&file(&format!("ObjectData/{like}.szs"))?).ok_or("no archive")?;
        for (called, bytes) in &mut files {
            match called.rsplit('.').next() {
                Some("bcmdl") => *bytes = crate::solid::model_with(&look, piece, SIDE, &|x, y| painted[y * SIDE + x], name.starts_with("DotWall")).ok_or("no model")?,
                Some("pa") if like == LIKE => crate::newworld::dry(bytes, 4).ok_or("no floors")?,
                Some("kcl") => *bytes = crate::solid::collision(if piece.felt.is_empty() { &crate::newworld::NOWHERE } else { &piece.felt }).ok_or("nothing to touch")?,
                _ => {}
            }
            *called = called.replace(like, name);
        }
        files.sort_by(|a, b| a.0.cmp(&b.0));
        lay(format!("ObjectData/{name}.szs"), narc(&files))
    };
    let folder = crate::smo::objects(odyssey).ok_or("no folder with Odyssey's files")?;
    let get = |object: &str, parts: &[(&str, &str)], cell: f32| {
        let bytes = std::fs::read(folder.join(format!("{object}.szs"))).map_err(|error| format!("{object}: {error}"))?;
        crate::smo::rough(&bytes, object, parts, cell).ok_or(format!("{object} isn't what it should be"))
    };
    if zippers {
        crate::zip::make(&crate::zip::looks(&folder)?, &thing)?;
    }
    if walls {
        crate::dots::make(&folder, &thing)?;
    }
    if wires {
        parts(&get, &thing, LINES)?;
    }
    lay("SystemData/CreatorClassNameTable.szs".to_owned(), crate::newworld::table(&file("SystemData/CreatorClassNameTable.szs")?).ok_or("the table of names isn't what it should be")?)?;
    let mut stages: Vec<(&str, u8)> = LINES.iter().filter(|_| wires).map(|line| (line.stage, line.scenario)).chain(crate::zip::NOOKS.iter().filter(|_| zippers).map(|nook| (nook.stage, nook.scenario))).chain(crate::dots::WALLS.iter().filter(|_| walls).map(|wall| (wall.stage, wall.scenario))).collect();
    stages.sort();
    stages.dedup();
    for (stage, scenario) in &stages {
        let name = format!("StageData/{stage}Map{scenario}.szs");
        let things: Vec<Thing> = LINES.iter().filter(|line| wires && (line.stage, line.scenario) == (*stage, *scenario)).flat_map(|line| {
            let coins = line.coins.iter().map(|&at| Thing { name: "Coin", at, arg0: None, arg1: None });
            [Thing { name: line.name, at: [0.0; 3], arg0: None, arg1: None }, Thing { name: LIGHT, at: points(line)[0], arg0: None, arg1: None }].into_iter().chain(coins)
        }).chain(crate::zip::NOOKS.iter().filter(|nook| zippers && (nook.stage, nook.scenario) == (*stage, *scenario)).flat_map(|nook| nook.things())).chain(crate::dots::WALLS.iter().filter(|wall| walls && (wall.stage, wall.scenario) == (*stage, *scenario)).flat_map(|wall| wall.things())).collect();
        lay(name.clone(), refill(file(&name)?, &things).ok_or(format!("{name} isn't what it should be"))?)?;
    }
    std::fs::write(&note, &what).map_err(|error| error.to_string())?;
    log::info!("lines: {} in {} levels", LINES.len(), stages.len());
    Ok(())
}

/// the lights and the wires themselves
#[allow(clippy::type_complexity)]
fn parts(get: &dyn Fn(&str, &[(&str, &str)], f32) -> Result<(Vec<[Corner; 3]>, Vec<[f32; 3]>), String>, thing: &dyn Fn(&str, &str, &Piece, &[[f32; 3]]) -> Result<(), String>, lines: &[Line]) -> Result<(), String> {
    let (light, painted) = get("ElectricWireMover", &[("Electric__FaceMT", "#FFF3A6")], 2.0)?;
    let middle = light.iter().flatten().map(|corner| corner.at[1]).fold([f32::MAX, f32::MIN], |[low, high], y| [low.min(y), high.max(y)]);
    log::debug!("lines: the light goes from {middle:.0?}, {} triangles", light.len());
    let place = |corner: Corner| Corner { at: [corner.at[0], corner.at[1] - (middle[0] + middle[1]) / 2.0, corner.at[2]], ..corner };
    thing(crate::knuckle::LIKE, LIGHT, &star(light.into_iter().map(|three| three.map(place)).collect()), &painted)?;
    let (pole, painted) = get("ElectricWireTargetEnd", &[("ElectricWireTargetEnd__BodyMT", "ElectricWireTargetEndBody_alb"), ("ElectricWireTargetEnd__LightMT", "#FFF6C8")], 5.0)?;
    let low = pole.iter().flatten().map(|corner| corner.at[1]).fold(f32::MAX, f32::min);
    log::debug!("lines: a pole goes down to {low:.0}, {} triangles", pole.len());
    for line in lines {
        let mut piece = Piece::default();
        for end in [line.way[0], line.way[line.way.len() - 1]] {
            piece.seen.extend(pole.iter().map(|three| three.map(|corner| Corner { at: add([corner.at[0], corner.at[1] - low, corner.at[2]], end), ..corner })));
            let mut felt = Piece::default();
            felt.ring(end, 42.0, [end[0], end[1] + 110.0, end[2]], 42.0, 8, 1.0, [[1.0; 3]; 2], true);
            felt.lid([end[0], end[1] + 110.0, end[2]], 42.0, 8, 1.0, [1.0; 3], true);
            piece.felt.extend(felt.felt);
        }
        for two in points(line).windows(2) {
            wire(&mut piece, two[0], two[1]);
        }
        thing(LIKE, line.name, &piece, &painted)?;
    }
    Ok(())
}

/// a kingdom's wire, and what stands in its level for that
#[allow(clippy::type_complexity)]
pub(crate) fn kingdom(folder: &Path, thing: &dyn Fn(&str, &str, &Piece, &[[f32; 3]]) -> Result<(), String>) -> Result<Vec<(&'static str, V)>, String> {
    parts(&|object, parts, cell| {
        let bytes = std::fs::read(folder.join(format!("{object}.szs"))).map_err(|error| format!("{object}: {error}"))?;
        crate::smo::rough(&bytes, object, parts, cell).ok_or(format!("{object} isn't what it should be"))
    }, thing, KINGDOMS)?;
    let line = &KINGDOMS[0];
    Ok([(line.name, [0.0; 3]), (LIGHT, points(line)[0])].into_iter().chain(line.coins.iter().map(|&at| ("Coin", at))).collect())
}

/// Odyssey's ball of light w/ the bolts around it, which are particles there: each of its faces is a spike, some long, most short
fn star(ball: Vec<[Corner; 3]>) -> Piece {
    let mut piece = Piece::default();
    for (i, three) in ball.into_iter().enumerate() {
        let three = three.map(|corner| Corner { at: times(corner.at, 0.62), up: [0.0, 1.0, 0.0], tint: [1.0, 1.0, 0.86], ..corner });
        let middle = times(add(add(three[0].at, three[1].at), three[2].at), 1.0 / 3.0);
        let long = match (i * 7919) % 11 {
            0 => 2.6,
            1 | 2 => 1.9,
            3..=5 => 1.45,
            _ => 1.15,
        };
        let tip = Corner { at: times(middle, long), tint: [1.0, 0.92, 0.45], ..three[0] };
        for k in 0..3 {
            piece.seen.push([three[k], three[(k + 1) % 3], tip]);
        }
    }
    piece
}

/// a dark wire, four sides
fn wire(piece: &mut Piece, from: V, to: V) {
    const THICK: f32 = 5.0;
    let along = unit(sub(to, from));
    let side = unit(cross([0.0, 1.0, 0.0], along));
    let side = if side.iter().all(|v| v.is_finite()) && side != [0.0; 3] { side } else { [1.0, 0.0, 0.0] };
    let up = cross(along, side);
    let edge = [add(times(side, THICK), times(up, THICK)), sub(times(up, THICK), times(side, THICK)), times(add(side, up), -THICK), sub(times(side, THICK), times(up, THICK))];
    for i in 0..4 {
        let (a, b) = (edge[i], edge[(i + 1) % 4]);
        let normal = unit(add(a, b));
        let corner = |at: V| Corner { at, up: normal, uv: [0.02, 0.02], tint: [0.16, 0.16, 0.18] };
        let [p, q, r, s] = [corner(add(from, a)), corner(add(from, b)), corner(add(to, b)), corner(add(to, a))];
        piece.seen.push([p, q, r]);
        piece.seen.push([p, r, s]);
        piece.seen.push([p, r, q]);
        piece.seen.push([p, s, r]);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Does {
    Waits,
    /// along the wire, on or back
    Rides(bool),
}

#[derive(Debug)]
struct Live {
    light: u32,
    points: Vec<V>,
    /// how far along it is, and how long it all is
    along: f32,
    long: f32,
}

/// what a step of the ride came to
pub(crate) enum Step {
    At(V),
    /// he's out: where, and how he flies
    Out(V, V),
}

#[derive(Default)]
pub struct Spark {
    lines: Vec<Live>,
    look: u32,
    off: Vec<(u32, u32)>,
    /// the one he's on, what it does, and the places it goes to off the wire
    on: Option<(usize, Option<Does>)>,
    leaps: Vec<V>,
    at: V,
    way: Option<V>,
    lasts: u32,
    held: bool,
}

/// for tests: where Mario is
pub fn here(system: &mut System) -> Option<[f32; 3]> {
    let (mario, _, _) = crate::odyssey::player(system)?;
    Some([0, 4, 8].map(|k| f32::from_bits(system.memory.read32(mario + k))))
}

/// for tests: the stick that takes him that way, w/ the camera as it is
pub fn steers(system: &mut System, (way, jump, throw): ([f32; 2], bool, bool)) -> Option<([f32; 2], bool, bool)> {
    let (x, z) = crate::odyssey::actor(system).and_then(|actor| crate::freecam::looking(system, actor))?;
    Some(([way[1] * x - way[0] * z, -(way[0] * x + way[1] * z)], jump, throw))
}

impl Live {
    /// the place that far along, and the way it goes there
    fn at(&self, along: f32) -> (V, V) {
        let mut left = along.clamp(0.0, self.long);
        for two in self.points.windows(2) {
            let way = sub(two[1], two[0]);
            let far = way.iter().map(|v| v * v).sum::<f32>().sqrt();
            if left <= far || two[1] == self.points[self.points.len() - 1] {
                return (add(two[0], times(way, (left / far).min(1.0))), times(way, 1.0 / far));
            }
            left -= far;
        }
        (self.points[0], [0.0, 0.0, 1.0])
    }
}

/// where the game looks for a Thwomp when it judges whether it's in sight
const SEEN: u32 = 0x6C;
fn home(system: &mut System, light: u32, at: V) {
    for (k, v) in at.into_iter().enumerate() {
        system.memory.write32(light + SEEN + 4 * k as u32, v.to_bits());
    }
}

fn far(a: V, b: V) -> f32 {
    sub(a, b).iter().map(|v| v * v).sum::<f32>().sqrt()
}

pub(crate) fn called(system: &mut System, actor: u32) -> String {
    let name = system.memory.read32(actor + 0x10);
    if system.memory.mapping_at(name).is_some() { system.memory.read_cstring(name, 24) } else { String::new() }
}

impl Spark {
    /// which way the spark goes, or would go, and a moment longer
    pub(crate) fn goes(&self) -> Option<V> {
        self.way.filter(|_| self.lasts > 0)
    }

    /// for tests
    pub fn rides(&self) -> bool {
        matches!(self.on, Some((_, Some(Does::Rides(_)))))
    }

    /// he's in one
    pub(crate) fn has_him(&self) -> bool {
        self.on.is_some()
    }

    /// one of the lights
    pub(crate) fn open(&self, actor: u32) -> bool {
        self.lines.iter().any(|line| line.light == actor)
    }

    fn sound(system: &mut System, names: &[&str]) {
        crate::knuckle::sound_at(system, names, 60.0);
    }

    pub(crate) fn frame(&mut self, system: &mut System) {
        if LINES.is_empty() || crate::odyssey::player(system).is_none() || system.odyssey.real.is_none() {
            *self = Spark::default();
            return;
        }
        self.look += 1;
        self.lasts = self.lasts.saturating_sub(1);
        if self.lines.first().is_some_and(|line| system.memory.mapping_at(line.light).is_none() || called(system, line.light) != LIGHT) {
            *self = Spark::default();
        }
        let page = system.odyssey.at_page();
        if self.lines.is_empty() {
            if self.look % 30 == 1 && page != 0 {
                self.find(system, page);
            }
            return;
        }
        if page == 0 {
            return;
        }
        if self.on.is_some_and(|(which, _)| !system.odyssey.has(self.lines[which].light)) {
            // he's out of it in some other way
            self.on = None;
            crate::sounds::boss_stops(&mut system.mixer);
        }
        let Some(mario) = crate::odyssey::player(system).map(|(block, ..)| [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(block + k)))) else { return };
        for (which, line) in self.lines.iter_mut().enumerate() {
            if self.on.is_some_and(|(on, _)| on == which) {
                continue;
            }
            // it waits at the end that's nearer to him
            line.along = if far(line.points[0], mario) <= far(line.points[line.points.len() - 1], mario) { 0.0 } else { line.long };
            let (at, _) = line.at(line.along);
            crate::odyssey::move_to(system, line.light, at);
            home(system, line.light, at);
            // coming into sight it feels again, and a Thwomp's touch hurts
            if far(at, mario) < 2500.0 {
                self.off.clear();
                crate::odyssey::pass_through(system, &mut self.off, line.light);
            }
            if let Some(pose) = pointer(system, line.light + 0x14) {
                crate::capture::face(system, pose, (self.look / 3) as f32 * 2.4);
            }
        }
    }

    fn find(&mut self, system: &mut System, page: u32) {
        let lights: Vec<u32> = crate::pipes::actors(system).into_iter().filter(|&one| called(system, one) == LIGHT).collect();
        for light in lights {
            let Some(at) = crate::pipes::place(system, light) else { continue };
            let near = |line: &&Line| (line.way[0][0] - at[0]).hypot(line.way[0][2] - at[2]) as i64;
            let Some(line) = LINES.iter().chain(KINGDOMS).min_by_key(near).filter(|line| near(line) < 50) else { continue };
            let points = points(line);
            let long = points.windows(2).map(|two| far(two[0], two[1])).sum();
            crate::capture::still(system, page, light, &mut self.off);
            log::debug!("lines: {} is {long:.0} long", line.name);
            self.lines.push(Live { light, points, along: 0.0, long });
        }
    }

    /// a step of Mario's in it: where the stick points, and whether the button is down
    pub(crate) fn step(&mut self, system: &mut System, light: u32, stick: (f32, f32), button: bool) -> Option<Step> {
        let which = self.lines.iter().position(|line| line.light == light)?;
        if self.on.is_none_or(|(on, _)| on != which) {
            self.on = Some((which, None));
            (self.leaps, self.held) = (Vec::new(), true);
            Self::sound(system, &["Spark:Start"]);
        }
        let fresh = !std::mem::replace(&mut self.held, button) && button;
        let line = &mut self.lines[which];
        let does = self.on.and_then(|(_, does)| does).unwrap_or(Does::Waits);
        let pushed = stick.0.hypot(stick.1);
        let mut now = does;
        let mut out = None;
        match does {
            Does::Waits => {
                self.at = line.at(line.along).0;
                if self.on == Some((which, None)) {
                    Self::sound(system, &["Spark:Wait"]);
                    self.on = Some((which, Some(Does::Waits)));
                }
                let on = line.along < line.long / 2.0;
                let (_, way) = line.at(line.along);
                let way = if on { way } else { times(way, -1.0) };
                let flat = way[0].hypot(way[2]);
                // straight up any push will do
                if pushed > 0.3 && (flat < 0.3 || (stick.0 * way[0] + stick.1 * way[2]) / (pushed * flat) > 0.35) {
                    now = Does::Rides(on);
                    crate::sounds::boss_stops(&mut system.mixer);
                    Self::sound(system, &["Spark:MoveStart", "Spark:Move"]);
                } else if fresh {
                    Self::sound(system, &["Spark:Lightning", "Spark:NoHit"]);
                }
            }
            Does::Rides(_) if !self.leaps.is_empty() => {
                let to = self.leaps[0];
                let left = far(to, self.at);
                if left <= QUICK {
                    self.at = to;
                    self.leaps.remove(0);
                } else {
                    self.at = add(self.at, times(sub(to, self.at), QUICK / left));
                }
            }
            Does::Rides(on) => {
                let before = line.at(line.along).1;
                line.along = (line.along + if on { QUICK } else { -QUICK }).clamp(0.0, line.long);
                let (at, way) = line.at(line.along);
                self.at = at;
                if fresh {
                    let mut coins: Vec<V> = Vec::new();
                    for one in crate::pipes::actors(system) {
                        if system.memory.read8(one + 0x54) == 0 && called(system, one).starts_with("Coin") {
                            coins.extend(crate::pipes::place(system, one));
                        }
                    }
                    let mut left = coins;
                    let mut from = at;
                    while self.leaps.len() < MOST {
                        let reach = if self.leaps.is_empty() { LEAPS } else { NEXT };
                        let Some((i, _)) = left.iter().enumerate().map(|(i, coin)| (i, far(*coin, from))).filter(|(_, away)| *away < reach).min_by(|a, b| a.1.total_cmp(&b.1)) else { break };
                        from = left.remove(i);
                        // his feet are lower than the spark's middle
                        self.leaps.push(from);
                    }
                    log::debug!("lines: it leaps to {} coins from {at:.0?}, {} near", self.leaps.len(), left.len());
                    if self.leaps.is_empty() {
                        Self::sound(system, &["Spark:NoHit"]);
                    } else {
                        self.leaps.push(at);
                        Self::sound(system, &["Spark:Lightning"]);
                    }
                } else if line.along <= 0.0 || line.along >= line.long {
                    let way = if on { way } else { times(way, -1.0) };
                    let flat = way[0].hypot(way[2]).max(0.01);
                    out = Some(Step::Out(at, [way[0] / flat * OUT[0], OUT[1], way[2] / flat * OUT[0]]));
                } else if before != way {
                    Self::sound(system, &["Spark:PointThrough"]);
                }
            }
        }
        self.on = Some((which, Some(now)));
        home(system, light, self.at);
        let line = &self.lines[which];
        let on = if let Does::Rides(on) = now { on } else { line.along < line.long / 2.0 };
        let way = line.at(line.along).1;
        (self.way, self.lasts) = (Some(if on { way } else { times(way, -1.0) }), 40);
        if out.is_some() {
            self.ends(system, true);
        }
        Some(out.unwrap_or(Step::At(self.at)))
    }

    /// out of it, over the end or because he lets go
    pub(crate) fn ends(&mut self, system: &mut System, reached: bool) {
        self.on = None;
        crate::sounds::boss_stops(&mut system.mixer);
        Self::sound(system, if reached { &["Spark:PointReach", "Spark:End"] } else { &["Spark:End"] });
    }

    /// how he flies when he lets go, looking there
    pub(crate) fn lets_go(front: [f32; 2]) -> V {
        [front[0] * LETS_GO[0], LETS_GO[1], front[1] * LETS_GO[0]]
    }

    /// for tests, a player: the stick, jump, throw
    pub fn player(&self, system: &mut System) -> Option<([f32; 2], bool, bool)> {
        let wants = self.wants(system)?;
        steers(system, wants)
    }

    fn wants(&self, system: &mut System) -> Option<([f32; 2], bool, bool)> {
        let line = self.lines.first()?;
        let (block, _, _) = crate::odyssey::player(system)?;
        let me = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(block + k)));
        if self.on.is_some() {
            let way = line.at(line.along).1;
            let way = if line.along < line.long / 2.0 { way } else { times(way, -1.0) };
            return Some((if self.look % 200 > 120 { [way[0], way[2]] } else { [0.0; 2] }, false, (0.4..0.5).contains(&(line.along / line.long))));
        }
        let to = line.at(line.along).0;
        let away = (to[0] - me[0]).hypot(to[2] - me[2]);
        if away > 900.0 || (to[1] - me[1]).abs() > 700.0 {
            return Some(([0.0; 2], false, false));
        }
        let way = [(to[0] - me[0]) / away.max(1.0), (to[2] - me[2]) / away.max(1.0)];
        let beat = self.look % 100;
        Some(if !(250.0..420.0).contains(&away) { (if away < 250.0 { way.map(|v| -v) } else { way }, false, false) } else { (if beat < 10 { way.map(|v| v * 0.45) } else { [0.0; 2] }, false, (24..27).contains(&beat)) })
    }
}
