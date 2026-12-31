//! Super Mario 3D Land (European build): a room with things Nintendo registered in the game and never put into a level.
//! It's a stage of its own, a copy of World 1-1 made from the player's own game with those things added, and it goes by the
//! name of a test stage the code still knows but the game came without. Nothing of the game's own files changes.
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::rc::Rc;

use zakuro_fs::Title;

pub const ROOM: &str = "TestGoharaBeat03Stage";
const BASE: &str = "FirstStage";
/// another number makes the room anew
const VERSION: &str = "2";

/// what's in it: the game's name for it, where it stands, and what it is
pub struct Leftover {
    pub name: &'static str,
    pub at: [f32; 3],
    pub label: &'static str,
    pub about: &'static str,
}

const fn put(name: &'static str, at: [f32; 3], label: &'static str, about: &'static str) -> Leftover {
    Leftover { name, at, label, about }
}

pub const LEFTOVERS: [Leftover; 18] = [
    put("KinokoPoisonFast", [-1500.0, -1000.0, -6350.0], "Fast Poison Mushroom", "Its name says fast, yet it stands still. No level has it."),
    put("KinokoOneUpFast", [-1300.0, -1000.0, -6350.0], "Fast 1-Up Mushroom", "Stands still as well."),
    put("KinokoSuperFast", [-1100.0, -1000.0, -6350.0], "Fast Super Mushroom", "The game does have this one, inside a single crate on the airship of World 3. It never stands about by itself."),
    put("PresentBoxOneUp", [-1600.0, -1000.0, -6000.0], "Gift with a 1-Up", "The gift boxes in the levels hold a Fire Flower, a leaf or a Boomerang Flower. This one was registered too."),
    put("PresentBoxKinokoSuper", [-1300.0, -1000.0, -6000.0], "Gift with a Super Mushroom", "Another gift no level has."),
    put("BlockBrickPopCoin5High", [-1000.0, -700.0, -6000.0], "Brick with 5 high coins", "Levels have a brick with five coins. This one's name says it throws them high."),
    put("GrassCoinx3", [-2600.0, -1000.0, -6000.0], "Grass with 3 coins", "A flower with three is in the game, grass with three isn't."),
    put("SnowCoveredGrassKinokoOneUp", [-2600.0, -1000.0, -6350.0], "Snowy plant with a 1-Up", "The snowy plants in the levels hide a coin at most."),
    put("EffectObjGhostPlayerEffect", [-2300.0, -1000.0, -5850.0], "Ghost sparkles", "The purple sparkle of the ghost runner, as a thing to place in a level."),
    put("WoodBoxKickKoura", [-1500.0, -1080.0, -7000.0], "Crate with a Koopa shell", "Crates in the levels hold coins, a 1-Up, a mushroom, a Fire Flower or a leaf. Never a shell."),
    put("WoodBoxBoomerangFlower", [-1250.0, -1080.0, -7000.0], "Crate with a Boomerang Flower", ""),
    put("WoodBoxOneUpFast", [-1000.0, -1080.0, -7000.0], "Crate with a fast 1-Up", "The only thing made to hold the fast 1-Up, and no level has it either."),
    put("WoodBoxSuperStar", [-750.0, -1080.0, -7000.0], "Crate with a Super Star", ""),
    put("BlockQuestionLongSuperStar", [-2300.0, -730.0, -6950.0], "Long ? Block with a Super Star", ""),
    put("BlockQuestionLongBoomerangFlower", [-1850.0, -730.0, -7300.0], "Long ? Block with a Boomerang Flower", ""),
    put("GessoAir", [-1200.0, -1080.0, -5350.0], "Blooper on land", "A Blooper that floats through the air. In the game they stay in the water."),
    put("NeedleRoller8M", [-600.0, -1080.0, -5350.0], "8 m spike roller", "Levels only have this length swinging, never rolling."),
    put("Gorori", [-3100.0, -1080.0, -6200.0], "Plain Gorori", "Levels only make these with a spawner. Placed by hand it just sleeps there."),
];

pub(crate) type Text = Rc<[u8]>;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Node {
    Text(Text),
    List(Vec<Rc<Node>>),
    Parts(BTreeMap<Text, Rc<Node>>),
    /// anything else, its kind and what it holds
    Plain(u8, u32),
}

