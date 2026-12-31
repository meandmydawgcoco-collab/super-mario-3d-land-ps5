//! Odyssey's own people and creatures in Super Mario 3D Land (European build): the game has a stiff model of each, made from the
//! player's own files, and once a step its corners are put where Odyssey's animation has them.
use std::collections::BTreeMap;
use std::path::Path;

use crate::smo::{Puppet, Stance};
use crate::solid::V;
use zakuro_cpu::Bus;

use crate::System;

/// one kind of them: what it's called in the levels, whose files, its shapes and their pictures, how fine, how big next to
/// Odyssey's, and what it does while nobody tells it otherwise
struct Kind {
    name: &'static str,
    object: &'static str,
    parts: &'static [(&'static str, &'static str)],
    cell: f32,
    size: f32,
    does: &'static str,
}

const HAT: &[(&str, &str)] = &[
    ("CapMan__HeadMT", "CapManBody_alb"), ("BodyShape__Body1", "CapManBody_alb"), ("CapFlat__HeadMT", "CapManBody_alb"), ("Tail__TailMT", "CapManBody_alb"),
    ("EyeOpenLeft__EyesMT", "CapManEye_alb"), ("EyeOpenRight__EyesMT", "CapManEye_alb"), ("EyePupil__EyePupilLeftMT", "#181818"), ("EyePupil__EyePupilRightMT", "#181818"),
];

const FROG: &[(&str, &str)] = &[("Frog__BodyMT", "FrogBody_alb"), ("Frog__FrogEyeMT", "FrogEye_alb"), ("Frog__FrogEyeMT", "FrogEyeMario_alb"), ("Mustache__HairMT", "#2C140A"), ("JoeBody__BodyMT", "FrogBody_alb"), ("EyeLibL1__EyelidMT", "FrogBody_alb"), ("EyeLibR1__EyelidMT", "FrogBody_alb")];

/// of a frog's shapes: its own eyes, and what's Mario's
const OWN: &[usize] = &[1];
const HIS: &[usize] = &[2, 3];

const TOPPER: &[(&str, &str)] = &[("Stacker__BodyMT", "StackerBody_alb"), ("Stacker__EyeLMT", "StackerEye_alb"), ("Stacker__EyeRMT", "StackerEye_alb"), ("EarCapOn__BodyMT", "StackerBody_alb"), ("EarCapOff__BodyMT", "StackerBody_alb"), ("Eye0__BodyMT", "StackerBody_alb")];

const KINDS: [Kind; 8] = [
    Kind { name: "HatFolkA", object: "CapMan", parts: HAT, cell: 6.0, size: 1.0, does: "Wait" },
    Kind { name: "HatFolkB", object: "CapMan", parts: HAT, cell: 6.0, size: 1.0, does: "WaitHappy" },
    Kind { name: "HatFolkC", object: "CapMan", parts: HAT, cell: 6.0, size: 1.0, does: "WaitLookUp" },
    // each its own: they don't always do the same
    Kind { name: "FrogOne", object: "Frog", parts: FROG, cell: 7.0, size: 1.0, does: "Wait" },
    Kind { name: "FrogTwo", object: "Frog", parts: FROG, cell: 7.0, size: 1.0, does: "Wait" },
    Kind { name: crate::topper::HIM, object: "Stacker", parts: TOPPER, cell: 9.0, size: 1.0, does: "Wait" },
    Kind { name: crate::topper::HAT, object: "StackerCap", parts: &[("StackerCap__BodyMT", "StackerBody_alb")], cell: 9.0, size: 1.0, does: "Wait" },
    Kind { name: crate::riddle::NAME, object: "SphinxQuiz", parts: &[("SphinxQuizBalance__BodyMat", "SphinxQuiz_alb")], cell: 14.0, size: 1.0, does: "Wait" },
];

/// how near Mario has to be for one to move: farther off nobody sees it
const NEAR: f32 = 6000.0;
/// steps from one animation into the next
const BLENDS: f32 = 6.0;
/// looked through in one go
const CHUNK: usize = 4 << 20;

