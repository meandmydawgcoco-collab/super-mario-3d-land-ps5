//! new bosses for Super Mario 3D Land (European build): Knucklotec from Super Mario Odyssey, his face and hands made from the
//! player's own files, in a fight of his own where Boom Boom waits otherwise. His hands are Thwomps to the game, so they fall, feel
//! and sound like the game's own. One that missed sticks in the ground: Cappy gets it, and Mario flies it into his face.
use std::path::{Path, PathBuf};
use std::rc::Rc;

use zakuro_cpu::Bus;
use zakuro_fs::Title;

use crate::leftovers::{narc, narc_files, pack, read, write, Node};
use crate::odyssey::pointer;
use crate::solid::{Corner, Piece, V};
use crate::smo::ROUGH as SIDE;
use crate::System;

/// another number makes the files anew
/// the table of names in it has the things of all worlds, bosses and lines: when one of them gets another name, all of them need another number
const VERSION: &str = "30";
/// what they're called in the levels, and whose class they are: the game's Thwomp
pub(crate) const NAMES: [&str; 3] = ["KnuckleHead", "KnuckleHandL", "KnuckleHandR"];
pub(crate) const LIKE: &str = "Dossun";
/// where they are instead of whom: he for Boom Boom, Madame Broode for Pom Pom
const STAGES: [(&str, u8, &str, &[&str]); 4] = [
    ("BattleShipKillerStage", 1, "Bunbun", &NAMES), ("FortressSpikeStage", 1, "Bunbun", &NAMES),
    ("BattleShipPanelStage", 1, "Punpun", &crate::broode::NAMES), ("BattleShipSpikeStage", 1, "Punpun", &crate::broode::NAMES),
];

pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("new-bosses")
}

/// puts him into the levels, once, over what's in them already
pub(crate) fn make(title: &Title, dir: &Path, odyssey: &Path, under: &[&Path]) -> Result<(), String> {
    let note = dir.join("made.txt");
    let below: Vec<String> = under.iter().map(|dir| std::fs::read_to_string(dir.join("made.txt")).unwrap_or_default().trim().to_owned()).collect();
    let what = format!("{VERSION} {}", below.join(" / "));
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
    let own = narc_files(&file(&format!("ObjectData/{LIKE}.szs"))?).ok_or("no archive")?;
    for (name, (piece, painted)) in NAMES.into_iter().zip(pieces(odyssey)?).chain(crate::broode::NAMES.into_iter().zip(hers(odyssey)?)) {
        let mut files = own.clone();
        for (called, bytes) in &mut files {
            match called.rsplit('.').next() {
                Some("bcmdl") => *bytes = crate::solid::model_with(&look, &piece, SIDE, &|x, y| painted[y * SIDE + x], false).ok_or("no model")?,
                Some("kcl") => *bytes = crate::solid::collision(if piece.felt.is_empty() { &crate::newworld::NOWHERE } else { &piece.felt }).ok_or("nothing to touch")?,
                _ => {}
            }
            *called = called.replace(LIKE, name);
        }
        lay(format!("ObjectData/{name}.szs"), narc(&files))?;
    }
    lay("SystemData/CreatorClassNameTable.szs".to_owned(), crate::newworld::table(&file("SystemData/CreatorClassNameTable.szs")?).ok_or("the table of names isn't what it should be")?)?;
    for (stage, scenario, whom, names) in STAGES {
        let name = format!("StageData/{stage}Map{scenario}.szs");
        let mut files = narc_files(&file(&name)?).ok_or("no archive")?;
        let (_, bytes) = files.iter_mut().find(|(name, _)| name == "StageData.byml").ok_or("no level")?;
        let mut root = read(bytes).ok_or("the level isn't what it should be")?;
        if swap(&mut root, whom, names) == 0 {
            return Err(format!("{stage} has no {whom}"));
        }
        *bytes = write(root);
        lay(name, narc(&files))?;
    }
    std::fs::write(&note, &what).map_err(|error| error.to_string())?;
    log::info!("bosses: Odyssey's are in {} levels", STAGES.len());
    Ok(())
}

