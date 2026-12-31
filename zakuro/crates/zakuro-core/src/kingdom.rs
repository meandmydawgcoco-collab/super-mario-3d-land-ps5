//! World 2: Super Mario Odyssey's own kingdoms as levels of Super Mario 3D Land (European build). The land, its pictures and what
//! can be stood on come from the player's own Odyssey files, and what's in it is the 3D game's. Which way through a kingdom a
//! level goes is laid out here. Everything is made on the player's own machine.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use zakuro_fs::Title;

use crate::leftovers::{narc, narc_files, pack, read, write, Node, Text};
use crate::newworld::{put, Level, Put, NOWHERE};
use crate::smo::ROUGH as SIDE;
use crate::solid::{add, Corner, Piece, V};

/// a name no stage of the game has
pub const CAP: &str = "OdysseyCapStage";
/// another number makes it anew
/// the table of names in it has the things of all worlds, bosses and lines: when one of them gets another name, all of them need another number
const VERSION: &str = "35";
/// what the game gets to hand out: it takes all there is, and a kingdom needs more than any level of its own
pub const MEMORY: u32 = 92 << 20;
const LIKE: &str = "DesertRuinGround";
/// megabytes for a kingdom, the game's own levels have three to nine
const ROOM: f32 = 24.0;
/// the parts of the land, one for each thing it's made of
const PARTS: [&str; 48] = [
    "OdyLand00", "OdyLand01", "OdyLand02", "OdyLand03", "OdyLand04", "OdyLand05", "OdyLand06", "OdyLand07",
    "OdyLand08", "OdyLand09", "OdyLand10", "OdyLand11", "OdyLand12", "OdyLand13", "OdyLand14", "OdyLand15",
    "OdyLand16", "OdyLand17", "OdyLand18", "OdyLand19", "OdyLand20", "OdyLand21", "OdyLand22", "OdyLand23",
    "OdyLand24", "OdyLand25", "OdyLand26", "OdyLand27", "OdyLand28", "OdyLand29", "OdyLand30", "OdyLand31",
    "OdyLand32", "OdyLand33", "OdyLand34", "OdyLand35", "OdyLand36", "OdyLand37", "OdyLand38", "OdyLand39",
    "OdyLand40", "OdyLand41", "OdyLand42", "OdyLand43", "OdyLand44", "OdyLand45", "OdyLand46", "OdyLand47",
];
const SKY: &str = "OdySky";
const SEA: &str = "OdySea";
const SHIP: [&str; 3] = ["OdyShip0", "OdyShip1", "OdyShip2"];
/// the ships and the stand of the challenge without Cappy
pub(crate) const HATLESS: [&str; 2] = [SHIP[1], SHIP[2]];

pub(crate) fn names() -> impl Iterator<Item = (&'static str, &'static str)> {
    PARTS.into_iter().chain(SHIP).chain(crate::painting::NAMES).chain([SEA]).map(|name| (name, LIKE)).chain([(SKY, "SkyCloudSea")])
}

pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("odyssey-kingdoms")
}

/// a part of the kingdom, where it is and how it's turned, and which kinds of what's touched are its fences and small things
const LAND: [(&str, V, f32, &[u16]); 4] = [
    ("CapWorldHomeGround000", [0.0; 3], 45.0, &[0, 3]),
    ("CapWorldHomeGround002", [0.0; 3], 45.0, &[2]),
    ("CapWorldHomeTower000", [6293.0, 0.0, -5303.0], 45.0, &[]),
    ("CapWorldHomeGround001", [7637.0, 550.0, -6576.0], 135.0, &[]),
];
const PICTURES: &str = "CapWorldHomeStageTexture";
/// hat airships: over the gap to the tower, and up its crown
const OVER: [V; 6] = [[-1645.0, 321.0, 3527.0], [-1250.0, 93.0, 2312.0], [-83.0, -136.0, 1793.0], [313.0, -364.0, 577.0], [1480.0, -593.0, 58.0], [1875.0, -821.0, -1157.0]];
const UP: [V; 9] = [[3868.0, 5160.0, -7001.0], [3503.0, 5430.0, -6291.0], [3340.0, 5700.0, -5509.0], [3392.0, 5970.0, -4713.0], [3656.0, 6240.0, -3959.0], [4111.0, 6510.0, -3303.0], [4724.0, 6780.0, -2793.0], [5452.0, 7050.0, -2465.0], [6241.0, 7320.0, -2343.0]];

