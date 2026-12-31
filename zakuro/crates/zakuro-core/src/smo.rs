//! Reads the player's own copy of Super Mario Odyssey (its files taken out of the game, a folder w/ `ObjectData` in it) for
//! the Odyssey movement in Super Mario 3D Land: Mario's animations, carried over to 3D Land's skeleton, and Cappy.
//! Nothing of it is stored or passed on, it goes from the player's folder into the running game's memory.

use crate::poses::{Bone, Clip, PARTS};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

type Turn = [[f32; 3]; 3];
type Place = [f32; 3];

/// the files of Odyssey that are read, out of its ObjectData folder
pub const FILES: [&str; 5] = ["Mario", "PlayerAnimation", "MarioCap", "CapManHeroEyes", "MarioHeadTexture"];

/// a joint: its name, the one it hangs on, its turn and place against that
#[derive(Debug, Clone, PartialEq)]
pub struct Joint {
    pub name: String,
    pub parent: Option<usize>,
    pub turn: Turn,
    pub place: Place,
}

#[derive(Debug)]
pub struct Smo {
    moves: Vec<u8>,
    /// where each animation lies in `moves`
    list: HashMap<String, usize>,
    /// the same for his left and right hand, if they're there
    hands: [Option<(HashMap<String, usize>, Vec<u8>)>; 2],
    joints: Vec<Joint>,
    /// Cappy as he's thrown, if his files are there
    pub cappy: Option<Model>,
    pub moon: Option<Moon>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    pub at: Place,
    pub normal: Place,
    pub uv: [f32; 2],
}

/// a model for one draw, its texture as the 3DS wants it: 565, in tiles, `PICTURE` big
#[derive(Debug)]
pub struct Model {
    pub corners: Vec<Corner>,
    pub triangles: Vec<[usize; 3]>,
    pub texture: Vec<u8>,
    /// the one of Odyssey's Luigi outfit, for Luigi
    pub luigi: Option<Box<Model>>,
}

pub const PICTURE: (usize, usize) = (512, 256);

/// a Power Moon for one draw, its pictures like a model's but `MOON_PICTURE` big: as it is, and as one that was found before
#[derive(Debug)]
pub struct Moon {
    pub corners: Vec<Corner>,
    pub triangles: Vec<[usize; 3]>,
    pub pictures: [Vec<u8>; 2],
    /// a Life-Up Heart, when its file is there
    pub heart: Option<Box<Moon>>,
}

pub const MOON_PICTURE: (usize, usize) = (256, 256);

impl Smo {
    /// `folder` is the one w/ `ObjectData` in it, or one above it
    pub fn open(folder: &Path) -> Result<Smo, String> {
        let objects = objects(folder).ok_or("there is no ObjectData folder with Odyssey's files in it")?;
        let load = |name: &str| -> Result<Vec<u8>, String> {
            let bytes = std::fs::read(objects.join(format!("{name}.szs"))).map_err(|error| format!("{name}.szs: {error}"))?;
            let bytes = unpack(&bytes).ok_or(format!("{name}.szs can't be unpacked"))?;
            file(&bytes, &format!("{name}.bfres")).ok_or(format!("{name}.szs has no model file"))
        };
        let moves = load("PlayerAnimation")?;
        let list = animations(&moves).ok_or("PlayerAnimation.szs has no animations")?;
        let joints = skeleton(&load("Mario")?).ok_or("Mario.szs has no skeleton")?;
        let hands = ["L", "R"].map(|side| load(&format!("PlayerAnimationHand{side}")).ok().and_then(|moves| Some((animations(&moves)?, moves))));
        if hands.iter().any(Option::is_none) {
            log::warn!("Odyssey's files: there is nothing on what Mario's hands do, they stay fists");
        }
        let cap = |name: &str, pictures: &str| cappy(&load(name).ok()?, &load("CapManHeroEyes").ok()?, &load(pictures).ok()?, name, [1.0; 3]);
        let mut cappy = cap("MarioCap", "MarioHeadTexture");
        if let Some(cappy) = &mut cappy {
            cappy.luigi = cap("MarioColorLuigiCap", "MarioColorLuigiHeadTexture").map(Box::new);
            log::info!("Odyssey's files: Luigi's Cappy {}", if cappy.luigi.is_some() { "is his outfit's own" } else { "is Mario's in green, his outfit's isn't there" });
        }
        if cappy.is_none() {
            log::warn!("Odyssey's files: Cappy can't be read from them, he looks like Mario's own cap");
        }
        let mut moon = (|| moon(&load("Shine").ok()?))();
        if let Some(moon) = &mut moon {
            moon.heart = (|| heart(&load("LifeMaxUpItem").ok()?))().map(Box::new);
            if moon.heart.is_none() {
                log::warn!("Odyssey's files: there is no Life-Up Heart to read in them");
            }
        }
        if moon.is_none() {
            log::warn!("Odyssey's files: there is no Power Moon to read in them");
        }
        Ok(Smo { moves, list, hands, joints, cappy, moon })
    }

    /// one of Mario's animations for a skeleton like 3D Land's, `frames` long (half of Odyssey's frames if None, it runs twice
    /// as many a second) and going through it `rounds` times
    pub fn clip(&self, name: &str, called: &str, onto: &[Joint], frames: Option<f32>, rounds: f32, looped: bool) -> Option<Clip> {
        let at = *self.list.get(name)?;
        let b = &self.moves;
        let long = u32_at(b, at + 0x4C)? as f32;
        let frames = frames.unwrap_or((long / 2.0).round()).max(1.0);
        let (tracks, count) = (u64_at(b, at + 0x30)?, u16_at(b, at + 0x58)? as usize);
        let mut moved: Vec<Option<Track>> = vec![None; self.joints.len()];
        for i in 0..count.min(200) {
            let track = Track::read(b, tracks + i * 0x28)?;
            if let Some(joint) = self.joints.iter().position(|joint| joint.name == track.name) {
                moved[joint] = Some(track);
            }
        }
        // a roll starts w/ a hop of 17 of Odyssey's frames: the leap first, then he's round already
        let hop = called == "RollStart";
        // what is left of a spin throw once Cappy flies
        let out = called.starts_with("SpinOut");
        let frames = if hop { HOP / 2.0 + 0.5 } else if out { frames - 5.0 } else { frames };
        let mut round: Vec<Option<Track>> = vec![None; self.joints.len()];
        if hop {
            let at = *self.list.get("Rolling")?;
            let (tracks, count) = (u64_at(b, at + 0x30)?, u16_at(b, at + 0x58)? as usize);
            for i in 0..count.min(200) {
                let track = Track::read(b, tracks + i * 0x28)?;
                if let Some(joint) = self.joints.iter().position(|joint| joint.name == track.name) {
                    round[joint] = Some(track);
                }
            }
        }
        let rest = world(&self.joints, |i| (self.joints[i].turn, self.joints[i].place));
        let onto_rest = world(onto, |i| (onto[i].turn, onto[i].place));
        let source = |name: &str| self.joints.iter().position(|joint| joint.name == name);
        let of: Vec<Option<usize>> = onto.iter().map(|joint| source(if joint.name == "Spine" { "Spine2" } else { &joint.name })).collect();
        let (root, neck, low) = (source("JointRoot")?, source("Head")?, source("Spine1")?);
        let steps = frames.round() as usize;
        let mut turns: Vec<Vec<[f32; 3]>> = vec![Vec::new(); onto.len()];
        let mut places: Vec<Place> = Vec::new();
        let mut sizes: Vec<Vec<Place>> = vec![Vec::new(); onto.len()];
        // where neck and shoulders are on the back, they move on it: more than 3D Land's own do
        let hung: Vec<bool> = onto.iter().map(|joint| ["Head", "ArmL1", "ArmR1"].contains(&joint.name.as_str())).collect();
        let mut hangs: Vec<Vec<Place>> = vec![Vec::new(); onto.len()];
        let mut held: Vec<[f32; 2]> = Vec::new();
        for step in 0..=steps {
            let mut time = step as f32 / steps as f32 * long * rounds;
            if rounds != 1.0 && time > 0.0 {
                time = (time - 0.001) % long;
            }
            let mut moved = &moved;
            if out {
                time = (10.0 + step as f32 * 2.0).min(long);
            }
            if hop {
                time = step as f32 * 2.0;
                if time > long {
                    (moved, time) = (&round, (time - long) % 9.0);
                }
            }
            // in the hop of a roll he's round already
            let doing = if hop && step as f32 * 2.0 > long { "Rolling" } else { name };
            held.extend(self.open_hands(doing, time).map(|open| [if open[0] { 10.0 } else { 0.0 }, if open[1] { -48.0 } else { -58.0 }]));
            let pose = world(&self.joints, |i| match &moved[i] {
                Some(track) => track.at(b, time, &self.joints[i]),
                None => (self.joints[i].turn, self.joints[i].place),
            });
            for (i, joint) in onto.iter().enumerate() {
                let from = source(if joint.name == "Spine" { "Spine2" } else { &joint.name });
                sizes[i].push(from.and_then(|from| moved[from].as_ref()).map_or([1.0; 3], |track| track.size(b, time)));
            }
            let mut now: Vec<Turn> = Vec::with_capacity(onto.len());
            let mut spots: Vec<Place> = Vec::with_capacity(onto.len());
            for (i, joint) in onto.iter().enumerate() {
                let over = joint.parent.map(|parent| now[parent]);
                let turn = match of[i] {
                    // what it turned from its rest, on 3D Land's rest
                    Some(from) => {
                        let mut by = times(&pose[from].0, &turned(&rest[from].0));
                        if joint.name == "Spine" {
                            // one bone there, two here: it goes from the hip to the neck
                            let line = |all: &[(Turn, Place)]| -> Place { std::array::from_fn(|k| all[neck].1[k] - all[low].1[k]) };
                            let straight = apply(&by, line(&rest));
                            by = times(&between(straight, line(&pose)), &by);
                        }
                        times(&by, &onto_rest[i].0)
                    }
                    None => over.map_or(joint.turn, |over| times(&over, &joint.turn)),
                };
                let spot: Place = if joint.name == "JointRoot" {
                    std::array::from_fn(|k| onto_rest[i].1[k] + pose[root].1[k] - rest[root].1[k])
                } else {
                    joint.parent.map_or(joint.place, |parent| {
                        let mut place = joint.place;
                        if let (true, Some(from)) = (hung[i], of[i]) {
                            let on = |pose: &[(Turn, Place)], back: &Turn| apply(&turned(back), std::array::from_fn(|k| pose[from].1[k] - pose[root].1[k]));
                            let (is, was) = (on(&pose, &now[parent]), on(&rest, &onto_rest[parent].0));
                            let off: Place = std::array::from_fn(|k| is[k] - was[k]);
                            hangs[i].push(off);
                            place = std::array::from_fn(|k| place[k] + off[k]);
                        }
                        let by = apply(&now[parent], place);
                        std::array::from_fn(|k| spots[parent][k] + by[k])
                    })
                };
                spots.push(spot);
                now.push(turn);
                if joint.name == "JointRoot" {
                    places.push(spot);
                }
            }
            if hop {
                let over = step as f32 * 4.0 / HOP - 1.0;
                let lift = HOP_HIGH * (1.0 - over * over).max(0.0);
                spots.iter_mut().for_each(|spot| spot[1] += lift);
                if let Some(place) = places.last_mut() {
                    place[1] += lift;
                }
            }
            if called.starts_with("Ledge") && called != "LedgeJump" {
                let of = |name: &str| onto.iter().position(|joint| joint.name == name);
                let arms: Vec<[usize; 3]> = [["ArmL1", "ArmL2", "HandL"], ["ArmR1", "ArmR2", "HandR"]].iter().filter_map(|arm| Some([of(arm[0])?, of(arm[1])?, of(arm[2])?])).collect();
                // his arms are too short for how low he hangs there: up as far as they need
                let lift = arms.iter().map(|&arm| short(&spots, arm)).fold(0.0, f32::max);
                spots.iter_mut().for_each(|spot| spot[1] += lift);
                if let Some(place) = places.last_mut() {
                    place[1] += lift;
                }
                for arm in arms {
                    hold_on(&mut now, &spots, arm);
                }
            }
            // the poles here are square and thicker than Odyssey's, and so is his head: out of them, his hands flat on their sides
            if called.starts_with("SquarePole") || matches!(called, "TreeWait" | "TreeTurn") {
                spots.iter_mut().for_each(|spot| spot[2] -= POLE.0);
                if let Some(place) = places.last_mut() {
                    place[2] -= POLE.0;
                }
                let of = |name: &str| onto.iter().position(|joint| joint.name == name);
                for arm in [["ArmL1", "ArmL2", "HandL"], ["ArmR1", "ArmR2", "HandR"]] {
                    let [Some(upper), Some(lower), Some(hand)] = arm.map(of) else { continue };
                    let at = spots[hand];
                    reach(&mut now, &spots, [upper, lower, hand], [POLE.1.copysign(at[0]), at[1], at[2].max(-POLE.2)]);
                }
            }
            for (i, joint) in onto.iter().enumerate() {
                let over = joint.parent.map(|parent| now[parent]);
                if of[i].is_none() {
                    now[i] = over.map_or(joint.turn, |over| times(&over, &joint.turn));
                }
                let own = over.map_or(now[i], |over| times(&turned(&over), &now[i]));
                let last = turns[i].last().copied();
                turns[i].push(angles(&own, last));
            }
        }
        // the long ones, asleep and so on, move slowly: fewer keys do
        let near = if frames > 150.0 { 4.0 } else { 1.0 };
        // where this one is says which of the shapes of his hands are to be seen
        let parts = (held.len() == steps + 1).then(|| Bone {
            name: PARTS.into(),
            turn: [0, 1, 2].map(|_| vec![(0.0, 0.0, 0.0)]),
            place: Some([0, 1].map(|k| keys(&held.iter().map(|hand| hand[k]).collect::<Vec<_>>(), 0.01, looped))).map(|[x, y]| [x, y, vec![(0.0, 4.0, 0.0)]]),
            moved: None,
            size: None,
        });
        let bones = onto.iter().enumerate().filter(|(i, _)| of[*i].is_some()).map(|(i, joint)| Bone {
            name: joint.name.clone(),
            turn: [0, 1, 2].map(|k| keys(&turns[i].iter().map(|turn| turn[k]).collect::<Vec<_>>(), 0.004 * near, looped)),
            place: (joint.name == "JointRoot").then(|| [0, 1, 2].map(|k| keys(&places.iter().map(|place| place[k]).collect::<Vec<_>>(), 0.05 * near, looped))),
            moved: hung[i].then(|| [0, 1, 2].map(|k| keys(&hangs[i].iter().map(|place| place[k]).collect::<Vec<_>>(), 0.05 * near, looped))),
            size: Some([0, 1, 2].map(|k| keys(&sizes[i].iter().map(|size| size[k]).collect::<Vec<_>>(), 0.004, looped))),
        });
        Some(Clip { name: called.into(), frames, looped, bones: bones.chain(parts).collect() })
    }

