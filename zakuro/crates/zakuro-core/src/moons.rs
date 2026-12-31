//! Power Moons in Super Mario 3D Land (European build): seven to nine in every level. They're things of the game's own kind that turn
//! by themselves, put into copies of the levels made from the player's own game, and look like the moons of the player's own
//! Odyssey. The game's files stay as they are, and without the moons it plays with those.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use zakuro_common::memory_map::FCRAM_PADDR;
use zakuro_cpu::Bus;
use zakuro_fs::Title;

use crate::leftovers::{narc, narc_files, pack, refill, Thing};
use crate::memory::{MemoryRegion, MemoryState, Permission};
use crate::System;

mod spots;
pub use spots::SPOTS;

/// names the game knows for turning things, w/o there being any: one for each moon, so each can look its own way, and the
/// last for a Life-Up Heart
pub(crate) const NAMES: [&str; 10] = [
    "OtherRotateParts", "OtaRotateParts", "IwasaRotateParts", "MotokuraRotateParts", "MurataRotateParts",
    "HayashidaRotateParts", "HiratakeRotateParts", "HishinumaRotateParts", "KakinumaRotateParts", "MatsuzakiRotateParts",
];
/// the most moons a level has
pub const MOST: usize = 9;
const HEART: usize = MOST;
/// another number makes the files anew
const VERSION: &str = "9";
/// how fast one turns, in tenths of a degree
pub(crate) const TURN: i32 = 360;

/// where the levels w/ moons in them are kept
pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("odyssey-moons")
}

/// makes them, once
pub(crate) fn make(title: &Title, dir: &Path) {
    let note = dir.join("made.txt");
    if std::fs::read_to_string(&note).is_ok_and(|have| have.trim() == VERSION) {
        return;
    }
    let read = |name: &str| -> Result<Vec<u8>, String> {
        let romfs = title.romfs.as_ref().ok_or("no files")?;
        let file = romfs.lookup(name).map_err(|error| error.to_string())?;
        let bytes = title.read_romfs(&file, 0, file.data_size as usize).ok_or("a file ends early")?;
        crate::smo::unpack(bytes).ok_or_else(|| format!("{name} isn't what it should be"))
    };
    let made = || -> Result<(), String> {
        let romfs = dir.join("romfs");
        for folder in ["StageData", "ObjectData"] {
            std::fs::create_dir_all(romfs.join(folder)).map_err(|error| error.to_string())?;
        }
        // a floating note's ways w/ the body of Mario's boomerang, whose drawing is known
        let (note, boomerang) = (read("ObjectData/NoteObj.szs")?, read("ObjectData/PlayerBoomerang.szs")?);
        let mut files = narc_files(&note).ok_or("no notes")?;
        files.retain(|(name, _)| ["InitActor.byml", "InitClipping.byml", "InitShadow.byml"].contains(&name.as_str()));
        let body = narc_files(&boomerang).ok_or("no boomerang")?.into_iter().find(|(name, _)| name.ends_with(".bcmdl")).ok_or("no boomerang")?.1;
        for name in NAMES {
            let mut files = files.clone();
            files.push((format!("{name}.bcmdl"), body.clone()));
            std::fs::write(romfs.join("ObjectData").join(format!("{name}.szs")), pack(&narc(&files))).map_err(|error| error.to_string())?;
        }
        let stage = |level: &spots::Level| -> Result<(), String> {
            let (name, scenario) = (level.stage, level.scenario);
            let things: Vec<Thing> = level.all().map(|(which, spot)| (spot, NAMES[which])).map(|(spot, name)| Thing { name, at: spot.map(f32::from), arg0: None, arg1: Some(TURN) }).collect();
            let bytes = refill(read(&format!("StageData/{name}Map{scenario}.szs"))?, &things).ok_or_else(|| format!("{name} isn't what it should be"))?;
            std::fs::write(romfs.join("StageData").join(format!("{name}Map{scenario}.szs")), pack(&bytes)).map_err(|error| error.to_string())
        };
        std::thread::scope(|scope| {
            let parts: Vec<_> = SPOTS.chunks(SPOTS.len().div_ceil(4)).map(|part| scope.spawn(move || {
                // a level that can't have them stays as it is
                part.iter().filter(|one| ![crate::newworld::STAGE, crate::marsh::STAGE, crate::orchard::STAGE, crate::reef::STAGE, crate::kiln::STAGE, crate::glacier::STAGE, crate::folds::STAGE, crate::board::STAGE, crate::canyon::STAGE, crate::library::STAGE, crate::marble::STAGE, crate::harbor::STAGE, crate::train::STAGE, crate::kingdom::CAP].contains(&one.stage)).for_each(|one| if let Err(error) = stage(one) { log::warn!("moons: none in {}, {error}", one.stage) })
            })).collect();
            parts.into_iter().try_for_each(|part| part.join().map_err(|_| "it went wrong".to_owned()))
        })?;
        std::fs::write(dir.join("made.txt"), VERSION).map_err(|error| error.to_string())
    };
    match made() {
        Ok(()) => log::info!("moons: {} levels have theirs", SPOTS.len()),
        Err(error) => log::warn!("moons: there are none, {error}"),
    }
}