/// him in place of that one, wherever the level lists it. How often
fn swap(node: &mut Node, whom: &str, names: &[&str]) -> usize {
    match node {
        Node::Parts(parts) => parts.values_mut().map(|next| swap(Rc::make_mut(next), whom, names)).sum(),
        Node::List(list) => {
            let named = |one: &Rc<Node>| matches!(&**one, Node::Parts(parts) if parts.get(b"name".as_slice()).is_some_and(|name| matches!(&**name, Node::Text(name) if **name == *whom.as_bytes())));
            let Some(at) = list.iter().position(named) else {
                return list.iter_mut().map(|next| swap(Rc::make_mut(next), whom, names)).sum();
            };
            let Node::Parts(parts) = &*list.remove(at) else { return 0 };
            for &name in names {
                let mut one = parts.clone();
                // Pom Pom's own bring their doubles
                one.remove(b"GenerateChildren".as_slice());
                one.insert(b"name".as_slice().into(), Rc::new(Node::Text(name.as_bytes().into())));
                // the switches are the head's alone, but they all come at the same time
                if name != names[0] {
                    for (key, value) in &mut one {
                        if key.starts_with(b"Switch") && **key != *b"SwitchAppear" {
                            *value = Rc::new(Node::Plain(0xD1, u32::MAX));
                        }
                    }
                }
                list.push(Rc::new(Node::Parts(one)));
            }
            1
        }
        _ => 0,
    }
}

/// how big they are next to Odyssey's
const FACE: f32 = 0.29;
const HAND: f32 = 0.34;

type Look = (Piece, Vec<[f32; 3]>);

/// some of what Odyssey has, that big and w/ its feet at the ground
fn get(folder: &Path, object: &str, parts: &[(&str, &str)], size: f32, cell: f32) -> Result<Look, String> {
    let folder = crate::smo::objects(folder).ok_or("no folder with Odyssey's files")?;
    let place_all = |seen: Vec<[Corner; 3]>| {
        let low = seen.iter().flatten().map(|corner| corner.at[1]).fold(f32::MAX, f32::min);
        let place = |corner: Corner| Corner { at: [corner.at[0] * size, (corner.at[1] - low) * size, corner.at[2] * size], ..corner };
        Piece { seen: seen.into_iter().map(|three| three.map(place)).collect(), felt: Vec::new() }
    };
    let bytes = std::fs::read(folder.join(format!("{object}.szs"))).map_err(|error| format!("{object}: {error}"))?;
    crate::smo::rough(&bytes, object, parts, cell).map(|(seen, painted)| (place_all(seen), painted)).ok_or(format!("{object} isn't what it should be"))
}

/// how big she is next to Odyssey's
const LADY: f32 = 0.31;
const CHOMP: f32 = 0.38;

