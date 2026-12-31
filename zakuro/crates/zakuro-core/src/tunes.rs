//! the Claude world's music: one song of its own for each level, or one of Odyssey's from the player's own files. The game
//! plays them itself, from the file of a song of its own that no level has. What's in that file changes on the way into a level
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use crate::leftovers::{narc, narc_files, read, write, Node, Text};
use crate::sounds::Wave;
use crate::System;

/// a song of the game's that no level plays, and how loud ours are in its place
pub(crate) const SLOT: &str = "STM_BGM_DEMO05";
pub(crate) const LOUD: f32 = 0.3;
/// every song is made this long, a file in the game can't grow while it runs
const SIZE: usize = 9 << 20;

/// the levels: our song's file, and Odyssey's
pub(crate) const SONGS: [(&str, &str, &str); 13] = [
    (crate::newworld::STAGE, "1-sundial-oasis", "StmRsBgmDesertMain"),
    (crate::marsh::STAGE, "2-lantern-marsh", "StmRsBgmDesertNight"),
    (crate::orchard::STAGE, "3-clockwork-orchard", "StmRsBgmForest"),
    (crate::reef::STAGE, "4-upside-reef", "StmRsBgmSea01"),
    (crate::kiln::STAGE, "5-kiln-town", "StmRsBgmLava"),
    (crate::glacier::STAGE, "6-glass-glacier", "RsBgmSnow"),
    (crate::folds::STAGE, "7-origami-heights", "StmRsBgmSky01"),
    (crate::board::STAGE, "8-drawing-board", "RsBgmExAthletic"),
    (crate::canyon::STAGE, "31-button-canyon", "StmRsBgmDesertMain"),
    (crate::library::STAGE, "32-library", "StmRsBgmDesertNight"),
    (crate::marble::STAGE, "33-marble-works", "RsBgmExAthletic"),
    (crate::harbor::STAGE, "34-umbrella-harbor", "StmRsBgmDesertMain"),
    (crate::train::STAGE, "35-night-train", "RsBgmExAthletic"),
];

/// where ours are: beside the program, or with the settings
pub(crate) fn ours(data_dir: &Path) -> Option<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join("claude-music")));
    [Some(data_dir.join("claude-music")), beside].into_iter().flatten().find(|dir| dir.is_dir())
}

fn slot(world: &Path) -> PathBuf {
    world.join("romfs/SoundData/stream").join(format!("{SLOT}.bcstm"))
}

/// an empty song, till there's one
pub(crate) fn lay(world: &Path) -> Result<(), String> {
    let to = slot(world);
    std::fs::create_dir_all(to.parent().ok_or("no folder")?).and_then(|()| std::fs::write(&to, vec![0; SIZE])).map_err(|error| error.to_string())?;
    // for tests: a level's song, and "+" behind it for Odyssey's
    if let (Ok(song), Some(files)) = (std::env::var("ZAKURO_SONG"), std::env::var_os("ZAKURO_SMO")) {
        let data = world.ancestors().find(|dir| dir.join("user").is_dir()).unwrap_or(world);
        choose(world, data, crate::smo::objects(Path::new(&files)).as_deref(), song.trim_end_matches('+'), song.ends_with('+'));
    }
    Ok(())
}