/// Odyssey's hat people, and which way each looks
pub(crate) const FOLK: [(V, f32); 16] = [
    ([1950.0, -450.0, 16350.0], 0.0), ([450.0, -120.0, 15550.0], 100.0), ([8650.0, 5217.0, -6300.0], 45.0), ([8500.0, 5094.0, -5900.0], 85.0),
    ([7200.0, 4959.0, -2800.0], -71.0), ([71.0, -650.0, 10465.0], -170.0), ([-3550.0, -441.0, 9750.0], 100.0), ([8000.0, 5030.0, -3000.0], 5.0),
    ([8300.0, 5030.0, -3050.0], 5.0), ([3253.0, 4950.0, -6435.0], -85.0), ([4066.0, 5200.0, -5056.0], -130.0), ([9100.0, 4960.0, -4300.0], 50.0),
    ([8950.0, 4960.0, -4050.0], 85.0), ([-5940.0, -440.0, 6363.0], 90.0), ([-7500.0, -141.0, 6300.0], 135.0), ([3995.0, 5250.0, -4773.0], -85.0),
];
/// and its frogs
pub(crate) const FROGS: [(V, f32); 2] = [([4400.0, -1050.0, 19450.0], -90.0), ([3600.0, -1050.0, 19200.0], 0.0)];

/// layers of fur over the same ground, patterns only seen in some light, and glass
fn cell(made: &str) -> Option<f32> {
    if made.starts_with("FurPlane") || (made.contains("Camouflage") && !made.contains("SingleLayer")) || made.starts_with("Glass") {
        None
    } else if made.starts_with("MetalFence") || made.starts_with("LampMetal") {
        Some(34.0)
    } else {
        Some(0.0)
    }
}

/// triangles w/ the corners in a cell that big as one, each only once
fn coarse(from: impl Iterator<Item = [V; 3]>, cell: f32) -> Vec<[V; 3]> {
    let all: Vec<[V; 3]> = from.collect();
    if cell == 0.0 {
        return all;
    }
    let key = |at: &V| at.map(|v| (v / cell).round() as i32);
    let mut cells = std::collections::HashMap::<[i32; 3], (V, f32)>::new();
    for at in all.iter().flatten() {
        let (sum, count) = cells.entry(key(at)).or_default();
        (*sum, *count) = (add(*sum, *at), *count + 1.0);
    }
    let mut had = std::collections::HashSet::new();
    all.iter().filter_map(|three| {
        let keys = three.each_ref().map(key);
        let mut sorted = keys;
        sorted.sort();
        if sorted[0] == sorted[1] || sorted[1] == sorted[2] || !had.insert(sorted) {
            return None;
        }
        Some(keys.map(|key| { let (sum, count) = cells[&key]; sum.map(|v| v / count) }))
    }).collect()
}

fn placed(at: V, by: V, turned: f32) -> V {
    let (s, c) = turned.to_radians().sin_cos();
    add([at[0] * c + at[2] * s, at[1], at[2] * c - at[0] * s], by)
}

/// the mist as it is in Odyssey, far away and from near
const HAZE: V = [0.50, 0.53, 0.61];
const MIST: V = [0.54, 0.57, 0.65];

/// the mist's own slow waves, which don't move here
fn sea() -> Piece {
    let mut sea = Piece::default();
    const CELL: f32 = 2500.0;
    let corner = |x: i32, z: i32| {
        let at = [x as f32 * CELL - 1000.0, -1760.0, z as f32 * CELL + 11000.0];
        let far = (((x * x + z * z) as f32).sqrt() / 13.0).clamp(0.0, 1.0);
        let wave = ((x as f32 * 1.7 + z as f32 * 0.6).sin() + (z as f32 * 1.3 - x as f32 * 0.9).sin()) * 0.022 * (1.0 - far);
        Corner { at, up: [0.0, 1.0, 0.0], uv: [0.0; 2], tint: [0, 1, 2].map(|k| MIST[k] + (HAZE[k] - MIST[k]) * far + wave) }
    };
    for (x, z) in (-14..14).flat_map(|x| (-14..14).map(move |z| (x, z))) {
        let four = [corner(x, z), corner(x, z + 1), corner(x + 1, z + 1), corner(x + 1, z)];
        sea.tri([four[0], four[1], four[2]], false);
        sea.tri([four[0], four[2], four[3]], false);
    }
    sea
}