/// Madame Broode, her Chain Chomp, its cap, and three links of the chain
fn hers(folder: &Path) -> Result<[Look; 6], String> {
    const BODY: &str = "BreedaBody_alb";
    let mut lady = get(folder, "Breeda", &[("Breeda__BodyMT", BODY), ("Breeda__ClothMT", BODY), ("Breeda__DressMT", BODY), ("Breeda__hairMT", BODY), ("Eye_Angry__ClothMT", BODY), ("Eye_Angry__EyeAngryMT", "BreedaEye_alb")], LADY, 38.0)?;
    // she stands there w/ her arms out: down w/ them, one w/ the chain a little to the front
    for corner in lady.0.seen.iter_mut().flatten() {
        let (side, out) = (corner.at[0].signum(), corner.at[0].abs() - 128.0);
        if out > 0.0 && (150.0..250.0).contains(&corner.at[1]) {
            let angle = 0.75 * (out / 40.0).min(1.0);
            let (sin, cos) = angle.sin_cos();
            let up = corner.at[1] - 205.0;
            corner.at = [side * (128.0 + out * cos + up * sin), 205.0 - out * sin + up * cos, corner.at[2] + out * 0.35];
            corner.up = [corner.up[0] * cos + side * corner.up[1] * sin, corner.up[1] * cos - side * corner.up[0] * sin, corner.up[2]];
        }
    }
    let chomp = get(folder, "BreedaWanwan", &[("wanwan_body_model__BodyMT", "BreedaWanwan_Body_alb"), ("wanwan_eyeL_model__EyeMT", "BreedaWanwan_NormalEye_alb"), ("wanwan_eyeR_model__EyeMT", "BreedaWanwan_NormalEye_alb"), ("wanwan_body_model__CollarMT", "BreedaWanwanCollar_alb"), ("wanwan_body_model__nonShadow", "#5A1420")], CHOMP, 26.0)?;
    let cap = get(folder, "EnemyCapBreedaWanwan", &[("Body__BodyMT", "EnemyCapBreedaWanwan_alb")], CHOMP, 16.0)?;
    let link = get(folder, "BreedaChain", &[("BreedaChain__WanwanBigChainBodyMT", "Body_alb")], CHOMP, 4.0)?;
    log::debug!("bosses: she has {} triangles, it has {}, the cap {}", lady.0.seen.len(), chomp.0.seen.len(), cap.0.seen.len());
    let again = |(piece, painted): &Look| (Piece { seen: piece.seen.clone(), felt: Vec::new() }, painted.clone());
    Ok([lady, chomp, cap, again(&link), again(&link), link])
}

/// his head and both hands
fn pieces(folder: &Path) -> Result<[Look; 3], String> {
    let head = get(folder, "BossKnuckleBody", &[("BossKnuckleBody__FaceMT", "BossKnuckleBody_alb"), ("BossKnuckleBody__HeadMT", "BossKnuckleBodyHead_alb"), ("BossKnuckleBody__EyeMT", ""), ("BossKnuckleBody__EaringMT", "BossKnuckleRing_alb")], FACE, 26.0)?;
    let (mut left, painted) = get(folder, "BossKnuckleL", &[("BossKnuckleL__BodyMT", "BossKnuckleL_alb"), ("BossKnuckleL__GoldMT", "BossKnuckleLGold_alb")], HAND, 26.0)?;
    let mut block = Piece::default();
    block.cube([-120.0, 0.0, -160.0], [120.0, 190.0, 190.0], 1.0, [1.0; 3], [1.0; 3], true);
    left.felt = block.felt;
    // the other one is the same in a mirror
    let turned = |[a, b, c]: [Corner; 3]| [a, c, b].map(|corner| Corner { at: [-corner.at[0], corner.at[1], corner.at[2]], up: [-corner.up[0], corner.up[1], corner.up[2]], ..corner });
    let right = Piece { seen: left.seen.iter().copied().map(turned).collect(), felt: left.felt.clone() };
    log::debug!("bosses: {} and {} triangles", head.0.seen.len(), left.seen.len());
    Ok([head, (left, painted.clone()), (right, painted)])
}

/// what a Thwomp does: about to fall, on its way up again
const SIGN: u32 = 0x003F_1F8C;
const RECOVERS: u32 = 0x003F_1F98;
const NERVES: u32 = 0x2C;
/// in one: where it comes down
pub(crate) const LANDS: u32 = 0x60;
/// frames a hand follows Mario before it comes down, sticks in the ground, and he reels after a hit
const FOLLOWS: u32 = 84;
const STICKS: u32 = 210;
const REELS: u32 = 130;
const HIGH: f32 = 560.0;
/// hits he takes
const HITS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Does {
    /// not there yet
    Sleeps,
    Comes,
    /// a hand over Mario, and coming down
    Follows(usize),
    Falls(usize),
    /// both from the sides
    Spreads,
    Claps,
    /// these stick in the ground
    Sticks([bool; 2]),
    /// Mario has it
    Flown(usize),
    Reels,
    Ends,
    Beaten,
}