/// the block the moons' looks are in: the mark, where it is for the GPU, each name's own drawing (list, length), then the lists,
/// the triangles, the corners, the two pictures
const MAGIC: u32 = 0x4D4F_4F4E;
const ROOM: u32 = 0x8_0000;
/// and from here the same for the heart, w/ one picture
const HEARTS: u32 = 0x5_0000;
const OWN: u32 = 0x10;
const LISTS: u32 = 0x80;
const LIST: u32 = 0x100;
const POINTS: u32 = 0x800;
const CORNERS: u32 = 0x4000;
const LOOKS: u32 = 0x1_0000;
const LOOK: u32 = 0x2_0000;
/// which place in the block is whose: the first five and the heart have the ones they always had, for older saved states
fn slot(which: usize) -> u32 {
    match which {
        0..5 => which as u32,
        HEART => 5,
        _ => which as u32 + 1,
    }
}

/// where in the block its list is: there's no more room before the triangles, but there is in front of the heart's
fn own_list(which: usize) -> u32 {
    match slot(which) {
        slot @ 0..=5 => LISTS + slot * LIST,
        slot => HEARTS + LISTS + (slot - 6) * LIST,
    }
}

/// how high one is, and how near Mario's middle or Cappy has to come
const HIGH: f32 = 140.0;
const NEAR: f32 = 150.0;
/// how long the count shows, in frames
const SHOWN: u32 = 240;

/// one the level has now, by which of the three it is
#[derive(Debug, Clone, Copy)]
struct Moon {
    actor: u32,
    at: [f32; 3],
    /// found in an earlier visit: it's a blue one then
    before: bool,
    gone: bool,
    /// under the ground until Mario pounds it, and frames since it came out
    buried: bool,
    out: u32,
}

/// how far away a buried one can be felt, how near he has to pound the ground, and stand to look at his feet
const FELT: f32 = 1100.0;
const DUG: f32 = 190.0;
/// how far over the ground they hang, and frames one takes to come up
const OVER: f32 = 130.0;
const RISES: u32 = 24;

/// what the picture shows of them
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Count {
    /// which of the level's moons were ever found, and how many it has
    pub found: [bool; MOST],
    pub of: usize,
    /// the one just taken, and frames since
    pub taken: Option<(usize, u32)>,
    /// what the one just taken is called, where that is, and frames since
    pub name: Option<(&'static str, &'static str, u32)>,
    /// something's buried near him: how near, 0 to 1, and frames since the last knock
    pub signal: Option<(f32, u32)>,
}

impl Count {
    /// the picture is the moon's alone for a moment
    pub fn alone(&self) -> bool {
        self.name.is_some_and(|(_, _, age)| age < ALONE)
    }
}

/// frames that lasts
const ALONE: u32 = 200;

#[derive(Debug, Clone, Default)]
pub struct Moons {
    /// this level came w/ a saved state
    from_state: bool,
    /// the level, by its place in the list, and its moons as far as they're there
    stage: Option<usize>,
    here: [Option<Moon>; NAMES.len()],
    /// frames since he took a heart
    heart: Option<u32>,
    /// switched off in this level: its moons were put away and can come back
    away: bool,
    wait: u32,
    shown: u32,
    taken: Option<(usize, u32)>,
    signal: Option<(f32, u32)>,
    block: u32,
    /// found so far: a bit for each moon of a level, by its name
    found: Option<BTreeMap<String, u16>>,
}