/// the night, its moon, and the sea of mist the hats stand in
fn sky() -> Piece {
    use std::f32::consts::{FRAC_PI_2, TAU};
    let mut sky = Piece::default();
    const NIGHT: V = [0.10, 0.11, 0.18];
    let corner = |at: V, tint: V| Corner { at, up: [0.0, 1.0, 0.0], uv: [0.0; 2], tint };
    let mix = |by: f32| [0, 1, 2].map(|k| HAZE[k] + (NIGHT[k] - HAZE[k]) * by.clamp(0.0, 1.0));
    let spot = |i: u32, j: u32| {
        let (around, up) = (TAU * i as f32 / 32.0, FRAC_PI_2 * (j as f32 * 2.0 - 8.0) / 8.0);
        corner([around.sin() * up.cos() * 26000.0, up.sin() * 26000.0, around.cos() * up.cos() * 26000.0], mix(((j as f32 * 2.0 - 8.0) / 8.0).max(0.0).powf(0.6) * 1.15))
    };
    for (i, j) in (0..32).flat_map(|i| (0..8).map(move |j| (i, j))) {
        let four = [spot(i, j), spot(i, j + 1), spot(i + 1, j + 1), spot(i + 1, j)];
        sky.tri([four[0], four[1], four[2]], false);
        sky.tri([four[0], four[2], four[3]], false);
    }
    // over the tower, seen from where he starts
    let (towards, up) = (2.70f32, 0.42f32);
    for (near, wide, middle, edge) in [(25000.0, 7000.0, [0.62, 0.64, 0.70], mix(0.5)), (24000.0, 4200.0, [0.98, 0.97, 0.90], [0.93, 0.92, 0.84])] {
        let mid = [towards.sin() * up.cos() * near, up.sin() * near, towards.cos() * up.cos() * near];
        let (right, over) = ([towards.cos(), 0.0, -towards.sin()], [-towards.sin() * up.sin(), up.cos(), -towards.cos() * up.sin()]);
        let rim = |i: u32| {
            let (s, c) = (TAU * i as f32 / 32.0).sin_cos();
            corner([0, 1, 2].map(|k| mid[k] + (right[k] * c + over[k] * s) * wide), edge)
        };
        for i in 0..32 {
            sky.tri([corner(mid, middle), rim(i), rim(i + 1)], false);
            sky.tri([corner(mid, middle), rim(i + 1), rim(i)], false);
        }
    }
    sky
}

