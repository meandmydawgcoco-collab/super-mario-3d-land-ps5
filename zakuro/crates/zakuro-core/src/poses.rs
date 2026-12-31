//! Animations for Mario that 3D Land doesn't have, handed to the game in its own format.
//! A clip is plain text, bones and angles; it is written into the game's memory as one of its animations, and one entry of
//! Mario's table of animations points there for as long as the game takes to start it. Nothing of the game's stays changed.

use crate::System;
use zakuro_cpu::Bus;

/// time, value and slope
type Key = (f32, f32, f32);

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bone {
    pub name: String,
    /// around x, y and z in radians
    pub turn: [Vec<Key>; 3],
    /// where it is against the bone it hangs on, the game's own when not given
    pub place: Option<[Vec<Key>; 3]>,
    /// how far it is from the game's own place
    pub moved: Option<[Vec<Key>; 3]>,
    /// how much it's stretched
    pub size: Option<[Vec<Key>; 3]>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Clip {
    pub name: String,
    pub frames: f32,
    pub looped: bool,
    pub bones: Vec<Bone>,
}

/// `clip <name> <frames> [loop]`, then a bone a line: `<bone> <x> <y> <z> [<x> <y> <z>]`, turns in degrees and then its place.
/// A value is a number or keys, `0:45/5:90`, with an even slope through the ones in between.
pub fn parse(text: &str) -> Vec<Clip> {
    let mut clips: Vec<Clip> = Vec::new();
    for line in text.lines() {
        let words: Vec<&str> = line.split('#').next().unwrap_or("").split_whitespace().collect();
        if words.len() >= 3 && words[0] == "clip" {
            clips.push(Clip { name: words[1].into(), frames: words[2].parse().unwrap_or(1.0), looped: words.get(3) == Some(&"loop"), bones: Vec::new() });
        } else if let (true, Some(clip)) = (words.len() >= 4, clips.last_mut()) {
            let three = |from: usize, scale: f32| [0, 1, 2].map(|i| keys(words[from + i], scale));
            let place = (words.len() >= 7).then(|| three(4, 1.0));
            clip.bones.push(Bone { name: words[0].into(), turn: three(1, std::f32::consts::PI / 180.0), place, moved: None, size: None });
        }
    }
    clips
}

fn keys(word: &str, scale: f32) -> Vec<Key> {
    let mut keys: Vec<Key> = word
        .split('/')
        .filter_map(|part| match part.split_once(':') {
            Some((at, value)) => Some((at.parse().ok()?, value.parse::<f32>().ok()? * scale, 0.0)),
            None => Some((0.0, part.parse::<f32>().ok()? * scale, 0.0)),
        })
        .collect();
    let before = keys.clone();
    for i in 1..keys.len().max(1) - 1 {
        // flat where it turns round, so nothing swings past a key
        let (a, b, c) = (before[i - 1], before[i], before[i + 1]);
        if (b.1 - a.1) * (c.1 - b.1) > 0.0 {
            keys[i].2 = (c.1 - a.1) / (c.0 - a.0);
        }
    }
    keys
}

/// the entry of Mario's table that is borrowed while an animation starts, one the game has no use for in its levels.
/// Every body has it, small Mario too (he has no DummyPropeller)
pub const BORROWED: &str = "WaitCourseSelect";
/// the animation whose list of bones is copied, it has all of them
const DONOR: &str = "CannonFly";
/// one animation still blends out while the next plays, so they take turns
const SLOTS: u32 = 12;
const SLOT: u32 = 0x1_0000;

#[derive(Debug, Clone, Default)]
pub struct Poses {
    pub(crate) memory: u32,
    next: u32,
}

fn text_at(system: &mut System, at: u32, text: &str) -> bool {
    system.memory.mapping_at(at).is_some() && text.bytes().chain([0]).enumerate().all(|(i, c)| system.memory.read8(at + i as u32) == c)
}

impl Poses {
    /// writes a clip and gives the entry of each model's table to borrow: put `.1` at `.0`, start it, put `.2` back
    pub fn prepare(&mut self, system: &mut System, models: &[u32], clip: &Clip) -> Vec<(u32, u32, u32)> {
        self.lend(system, models, clip, BORROWED)
    }

    /// the same with another of the game's animations: whatever starts that one gets the clip until it's put back
    pub fn lend(&mut self, system: &mut System, models: &[u32], clip: &Clip, name: &str) -> Vec<(u32, u32, u32)> {
        let tables: Vec<(u32, u32)> = models.iter().filter_map(|&model| entries(system, model, name)).collect();
        if tables.is_empty() {
            return Vec::new();
        }
        // (a state saved by an older version has room for fewer)
        if self.memory == 0 || system.memory.mapping_at(self.memory).is_none() || system.memory.mapping_at(self.memory + SLOT * SLOTS - 4).is_none() {
            let size = SLOT * SLOTS;
            let Some(block) = system.memory.phys.allocate_top(crate::memory::MemoryRegion::System, size) else { return Vec::new() };
            self.memory = system.kernel.linear_base + (block.addr - zakuro_common::memory_map::FCRAM_PADDR);
            system.memory.map(self.memory, block.addr, size, crate::memory::Permission::RW, crate::memory::MemoryState::Continuous);
        }
        let mut places = Vec::new();
        for (donor, size, of) in bodies(system, tables) {
            let to = self.memory + self.next * SLOT;
            let own = system.memory.read32(of[0].1 + 4);
            let Some(bytes) = encode(system, donor, own, to, clip, size).filter(|bytes| bytes.len() <= SLOT as usize) else {
                log::warn!("poses: {} can't be written", clip.name);
                continue;
            };
            self.next = (self.next + 1) % SLOTS;
            system.memory.write_bytes(to, &bytes);
            for (_, entry) in of {
                places.push((entry + 4, to, system.memory.read32(entry + 4)));
            }
        }
        places
    }
}

/// Animations put in the place of the game's own, by their names, in the tables of all the models the player can wear.
#[derive(Debug, Clone, Default)]
pub struct Swaps {
    pub(crate) memory: u32,
    pub(crate) room: u32,
    models: Vec<u32>,
    /// where a table says which animation, the one put there, the game's
    pub(crate) list: Vec<(u32, u32, u32)>,
}

impl Swaps {
    pub fn on(&mut self, system: &mut System, models: &[u32], clips: &[Clip]) {
        // a level that starts anew has new tables, maybe in the same places
        let there = |system: &mut System, &(place, mine, _): &(u32, u32, u32)| system.memory.mapping_at(place).is_some() && system.memory.read32(place) == mine;
        if self.models == models && self.list.first().is_none_or(|one| there(system, one)) && self.list.last().is_none_or(|one| there(system, one)) {
            return;
        }
        // the old tables may be gone, the ones that aren't go back
        self.off(system);
        self.models = models.to_vec();
        let mut tables: Vec<(u32, (u32, u32))> = Vec::new();
        for &model in models {
            let Some(table) = table(system, model) else { continue };
            let Some(donor) = entry(system, table, DONOR) else { continue };
            tables.push((donor, table));
        }
        let bodies = bodies(system, tables);
        // roomy enough for all of them, measured by writing them once
        let long: u32 = bodies.iter().flat_map(|(donor, ..)| clips.iter().map(move |clip| (*donor, clip))).filter_map(|(donor, clip)| encode(system, donor, donor, 0, clip, 1.0)).map(|bytes| bytes.len() as u32).sum();
        if long == 0 {
            return;
        }
        let long = long.next_multiple_of(0x1000);
        if self.memory == 0 || self.room < long || system.memory.mapping_at(self.memory).is_none() {
            let Some(block) = system.memory.phys.allocate_top(crate::memory::MemoryRegion::System, long) else {
                log::warn!("poses: no room for {long:#x} bytes of animations");
                return;
            };
            self.memory = system.kernel.linear_base + (block.addr - zakuro_common::memory_map::FCRAM_PADDR);
            self.room = long;
            system.memory.map(self.memory, block.addr, long, crate::memory::Permission::RW, crate::memory::MemoryState::Continuous);
        }
        let mut to = self.memory;
        for (donor, size, tables) in &bodies {
            for clip in clips {
                let places: Vec<u32> = tables.iter().filter_map(|&(_, table)| entry(system, table, &clip.name)).collect();
                if places.is_empty() {
                    continue;
                }
                let named = system.memory.read32(places[0] + 4);
                let Some(bytes) = encode(system, *donor, named, to, clip, *size) else { continue };
                system.memory.write_bytes(to, &bytes);
                for place in places {
                    self.list.push((place + 4, to, system.memory.read32(place + 4)));
                    system.memory.write32(place + 4, to);
                }
                to += bytes.len() as u32;
            }
            log::info!("poses: {} animations in {} tables for a body of {size:.2}, {:#x} bytes so far", clips.len(), tables.len(), to - self.memory);
        }
    }

    pub fn off(&mut self, system: &mut System) {
        for (place, mine, own) in self.list.drain(..) {
            if system.memory.mapping_at(place).is_some() && system.memory.read32(place) == mine {
                system.memory.write32(place, own);
            }
        }
        self.models.clear();
    }
}

/// Small Mario has a skeleton of his own, about half as big, and his own copy of every animation. The tables by the donor
/// they have, each w/ how big that body is next to the biggest
fn bodies<T>(system: &mut System, tables: Vec<(u32, T)>) -> Vec<(u32, f32, Vec<(u32, T)>)> {
    let mut bodies: Vec<(u32, f32, Vec<(u32, T)>)> = Vec::new();
    for (entry, table) in tables {
        let donor = system.memory.read32(entry + 4);
        match bodies.iter_mut().find(|(other, ..)| *other == donor) {
            Some((.., all)) => all.push((entry, table)),
            None => {
                let high = hip(system, donor).unwrap_or(0.0);
                bodies.push((donor, high, vec![(entry, table)]));
            }
        }
    }
    let most = bodies.iter().map(|(_, high, _)| *high).fold(0.0, f32::max);
    for (_, high, _) in &mut bodies {
        *high = if *high > 1.0 { *high / most } else { 1.0 };
    }
    bodies
}

/// how high the body's middle is in one of the game's animations, when it stays there
fn hip(system: &mut System, clip: u32) -> Option<f32> {
    system.memory.mapping_at(clip + 0x1C)?;
    let pointer = |system: &mut System, at: u32| at.wrapping_add(system.memory.read32(at));
    let list = pointer(system, clip + 0x1C);
    system.memory.mapping_at(list + 8)?;
    let count = system.memory.read32(list + 8).min(64);
    (0..count).find_map(|bone| {
        let node = list + 0x1C + bone * 16;
        let (name, from) = (pointer(system, node + 8), pointer(system, node + 12));
        text_at(system, name, "JointRoot").then(|| f32::from_bits(system.memory.read32(from + 11 * 4)))
    }).filter(|high| high.is_finite())
}

/// the donor's entry and the one to borrow in a model's table of animations
fn entries(system: &mut System, model: u32, name: &str) -> Option<(u32, u32)> {
    let table = table(system, model)?;
    Some((entry(system, table, DONOR)?, entry(system, table, name)?))
}

/// how many animations a model has, and where the pairs of name and animation start
fn table(system: &mut System, model: u32) -> Option<(u32, u32)> {
    let mut at = model;
    for step in [0x28, 0, 0x20, 4] {
        system.memory.mapping_at(at + step)?;
        at = system.memory.read32(at + step);
    }
    system.memory.mapping_at(at + 4)?;
    let (count, pairs) = (system.memory.read32(at), system.memory.read32(at + 4));
    if count > 400 || system.memory.mapping_at(pairs).is_none() || system.memory.mapping_at(pairs + count * 8).is_none() {
        return None;
    }
    Some((count, pairs))
}

/// how long one of the game's animations is, and whether it repeats
pub fn length(system: &mut System, model: u32, name: &str) -> Option<(f32, bool)> {
    let table = table(system, model)?;
    let clip = entry(system, table, name).map(|entry| system.memory.read32(entry + 4))?;
    system.memory.mapping_at(clip + 20)?;
    Some((f32::from_bits(system.memory.read32(clip + 20)), system.memory.read32(clip + 16) != 0))
}

fn entry(system: &mut System, (count, pairs): (u32, u32), name: &str) -> Option<u32> {
    (0..count).map(|i| pairs + i * 8).find(|&pair| {
        let at = system.memory.read32(pair);
        text_at(system, at, name)
    })
}

/// the clip as an animation of the game's at `to`, names and all the clip leaves out from the donor
/// the bone of 3D Land's Mario that says which shapes of his hands are to be seen
pub(crate) const PARTS: &str = "PartsControl";

fn encode(system: &mut System, donor: u32, named: u32, to: u32, clip: &Clip, body: f32) -> Option<Vec<u8>> {
    if system.memory.read32(donor) != u32::from_le_bytes(*b"CANM") {
        return None;
    }
    let read = |system: &mut System, at: u32| system.memory.read32(at);
    let pointer = |system: &mut System, at: u32| at.wrapping_add(system.memory.read32(at));
    let mut out: Vec<u32> = Vec::new();
    let relative = |to_word: usize, target: u32| target.wrapping_sub(to + to_word as u32 * 4);
    // the head: its two names, whether it repeats, how long it is and the list of bones right behind it
    for i in 0..12 {
        out.push(read(system, donor + i * 4));
    }
    // (the game times a throw by the name of what plays)
    out[2] = relative(2, pointer(system, named + 8));
    out[3] = relative(3, pointer(system, donor + 12));
    out[4] = clip.looped as u32;
    out[5] = clip.frames.to_bits();
    out[7] = relative(7, to + 48);
    let list = pointer(system, donor + 0x1C);
    let (size, count) = (read(system, list + 4) / 4, read(system, list + 8));
    if !(1..=64).contains(&count) || size != 7 + count * 4 {
        return None;
    }
    let dict = out.len();
    for i in 0..size {
        out.push(read(system, list + i * 4));
    }
    for bone in 0..count {
        let node = list + 0x1C + bone * 16;
        let (name, from) = (pointer(system, node + 8), pointer(system, node + 12));
        let element = out.len();
        let slot = dict + 7 + bone as usize * 4;
        out[slot + 2] = relative(slot + 2, name);
        out[slot + 3] = relative(slot + 3, to + element as u32 * 4);
        let mine = clip.bones.iter().find(|bone| text_at(system, name, &bone.name));
        let flags = read(system, from);
        out.extend([0x0040_EFC0, 0, 5]);
        out[element + 1] = relative(element + 1, name);
        // the size, the turn, a fourth number that isn't used, then the place
        let mut curves: Vec<(usize, &Vec<Key>, f32, f32)> = Vec::new();
        for (word, bit) in [(3, 6), (4, 7), (5, 8), (6, 9), (7, 10), (8, 11), (9, 0), (10, 13), (11, 14), (12, 15)] {
            let fixed = flags >> bit & 1 == 1;
            let own = if word < 6 { 1.0f32.to_bits() } else if bit != 0 && flags >> bit & 1 == 1 { read(system, from + word * 4) } else { 0 };
            let keys = mine.and_then(|bone| match word {
                6..=8 => Some(&bone.turn[word as usize - 6]),
                3..=5 => bone.size.as_ref().map(|size| &size[word as usize - 3]),
                10..=12 => bone.place.as_ref().or(bone.moved.as_ref().filter(|_| fixed)).map(|place| &place[word as usize - 10]),
                _ => None,
            });
            // (that one only says which hands he has, for a small body too)
            let by = if word >= 10 && mine.is_some_and(|bone| bone.name != PARTS) { body } else { 1.0 };
            let from = if word >= 10 && mine.is_some_and(|bone| bone.place.is_none()) { f32::from_bits(own) } else { 0.0 };
            match keys {
                Some(keys) if keys.len() > 1 => {
                    out[element] &= !(1 << bit);
                    curves.push((out.len(), keys, by, from));
                    out.push(0);
                }
                Some(keys) if keys.len() == 1 => out.push((from + keys[0].1 * by).to_bits()),
                _ => out.push(own),
            }
        }
        for (word, keys, by, from) in curves {
            out[word] = (out.len() - word) as u32 * 4;
            let (start, end) = (keys[0].0, keys[keys.len() - 1].0);
            // one stretch of keys, smooth between them
            out.extend([start.to_bits(), end.to_bits(), 0, 4, 1, 4]);
            out.extend([start.to_bits(), end.to_bits(), 0x68, keys.len() as u32, (1.0 / (end - start)).to_bits()]);
            for key in keys {
                out.extend([key.0.to_bits(), (from + key.1 * by).to_bits(), (key.2 * by).to_bits()]);
            }
        }
    }
    Some(out.iter().flat_map(|word| word.to_le_bytes()).collect())
}

