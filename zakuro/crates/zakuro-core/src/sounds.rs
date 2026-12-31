//! Odyssey's sounds for Odyssey's moves, out of the player's own copy: which sound a move makes, on which frame, how loud
//! and how high all comes from the game's own list. 3D Land's sounds for the same moves are silent meanwhile.

use crate::smo::{file, u16_at, u32_at, unpack};
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use zakuro_cpu::Bus;

/// the parts of the list Mario and Cappy use
const LISTS: [&str; 28] = [
    "PackunFire", "Moon", "CounterLife", "Mario", "MarioFoot", "MarioShakeNoise", "MarioVoice", "Dokan", "DokanCommon", "PossessCap", "BossKnuckleL", "BossKnuckleBody", "Breeda", "BreedaWanwan", "ElectricWireMover", "Zipper",
    "Stacker", "StackerCap", "Frog", "CapMan",
    "MarioDot", "CoinDot", "BlockQuestion2D", "BlockBrickBreak2D", "Kuribo2D", "Nokonoko2D", "Dokan2D", "LifeUpItem2D"];
/// those of the old-school walls
const DOTS: usize = 20;
/// and of those that are alive in the kingdoms: all of theirs, by animation
const ALIVE: std::ops::Range<usize> = 16..DOTS;
/// moves whose sounds are read, by how their names begin
const MOVES: [&str; 31] = [
    "Brake", "ClashWorldStandUp", "Hip", "Jump", "Rolling", "Land", "Spin", "Squat", "StartSpin", "Wall", "Swim", "HeadSl", "DiveIn", "Dokan", "FlyingWait", "Trample", "Damage", "Kick", "Pole", "TouchJump", "Push", "DashTurn", "Slide", "Brake", "Turn", "Run", "Dash",
    "Snooze", "Sleep", "WaitRelax", "TractorBubble",
];
/// what's played by something happening and not by an animation
const EVENTS: [&str; 114] = [
    "PackunChokeStart", "Choke", "vCapChoke", "PackunVomit", "vCapVomit",
    "GotShine", "vDemoGetShine", "LifeAlert", "UiItemGet", "CounterLifeMaxLost",
    "Land", "RunL", "RunR", "Accel", "AccelSecond", "RollingLand", "Throw", "Catch", "HitColStatic", "WaterIn", "WaterOut", "PlWaterIn", "PlWaterInMedSlow", "PlWaterOut", "SwimIntoWater", "SwimOutWater", "DokanDirectIn", "DokanIn", "StepLight", "SwimStand",
    // Knucklotec's
    "DBSScream", "FingerSnap", "AttackGraspSign", "VoiceAttackOnSand", "GraspImpact", "GraspIce", "VoiceAttackOnIce", "FingerSnapSwoon", "SwoonLv", "SwoonEnd", "SwitchOn", "GraspMove", "GraspMoveCap", "GraspRelease", "GraspMovePain",
    "HitImpact", "StoneBeat", "GraspMoveHitVoice", "GraspMoveHit", "DamageFlash", "VoiceAttackOnDoubleHand", "Slap", "MapReaction", "DBEVoiceDie01", "DBECollapse",
    // Madame Broode's and her Chain Chomp's
    "Breeda:CatchWanwan", "Breeda:Damage", "Breeda:DemoBattleEndFoot1", "Breeda:SlapSign", "Breeda:ThrowWanwan", "Breeda:ThrowWanwanSign", "Breeda:VDamage", "Breeda:VDamage2", "Breeda:VDamageRecover", "Breeda:VDemoBattleEnd00DamageLast", "Breeda:VDemoBattleEnd01Writhe", "Breeda:VDemoBattleEnd03Dead", "Breeda:VDemoBattleStart1stLaugh", "Breeda:VDemoBattleStart2ndZoom", "Breeda:VPanicPull_loop", "Breeda:VPanicStart", "Breeda:VSlapAngry", "Breeda:VSlapSign", "Breeda:VThrowWanwan", "Breeda:VThrowWanwanSign", "BreedaWanwan:AttackEnd", "BreedaWanwan:Chain", "BreedaWanwan:ChainRattleBase", "BreedaWanwan:ChainSub", "BreedaWanwan:DemoBattleEndExplosion", "BreedaWanwan:EmLandM", "BreedaWanwan:HitDull", "BreedaWanwan:SpinAttack", "BreedaWanwan:SpinAttack2", "BreedaWanwan:SwoonLoop", "BreedaWanwan:VBark",
    // the old-school walls'
    "Dot:MarioDot:Jump", "Dot:MarioDot:Slip", "Dot:MarioDot:Dead", "Dot:CoinDot:PgGot", "Dot:BlockQuestion2D:Reaction", "Dot:BlockBrickBreak2D:Break", "Dot:Kuribo2D:Stomped", "Dot:Nokonoko2D:Stomped", "Dot:Nokonoko2D:BlowDown", "Dot:Nokonoko2D:HitWall",
    "Dot:Dokan2D:PgIn", "Dot:Dokan2D:PgOut", "Dot:LifeUpItem2D:Appear", "Dot:LifeUpItem2D:Get",
    // a zipper's
    "Zip:MoveBase", "Zip:MoveClose", "Zip:MoveEnd", "Zip:MoveOpen", "Zip:Start",
    // a power line's
    "Spark:End", "Spark:Lightning", "Spark:Move", "Spark:MoveStart", "Spark:NoHit", "Spark:PointReach", "Spark:PointThrough", "Spark:Start", "Spark:Wait",
];
/// how Odyssey turns a sound's volume into loudness, measured in its own output, and how loud 3D Land is next to it
const LOUD: f32 = 1.1 / 127.0;
const NEXT_TO: f32 = 1.2;
/// and how loud the old-school walls' tune is: 0.518 of the file's in Odyssey's own output
const TUNES: f32 = 0.62;

/// a value of the list's
#[derive(Debug, Clone)]
enum Value {
    Text(String),
    List(Vec<Value>),
    Map(HashMap<String, Value>),
    Flag(bool),
    Number(f32),
    Nothing,
}

impl Value {
    fn get(&self, key: &str) -> &Value {
        match self {
            Value::Map(map) => map.get(key).unwrap_or(&Value::Nothing),
            _ => &Value::Nothing,
        }
    }
    fn list(&self) -> &[Value] {
        if let Value::List(list) = self { list } else { &[] }
    }
    fn text(&self) -> &str {
        if let Value::Text(text) = self { text } else { "" }
    }
    fn flag(&self) -> bool {
        matches!(self, Value::Flag(true))
    }
    fn number(&self, or: f32) -> f32 {
        if let Value::Number(number) = self { *number } else { or }
    }
}

