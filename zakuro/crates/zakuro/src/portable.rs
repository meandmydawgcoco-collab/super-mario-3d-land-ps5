//! portable mode: a folder named `portable` next to the program gets everything Zakuro writes, settings, saves,
//! save states, mods, logs, the shader cache, the recompiled game, downloaded tools and temp files, instead of
//! the user's own folders (%APPDATA%, %LOCALAPPDATA% and %TEMP% on Windows, ~/.config, ~/.local/share,
//! ~/.cache and /tmp on Linux; macOS' places aren't moved)
//!
//! Zakuro and 3dsrecomp find those places thru the environment, so pointing it at the folder, once and first
//! thing, sends them all there, the compilers the recompile runs too. Without the folder nothing changes.
//! In it things lie like they do in the user's folders: portable/zakuro, portable/3dsrecomp, portable/temp.

use std::path::PathBuf;

/// the name of the folder next to the program that turns portable mode on
pub const FOLDER: &str = "portable";

/// the portable folder next to the program, when there's one. a file named portable.txt there makes the folder
pub fn folder() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.join(FOLDER);
    if !dir.is_dir() && exe.parent()?.join("portable.txt").is_file() {
        let _ = std::fs::create_dir_all(&dir);
    }
    dir.is_dir().then_some(dir)
}

/// points the system's places for data, settings, caches and temp files at the portable folder when there's one,
/// and says which it is. called before any thread starts, the environment is only safe to change then
pub fn setup() -> Option<PathBuf> {
    let dir = folder()?;
    let temp = dir.join("temp");
    let _ = std::fs::create_dir_all(&temp);
    let (places, temps): (&[&str], &[&str]) = if cfg!(windows) {
        (&["APPDATA", "LOCALAPPDATA"], &["TEMP", "TMP"])
    } else {
        (&["XDG_DATA_HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME"], &["TMPDIR"])
    };
    for name in places {
        std::env::set_var(name, &dir);
    }
    for name in temps {
        std::env::set_var(name, &temp);
    }
    Some(dir)
}