fn word(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

/// Nintendo's BYML, the small-endian first version
pub(crate) fn read(d: &[u8]) -> Option<Node> {
    if d.get(..4)? != b"YB\x01\x00" {
        return None;
    }
    let texts = |at: usize| -> Option<Vec<Text>> {
        (0..word(d, at)? as usize >> 8)
            .map(|i| {
                let from = at + word(d, at + 4 + 4 * i)? as usize;
                let long = d.get(from..)?.iter().position(|&c| c == 0)?;
                Some(d[from..from + long].into())
            })
            .collect()
    };
    let (names, strings) = (texts(word(d, 4)? as usize)?, texts(word(d, 8)? as usize)?);
    fn node(d: &[u8], names: &[Text], strings: &[Text], kind: u8, value: u32, deep: u32) -> Option<Node> {
        let at = value as usize;
        Some(match kind {
            0xA0 => Node::Text(strings.get(at)?.clone()),
            0xC0 if deep < 200 => {
                let count = word(d, at)? as usize >> 8;
                let values = at + 4 + (count + 3 & !3);
                Node::List((0..count).map(|i| node(d, names, strings, *d.get(at + 4 + i)?, word(d, values + 4 * i)?, deep + 1).map(Rc::new)).collect::<Option<_>>()?)
            }
            0xC1 if deep < 200 => Node::Parts(
                (0..word(d, at)? as usize >> 8)
                    .map(|i| {
                        let head = word(d, at + 4 + 8 * i)?;
                        Some((names.get(head as usize & 0xFF_FFFF)?.clone(), Rc::new(node(d, names, strings, (head >> 24) as u8, word(d, at + 8 + 8 * i)?, deep + 1)?)))
                    })
                    .collect::<Option<_>>()?,
            ),
            0xC0 | 0xC1 => return None,
            _ => Node::Plain(kind, value),
        })
    }
    let root = word(d, 12)?;
    node(d, &names, &strings, *d.get(root as usize)?, root, 0)
}

fn collect(node: &Node, names: &mut BTreeSet<Text>, strings: &mut BTreeSet<Text>) {
    match node {
        Node::Text(text) => {
            strings.insert(text.clone());
        }
        Node::List(list) => list.iter().for_each(|node| collect(node, names, strings)),
        Node::Parts(parts) => {
            for (name, node) in parts {
                names.insert(name.clone());
                collect(node, names, strings);
            }
        }
        Node::Plain(..) => {}
    }
}

struct Writer {
    out: Vec<u8>,
    names: HashMap<Text, u32>,
    strings: HashMap<Text, u32>,
    /// the same thing twice is written once, like Nintendo's own files
    done: HashMap<Rc<Node>, u32>,
}

impl Writer {
    fn even(&mut self) {
        self.out.resize(self.out.len().next_multiple_of(4), 0);
    }

    fn texts(&mut self, texts: &BTreeSet<Text>) -> (u32, HashMap<Text, u32>) {
        self.even();
        let at = self.out.len() as u32;
        self.out.extend((0xC2 | (texts.len() as u32) << 8).to_le_bytes());
        let mut from = 4 + 4 * (texts.len() as u32 + 1);
        for text in texts {
            self.out.extend(from.to_le_bytes());
            from += text.len() as u32 + 1;
        }
        self.out.extend(from.to_le_bytes());
        for text in texts {
            self.out.extend(text.iter());
            self.out.push(0);
        }
        self.even();
        (at, texts.iter().cloned().zip(0..).collect())
    }

    fn value(&mut self, node: &Rc<Node>) -> u32 {
        match &**node {
            Node::Text(text) => self.strings[text],
            Node::Plain(_, value) => *value,
            _ => self.put(node),
        }
    }

    fn put(&mut self, node: &Rc<Node>) -> u32 {
        if let Some(&at) = self.done.get(node) {
            return at;
        }
        let at = self.out.len();
        let kind = |node: &Node| match node {
            Node::Text(_) => 0xA0,
            Node::List(_) => 0xC0,
            Node::Parts(_) => 0xC1,
            Node::Plain(kind, _) => *kind,
        };
        let mut holes = Vec::new();
        match &**node {
            Node::List(list) => {
                self.out.extend((0xC0 | (list.len() as u32) << 8).to_le_bytes());
                self.out.extend(list.iter().map(|node| kind(node)));
                self.even();
                for node in list {
                    holes.push((self.out.len(), node));
                    self.out.extend([0; 4]);
                }
            }
            Node::Parts(parts) => {
                self.out.extend((0xC1 | (parts.len() as u32) << 8).to_le_bytes());
                for (name, node) in parts {
                    self.out.extend((self.names[name] | u32::from(kind(node)) << 24).to_le_bytes());
                    holes.push((self.out.len(), node));
                    self.out.extend([0; 4]);
                }
            }
            _ => {}
        }
        for (hole, node) in holes {
            let value = self.value(node);
            self.out[hole..hole + 4].copy_from_slice(&value.to_le_bytes());
        }
        self.done.insert(node.clone(), at as u32);
        at as u32
    }
}

pub(crate) fn write(root: Node) -> Vec<u8> {
    let (mut names, mut strings) = Default::default();
    collect(&root, &mut names, &mut strings);
    let mut writer = Writer { out: vec![0; 16], names: HashMap::new(), strings: HashMap::new(), done: HashMap::new() };
    let (names_at, names) = writer.texts(&names);
    let (strings_at, strings) = writer.texts(&strings);
    (writer.names, writer.strings) = (names, strings);
    let root = writer.put(&Rc::new(root));
    for (at, value) in [(0, 0x0001_4259), (4, names_at), (8, strings_at), (12, root)] {
        writer.out[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    writer.out
}

/// a list of the stage's things, by the names on the way there
pub(crate) fn things<'a>(node: &'a mut Node, way: &[&str]) -> Option<&'a mut Vec<Rc<Node>>> {
    let Some((first, rest)) = way.split_first() else {
        return if let Node::List(list) = node { Some(list) } else { None };
    };
    let next = match node {
        Node::Parts(parts) => parts.get_mut(first.as_bytes())?,
        // the first of the layers that has things
        Node::List(list) => list.iter_mut().find(|layer| matches!(&***layer, Node::Parts(parts) if matches!(parts.get(b"Infos".as_slice()).map(|infos| &**infos), Some(Node::Parts(infos)) if infos.contains_key(b"ObjInfo".as_slice()))))?,
        _ => return None,
    };
    things(Rc::make_mut(next), rest)
}

/// a thing of a stage as its list has it
#[derive(Debug, Clone)]
pub(crate) struct Placed {
    pub name: String,
    pub at: [f32; 3],
    /// in degrees
    pub turned: [f32; 3],
    pub scale: [f32; 3],
}

/// all the things in a stage's archive, none when it's one of lights or sounds
pub(crate) fn stage_things(archive: &[u8]) -> Option<Vec<Placed>> {
    let files = narc_files(archive)?;
    let mut root = read(&files.iter().find(|(name, _)| name == "StageData.byml")?.1)?;
    let list = things(&mut root, &["AllInfos", "ObjInfo"])?;
    let mut found = Vec::with_capacity(list.len());
    for thing in list.iter() {
        let Node::Parts(parts) = &**thing else { continue };
        let part = |name: &str| parts.get(name.as_bytes()).map(|part| &**part);
        let Some(Node::Text(name)) = part("name") else { continue };
        let three = |names: [&str; 3], other: f32| names.map(|name| if let Some(Node::Plain(0xD2, value)) = part(name) { f32::from_bits(*value) } else { other });
        found.push(Placed { name: String::from_utf8_lossy(name).into_owned(), at: three(["pos_x", "pos_y", "pos_z"], 0.0), turned: three(["dir_x", "dir_y", "dir_z"], 0.0), scale: three(["scale_x", "scale_y", "scale_z"], 1.0) });
    }
    Some(found)
}

/// something to put into a stage, w/ the second of its numbers if that says something
pub(crate) struct Thing {
    pub name: &'static str,
    pub at: [f32; 3],
    pub arg0: Option<i32>,
    pub arg1: Option<i32>,
}

/// the stage's list w/ those things in it
fn furnish(stage: &[u8], new: &[Thing]) -> Option<Vec<u8>> {
    let mut root = read(stage)?;
    let key = |name: &str| -> Text { name.as_bytes().into() };
    for way in [&["AllInfos", "ObjInfo"][..], &["LayerInfos", "full", "Infos", "ObjInfo"][..]] {
        let list = things(&mut root, way)?;
        let Node::Parts(like) = &**list.iter().find(|thing| matches!(&***thing, Node::Parts(parts) if parts.contains_key(b"Arg0".as_slice())))? else { return None };
        // any thing of the stage, w/ nothing said about it
        let mut like = like.clone();
        for (name, part) in like.iter_mut() {
            *part = Rc::new(match &**part {
                Node::Plain(0xD1, _) if name.starts_with(b"Arg") || name.starts_with(b"Switch") || name.ends_with(b"Id") || name.starts_with(b"Shape") || name.starts_with(b"Generate") => Node::Plain(0xD1, u32::MAX),
                Node::List(_) | Node::Parts(_) => Node::Plain(0xD1, 0),
                other => other.clone(),
            });
        }
        for (number, leftover) in (9000 + list.len() as u32..).zip(new) {
            let mut thing = like.clone();
            thing.insert(key("name"), Rc::new(Node::Text(key(leftover.name))));
            thing.insert(key("l_id"), Rc::new(Node::Plain(0xD1, number)));
            for (name, value) in [("Arg0", leftover.arg0), ("Arg1", leftover.arg1)] {
                if let Some(value) = value {
                    thing.insert(key(name), Rc::new(Node::Plain(0xD1, value as u32)));
                }
            }
            for (axis, value) in ["pos_x", "pos_y", "pos_z"].into_iter().zip(leftover.at).chain(["dir_x", "dir_y", "dir_z"].map(|axis| (axis, 0.0))) {
                thing.insert(key(axis), Rc::new(Node::Plain(0xD2, value.to_bits())));
            }
            list.push(Rc::new(Node::Parts(thing)));
        }
    }
    Some(write(root))
}

/// a NARC w/ the stage's list in it changed: the new one goes to its end
pub(crate) fn refill(mut d: Vec<u8>, things: &[Thing]) -> Option<Vec<u8>> {
    if d.get(..4)? != b"NARC" || d.get(16..20)? != b"BTAF" {
        return None;
    }
    let (size, count) = (word(&d, 20)? as usize, word(&d, 24)? as usize);
    let names = 16 + size;
    let files = names + word(&d, names + 4)? as usize;
    if d.get(files..files + 4)? != b"GMIF" {
        return None;
    }
    let mut name = names + 8 + word(&d, names + 8)? as usize;
    for i in 0..count {
        let long = usize::from(*d.get(name)?) & 0x7F;
        if d.get(name + 1..name + 1 + long)? == b"StageData.byml" {
            let range = |at| Some(files + 8 + word(&d, at)? as usize);
            let new = furnish(d.get(range(28 + 8 * i)?..range(32 + 8 * i)?)?, things)?;
            d.resize(d.len().next_multiple_of(128), 0);
            let from = (d.len() - files - 8) as u32;
            d.extend(&new);
            let total = d.len() as u32;
            for (at, value) in [(28 + 8 * i, from), (32 + 8 * i, from + new.len() as u32), (files + 4, total - files as u32), (8, total)] {
                d[at..at + 4].copy_from_slice(&value.to_le_bytes());
            }
            return Some(d);
        }
        name += 1 + long;
    }
    None
}

/// the files of a NARC w/o folders
pub(crate) fn narc_files(d: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    let (size, count) = (word(d, 20)? as usize, word(d, 24)? as usize);
    let names = 16 + size;
    let files = names + word(d, names + 4)? as usize + 8;
    let mut name = names + 8 + word(d, names + 8)? as usize;
    (0..count)
        .map(|i| {
            let long = usize::from(*d.get(name)?) & 0x7F;
            let called = String::from_utf8(d.get(name + 1..name + 1 + long)?.to_vec()).ok()?;
            name += 1 + long;
            Some((called, d.get(files + word(d, 28 + 8 * i)? as usize..files + word(d, 32 + 8 * i)? as usize)?.to_vec()))
        })
        .collect()
}

/// a NARC of those files, by their names in order
pub(crate) fn narc(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut files: Vec<_> = files.iter().collect();
    files.sort();
    let mut names = Vec::new();
    names.extend(8u32.to_le_bytes());
    names.extend([0, 0, 1, 0]);
    for (name, _) in &files {
        names.push(name.len() as u8);
        names.extend(name.bytes());
    }
    names.push(0);
    // the first file's bytes start at an even 128 from the archive's start, like the others
    while (16 + 12 + 8 * files.len() + 8 + names.len() + 8) % 128 != 0 {
        names.push(0xFF);
    }
    let (mut places, mut bytes) = (Vec::new(), Vec::new());
    for (_, file) in &files {
        bytes.resize(bytes.len().next_multiple_of(128), 0u8);
        places.extend((bytes.len() as u32).to_le_bytes());
        bytes.extend(file);
        places.extend((bytes.len() as u32).to_le_bytes());
    }
    bytes.resize(bytes.len().next_multiple_of(128), 0);
    let mut out = b"NARC\xFE\xFF\x00\x01".to_vec();
    let total = 16 + 12 + places.len() + 8 + names.len() + 8 + bytes.len();
    out.extend((total as u32).to_le_bytes());
    out.extend([16, 0, 3, 0]);
    out.extend(b"BTAF");
    out.extend((12 + places.len() as u32).to_le_bytes());
    out.extend((files.len() as u32).to_le_bytes());
    out.extend(places);
    out.extend(b"BTNF");
    out.extend((8 + names.len() as u32).to_le_bytes());
    out.extend(names);
    out.extend(b"GMIF");
    out.extend((8 + bytes.len() as u32).to_le_bytes());
    out.extend(bytes);
    out
}

/// Yaz0, packed well enough: the game has little room for these
pub(crate) fn pack(d: &[u8]) -> Vec<u8> {
    let mut out = b"Yaz0".to_vec();
    out.extend((d.len() as u32).to_be_bytes());
    out.extend([0; 8]);
    let mut seen: HashMap<[u8; 3], Vec<usize>> = HashMap::new();
    let mut at = 0;
    while at < d.len() {
        let code = out.len();
        out.push(0);
        for bit in 0..8 {
            if at >= d.len() {
                break;
            }
            let (mut long, mut back) = (0, 0);
            if let Some(places) = d.get(at..at + 3).and_then(|three| seen.get(<&[u8; 3]>::try_from(three).unwrap())) {
                for &place in places.iter().rev().take(64).take_while(|&&place| at - place <= 4096) {
                    let same = d[place..].iter().zip(&d[at..]).take(273).take_while(|(a, b)| a == b).count();
                    if same > long {
                        (long, back) = (same, at - place - 1);
                    }
                }
            }
            if long < 3 {
                long = 1;
                out[code] |= 0x80 >> bit;
                out.push(d[at]);
            } else if long < 18 {
                out.extend([(long as u8 - 2) << 4 | (back >> 8) as u8, back as u8]);
            } else {
                out.extend([(back >> 8) as u8, back as u8, (long - 18) as u8]);
            }
            for place in at..at + long {
                if let Some(three) = d.get(place..place + 3) {
                    seen.entry(three.try_into().unwrap()).or_default().push(place);
                }
            }
            at += long;
        }
    }
    out
}

/// makes the room beside the player's mods, once
pub(crate) fn make(title: &Title, mods: &Path) {
    let note = mods.join("leftovers-room.txt");
    if std::fs::read_to_string(&note).is_ok_and(|have| have.trim() == VERSION) {
        return;
    }
    let things = LEFTOVERS.map(|one| Thing { name: one.name, at: one.at, arg0: None, arg1: None });
    let made = || -> Result<(), String> {
        let folder = mods.join("romfs").join("StageData");
        std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
        for part in ["Map1", "Design1", "Sound1"] {
            let romfs = title.romfs.as_ref().ok_or("no files")?;
            let file = romfs.lookup(&format!("StageData/{BASE}{part}.szs")).map_err(|error| error.to_string())?;
            let bytes = title.read_romfs(&file, 0, file.data_size as usize).ok_or("a file ends early")?;
            let bytes = if part == "Map1" { pack(&crate::smo::unpack(bytes).and_then(|d| refill(d, &things)).ok_or("World 1-1 isn't what it should be")?) } else { bytes.to_vec() };
            std::fs::write(folder.join(format!("{ROOM}{part}.szs")), bytes).map_err(|error| error.to_string())?;
        }
        std::fs::write(&note, VERSION).map_err(|error| error.to_string())
    };
    match made() {
        Ok(()) => log::info!("leftovers: the room's made"),
        Err(error) => log::warn!("leftovers: there's no room, {error}"),
    }
}

/// whether the room is there to go to
pub fn ready(data_dir: &Path) -> bool {
    std::fs::read_to_string(crate::mods::dir(data_dir, 0x0004_0000_0005_3F00).join("leftovers-room.txt")).is_ok_and(|have| have.trim() == VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_reads_back() {
        let part = |name: &str, node| (Text::from(name.as_bytes()), Rc::new(node));
        let thing = Node::Parts([part("name", Node::Text(b"Coin".as_slice().into())), part("Arg0", Node::Plain(0xD1, 7))].into());
        let root = Node::Parts([part("ObjInfo", Node::List(vec![Rc::new(thing.clone()), Rc::new(thing)]))].into());
        assert_eq!(read(&write(root.clone())), Some(root));
    }

    #[test]
    fn an_archive_gives_its_files_back() {
        let files = vec![("a.byml".to_owned(), vec![1, 2, 3]), ("b.bcmdl".to_owned(), vec![7; 300])];
        assert_eq!(narc_files(&narc(&files)), Some(files));
    }

    #[test]
    fn packed_unpacks() {
        let d: Vec<u8> = (0..5000u32).flat_map(|i| [(i / 7) as u8, 3, 3, (i % 5) as u8]).collect();
        assert_eq!(crate::smo::unpack(&pack(&d)), Some(d));
    }
}