/// Nintendo's binary lists (BYML)
fn values(b: &[u8]) -> Option<Value> {
    if b.get(..2)? != b"YB" {
        return None;
    }
    let long = |at: usize| Some(u32_at(b, at)? as usize >> 8);
    let texts = |at: usize| -> Option<Vec<String>> {
        if at == 0 {
            return Some(Vec::new());
        }
        (0..long(at)?).map(|i| {
            let rest = b.get(at + u32_at(b, at + 4 + 4 * i)? as usize..)?;
            Some(String::from_utf8_lossy(&rest[..rest.iter().position(|&c| c == 0)?]).into_owned())
        }).collect()
    };
    let (keys, strings) = (texts(u32_at(b, 4)? as usize)?, texts(u32_at(b, 8)? as usize)?);
    fn node(b: &[u8], keys: &[String], strings: &[String], kind: u8, word: u32, deep: u32) -> Option<Value> {
        if deep > 16 {
            return None;
        }
        let at = word as usize;
        Some(match kind {
            0xA0 => Value::Text(strings.get(at)?.clone()),
            0xC0 => {
                let count = u32_at(b, at)? as usize >> 8;
                let from = at + 4 + count.div_ceil(4) * 4;
                Value::List((0..count).map(|i| node(b, keys, strings, *b.get(at + 4 + i)?, u32_at(b, from + 4 * i)?, deep + 1)).collect::<Option<_>>()?)
            }
            0xC1 => {
                let count = u32_at(b, at)? as usize >> 8;
                Value::Map((0..count).map(|i| {
                    let head = u32_at(b, at + 4 + 8 * i)?;
                    Some((keys.get(head as usize & 0xFF_FFFF)?.clone(), node(b, keys, strings, (head >> 24) as u8, u32_at(b, at + 8 + 8 * i)?, deep + 1)?))
                }).collect::<Option<_>>()?)
            }
            0xD0 => Value::Flag(word != 0),
            0xD1 => Value::Number(word as i32 as f32),
            0xD2 => Value::Number(f32::from_bits(word)),
            0xD3 => Value::Number(word as f32),
            _ => Value::Nothing,
        })
    }
    let root = u32_at(b, 12)?;
    node(b, &keys, &strings, *b.get(root as usize)?, root, 0)
}

/// one recording, one channel
#[derive(Debug)]
pub struct Wave {
    rate: f32,
    data: Vec<i16>,
    /// where it goes on after its end
    again: Option<usize>,
}

/// a sound of the archive's: the recordings it picks from, each w/ how loud and how fast it's played
#[derive(Debug, Clone)]
struct Take {
    wave: Arc<Wave>,
    loud: f32,
    fast: f32,
    /// at random in these ranges
    volume: (f32, f32),
    semitones: (f32, f32),
}

/// one line of the list: a sound and how it's played
#[derive(Debug, Clone)]
struct Part {
    takes: Vec<Take>,
    delay: f32,
    delay_random: f32,
    semitones: f32,
    semitones_random: f32,
    loud: f32,
    loud_random: f32,
    fade: f32,
    fade_random: f32,
    dull: Option<f32>,
    longest: Option<f32>,
    /// quieter when slow: from which speed to which, and the loudness at both
    speed: Option<[f32; 4]>,
    /// Cappy's own: how strongly being far from the camera counts
    far: Option<f32>,
}

#[derive(Debug, Clone)]
struct Play {
    parts: Vec<Part>,
    one: bool,
    /// goes on as long as the animation, or ends w/ it
    level: bool,
    ends: bool,
    voice: bool,
}

/// everything read from the player's copy
#[derive(Debug, Default)]
pub struct Book {
    plays: HashMap<String, Play>,
    /// by animation: what's played from which frame on
    moves: HashMap<String, Vec<(String, f32)>>,
    alive: HashMap<String, Vec<(String, f32)>>,
}

/// the folder w/ the sounds in it, next to the one w/ the models
pub(crate) fn folder(objects: &Path) -> Option<PathBuf> {
    [objects.join("SoundData"), objects.parent()?.join("SoundData"), objects.to_owned()].into_iter().find(|path| path.join("SeDataBase.szs").is_file())
}

/// an archive on the disk: 120 MB of which a few are needed
struct Archive {
    file: File,
    files: HashMap<u32, (u64, usize)>,
}

impl Archive {
    fn open(path: &Path) -> Option<Archive> {
        let mut file = File::open(path).ok()?;
        let head = read(&mut file, 0, 0x100)?;
        let start = u32_at(&head, 12)? as u64;
        let head = read(&mut file, start, 0x40)?;
        let (info, data) = (block(&head, 0x7800)?, block(&head, 0x7801)?);
        let info = read(&mut file, start + info.0 as u64, info.1)?;
        let mut files = HashMap::new();
        for i in 0..u32_at(&info, 8)? as usize {
            let at = 8 + u32_at(&info, 8 + 8 + 8 * i)? as usize;
            let (id, from, long) = (u32_at(&info, at)?, u32_at(&info, at + 8)?, u32_at(&info, at + 12)? as usize);
            if from != u32::MAX {
                files.insert(id, (start + data.0 as u64 + 8 + from as u64, long));
            }
        }
        Some(Archive { file, files })
    }
}

fn read(file: &mut File, at: u64, long: usize) -> Option<Vec<u8>> {
    if long > 1 << 26 {
        return None;
    }
    let mut bytes = vec![0; long];
    file.seek(SeekFrom::Start(at)).ok()?;
    let mut got = 0;
    while got < long {
        match file.read(&mut bytes[got..]).ok()? {
            0 => break,
            n => got += n,
        }
    }
    bytes.truncate(got);
    Some(bytes)
}

/// where a block of one of these files is and how long
fn block(b: &[u8], kind: u16) -> Option<(usize, usize)> {
    (0..u16_at(b, 0x10)? as usize).find_map(|i| {
        let at = 0x14 + 12 * i;
        (u16_at(b, at)? == kind).then_some((u32_at(b, at + 4)? as usize, u32_at(b, at + 8)? as usize))
    })
}

/// the sounds of the game's archive
struct Sounds {
    list: Vec<u8>,
    info: usize,
    names: HashMap<String, usize>,
    archives: Vec<Archive>,
    /// files read so far and recordings
    small: HashMap<u32, Arc<Vec<u8>>>,
    waves: HashMap<(u32, u32), Option<Arc<Wave>>>,
}

impl Sounds {
    fn open(folder: &Path, list: &str, archives: &[&str]) -> Option<Sounds> {
        let archives = archives.iter().filter_map(|name| Archive::open(&folder.join(name))).collect();
        Self::of(std::fs::read(folder.join(list)).ok()?, archives)
    }

    /// some creatures have a file of their own, w/ their list and recordings in one
    fn own(path: &Path) -> Option<Sounds> {
        let mut file = File::open(path).ok()?;
        let head = read(&mut file, 0, 0x100)?;
        let start = u32_at(&head, 12)? as usize;
        let list = std::fs::read(path).ok()?.get(start..)?.to_vec();
        let data = block(&list, 0x2002)?.0 + 8;
        let info = block(&list, 0x2001)?.0 + 8;
        let table = info + (0..10).find(|i| u16_at(&list, info + 8 * i) == Some(0x2106)).and_then(|i| u32_at(&list, info + 8 * i + 4))? as usize;
        let mut files = HashMap::new();
        for i in 0..u32_at(&list, table)? as usize {
            let at = table + u32_at(&list, table + 8 + 8 * i)? as usize;
            if u16_at(&list, at)? == 0x220C {
                let one = at + u32_at(&list, at + 4)? as usize;
                files.insert(i as u32, ((start + data + u32_at(&list, one + 4)? as usize) as u64, u32_at(&list, one + 8)? as usize));
            }
        }
        Self::of(list, vec![Archive { file, files }])
    }