    /// whether his left and right hand are open there: the middle finger tells
    fn open_hands(&self, name: &str, time: f32) -> Option<[bool; 2]> {
        let mut open = [false; 2];
        for (k, side) in ["L", "R"].into_iter().enumerate() {
            let (list, b) = self.hands[k].as_ref()?;
            let at = *list.get(name)?;
            let (tracks, count) = (u64_at(b, at + 0x30)?, u16_at(b, at + 0x58)? as usize);
            let time = time.min(u32_at(b, at + 0x4C)? as f32);
            let mut bent = 0.0;
            for i in 0..count.min(40) {
                let track = Track::read(b, tracks + i * 0x28)?;
                if track.name.strip_suffix(side).is_some_and(|finger| ["MiddleFinger1", "MiddleFinger2"].contains(&finger)) {
                    let none = Joint { name: String::new(), parent: None, turn: from_angles([0.0; 3]), place: [0.0; 3] };
                    let turn = track.at(b, time, &none).0;
                    let round = turn[0][0] + turn[1][1] + turn[2][2];
                    bent += ((round - 1.0) / 2.0).clamp(-1.0, 1.0).acos().to_degrees();
                }
            }
            open[k] = bent < 50.0;
        }
        Some(open)
    }
}

/// the hop a roll starts with: how many of Odyssey's frames, and how high
const HOP: f32 = 17.0;
const HOP_HIGH: f32 = 44.0;

/// where the top of an edge he holds on to is, from where he'd stand on it: this high the middle of a hand on it, and this
/// near its corner
const GRIP: (f32, f32) = (7.0, -27.0);

/// how far he moves away from the middle of a square pole, how far from there his hands are to the sides, and at most towards him
const POLE: (f32, f32, f32) = (21.0, 32.0, 12.0);

/// how much higher he has to be for an arm to reach it, not quite stretched
fn short(spots: &[Place], [upper, lower, hand]: [usize; 3]) -> f32 {
    let (from, elbow, at) = (spots[upper], spots[lower], spots[hand]);
    if at[1] >= GRIP.0 {
        return 0.0;
    }
    let long = |a: Place, b: Place| (0..3).map(|k| (a[k] - b[k]) * (a[k] - b[k])).sum::<f32>().sqrt();
    let reach = (long(from, elbow) + long(elbow, at)) * 0.94;
    let (x, z) = (at[0] - from[0], at[2].min(GRIP.1) - from[2]);
    (GRIP.0 - from[1] - (reach * reach - x * x - z * z).max(0.0).sqrt()).max(0.0)
}

/// Odyssey bends his arms so the hands are on the edge, its animations have them lower
fn hold_on(now: &mut [Turn], spots: &[Place], arm: [usize; 3]) {
    let at = spots[arm[2]];
    if at[1] >= GRIP.0 {
        return;
    }
    reach(now, spots, arm, [at[0], GRIP.0, at[2].min(GRIP.1)]);
}

/// bends an arm so its hand is there
fn reach(now: &mut [Turn], spots: &[Place], [upper, lower, hand]: [usize; 3], to: Place) {
    let (from, elbow, at) = (spots[upper], spots[lower], spots[hand]);
    let less = |a: Place, b: Place| -> Place { std::array::from_fn(|k| a[k] - b[k]) };
    let dot = |a: Place, b: Place| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let long = |a: Place| dot(a, a).sqrt().max(1e-4);
    let (a, b) = (long(less(elbow, from)), long(less(at, elbow)));
    let way = less(to, from);
    let far = long(way).clamp((a - b).abs() + 0.5, a + b - 0.5);
    let way = way.map(|v| v / long(less(to, from)));
    // the elbow stays on the side it's on
    let out = less(elbow, from);
    let along = dot(out, way);
    let side: Place = std::array::from_fn(|k| out[k] - way[k] * along);
    let side = side.map(|v| v / long(side));
    let near = (a * a + far * far - b * b) / (2.0 * far);
    let bend = (a * a - near * near).max(0.0).sqrt();
    let new: Place = std::array::from_fn(|k| from[k] + way[k] * near + side[k] * bend);
    let end: Place = std::array::from_fn(|k| from[k] + way[k] * far);
    now[upper] = times(&between(out, less(new, from)), &now[upper]);
    now[lower] = times(&between(less(at, elbow), less(end, new)), &now[lower]);
}

/// the folder w/ the files in it, wherever in a dump the player pointed
pub fn objects(folder: &Path) -> Option<PathBuf> {
    ["", "ObjectData", "romfs/ObjectData", "RomFS/ObjectData", "romFs/ObjectData"].iter().map(|part| folder.join(part)).find(|path| path.join("PlayerAnimation.szs").is_file())
}

pub(crate) fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

pub(crate) fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn u64_at(b: &[u8], at: usize) -> Option<usize> {
    usize::try_from(u64::from_le_bytes(b.get(at..at.checked_add(8)?)?.try_into().ok()?)).ok()
}

fn f32_at(b: &[u8], at: usize) -> Option<f32> {
    u32_at(b, at).map(f32::from_bits)
}

fn name_at(b: &[u8], at: usize) -> Option<String> {
    let at = u64_at(b, at)?;
    let long = u16_at(b, at)? as usize;
    Some(String::from_utf8_lossy(b.get(at + 2..at + 2 + long)?).into_owned())
}

/// Yaz0
pub(crate) fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    unpack_some(d, usize::MAX)
}