impl Moons {
    /// a level's name in the player's list
    fn called(stage: usize) -> String {
        format!("{} {}", SPOTS[stage].stage, SPOTS[stage].scenario)
    }

    fn file(system: &System) -> Option<PathBuf> {
        Some(system.config.data_dir.as_ref()?.join("odyssey-moons.txt"))
    }

    fn found(&mut self, system: &System) -> &mut BTreeMap<String, u16> {
        self.found.get_or_insert_with(|| {
            let text = Self::file(system).and_then(|file| std::fs::read_to_string(file).ok()).unwrap_or_default();
            text.lines().filter_map(|line| line.split_once('=')).filter_map(|(name, bits)| Some((name.trim().to_owned(), bits.trim().parse::<u16>().ok()? & ((1 << MOST) - 1)))).collect()
        })
    }

    /// the level's name, once one of its moons was seen
    pub(crate) fn stage(&self) -> Option<&'static str> {
        self.stage.map(|stage| SPOTS[stage].stage)
    }

    /// the level's moons that were found: a bit for each
    pub(crate) fn bits(&self) -> u16 {
        self.stage.and_then(|stage| self.found.as_ref()?.get(&Self::called(stage)).copied()).unwrap_or(0)
    }

    /// what one of the level's moons that weren't found yet is called, another one for another number
    pub(crate) fn unfound(&self, which: usize) -> Option<&'static str> {
        let level = &SPOTS[self.stage?];
        let left: Vec<usize> = (0..level.spots.len()).filter(|i| self.bits() >> i & 1 == 0).collect();
        Some(level.titles[*left.get(which % left.len().max(1))?])
    }

    /// how many of a level's were found, and how many it has
    pub(crate) fn of(&self, stage: &str) -> (u32, usize) {
        let Some(at) = SPOTS.iter().position(|level| level.stage == stage) else { return (0, 0) };
        (self.found.as_ref().and_then(|found| found.get(&Self::called(at))).map_or(0, |bits| bits.count_ones()), SPOTS[at].spots.len())
    }

    /// how many were found of how many
    pub fn total(&mut self, system: &System) -> (u32, usize) {
        let found = self.found(system);
        ((0..SPOTS.len()).filter_map(|stage| found.get(&Self::called(stage))).map(|bits| bits.count_ones()).sum(), SPOTS.iter().map(|level| level.spots.len()).sum())
    }

    /// what to show now
    pub fn count(&self) -> Option<Count> {
        let bits = *self.found.as_ref()?.get(&Self::called(self.stage?)).unwrap_or(&0);
        (!self.away).then_some(Count { found: std::array::from_fn(|i| bits >> i & 1 == 1), of: SPOTS[self.stage?].spots.len(), taken: self.taken, name: self.taken.zip(self.stage).map(|((which, age), stage)| (SPOTS[stage].titles[which], SPOTS[stage].place, age)), signal: self.signal })
    }

    /// the things in the game that are the level's moons
    pub(crate) fn actors(&self) -> Vec<u32> {
        self.here.iter().flatten().map(|moon| moon.actor).collect()
    }

    /// where those are that aren't taken yet, for the map
    pub fn left(&self) -> impl Iterator<Item = ([f32; 3], bool)> + '_ {
        self.here[..MOST].iter().flatten().filter(|moon| !moon.gone && !moon.buried && !self.away).map(|moon| (moon.at, moon.before))
    }

    /// after a saved state: everything's looked up again
    pub(crate) fn loaded(&mut self) {
        *self = Moons { found: self.found.take(), from_state: true, ..Default::default() };
    }

    /// once a frame, after the game's own
    pub(crate) fn frame(&mut self, system: &mut System) {
        let Some((mario, _, _)) = crate::odyssey::player(system) else {
            if self.wait > 0 {
                let (found, block) = (self.found.take(), self.block);
                *self = Moons { found, block, ..Default::default() };
            }
            return;
        };
        self.wait += 1;
        let smo = system.odyssey.real.clone().filter(|_| system.odyssey.enabled && system.odyssey.extras.moons);
        let Some(look) = smo.as_ref().and_then(|smo| smo.moon.as_ref()) else {
            // switched off while they're in the levels: they go
            if self.here.iter().any(Option::is_some) && !self.away {
                self.wait = 1;
            }
            if self.wait % 20 == 1 && self.wait < 200 {
                self.away = true;
                for actor in crate::pipes::actors(system) {
                    let name = system.memory.read32(actor + 0x10);
                    if system.memory.mapping_at(name).is_some() && NAMES.contains(&system.memory.read_cstring(name, 24).as_str()) {
                        crate::odyssey::put_away(system, actor);
                    }
                }
            }
            self.shown = SHOWN;
            return;
        };
        if std::mem::take(&mut self.away) {
            // and on again: those that weren't taken come back
            (self.wait, self.shown) = (1, 0);
            for actor in crate::pipes::actors(system) {
                let name = system.memory.read32(actor + 0x10);
                let ours = system.memory.mapping_at(name).is_some() && NAMES.contains(&system.memory.read_cstring(name, 24).as_str());
                let gone = self.here.iter().flatten().any(|moon| moon.actor == actor && (moon.gone || moon.buried));
                if ours && !gone && system.memory.read8(actor + 0x54) != 0 {
                    crate::odyssey::bring_back(system, actor);
                }
            }
        }
        self.shown = self.shown.saturating_add(1);
        if let Some((_, age)) = &mut self.taken {
            *age += 1;
        }
        if self.wait % 20 == 1 && self.missing() && self.wait < 600 {
            self.look(system, look);
        }
        let at: [f32; 3] = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(mario + k)));
        let cappy = system.odyssey.cappy_at(system).filter(|_| system.odyssey.extras.collects);
        let far = |a: [f32; 3], b: [f32; 3]| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt();
        self.dig(system, at);
        for which in 0..NAMES.len() {
            let Some(moon) = self.here[which].filter(|moon| !moon.gone && !moon.buried && moon.out == 0) else { continue };
            let near = far([at[0], at[1] + 70.0, at[2]], moon.at) < NEAR || cappy.is_some_and(|cappy| far(cappy, moon.at) < NEAR);
            if near {
                self.take(system, which);
            }
        }
    }

    /// what's under the ground: it knocks quicker the nearer he is, and a pound on the spot brings it up
    fn dig(&mut self, system: &mut System, mario: [f32; 3]) {
        for moon in self.here.iter_mut().flatten().filter(|moon| moon.out > 0) {
            moon.out -= 1;
            let left = moon.out as f32 / RISES as f32;
            crate::odyssey::move_to(system, moon.actor, [moon.at[0], moon.at[1] - left * left * (OVER + 60.0), moon.at[2]]);
        }
        let far = |moon: &Moon| if (moon.at[1] - OVER - mario[1]).abs() < 260.0 { (moon.at[0] - mario[0]).hypot(moon.at[2] - mario[2]) } else { f32::MAX };
        let wants = system.odyssey.extras.buried;
        let mut nearest = f32::MAX;
        for moon in self.here.iter_mut().flatten().filter(|moon| moon.buried) {
            let far = far(moon);
            nearest = nearest.min(far);
            if !wants || far < DUG && system.odyssey.pounds() {
                moon.buried = false;
                moon.out = RISES;
                crate::odyssey::bring_back(system, moon.actor);
                crate::odyssey::move_to(system, moon.actor, [moon.at[0], moon.at[1] - OVER - 60.0, moon.at[2]]);
                log::info!("moons: one came up at {:.0?}", moon.at);
            }
        }
        system.odyssey.digs = nearest < DUG;
        if nearest >= FELT {
            self.signal = None;
            return;
        }
        let near = 1.0 - (nearest - DUG).max(0.0) / (FELT - DUG);
        let age = self.signal.map_or(u32::MAX, |(_, age)| age.saturating_add(1));
        let knocks = age as f32 >= 50.0 - 38.0 * near;
        if knocks {
            system.rumble.knock(near);
        }
        self.signal = Some((near, if knocks { 0 } else { age }));
    }

    fn take(&mut self, system: &mut System, which: usize) {
        let (Some(moon), Some(stage)) = (&mut self.here[which], self.stage) else { return };
        if which == HEART {
            if system.odyssey.life_up() {
                moon.gone = true;
                let actor = moon.actor;
                crate::odyssey::heart_taken(system, actor);
                log::info!("moons: a Life-Up Heart");
            }
            return;
        }
        moon.gone = true;
        let actor = moon.actor;
        let name = Self::called(stage);
        *self.found(system).entry(name.clone()).or_default() |= 1 << which;
        (self.taken, self.shown) = (Some((which, 0)), 0);
        crate::odyssey::moon_taken(system, actor);
        if let (Some(file), Some(found)) = (Self::file(system), &self.found) {
            let text: String = found.iter().map(|(name, bits)| format!("{name} = {bits}\n")).collect();
            if let Err(error) = std::fs::write(&file, text) {
                log::warn!("moons: {}: {error}", file.display());
            }
        }
        log::info!("moons: {name} {}, {:?} in all", which + 1, self.total(system));
    }

    /// finds the level's moons and gives them their looks
    fn look(&mut self, system: &mut System, look: &crate::smo::Moon) {
        for actor in crate::pipes::actors(system) {
            let name = system.memory.read32(actor + 0x10);
            if system.memory.mapping_at(name).is_none() {
                continue;
            }
            let name = system.memory.read_cstring(name, 24);
            let Some(which) = NAMES.iter().position(|own| *own == name).filter(|&which| self.here[which].is_none()) else { continue };
            let resource = [0x28, 0, 0xC].iter().try_fold(actor, |at, next| crate::odyssey::pointer(system, at + next)).filter(|&at| system.memory.read32(at + 4) == u32::from_le_bytes(*b"CMDL"));
            let (Some(mut at), Some(resource)) = (crate::pipes::place(system, actor), resource) else { continue };
            let place = |level: &spots::Level| if which == HEART { level.heart } else { level.spots.get(which).copied() };
            let near = |spot: &[i16; 3], far: f32| (0..3).all(|k| (f32::from(spot[k]) - at[k]).abs() < far);
            // a state saved while Mario showed one has it over his hand: the others tell the level, and it goes back
            let moved = || self.stage.filter(|&stage| place(&SPOTS[stage]).is_some_and(|spot| near(&spot, 700.0)));
            let Some(stage) = SPOTS.iter().position(|level| place(level).is_some_and(|spot| near(&spot, 2.0))).or_else(moved) else { continue };
            let Some(spot) = place(&SPOTS[stage]).map(|spot| spot.map(f32::from)) else { continue };
            if spot != at {
                crate::odyssey::move_to(system, actor, spot);
                at = spot;
            }
            // in a saved state: what was taken before it was saved stays taken
            let dead = self.from_state && system.memory.read8(actor + 0x54) != 0;
            let before = which != HEART && self.found(system).get(&Self::called(stage)).is_some_and(|bits| bits >> which & 1 == 1);
            if self.dress(system, resource, which, look, before).is_none() {
                log::warn!("moons: {name} can't be drawn");
                self.wait = 600;
                return;
            }
            self.stage = Some(stage);
            self.shown = 0;
            let buried = !before && system.odyssey.extras.buried && usize::from(SPOTS[stage].buried) == which;
            if buried {
                crate::odyssey::put_away(system, actor);
            }
            if which == HEART && !system.odyssey.wants_hearts() {
                crate::odyssey::put_away(system, actor);
                self.here[which] = Some(Moon { actor, at, before, gone: true, buried: false, out: 0 });
                continue;
            }
            let gone = dead && (before || which == HEART);
            if dead && !gone && !buried {
                crate::odyssey::bring_back(system, actor);
            }
            self.here[which] = Some(Moon { actor, at, before, gone, buried, out: 0 });
            log::debug!("moons: {} moon {} at {at:.0?}{}", Self::called(stage), which + 1, if gone { ", taken" } else if before { ", found before" } else { "" });
        }
    }

    fn dress(&mut self, system: &mut System, resource: u32, which: usize, look: &crate::smo::Moon, before: bool) -> Option<()> {
        let own = if which == HEART { HEARTS } else { 0 };
        let mine = if which == HEART { look.heart.as_deref()? } else { look };
        let words = resource + crate::cappy::COMMANDS;
        let (mut list, mut length) = (system.memory.read32(words), system.memory.read32(words + 4));
        let marked = |system: &mut System, at: u32| at & 0xFFF == 0 && system.memory.mapping_at(at).is_some() && system.memory.read32(at) == MAGIC;
        // a saved state's have theirs already
        let block = list.wrapping_sub(own_list(which));
        if marked(system, block) {
            self.block = block;
            (list, length) = (system.memory.read32(block + OWN + 8 * slot(which)), system.memory.read32(block + OWN + 4 + 8 * slot(which)));
        }
        if length != 0x70 || system.memory.mapping_at(list).is_none() || system.memory.read32(list + 4) != 0x000F_0227 {
            return None;
        }
        if !marked(system, self.block) {
            self.make(system, look)?;
        }
        let paddr = system.memory.read32(self.block + 4);
        let gpu = paddr - crate::cappy::VERTEX_BASE;
        let (wide, high) = crate::smo::MOON_PICTURE;
        let picture = paddr + own + LOOKS + u32::from(before) * LOOK;
        let mut commands = vec![0, 0x804F_0081, (wide as u32) << 16 | high as u32, 0x2206, 0, picture >> 3, 3, 0x000F_008E];
        commands.extend([gpu + own + CORNERS, 0x802F_0203, 0x0000_3210, 0x4024_0000]);
        let start = commands.len();
        commands.extend((0..0x70 / 4).map(|i| system.memory.read32(list + 4 * i)));
        commands[start] = (gpu + own + POINTS) | 1 << 31;
        commands[start + 2] = mine.triangles.len() as u32 * 3;
        let mine = self.block + own_list(which);
        for (i, word) in commands.iter().enumerate() {
            system.memory.write32(mine + 4 * i as u32, *word);
        }
        system.memory.write32(self.block + OWN + 8 * slot(which), list);
        system.memory.write32(self.block + OWN + 4 + 8 * slot(which), length);
        system.memory.write32(words, mine);
        system.memory.write32(words + 4, commands.len() as u32 * 4);
        Some(())
    }

    /// are there some of the level's that weren't seen yet
    fn missing(&self) -> bool {
        self.stage.is_none_or(|stage| SPOTS[stage].all().any(|(which, _)| self.here[which].is_none()))
    }

    fn make(&mut self, system: &mut System, look: &crate::smo::Moon) -> Option<()> {
        let looks: Vec<_> = [Some(look), look.heart.as_deref()].into_iter().zip([0, HEARTS]).filter_map(|(look, own)| Some((look?, own))).collect();
        if looks.iter().any(|(look, _)| look.triangles.len() * 6 > (CORNERS - POINTS) as usize || look.corners.len() * crate::cappy::STRIDE > (LOOKS - CORNERS) as usize) {
            return None;
        }
        let block = system.memory.phys.allocate_top(MemoryRegion::System, ROOM)?;
        let at = system.kernel.linear_base + (block.addr - FCRAM_PADDR);
        system.memory.map(at, block.addr, ROOM, Permission::RW, MemoryState::Continuous);
        for (look, own) in looks {
            let ends = |k: usize| look.corners.iter().fold((f32::MAX, f32::MIN), |(low, high), corner| (low.min(corner.at[k]), high.max(corner.at[k])));
            let middle = [0, 1, 2].map(|k| (ends(k).0 + ends(k).1) / 2.0);
            let size = HIGH / (ends(1).1 - ends(1).0);
            let mut bytes = Vec::with_capacity(look.corners.len() * crate::cappy::STRIDE);
            for corner in &look.corners {
                let place: [f32; 3] = std::array::from_fn(|k| (corner.at[k] - middle[k]) * size);
                // they shine by themselves: lit as if more of them faced up, w/o the dark sides things have
                let up = [corner.normal[0] * 0.5, corner.normal[1] * 0.5 + 0.7, corner.normal[2] * 0.5];
                let long = up.iter().map(|v| v * v).sum::<f32>().sqrt().max(0.01);
                for value in place.iter().chain(&up.map(|v| v / long)).chain(&corner.uv) {
                    bytes.extend_from_slice(&value.to_le_bytes());
                }
                bytes.extend_from_slice(&[255; 4]);
            }
            system.memory.write_bytes(at + own + CORNERS, &bytes);
            let points: Vec<u8> = look.triangles.iter().flatten().flat_map(|&i| (i as u16).to_le_bytes()).collect();
            system.memory.write_bytes(at + own + POINTS, &points);
            for (i, picture) in look.pictures.iter().take(if own == 0 { 2 } else { 1 }).enumerate() {
                system.memory.write_bytes(at + own + LOOKS + i as u32 * LOOK, picture);
            }
            log::info!("moons: made their looks, {} corners, {} triangles", look.corners.len(), look.triangles.len());
        }
        system.memory.write32(at + 4, block.addr);
        system.memory.write32(at, MAGIC);
        self.block = at;
        Some(())
    }
}