/// the game's lists of which level has which music, w/ those of our levels and the kingdom's in them: whoever writes them, both are in
pub(crate) fn table(packed: &[u8], levels: &[&str], kingdom: &str) -> Option<Vec<u8>> {
    let mut files = narc_files(packed)?;
    let key = |name: &str| -> Text { name.as_bytes().into() };
    let text = |name: &str| Rc::new(Node::Text(key(name)));
    let mut did = 0;
    for (_, bytes) in &mut files {
        let Some(Node::Parts(mut root)) = read(bytes) else { continue };
        if let Some(Node::List(all)) = root.get_mut(b"StageDefaultBgmList".as_slice()).map(Rc::make_mut) {
            for (stage, song) in levels.iter().map(|level| (*level, SLOT)).chain([(kingdom, crate::kingdom::TRACK)]) {
                all.insert(0, Rc::new(Node::Parts(BTreeMap::from([(key("BgmLabel"), text(song)), (key("Scenario"), Rc::new(Node::Plain(0xD1, 1))), (key("StageName"), text(stage))]))));
            }
            did += 1;
        } else if let Some(Node::List(all)) = root.get_mut(b"AllBgmList".as_slice()).map(Rc::make_mut) {
            for one in all.iter_mut() {
                if let Node::Parts(parts) = Rc::make_mut(one) {
                    let Some(Node::Text(name)) = parts.get(b"Label".as_slice()).map(|name| &**name) else { continue };
                    let Some((_, loud)) = [(SLOT, LOUD), (crate::kingdom::TRACK, crate::kingdom::LOUD)].into_iter().find(|(song, _)| **name == *song.as_bytes()) else { continue };
                    parts.insert(key("Volume"), Rc::new(Node::Plain(0xD2, loud.to_bits())));
                    did += 1;
                }
            }
        } else {
            continue;
        }
        *bytes = write(Node::Parts(root));
    }
    (did == 3).then(|| narc(&files))
}

/// one of Odyssey's by the start of its name
fn theirs(objects: &Path, name: &str) -> Option<Vec<u8>> {
    let all = std::fs::read_dir(crate::sounds::folder(objects)?.join("stream")).ok()?;
    let path = all.flatten().map(|one| one.path()).find(|path| path.file_name().is_some_and(|file| file.to_string_lossy().starts_with(&format!("{name}."))))?;
    track(&std::fs::read(path).ok()?)
}

/// the song for that level goes where the game looks for it
pub(crate) fn choose(world: &Path, data_dir: &Path, objects: Option<&Path>, stage: &str, odyssey: bool) {
    let Some((_, own, other)) = SONGS.iter().find(|(level, ..)| *level == stage) else { return };
    let own = || ours(data_dir).and_then(|dir| std::fs::read(dir.join(format!("{own}.bcstm"))).ok()).map(|song| (song, "our own"));
    let other = || objects.and_then(|objects| theirs(objects, other)).map(|song| (song, "Odyssey's"));
    let song = if odyssey { other().or_else(own) } else { own().or_else(other) };
    let Some((mut song, whose)) = song.filter(|(song, _)| song.len() <= SIZE) else {
        log::warn!("music: none for {stage}");
        return;
    };
    let long = song.len();
    song.resize(SIZE, 0);
    match std::fs::write(slot(world), song) {
        Ok(()) => log::info!("music: {whose} for {stage}, {} KB", long >> 10),
        Err(error) => log::warn!("music: {error}"),
    }
}

/// a level begins
pub(crate) fn enter(system: &System, stage: &str, odyssey: bool) {
    let Some(data_dir) = system.config.data_dir.as_deref() else { return };
    choose(&data_dir.join("claude-world"), data_dir, system.odyssey.folder().as_deref(), stage, odyssey);
}

/// what plays where the game has no song for it, over its own: our song's file, and Odyssey's
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum More {
    Boss,
    Map,
}

const MORE: [(&str, &str); 2] = [("9-eraser-boss", "RsBgmBossMofumofu"), ("10-claude-world-map", "RsBgmShop01")];
/// as loud as the levels' songs are
const BESIDE: f32 = 0.6;

/// which of them plays, and those read before
#[derive(Debug, Default)]
pub(crate) struct Playing {
    now: Option<More>,
    /// frames since the boss lost sight of Mario
    lost: u32,
    /// read already, w/ which was wanted: nothing if there's no file
    read: [Option<(bool, Option<Arc<Wave>>)>; 2],
    /// the level's song, silent while the boss's plays
    hushed: Option<(PathBuf, Vec<u8>)>,
}