    fn of(list: Vec<u8>, archives: Vec<Archive>) -> Option<Sounds> {
        let texts = block(&list, 0x2000)?.0 + 8;
        let mut by_number = Vec::new();
        for i in 0..2 {
            if u16_at(&list, texts + 8 * i)? == 0x2400 {
                let base = texts + u32_at(&list, texts + 8 * i + 4)? as usize;
                for k in 0..u32_at(&list, base)? as usize {
                    let at = base + 4 + 12 * k;
                    let (from, long) = (base + u32_at(&list, at + 4)? as usize, u32_at(&list, at + 8)? as usize);
                    by_number.push(String::from_utf8_lossy(list.get(from..from + long.checked_sub(1)?)?).into_owned());
                }
            }
        }
        let info = block(&list, 0x2001)?.0 + 8;
        let mut sounds = Sounds { list, info, names: HashMap::new(), archives, small: HashMap::new(), waves: HashMap::new() };
        let table = sounds.table(0x2100)?;
        for i in 0..u32_at(&sounds.list, table)? as usize {
            let at = sounds.entry(table, i)?;
            if u32_at(&sounds.list, at + 0x14)? & 1 != 0 {
                if let Some(name) = by_number.get(u32_at(&sounds.list, at + 0x18)? as usize) {
                    sounds.names.insert(name.clone(), at);
                }
            }
        }
        Some(sounds)
    }

    fn table(&self, kind: u16) -> Option<usize> {
        (0..8).find_map(|i| (u16_at(&self.list, self.info + 8 * i)? == kind).then(|| Some(self.info + u32_at(&self.list, self.info + 8 * i + 4)? as usize))?)
    }

    fn entry(&self, table: usize, i: usize) -> Option<usize> {
        (i < u32_at(&self.list, table)? as usize).then(|| Some(table + u32_at(&self.list, table + 8 + 8 * i)? as usize))?
    }

    fn small(&mut self, id: u32) -> Option<Arc<Vec<u8>>> {
        if let Some(bytes) = self.small.get(&id) {
            return Some(bytes.clone());
        }
        let bytes = self.archives.iter_mut().find_map(|archive| {
            let &(at, long) = archive.files.get(&id)?;
            read(&mut archive.file, at, long)
        })?;
        let bytes = Arc::new(bytes);
        self.small.insert(id, bytes.clone());
        Some(bytes)
    }

    /// one recording of an archive of them
    fn wave(&mut self, archive: u32, number: u32) -> Option<Arc<Wave>> {
        if let Some(wave) = self.waves.get(&(archive, number)) {
            return wave.clone();
        }
        let wave = (|| {
            let at = self.entry(self.table(0x2103)?, archive as usize & 0xFF_FFFF)?;
            let id = u32_at(&self.list, at)?;
            let from = self.archives.iter_mut().find(|archive| archive.files.contains_key(&id))?;
            let (start, _) = from.files[&id];
            let head = read(&mut from.file, start, 0x40)?;
            let blocks: Vec<_> = (0..2).filter_map(|i| Some((u32_at(&head, 0x14 + 12 * i + 4)? as u64, 0))).map(|(at, _): (u64, u8)| at).collect();
            let entry = read(&mut from.file, start + blocks.first()? + 8 + 4 + 12 * number as u64, 12)?;
            let bytes = read(&mut from.file, start + blocks.get(1)? + 8 + u32_at(&entry, 4)? as u64, u32_at(&entry, 8)? as usize)?;
            wave(&bytes).map(Arc::new)
        })();
        self.waves.insert((archive, number), wave.clone());
        wave
    }

    fn takes(&mut self, name: &str) -> Option<Vec<Take>> {
        let at = *self.names.get(name)?;
        let (id, volume, kind) = (u32_at(&self.list, at)?, self.list[at + 8], u16_at(&self.list, at + 12)?);
        let detail = at + u32_at(&self.list, at + 16)? as usize;
        let loud = volume as f32 * LOUD;
        let f = self.small(id)?;
        match kind {
            0x2202 => {
                let info = block(&f, 0x6800)?.0 + 8;
                let (waves, sounds) = (info + u32_at(&f, info + 4)? as usize, info + u32_at(&f, info + 12)? as usize);
                let sound = sounds + u32_at(&f, sounds + 8 + 8 * u32_at(&self.list, detail)? as usize)? as usize;
                let (about, notes) = (sound + u32_at(&f, sound + 4)? as usize, sound + u32_at(&f, sound + 20)? as usize);
                // pan, then how high
                let flags = u32_at(&f, about)?;
                let fast = if flags & 2 != 0 { f32::from_bits(u32_at(&f, about + 4 + 4 * (flags & 1) as usize)?) } else { 1.0 };
                let note = notes + u32_at(&f, notes + 8)? as usize;
                let which = waves + 4 + 8 * u32_at(&f, note)? as usize;
                let wave = self.wave(u32_at(&f, which)?, u32_at(&f, which + 4)?)?;
                Some(vec![Take { wave, loud, fast, volume: (1.0, 1.0), semitones: (0.0, 0.0) }])
            }
            0x2203 => {
                let banks = detail + u32_at(&self.list, detail + 4)? as usize;
                let bank = self.entry(self.table(0x2101)?, u32_at(&self.list, banks + 4)? as usize & 0xFF_FFFF)?;
                let bank = self.small(u32_at(&self.list, bank)?)?;
                let start = if u32_at(&self.list, detail + 12)? & 1 != 0 { u32_at(&self.list, detail + 16)? as usize } else { 0 };
                let mut takes = Vec::new();
                let data = block(&f, 0x5000)?.0 + 8;
                self.sequence(&f, data, start, &bank, loud, &mut takes)?;
                Some(takes)
            }
            _ => None,
        }
    }