impl Default for Does {
    fn default() -> Self {
        Does::Sleeps
    }
}

#[derive(Default)]
pub struct Knuckle {
    /// the head and both hands
    who: Option<[u32; 3]>,
    look: u32,
    does: Does,
    age: u32,
    hits: usize,
    /// which hand is next, and whether it's gone for now
    next: usize,
    gone: [bool; 2],
    middle: V,
    at: [V; 3],
    faces: f32,
    round: f32,
    /// frames the hand before his face is out of the way
    dizzy: u32,
    /// and those the hand that came down has been on the ground
    lies: u32,
    /// until he can hurt Mario again
    calm: u32,
    off: Vec<(u32, u32)>,
    switches: [i32; 3],
    /// what he did went on to something else
    turns: bool,
}

/// what he sounds like in Odyssey, by what he does and the frame of it
fn cues(does: Does, age: u32) -> &'static [&'static str] {
    match (does, age) {
        (Does::Comes, 20) => &["DBSScream"],
        (Does::Follows(_), 1) => &["FingerSnap"],
        (Does::Falls(_), 1) => &["AttackGraspSign"],
        (Does::Falls(_), 10) => &["VoiceAttackOnSand"],
        (Does::Sticks([true, true]), 1) => &["Slap", "StoneBeat"],
        (Does::Sticks(_), 9) => &["VoiceAttackOnIce"],
        (Does::Sticks(_), 30) => &["FingerSnapSwoon", "SwoonLv"],
        (Does::Flown(_), 1) => &["SwitchOn", "GraspMove"],
        (Does::Flown(_), 5) => &["GraspMoveCap"],
        (Does::Spreads, 5) => &["VoiceAttackOnDoubleHand"],
        (Does::Reels | Does::Ends, 1) => &["HitImpact", "DamageFlash"],
        (Does::Reels | Does::Ends, 2) => &["StoneBeat"],
        (Does::Reels | Does::Ends, 3) => &["GraspMoveHitVoice"],
        (Does::Reels | Does::Ends, 6) => &["GraspMoveHit"],
        (Does::Ends, 60) => &["DBEVoiceDie01"],
        (Does::Beaten, 0) => &["DBECollapse"],
        _ => &[],
    }
}

pub(crate) fn sound(system: &mut System, names: &[&str]) {
    sound_at(system, names, 1.0);
}

pub(crate) fn sound_at(system: &mut System, names: &[&str], speed: f32) {
    if let Some(book) = system.odyssey.heard().filter(|_| !names.is_empty()) {
        for name in names {
            crate::sounds::boss_at(&mut system.mixer, &book, name, speed);
        }
    }
}

/// the level's switches: the scene's own list of them, a byte each
pub(crate) fn switch(system: &mut System, which: i32) {
    let Ok(which) = u32::try_from(which) else { return };
    const SCENE: u32 = 0x0027_7250;
    let Ok(holder) = system.call_guest(SCENE, &[], 50_000) else { return };
    let Some(list) = pointer(system, holder + 0x34) else { return };
    let (Some(bytes), most) = (pointer(system, list + 4), system.memory.read32(list + 8)) else { return };
    if which < most {
        system.memory.write8(bytes + which, 1);
        log::debug!("bosses: switch {which} is on");
    }
}

pub(crate) fn near(a: V, b: V) -> f32 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