/// no more than the first so many bytes of it
pub(crate) fn unpack_some(d: &[u8], most: usize) -> Option<Vec<u8>> {
    if d.get(..4)? != b"Yaz0" {
        return Some(d[..d.len().min(most)].to_vec());
    }
    let size = (u32::from_be_bytes(d.get(4..8)?.try_into().ok()?) as usize).min(most);
    let mut out = Vec::with_capacity(size.min(1 << 28));
    let mut at = 16;
    while out.len() < size {
        let bits = *d.get(at)?;
        at += 1;
        for bit in 0..8 {
            if out.len() >= size {
                break;
            }
            if bits & 0x80 >> bit != 0 {
                out.push(*d.get(at)?);
                at += 1;
                continue;
            }
            let (a, b) = (*d.get(at)? as usize, *d.get(at + 1)? as usize);
            at += 2;
            let back = ((a & 15) << 8 | b) + 1;
            let long = if a >> 4 == 0 {
                at += 1;
                *d.get(at - 1)? as usize + 0x12
            } else {
                (a >> 4) + 2
            };
            for _ in 0..long {
                out.push(*out.get(out.len().checked_sub(back)?)?);
            }
        }
    }
    Some(out)
}

/// one file out of an archive (SARC)
pub(crate) fn file(d: &[u8], name: &str) -> Option<Vec<u8>> {
    if d.get(..4)? != b"SARC" {
        return None;
    }
    let (head, data) = (u16_at(d, 4)? as usize, u32_at(d, 12)? as usize);
    let count = u16_at(d, head + 6)? as usize;
    let names = head + 12 + 16 * count + 8;
    (0..count).find_map(|i| {
        let node = head + 12 + 16 * i;
        let at = names + (u32_at(d, node + 4)? & 0xFF_FFFF) as usize * 4;
        let long = d.get(at..)?.iter().position(|&c| c == 0)?;
        let (from, to) = (u32_at(d, node + 8)? as usize, u32_at(d, node + 12)? as usize);
        (d.get(at..at + long)? == name.as_bytes()).then(|| d.get(data + from..data + to).map(<[u8]>::to_vec))?
    })
}

fn animations(b: &[u8]) -> Option<HashMap<String, usize>> {
    // version 8, what Odyssey uses
    if b.get(..4)? != b"FRES" || u32_at(b, 8)? >> 16 != 8 {
        return None;
    }
    let mut at = u64_at(b, 0x38)?;
    let mut list = HashMap::new();
    for _ in 0..u16_at(b, 0xBE)? {
        if b.get(at..at + 4)? != b"FSKA" {
            return None;
        }
        list.insert(name_at(b, at + 0x10)?, at);
        at += 0x60;
    }
    Some(list)
}

pub(crate) fn skeleton(b: &[u8]) -> Option<Vec<Joint>> {
    if b.get(..4)? != b"FRES" || u32_at(b, 8)? >> 16 != 8 {
        return None;
    }
    let bones = u64_at(b, u64_at(b, 0x28)? + 0x20)?;
    let count = u32_at(b, u64_at(b, bones + 0x10)? + 4)? as usize;
    let bones = u64_at(b, bones + 0x18)?;
    (0..count.min(400))
        .map(|i| {
            let at = bones + 0x60 * i;
            let parent = u16_at(b, at + 0x2A)? as i16;
            let mut turn = [0.0; 4];
            for (k, value) in turn.iter_mut().enumerate() {
                *value = f32_at(b, at + 0x44 + 4 * k)?;
            }
            let turn = if u32_at(b, at + 0x34)? & 0x1000 != 0 { from_angles([turn[0], turn[1], turn[2]]) } else { from_quarter(turn) };
            let place = [f32_at(b, at + 0x54)?, f32_at(b, at + 0x58)?, f32_at(b, at + 0x5C)?];
            Some(Joint { name: name_at(b, at)?, parent: usize::try_from(parent).ok().filter(|&parent| parent < i), turn, place })
        })
        .collect()
}

/// what one bone does in an animation
#[derive(Debug, Clone)]
struct Track {
    name: String,
    curves: usize,
    count: usize,
    base: usize,
    flags: u32,
}

impl Track {
    fn read(b: &[u8], at: usize) -> Option<Track> {
        Some(Track { name: name_at(b, at)?, curves: u64_at(b, at + 8)?, base: u64_at(b, at + 16)?, flags: u32_at(b, at + 24)?, count: *b.get(at + 30)? as usize })
    }

    /// how much it's stretched along its own x, y and z
    fn size(&self, b: &[u8], time: f32) -> Place {
        let mut size = [1.0; 3];
        if self.flags >> 3 & 1 == 1 {
            size = std::array::from_fn(|k| f32_at(b, self.base + 4 * k).unwrap_or(1.0));
        }
        for i in 0..self.count {
            let curve = self.curves + 0x30 * i;
            if let (Some(to @ (4 | 8 | 12)), Some(value)) = (u32_at(b, curve + 0x14), curve_at(b, curve, time)) {
                size[to as usize / 4 - 1] = value;
            }
        }
        size
    }

    fn at(&self, b: &[u8], time: f32, rest: &Joint) -> (Turn, Place) {
        // size, place and turn as the file orders its numbers
        let mut values = [1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0f32];
        let (mut base, mut own) = (self.base, [false; 2]);
        for (bit, to, count) in [(3, 0, 3), (4, 7, 4), (5, 3, 3)] {
            if self.flags >> bit & 1 == 1 {
                for k in 0..count {
                    values[to + k] = f32_at(b, base + 4 * k).unwrap_or(0.0);
                }
                base += 4 * count;
                match bit {
                    4 => own[0] = true,
                    5 => own[1] = true,
                    _ => {}
                }
            }
        }
        for i in 0..self.count {
            let curve = self.curves + 0x30 * i;
            let (Some(to), Some(value)) = (u32_at(b, curve + 0x14), curve_at(b, curve, time)) else { continue };
            match to {
                0x10 | 0x14 | 0x18 => {
                    values[3 + (to as usize - 0x10) / 4] = value;
                    own[1] = true;
                }
                0x20 | 0x24 | 0x28 | 0x2C => {
                    values[7 + (to as usize - 0x20) / 4] = value;
                    own[0] = true;
                }
                _ => {}
            }
        }
        let turn = if own[0] { from_angles([values[7], values[8], values[9]]) } else { rest.turn };
        (turn, if own[1] { [values[3], values[4], values[5]] } else { rest.place })
    }
}

fn curve_at(b: &[u8], at: usize, time: f32) -> Option<f32> {
    let (frames, keys, flags, count) = (u64_at(b, at)?, u64_at(b, at + 8)?, u16_at(b, at + 16)?, u16_at(b, at + 18)? as usize);
    let (scale, offset) = (f32_at(b, at + 0x20)?, f32_at(b, at + 0x24)?);
    let frame = |i: usize| -> Option<f32> {
        match flags & 3 {
            0 => f32_at(b, frames + 4 * i),
            1 => Some(u16_at(b, frames + 2 * i)? as i16 as f32 / 32.0),
            _ => Some(*b.get(frames + i)? as f32),
        }
    };
    let number = |i: usize| -> Option<f32> {
        match flags >> 2 & 3 {
            0 => f32_at(b, keys + 4 * i),
            1 => Some(u16_at(b, keys + 2 * i)? as i16 as f32),
            _ => Some(*b.get(keys + i)? as i8 as f32),
        }
    };
    let time = time.clamp(frame(0)?, frame(count.checked_sub(1)?)?);
    let mut i = 0;
    while i + 2 < count && frame(i + 1)? <= time {
        i += 1;
    }
    let (a, z) = (frame(i)?, frame((i + 1).min(count - 1))?);
    let part = if z > a { ((time - a) / (z - a)).min(1.0) } else { 0.0 };
    let value = match flags >> 4 & 7 {
        0 => number(4 * i)? + part * (number(4 * i + 1)? + part * (number(4 * i + 2)? + part * number(4 * i + 3)?)),
        1 => number(2 * i)? + part * number(2 * i + 1)?,
        2 => {
            let (from, to) = (number(i)?, number((i + 1).min(count - 1))?);
            from + (to - from) * part
        }
        _ => number(if part >= 1.0 { i + 1 } else { i })?,
    };
    Some(value * scale + offset)
}