    /// the little programs some sounds are: an instrument and a note, w/ some of it at random. Every way it can go is one take
    fn sequence(&mut self, f: &[u8], data: usize, start: usize, bank: &[u8], loud: f32, takes: &mut Vec<Take>) -> Option<()> {
        let mut at = data + start;
        let (mut programs, mut volume, mut bend, mut level) = ((0i32, 0i32), (1.0f32, 1.0f32), (0.0f32, 0.0f32), 1.0f32);
        // keys up, each its own recording. And a number the program makes at random for that
        let (mut keys, mut number) = (vec![0i32], (0i32, 1i32));
        let mut back = Vec::new();
        let varied = |at: &mut usize| -> Option<i32> {
            let mut value = 0;
            loop {
                let byte = *f.get(*at)?;
                *at += 1;
                value = value << 7 | (byte & 0x7F) as i32;
                if byte & 0x80 == 0 {
                    return Some(value);
                }
            }
        };
        for _ in 0..64 {
            let mut command = *f.get(at)?;
            at += 1;
            let random = command == 0xA0;
            // only for a ground told to it, which isn't
            let skip = command == 0xA2;
            if command == 0xA1 {
                // a value out of a variable: only the keys come from one
                if *f.get(at)? != 0xC3 {
                    return None;
                }
                at += 2;
                keys = (0..=number.0.clamp(0, 11)).map(|i| i * number.1).collect();
                continue;
            }
            if random || skip {
                command = *f.get(at)?;
                at += 1;
            }
            let mut range = |at: &mut usize, wide: bool| -> Option<(i32, i32)> {
                if random {
                    *at += 4;
                    return Some((u16_at(f, *at - 4)? as i16 as i32, u16_at(f, *at - 2)? as i16 as i32));
                }
                let one = if wide {
                    varied(at)?
                } else {
                    *at += 1;
                    *f.get(*at - 1)? as i8 as i32
                };
                Some((one, one))
            };
            match command {
                0..=0x7F => {
                    let hard = *f.get(at)? as f32 / 127.0;
                    at += 1;
                    range(&mut at, true)?;
                    for program in programs.0..=programs.1.min(programs.0 + 15) {
                        for up in &keys {
                            let played = (command as i32 + up).clamp(0, 127);
                            let Some((archive, number, key, own)) = instrument(bank, program as usize, played as u8) else { continue };
                            let Some(wave) = self.wave(archive, number) else { continue };
                            let up = played as f32 - key;
                            takes.push(Take { wave, loud: loud * hard * hard * own * level, fast: 1.0, volume: (volume.0 * volume.0, volume.1 * volume.1), semitones: (up + bend.0, up + bend.1) });
                        }
                    }
                    // the ones after it play right behind it or w/ it, quieter: one's enough
                    return Some(());
                }
                0x80 => _ = range(&mut at, true)?,
                0x81 => {
                    let new = range(&mut at, true)?;
                    if !skip {
                        programs = new;
                    }
                }
                0x89 => {
                    let to = u32_at(f, at)? as usize & 0xFF_FFFF;
                    at = data + to;
                }
                0xC1 => volume = range(&mut at, false).map(|(a, b)| (a as f32 / 127.0, b as f32 / 127.0))?,
                0xD5 => level = range(&mut at, false).map(|(a, _)| (a as f32 / 127.0).powi(2))?,
                0xC3 => keys = range(&mut at, false).map(|(a, b)| (a..=b.min(a + 12)).collect())?,
                0xC4 => bend = range(&mut at, false).map(|(a, b)| (a as f32 / 64.0, b as f32 / 64.0))?,
                0x8A => {
                    back.push(at + 3);
                    at = data + (u32_at(f, at)? & 0xFF_FFFF) as usize;
                }
                0xFD => at = back.pop()?,
                0xF0 => {
                    let value = u16_at(f, at + 2)? as i16 as i32;
                    match *f.get(at)? {
                        0x86 => number = (value, 1),
                        0x83 => number.1 *= value,
                        _ => {}
                    }
                    at += 4;
                }
                0xFE => at += 2,
                0x88 => at += 4,
                0xE0..=0xE4 => at += if random { 4 } else { 2 },
                0x90..=0xDF => _ = range(&mut at, false)?,
                _ => return Some(()),
            }
        }
        Some(())
    }
}

/// which recording an instrument has for a key, the key it was made at and its loudness
fn instrument(b: &[u8], program: usize, key: u8) -> Option<(u32, u32, f32, f32)> {
    let info = block(b, 0x5800)?.0 + 8;
    let (waves, list) = (info + u32_at(b, info + 4)? as usize, info + u32_at(b, info + 12)? as usize);
    let part = |at: usize, value: u8| -> Option<usize> {
        // one for all, one per range or one per key
        let table = at.checked_add(u32_at(b, at + 4)? as usize)?;
        let one = match u16_at(b, at)? {
            0x6000 => table,
            0x6001 => {
                let count = u32_at(b, table)? as usize;
                let which = (0..count).find(|&i| b.get(table + 4 + i).is_some_and(|&to| value <= to))?;
                table + 4 + count.div_ceil(4) * 4 + 8 * which
            }
            0x6002 => {
                let (from, to) = (*b.get(table)?, *b.get(table + 1)?);
                (from..=to).contains(&value).then(|| table + 4 + 8 * (value - from) as usize)?
            }
            _ => return None,
        };
        let to = u32_at(b, one + 4)?;
        (to != u32::MAX).then_some(table + to as usize)
    };
    if program >= u32_at(b, list)? as usize || u32_at(b, list + 8 + 8 * program)? == u32::MAX {
        return None;
    }
    let region = part(list + u32_at(b, list + 8 + 8 * program)? as usize, key)?;
    let sound = part(region, 127)?;
    let flags = u32_at(b, sound + 4)?;
    let option = |bit: u32| (flags & 1 << bit != 0).then(|| u32_at(b, sound + 8 + 4 * (flags & ((1 << bit) - 1)).count_ones() as usize)).flatten();
    let which = waves + 4 + 8 * u32_at(b, sound)? as usize;
    Some((u32_at(b, which)?, u32_at(b, which + 4)?, option(0).unwrap_or(60) as f32, (option(1).unwrap_or(127) as f32 / 127.0).powi(2)))
}

/// one recording (BFWAV), of two channels the middle
fn wave(b: &[u8]) -> Option<Wave> {
    let (info, data) = (block(b, 0x7000)?.0 + 8, block(b, 0x7001)?.0 + 8);
    let (kind, looped) = (*b.get(info)?, *b.get(info + 1)? != 0);
    let (rate, again, count) = (u32_at(b, info + 4)?, u32_at(b, info + 8)? as usize, u32_at(b, info + 12)? as usize);
    if count > 1 << 22 || rate == 0 {
        return None;
    }
    let channels = u32_at(b, info + 20)? as usize;
    let mut sum = vec![0i32; count];
    for channel in 0..channels.min(2) {
        let at = info + 20 + u32_at(b, info + 20 + 8 + 8 * channel)? as usize;
        let mut from = data + u32_at(b, at + 4)? as usize;
        match kind {
            1 => {
                for (i, to) in sum.iter_mut().enumerate() {
                    *to += u16_at(b, from + 2 * i)? as i16 as i32;
                }
            }
            2 => {
                let about = at + u32_at(b, at + 12)? as usize;
                let factors: Vec<i32> = (0..16).map(|i| Some(u16_at(b, about + 2 * i)? as i16 as i32)).collect::<Option<_>>()?;
                let (mut one, mut two) = (u16_at(b, about + 34)? as i16 as i32, u16_at(b, about + 36)? as i16 as i32);
                for chunk in sum.chunks_mut(14) {
                    let head = *b.get(from)?;
                    let (scale, pair) = (1 << (head & 15), (head >> 4 & 7) as usize * 2);
                    for (k, to) in chunk.iter_mut().enumerate() {
                        let byte = *b.get(from + 1 + k / 2)?;
                        let bits = if k % 2 == 0 { byte >> 4 } else { byte & 15 } as i32;
                        let bits = if bits > 7 { bits - 16 } else { bits };
                        let new = (((bits * scale) << 11) + 1024 + factors[pair] * one + factors[pair + 1] * two >> 11).clamp(-32768, 32767);
                        (two, one) = (one, new);
                        *to += new;
                    }
                    from += 8;
                }
            }
            _ => return None,
        }
    }
    let over = channels.clamp(1, 2) as i32;
    Some(Wave { rate: rate as f32, data: sum.into_iter().map(|v| (v / over) as i16).collect(), again: (looped && again < count).then_some(again) })
}

/// one of the tunes that are files of their own (BFSTM), both sides in one
pub(crate) fn stream(objects: &Path, name: &str) -> Option<Arc<Wave>> {
    let folder = folder(objects)?.join("stream");
    let path = std::fs::read_dir(folder).ok()?.flatten().map(|one| one.path()).find(|path| path.file_name().is_some_and(|file| file.to_string_lossy().starts_with(&format!("{name}."))))?;
    recording(&std::fs::read(path).ok()?)
}