fn level(land: &[&'static str], wire: Vec<(&'static str, V)>) -> Level {
    let mut things: Vec<Put> = land.iter().copied().chain([SKY, SEA]).map(|name| put(name, [0.0; 3])).collect();
    things.push(Put { args: &[("CameraId", 0)], from: "DesertRuinStage", ..put("EntranceCameraObj", [0.0; 3]) });
    let turned = |at: &V| (at[0] * 0.37 + at[2] * 0.11).rem_euclid(360.0);
    things.extend(OVER.iter().chain(&UP).map(|at| Put { turned: turned(at), ..put(SHIP[0], *at) }));
    // what Odyssey has there is coins, crates and Goombas too
    let ring = |middle: V, wide: f32, count: u32| (0..count).map(move |i| { let (s, c) = (std::f32::consts::TAU * i as f32 / count as f32).sin_cos(); add(middle, [s * wide, 0.0, c * wide]) });
    let coins = ring([4300.0, -960.0, 26000.0], 260.0, 6).chain(ring([-2125.0, 200.0, 24280.0], 330.0, 8)).chain((0..5).map(|i| [2700.0 - 360.0 * i as f32, [-360.0, -360.0, -330.0, -230.0, -60.0][i], 17600.0 - 360.0 * i as f32]))
        .chain([-4368.0, -4468.0, -4568.0, -4668.0].map(|x| [x, -30.0, 9395.0])).chain([9378.0, 9478.0, 9578.0, 9678.0].map(|z| [-6170.0, -20.0, z])).chain((0..4).map(|i| [-3550.0 + 130.0 * i as f32, 650.0, 5150.0 - 130.0 * i as f32]))
        .chain(OVER.into_iter().map(|at| add(at, [0.0, 130.0, 0.0]))).chain(UP.into_iter().map(|at| add(at, [0.0, 130.0, 0.0]))).chain(ring([6293.0, 7650.0, -5303.0], 700.0, 8));
    things.extend(coins.map(|at| put("Coin", at)));
    let crate_ = |at: V| Put { turned: 45.0, from: "FirstStage", ..put("WoodBoxPopCoin", at) };
    things.extend([[-1450.0, -850.0, 9652.0], [-1591.0, -850.0, 9511.0], [-5692.0, -450.0, 11349.0], [-5692.0, -350.0, 11349.0], [-3748.0, 550.0, 4384.0], [-9051.0, -650.0, 10465.0], [-9192.0, -650.0, 10607.0]].map(crate_));
    let block = |name, from, at: V| Put { turned: 45.0, from, ..put(name, at) };
    things.extend([[-4350.0, -150.0, 10950.0], [-4490.0, -150.0, 11090.0], [2100.0, -560.0, 24900.0]].map(|at| block("BlockQuestionCoin", "DesertRuinStage", at)));
    things.push(block("BlockQuestionSuperLeaf", "BattleShipKillerSp2Stage", [-4420.0, -150.0, 11020.0]));
    let foe = |name, from, at: V| Put { from, ..put(name, at) };
    things.extend([[1000.0, -1040.0, 26700.0], [1500.0, -840.0, 22000.0], [-1500.0, -1030.0, 20000.0], [-5500.0, -430.0, 9200.0], [-6900.0, -430.0, 8000.0], [-5000.0, -430.0, 7600.0], [3323.0, -1030.0, -2687.0], [3677.0, -1030.0, -2333.0], [3677.0, -1030.0, -2687.0]].map(|at| foe("Kuribo", "FirstStage", at)));
    things.extend([[-2970.0, 570.0, 5000.0], add(OVER[2], [0.0, 30.0, 0.0]), add(OVER[4], [0.0, 30.0, 0.0]), [8945.0, 4970.0, -7000.0]].map(|at| foe("PataKuribo", "CavePatanStage", at)));
    for (which, at) in [[-5268.0, -890.0, 24360.0], [-7440.0, -490.0, 13404.0], add(OVER[3], [0.0, 330.0, 0.0])].into_iter().enumerate() {
        things.push(Put { args: [&[("Arg0", 0)], &[("Arg0", 1)], &[("Arg0", 2)]][which], ..put("CoinCollect", at) });
    }
    for (name, spot) in crate::moons::NAMES.iter().zip(crate::moons::SPOTS.iter().find(|level| level.stage == CAP).map_or(&[][..], |level| level.spots)) {
        things.push(Put { args: &[("Arg1", crate::moons::TURN)], ..put(name, spot.map(f32::from)) });
    }
    things.push(Put { from: "DesertRuinStage", ..put("RestartObj", [-3150.0, 550.0, 4750.0]) });
    // the hat people and frogs, where Odyssey has them
    let folk = |name, (at, turned): (V, f32)| Put { turned, ..put(name, at) };
    for (i, &one) in FOLK.iter().enumerate() {
        things.push(folk(["HatFolkA", "HatFolkB", "HatFolkC"][i % 3], one));
    }
    things.push(Put { turned: 45.0, ..put(crate::riddle::NAME, crate::riddle::PLACE) });
    things.extend((0..crate::hatless::SHIPS).map(|i| put(HATLESS[0], crate::hatless::ship(i))));
    things.extend(crate::painting::places().map(|(name, at, turned)| Put { turned, ..put(name, at) }));
    things.extend(crate::painting::coins().map(|at| put("Coin", at)));
    things.push(put(HATLESS[1], crate::hatless::STAND));
    // Topper and his hats wait below the roof they're for
    things.push(put(crate::topper::HIM, crate::topper::MIDDLE));
    things.extend((0..crate::topper::HATS).map(|i| put(crate::topper::HAT, [crate::topper::MIDDLE[0] + 200.0 * i as f32 - 500.0, crate::topper::MIDDLE[1], crate::topper::MIDDLE[2] + 400.0])));
    things.extend(["FrogOne", "FrogTwo"].into_iter().zip(FROGS).map(|(name, one)| folk(name, one)));
    things.extend(wire.into_iter().map(|(name, at)| put(name, at)));
    Level {
        start: [0.0, -1010.0, 29300.0],
        faces: 180.0,
        goal: [6293.0, 7550.0, -5303.0],
        things,
        areas: vec![Put { scale: 80.0, ..put("DeathArea", [0.0, -82600.0, 10000.0]) }],
    }
}