impl Knuckle {
    /// for tests, a player who knows how it goes: where to push the stick, and the buttons (jump, throw)
    pub fn player(&self, system: &mut System) -> Option<([f32; 2], bool, bool)> {
        self.who.filter(|_| !matches!(self.does, Does::Sleeps | Does::Beaten | Does::Comes))?;
        let (block, _, _) = crate::odyssey::player(system)?;
        let me = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(block + k)));
        let guard = (self.hits > 0 && self.dizzy < 60).then_some(());
        let to = |at: V| {
            let far = near(at, me).max(1.0);
            ([(at[0] - me[0]) / far, (at[2] - me[2]) / far], far)
        };
        let beat = self.look % 40;
        Some(match self.does {
            Does::Follows(_) | Does::Falls(_) => {
                // round the room, never under the hand
                let angle = self.look as f32 * 0.025;
                (to([self.middle[0] + angle.sin() * 420.0, 0.0, self.middle[2] + angle.cos() * 420.0]).0, false, false)
            }
            Does::Claps => ([0.0, 0.0], true, false),
            Does::Spreads => ([0.0, 0.0], self.age > 92, false),
            Does::Sticks(both) => {
                let hand = if both[0] { 0 } else { 1 };
                let goal = if guard.is_some() && both != [true, true] { self.at[2 - hand] } else { self.at[hand + 1] };
                let (way, far) = to(goal);
                if far > 420.0 { (way, false, false) } else if beat < 3 { (way, false, false) } else { ([0.0, 0.0], false, beat == 6 || beat == 7) }
            }
            Does::Flown(_) => (to(self.at[0]).0, false, false),
            _ => ([0.0, 0.0], false, false),
        })
    }

    /// can Cappy take this one now?
    pub(crate) fn open(&self, actor: u32) -> bool {
        let Some(who) = self.who else { return false };
        match self.does {
            Does::Sticks(both) => (0..2).any(|i| both[i] && who[i + 1] == actor),
            Does::Flown(which) => who[which + 1] == actor,
            _ => false,
        }
    }

    fn goes(&mut self, does: Does) {
        log::debug!("bosses: {does:?} after {} frames, {} hits", self.age, self.hits);
        (self.does, self.age, self.turns) = (does, 0, true);
    }

    /// a part goes a step nearer to there
    fn drift(&mut self, part: usize, to: V, by: f32) {
        self.at[part] = [0, 1, 2].map(|k| self.at[part][k] + (to[k] - self.at[part][k]) * by);
    }

    pub(crate) fn frame(&mut self, system: &mut System) {
        let Some((block, _, _)) = crate::odyssey::player(system) else {
            if self.who.is_some() {
                crate::sounds::boss_stops(&mut system.mixer);
                *self = Knuckle::default();
            }
            return;
        };
        self.look += 1;
        let Some(who) = self.who else {
            if self.look % 30 == 1 && system.odyssey.real.is_some() {
                self.find(system);
            }
            return;
        };
        if self.does == Does::Beaten {
            return;
        }
        let page = system.odyssey.at_page();
        if system.memory.mapping_at(who[0]).is_none() || page == 0 {
            crate::sounds::boss_stops(&mut system.mixer);
            *self = Knuckle::default();
            return;
        }
        let mario = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(block + k)));
        if self.does == Does::Sleeps {
            // out of sight till Mario is in the room
            let m = self.middle;
            if self.age == 0 {
                self.age = 1;
                for one in who {
                    crate::capture::still(system, page, one, &mut self.off);
                    crate::odyssey::put_away(system, one);
                }
            } else if near(mario, m) < 1000.0 && (-60.0..700.0).contains(&(mario[1] - m[1])) {
                for one in who {
                    crate::odyssey::bring_back(system, one);
                    crate::capture::still(system, page, one, &mut self.off);
                }
                self.at = [[m[0], m[1] + 900.0, m[2] - 200.0], [m[0] - 420.0, m[1] + 900.0, m[2]], [m[0] + 420.0, m[1] + 900.0, m[2]]];
                self.goes(Does::Comes);
            }
            return;
        }
        self.age += 1;
        self.calm = self.calm.saturating_sub(1);
        self.dizzy = self.dizzy.saturating_sub(1);
        sound(system, cues(self.does, self.age));
        self.step(system, page, who, mario);
        if std::mem::take(&mut self.turns) {
            crate::sounds::boss_stops(&mut system.mixer);
            sound(system, cues(self.does, 0));
        }
        // where they are and look; a hand the game or Mario has goes by itself
        let own = |part: usize| match self.does {
            Does::Falls(which) | Does::Flown(which) => part != which + 1,
            _ => true,
        };
        for (part, one) in who.into_iter().enumerate() {
            if !own(part) || part > 0 && self.gone[part - 1] || system.memory.read16(one + 0x54) != 0 {
                continue;
            }
            crate::odyssey::move_to(system, one, self.at[part]);
            if let Some(pose) = pointer(system, one + 0x14) {
                let spins = if part == 0 && self.does == Does::Reels { self.age as f32 * 0.22 * (1.0 - self.age as f32 / REELS as f32) } else { 0.0 };
                crate::capture::face(system, pose, self.faces + spins);
            }
        }
    }

    fn find(&mut self, system: &mut System) {
        let mut who = [0; 3];
        for actor in crate::pipes::actors(system) {
            let name = system.memory.read32(actor + 0x10);
            if system.memory.mapping_at(name).is_some() {
                let name = system.memory.read_cstring(name, 24);
                if let Some(which) = NAMES.iter().position(|own| *own == name) {
                    who[which] = actor;
                }
            }
        }
        if who.contains(&0) {
            return;
        }
        self.middle = crate::pipes::place(system, who[0]).unwrap_or_default();
        // the ground under him, as the game found it
        self.middle[1] = f32::from_bits(system.memory.read32(who[0] + LANDS + 4));
        // what each level gives its Boom Boom: Mario may move, and he is beaten
        self.switches = if self.middle[2] > -5000.0 { [71, -1, 27] } else { [80, 81, 27] };
        log::info!("bosses: Knucklotec waits at {:.0?}", self.middle);
        self.who = Some(who);
    }

    fn step(&mut self, system: &mut System, page: u32, who: [u32; 3], mario: V) {
        let floor = self.middle[1];
        let away = (mario[0] - self.at[0][0], mario[2] - self.at[0][2]);
        if !matches!(self.does, Does::Reels | Does::Ends) {
            let by = (away.0.atan2(away.1) - self.faces + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            self.faces += by.clamp(-0.035, 0.035);
            // he drifts around the room, faster the more it hurt
            self.round += 0.006 + 0.004 * self.hits as f32;
        }
        let bob = (self.look as f32 * 0.05).sin() * 14.0;
        let home = [self.middle[0] + self.round.sin() * 330.0, floor + 34.0 + bob, self.middle[2] - self.round.cos() * 330.0];
        let (sin, cos) = self.faces.sin_cos();
        // beside his head, or from the second hit on one of them before it
        let guards = self.hits > 0 && self.dizzy == 0;
        let beside = |hand: usize, busy: Option<usize>, head: V| {
            let side = if hand == 0 { -1.0 } else { 1.0 };
            if guards && busy.is_some_and(|busy| busy != hand) {
                [head[0] + sin * 290.0, floor + 30.0 - bob, head[2] + cos * 290.0]
            } else {
                [head[0] + cos * side * 400.0, floor + 120.0 - bob, head[2] - sin * side * 400.0]
            }
        };
        let busy = match self.does {
            Does::Follows(which) | Does::Falls(which) | Does::Flown(which) => Some(which),
            Does::Sticks([true, false]) => Some(0),
            Does::Sticks([false, true]) => Some(1),
            _ => None,
        };
        if !matches!(self.does, Does::Reels | Does::Ends) {
            self.drift(0, home, if self.does == Does::Comes { 0.05 } else { 0.03 });
        }
        for hand in 0..2 {
            let own = matches!(self.does, Does::Spreads | Does::Claps | Does::Sticks([true, true]) | Does::Ends) || busy == Some(hand);
            if !own {
                self.drift(hand + 1, beside(hand, busy, self.at[0]), 0.07);
            }
        }
        // Cappy knocks the hand before his face away
        if let (true, Some(busy), Some(cappy)) = (guards, busy, system.odyssey.cappy_at(system)) {
            let guard = self.at[2 - busy];
            if near(cappy, guard) < 210.0 && (cappy[1] - guard[1] - 100.0).abs() < 200.0 {
                self.dizzy = 260;
                crate::odyssey::emit(system, page, who[2 - busy], "Hit");
                sound(system, &["MapReaction"]);
                log::debug!("bosses: his hand is out of the way");
            }
        }
        match self.does {
            Does::Comes if self.age == 1 => switch(system, self.switches[0]),
            Does::Comes if self.age > 100 => self.goes(Does::Follows(0)),
            Does::Follows(which) => {
                self.bring(system, page, who, which);
                self.drift(which + 1, [mario[0], floor + HIGH, mario[2]], 0.10 + 0.02 * self.hits as f32);
                if self.age > FOLLOWS - 14 * self.hits as u32 {
                    crate::odyssey::move_to(system, who[which + 1], self.at[which + 1]);
                    let (mut its, others): (Vec<_>, Vec<_>) = std::mem::take(&mut self.off).into_iter().partition(|(_, owner)| *owner == who[which + 1]);
                    self.off = others;
                    crate::odyssey::let_feel(system, &mut its);
                    for (k, v) in [self.at[which + 1][0], floor, self.at[which + 1][2]].into_iter().enumerate() {
                        system.memory.write32(who[which + 1] + LANDS + 4 * k as u32, v.to_bits());
                    }
                    crate::capture::does(system, who[which + 1], SIGN);
                    self.goes(Does::Falls(which));
                }
            }
            Does::Falls(which) => {
                let hand = who[which + 1];
                self.at[which + 1] = crate::pipes::place(system, hand).unwrap_or(self.at[which + 1]);
                let up = pointer(system, hand + NERVES).is_some_and(|nerves| crate::capture::now(system, nerves) == RECOVERS);
                let lies = self.at[which + 1][1] < floor + 6.0;
                self.lies = if lies { self.lies + 1 } else { 0 };
                match self.lies {
                    1 => {
                        sound(system, &["GraspImpact"]);
                        if system.odyssey.heard().is_some() {
                            // his own sound instead of the Thwomp's
                            crate::capture::still(system, page, hand, &mut self.off);
                            crate::odyssey::emit(system, page, hand, "Land");
                        }
                    }
                    6 => sound(system, &["GraspIce"]),
                    _ => {}
                }
                if up || self.lies > 26 || self.age > 300 {
                    self.lies = 0;
                    crate::capture::still(system, page, hand, &mut self.off);
                    self.goes(Does::Sticks([which == 0, which == 1]));
                }
            }
            Does::Spreads => {
                for hand in 0..2 {
                    self.bring(system, page, who, hand);
                    let side = if hand == 0 { -1.0 } else { 1.0 };
                    let shakes = if self.age > 60 { (self.age as f32 * 1.7).sin() * 9.0 } else { 0.0 };
                    let to = if self.age < 60 { mario } else { self.at_clap() };
                    self.drift(hand + 1, [to[0] + cos * side * (520.0 + shakes), floor, to[2] - sin * side * (520.0 + shakes)], 0.12);
                }
                if self.age > 96 {
                    self.goes(Does::Claps);
                }
            }
            Does::Claps => {
                let to = self.at_clap();
                for hand in 0..2 {
                    let side = if hand == 0 { -1.0 } else { 1.0 };
                    let far = (520.0 - 30.0 * self.age as f32).max(150.0);
                    self.at[hand + 1] = [to[0] + cos * side * far, floor, to[2] - sin * side * far];
                    if near(self.at[hand + 1], mario) < 165.0 && mario[1] < floor + 150.0 && self.calm == 0 {
                        system.odyssey.struck();
                        self.calm = 150;
                        log::debug!("bosses: clapped, Mario is {:.0} high after {}", mario[1] - floor, self.age);
                    }
                }
                if self.age > 14 {
                    crate::odyssey::emit(system, page, who[1], "Land");
                    self.goes(Does::Sticks([true, true]));
                }
            }
            Does::Sticks(both) => {
                if let Some(which) = (0..2).find(|&i| both[i] && system.odyssey.has(who[i + 1])) {
                    self.goes(Does::Flown(which));
                } else if self.age > STICKS {
                    self.on(both);
                } else if self.age > STICKS - 50 {
                    for hand in (0..2).filter(|&i| both[i]) {
                        self.at[hand + 1][0] += (self.age as f32 * 2.1).sin() * 7.0;
                    }
                }
            }
            Does::Flown(which) => {
                let hand = who[which + 1];
                if !system.odyssey.has(hand) {
                    // into a wall, or he let go
                    sound(system, &["GraspRelease"]);
                    self.gone[which] = system.memory.read16(hand + 0x54) != 0;
                    self.at[which + 1] = crate::pipes::place(system, hand).unwrap_or(self.at[which + 1]);
                    self.on([which == 0, which == 1]);
                } else if let Some(at) = crate::pipes::place(system, hand) {
                    if guards && near(at, self.at[2 - which]) < 230.0 {
                        log::debug!("bosses: into the other hand");
                        sound(system, &["GraspMovePain"]);
                        system.odyssey.bang();
                    } else if near(at, self.at[0]) < 330.0 {
                        self.hits += 1;
                        system.odyssey.bang();
                        self.gone[which] = true;
                        crate::odyssey::emit(system, page, who[0], "Explosion");
                        self.goes(if self.hits >= HITS { Does::Ends } else { Does::Reels });
                    }
                }
            }
            Does::Reels => {
                let back = (self.at[0][0] - self.middle[0], self.at[0][2] - self.middle[2]);
                if near(self.at[0], self.middle) < 420.0 {
                    let far = back.0.hypot(back.1).max(1.0);
                    self.at[0][0] += back.0 / far * 9.0 * (1.0 - self.age as f32 / REELS as f32);
                    self.at[0][2] += back.1 / far * 9.0 * (1.0 - self.age as f32 / REELS as f32);
                }
                if self.age > REELS {
                    self.next = 0;
                    self.dizzy = 0;
                    self.goes(if self.hits == 2 { Does::Spreads } else { Does::Follows(0) });
                }
            }
            Does::Ends => {
                self.faces += 0.05 + self.age as f32 * 0.002;
                self.at[0][0] += (self.age as f32 * 2.3).sin() * 8.0;
                if self.age % 22 == 1 {
                    crate::odyssey::emit(system, page, who[self.age as usize / 22 % 3], "Explosion");
                }
                if self.age > 130 {
                    for one in who {
                        crate::odyssey::emit(system, page, one, "Explosion");
                        crate::odyssey::put_away(system, one);
                    }
                    switch(system, self.switches[1]);
                    switch(system, self.switches[2]);
                    log::info!("bosses: Knucklotec is beaten");
                    self.goes(Does::Beaten);
                }
            }
            _ => {}
        }
    }

    /// where the clap goes: Mario's place when the hands stopped following him
    fn at_clap(&self) -> V {
        [0, 1, 2].map(|k| (self.at[1][k] + self.at[2][k]) / 2.0)
    }

    /// what comes after these stuck in the ground
    fn on(&mut self, both: [bool; 2]) {
        self.next = if both[0] && !both[1] { 1 } else { 0 };
        self.goes(if self.hits == 2 && !both[1] { Does::Spreads } else { Does::Follows(self.next) });
    }

    /// a hand that was flown into something comes back
    fn bring(&mut self, system: &mut System, page: u32, who: [u32; 3], hand: usize) {
        if std::mem::take(&mut self.gone[hand]) {
            self.at[hand + 1] = [self.at[0][0], self.middle[1] + 900.0, self.at[0][2]];
            crate::odyssey::move_to(system, who[hand + 1], self.at[hand + 1]);
            crate::odyssey::bring_back(system, who[hand + 1]);
            crate::capture::still(system, page, who[hand + 1], &mut self.off);
        }
    }
}