/// such a file's sound, Odyssey's kind or the 3D game's
pub(crate) fn recording(b: &[u8]) -> Option<Arc<Wave>> {
    let part = |i: usize| Some((u16_at(b, 0x14 + 12 * i)?, u32_at(b, 0x18 + 12 * i)? as usize));
    let find = |kind: u16| (0..u16_at(b, 0x10)? as usize).find_map(|i| part(i).filter(|(own, _)| *own == kind)).map(|(_, at)| at + 8);
    let (info, data) = (find(0x4000)?, find(0x4002)?);
    let about = info + u32_at(b, info + 4)? as usize;
    let word = |i: usize| u32_at(b, about + 4 * i).map(|v| v as usize);
    let (kind, looped, channels) = (*b.get(about)?, *b.get(about + 1)? != 0, *b.get(about + 2)? as usize);
    let (rate, again, count, blocks, size, each) = (word(1)?, word(2)?, word(3)?, word(4)?, word(5)?, word(6)?);
    let (last, first) = (word(9)?, data + u32_at(b, about + 0x34)? as usize);
    if !matches!(b.get(..4)?, b"FSTM" | b"CSTM") || kind != 2 || !(1..=2).contains(&channels) || count > 1 << 24 || each == 0 || rate == 0 {
        return None;
    }
    let table = info + u32_at(b, info + 20)? as usize;
    let mut sum = vec![0i32; count];
    for channel in 0..channels {
        let at = table + u32_at(b, table + 8 + 8 * channel)? as usize;
        let at = at + u32_at(b, at + 4)? as usize;
        let factors: Vec<i32> = (0..16).map(|i| Some(u16_at(b, at + 2 * i)? as i16 as i32)).collect::<Option<_>>()?;
        let (mut one, mut two) = (u16_at(b, at + 34)? as i16 as i32, u16_at(b, at + 36)? as i16 as i32);
        for (block, out) in sum.chunks_mut(each).enumerate() {
            let own = if block + 1 == blocks { last } else { size };
            let mut from = first + block * size * channels + own * channel;
            for chunk in out.chunks_mut(14) {
                let head = *b.get(from)?;
                let (scale, pair) = (1 << (head & 15), (head >> 4 & 7) as usize * 2);
                for (k, to) in chunk.iter_mut().enumerate() {
                    let byte = *b.get(from + 1 + k / 2)?;
                    let bits = if k % 2 == 0 { byte >> 4 } else { byte & 15 } as i32;
                    let bits = if bits > 7 { bits - 16 } else { bits };
                    let new = (((bits * scale) << 11) + 1024 + factors[pair] * one + factors[pair + 1] * two >> 11).clamp(-32768, 32767);
                    (two, one) = (one, new);
                    *to += new;
                }
                from += 8;
            }
        }
    }
    Some(Arc::new(Wave { rate: rate as f32, data: sum.into_iter().map(|v| (v / channels as i32) as i16).collect(), again: (looped && again < count).then_some(again) }))
}

/// what's played when a moon is his
pub const TUNE: &str = "WsdRsBgmJgSubMoon";
/// and a Life-Up Heart's
pub const HEART: &str = "WsdLifeMaxUp";

impl Book {
    pub fn is_empty(&self) -> bool {
        self.plays.is_empty()
    }

    /// `objects` is the folder w/ the player's model files
    pub fn open(objects: &Path) -> Result<Book, String> {
        let folder = folder(objects).ok_or("there is no SoundData folder next to Odyssey's ObjectData")?;
        let all = std::fs::read(folder.join("SeDataBase.szs")).map_err(|error| format!("SeDataBase.szs: {error}"))?;
        let all = unpack(&all).ok_or("SeDataBase.szs can't be unpacked")?;
        let mut sounds = Sounds::open(&folder, "SeData.bfsar", &["SeResourceStd2nd.aras", "SeResourceStdSystem.aras"]).ok_or("SeData.bfsar can't be read")?;
        let mut own: Vec<_> = ["BossKnuckle.aras", "BossBreeda.aras", "EnemyPackun.aras", "NpcVoiceCap.aras"].iter().filter_map(|name| Sounds::own(&folder.join(name))).collect();
        let mut book = Book::default();
        let mut lists = Vec::new();
        for name in LISTS {
            let list_name = name;
            let list = file(&all, &format!("{name}.byml")).and_then(|bytes| values(&bytes)).ok_or(format!("SeDataBase.szs has no {name}"))?;
            for action in list.get("ActionInfoList").list() {
                let name = action.get("Name").text();
                if LISTS[ALIVE].contains(&list_name) {
                    let cues = action.get("PlayInfoInActionList").list().iter().map(|one| (format!("{list_name}:{}", one.get("Name").text()), one.get("StartFrame").number(0.0).max(0.0))).collect();
                    book.alive.insert(format!("{list_name}:{name}"), cues);
                    continue;
                }
                if !LISTS[DOTS..].contains(&list_name) && MOVES.iter().any(|begin| name.starts_with(begin)) {
                    let cues: Vec<(String, f32)> = action.get("PlayInfoInActionList").list().iter().map(|one| (one.get("Name").text().to_owned(), one.get("StartFrame").number(0.0).max(0.0))).collect();
                    // Cappy has sounds of his own for some of Mario's
                    book.moves.entry(name.to_owned()).or_default().extend(cues);
                }
            }
            lists.push((name, list));
        }
        let mut wanted: Vec<String> = book.moves.values().flatten().map(|(name, _)| name.clone()).collect();
        wanted.extend(EVENTS.iter().map(|&name| name.to_owned()));
        for (from, list) in &lists {
            for play in list.get("PlayInfoList").list() {
                let mut name = play.get("Name").text().to_owned();
                // the pipes' own have no name of theirs in common w/ the moves
                if from.starts_with("Dokan") && *from != "Dokan2D" {
                    let first = play.get("ResourceInfoList").list().first().map_or("", |one| one.get("Name").text());
                    name = match (*from, first) {
                        ("Dokan", "WsMoDokanDirectIn") => "DokanDirectIn".into(),
                        ("DokanCommon", "WsMoDokanIn") => "DokanIn".into(),
                        _ => continue,
                    };
                }
                if LISTS[DOTS..].contains(from) {
                    name = format!("Dot:{from}:{name}");
                }
                if *from == "Zipper" {
                    name = format!("Zip:{name}");
                }
                if *from == "ElectricWireMover" {
                    name = format!("Spark:{name}");
                }
                if from.starts_with("Breeda") || LISTS[ALIVE].contains(from) {
                    name = format!("{from}:{name}");
                }
                if !wanted.contains(&name) && !LISTS[ALIVE].contains(from) || book.plays.contains_key(&name) {
                    continue;
                }
                let parts: Vec<Part> = play.get("ResourceInfoList").list().iter().filter_map(|one| {
                    let name_of = one.get("Name").text();
                    let takes = sounds.takes(name_of).filter(|takes| !takes.is_empty()).or_else(|| own.iter_mut().find_map(|own| own.takes(name_of).filter(|takes| !takes.is_empty())));
                    if takes.is_none() {
                        log::debug!("sounds: {} of {name} can't be read", one.get("Name").text());
                    }
                    let volume = one.get("Volume");
                    Some(Part {
                        takes: takes?,
                        delay: one.get("DelayFrame").number(0.0),
                        delay_random: one.get("DelayRandom").number(0.0),
                        semitones: one.get("DirectPitch").number(0.0),
                        semitones_random: one.get("RandPitch").number(0.0),
                        // on a wire the camera is far from him: as loud as it was measured there
                        loud: one.get("DirectVolume").number(1.0) * if ["Spark:Move", "Spark:PointThrough", "Spark:MoveStart"].contains(&name.as_str()) { 0.33 } else if name.starts_with("Dot:") { 0.73 } else { 1.0 },
                        loud_random: one.get("RandVolume").number(0.0),
                        fade: one.get("FadeInFrame").number(0.0),
                        fade_random: one.get("FadeInRandom").number(0.0),
                        dull: matches!(one.get("DirectLpfFreq"), Value::Number(_)).then(|| one.get("DirectLpfFreq").number(1.0)),
                        longest: matches!(one.get("PlayMaxFrame"), Value::Number(_)).then(|| one.get("PlayMaxFrame").number(0.0)),
                        speed: matches!(volume, Value::Map(_)).then(|| ["InMin", "InMax", "OutMin", "OutMax"].map(|key| volume.get(key).number(1.0))),
                        far: (*from == "PossessCap").then(|| one.get("DistanceFactorVol").number(1.0)),
                    })
                }).collect();
                if !parts.is_empty() {
                    let voice = *from == "MarioVoice";
                    book.plays.insert(name, Play { parts, one: play.get("IsModeRandom").flag(), level: play.get("IsLevel").flag(), ends: play.get("IsStopAtActionEnd").flag(), voice });
                }
            }
        }
        // the tune for a moon is with the music
        let mut tune = Sounds::open(&folder, "BgmData.bfsar", &["BgmResourceStdPrefetch.aras", "BgmResourceStd1st.aras", "BgmResourceStd2nd.aras", "BgmData.aras"]);
        for (name, delay) in [(TUNE, 14.0), (HEART, 0.0)] {
            let Some(takes) = tune.as_mut().and_then(|music| music.takes(name)).filter(|takes| !takes.is_empty()) else {
                log::warn!("sounds: no {name} in BgmData.bfsar");
                continue;
            };
            // the moon's 14 frames in, says Odyssey's list
            let part = Part { takes, delay, delay_random: 0.0, semitones: 0.0, semitones_random: 0.0, loud: 1.0, loud_random: 0.0, fade: 0.0, fade_random: 0.0, dull: None, longest: None, speed: None, far: None };
            book.plays.insert(name.to_owned(), Play { parts: vec![part], one: false, level: false, ends: false, voice: false });
        }
        log::info!("sounds: {} of Odyssey's sounds for {} moves", book.plays.len(), book.moves.len());
        Ok(book)
    }
}