impl Playing {
    fn wave(&mut self, system: &System, what: More, odyssey: bool) -> Option<Arc<Wave>> {
        if let Some((_, wave)) = self.read[what as usize].as_ref().filter(|(was, _)| *was == odyssey) {
            return wave.clone();
        }
        let (own, other) = MORE[what as usize];
        let own = || ours(system.config.data_dir.as_deref()?).and_then(|dir| crate::sounds::recording(&std::fs::read(dir.join(format!("{own}.bcstm"))).ok()?));
        let other = || system.odyssey.folder().and_then(|folder| crate::sounds::stream(&folder, other));
        let wave = if odyssey { other().or_else(own) } else { own().or_else(other) };
        self.read[what as usize] = Some((odyssey, wave.clone()));
        wave
    }

    /// the level's own song goes silent in its file, which the game reads bit by bit, and comes back
    fn hush(&mut self, system: &System, silent: bool) {
        if silent == self.hushed.is_some() {
            return;
        }
        if let Some((path, song)) = self.hushed.take() {
            put(path, song);
        } else if let Some(path) = system.config.data_dir.as_ref().and_then(|dir| ["mods/0004000000053F00", "claude-world"].map(|world| slot(&dir.join(world))).into_iter().find(|path| path.is_file())) {
            let Ok(mut song) = std::fs::read(&path) else { return };
            // the rest of the file is empty anyway
            let long = song.get(12..16).map_or(0, |long| u32::from_le_bytes([long[0], long[1], long[2], long[3]]) as usize);
            song.truncate(long);
            let Some(from) = sound(&song) else { return };
            let mut none = song.clone();
            none[from..].fill(0);
            self.hushed = Some((path.clone(), song));
            put(path, none);
        }
    }

    /// once a frame
    pub(crate) fn frame(&mut self, system: &mut System, want: Option<More>, odyssey: bool) {
        if want == self.now {
            self.lost = 0;
            return;
        }
        // Mario fell and comes back: the song doesn't start over for that
        self.lost += 1;
        if self.now == Some(More::Boss) && want.is_none() && self.lost < 420 && system.board.waits() {
            return;
        }
        self.lost = 0;
        let wave = want.and_then(|want| self.wave(system, want, odyssey));
        self.hush(system, want == Some(More::Boss) && wave.is_some());
        self.now = want;
        log::info!("music: {want:?}{}", if want.is_some() && wave.is_none() { " has no song" } else { "" });
        match wave {
            Some(wave) if want == Some(More::Boss) => system.mixer.tune_beside(wave, BESIDE),
            wave => system.mixer.tune(wave),
        }
    }

    /// another level: its song has been laid there
    pub(crate) fn enter(&mut self, system: &System, stage: &str, odyssey: bool) {
        self.hushed = None;
        enter(system, stage, odyssey);
        if stage == crate::board::STAGE {
            self.wave(system, More::Boss, odyssey);
        }
    }
}

/// where the sound itself starts in one of the 3D game's songs. Nothing if it couldn't be made silent while it plays: what was
/// heard last goes on in what comes next, and has to die away with the first of its eight ways to do so
fn sound(song: &[u8]) -> Option<usize> {
    let word = |at: usize| Some(u32::from_le_bytes(song.get(at..at + 4)?.try_into().ok()?));
    (song.get(..4)? == b"CSTM" && word(0x2C)? == 0x4002).then_some(())?;
    let info = word(0x18)? as usize + 8;
    let sides = info + word(info + 20)? as usize;
    for side in 0..word(sides)? as usize {
        let own = sides + word(sides + 8 + 8 * side)? as usize;
        let own = own + word(own + 4)? as usize;
        let way = |at: usize| Some(i16::from_le_bytes(song.get(at..at + 2)?.try_into().ok()?) as f32 / 2048.0);
        let (one, two) = (way(own)?, way(own + 2)?);
        if two.abs() > 0.98 || one.abs() + two > 0.99 {
            return None;
        }
    }
    Some(word(0x30)? as usize + 0x20).filter(|&from| from < song.len())
}