/// Mario's cap w/ open eyes on it. The picture: the cap's at the left, repeating downwards, the lids' and the pupils' at the right
fn cappy(cap: &[u8], eyes: &[u8], pictures: &[u8], name: &str, tint: [f32; 3]) -> Option<Model> {
    // where the game hangs the eyes on the cap (InitPartsFixInfoEye)
    let hang = |at: Place| [at[0] * 1.5, at[1] * 1.5 + 15.0, at[2] * 1.5 + 42.0];
    let mut whole = Model { corners: Vec::new(), triangles: Vec::new(), texture: vec![0; PICTURE.0 * PICTURE.1 * 2], luigi: None };
    let mut add = |(mut corners, triangles): (Vec<Corner>, Vec<[usize; 3]>), place: &dyn Fn(Corner) -> Corner| {
        let first = whole.corners.len();
        corners.iter_mut().for_each(|corner| *corner = place(*corner));
        whole.corners.extend(corners);
        whole.triangles.extend(triangles.into_iter().map(|triangle| triangle.map(|i| i + first)));
    };
    // everything the cap is made of, its pictures side by side; glass would be black here
    let parts: Vec<(String, String)> = shapes(cap)?.into_iter().filter(|(shape, _)| !shape.contains("Glass")).map(|(shape, picture)| (shape, picture.unwrap_or_default())).collect();
    let mut names: Vec<String> = Vec::new();
    for (_, picture) in &parts {
        if !names.contains(picture) {
            names.push(picture.clone());
        }
    }
    let cells = if names.len() == 1 { 1 } else { 2 };
    for (part, picture) in &parts {
        let which = names.iter().position(|name| name == picture)?.min(3);
        let (left, top) = ((which % cells) as f32, (which / cells) as f32);
        let inside = |v: f32| if cells == 1 { v } else if (0.0..=1.0).contains(&v) { v.clamp(0.01, 0.99) } else { v.rem_euclid(1.0).clamp(0.01, 0.99) };
        let (corners, triangles) = shape(cap, part)?;
        add((corners, triangles), &|c| Corner { uv: [(inside(c.uv[0]) + left) / cells as f32 * 0.498 + 0.001, 1.0 - (inside(c.uv[1]) + top) / cells as f32], ..c });
    }
    for name in ["EyeOpenLeft__EyesMT", "EyeOpenRight__EyesMT"] {
        add(shape(eyes, name)?, &|c| Corner { at: hang(c.at), uv: [0.5 + c.uv[0] * 0.25, 1.0 - c.uv[1] * 0.5], ..c });
    }
    // a quarter wider all round, what's outside is eye white
    let around = |x: f32| (x + 0.25) / 1.5;
    for name in ["EyePupil__EyePupilLeftMT", "EyePupil__EyePupilRightMT"] {
        add(shape(eyes, name)?, &|c| Corner { at: hang(c.at), uv: [0.75 + around(c.uv[0]) * 0.25, 1.0 - around(c.uv[1]) * 0.5], ..c });
    }
    let reds: Vec<Option<Picture>> = names.iter().map(|name| picture(cap, name).or_else(|| picture(pictures, name))).collect();
    let (lids, pupil) = (picture(eyes, "CapManHeroEyes_alb")?, picture(eyes, "CapManHeroEyesEyePupil_alb.0")?);
    const WHITE: [f32; 3] = [246.0; 3];
    for y in 0..PICTURE.1 {
        for x in 0..PICTURE.0 {
            let colour = if x < 256 {
                // Odyssey's light is brighter than 3D Land's
                let wide = 256 / cells;
                let c = match reds.get(x / wide + y / wide * cells).and_then(Option::as_ref) {
                    Some(red) => red.at(((x % wide) as f32 + 0.5) / wide as f32, ((y % wide) as f32 + 0.5) / wide as f32, red.size.0 as f32 / wide as f32),
                    None => [200.0; 4],
                };
                [0, 1, 2].map(|k| c[k] * BRIGHT * tint[k])
            } else if y >= 128 {
                WHITE
            } else if x < 384 {
                let (u, v) = ((x as f32 - 255.5) / 128.0, (y as f32 + 0.5) / 128.0);
                let c = lids.at(u, v, 2.0);
                // the ball at the bottom shines by itself there
                if v > 0.72 { [0, 1, 2].map(|k| c[k] * 1.25) } else { [c[0], c[1], c[2]] }
            } else {
                let (u, v) = ((x as f32 - 383.5) / 128.0 * 1.5 - 0.25, (y as f32 + 0.5) / 128.0 * 1.5 - 0.25);
                if (0.0..1.0).contains(&u) && (0.0..1.0).contains(&v) {
                    let c = pupil.at(u, v, 3.0);
                    let part = c[3] / 255.0;
                    [0, 1, 2].map(|k| c[k] * part + WHITE[k] * (1.0 - part))
                } else {
                    WHITE
                }
            };
            let [r, g, b] = colour.map(|c| c.clamp(0.0, 255.0));
            let word = ((r / 255.0 * 31.0).round() as u16) << 11 | ((g / 255.0 * 63.0).round() as u16) << 5 | (b / 255.0 * 31.0).round() as u16;
            let inside = (0..3).map(|bit| (x >> bit & 1) << (2 * bit) | (y >> bit & 1) << (2 * bit + 1)).sum::<usize>();
            let to = ((y / 8) * (PICTURE.0 / 8) + x / 8) * 64 + inside;
            whole.texture[to * 2..to * 2 + 2].copy_from_slice(&word.to_le_bytes());
        }
    }
    Some(whole)
}

pub(crate) const BRIGHT: f32 = 1.3;

/// the side of the picture `rough` makes: a quarter of it for each part
pub(crate) const ROUGH: usize = 256;

/// the corners of what hangs on one bone each are where that one is
fn hang(b: &[u8], name: &str, corners: &mut [Corner]) -> Option<()> {
    let model = u64_at(b, 0x28)?;
    let at = (0..u16_at(b, model + 0x6A)? as usize).map(|i| u64_at(b, model + 0x30).map(|at| at + 0x70 * i)).find_map(|at| {
        let at = at?;
        (name_at(b, at + 0x10)? == name).then_some(at)
    })?;
    if *b.get(at + 0x66)? > 1 {
        return Some(());
    }
    let joints = skeleton(b)?;
    let all = world(&joints, |i| (joints[i].turn, joints[i].place));
    let (turn, from) = all.get(u16_at(b, at + 0x60)? as usize)?;
    for corner in corners {
        let to = apply(turn, corner.at);
        corner.at = [0, 1, 2].map(|k| to[k] + from[k]);
        corner.normal = apply(turn, corner.normal);
    }
    Some(())
}

/// a picture of a model's, that big
pub(crate) fn paints(packed: &[u8], object: &str, name: &str, [wide, high]: [usize; 2]) -> Option<Vec<[f32; 3]>> {
    let b = file(&unpack(packed)?, &format!("{object}.bfres"))?;
    let from = picture(&b, name)?;
    Some((0..wide * high).map(|i| { let c = from.at(((i % wide) as f32 + 0.5) / wide as f32, ((i / wide) as f32 + 0.5) / high as f32, from.size.0 as f32 / wide as f32); [c[0], c[1], c[2]].map(|v| (v / 255.0).clamp(0.0, 1.0)) }).collect())
}

/// flat models as pictures of so big dots, seen from the front, w/ the picture that's `which` in the file
pub(crate) fn flat(packed: &[u8], object: &str, parts: &[String], which: usize, dot: f32) -> Option<Vec<crate::dots::Sprite>> {
    let b = file(&unpack(packed)?, &format!("{object}.bfres"))?;
    let find = |tag: &[u8], from: usize| b.get(from..)?.windows(4).position(|part| part == tag).map(|at| at + from);
    let bntx = find(b"BNTX", 0)?;
    let mut at = find(b"BRTI", bntx)?;
    for _ in 0..which {
        at = find(b"BRTI", at + 4)?;
    }
    let text = bntx + u64_at(&b, at + 0x60)?;
    let painted = picture(&b, std::str::from_utf8(b.get(text + 2..text + 2 + u16_at(&b, text)? as usize)?).ok()?)?;
    parts.iter().map(|part| {
        let (mut corners, triangles) = shape(&b, part)?;
        let reach = |corners: &[Corner], k: usize| corners.iter().map(|corner| corner.at[k]).fold([f32::MAX, f32::MIN], |[low, high], v| [low.min(v), high.max(v)]);
        let [low, high] = reach(&corners, 0);
        if high - low < 10.0 {
            // built looking along x
            corners.iter_mut().for_each(|corner| corner.at = [corner.at[2], corner.at[1], -corner.at[0]]);
        }
        let (x, y) = (reach(&corners, 0), reach(&corners, 1));
        let count = |[low, high]: [f32; 2]| ((high - low) / dot).round().max(1.0) as i32;
        let (wide, tall) = (count(x), count(y));
        let mut dots = vec![None; (wide * tall) as usize];
        for triangle in triangles {
            let [a, b, c] = triangle.map(|i| &corners[i]);
            let whole = (b.at[0] - a.at[0]) * (c.at[1] - a.at[1]) - (b.at[1] - a.at[1]) * (c.at[0] - a.at[0]);
            if whole.abs() < 1e-3 {
                continue;
            }
            for (i, to) in dots.iter_mut().enumerate() {
                let i = i as i32;
                let at = [x[0] + ((i % wide) as f32 + 0.5) * dot - a.at[0], y[1] - ((i / wide) as f32 + 0.5) * dot - a.at[1]];
                let two = ((b.at[0] - a.at[0]) * at[1] - (b.at[1] - a.at[1]) * at[0]) / whole;
                let one = (at[0] * (c.at[1] - a.at[1]) - at[1] * (c.at[0] - a.at[0])) / whole;
                if one < -1e-3 || two < -1e-3 || one + two > 1.001 {
                    continue;
                }
                let uv: [f32; 2] = std::array::from_fn(|k| a.uv[k] * (1.0 - one - two) + b.uv[k] * one + c.uv[k] * two);
                let (w, h) = painted.size;
                let own = painted.dots[((uv[1].rem_euclid(1.0) * h as f32) as usize).min(h - 1) * w + ((uv[0].rem_euclid(1.0) * w as f32) as usize).min(w - 1)];
                *to = (own[3] > 127).then(|| crate::dots::packed([own[0], own[1], own[2]]));
            }
        }
        Some(crate::dots::Sprite { wide, high: tall, from: [(x[0] / dot).round() as i32, (y[0] / dot).round() as i32], dots })
    }).collect()
}

/// parts of a model w/ fewer corners, those of a cell that size are one, and up to four pictures of theirs side by side in one
pub(crate) fn rough(packed: &[u8], object: &str, parts: &[(&str, &str)], cell: f32) -> Option<(Vec<[crate::solid::Corner; 3]>, Vec<[f32; 3]>)> {
    let b = file(&unpack(packed)?, &format!("{object}.bfres"))?;
    let (mut seen, mut whole) = (Vec::new(), vec![[1.0, 0.86, 0.45]; ROUGH * ROUGH]);
    let mut pictures: Vec<&str> = Vec::new();
    for (_, painted) in parts {
        if !pictures.contains(painted) {
            pictures.push(painted);
        }
    }
    let spot = |i: usize| spot(pictures.len(), i);
    for (part, painted) in parts {
        let missing = |what: &str| log::warn!("bosses: {part}: {what}");
        let Some((mut corners, triangles)) = shape(&b, part) else {
            missing("no such shape");
            return None;
        };
        if hang(&b, part, &mut corners).is_none() {
            missing("no bones");
            return None;
        }
        // eyes are small
        let cell = if part.contains("ye") { cell / 3.0 } else { cell };
        let i = pictures.iter().position(|name| name == painted)?;
        let from = spot(i);
        if let Some(plain) = painted.strip_prefix('#').and_then(|plain| u32::from_str_radix(plain, 16).ok()) {
            for (x, y) in (0..from[3]).flat_map(|y| (0..from[2]).map(move |x| (x, y))) {
                whole[(from[1] + y) * ROUGH + from[0] + x] = [16, 8, 0].map(|k| (plain >> k & 255) as f32 / 255.0);
            }
        } else if !painted.is_empty() {
            let painted = picture(&b, painted)?;
            for (x, y) in (0..from[3]).flat_map(|y| (0..from[2]).map(move |x| (x, y))) {
                let c = painted.at((x as f32 + 0.5) / from[2] as f32, (y as f32 + 0.5) / from[3] as f32, painted.size.0 as f32 / from[2] as f32);
                // stone keeps more of its color than cloth in the game's light
                let grey = (c[0] + c[1] + c[2]) / 3.0;
                whole[(from[1] + y) * ROUGH + from[0] + x] = [0, 1, 2].map(|k| ((grey + (c[k] - grey) * 1.5) / 255.0 * 0.92).clamp(0.0, 1.0));
            }
        }
        let key = |corner: &Corner| corner.at.map(|v| (v / cell).round() as i32);
        // a seam in the picture stays one: the same place, but not the same spot in it
        let where_ = |corner: &Corner| corner.uv.map(|v| (v * 7.0).floor() as i32);
        let mut cells: HashMap<[i32; 3], ([f32; 6], f32)> = HashMap::new();
        let mut spots: HashMap<([i32; 3], [i32; 2]), ([f32; 2], f32)> = HashMap::new();
        for corner in &corners {
            let (sum, count) = cells.entry(key(corner)).or_default();
            for (sum, v) in sum.iter_mut().zip(corner.at.iter().chain(&corner.normal)) {
                *sum += v;
            }
            *count += 1.0;
            let (sum, count) = spots.entry((key(corner), where_(corner))).or_default();
            (sum[0], sum[1], *count) = (sum[0] + corner.uv[0], sum[1] + corner.uv[1], *count + 1.0);
        }
        for triangle in triangles {
            let three = triangle.map(|i| &corners[i]);
            let keys = three.map(key);
            if keys[0] == keys[1] || keys[1] == keys[2] || keys[0] == keys[2] {
                continue;
            }
            seen.push(three.map(|corner| {
                let (sum, count) = &cells[&key(corner)];
                let (uv, many) = &spots[&(key(corner), where_(corner))];
                let of = |from: usize| [0, 1, 2].map(|k| sum[from + k] / count);
                // from the top left there, from the bottom left on the 3DS
                let (u, v) = ((uv[0] / many).clamp(0.004, 0.996), (uv[1] / many).clamp(0.004, 0.996));
                crate::solid::Corner { at: of(0), up: crate::solid::unit(of(3)), uv: [(from[0] as f32 + u * from[2] as f32) / ROUGH as f32, 1.0 - (from[1] as f32 + v * from[3] as f32) / ROUGH as f32], tint: [1.0; 3] }
            }));
        }
    }
    Some((seen, whole))
}