/// a shadow that much wider
fn wider(node: &mut Node, by: f32) {
    match node {
        Node::List(list) => list.iter_mut().for_each(|one| wider(std::rc::Rc::make_mut(one), by)),
        Node::Parts(parts) => {
            for (key, one) in parts {
                let one = std::rc::Rc::make_mut(one);
                match one {
                    Node::Parts(size) if **key == *b"Size" => for (key, one) in size {
                        if let (b"X" | b"Z", Node::Plain(_, v)) = (&**key, std::rc::Rc::make_mut(one)) {
                            *v = (f32::from_bits(*v) * by).to_bits();
                        }
                    },
                    _ => wider(one, by),
                }
            }
        }
        _ => {}
    }
}

/// the game's table of how much memory a level's things get, w/ the kingdom's in it: far more than any of its own
fn room(packed: &[u8], stage: &str) -> Option<Vec<u8>> {
    let mut files = narc_files(packed)?;
    let bytes = &mut files.iter_mut().find(|(name, _)| name.starts_with("HeapSizeDefine"))?.1;
    let mut root = read(bytes)?;
    let Node::List(all) = &mut root else { return None };
    all.retain(|one| !matches!(&**one, Node::Parts(parts) if matches!(parts.get(b"Stage".as_slice()).map(|name| &**name), Some(Node::Text(name)) if **name == *stage.as_bytes())));
    let key = |name: &str| -> Text { name.as_bytes().into() };
    all.push(Rc::new(Node::Parts(BTreeMap::from([(key("Stage"), Rc::new(Node::Text(key(stage)))), (key("SceneResource"), Rc::new(Node::Plain(0xD2, ROOM.to_bits())))]))));
    *bytes = write(root);
    Some(narc(&files))
}

/// a track of the game's that no level has: the kingdom's own goes there, and how loud it is
pub(crate) const TRACK: &str = "STM_BGM_COURSE_SELECT";
pub(crate) const LOUD: f32 = 0.3;
const TUNE: &str = "RsBgmHat";

/// the middle of the model's plate, which is the mist, and half its width
const MIDDLE: V = [-600.0, -1760.0, 11500.0];
const WIDE: f32 = 21000.0;

/// that model: corners in halves of its width, and a color
pub(crate) fn model(data_dir: &Path) -> Vec<([V; 3], V)> {
    let bytes = std::fs::read(self::dir(data_dir).join("model.bin")).unwrap_or_default();
    let all: Vec<f32> = bytes.as_chunks::<4>().0.iter().map(|four| f32::from_le_bytes(*four)).collect();
    all.as_chunks::<12>().0.iter().map(|v| ([[v[0], v[1], v[2]], [v[3], v[4], v[5]], [v[6], v[7], v[8]]], [v[9], v[10], v[11]])).collect()
}