/// something being played
#[derive(Debug)]
struct Voice {
    wave: Arc<Wave>,
    at: f64,
    step: f64,
    loud: f32,
    wait: usize,
    left: Option<usize>,
    /// how loud it is so far when it fades in, and how much louder every sample. Fading out it's less than nothing
    fade: f32,
    fading: f32,
    dull: Option<f32>,
    before: f32,
    /// ends w/ the animation or w/ Cappy's flight, and voices end each other
    group: Group,
    speaks: bool,
    /// Cappy's are quieter the farther he is: how strongly, and how loud that leaves it now
    far: Option<f32>,
    near: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    Move,
    Cap,
    /// a boss's, until he does something else
    Boss,
    Free,
}

/// plays them over the game's own sound
#[derive(Debug, Default)]
pub struct Mixer {
    voices: Vec<Voice>,
    /// what the way from the camera to Cappy leaves of his sounds
    cappy: f32,
    chance: u32,
    last: HashMap<String, usize>,
    /// a tune instead of all the game has: where it is, and how far it has taken over
    tune: Option<(Arc<Wave>, f64)>,
    over: f32,
    ending: bool,
    /// how loud, if it only comes on top and the game's own sounds stay
    beside: Option<f32>,
}

const RATE: f64 = crate::AUDIO_SAMPLE_RATE;

impl Mixer {
    fn random(&mut self) -> f32 {
        // xorshift
        let mut x = self.chance.max(0x9E37);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.chance = x;
        (x >> 8) as f32 / (1 << 24) as f32
    }

    fn play(&mut self, book: &Book, name: &str, group: Group, speed: f32, voices: bool) {
        let Some(play) = book.plays.get(name) else { return };
        if play.voice && !voices {
            return;
        }
        log::debug!("sounds: {name}");
        let mut which: Vec<usize> = (0..play.parts.len()).collect();
        if play.one {
            let mut one = (self.random() * play.parts.len() as f32) as usize % play.parts.len();
            // not the same twice
            if self.last.get(name) == Some(&one) && play.parts.len() > 1 {
                one = (one + 1) % play.parts.len();
            }
            self.last.insert(name.to_owned(), one);
            which = vec![one];
        }
        if play.voice {
            // he has one mouth
            for voice in self.voices.iter_mut().filter(|voice| voice.speaks) {
                voice.fading = -1.0 / 400.0;
            }
        }
        let group = match group {
            Group::Move if !play.level && !play.ends => Group::Free,
            group => group,
        };
        for one in which {
            let part = &play.parts[one];
            let take = &part.takes[(self.random() * part.takes.len() as f32) as usize % part.takes.len()];
            let mut between = |low: f32, high: f32| low + (high - low) * self.random();
            let semitones = part.semitones + between(-part.semitones_random, part.semitones_random) + between(take.semitones.0, take.semitones.1);
            let mut loud = take.loud * part.loud * (1.0 - between(0.0, part.loud_random)) * between(take.volume.0, take.volume.1) * NEXT_TO;
            if let Some([slow, fast, low, high]) = part.speed {
                loud *= low + (high - low) * ((speed - slow) / (fast - slow).max(0.01)).clamp(0.0, 1.0);
            }
            if group == Group::Boss {
                let data = &take.wave.data;
                let power = (data.iter().map(|&v| v as f64 * v as f64).sum::<f64>() / data.len().max(1) as f64).sqrt() * loud as f64;
                log::debug!("sounds: {name} is {power:.0} loud, {:.1} s, {loud:.2} times", data.len() as f32 / take.wave.rate);
            }
            let frames = |frames: f32| (frames.max(0.0) as f64 / 60.0 * RATE) as usize;
            let fade = frames(part.fade + between(0.0, part.fade_random));
            let wait = frames(part.delay + between(0.0, part.delay_random));
            self.voices.push(Voice {
                wave: take.wave.clone(),
                at: 0.0,
                step: take.wave.rate as f64 / RATE * (take.fast * (semitones / 12.0).exp2()) as f64,
                loud,
                wait,
                left: part.longest.map(frames),
                fade: if fade > 0 { 0.0 } else { 1.0 },
                fading: if fade > 0 { 1.0 / fade as f32 } else { 0.0 },
                // how much of what's high is let through
                dull: part.dull.map(|open| 1.0 - (-std::f32::consts::TAU * 16_000.0 * 100f32.powf(open - 1.0) / RATE as f32).exp()),
                before: 0.0,
                group,
                speaks: play.voice,
                far: part.far,
                near: part.far.map_or(1.0, |far| self.cappy.powf(far)),
            });
        }
        if self.voices.len() > 24 {
            self.voices.remove(0);
        }
    }

    fn end(&mut self, group: Group) {
        // a boss's own that end by themselves may
        for voice in self.voices.iter_mut().filter(|voice| voice.group == group && (group != Group::Boss || voice.wave.again.is_some())) {
            voice.fading = -1.0 / 1200.0;
            voice.group = Group::Free;
        }
    }

    /// Cappy is that far from the camera. His sounds are as loud as they get up to 220 and gone at 3000, in a straight line,
    /// says Odyssey's list; most of them fall twice as steeply, which is what's left squared: measured 0.37 at some 1300
    pub fn cappy_at(&mut self, far: f32) {
        self.cappy = 1.0 - ((far - 220.0) / 2780.0).clamp(0.0, 1.0);
    }

