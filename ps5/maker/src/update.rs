//! what a game's update changes in its code, for the recompiler to read in place of the game's own

use std::path::Path;
use zakuro_fs::{RomFs, Title, Update};

pub struct Changes {
    pub code: Vec<u8>,
    pub exheader: Vec<u8>,
    pub version: String,
    /// the game's modules the update has a version of, by their paths in the RomFS
    modules: Vec<(String, Vec<u8>)>,
}

impl Changes {
    pub fn read(rom: &Path, update: &Path) -> Result<Changes, String> {
        let mut title = Title::load(rom).map_err(|error| error.to_string())?;
        let update = Update::load(update).map_err(|error| format!("the update can't be read, {error}"))?;
        // an update has its game's number with 0004000E in front
        if update.title_id as u32 != title.program_id() as u32 {
            return Err(format!("that update is for {:016X}, not this game", update.title_id));
        }
        let version = zakuro_fs::version_name(update.version).to_string();
        title.attach_update(update);
        let code = title.code().map_err(|error| format!("the updated code can't be read, {error}"))?;
        let modules = match (title.update(), &title.romfs) {
            (Some(update), Some(game)) => modules(&update.title, game),
            _ => Vec::new(),
        };
        Ok(Changes { code: code.to_vec(), exheader: title.exheader_bytes().to_vec(), version, modules })
    }

    pub fn module(&self, path: &str) -> Option<Vec<u8>> {
        self.modules.iter().find(|(at, _)| at.eq_ignore_ascii_case(path)).map(|(_, bytes)| bytes.clone())
    }
}

fn modules(update: &Title, game: &RomFs) -> Vec<(String, Vec<u8>)> {
    let Some(romfs) = &update.romfs else { return Vec::new() };
    let Ok(root) = romfs.root() else { return Vec::new() };
    let (mut found, mut pending) = (Vec::new(), vec![(String::new(), root)]);
    while let Some((path, dir)) = pending.pop() {
        let under = |name: &str| if path.is_empty() { name.to_owned() } else { format!("{path}/{name}") };
        for (_, file) in romfs.files(&dir) {
            let path = under(&file.name);
            let name = path.to_ascii_lowercase();
            if (name.ends_with(".cro") || name == "static.crs") && game.lookup(&path).is_ok() {
                found.extend(update.read_romfs(&file, 0, file.data_size as usize).map(|bytes| (path, bytes.to_vec())));
            }
        }
        for (_, child) in romfs.subdirs(&dir) { pending.push((under(&child.name), child)); }
    }
    found
}