pub(crate) fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    KINDS.iter().map(|kind| (kind.name, crate::knuckle::LIKE))
}

fn puppet(folder: &Path, kind: &Kind) -> Result<Puppet, String> {
    let bytes = std::fs::read(folder.join(format!("{}.szs", kind.object))).map_err(|error| format!("{}: {error}", kind.object))?;
    Puppet::open(&bytes, kind.object, kind.parts, kind.cell, kind.size).ok_or(format!("{} isn't what it should be", kind.object))
}

/// the stiff models, each handed to `put` w/ its name and picture
pub(crate) fn make(folder: &Path, put: &dyn Fn(&str, &crate::solid::Piece, &[V]) -> Result<(), String>) -> Result<(), String> {
    for kind in &KINDS {
        let own = puppet(folder, kind)?;
        log::info!("alive: {} has {} corners, {} triangles", kind.name, own.count(), own.seen.len());
        put(kind.name, &crate::solid::Piece { seen: own.seen.clone(), felt: Vec::new() }, &own.painted)?;
    }
    Ok(())
}

struct One {
    kind: usize,
    puppet: Puppet,
    /// the corners as the file has them: what's looked for, and what's written back w/ other places
    corners: Vec<u8>,
    /// where the game has them
    at: Option<u32>,
    does: &'static str,
    time: f32,
    speed: f32,
    before: Option<(Stance, f32)>,
    began: bool,
    /// the top of its head as seen from there, and where that is as it stands now
    top: Option<V>,
    cap: Option<V>,
}

#[derive(Default)]
pub struct Alive {
    /// who they are, where each stands and which way it looks
    actors: BTreeMap<u32, usize>,
    stands: BTreeMap<u32, (V, f32)>,
    /// how high the one Mario is in was, and for how long
    level: (f32, u32),
    /// Topper has no hat on
    pub(crate) bare: bool,
    all: Vec<One>,
    look: u32,
    from: u32,
    tried: bool,
    off: Vec<(u32, u32)>,
}

/// the corners the way `solid::model_with` writes them
fn bytes(puppet: &Puppet) -> Vec<u8> {
    let mut known = std::collections::HashSet::new();
    let mut all = Vec::new();
    for corner in puppet.seen.iter().flatten() {
        let mut one = Vec::with_capacity(36);
        for v in corner.at.iter().chain(&corner.up).chain(&corner.uv) {
            one.extend(v.to_le_bytes());
        }
        one.extend([255; 4]);
        if known.insert(one.clone()) {
            all.extend(one);
        }
    }
    all
}

impl Alive {
    /// it goes over to that animation, this fast
    pub(crate) fn plays(&mut self, name: &str, does: &'static str, speed: f32) {
        if let Some(one) = self.all.iter_mut().find(|one| KINDS[one.kind].name == name) {
            one.speed = speed;
            if one.does != does && one.puppet.long(does).is_some() {
                one.before = one.puppet.stance(one.does, one.time).map(|stance| (stance, 0.0));
                (one.does, one.time, one.began) = (does, 0.0, true);
            }
        }
    }

    /// that one does, if it's one of these
    pub(crate) fn does(&mut self, actor: u32, does: &'static str, speed: f32) {
        if let Some(&kind) = self.actors.get(&actor) {
            self.plays(KINDS[kind].name, does, speed);
        }
    }

    /// those of that name
    pub(crate) fn who(&self, name: &str) -> Vec<u32> {
        self.actors.iter().filter(|(_, kind)| KINDS[**kind].name == name).map(|(actor, _)| *actor).collect()
    }

    /// where a cap goes on that one's head, from its feet and as it looks that way
    pub(crate) fn cap(&self, actor: u32, front: (f32, f32)) -> Option<V> {
        let kind = self.actors.get(&actor)?;
        let [x, y, z] = self.all.iter().find(|one| one.kind == *kind)?.cap?;
        // the cap reaches as far down as up from its middle
        let y = y + 20.0;
        Some([x * front.1 + z * front.0, y, z * front.1 - x * front.0])
    }