    pub fn silence(&mut self) {
        self.voices.clear();
    }

    /// the game's own sound makes room for it in a second, as Odyssey's tracks do, and comes back after it
    pub(crate) fn tune(&mut self, wave: Option<Arc<Wave>>) {
        self.ending = wave.is_none();
        if let Some(wave) = wave {
            self.beside = None;
            self.tune = Some((wave, 0.0));
        }
    }

    /// one that leaves the game's own sounds alone
    pub(crate) fn tune_beside(&mut self, wave: Arc<Wave>, loud: f32) {
        (self.tune, self.ending, self.beside) = (Some((wave, 0.0)), false, Some(loud));
    }

    pub fn mix(&mut self, out: &mut [[i16; 2]]) {
        if let Some((wave, at)) = &mut self.tune {
            let (step, every) = (wave.rate as f64 / RATE, if self.ending { -1.0 } else { 1.0 } / RATE as f32);
            for to in out.iter_mut() {
                self.over = (self.over + every).clamp(0.0, 1.0);
                if *at as usize >= wave.data.len() {
                    *at -= (wave.data.len() - wave.again.unwrap_or(0)) as f64;
                }
                let i = *at as usize;
                let (one, two) = (wave.data[i] as f32, wave.data.get(i + 1).copied().unwrap_or(0) as f32);
                let value = (one + (two - one) * at.fract() as f32) * self.beside.unwrap_or(TUNES) * self.over;
                *at += step;
                let stays = if self.beside.is_some() { 1.0 } else { 1.0 - self.over };
                *to = to.map(|own| (own as f32 * stays + value).clamp(-32768.0, 32767.0) as i16);
            }
            if self.ending && self.over == 0.0 {
                self.tune = None;
            }
        }
        for voice in &mut self.voices {
            let near = voice.far.map_or(1.0, |far| self.cappy.powf(far));
            let data = &voice.wave.data;
            for to in out.iter_mut() {
                if voice.wait > 0 {
                    voice.wait -= 1;
                    continue;
                }
                let mut at = voice.at as usize;
                if at >= data.len() {
                    let Some(again) = voice.wave.again else {
                        voice.left = Some(0);
                        break;
                    };
                    voice.at = again as f64 + (voice.at - again as f64) % (data.len() - again) as f64;
                    at = voice.at as usize;
                }
                if voice.left == Some(0) {
                    break;
                }
                voice.left = voice.left.map(|left| left - 1);
                let one = data[at] as f32;
                let two = data.get(at + 1).copied().unwrap_or(0) as f32;
                let mut value = one + (two - one) * voice.at.fract() as f32;
                voice.at += voice.step;
                if let Some(open) = voice.dull {
                    voice.before += (value - voice.before) * open;
                    value = voice.before;
                }
                if voice.fading != 0.0 {
                    voice.fade += voice.fading;
                    if voice.fade >= 1.0 {
                        (voice.fade, voice.fading) = (1.0, 0.0);
                    } else if voice.fade <= 0.0 && voice.fading < 0.0 {
                        voice.left = Some(0);
                        break;
                    }
                }
                voice.near += (near - voice.near) * 0.002;
                let value = (value * voice.loud * voice.fade * voice.near) as i32;
                *to = to.map(|own| (own as i32 + value).clamp(-32768, 32767) as i16);
            }
        }
        self.voices.retain(|voice| voice.left != Some(0));
    }
}

/// Mario w/ one health left: the animation, the frames of a round of it, and what is only heard in the first one
const TIRED: (&str, f32, &str) = ("DamageWait", 120.0, "LifeAlert");

/// what Mario and Cappy are doing, for their sounds
#[derive(Debug, Clone, Default)]
pub struct Moves {
    /// the animation going on, how many frames it has run, and which of its sounds are out
    action: String,
    frame: f32,
    next: Vec<(String, f32)>,
    cap: &'static str,
}

impl Moves {
    /// once a step (two of Odyssey's frames): the animation he's in by Odyssey's name, `again` when the same begins anew
    pub fn step(&mut self, mixer: &mut Mixer, book: &Book, action: &str, again: bool, speed: f32, voices: bool) {
        if again || !action.is_empty() && action != self.action {
            mixer.end(Group::Move);
            self.action = action.to_owned();
            self.frame = 0.0;
            self.next = book.moves.get(action).cloned().unwrap_or_default();
            log::trace!("sounds: move {action}, {} sounds", self.next.len());
        } else {
            self.frame += 2.0;
        }
        // out of breath he goes on breathing; the alarm in it comes once
        if self.action == TIRED.0 && self.frame >= TIRED.1 {
            self.frame -= TIRED.1;
            self.next = book.moves.get(TIRED.0).into_iter().flatten().filter(|(name, _)| name != TIRED.2).cloned().collect();
        }
        let frame = self.frame;
        self.next.retain(|(name, from)| {
            let due = *from <= frame + 1.0;
            if due {
                mixer.play(book, name, Group::Move, speed, voices);
            }
            !due
        });
    }

    /// nothing goes on any more: what repeats ends, what's played once may finish
    pub fn rest(&mut self, mixer: &mut Mixer) {
        // whatever this remembers: a death or a new level starts it over while the mixer still plays
        mixer.end(Group::Cap);
        mixer.end(Group::Move);
        *self = Moves::default();
    }

    /// Cappy's own animation, "" when he's on Mario's head
    pub fn cap(&mut self, mixer: &mut Mixer, book: &Book, action: &'static str) {
        if action == self.cap {
            return;
        }
        mixer.end(Group::Cap);
        self.cap = action;
        for (name, _) in book.moves.get(action).into_iter().flatten() {
            mixer.play(book, name, Group::Cap, 0.0, false);
        }
    }
}

/// something that makes a sound once
pub fn event(mixer: &mut Mixer, book: &Book, name: &str, speed: f32) {
    mixer.play(book, name, Group::Free, speed, true);
}

/// one of a boss's; what goes on and on ends w/ `boss_stops`
pub fn boss(mixer: &mut Mixer, book: &Book, name: &str) {
    boss_at(mixer, book, name, 1.0);
}

/// w/ how fast it goes, a frame of Odyssey's: some are louder then
pub fn boss_at(mixer: &mut Mixer, book: &Book, name: &str, speed: f32) {
    mixer.play(book, name, Group::Boss, speed, true);
}

/// what's heard of one of the kingdoms' at those frames of what it does
pub(crate) fn alive(system: &mut crate::System, whose: &str, does: &str, now: impl Fn(f32) -> bool) {
    let Some(book) = system.odyssey.heard() else { return };
    for (name, _) in book.alive.get(&format!("{whose}:{does}")).into_iter().flatten().filter(|(_, frame)| now(*frame)) {
        boss(&mut system.mixer, &book, name);
    }
}

pub fn boss_stops(mixer: &mut Mixer) {
    mixer.end(Group::Boss);
}