/// somebody of Odyssey's who moves: the corners of the model as the game's copy of it has them, what each hangs on, and the
/// animations. `parts` are shapes w/ their pictures, like for `rough`
pub(crate) struct Puppet {
    file: Vec<u8>,
    joints: Vec<Joint>,
    list: HashMap<String, usize>,
    /// each once, in the order `solid::model_with` finds them: the bones, how much of each, where it is and looks from there
    corners: Vec<Vec<(usize, f32, Place, Place)>>,
    /// which of its shapes each is of
    whose: Vec<usize>,
    pub(crate) seen: Vec<[crate::solid::Corner; 3]>,
    pub(crate) painted: Vec<[f32; 3]>,
    size: f32,
    low: f32,
}

/// how a puppet stands: every bone's turn, place and size
pub(crate) type Stance = Vec<(Turn, Place, Place)>;

impl Puppet {
    pub(crate) fn open(packed: &[u8], object: &str, parts: &[(&str, &str)], cell: f32, size: f32) -> Option<Puppet> {
        let file = file(&unpack(packed)?, &format!("{object}.bfres"))?;
        let joints = skeleton(&file)?;
        let rest = world(&joints, |i| (joints[i].turn, joints[i].place));
        let (_, painted) = rough(packed, object, parts, cell)?;
        let mut pictures: Vec<&str> = Vec::new();
        for (_, picture) in parts {
            if !pictures.contains(picture) {
                pictures.push(picture);
            }
        }
        let mut puppet = Puppet { file, joints, list: HashMap::new(), corners: Vec::new(), whose: Vec::new(), seen: Vec::new(), painted, size, low: 0.0 };
        puppet.list = animations(&puppet.file)?;
        let b = &puppet.file;
        let mut known: HashMap<Vec<u32>, ()> = HashMap::new();
        for (which, (part, picture)) in parts.iter().enumerate() {
            let (mut corners, triangles) = shape(b, part)?;
            let held = held(b, part, corners.len())?;
            if held.1 {
                // these are kept as seen from their bone
                for (corner, holds) in corners.iter_mut().zip(&held.0) {
                    let (turn, from) = rest.get(holds.first()?.0)?;
                    let to = apply(turn, corner.at);
                    corner.at = [0, 1, 2].map(|k| to[k] + from[k]);
                    corner.normal = apply(turn, corner.normal);
                }
            }
            let cell = if part.contains("ye") { cell / 3.0 } else { cell };
            let from = spot(pictures.len(), pictures.iter().position(|name| name == picture)?);
            // one corner for each cell, the first that's in it
            let mut firsts: HashMap<([i32; 3], [i32; 2]), usize> = HashMap::new();
            let mut places: HashMap<[i32; 3], usize> = HashMap::new();
            let key = |corner: &Corner| corner.at.map(|v| (v / cell).round() as i32);
            for (i, corner) in corners.iter().enumerate() {
                places.entry(key(corner)).or_insert(i);
                firsts.entry((key(corner), corner.uv.map(|v| (v * 7.0).floor() as i32))).or_insert(i);
            }
            for triangle in triangles {
                let keys = triangle.map(|i| key(&corners[i]));
                if keys[0] == keys[1] || keys[1] == keys[2] || keys[0] == keys[2] {
                    continue;
                }
                let three = triangle.map(|i| {
                    let (at, uv) = (places[&key(&corners[i])], corners[firsts[&(key(&corners[i]), corners[i].uv.map(|v| (v * 7.0).floor() as i32))]].uv);
                    let (u, v) = (uv[0].rem_euclid(1.0).clamp(0.004, 0.996), uv[1].rem_euclid(1.0).clamp(0.004, 0.996));
                    (at, crate::solid::Corner { at: corners[at].at.map(|v| v * size), up: crate::solid::unit(corners[at].normal), uv: [(from[0] as f32 + u * from[2] as f32) / ROUGH as f32, 1.0 - (from[1] as f32 + v * from[3] as f32) / ROUGH as f32], tint: [1.0; 3] })
                });
                for (at, corner) in &three {
                    let name: Vec<u32> = corner.at.iter().chain(&corner.up).chain(&corner.uv).map(|v| v.to_bits()).collect();
                    if known.insert(name, ()).is_none() {
                        let own = &corners[*at];
                        let holds = held.0[*at].iter().map(|&(joint, much)| {
                            let (turn, from) = &rest[joint];
                            let back = turned(turn);
                            (joint, much, apply(&back, [0, 1, 2].map(|k| own.at[k] - from[k])), apply(&back, own.normal))
                        });
                        puppet.corners.push(holds.collect());
                        puppet.whose.push(which);
                    }
                }
                puppet.seen.push(three.map(|(_, corner)| corner));
            }
        }
        puppet.low = puppet.seen.iter().flatten().map(|corner| corner.at[1]).fold(f32::MAX, f32::min);
        Some(puppet)
    }

    pub(crate) fn count(&self) -> usize {
        self.corners.len()
    }

    /// how long that animation is, in Odyssey's frames (60 a second)
    pub(crate) fn long(&self, name: &str) -> Option<f32> {
        u32_at(&self.file, *self.list.get(name)? + 0x4C).map(|long| long as f32)
    }

    pub(crate) fn stance(&self, name: &str, time: f32) -> Option<Stance> {
        let (at, b) = (*self.list.get(name)?, &self.file);
        let (tracks, count) = (u64_at(b, at + 0x30)?, u16_at(b, at + 0x58)? as usize);
        let mut own: Vec<(Turn, Place, Place)> = self.joints.iter().map(|joint| (joint.turn, joint.place, [1.0; 3])).collect();
        for i in 0..count.min(400) {
            let track = Track::read(b, tracks + i * 0x28)?;
            if let Some(joint) = self.joints.iter().position(|joint| joint.name == track.name) {
                let (turn, place) = track.at(b, time, &self.joints[joint]);
                own[joint] = (turn, place, track.size(b, time));
            }
        }
        // a bone's size is for all that hangs on it
        let mut all: Stance = Vec::with_capacity(own.len());
        for (joint, (turn, place, size)) in self.joints.iter().zip(own) {
            all.push(match joint.parent {
                Some(parent) => {
                    let (over, from, big) = all[parent];
                    let moved = apply(&over, [0, 1, 2].map(|k| place[k] * big[k]));
                    (times(&over, &turn), [0, 1, 2].map(|k| from[k] + moved[k]), [0, 1, 2].map(|k| size[k] * big[k]))
                }
                None => (turn, place, size),
            });
        }
        Some(all)
    }

    /// between two stances
    pub(crate) fn mixed(from: &Stance, to: &Stance, part: f32) -> Stance {
        let between = |a: Place, b: Place| -> Place { [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * part) };
        from.iter().zip(to).map(|(a, b)| {
            let columns: [Place; 3] = [0, 1, 2].map(|k| between([a.0[0][k], a.0[1][k], a.0[2][k]], [b.0[0][k], b.0[1][k], b.0[2][k]]));
            let x = crate::solid::unit(columns[0]);
            let along = crate::solid::dot(x, columns[1]);
            let y = crate::solid::unit([0, 1, 2].map(|k| columns[1][k] - x[k] * along));
            let z = crate::solid::cross(x, y);
            ([0, 1, 2].map(|k| [x[k], y[k], z[k]]), between(a.1, b.1), between(a.2, b.2))
        }).collect()
    }

    /// every corner's place and where it looks, as the game's copy keeps them (36 bytes each, picture and tint stay)
    /// the top of what hangs on that bone, in the middle, as seen from the bone
    pub(crate) fn top(&self, bone: &str) -> Option<Place> {
        let which = self.joints.iter().position(|joint| joint.name == bone)?;
        let (turn, place) = world(&self.joints, |i| (self.joints[i].turn, self.joints[i].place))[which];
        let from = self.corners.iter().filter_map(|holds| holds.iter().find(|hold| hold.0 == which && hold.1 > 0.5)).map(|hold| {
            let to = apply(&turn, hold.2);
            [0, 1, 2].map(|k| to[k] + place[k])
        });
        let high = from.filter(|at| at[0].abs() < 8.0).max_by(|a, b| a[1].total_cmp(&b[1]))?;
        log::debug!("smo: the top of {bone} is at {high:.0?}, it at {place:.0?}");
        Some(apply(&turned(&turn), [0, 1, 2].map(|k| [0.0, high[1], high[2]][k] - place[k])))
    }

    /// how far from that bone something on it is while nothing moves
    pub(crate) fn rest(&self, bone: &str, from: Place) -> Option<Place> {
        let which = self.joints.iter().position(|joint| joint.name == bone)?;
        Some(apply(&world(&self.joints, |i| (self.joints[i].turn, self.joints[i].place))[which].0, from))
    }

