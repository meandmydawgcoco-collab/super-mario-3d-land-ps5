//! more enemies in Super Mario 3D Land (European build): kinds a level already has, on more of its ground. They're put into copies
//! of the levels made from the player's own game, over the ones with the moons when those are on; the game's files stay as they are
use std::path::{Path, PathBuf};

use zakuro_cpu::Bus;
use zakuro_fs::Title;

use crate::leftovers::{pack, refill, Thing};
use crate::System;

mod spots;
use spots::SPOTS;

/// how many: the game's own, and three rounds more
pub const ROUNDS: [&str; 4] = ["Regular", "Extra", "High", "Extreme"];
/// another number makes the files anew
const VERSION: &str = "1";

pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("more-enemies")
}

/// makes the levels w/ that many, once, over the ones w/ moons if there are
pub(crate) fn make(title: &Title, dir: &Path, round: u8, moons: Option<&Path>) {
    let note = dir.join("made.txt");
    let moons_are = moons.and_then(|moons| std::fs::read_to_string(moons.join("made.txt")).ok()).unwrap_or_default();
    let what = format!("{VERSION} {round} {}", moons_are.trim());
    if std::fs::read_to_string(&note).is_ok_and(|have| have == what) {
        return;
    }
    let _ = std::fs::remove_file(&note);
    let folder = dir.join("romfs").join("StageData");
    if let Err(error) = std::fs::create_dir_all(&folder) {
        log::warn!("enemies: no more of them, {error}");
        return;
    }
    let one = &|stage: &str, scenario: u8, all: &[spots::One]| -> Result<(), String> {
        let name = format!("{stage}Map{scenario}.szs");
        let _ = std::fs::remove_file(folder.join(&name));
        let bytes = match moons.and_then(|moons| std::fs::read(moons.join("romfs").join("StageData").join(&name)).ok()) {
            Some(bytes) => bytes,
            None => {
                let romfs = title.romfs.as_ref().ok_or("no files")?;
                let file = romfs.lookup(&format!("StageData/{name}")).map_err(|error| error.to_string())?;
                title.read_romfs(&file, 0, file.data_size as usize).ok_or("a file ends early")?.to_vec()
            }
        };
        // a tower needs to know how high it is
        let things: Vec<Thing> = all.iter().filter(|(from, ..)| *from <= round).map(|&(_, name, at)| Thing { name, at: at.map(f32::from), arg0: (name == "KuriboTower").then_some(2), arg1: None }).collect();
        let bytes = crate::smo::unpack(&bytes).and_then(|bytes| refill(bytes, &things)).ok_or("it isn't what it should be")?;
        std::fs::write(folder.join(&name), pack(&bytes)).map_err(|error| error.to_string())
    };
    std::thread::scope(|scope| {
        for part in SPOTS.chunks(SPOTS.len().div_ceil(4)) {
            scope.spawn(move || part.iter().for_each(|&(stage, scenario, all)| if let Err(error) = one(stage, scenario, all) { log::warn!("enemies: no more in {stage}, {error}") }));
        }
    });
    match std::fs::write(&note, &what) {
        Ok(()) => log::info!("enemies: {} in {} levels, {}", SPOTS.iter().flat_map(|(_, _, all)| *all).filter(|(from, ..)| *from <= round).count(), SPOTS.len(), ROUNDS[usize::from(round.min(3))]),
        Err(error) => log::warn!("enemies: {error}"),
    }
}

/// the game's lists of what moves and what's drawn have room for a fixed number, and nothing looks whether they're full: World 3-1
/// has 24 kinds of items to draw, its ten moons made it 34 of 32 and it never started. Where the numbers are, and theirs
const LISTS: [(u32, u32); 9] = [
    // items: moving, extras, drawn, their extras
    (0x003A_921C, 64), (0x003A_922C, 32), (0x003A_94BC, 32), (0x003A_94CC, 32),
    // enemies: moving in three ways, extras, drawn extras
    (0x003A_91CC, 32), (0x003A_91DC, 64), (0x003A_91EC, 32), (0x003A_91FC, 32), (0x003A_949C, 32),
];

/// room for four times as many, before a level is made
pub(crate) fn room(system: &mut System) {
    if !crate::odyssey::fits(system) || system.memory.read32(LISTS[2].0) != LISTS[2].1 {
        return;
    }
    if LISTS.iter().all(|&(at, was)| system.memory.read32(at) == was) {
        for (at, was) in LISTS {
            system.memory.write32_privileged(at, was * 4);
        }
        log::info!("the lists of items and enemies have more room: {}", system.memory.read32(LISTS[2].0));
    }
}