/// 1 while the game is shown in a shop
const SHOP: u32 = 0x003E_2AC0;
/// the game's function from a sound's name to its number, and the start of it
const NUMBER: u32 = 0x0025_2164;
const NUMBER_START: u32 = 0xE1A0_1000;
/// 3D Land's sounds for the moves Odyssey has its own for
const OWN: [&str; 40] = [
    "SePmDiveInWater", "SePmInWater", "SePmOutOfWater",
    "SePmSwimDive", "SePmSwimHipDrop", "SePmSwimHipDropStart", "SePmSwimNormal", "SePmSwimPreHipDrop", "SePmSwimWalk",
    "SePvJumpObj",
    "SePmJumpS", "SePvJumpS", "SePvJumpM", "SePmWallJump", "SePmRollingJumpLong", "SePmJumpTurnAdd", "SePvJumpTurn", "SePmLvWallSlide", "SePmRollingLong", "SePvRollingLong", "SePmRollingShort", "SePvRollingShort", "SePvRollingAir", "SePmRollingJumpShort",
    "SePmPreHipDrop", "SePmPreHipDropMini", "SePvPreHipDrop", "SePmLandHipDrop", "SePmLandHeavy", "SePvLandHeavy", "SePvSquat", "SePmTurnBreakS", "SePmTurnBreak", "SePvTrampleJump", "SePvJumpSquat", "SePvJumpSquatHigh", "SePmJumpSquatHigh", "SePvJumpJoy", "SePvLvSquatCharged", "SePmLvJumpSquatCharge",
];
/// the boomerang's, for as long as it is Cappy
const CAP: [&str; 5] = ["SePvThrowBoomerang", "SePmThrowBoomerang", "SePmBoomerangSwing1", "SePmBoomerangSwing2", "SePmBoomerangCatch"];
const PIPE: [&str; 2] = ["SeSyDokanIn", "SeSyDokanOut"];
/// a lost power-up's, for when Mario only borrowed the boomerang's
const LOST: [&str; 1] = ["SeOjSyPowerDown"];
/// in the page: the info that says so
const QUIET: u32 = 0x200;
/// the mark of a sound that stays silent then
const MARK: u32 = 0x10;

/// keeps some of the game's sounds silent, w/ what it has for that itself: shown in a shop it leaves out sounds w/ a mark.
/// Mario's and the boomerang's own lists of their sounds get the mark, everybody else's stay as they are
#[derive(Debug, Clone, Default)]
pub struct Quiet {
    /// whose level this was made for
    player: u32,
    /// where the infos of the sounds are, and of which group
    marks: Vec<(u32, usize)>,
    /// an info that says silent and nothing else, for the many that have none
    info: u32,
    now: Option<[bool; 6]>,
}

impl Quiet {
    /// silent from now on: the moves' sounds, the boomerang's, the pipe's, the voice for the moves and for the boomerang,
    /// a lost power-up's
    pub fn set(&mut self, system: &mut crate::System, page: u32, player: u32, want: [bool; 6]) {
        if page == 0 {
            if self.now.is_some_and(|now| now != want) {
                self.mark(system, want);
                system.memory.write8(SHOP, 0);
            }
            *self = Quiet::default();
            return;
        }
        if self.player != player {
            for word in 0..16 {
                system.memory.write32(page + QUIET + word * 4, if word == 1 { MARK } else { 0 });
            }
            *self = Quiet { player, marks: find(system, page).unwrap_or_default(), info: page + QUIET, now: None };
            log::debug!("sounds: {} of the game's can be silent", self.marks.len());
        }
        if self.marks.is_empty() {
            return;
        }
        if self.now != Some(want) {
            self.mark(system, want);
        }
        let shop = want.contains(&true) as u8;
        if system.memory.read8(SHOP) != shop {
            system.memory.write8(SHOP, shop);
        }
    }

    /// the game's own marks don't count while nobody plays
    pub fn rest(&self, system: &mut crate::System) {
        if !self.marks.is_empty() && system.memory.read8(SHOP) != 0 {
            system.memory.write8(SHOP, 0);
        }
    }

    /// Mario's gone, and what he leaves behind goes with him: the next one may stand at the same address with lists of his own
    pub fn gone(&mut self, system: &mut crate::System) {
        self.rest(system);
        *self = Quiet::default();
    }

    fn mark(&mut self, system: &mut crate::System, want: [bool; 6]) {
        self.now = Some(want);
        for &(at, group) in &self.marks {
            if system.memory.mapping_at(at).is_none() {
                continue;
            }
            let info = system.memory.read32(at);
            if info == 0 || info == self.info {
                system.memory.write32(at, if want[group] { self.info } else { 0 });
            } else if system.memory.mapping_at(info + 4).is_some() {
                let own = system.memory.read32(info + 4) & !MARK;
                system.memory.write32(info + 4, if want[group] { own | MARK } else { own });
            }
        }
    }
}

/// the marks of the sounds that can be silent: an object has a list of its animations, those have lists of their sounds
fn find(system: &mut crate::System, page: u32) -> Option<Vec<(u32, usize)>> {
    use crate::odyssey::pointer;
    if system.memory.read32(NUMBER) != NUMBER_START {
        return None;
    }
    let mut numbers = HashMap::new();
    for (group, names) in [(0, &OWN[..]), (1, &CAP), (2, &PIPE), (5, &LOST)] {
        for name in names {
            let mut bytes = name.as_bytes().to_vec();
            bytes.push(0);
            system.memory.write_bytes(page + 0x10, &bytes);
            system.memory.write32(page, 0x003D_9C3C);
            system.memory.write32(page + 4, page + 0x10);
            // the voices apart, Luigi keeps his
            let group = if name.starts_with("SePv") { group + 3 } else { group };
            numbers.insert(system.call_guest(NUMBER, &[page], 2_000_000).ok()?, group);
        }
    }
    log::trace!("sounds: numbers {numbers:x?}");
    let (mut marks, mut seen) = (Vec::new(), Vec::new());
    for one in crate::pipes::actors(system) {
        let Some(lists) = pointer(system, one + 0x38).and_then(|keeper| pointer(system, keeper + 4)) else { continue };
        if seen.contains(&lists) || system.memory.mapping_at(lists + 0xC).is_none() {
            continue;
        }
        seen.push(lists);
        let (count, first) = (system.memory.read32(lists + 4).min(0x200), system.memory.read32(lists + 0xC));
        log::trace!("sounds: {one:x} table {:x}, lists {lists:x}: {count}", system.memory.read32(one));
        for i in 0..count {
            let Some(list) = pointer(system, first + 4 * i) else { continue };
            let (count, first) = (system.memory.read32(list + 0xC).min(0x100), system.memory.read32(list + 0x14));
            for k in 0..count {
                let Some(sound) = pointer(system, first + 4 * k) else { continue };
                let Some(&group) = numbers.get(&system.memory.read32(sound + 4)) else { continue };
                marks.push((sound + 0x18, group));
            }
        }
    }
    Some(marks)
}

/// the game's own question whether it's Luigi who plays, and the start of it
const LUIGI: u32 = 0x0027_7CEC;
const LUIGI_START: u32 = 0xE92D_4010;

pub fn luigi(system: &mut crate::System) -> bool {
    system.memory.read32(LUIGI) == LUIGI_START && system.call_guest(LUIGI, &[], 200_000).is_ok_and(|is| is & 0xFF != 0)
}

/// a saved state may have been made w/ some silent
pub fn loaded(system: &mut crate::System) {
    if system.memory.read32(NUMBER) == NUMBER_START {
        system.memory.write8(SHOP, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cappy_is_quieter_far_away() {
        let mut mixer = Mixer::default();
        mixer.cappy_at(100.0);
        assert_eq!(mixer.cappy, 1.0);
        mixer.cappy_at(1300.0);
        assert!((mixer.cappy.powi(2) - 0.37).abs() < 0.02);
        mixer.cappy_at(9000.0);
        assert_eq!(mixer.cappy, 0.0);
    }
}