/// not in the game's way: it's some megabytes. The file stays as it is but for what's in it, the game has it open
fn put(path: PathBuf, song: Vec<u8>) {
    std::thread::spawn(move || {
        use std::io::Write;
        if let Err(error) = std::fs::OpenOptions::new().write(true).open(path).and_then(|mut file| file.write_all(&song)) {
            log::warn!("music: {error}");
        }
    });
}

/// a track of Odyssey's as one of the 3D game's: both have the same sound in them, only what's written before it is laid out in
/// another way. Some have more than two sides (the song as an old console plays it lies beside it), of those the first two are taken
pub(crate) fn track(b: &[u8]) -> Option<Vec<u8>> {
    let word = |at: usize| Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?));
    let half = |at: usize| Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?));
    if b.get(..4)? != b"FSTM" {
        return None;
    }
    let blocks: Vec<(u16, usize, usize)> = (0..half(0x10)? as usize).map(|i| Some((half(0x14 + 12 * i)?, word(0x18 + 12 * i)? as usize, word(0x1C + 12 * i)? as usize))).collect::<Option<_>>()?;
    let part = |kind: u16| blocks.iter().find(|one| one.0 == kind).and_then(|&(_, at, long)| b.get(at..at + long));
    let (info, seek, data) = (part(0x4000)?, part(0x4001)?, part(0x4002)?);
    let at = |from: usize| Some(u32::from_le_bytes(info.get(from..from + 4)?.try_into().ok()?) as usize);
    let about = 8 + at(12)?;
    let have = *info.get(about + 2)? as usize;
    if info.get(about)? != &2 || have < 2 {
        return None;
    }
    let mut head = info.get(about..about + 0x38)?.to_vec();
    head[2] = 2;
    // the sides lie in turns, a block each; the last blocks are shorter
    let (many, long, last) = (at(about + 0x10)?, at(about + 0x14)?, at(about + 0x24)?);
    let sound = data.get(0x20..)?;
    let mut two = data.get(..0x20)?.to_vec();
    for block in 0..many {
        let size = if block + 1 == many { last } else { long };
        let from = block * long * have;
        two.extend(sound.get(from..from + 2 * size)?);
    }
    two.resize(two.len().next_multiple_of(0x20), 0);
    let size = two.len() as u32;
    two[4..8].copy_from_slice(&size.to_le_bytes());
    let mut finds = seek.get(..8)?.to_vec();
    for all in seek.get(8..)?.chunks_exact(4 * have) {
        finds.extend(&all[..8]);
    }
    finds.resize(finds.len().next_multiple_of(0x20), 0);
    let size = finds.len() as u32;
    finds[4..8].copy_from_slice(&size.to_le_bytes());

    let mut out = Vec::new();
    let put = |out: &mut Vec<u8>, words: &[u32]| out.extend(words.iter().flat_map(|word| word.to_le_bytes()));
    // what it is, both sides as one track, and how each side is packed
    put(&mut out, &[u32::from_le_bytes(*b"INFO"), 0x100, 0x4100, 0x18, 0x0101, 0x50, 0x0101, 0x5C]);
    out.extend(head);
    put(&mut out, &[1, 0x4101, 0x20, 2, 0x4102, 0x28, 0x4102, 0x30, 0x407F, 0x100, 0xC, 2, 0x100, 0x300, 0x10, 0x300, 0x36]);
    let sides = 8 + at(28)?;
    for side in 0..2 {
        let own = sides + at(sides + 8 + 8 * side)?;
        let own = own + at(own + 4)?;
        out.extend(info.get(own..own + 0x2E)?);
    }
    out.resize(0x100, 0);
    let all = 0x40 + out.len() + finds.len() + two.len();
    let mut file = Vec::with_capacity(all);
    put(&mut file, &[u32::from_le_bytes(*b"CSTM"), 0x0040_FEFF, 0x0200_0000, all as u32, 3, 0x4000, 0x40, 0x100, 0x4001, 0x140, finds.len() as u32, 0x4002, 0x140 + finds.len() as u32, two.len() as u32, 0, 0]);
    file.extend(out);
    file.extend(finds);
    file.extend(two);
    Some(file)
}