    /// where something on that bone is, that far from it
    pub(crate) fn on(&self, stance: &Stance, bone: &str, from: Place) -> Option<Place> {
        let (turn, place, _) = stance.get(self.joints.iter().position(|joint| joint.name == bone)?)?;
        let to = apply(turn, from);
        Some([0, 1, 2].map(|k| (to[k] + place[k]) * self.size))
    }

    /// the corners as it stands there, w/ some of its shapes away
    pub(crate) fn write(&self, stance: &Stance, corners: &mut [u8], away: &[usize]) {
        for ((holds, whose), out) in self.corners.iter().zip(&self.whose).zip(corners.chunks_exact_mut(36)) {
            if away.contains(whose) {
                out[..12].fill(0);
                continue;
            }
            let (mut at, mut up) = ([0.0f32; 3], [0.0f32; 3]);
            for (joint, much, from, looks) in holds {
                let (turn, place, size) = &stance[*joint];
                let (to, look) = (apply(turn, [0, 1, 2].map(|k| from[k] * size[k])), apply(turn, *looks));
                for k in 0..3 {
                    at[k] += (to[k] + place[k]) * much;
                    up[k] += look[k] * much;
                }
            }
            let up = crate::solid::unit(up);
            for (k, v) in at.map(|v| v * self.size).into_iter().chain(up).enumerate() {
                out[4 * k..4 * k + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
    }

    /// how far under its own middle it goes as it stands there
    pub(crate) fn low(&self) -> f32 {
        self.low
    }
}

/// what each corner of a shape hangs on and how much, and whether they're kept as seen from their one bone
fn held(b: &[u8], name: &str, many: usize) -> Option<(Vec<Vec<(usize, f32)>>, bool)> {
    let model = u64_at(b, 0x28)?;
    let at = (0..u16_at(b, model + 0x6A)? as usize).map(|i| u64_at(b, model + 0x30).map(|at| at + 0x70 * i)).find_map(|at| {
        let at = at?;
        (name_at(b, at + 0x10)? == name).then_some(at)
    })?;
    let count = *b.get(at + 0x66)? as usize;
    if count == 0 {
        return Some((vec![vec![(u16_at(b, at + 0x60)? as usize, 1.0)]; many], true));
    }
    // the numbers at the corners are places in a list of bones
    let list = u64_at(b, u64_at(b, model + 0x20)? + 0x20)?;
    let vertices = u64_at(b, at + 0x18)?;
    let data = u64_at(b, u64_at(b, 0x90)? + 8)?;
    let mut places = Vec::new();
    let mut place = data + u32_at(b, vertices + 0x50)? as usize;
    for i in 0..*b.get(vertices + 0x55)? as usize {
        places.push((place, u32_at(b, u64_at(b, vertices + 0x40)? + 16 * i)? as usize));
        place = (place + u32_at(b, u64_at(b, vertices + 0x38)? + 16 * i)? as usize).next_multiple_of(8);
    }
    let from = u64_at(b, vertices + 0x10)?;
    let find = |name: &str| (0..*b.get(vertices + 0x54)? as usize).map(|i| from + 16 * i).find(|&at| name_at(b, at).as_deref() == Some(name)).and_then(|at| {
        let (start, stride) = *places.get(u16_at(b, at + 14)? as usize)?;
        Some((u16_at(b, at + 8)?, start + u16_at(b, at + 12)? as usize, stride))
    });
    let wide = |format: u16| match format >> 8 { 0x02 => 1, 0x09 => 2, 0x0B => 4, _ => 0 };
    let (bones, much) = (find("_i0")?, find("_w0"));
    let holds: Option<Vec<Vec<(usize, f32)>>> = (0..many)
        .map(|i| {
            let mut all = Vec::new();
            for k in 0..count.min(wide(bones.0)) {
                let share = match much {
                    Some(much) if count > 1 && k < wide(much.0) => *b.get(much.1 + much.2 * i + k)? as f32 / 255.0,
                    _ => if k == 0 { 1.0 } else { 0.0 },
                };
                if share > 0.0 {
                    all.push((u16_at(b, list + 2 * *b.get(bones.1 + bones.2 * i + k)? as usize)? as usize, share));
                }
            }
            let sum: f32 = all.iter().map(|one| one.1).sum();
            all.iter_mut().for_each(|one| one.1 /= sum);
            (!all.is_empty()).then_some(all)
        })
        .collect();
    Some((holds?, count == 1))
}

/// from where in the whole picture, and how wide and high: one has it all, w/ less than four the first has most of it
fn spot(many: usize, i: usize) -> [usize; 4] {
    match (many, i) {
        (1, _) => [0, 0, ROUGH, ROUGH],
        (2 | 3, 0) => [0, 0, ROUGH, ROUGH / 4 * 3],
        (2 | 3, i) => [(i - 1) * ROUGH / 4, ROUGH / 4 * 3, ROUGH / 4, ROUGH / 4],
        (_, i) => [i % 2 * ROUGH / 2, i / 2 % 2 * ROUGH / 2, ROUGH / 2, ROUGH / 2],
    }
}

/// a land's shapes by what they're made of, their places in pictures as they are (those go on and on), w/ fewer corners where
/// `cell` gives a size for that
pub(crate) fn land(packed: &[u8], object: &str, cell: &dyn Fn(&str) -> Option<f32>) -> Option<Vec<(String, Vec<[crate::solid::Corner; 3]>)>> {
    let b = file(&unpack(packed)?, &format!("{object}.bfres"))?;
    let model = u64_at(&b, 0x28)?;
    let names: Vec<String> = (0..u16_at(&b, model + 0x6A)? as usize).filter_map(|i| name_at(&b, u64_at(&b, model + 0x30)? + 0x70 * i + 0x10)).collect();
    let mut out: Vec<(String, Vec<[crate::solid::Corner; 3]>)> = Vec::new();
    for name in names {
        let made = name.rsplit("__").next()?.to_owned();
        let Some(cell) = cell(&made) else { continue };
        let Some((mut corners, triangles)) = shape(&b, &name) else {
            log::warn!("kingdoms: {object}: {name} isn't what it should be");
            continue;
        };
        hang(&b, &name, &mut corners)?;
        let key = |corner: &Corner| corner.at.map(|v| (v / cell.max(0.01)).round() as i32);
        let mut cells: HashMap<[i32; 3], (Place, f32)> = HashMap::new();
        if cell > 0.0 {
            for corner in &corners {
                let (sum, count) = cells.entry(key(corner)).or_default();
                (*sum, *count) = ([0, 1, 2].map(|k| sum[k] + corner.at[k]), *count + 1.0);
            }
        }
        let mut seen = Vec::new();
        for triangle in triangles {
            let three = triangle.map(|i| &corners[i]);
            let keys = three.map(key);
            if cell > 0.0 && (keys[0] == keys[1] || keys[1] == keys[2] || keys[0] == keys[2]) {
                continue;
            }
            seen.push([0, 1, 2].map(|i| {
                let at = cells.get(&keys[i]).map_or(three[i].at, |(sum, count)| sum.map(|v| v / count));
                crate::solid::Corner { at, up: crate::solid::unit(three[i].normal), uv: [three[i].uv[0], 1.0 - three[i].uv[1]], tint: [1.0; 3] }
            }));
        }
        match out.iter_mut().find(|(same, _)| *same == made) {
            Some((_, all)) => all.extend(seen),
            None => out.push((made, seen)),
        }
    }
    Some(out)
}

/// what can be touched of a thing, each w/ its kind
pub(crate) fn felt(packed: &[u8], object: &str) -> Option<Vec<([Place; 3], u16)>> {
    let b = file(&unpack(packed)?, &format!("{object}.kcl"))?;
    let word = |at: usize| u32_at(&b, at).map(|v| v as usize);
    let three = |at: usize| Some([f32_at(&b, at)?, f32_at(&b, at + 4)?, f32_at(&b, at + 8)?]);
    let (list, count) = (word(8)?, word(12)?);
    let cross = |a: Place, b: Place| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let dot = |a: Place, b: Place| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let mut out = Vec::new();
    for i in 0..count {
        let from = word(list + 4 * i)?;
        // where that is said from the list's place in some
        let from = if from < b.len() { from } else { list + 4 * i };
        let [spots, ways, prisms, tree] = [0, 1, 2, 3].map(|k| word(from + 4 * k).map(|at| at + from));
        let (spots, ways, prisms, tree) = (spots?, ways?, prisms?, tree?);
        for at in (prisms..tree.saturating_sub(19)).step_by(20) {
            let number = |k: usize| u16_at(&b, at + 4 + 2 * k).map(|v| v as usize);
            let long = f32_at(&b, at)?;
            let first = three(spots + 12 * number(0)?)?;
            let (up, one, two, far) = (three(ways + 12 * number(1)?)?, three(ways + 12 * number(2)?)?, three(ways + 12 * number(3)?)?, three(ways + 12 * number(4)?)?);
            let (along_one, along_two) = (cross(one, up), cross(two, up));
            let (a, z) = (dot(along_two, far), dot(along_one, far));
            if a.abs() < 1e-6 || z.abs() < 1e-6 {
                continue;
            }
            let on = |way: Place, by: f32| [0, 1, 2].map(|k| first[k] + way[k] * by);
            let (second, third) = (on(along_two, long / a), on(along_one, long / z));
            let around = cross([0, 1, 2].map(|k| second[k] - first[k]), [0, 1, 2].map(|k| third[k] - first[k]));
            out.push((if dot(around, up) > 0.0 { [first, second, third] } else { [first, third, second] }, u16_at(&b, at + 14)?));
        }
    }
    Some(out)
}

/// a picture as the 3DS wants it, 565 in tiles
pub(crate) fn tiled((wide, high): (usize, usize), colour: impl Fn(usize, usize) -> [f32; 3]) -> Vec<u8> {
    let mut out = vec![0; wide * high * 2];
    for (x, y) in (0..high).flat_map(|y| (0..wide).map(move |x| (x, y))) {
        let [r, g, b] = colour(x, y).map(|c| c.clamp(0.0, 255.0));
        let word = ((r / 255.0 * 31.0).round() as u16) << 11 | ((g / 255.0 * 63.0).round() as u16) << 5 | (b / 255.0 * 31.0).round() as u16;
        let inside = (0..3).map(|bit| (x >> bit & 1) << (2 * bit) | (y >> bit & 1) << (2 * bit + 1)).sum::<usize>();
        let to = ((y / 8) * (wide / 8) + x / 8) * 64 + inside;
        out[to * 2..to * 2 + 2].copy_from_slice(&word.to_le_bytes());
    }
    out
}

/// a Power Moon. The picture: its body's, squeezed a little, and a dark strip at the right for the eyes
fn moon(b: &[u8]) -> Option<Moon> {
    const BODY: usize = 240;
    let (mut corners, mut triangles) = shape(b, "Shine__BodyMT")?;
    corners.iter_mut().for_each(|corner| corner.uv = [corner.uv[0] * BODY as f32 / 256.0, 1.0 - corner.uv[1]]);
    let first = corners.len();
    let (eyes, more) = shape(b, "Shine__EyeMT")?;
    corners.extend(eyes.into_iter().map(|corner| Corner { uv: [0.97, 0.5], ..corner }));
    triangles.extend(more.into_iter().map(|triangle| triangle.map(|i| i + first)));
    let body = picture(b, "ShineBody_alb")?;
    let gold = |x: usize, y: usize| {
        if x >= BODY {
            return [12.0; 3];
        }
        // its file is grey, each kingdom gives it a colour
        let c = body.at((x as f32 + 0.5) / BODY as f32, (y as f32 + 0.5) / 256.0, 1.0);
        let light = 105.0 + (c[0] + c[1] + c[2]) / 3.0 * 0.55;
        [light * 1.35, light * 1.08, light * 0.2]
    };
    let blue = |x: usize, y: usize| {
        let c = gold(x, y);
        [c[0] * 0.25, c[0] * 0.55, c[0] * 0.95]
    };
    Some(Moon { corners, triangles, pictures: [tiled(MOON_PICTURE, gold), tiled(MOON_PICTURE, blue)], heart: None })
}

/// a Life-Up Heart
fn heart(b: &[u8]) -> Option<Moon> {
    let (mut corners, triangles) = shape(b, "LifeMaxUpItem__BodyMT")?;
    corners.iter_mut().for_each(|corner| corner.uv[1] = 1.0 - corner.uv[1]);
    let body = picture(b, "LifeMaxUpItemBody_alb")?;
    let colour = |x: usize, y: usize| {
        let c = body.at((x as f32 + 0.5) / 256.0, (y as f32 + 0.5) / 256.0, 1.0);
        [c[0], c[1], c[2]]
    };
    Some(Moon { corners, triangles, pictures: [tiled(MOON_PICTURE, colour), Vec::new()], heart: None })
}

/// one shape of a model, as it stands before any bone moves
fn shape(b: &[u8], name: &str) -> Option<(Vec<Corner>, Vec<[usize; 3]>)> {
    let model = u64_at(b, 0x28)?;
    let data = u64_at(b, u64_at(b, 0x90)? + 8)?;
    let at = (0..u16_at(b, model + 0x6A)? as usize).map(|i| u64_at(b, model + 0x30).map(|at| at + 0x70 * i)).find_map(|at| {
        let at = at?;
        (name_at(b, at + 0x10)? == name).then_some(at)
    })?;
    let (vertices, mesh) = (u64_at(b, at + 0x18)?, u64_at(b, at + 0x20)?);
    let word = |i: usize| u32_at(b, mesh + 0x20 + 4 * i).map(|word| word as usize);
    // a list of triangles by 16-bit numbers
    let (from, count, first) = (data + word(0)?, word(3)?, word(4)?);
    if (word(1)?, word(2)?) != (3, 1) {
        return None;
    }
    let (list, buffers, vertex_count) = (u64_at(b, vertices + 0x10)?, *b.get(vertices + 0x55)? as usize, u32_at(b, vertices + 0x58)? as usize);
    let mut places = Vec::new();
    let mut place = data + u32_at(b, vertices + 0x50)? as usize;
    for i in 0..buffers {
        places.push((place, u32_at(b, u64_at(b, vertices + 0x40)? + 16 * i)? as usize));
        place = (place + u32_at(b, u64_at(b, vertices + 0x38)? + 16 * i)? as usize).next_multiple_of(8);
    }
    let find = |name: &str| {
        (0..*b.get(vertices + 0x54)? as usize).map(|i| list + 16 * i).find(|&at| name_at(b, at).as_deref() == Some(name)).and_then(|at| {
            let (start, stride) = *places.get(u16_at(b, at + 14)? as usize)?;
            Some((u16_at(b, at + 8)?, start + u16_at(b, at + 12)? as usize, stride))
        })
    };
    // some have no place in a picture: zeros anywhere do
    let (place, normal, uv) = (find("_p0")?, find("_n0")?, find("_u0"));
    if ![0x1805, 0x1505].contains(&place.0) || normal.0 != 0x0E02 || vertex_count > 0x10000 || count > 0x20000 {
        return None;
    }
    let corners: Option<Vec<Corner>> = (0..vertex_count)
        .map(|i| {
            let at = place.1 + place.2 * i;
            let packed = u32_at(b, normal.1 + normal.2 * i)?;
            let at_uv = uv.map_or(0, |uv| uv.1 + uv.2 * i);
            let uv = match uv.map_or(0, |uv| uv.0) {
                0 => [0.0; 2],
                0x1705 => [f32_at(b, at_uv)?, f32_at(b, at_uv + 4)?],
                0x1205 => [half(u16_at(b, at_uv)?), half(u16_at(b, at_uv + 2)?)],
                0x0901 => [*b.get(at_uv)? as f32 / 255.0, *b.get(at_uv + 1)? as f32 / 255.0],
                0x1201 => [u16_at(b, at_uv)? as f32 / 65535.0, u16_at(b, at_uv + 2)? as f32 / 65535.0],
                0x1202 => [u16_at(b, at_uv)? as i16 as f32 / 32767.0, u16_at(b, at_uv + 2)? as i16 as f32 / 32767.0],
                _ => return None,
            };
            let normal = [0, 10, 20].map(|bit| ((packed >> bit << 22) as i32 >> 22) as f32 / 511.0);
            let at = if place.0 == 0x1805 { [f32_at(b, at)?, f32_at(b, at + 4)?, f32_at(b, at + 8)?] } else { [half(u16_at(b, at)?), half(u16_at(b, at + 2)?), half(u16_at(b, at + 4)?)] };
            Some(Corner { at, normal, uv })
        })
        .collect();
    let corners = corners?;
    let triangles: Option<Vec<[usize; 3]>> = (0..count / 3)
        .map(|i| {
            let corner = |k: usize| Some(u16_at(b, from + 2 * (3 * i + k))? as usize + first).filter(|&i| i < vertex_count);
            Some([corner(0)?, corner(1)?, corner(2)?])
        })
        .collect();
    Some((corners, triangles?))
}

fn half(bits: u16) -> f32 {
    let (sign, power, rest) = (if bits >> 15 == 1 { -1.0 } else { 1.0 }, bits >> 10 & 31, (bits & 1023) as f32);
    sign * if power == 0 { rest * 2f32.powi(-24) } else { (1.0 + rest / 1024.0) * 2f32.powi(power as i32 - 15) }
}

/// a picture, red green blue and how solid, from the top left
pub(crate) struct Picture {
    pub(crate) size: (usize, usize),
    dots: Vec<[u8; 4]>,
}

impl Picture {
    /// the colour there, taken from the middle of so many dots across
    pub(crate) fn at(&self, u: f32, v: f32, over: f32) -> [f32; 4] {
        let (w, h) = self.size;
        let mut sum = [0.0; 4];
        for (dx, dy) in [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)] {
            let x = (u * w as f32 + dx * over).floor().rem_euclid(w as f32) as usize;
            let y = (v * h as f32 + dy * over).floor().rem_euclid(h as f32) as usize;
            for (sum, part) in sum.iter_mut().zip(self.dots[y.min(h - 1) * w + x.min(w - 1)]) {
                *sum += part as f32 / 4.0;
            }
        }
        sum
    }
}

/// a texture (BC1 or BC3) out of the ones in a model's file, in the Switch's order of blocks
pub(crate) fn picture(b: &[u8], name: &str) -> Option<Picture> {
    let find = |tag: &[u8], from: usize| b.get(from..)?.windows(4).position(|part| part == tag).map(|at| at + from);
    let bntx = find(b"BNTX", 0)?;
    let mut at = find(b"BRTI", bntx)?;
    while {
        let text = bntx + u64_at(b, at + 0x60)?;
        b.get(text + 2..text + 2 + name.len())? != name.as_bytes() || u16_at(b, text)? as usize != name.len()
    } {
        at = find(b"BRTI", at + 4)?;
    }
    let (w, h, high) = (u32_at(b, at + 0x24)? as usize, u32_at(b, at + 0x28)? as usize, 1usize << (u32_at(b, at + 0x34)? & 7));
    let solid = match u32_at(b, at + 0x1C)? >> 8 {
        0x1A => false,
        0x1C => true,
        0x0B if w > 0 && h > 0 && w <= 2048 && h <= 2048 => {
            // plain RGBA, as the flat things have it
            let (start, wide) = (bntx + u64_at(b, bntx + u64_at(b, at + 0x70)?)?, (w * 4).div_ceil(64));
            let dots: Option<Vec<[u8; 4]>> = (0..w * h).map(|i| {
                let (x, y) = (i % w * 4, i / w);
                let from = start + (y / (8 * high) * wide * high + x / 64 * high + y / 8 % high) * 512 + (x % 64 / 32) * 256 + (y % 8 / 2) * 64 + (x % 32 / 16) * 32 + (y % 2) * 16 + x % 16;
                b.get(from..from + 4)?.try_into().ok()
            }).collect();
            return Some(Picture { size: (w, h), dots: dots? });
        }
        _ => return None,
    };
    let start = bntx + u64_at(b, bntx + u64_at(b, at + 0x70)?)?;
    if w == 0 || h == 0 || w > 2048 || h > 2048 || w % 4 != 0 || h % 4 != 0 {
        return None;
    }
    let size = if solid { 16 } else { 8 };
    let wide = (w / 4 * size).div_ceil(64);
    let mut dots = vec![[0u8; 4]; w * h];
    for (bx, by) in (0..h / 4).flat_map(|y| (0..w / 4).map(move |x| (x, y))) {
        let x = bx * size;
        let block = (by / (8 * high) * wide * high + x / 64 * high + by / 8 % high) * 512;
        let mut from = start + block + (x % 64 / 32) * 256 + (by % 8 / 2) * 64 + (x % 32 / 16) * 32 + (by % 2) * 16 + x % 16;
        let mut clear = [255u8; 16];
        if solid {
            let (a, z) = (*b.get(from)? as u32, *b.get(from + 1)? as u32);
            let bits = u64_at(b, from)? as u64 >> 16;
            for (i, clear) in clear.iter_mut().enumerate() {
                *clear = match (bits >> (3 * i) & 7) as u32 {
                    0 => a,
                    1 => z,
                    k if a > z => ((8 - k) * a + (k - 1) * z) / 7,
                    6 => 0,
                    7 => 255,
                    k => ((6 - k) * a + (k - 1) * z) / 5,
                } as u8;
            }
            from += 8;
        }
        let (a, z, bits) = (u16_at(b, from)?, u16_at(b, from + 2)?, u32_at(b, from + 4)?);
        let full = |c: u16| [(c >> 11) as u32 * 255 / 31, (c >> 5 & 63) as u32 * 255 / 63, (c & 31) as u32 * 255 / 31];
        let (one, two) = (full(a), full(z));
        let mix = |i: u32, j: u32| [0, 1, 2].map(|k| (one[k] * i + two[k] * j) / (i + j));
        let colours = if solid || a > z { [one, two, mix(2, 1), mix(1, 2)] } else { [one, two, mix(1, 1), [0; 3]] };
        for i in 0..16 {
            let c = colours[(bits >> (2 * i) & 3) as usize];
            dots[(by * 4 + i / 4) * w + bx * 4 + i % 4] = [c[0] as u8, c[1] as u8, c[2] as u8, clear[i]];
        }
    }
    Some(Picture { size: (w, h), dots })
}

fn times(a: &Turn, b: &Turn) -> Turn {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum()))
}