/// makes the levels, once
pub(crate) fn make(title: &Title, dir: &Path, odyssey: &Path) -> Result<(), String> {
    let note = dir.join("made.txt");
    if std::fs::read_to_string(&note).is_ok_and(|have| have.trim() == VERSION) {
        return Ok(());
    }
    let _ = std::fs::remove_file(&note);
    let file = |name: String| -> Result<Vec<u8>, String> {
        let file = title.romfs.as_ref().ok_or("no files")?.lookup(&name).map_err(|error| format!("{name}: {error}"))?;
        crate::smo::unpack(title.read_romfs(&file, 0, file.data_size as usize).ok_or("a file ends early")?).ok_or(format!("{name} isn't packed"))
    };
    let lay = |name: String, bytes: Vec<u8>| -> Result<(), String> {
        let to = dir.join("romfs").join(name);
        std::fs::create_dir_all(to.parent().ok_or("no folder")?).map_err(|error| error.to_string())?;
        std::fs::write(to, pack(&bytes)).map_err(|error| error.to_string())
    };
    let look = narc_files(&file("ObjectData/LiftTeresaPushWallLarge.szs".to_owned())?).ok_or("no archive")?.into_iter().find(|(name, _)| name.ends_with(".bcmdl")).ok_or("no model")?.1;
    let thing = |like: &str, name: &str, piece: &Piece, painted: &[V]| -> Result<(), String> {
        // how big a picture that is
        let side = painted.len().isqrt();
        let mut files = narc_files(&file(format!("ObjectData/{like}.szs"))?).ok_or("no archive")?;
        for (called, bytes) in &mut files {
            if called == "InitShadow.byml" && (name.starts_with("HatFolk") || name.starts_with("Frog") || name.starts_with("Topper")) {
                // a round shadow as small as they are: a Goomba's
                if let Some((_, round)) = narc_files(&file("ObjectData/Kuribo.szs".to_owned())?).and_then(|own| own.into_iter().find(|(own, _)| own == called)) {
                    log::debug!("kingdoms: {name} throws a Goomba's shadow");
                    *bytes = if name.starts_with("Topper") {
                        let mut root = read(&round).ok_or("no shadow")?;
                        wider(&mut root, 1.8);
                        write(root)
                    } else {
                        round
                    };
                }
            }
            match called.rsplit('.').next() {
                Some("bcmdl") => *bytes = crate::solid::model_with(&look, piece, side, &|x, y| painted[y * side + x], false).ok_or(format!("{name}: no model"))?,
                Some("pa") if like == LIKE => crate::newworld::dry(bytes, 4).ok_or(format!("{name}: no floors"))?,
                Some("kcl") => *bytes = crate::solid::collision(if piece.felt.is_empty() { &NOWHERE } else { &piece.felt }).ok_or(format!("{name}: nothing to touch"))?,
                _ => {}
            }
            *called = called.replace(like, name);
        }
        files.sort_by(|a, b| a.0.cmp(&b.0));
        lay(format!("ObjectData/{name}.szs"), narc(&files))
    };
    let folder = crate::smo::objects(odyssey).ok_or("no folder with Odyssey's files")?;
    let load = |object: &str| std::fs::read(folder.join(format!("{object}.szs"))).map_err(|error| format!("{object}: {error}"));
    let pictures = load(PICTURES)?;
    let paint = |own: &[u8], object: &str, made: &str| -> Vec<V> {
        let side = if made.starts_with("FeltHair") || made.contains("Camouflage") || made.starts_with("WallBrick") || made.starts_with("FeltPlain") { SIDE } else { SIDE / 2 };
        let name = format!("{}_alb", made.trim_end_matches("DifferentLight").trim_end_matches("Color").replace("SingleLayer00", "03").replace("SingleLayer", "03"));
        crate::smo::paints(&pictures, PICTURES, &name, [side; 2]).or_else(|| crate::smo::paints(own, object, &name, [side; 2])).unwrap_or_else(|| {
            log::debug!("kingdoms: {made} has no picture");
            vec![if made.starts_with("Light") { [1.0, 0.93, 0.62] } else if made.contains("Gold") { [0.9, 0.72, 0.34] } else { [0.12; 3] }; 1024]
        })
    };
    let mut land = Vec::new();
    // the kingdom as a little model for the level select
    let mut small: Vec<([V; 3], V)> = Vec::new();
    for (object, by, turned, fences) in LAND {
        let own = load(object)?;
        let shapes = crate::smo::land(&own, object, &cell).ok_or(format!("{object} isn't what it should be"))?;
        let kinds = crate::smo::felt(&own, object).ok_or(format!("{object}: nothing to stand on"))?;
        // the land is what's seen of it, which has far fewer corners than Odyssey's fine grid; fences are thin sheets
        let mut felt: Vec<[V; 3]> = if fences.is_empty() {
            kinds.into_iter().map(|(three, _)| three).collect()
        } else {
            let seen = |is: &str, cell: f32| coarse(shapes.iter().filter(|(made, _)| made.starts_with(is)).flat_map(|(_, seen)| seen).map(|three| three.map(|corner| corner.at)), cell);
            coarse(kinds.iter().filter(|(_, kind)| fences.contains(kind)).map(|(three, _)| *three), 70.0).into_iter().chain(seen("Felt", 0.0)).chain(seen("Dazzle", 0.0)).chain(seen("Stripe", 0.0)).chain(seen("Wall", 60.0)).collect()
        };
        // walls around the whole kingdom are none here
        felt.retain(|three| (0..3).all(|k| three.iter().map(|at| at[k]).fold(f32::MIN, f32::max) - three.iter().map(|at| at[k]).fold(f32::MAX, f32::min) < 6000.0));
        let mut felt: Vec<[V; 3]> = felt.into_iter().map(|three| three.map(|at| placed(at, by, turned))).collect();
        // one file can't have more: neighbours together
        felt.sort_by_key(|three| ((three[0][0] + three[0][2]) / 1500.0) as i32);
        let count = shapes.len();
        for (i, (made, seen)) in shapes.into_iter().enumerate() {
            let now = felt.split_off(felt.len() - felt.len().div_ceil(count - i));
            let name = *PARTS.get(land.len()).ok_or("too many parts")?;
            log::debug!("kingdoms: {name} is {object}'s {made}, {} triangles, {} to touch", seen.len(), now.len());
            let seen: Vec<[Corner; 3]> = seen.into_iter().map(|three| three.map(|corner| Corner { at: placed(corner.at, by, turned), up: placed(corner.up, [0.0; 3], turned), tint: if made.starts_with("Wall") { [0.74, 0.76, 0.84] } else { [1.0; 3] }, ..corner })).collect();
            let painted = paint(&own, object, &made);
            if !made.starts_with("MetalFence") {
                let whole = [0, 1, 2].map(|k| painted.iter().map(|color| color[k]).sum::<f32>() / painted.len() as f32 * if made.starts_with("Wall") { 0.9 } else { 2.6 });
                small.extend(coarse(seen.iter().map(|three| three.map(|corner| corner.at)), 330.0).into_iter().map(|three| (three, whole)));
            }
            thing(LIKE, name, &Piece { seen, felt: now }, &painted)?;
            land.push(name);
        }
    }
    // a hat airship: the same thing over and over, all of it with one picture
    let own = load("CapWorldHomeCapShip000")?;
    let shapes = crate::smo::land(&own, "CapWorldHomeCapShip000", &|made| (!made.starts_with("Window")).then_some(24.0)).ok_or("CapWorldHomeCapShip000 isn't what it should be")?;
    let felt = crate::smo::felt(&own, "CapWorldHomeCapShip000").ok_or("CapWorldHomeCapShip000: nothing to stand on")?;
    // to where he stands: the knob on it is higher
    let high = shapes.iter().filter(|(made, _)| made.starts_with("HatSatin")).flat_map(|(_, seen)| seen.iter().flatten()).map(|corner| corner.at[1]).fold(f32::MIN, f32::max);
    log::debug!("kingdoms: a ship is {high} high");
    let tint = |made: &str| if made.starts_with("MetalGold") { [0.96, 0.78, 0.36] } else { [0.26, 0.24, 0.32] };
    let seen = shapes.into_iter().flat_map(|(made, seen)| seen.into_iter().map(move |three| three.map(|corner| Corner { tint: tint(&made), at: [corner.at[0], corner.at[1] - high, corner.at[2]], ..corner }))).collect();
    let felt = felt.into_iter().map(|(three, _)| three.map(|at| [at[0], at[1] - high, at[2]])).collect();
    let ship = Piece { seen, felt };
    thing(LIKE, SHIP[0], &ship, &vec![[1.0; 3]; 1024])?;
    thing(LIKE, HATLESS[0], &ship, &vec![[1.0; 3]; 1024])?;
    for (name, piece) in crate::painting::NAMES.into_iter().zip(crate::painting::pieces()) {
        thing(LIKE, name, &piece, &vec![[1.0; 3]; 1024])?;
    }
    thing(LIKE, HATLESS[1], &crate::hatless::stand(), &vec![[1.0; 3]; 1024])?;
    let rim = |i: u32| { let (s, c) = (std::f32::consts::TAU * i as f32 / 40.0).sin_cos(); add(MIDDLE, [s * WIDE, 0.0, c * WIDE]) };
    small.extend((0..40).map(|i| ([MIDDLE, rim(i), rim(i + 1)], MIST)));
    let bytes: Vec<u8> = small.iter().flat_map(|(three, color)| {
        let [a, b, c] = *three;
        let (u, v) = ([0, 1, 2].map(|k| b[k] - a[k]), [0, 1, 2].map(|k| c[k] - a[k]));
        let up = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let long = up.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-3);
        let light = 0.74 + 0.30 * ((up[0] * 0.45 + up[1] * 0.75 + up[2] * 0.48) / long).max(0.0);
        three.iter().flat_map(|at| [0, 1, 2].map(|k| (at[k] - MIDDLE[k]) / WIDE * if k == 1 { 1.5 } else { 1.0 })).chain(color.map(|v| v * light)).collect::<Vec<f32>>()
    }).flat_map(f32::to_le_bytes).collect();
    log::debug!("kingdoms: the model has {} triangles", small.len());
    std::fs::write(dir.join("model.bin"), bytes).map_err(|error| error.to_string())?;
    thing("SkyCloudSea", SKY, &sky(), &vec![[1.0; 3]; 1024])?;
    thing(LIKE, SEA, &sea(), &vec![[1.0; 3]; 1024])?;
    // the kingdom's own music. Without it it's as quiet as the mist
    let sound = crate::sounds::folder(&folder).and_then(|sounds| std::fs::read_dir(sounds.join("stream")).ok()).and_then(|all| all.flatten().map(|one| one.path()).find(|path| path.file_name().is_some_and(|name| name.to_string_lossy().starts_with(&format!("{TUNE}.")))));
    match sound.and_then(|path| std::fs::read(path).ok()).and_then(|bytes| crate::tunes::track(&bytes)) {
        Some(bytes) => {
            let to = dir.join("romfs/SoundData/stream");
            std::fs::create_dir_all(&to).and_then(|()| std::fs::write(to.join(format!("{TRACK}.bcstm")), bytes)).map_err(|error| error.to_string())?;
            let stage = std::env::var("ZAKURO_KINGDOM").unwrap_or(CAP.to_owned());
            lay("SoundData/BgmTable.szs".to_owned(), crate::tunes::table(&file("SoundData/BgmTable.szs".to_owned())?, &crate::tunes::SONGS.map(|(level, ..)| level), &stage).ok_or("the list of music isn't what it should be")?)?;
        }
        None => log::warn!("kingdoms: no {TUNE} among Odyssey's files"),
    }
    let wire = crate::spark::kingdom(&folder, &thing)?;
    crate::alive::make(&folder, &|name, piece, painted| thing(crate::knuckle::LIKE, name, piece, painted))?;
    lay("SystemData/CreatorClassNameTable.szs".to_owned(), crate::newworld::table(&file("SystemData/CreatorClassNameTable.szs".to_owned())?).ok_or("the table of names isn't what it should be")?)?;
    // for tests: only some of it
    let most = std::env::var("ZAKURO_LANDS").ok().and_then(|most| most.parse().ok()).unwrap_or(land.len());
    let level = level(&land[..most.min(land.len())], wire);
    let design = std::env::var("ZAKURO_DESIGN").unwrap_or("DesertRuinStage".to_owned());
    let stage = std::env::var("ZAKURO_KINGDOM").ok().filter(|name| name.ends_with("Stage")).unwrap_or(CAP.to_owned());
    lay("ObjectData/GameSystemDataTable.szs".to_owned(), room(&file("ObjectData/GameSystemDataTable.szs".to_owned())?, &stage).ok_or("the table of heaps isn't what it should be")?)?;
    crate::newworld::stage(&stage, &level, &design, &file, &lay, &crate::newworld::seen_from)?;
    std::fs::write(&note, VERSION).map_err(|error| error.to_string())?;
    log::info!("kingdoms: made, {} parts", land.len());
    Ok(())
}