    /// whether that's one Mario can be
    pub(crate) fn open(&self, actor: u32) -> bool {
        self.actors.get(&actor).is_some_and(|&kind| KINDS[kind].object == "Frog")
    }

    pub(crate) fn frame(&mut self, system: &mut System) {
        let Some((block, _, _)) = crate::odyssey::player(system) else {
            if self.look > 0 {
                *self = Alive::default();
            }
            return;
        };
        self.look += 1;
        let page = system.odyssey.at_page();
        if self.look % 30 == 1 && self.look < 400 && page != 0 {
            for actor in crate::pipes::actors(system) {
                let name = system.memory.read32(actor + 0x10);
                if self.actors.contains_key(&actor) || system.memory.mapping_at(name).is_none() {
                    continue;
                }
                let name = system.memory.read_cstring(name, 24);
                if let Some(kind) = KINDS.iter().position(|kind| kind.name == name) {
                    crate::capture::still(system, page, actor, &mut self.off);
                    self.actors.insert(actor, kind);
                    if name.starts_with("Topper") || name == crate::riddle::NAME {
                        // he goes his own ways
                        continue;
                    }
                    // the game has them hanging over their place
                    let at = crate::pipes::place(system, actor).unwrap_or_default();
                    let flat = |spot: &V| (spot[0] - at[0]).hypot(spot[2] - at[2]);
                    if let Some(&(spot, turned)) = crate::kingdom::FOLK.iter().chain(&crate::kingdom::FROGS).min_by(|a, b| flat(&a.0).total_cmp(&flat(&b.0))) {
                        self.stands.insert(actor, (spot, turned.to_radians()));
                    }
                }
            }
        }
        if self.actors.is_empty() {
            return;
        }
        if !self.tried {
            self.tried = true;
            let Some(folder) = system.config.kingdoms.clone().and_then(|folder| crate::smo::objects(&folder)) else { return };
            let kinds: std::collections::BTreeSet<usize> = self.actors.values().copied().collect();
            for kind in kinds {
                match puppet(&folder, &KINDS[kind]) {
                    Ok(puppet) => self.all.push(One { kind, corners: bytes(&puppet), top: puppet.top("Head"), puppet, at: None, does: KINDS[kind].does, time: 0.0, speed: 1.0, before: None, began: false, cap: None }),
                    Err(error) => log::warn!("alive: {error}"),
                }
            }
        }
        if self.all.iter().any(|one| one.at.is_none()) && self.look < 2400 {
            self.find(system);
        }
        let mario = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(block + k)));
        for (&actor, (at, turned)) in &mut self.stands {
            let (at, turned) = (at, *turned);
            if system.odyssey.has(actor) {
                // where he last stood as it is where it stays
                if let Some(now) = crate::pipes::place(system, actor) {
                    self.level = (now[1], if now[1] == self.level.0 { self.level.1 + 1 } else { 0 });
                    if self.level.1 > 3 {
                        *at = now;
                    }
                }
            } else {
                let at = *at;
                crate::odyssey::move_to(system, actor, at);
                if let Some(pose) = crate::odyssey::pointer(system, actor + 0x14) {
                    crate::capture::face(system, pose, turned);
                }
            }
        }
        let captured = self.actors.iter().find(|(actor, _)| system.odyssey.has(**actor)).map(|(_, kind)| *kind);
        let mut near = [false; KINDS.len()];
        let mut hears = [false; KINDS.len()];
        for (&actor, &kind) in &self.actors {
            // put away it neither moves nor makes a sound
            if system.memory.read16(actor + 0x54) != 0 {
                continue;
            }
            let far = crate::pipes::place(system, actor).map_or(f32::MAX, |at| crate::knuckle::near(at, mario).hypot(at[1] - mario[1]));
            near[kind] |= far < NEAR;
            hears[kind] |= far < 1600.0;
        }
        for one in &mut self.all {
            // Odyssey counts 60 in a second, and so does this
            let before = one.time;
            one.time += one.speed;
            let long = one.puppet.long(one.does).unwrap_or(1.0).max(1.0);
            // a leap or a landing is over at its end
            one.time = if ["Wait", "Run", "Walk", "Talk"].iter().any(|again| one.does.starts_with(again)) { one.time % long } else { one.time.min(long - 1.0) };
            // what's heard at that point of it, says Odyssey's own list
            if hears[one.kind] {
                let action = match one.does {
                    "RunFast" | "RunSlow" if KINDS[one.kind].object == "Frog" => "Run",
                    "Land" if KINDS[one.kind].object == "Frog" => "HackLand",
                    own => own,
                };
                let (from, to) = (if one.began { -1.0 } else { before }, one.time);
                one.began = false;
                crate::sounds::alive(system, KINDS[one.kind].object, action, |frame| if to < from { frame > from || frame <= to } else { frame > from && frame <= to });
            }
            let Some(at) = one.at.filter(|_| near[one.kind]) else { continue };
            let Some(mut stance) = one.puppet.stance(one.does, one.time) else { continue };
            if let Some((before, part)) = &mut one.before {
                *part += 1.0 / BLENDS;
                stance = Puppet::mixed(before, &stance, part.min(1.0));
                if *part >= 1.0 {
                    one.before = None;
                }
            }
            let (frog, his) = (KINDS[one.kind].object == "Frog", captured == Some(one.kind));
            one.cap = one.top.and_then(|top| {
                // it can't lean: w/ the head down it stays on top all the same
                let (to, neck, usual) = (one.puppet.on(&stance, "Head", top)?, one.puppet.on(&stance, "Head", [0.0; 3])?, one.puppet.rest("Head", top)?);
                Some([to[0], to[1].max(neck[1] + usual[1] * 0.8), (to[2] + neck[2] + usual[2]) / 2.0])
            });
            one.puppet.write(&stance, &mut one.corners, match (frog, his) {
                // Topper's ears: under a hat, or up
                (false, _) if KINDS[one.kind].name == crate::topper::HIM => if self.bare { &[3] } else { &[4] },
                (false, _) => &[],
                (_, true) => OWN,
                _ => HIS,
            });
            system.memory.write_bytes(at, &one.corners);
        }
    }

    /// where the game has their corners: a part of its memory in each step
    fn find(&mut self, system: &mut System) {
        let base = system.kernel.linear_base;
        let end = system.memory.mappings().filter(|one| one.base >= base && one.base < base + 0x1000_0000).map(|one| one.base + one.size).max().unwrap_or(base);
        if self.from < base || self.from >= end {
            self.from = base;
        }
        let mut part = vec![0; CHUNK + 72];
        let start = self.from;
        if system.memory.mapping_at(start).is_some() {
            system.memory.read_bytes(start, &mut part);
            let mut taken: Vec<u32> = self.all.iter().filter_map(|one| one.at).collect();
            for one in self.all.iter_mut().filter(|one| one.at.is_none()) {
                let first: [u8; 4] = one.corners[..4].try_into().unwrap_or_default();
                let found = part[..CHUNK].chunks_exact(4).enumerate().find(|(i, four)| **four == first && !taken.contains(&(start + 4 * *i as u32)) && part[4 * i..4 * i + 72] == one.corners[..72]).map(|(i, _)| start + 4 * i as u32);
                if let Some(at) = found {
                    let mut whole = vec![0; one.corners.len()];
                    system.memory.read_bytes(at, &mut whole);
                    if whole == one.corners {
                        log::info!("alive: {} is at {at:08X}, {} corners", KINDS[one.kind].name, one.puppet.count());
                        one.at = Some(at);
                        taken.push(at);
                    }
                }
            }
        }
        self.from = start + CHUNK as u32;
    }
}