/// the other way round
fn turned(a: &Turn) -> Turn {
    std::array::from_fn(|i| std::array::from_fn(|j| a[j][i]))
}

fn apply(a: &Turn, v: Place) -> Place {
    std::array::from_fn(|i| (0..3).map(|k| a[i][k] * v[k]).sum())
}

/// around x, then y, then z
pub(crate) fn from_angles([x, y, z]: [f32; 3]) -> Turn {
    let ((sx, cx), (sy, cy), (sz, cz)) = (x.sin_cos(), y.sin_cos(), z.sin_cos());
    [[cy * cz, sx * sy * cz - cx * sz, cx * sy * cz + sx * sz], [cy * sz, sx * sy * sz + cx * cz, cx * sy * sz - sx * cz], [-sy, sx * cy, cx * cy]]
}

fn from_quarter([x, y, z, w]: [f32; 4]) -> Turn {
    [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
        [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
        [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
    ]
}

/// back to angles, the ones nearest to those a frame ago
fn angles(turn: &Turn, last: Option<[f32; 3]>) -> [f32; 3] {
    use std::f32::consts::{PI, TAU};
    let y = (-turn[2][0]).clamp(-1.0, 1.0).asin();
    let (x, z) = if y.cos() > 1e-4 {
        (turn[2][1].atan2(turn[2][2]), turn[1][0].atan2(turn[0][0]))
    } else {
        // straight up or down: only the two together count
        let x = last.map_or(0.0, |last| last[0]);
        let both = (-turn[0][1]).atan2(turn[1][1]);
        (x, if y > 0.0 { both + x } else { both - x })
    };
    let last = last.unwrap_or([0.0; 3]);
    let near = |angles: [f32; 3]| -> [f32; 3] { std::array::from_fn(|k| angles[k] - ((angles[k] - last[k]) / TAU).round() * TAU) };
    let far = |angles: &[f32; 3]| -> f32 { (0..3).map(|k| (angles[k] - last[k]).powi(2)).sum() };
    let (one, other) = (near([x, y, z]), near([x + PI, PI - y, z + PI]));
    if far(&other) + 1e-3 < far(&one) { other } else { one }
}

/// the shortest turn from one direction to another
fn between(a: Place, b: Place) -> Turn {
    let long = |v: Place| v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
    let (la, lb) = (long(a), long(b));
    let (a, b) = (a.map(|x| x / la), b.map(|x| x / lb));
    let axis = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let w = 1.0 + a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    if w < 1e-3 {
        return [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    }
    let size = (axis.iter().map(|x| x * x).sum::<f32>() + w * w).sqrt();
    from_quarter([axis[0] / size, axis[1] / size, axis[2] / size, w / size])
}

/// every joint's turn and place in the whole
fn world(joints: &[Joint], pose: impl Fn(usize) -> (Turn, Place)) -> Vec<(Turn, Place)> {
    let mut all: Vec<(Turn, Place)> = Vec::with_capacity(joints.len());
    for (i, joint) in joints.iter().enumerate() {
        let (turn, place) = pose(i);
        all.push(match joint.parent {
            Some(parent) => {
                let (over, from) = all[parent];
                let moved = apply(&over, place);
                (times(&over, &turn), std::array::from_fn(|k| from[k] + moved[k]))
            }
            None => (turn, place),
        });
    }
    all
}

/// only the keys it takes to stay this near to every frame's value
fn keys(values: &[f32], near: f32, looped: bool) -> Vec<(f32, f32, f32)> {
    let end = values.len() - 1;
    if values.iter().all(|value| (value - values[0]).abs() < near) {
        return vec![(0.0, values[0], 0.0)];
    }
    let slope = |i: usize| match i {
        i if (i == 0 || i == end) && looped && end > 1 => (values[1] - values[0] + values[end] - values[end - 1]) / 2.0,
        0 => values[1] - values[0],
        i if i == end => values[end] - values[end - 1],
        i => (values[i + 1] - values[i - 1]) / 2.0,
    };
    let mut picked = vec![0, end];
    let mut at = 0;
    while at + 1 < picked.len() {
        let (a, z) = (picked[at], picked[at + 1]);
        let long = (z - a) as f32;
        let worst = (a + 1..z)
            .map(|i| {
                let t = (i - a) as f32 / long;
                let (s, e) = (slope(a) * long, slope(z) * long);
                let curve = (2.0 * t * t * t - 3.0 * t * t + 1.0) * values[a] + (t * t * t - 2.0 * t * t + t) * s + (3.0 * t * t - 2.0 * t * t * t) * values[z] + (t * t * t - t * t) * e;
                ((curve - values[i]).abs(), i)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        match worst {
            Some((off, i)) if off > near => picked.insert(at + 1, i),
            _ => at += 1,
        }
    }
    picked.into_iter().map(|i| (i as f32, values[i], slope(i))).collect()
}

/// where every joint is while nothing moves
pub(crate) fn spots(joints: &[Joint]) -> Vec<Place> {
    world(joints, |i| (joints[i].turn, joints[i].place)).into_iter().map(|(_, place)| place).collect()
}

/// a model's shapes, each w/ the picture its colours come from
pub(crate) fn shapes(b: &[u8]) -> Option<Vec<(String, Option<String>)>> {
    let model = u64_at(b, 0x28)?;
    let (shapes, materials) = (u64_at(b, model + 0x30)?, u64_at(b, model + 0x40)?);
    (0..u16_at(b, model + 0x6A)? as usize).map(|i| {
        let at = shapes + 0x70 * i;
        let material = materials + 0xB8 * u16_at(b, at + 0x5E)? as usize;
        let list = u64_at(b, material + 0x38).filter(|&list| list != 0 && b.get(material..material + 4) == Some(b"FMAT"));
        let picture = list.and_then(|list| (0..8).map_while(|k| u64_at(b, list + 8 * k).filter(|&at| at != 0).and_then(|_| name_at(b, list + 8 * k))).find(|name| name.contains("_alb")));
        Some((name_at(b, at + 0x10)?, picture))
    }).collect()
}

/// a shape as it is while nothing moves, and the bones every corner hangs on
#[allow(clippy::type_complexity)]
pub(crate) fn worn(b: &[u8], name: &str) -> Option<(Vec<Corner>, Vec<[usize; 3]>, Vec<Vec<(usize, f32)>>)> {
    let (mut corners, triangles) = shape(b, name)?;
    let (holds, own) = held(b, name, corners.len())?;
    if own {
        let joints = skeleton(b)?;
        let rest = world(&joints, |i| (joints[i].turn, joints[i].place));
        for (corner, holds) in corners.iter_mut().zip(&holds) {
            let (turn, from) = rest.get(holds.first()?.0)?;
            let to = apply(turn, corner.at);
            corner.at = [0, 1, 2].map(|k| to[k] + from[k]);
            corner.normal = apply(turn, corner.normal);
        }
    }
    Some((corners, triangles, holds))
}

/// Cappy as that cap
pub(crate) fn hat(objects: &Path, name: &str, pictures: &str, tint: [f32; 3]) -> Option<Model> {
    let load = |name: &str| std::fs::read(objects.join(format!("{name}.szs"))).ok().and_then(|bytes| unpack(&bytes)).and_then(|bytes| file(&bytes, &format!("{name}.bfres")));
    let cap = load(name)?;
    cappy(&cap, &load("CapManHeroEyes")?, &load(pictures).unwrap_or(cap.clone()), name, tint)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angles_come_back() {
        for x in [-2.0f32, -0.3, 0.0, 1.2, 3.0] {
            for y in [-1.4f32, 0.0, 0.7, 1.5] {
                for z in [-3.0f32, 0.1, 2.0] {
                    let turn = from_angles([x, y, z]);
                    let again = from_angles(angles(&turn, Some([x + 0.1, y, z - 0.1])));
                    for i in 0..3 {
                        for k in 0..3 {
                            assert!((turn[i][k] - again[i][k]).abs() < 1e-3);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn keys_stay_near() {
        let values: Vec<f32> = (0..=40).map(|i| (i as f32 * 0.3).sin()).collect();
        let keys = keys(&values, 0.01, false);
        assert!(keys.len() < 25 && keys[0].0 == 0.0 && keys.last().unwrap().0 == 40.0);
        assert_eq!(super::keys(&[1.0, 1.0, 1.0], 0.01, true).len(), 1);
    }

    #[test]
    fn broken_files_are_no_harm() {
        assert!(unpack(b"Yaz0\0\0\xFF\xFF").is_none());
        assert!(file(&[0; 8], "a").is_none());
        assert!(animations(&[0; 0x40]).is_none());
        assert!(skeleton(b"FRES    \0\0\x08\0").is_none());
    }
}
