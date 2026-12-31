//! Zakuro's frontend, a window showing the game library or a game w/ a menu over it,
//! plus the loop that drives the emulated console one frame at a time

mod audio;
mod camera;
mod device_gyro;
mod cli;
mod gamepad;
mod gui;
mod hud;
mod input;
mod library;
mod menus;
mod microphone;
mod present;
mod pro_controller;
mod recompile;
mod report;
mod settings;
mod pad_panel;
mod portable;
/// the controller menu's buttons, gilrs' here (the PS5 app has its own)
mod pad_button {
    pub use gilrs::Button;
}
#[path = "../../zakuro-ps5/src/land.rs"]
mod land;
mod smart_layout;
mod zig;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::event::{ElementState, KeyEvent, MouseButton, Touch, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

use zakuro_common::Screen;
use zakuro_core::{loader, Config, FrameOutcome, System};
use zakuro_gpu::{layout, GpuScreen, Overlay, PresentError, RendererKind, ScreenImage};

use gui::Gui;
use input::Keyboard;
use library::Library;
use menus::{Action, Menus};
use present::Backend;
use recompile::{Job, Stage, Toolchain, Wanted};
use settings::{CameraSource, MicrophoneSource, Renderer, Screens, Settings};

pub use zakuro_core::memory::Memory;
pub use zakuro_core::recompiled::Linked;

use crate::settings::Orientation;

/// what a program built on Zakuro shows over its game, worked out from the game's memory,
/// a line kept in a corner and a notice shown for a moment
/// a recompiled game can show what the game keeps hidden this way (its alignment, a timer) w/o drawing into the game's own screens
pub trait GameOverlay {
    /// called after each frame the game runs, w/ its memory
    fn frame(&mut self, memory: &mut Memory) -> OverlayText;
}

/// what a GameOverlay shows after a frame
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct OverlayText {
    /// a line in the bottom right corner while it's some
    pub corner: Option<String>,
    /// a notice at the top for a moment, like a save state's
    pub notice: Option<String>,
}

/// runs the emulator like the command line says, on recompiled code linked into the program when there's some
pub fn run(linked: Option<Linked>) {
    run_with(linked, None)
}

/// runs the emulator like run does, w/ an overlay over the game
pub fn run_with(linked: Option<Linked>, overlay: Option<Box<dyn GameOverlay>>) {
    // before anything reads the environment or starts a thread
    portable::setup();
    report::init();

    // zakuro --recompile <rom> [update]: recompiles the game w/ the update given or the one beside it, then exits
    // zakuro --title-id <rom>: prints the game's title id, then exits
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 3 && args[1] == "--title-id" {
        std::process::exit(match zakuro_fs::Title::load(Path::new(&args[2])) {
            Ok(title) => {
                println!("{:016X}", title.program_id());
                0
            }
            Err(error) => {
                eprintln!("zakuro: the game can't be read, {error}");
                1
            }
        });
    }
    // zakuro --romfs-dump <rom> <folder>: a dev tool, writes the game's own RomFS out to look into, never to share
    if args.len() == 4 && args[1] == "--romfs-dump" {
        fn walk(title: &zakuro_fs::Title, fs: &zakuro_fs::romfs::RomFs, dir: &zakuro_fs::romfs::DirEntry, out: &Path) -> std::io::Result<usize> {
            std::fs::create_dir_all(out)?;
            let mut count = 0;
            for (_, file) in fs.files(dir) {
                let data = title.read_romfs(&file, 0, file.data_size as usize).unwrap_or_default();
                std::fs::write(out.join(&file.name), data)?;
                count += 1;
            }
            for (_, sub) in fs.subdirs(dir) {
                count += walk(title, fs, &sub, &out.join(&sub.name))?;
            }
            Ok(count)
        }
        let dump = |rom: &Path, out: &Path| -> Result<usize, String> {
            let title = zakuro_fs::Title::load(rom).map_err(|e| e.to_string())?;
            let fs = title.romfs.clone().ok_or("no romfs")?;
            let root = fs.root().map_err(|e| e.to_string())?;
            walk(&title, &fs, &root, out).map_err(|e| e.to_string())
        };
        std::process::exit(match dump(Path::new(&args[2]), Path::new(&args[3])) {
            Ok(count) => {
                println!("{count} files");
                0
            }
            Err(error) => {
                eprintln!("{error}");
                1
            }
        });
    }
    // --port-code <game> <update or -> <dir>: the game's code as C for the PS5 build (ps5/wsl/04-game-code.sh compiles it)
    if args.get(1).is_some_and(|arg| arg == "--port-code") && args.len() >= 5 {
        let update = (args[3] != "-").then(|| Path::new(args[3].as_str()));
        std::process::exit(match recompile::port_code(Path::new(args[2].as_str()), update, Path::new(args[4].as_str())) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("zakuro: {error}");
                1
            }
        });
    }
    // --recompile <game> [update] [--download-compiler], RecompLauncher's setup step
    if args.get(1).is_some_and(|arg| arg == "--recompile") {
        let download = args.iter().any(|arg| arg == "--download-compiler");
        let files: Vec<&String> = args[2..].iter().filter(|arg| !arg.starts_with("--")).collect();
        let Some(rom) = files.first() else {
            eprintln!("zakuro: --recompile needs the game's file");
            std::process::exit(2);
        };
        std::process::exit(match recompile::now(Path::new(rom.as_str()), files.get(1).map(|update| Path::new(update.as_str())), download) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("zakuro: recompiling failed, {error}");
                1
            }
        });
    }

    let options = match cli::parse() {
        Ok(options) => options,
        Err(message) => {
            eprintln!("zakuro: {message}");
            std::process::exit(2);
        }
    };
    let mut settings = Settings::load();
    // the console's own number, made the first time and kept, it tells this one apart from others over local wireless
    if settings.console_id == 0 {
        use std::hash::{BuildHasher, Hasher};
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        hasher.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_nanos()));
        settings.console_id = hasher.finish() | 1;
        settings.save();
    }

    let data_dir = options.data.clone().map(PathBuf::from).or_else(default_data_dir);
    if let Some(dir) = &data_dir {
        report::to_file(dir);
        bring_saves(dir);
    }

    let mut app = App {
        keyboard: Keyboard::new(settings.keys.clone()),
        gamepads: gamepad::Gamepads::new(settings.pad.clone()),
        scale: options.scale.unwrap_or(settings.scale).max(1),
        layout: settings.layout,
        orientation: settings.orientation,
        top_shape: settings.top_shape,
        options,
        active: settings.clone(),
        settings,
        linked,
        overlay,
        overlay_corner: None,
        library: Library::new(data_dir.clone()),
        data_dir,
        game: None,
        menus: {
            let mut menus = Menus::default();
            menus.slot = 1;
            menus
        },
        jobs: Vec::new(),
        waiting: Vec::new(),
        download_compiler: false,
        gui: None,
        backend: None,
        window: None,
        audio: None,
        mouse_down: false,
        speed: 1,
        fast_text: false,
        talking: false,
        finger: None,
        tilting_from: None,
        device_gyro: None,
        cursor: (0.0, 0.0),
        last_title_update: Instant::now(),
        next_frame: Instant::now(),
        skipped: 0,
        shown: 0,
        spent: Spent::default(),
        paused: false,
        fast_forward_key: false,
        fast_forwarding: false,
        focused: true,
        next_shown: Instant::now(),
        stop: false,
        camera: None,
        microphone: None,
        blowing: std::sync::Arc::default(),
        room_server: None,
        room: None,
        dlp_guest: None,
        dlp_own: None,
        wireless_reboot: None,
        maximized_before_full_screen: false,
        inset: false,
        smart: smart_layout::Smart::default(),
        smart_next: None,
        bottom_off: false,
        right_stick_down: None,
        pad_panel: pad_panel::PadPanel::default(),
        context: pad_panel::Context::default(),
        land_cheats: land::Cheats::default(),
        land_place: None,
        v_down: false,
        resize_after_full_screen: false,
    };

    if let Some(frames) = app.options.headless {
        app.start();
        if let Some(game) = &mut app.game {
            run_headless(&mut game.system, frames);
            if let Some(file) = app.options.state_save.clone() {
                // written beside it first, so a state cut short never replaces a whole one
                let partial = PathBuf::from(format!("{file}.new"));
                let saved = game.system.save_state().and_then(|bytes| {
                    std::fs::write(&partial, &bytes).and_then(|()| std::fs::rename(&partial, &file)).map_err(|error| error.to_string())
                });
                match saved {
                    Ok(()) => println!("zakuro: state saved"),
                    Err(error) => {
                        eprintln!("zakuro: state not saved, {error}");
                        std::process::exit(3);
                    }
                }
            }
        }
        return;
    }

    if let Some(folder) = app.settings.games.clone() {
        app.library.scan(&folder);
    }
    app.audio = if app.options.mute {
        None
    } else {
        audio::Audio::open(zakuro_core::AUDIO_SAMPLE_RATE).inspect_err(|error| log::warn!("no sound, {error}")).ok()
    };
    app.apply_volume();

    let event_loop = EventLoop::new().expect("create an event loop");
    event_loop.set_control_flow(ControlFlow::Poll);
    if let Err(error) = event_loop.run_app(&mut app) {
        eprintln!("zakuro: {error}");
    }
}

/// opens a folder in the system's file manager
fn show_folder(folder: &Path) {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    match std::process::Command::new(program).arg(folder).spawn() {
        // waited for so it leaves nothing behind when it closes (no zombies here)
        Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
        Err(error) => log::warn!("showing {}: {error}", folder.display()),
    }
}

/// the system's place for a program's data
fn default_data_dir() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    let dir = if cfg!(windows) {
        var("APPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|home| home.join("Library/Application Support"))
    } else {
        var("XDG_DATA_HOME").or_else(|| var("HOME").map(|home| home.join(".local/share")))
    };
    dir.map(|dir| dir.join("zakuro"))
}

/// how long ago a state was saved, like a person would say it
fn ago(time: std::time::SystemTime) -> String {
    let seconds = time.elapsed().map_or(0, |elapsed| elapsed.as_secs());
    match seconds {
        0..60 => "saved just now".into(),
        60..120 => "saved a minute ago".into(),
        120..3600 => format!("saved {} minutes ago", seconds / 60),
        3600..7200 => "saved an hour ago".into(),
        7200..86400 => format!("saved {} hours ago", seconds / 3600),
        86400..172800 => "saved yesterday".into(),
        _ => format!("saved {} days ago", seconds / 86400),
    }
}

/// saves Zakuro kept in the cwd b4 it had a place for them, copied there the first time, the old ones stay as they were
fn bring_saves(data: &Path) {
    let (old, new) = (Path::new("user"), data.join("user"));
    if new.exists() || !old.is_dir() {
        return;
    }
    // a copy cut short is left under another name, and tried again
    let partial = data.join("user.copying");
    let copied = std::fs::remove_dir_all(&partial)
        .or_else(|error| if error.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(error) })
        .and_then(|()| copy_dir(old, &partial))
        .and_then(|()| std::fs::rename(&partial, &new));
    match copied {
        Ok(()) => log::info!("copied the saves in ./user to {}, the old ones stay as they were", new.display()),
        Err(error) => log::warn!("could not copy the saves in ./user to {}, {error}", new.display()),
    }
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// builds a System w/ no title loaded and both screens filled w/ a solid color,
/// to check the presentation path (framebuffer config => guest memory => window) apart from any title's boot
/// logic, and that the GPU starts, a packed release gets tried w/ it
fn paint_test_pattern(config: Config) -> System {
    use zakuro_core::memory::{MemoryRegion, MemoryState, Permission};

    let mut system = System::new(config);
    if system.config.hardware_renderer {
        match system.gpu.enable_hardware_renderer(system.config.resolution, system.config.device.clone(), None) {
            Ok(name) => log::info!("the 3D draws on {name}"),
            Err(error) => log::warn!("the 3D can't draw on the GPU, {error}"),
        }
    }

    // ABGR in memory for format 0 (Rgba8), red = 00 00 00 FF?
    let paint = |system: &mut System, screen: Screen, rgba: [u8; 4]| {
        let width = screen.width();
        let height = screen.height();
        let stride = height * 4;
        let size = stride * width;

        let block = system
            .memory
            .phys
            .allocate(MemoryRegion::Base, size)
            .expect("allocate test pattern framebuffer");

        let vaddr = zakuro_core::services::gsp::physical_to_virtual(system, block.addr);
        system.memory.map(
            vaddr,
            block.addr,
            size,
            Permission::READ | Permission::WRITE,
            MemoryState::Shared,
        );

        let mut pixel = [0u8; 4];
        pixel[3] = rgba[0]; // r
        pixel[2] = rgba[1]; // g
        pixel[1] = rgba[2]; // b
        pixel[0] = rgba[3]; // a
        let mut data = Vec::with_capacity(size as usize);
        for _ in 0..(size / 4) {
            data.extend_from_slice(&pixel);
        }
        system.memory.write_physical(block.addr, &data);

        let index = match screen {
            Screen::Top => 0,
            Screen::Bottom => 1,
        };
        system.set_framebuffer(index, 0, block.addr, block.addr, stride, 0);
    };

    paint(&mut system, Screen::Top, [220, 40, 40, 255]); // red
    paint(&mut system, Screen::Bottom, [40, 90, 220, 255]); // blue
    system
}

fn run_headless(system: &mut System, frames: u64) {
    pad_panel::add_known(system);
    let mut spot: Option<Result<Vec<u8>, String>> = None;
    let mut exported = String::new();
    let start = Instant::now();
    let mut outcome = FrameOutcome::Completed;
    let mut ran = 0;
    // ZAKURO_DUMP=dir writes both screens as PNGs every ZAKURO_DUMP_EVERY frames (300), and the modules loaded
    let dump = std::env::var_os("ZAKURO_DUMP").map(PathBuf::from);
    let every: u64 = std::env::var("ZAKURO_DUMP_EVERY").ok().and_then(|n| n.parse().ok()).unwrap_or(300);
    if let Some(dir) = &dump {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut modules_before = String::new();
    let mut sensors_before = (0, 0);
    // ZAKURO_SMART=1 tells what the smart layout would show, and the dumps get a picture of it
    let smart_on = std::env::var_os("ZAKURO_SMART").is_some();
    let mut smart = smart_layout::Smart::default();
    let script = std::env::var_os("ZAKURO_SCRIPT").map(|path| headless_script(Path::new(&path))).unwrap_or_default();
    // ZAKURO_FAST_TEXT=1 presses A while people talk on the field, as the menu's fast text does
    let fast_text = std::env::var_os("ZAKURO_FAST_TEXT").is_some();
    let mut talking = false;
    for _ in 0..frames {
        let mut input = zakuro_core::services::hid::InputState::default();
        if fast_text {
            if ran % 3 == 0 {
                talking = smart_layout::talking(&system.read_screen(zakuro_common::Screen::Bottom));
            }
            let context = pad_panel::Context::of(system);
            if talking && context.gameplay && !context.battle && (ran + 1) % 8 < 2 {
                input.buttons |= zakuro_core::services::hid::PadState::A;
            }
        }
        for step in script.iter().filter(|step| ran >= step.0 && ran < step.0 + step.1) {
            input.buttons |= step.2;
            if step.3.is_some() {
                input.touch = step.3;
            }
            input.circle_x += step.4 .0;
            input.circle_y += step.4 .1;
            input.c_stick_x += step.5 .0;
            input.c_stick_y += step.5 .1;
        }
        system.set_input(input);
        outcome = system.run_frame();
        ran += 1;
        let context = pad_panel::Context::of(system);
        pad_panel::gate(system, context);
        // ZAKURO_EXPORTS=file writes every loaded module's exported symbols, when the modules change
        let names: String = system.cro.modules.iter().map(|module| module.name.as_str()).collect::<Vec<_>>().join(",");
        if names != exported {
            exported = names;
            if let Ok(file) = std::env::var("ZAKURO_EXPORTS") {
                use std::io::Write as _;
                if let Ok(mut out) = std::fs::OpenOptions::new().create(true).append(true).open(&file) {
                    let _ = writeln!(out, "# frame {ran}");
                    let mut all: Vec<(String, u32, String)> = Vec::new();
                    for module in &system.cro.modules {
                        all.extend(module.exports.iter().map(|(name, &addr)| (module.name.clone(), addr, name.clone())));
                    }
                    all.sort_by_key(|entry| entry.1);
                    for (module, addr, name) in all {
                        let _ = writeln!(out, "{addr:08X} {module} {name}");
                    }
                }
            }
        }
        // ZAKURO_MEMDUMP=frame:addr:len:file;... writes memory to files at given frames, a frame of 0 means every ZAKURO_DUMP_EVERY
        if let Ok(dumps) = std::env::var("ZAKURO_MEMDUMP") {
            for spec in dumps.split(';') {
                let parts: Vec<&str> = spec.split(':').collect();
                let [at, addr, len, file] = parts[..] else { continue };
                let (Ok(at), Ok(addr), Ok(len)) = (at.parse::<u64>(), u32::from_str_radix(addr, 16), u32::from_str_radix(len, 16)) else { continue };
                if at == ran || (at == 0 && ran % every == 0) {
                    let mut raw = vec![0u8; len as usize];
                    system.memory.read_bytes(addr, &mut raw);
                    let file = if at == 0 { file.replace("{}", &format!("{ran:06}")) } else { file.to_owned() };
                    let _ = std::fs::write(&file, &raw);
                }
            }
        }
        // ZAKURO_SAVE_STATE=frame:file saves a state, ZAKURO_LOAD_STATE=file starts from one at the first frame
        if let Some((at, file)) = std::env::var("ZAKURO_SAVE_STATE").ok().and_then(|v| {
            let (a, b) = v.split_once(':')?;
            Some((a.parse::<u64>().ok()?, b.to_owned()))
        }) {
            if ran == at {
                match system.save_state() {
                    Ok(bytes) => {
                        let _ = std::fs::write(&file, bytes);
                        println!("frame {ran}: state saved to {file}");
                    }
                    Err(error) => println!("frame {ran}: state not saved, {error}"),
                }
            }
        }
        if ran == 1 {
            if let Ok(file) = std::env::var("ZAKURO_LOAD_STATE") {
                match std::fs::read(&file).map_err(|e| e.to_string()).and_then(|bytes| system.load_state(&bytes).map_err(|e| e.to_string())) {
                    Ok(()) => println!("frame {ran}: state loaded from {file}"),
                    Err(error) => println!("frame {ran}: state not loaded, {error}"),
                }
            }
        }
        // ZAKURO_POKE=frame@addr>off:hexbytes;... writes bytes, addr chains like ZAKURO_PEEK's
        if let Ok(pokes) = std::env::var("ZAKURO_POKE") {
            for poke in pokes.split(';') {
                let Some((at, rest)) = poke.split_once('@') else { continue };
                let Some((chain, bytes)) = rest.split_once(':') else { continue };
                if at.parse::<u64>().ok() != Some(ran) {
                    continue;
                }
                let mut steps = chain.split('>');
                let Ok(mut addr) = u32::from_str_radix(steps.next().unwrap_or(""), 16) else { continue };
                for step in steps {
                    let mut word = [0u8; 4];
                    system.memory.read_bytes(addr, &mut word);
                    addr = u32::from_le_bytes(word).wrapping_add(u32::from_str_radix(step, 16).unwrap_or(0));
                }
                let data: Vec<u8> = (0..bytes.len() / 2).filter_map(|i| u8::from_str_radix(&bytes[i * 2..i * 2 + 2], 16).ok()).collect();
                system.memory.write_bytes(addr, &data);
                println!("frame {ran}: poked {} bytes at {addr:08X}", data.len());
            }
        }
        // ZAKURO_VCALL=frame:slot:arg:arg:arg calls a FieldSystem virtual function
        if let Ok(spec) = std::env::var("ZAKURO_VCALL") {
            let parts: Vec<u32> = spec.split(':').filter_map(|part| u32::from_str_radix(part.trim_start_matches("0x"), 16).ok()).collect();
            if parts.len() >= 2 && u64::from(parts[0]) == ran {
                println!("frame {ran}: field slot {} {:X?}: {:X?}", parts[1], &parts[2..], pad_panel::call_field(system, parts[1], &parts[2..]));
            }
        }
        // ZAKURO_SPOT=frame:index jumps to a test spot the way the menu does
        if let Some((at, index)) = std::env::var("ZAKURO_SPOT").ok().and_then(|v| {
            let (a, b) = v.split_once(':')?;
            Some((a.parse::<u64>().ok()?, b.parse::<usize>().ok()?))
        }) {
            if ran == at {
                let id = system.title.as_ref().map_or(0, |title| title.program_id());
                if let Some(spot) = pad_panel::test_spots(id).get(index) {
                    println!("frame {ran}: test spot {}: {:?}", spot.name, pad_panel::go(system, spot));
                }
            }
        }
        // ZAKURO_GIANT=frame:number starts a giant battle from the field
        if let Some((at, number)) = std::env::var("ZAKURO_GIANT").ok().and_then(|v| {
            let (a, b) = v.split_once(':')?;
            Some((a.parse::<u64>().ok()?, b.parse::<u32>().ok()?))
        }) {
            if ran == at {
                println!("frame {ran}: giant battle {number}: {:?}", pad_panel::start_giant_battle(system, number));
            }
        }
        // ZAKURO_SPOT_TEST=save,load saves a test spot at one frame and goes back to it at the other
        if let Some((save_at, load_at)) = std::env::var("ZAKURO_SPOT_TEST").ok().and_then(|test| {
            let (a, b) = test.split_once(',')?;
            Some((a.parse::<u64>().ok()?, b.parse::<u64>().ok()?))
        }) {
            if ran == save_at {
                spot = Some(system.save_state());
                println!("frame {ran}: spot saved at {} ({})", pad_panel::place(system), if spot.as_ref().is_some_and(Result::is_ok) { "ok" } else { "FAILED" });
            }
            if ran == load_at {
                match spot.take() {
                    Some(Ok(bytes)) => match system.load_state(&bytes) {
                        Ok(()) => println!("frame {ran}: went back to the spot, now at {}", pad_panel::place(system)),
                        Err(error) => println!("frame {ran}: going back FAILED, {error}"),
                    },
                    other => println!("frame {ran}: no spot to go back to {:?}", other.map(|r| r.map(|b| b.len()))),
                }
            }
        }
        let modules = system.cro.modules.iter().map(|module| module.name.as_str()).collect::<Vec<_>>().join(",");
        let sensors = (system.services.hid.accelerometer_users, system.services.hid.gyroscope_users);
        if sensors != sensors_before {
            println!("frame {ran}: motion sensors in use: accelerometer {}, gyroscope {}", sensors.0, sensors.1);
            sensors_before = sensors;
        }
        if modules != modules_before {
            println!("frame {ran}: modules [{modules}]");
            modules_before = modules;
        }
        if smart_on && ran % 6 == 0 {
            let names: Vec<&str> = modules_before.split(',').collect();
            let (top, bottom) = (system.read_screen(zakuro_common::Screen::Top), system.read_screen(zakuro_common::Screen::Bottom));
            let last = smart.shown.map(|view| view.name);
            let view = (!smart_layout::giant_loading(&names))
                .then(|| smart_layout::decide(&names, &top, &bottom, 240.0 * 16.0 / 9.0, false, false, std::env::var_os("ZAKURO_NARROW").is_none(), last));
            if let Some(view) = view.and_then(|view| smart.update(view)) {
                zakuro_gpu::widescreen::set_giant(view.layout == zakuro_gpu::ScreenLayout::Giant);
                println!("frame {ran}: smart layout: {}", view.name);
            }
        }
        if let (Some(dir), Some(view)) = (dump.as_ref().filter(|_| ran % every == 0 && smart_on), smart.shown) {
            // the top screen at 16:9 w/ the piece over it, like the window shows it
            let (top, bottom) = (system.read_screen(zakuro_common::Screen::Top), system.read_screen(zakuro_common::Screen::Bottom));
            let (width, height) = (427u32, 240u32);
            let mut shown = vec![0u8; (width * height * 4) as usize];
            for y in 0..height {
                for x in 0..width {
                    let (u, v) = ((x as f32 + 0.5) / width as f32, (y as f32 + 0.5) / height as f32);
                    let mut pixel = { let at = (((v * 240.0) as usize) * 400 + (u * 400.0) as usize) * 4; [top[at], top[at + 1], top[at + 2]] };
                    if let (zakuro_gpu::ScreenLayout::TopWithPiece, Some(piece)) = (view.layout, view.piece) {
                        let [tx, ty, tw, th] = piece.to;
                        if u >= tx && u < tx + tw && v >= ty && v < ty + th {
                            let (bu, bv) = (piece.from[0] + (u - tx) / tw * piece.from[2], piece.from[1] + (v - ty) / th * piece.from[3]);
                            let at = (((bv * 240.0) as usize).min(239) * 320 + ((bu * 320.0) as usize).min(319)) * 4;
                            pixel = [bottom[at], bottom[at + 1], bottom[at + 2]];
                        }
                    }
                    let at = ((y * width + x) * 4) as usize;
                    shown[at..at + 4].copy_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
                }
            }
            // the stacked and bottom-alone views as they are, the top over the bottom on a 16:9 picture
            let (shown, width, height) = match view.layout {
                zakuro_gpu::ScreenLayout::Stacked | zakuro_gpu::ScreenLayout::BottomOnly if view.orientation == Orientation::North => {
                    let stacked = view.layout == zakuro_gpu::ScreenLayout::Stacked;
                    let (width, height) = if stacked { (854u32, 480u32) } else { (427, 240) };
                    let mut shown = vec![0u8; (width * height * 4) as usize];
                    let mut put = |pixels: &[u8], w: u32, h: u32, left: u32, up: u32| {
                        for y in 0..h {
                            for x in 0..w {
                                let (from, to) = (((y * w + x) * 4) as usize, (((up + y) * width + left + x) * 4) as usize);
                                shown[to..to + 3].copy_from_slice(&pixels[from..from + 3]);
                                shown[to + 3] = 255;
                            }
                        }
                    };
                    if stacked {
                        put(&top, 400, 240, (width - 400) / 2, 0);
                        put(&bottom, 320, 240, (width - 320) / 2, 240);
                    } else {
                        put(&bottom, 320, 240, (width - 320) / 2, 0);
                    }
                    (shown, width, height)
                }
                _ => (shown, width, height),
            };
            let path = dir.join(format!("{ran:06}_view.png"));
            let _ = image::save_buffer(&path, &shown, width, height, image::ExtendedColorType::Rgba8);
        }
        // ZAKURO_PEEK=addr:bytes,... prints memory every ZAKURO_DUMP_EVERY frames
        if let Some(peek) = std::env::var("ZAKURO_PEEK").ok().filter(|_| ran % every == 0) {
            let mut line = format!("frame {ran}: peek");
            for spot in peek.split(',') {
                let (addr, len) = spot.split_once(':').unwrap_or((spot, "4"));
                // a>b>c follows pointers: the word at a, plus b, the word there, plus c
                let mut steps = addr.split('>');
                let Ok(mut at) = u32::from_str_radix(steps.next().unwrap_or("").trim_start_matches("0x"), 16) else { continue };
                for step in steps {
                    let mut word = [0u8; 4];
                    system.memory.read_bytes(at, &mut word);
                    at = u32::from_le_bytes(word).wrapping_add(u32::from_str_radix(step, 16).unwrap_or(0));
                }
                let (Ok(addr), Ok(len)) = (Ok::<u32, ()>(at), len.parse::<u32>()) else { continue };
                let mut raw = vec![0u8; len as usize];
                system.memory.read_bytes(addr, &mut raw);
                let bytes: Vec<String> = raw.iter().map(|byte| format!("{byte:02X}")).collect();
                line += &format!(" {addr:08X}=[{}]", bytes.join(" "));
            }
            println!("{line}");
        }
        if let Some(dir) = dump.as_ref().filter(|_| ran % every == 0) {
            for (screen, name) in [(zakuro_common::Screen::Top, "top"), (zakuro_common::Screen::Bottom, "bottom")] {
                let pixels = system.read_screen(screen);
                let path = dir.join(format!("{ran:06}_{name}.png"));
                if let Err(error) = image::save_buffer(&path, &pixels, screen.width(), screen.height(), image::ExtendedColorType::Rgba8) {
                    eprintln!("could not write {}, {error}", path.display());
                }
            }
        }
        if outcome != FrameOutcome::Completed {
            break;
        }
    }
    let elapsed = start.elapsed();
    println!("{outcome:?} after {ran} frames in {elapsed:.2?}");
    println!(
        "{:.1} MIPS, {}",
        system.cpu.cycles as f64 / elapsed.as_secs_f64() / 1e6,
        system.status_line()
    );
    if !system.fatal_errors.is_empty() {
        println!("fatal errors: {}", system.fatal_errors.join("; "));
    }
    for (thread, pc, hits) in system.hot_spots(10) {
        println!("  hot {thread:<8} 0x{pc:08X} {hits}");
    }
}

/// a headless run's inputs, a line each: <frame> <frames held> <what>, what being buttons joined by +
/// (A B X Y L R START SELECT UP DOWN LEFT RIGHT), "touch <x> <y>", "stick <x> <y>" or "cstick <x> <y>", # starts a comment
/// "repeat <every> <times>" after a line repeats it
fn headless_script(path: &Path) -> Vec<(u64, u64, zakuro_core::services::hid::PadState, Option<(u16, u16)>, (f32, f32), (f32, f32))> {
    use zakuro_core::services::hid::PadState;
    let text = std::fs::read_to_string(path).unwrap_or_else(|error| panic!("the script {} can't be read, {error}", path.display()));
    let mut steps = Vec::new();
    for line in text.lines() {
        let words: Vec<&str> = line.split('#').next().unwrap_or("").split_whitespace().collect();
        if words.is_empty() {
            continue;
        }
        if words[0] == "repeat" {
            let (every, times): (u64, u64) = (words[1].parse().unwrap(), words[2].parse().unwrap());
            let last = *steps.last().expect("repeat after a step");
            for n in 1..=times {
                let mut step: (u64, u64, PadState, Option<(u16, u16)>, (f32, f32), (f32, f32)) = last;
                step.0 += every * n;
                steps.push(step);
            }
            continue;
        }
        let (frame, held): (u64, u64) = (words[0].parse().expect("a frame"), words[1].parse().expect("frames held"));
        let mut step = (frame, held, PadState::empty(), None, (0.0, 0.0), (0.0, 0.0));
        match words[2] {
            "touch" => step.3 = Some((words[3].parse().unwrap(), words[4].parse().unwrap())),
            "stick" => step.4 = (words[3].parse().unwrap(), words[4].parse().unwrap()),
            "cstick" => step.5 = (words[3].parse().unwrap(), words[4].parse().unwrap()),
            buttons => {
                for button in buttons.split('+') {
                    step.2 |= PadState::from_name(&button.to_uppercase()).unwrap_or_else(|| panic!("no button {button}"));
                }
            }
        }
        steps.push(step);
    }
    steps
}

/// a game being played
struct Running {
    system: System,
    path: PathBuf,
    name: String,
    /// the inputs written down, ZAKURO_RECORD=file, for playing the run back
    recorder: Option<zakuro_core::replay::Recorder>,
    /// the inputs a recording wrote down, ZAKURO_REPLAY=file,
    /// played back in place of the keyboard's and the controllers', and the frames run
    replay: Option<zakuro_core::replay::Replay>,
    frame: u64,
    /// frames run since counting_since, for the frame rate
    frames: u32,
    counting_since: Instant,
    fps: f32,
}

impl Running {
    fn new(system: System, path: PathBuf, name: String) -> Running {
        Running {
            system,
            path,
            name,
            recorder: None,
            replay: None,
            frame: 0,
            frames: 0,
            counting_since: Instant::now(),
            fps: 0.0,
        }
    }

    fn count_frame(&mut self) {
        self.frames += 1;
        let elapsed = self.counting_since.elapsed();
        if elapsed >= Duration::from_millis(500) {
            self.fps = self.frames as f32 / elapsed.as_secs_f32();
            self.frames = 0;
            self.counting_since = Instant::now();
        }
    }
}

struct App {
    options: cli::Options,
    /// the settings as the user left them, those get saved
    settings: Settings,
    /// the settings in force, what the running game has of its own over the general ones, which is all there is w/o a game
    active: Settings,
    /// the computer's own gyroscope, opened the first time a game wants it
    device_gyro: Option<device_gyro::DeviceGyro>,
    linked: Option<Linked>,
    /// what the program built on Zakuro shows over the game, and the line it keeps in the corner now
    overlay: Option<Box<dyn GameOverlay>>,
    overlay_corner: Option<String>,
    data_dir: Option<PathBuf>,
    game: Option<Running>,
    library: Library,
    menus: Menus,
    jobs: Vec<Job>,
    /// the games waiting for their turn to recompile, the next one first
    waiting: Vec<Wanted>,
    /// the player said yes to downloading a compiler for the next recompile
    download_compiler: bool,
    gui: Option<Gui>,
    // backend must be declared (and so dropped) b4 window, Rust drops struct fields in declaration order,
    // and the GL surface's Drop calls eglDestroySurface,
    // which on Wayland does a protocol round trip against the window's wl_surface
    backend: Option<Backend>,
    window: Option<Window>,
    keyboard: Keyboard,
    gamepads: gamepad::Gamepads,
    audio: Option<audio::Audio>,
    /// the window's size, times the console's
    scale: u32,
    /// how the screens are arranged
    layout: Screens,
    orientation: Orientation,
    /// how wide the top screen shows
    top_shape: settings::TopShape,
    /// the left button is down, and where the pointer is, in window pixels
    mouse_down: bool,
    /// the game's speed picked in the controller's menu, 1, 2 or 4 times
    speed: u32,
    /// presses A for the player and hurries along while people talk on the field
    fast_text: bool,
    /// someone talking, as the bottom screen last looked
    talking: bool,
    /// the finger touching the screen, a touch screen's own id for it
    finger: Option<u64>,
    /// where the pointer was when the right button went down, it tilts the console while held
    tilting_from: Option<(f32, f32)>,
    cursor: (f32, f32),
    last_title_update: Instant,
    /// when the next frame is due
    /// frames run to a schedule instead of one after another,
    /// so a slow one gets made up by the ones after it and the sound (made as the console runs) keeps up
    next_frame: Instant,
    /// frames in a row not shown while catching up
    skipped: u32,
    /// frames shown since the title was last updated
    shown: u32,
    /// how long emulating and showing frames took since the title was last updated, for the frame rate's log
    spent: Spent,
    /// stopped w/ F1, w/o the menu
    paused: bool,
    /// Tab is held down, for fast forward
    fast_forward_key: bool,
    /// whether the window is in front, for --focus-pad
    focused: bool,
    /// the game runs as fast as it can, its sound left out
    fast_forwarding: bool,
    /// when fast forward shows its next frame, on a grid at the console's frame rate
    next_shown: Instant,
    stop: bool,
    /// what the running game's cameras were given to see, to give them another only when the settings change it
    camera: Option<(CameraSource, Option<PathBuf>)>,
    /// what the running game's mic was given to hear, same way
    microphone: Option<MicrophoneSource>,
    /// set while the blowing key is held, the mic hears it
    blowing: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// the room this program holds open, and the one it's in
    room_server: Option<zakuro_core::room::Server>,
    room: Option<zakuro_core::room::Connection>,
    /// Download Play as a guest, while in a room w/ no game running
    dlp_guest: Option<zakuro_core::download_play::Guest>,
    /// the player's own copy of the child joined for, played instead of one sent
    dlp_own: Option<PathBuf>,
    /// the network the next game joins as it starts, the host's of a Download Play child
    wireless_reboot: Option<[u8; 16]>,
    /// the window was maximized when it went full screen, leaving full screen brings that back
    maximized_before_full_screen: bool,
    /// the bottom screen shown small over the top one's corner, the right stick's click turning it on and off
    inset: bool,
    /// the smart layout's view, and one to put to use after the frame
    smart: smart_layout::Smart,
    smart_next: Option<smart_layout::View>,
    /// the smart layout's bottom screen turned off, by holding the right stick in, and when it went down
    bottom_off: bool,
    right_stick_down: Option<Instant>,
    /// the controller's menu, X held opens it: cheats, and test spots
    pad_panel: pad_panel::PadPanel,
    /// what the game's doing, by its modules, updated every few frames
    context: pad_panel::Context,
    /// Super Mario 3D Land's: its cheats, and where it is, by its bottom screen
    land_cheats: land::Cheats,
    land_place: Option<land::Place>,
    /// V is held
    v_down: bool,
    /// the layout or the scale changed while the window was full screen, which kept its size,
    /// so leaving full screen fits the window to them
    resize_after_full_screen: bool,
}

/// how long each step of the loop took, its mean and its longest
#[derive(Default)]
struct Spent {
    emulating: Times,
    showing: Times,
}

#[derive(Default)]
struct Times {
    total: Duration,
    longest: Duration,
    count: u32,
}

impl Times {
    fn add(&mut self, time: Duration) {
        self.total += time;
        self.longest = self.longest.max(time);
        self.count += 1;
    }
}

impl std::fmt::Display for Times {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mean = self.total.as_secs_f64() * 1e3 / self.count.max(1) as f64;
        write!(f, "{mean:.1} ms, at most {:.1}", self.longest.as_secs_f64() * 1e3)
    }
}

/// one 3DS frame, about 16.71 ms
const FRAME_TIME: Duration =
    Duration::from_nanos(zakuro_core::CYCLES_PER_FRAME * 1_000_000_000 / zakuro_core::kernel::thread::CPU_CLOCK_HZ);
/// how far behind the schedule may fall b4 it starts over instead of running fast to catch up, after a pause say
const CATCH_UP_LIMIT: Duration = Duration::from_millis(200);
/// frames that may go unshown in a row while catching up
const MAX_SKIPPED: u32 = 4;

/// does a frame go unshown, the game running behind the schedule w/ a presenter that waits for the display,
/// and fewer than MAX_SKIPPED unshown b4 it
fn skips_showing(playing: bool, behind: bool, waits: bool, skipped: u32) -> bool {
    playing && behind && waits && skipped < MAX_SKIPPED
}

/// what the player is told when the 3D can't be drawn on the GPU
const GPU_FALLBACK: &str = "The 3D can't be drawn on the GPU, as Vulkan isn't working on this computer, so it's drawn in software. \
Games run much slower that way, and texture packs are left out. Updating the graphics driver usually fixes it; the log says \
what went wrong. To draw in software without this message, turn off \"Draw the 3D on the GPU\" in Settings, Graphics.";

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let size = self.window_size();
        let mut attributes = Window::default_attributes().with_title("Zakuro").with_inner_size(size);
        if let Some((x, y)) = self.options.at {
            attributes = attributes.with_position(winit::dpi::PhysicalPosition::new(x, y));
        }
        let renderer = self.options.renderer.unwrap_or(match self.settings.renderer {
            Renderer::Vulkan => RendererKind::Vulkan,
            Renderer::OpenGl => RendererKind::OpenGl,
        });

        let backend = Backend::create(event_loop, attributes.clone(), renderer).or_else(|error| {
            if renderer != RendererKind::Vulkan {
                return Err(error);
            }
            // a machine w/o a working Vulkan driver still gets a window
            log::warn!("could not start the Vulkan backend, {error}, presenting with OpenGL instead");
            Backend::create(event_loop, attributes, RendererKind::OpenGl)
        });
        match backend {
            Ok((window, mut backend)) => {
                log::info!("presenting with the {} backend", backend.name());
                backend.set_layout(self.screens());
                backend.set_orientation(self.orientation.screen_orientation());
                backend.set_top_width(self.active.top_shape.width());
                backend.set_scaling(self.active.filter.screens(), self.active.integer_scale);
                backend.set_stereo(self.active.stereo());
                self.gui = Some(Gui::new(&window));
                self.window = Some(window);
                self.backend = Some(backend);
                if self.options.fullscreen {
                    self.toggle_fullscreen();
                }
                // the game the command line names starts on the device the presenter may lend the renderer, once there's one
                self.start();
            }
            Err(error) => {
                eprintln!("zakuro: could not start the {renderer:?} backend: {error}");
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        // Tab is fast forward while a game runs, not a key for moving the UI's focus around
        let (tab, repeat) = match &event {
            WindowEvent::KeyboardInput { event, .. } => (event.physical_key == PhysicalKey::Code(KeyCode::Tab), event.repeat),
            _ => (false, false),
        };
        let in_game = self.game.as_ref().is_some_and(|game| game.system.keyboard_request().is_none())
            && !self.menus.over_game();
        // a Tab held down keeps repeating over a message too
        let withheld = tab && (in_game || (repeat && self.game.is_some()));
        let consumed = match (&mut self.gui, &self.window) {
            (Some(gui), Some(window)) if !withheld => gui.event(window, &event),
            _ => false,
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            // keys let go while another window has the keyboard never come
            WindowEvent::Focused(true) => self.focused = true,
            WindowEvent::Focused(false) => {
                self.focused = false;
                self.fast_forward_key = false;
                self.blow(false);
                self.keyboard.release();
            }
            WindowEvent::Resized(size) => {
                if let Some(backend) = &mut self.backend {
                    backend.resize(size.width, size.height);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => self.key(event, consumed),
            WindowEvent::MouseInput { state, button, .. } => {
                if button == MouseButton::Left {
                    self.mouse_down = state == ElementState::Pressed && !self.pointer_taken(consumed);
                    self.touch();
                }
                if button == MouseButton::Right {
                    let pressed = state == ElementState::Pressed && !self.pointer_taken(consumed);
                    self.tilting_from = pressed.then_some(self.cursor);
                    self.tilt();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = (position.x as f32, position.y as f32);
                self.touch();
                self.tilt();
            }
            // a finger on a touch screen touches the bottom screen like the left button does, the first finger down counts
            WindowEvent::Touch(Touch { phase, location, id, .. }) => {
                let position = (location.x as f32, location.y as f32);
                match phase {
                    TouchPhase::Started if self.finger.is_none() => {
                        self.finger = Some(id);
                        self.cursor = position;
                        self.mouse_down = !self.pointer_taken(consumed);
                        self.touch();
                    }
                    TouchPhase::Moved if self.finger == Some(id) => {
                        self.cursor = position;
                        self.touch();
                    }
                    TouchPhase::Ended | TouchPhase::Cancelled if self.finger == Some(id) => {
                        self.finger = None;
                        self.cursor = position;
                        self.mouse_down = false;
                        self.touch();
                    }
                    _ => {}
                }
            }
            WindowEvent::RedrawRequested => self.step(event_loop),
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

impl App {
    /// the id of the running game, none w/o one or w/ the test pattern
    fn program_id(&self) -> Option<u64> {
        Some(self.game.as_ref()?.system.title.as_ref()?.program_id())
    }

    /// the console's settings for a game, from the command line and the settings it plays w/
    fn config(&self, settings: &Settings) -> Config {
        let interpret = self.options.interpreter || !settings.recompiled;
        Config {
            new3ds: self.options.new3ds,
            data_dir: self.data_dir.clone(),
            language: settings.language.code(),
            recompiled: self.options.recompiled.clone().filter(|_| !interpret).map(Into::into),
            linked: self.linked.filter(|_| !interpret),
            find_recompiled: !interpret,
            hardware_renderer: self.options.hardware_rasterizer.unwrap_or(settings.hardware_rasterizer),
            texture_packs: settings.texture_packs,
            moons: settings.switches.on("odyssey_moons") && settings.odyssey_moves == 2,
            enemies: settings.switches.enemies(),
            bosses: settings.odyssey_files.clone().filter(|_| settings.switches.on("new_bosses") && settings.odyssey_moves == 2),
            lines: settings.odyssey_files.clone().filter(|_| settings.switches.on("power_lines") && settings.odyssey_moves == 2),
            zippers: settings.odyssey_files.clone().filter(|_| settings.switches.on("zippers") && settings.odyssey_moves == 2),
            old_school: settings.odyssey_files.clone().filter(|_| settings.switches.on("old_school") && settings.odyssey_moves == 2),
            kingdoms: settings.odyssey_files.clone().filter(|_| settings.switches.on("odyssey_kingdoms") && settings.switches.on("odyssey_moons") && settings.odyssey_moves == 2),
            interpolate: settings.frame_interpolation,
            enhancements: settings
                .enhancements
                .iter()
                .filter_map(|(id, names)| Some((u64::from_str_radix(id, 16).ok()?, names.clone())))
                .collect(),
            resolution: settings.resolution,
            device: self.backend.as_ref().and_then(Backend::shared_device),
            username: self.nickname(),
            console_id: settings.console_id,
            slider_3d: settings.slider_3d(),
            ..Config::default()
        }
    }

    /// starts what the command line asks for, the test pattern or a game
    fn start(&mut self) {
        if self.options.test_pattern {
            // the test pattern has no CPU program to run, paused keeps just presenting what's there
            let system = paint_test_pattern(self.config(&self.settings));
            self.game = Some(Running::new(system, PathBuf::new(), "test pattern".to_owned()));
            self.paused = true;
        } else if let Some(rom) = self.options.rom.clone() {
            if let Err(error) = self.play(Path::new(&rom)) {
                eprintln!("zakuro: {error}");
                std::process::exit(1);
            }
            if let (Some(file), Some(game)) = (self.options.state_load.clone(), &mut self.game) {
                // a state that doesn't load leaves the game booting as usual
                match std::fs::read(&file).map_err(|error| error.to_string()).and_then(|bytes| game.system.load_state(&bytes)) {
                    Ok(()) => println!("zakuro: state loaded"),
                    Err(error) => println!("zakuro: state not loaded, {error}"),
                }
            }
        }
        if self.options.profile {
            if let Some(game) = &mut self.game {
                game.system.enable_profiler();
            }
        }
    }

    /// starts the game at path in place of any other, w/ what it has of its own in the settings
    fn play(&mut self, path: &Path) -> Result<(), String> {
        // the old game and what it holds on the GPU go first, its sound too, and the overlay's line about it
        self.game = None;
        self.overlay_corner = None;
        if let Some(audio) = &self.audio {
            audio.clear();
        }
        // a Download Play guest goes with the game
        self.dlp_guest = None;
        // one from the command line isn't in the library (or not yet),
        // and a Download Play child listed apart from its game is there w/ no id
        let known = self.library.games.iter().find(|game| game.path == path && game.problem.is_none()).map(|game| game.program_id);
        let program_id = known.or_else(|| Some(zakuro_fs::Title::load(path).ok()?.program_id()));
        self.active = self.settings.for_game(program_id);
        self.apply_widescreen();
        // the smart layout starts over w/ each game
        self.smart = smart_layout::Smart::default();
        self.smart_next = None;
        self.pad_panel = pad_panel::PadPanel::default();
        self.context = pad_panel::Context::default();
        self.land_cheats = land::Cheats::default();
        self.land_place = None;
        zakuro_gpu::set_bottom_piece(None);
        zakuro_gpu::set_backdrop(false);
        zakuro_gpu::widescreen::set_giant(false);
        let started = self.start_game(path);
        if started.is_err() {
            self.active = self.settings.clone();
            self.apply_widescreen();
        }
        self.apply_layout();
        started
    }

    /// loads the game at path, the settings in force are for it
    fn start_game(&mut self, path: &Path) -> Result<(), String> {
        let mut config = self.config(&self.active);
        config.wireless_reboot = self.wireless_reboot.take();
        // the update, DLC and Download Play child found w/ the game in the library
        if let Some(game) = self.library.games.iter().find(|game| game.path == path) {
            config.update = game.update.as_ref().map(|update| update.path.clone());
            config.dlc = game.dlc.iter().map(|dlc| dlc.path.clone()).collect();
            config.dlp_child = game.dlp_child.as_ref().map(|child| child.path.clone());
        } else if let Some((update, dlc, dlp_child)) = library::addons_beside(path) {
            // one from the command line starts b4 the library's scan is in, or isn't in its folder, what's next to it goes w/ it
            config.update = update.map(|update| update.path);
            config.dlc = dlc.into_iter().map(|dlc| dlc.path).collect();
            config.dlp_child = dlp_child.map(|child| child.path);
        }
        // an update named on the command line, wherever it is
        if let Some(update) = &self.options.update {
            config.update = Some(PathBuf::from(update));
        }
        // a recording starts the clock at a known time, for playing it back
        let record = std::env::var_os("ZAKURO_RECORD").map(PathBuf::from);
        let clock = zakuro_core::memory::config::host_clock();
        if record.is_some() {
            config.clock = Some(clock);
        }
        // and plays back from the clock it was made at
        let replay = match std::env::var_os("ZAKURO_REPLAY").map(PathBuf::from) {
            Some(file) => {
                let replay = zakuro_core::replay::Replay::open(&file).map_err(|error| format!("could not read {}, {error}", file.display()))?;
                log::info!("playing back the inputs in {}", file.display());
                config.clock = Some(replay.clock());
                Some(replay)
            }
            None => None,
        };
        let system = loader::load(path, config).map_err(|error| format!("could not open {}, {error}", path.display()))?;
        let outdated = system.recompiled.as_ref().is_some_and(|code| code.outdated());
        // the settings ask for the 3D on the GPU but Vulkan didn't start, only the log said so while the game ran slow
        let in_software = system.config.hardware_renderer && !system.gpu.draws_on_gpu();
        let name = self
            .library
            .games
            .iter()
            .find(|game| game.path == path)
            .map(|game| game.name.clone())
            .or_else(|| Some(library::Smdh::parse(system.title.as_ref()?.exefs_file("icon")?)?.name).filter(|name| !name.is_empty()))
            .or_else(|| path.file_stem().map(|stem| stem.to_string_lossy().into_owned()))
            .unwrap_or_default();
        let mut system = system;
        pad_panel::add_known(&mut system);
        let mut game = Running::new(system, path.to_owned(), name);
        game.replay = replay;
        if let Some(record) = record {
            match zakuro_core::replay::Recorder::create(&record, clock) {
                Ok(recorder) => {
                    log::info!("recording the inputs to {}", record.display());
                    game.recorder = Some(recorder);
                }
                Err(error) => log::warn!("could not record to {}, {error}", record.display()),
            }
        }
        // both can be true, and the GPU's is what explains a slow game
        let notes: Vec<String> = [
            in_software.then(|| GPU_FALLBACK.to_owned()),
            outdated.then(|| {
                format!(
                    "{} was recompiled by an older version of Zakuro. Recompile it again from the library to get the newest improvements.",
                    game.name
                )
            }),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !notes.is_empty() {
            self.menus.message = Some(notes.join("\n\n"));
        }
        self.game = Some(game);
        // the new game's cameras see what the settings say, and it plays in the room the player's in
        self.camera = None;
        self.apply_camera();
        self.apply_odyssey();
        self.microphone = None;
        self.apply_microphone();
        self.link_room();
        // nothing left open holds the game back
        self.menus.menu_open = false;
        self.menus.settings_open = false;
        self.menus.game_settings = None;
        self.keyboard.release();
        self.paused = false;
        self.next_frame = Instant::now();
        Ok(())
    }

    fn back_to_library(&mut self) {
        self.game = None;
        self.overlay_corner = None;
        if let Some(room) = &self.room {
            room.playing("");
        }
        if let Some(audio) = &self.audio {
            audio.clear();
        }
        self.menus.menu_open = false;
        self.keyboard.release();
        // what the game had of its own goes w/ it
        self.active = self.settings.clone();
        self.apply_widescreen();
        self.apply_layout();
    }

    /// arranges the screens another way, for the running game alone when it has an arrangement of its own
    fn set_layout(&mut self, layout: Screens) {
        let own = self.program_id().and_then(|id| self.settings.per_game.get_mut(&settings::game_key(id)));
        match own.filter(|own| own.layout.is_some()) {
            Some(own) => own.layout = Some(layout),
            None => self.settings.layout = layout,
        }
        self.settings.save();
        self.active = self.settings.for_game(self.program_id());
        self.apply_widescreen();
        self.apply_layout();
    }

    fn key(&mut self, event: KeyEvent, consumed: bool) {
        let pressed = event.state == ElementState::Pressed;
        let PhysicalKey::Code(code) = event.physical_key else { return };
        // Escape leaves a controller binding waiting for a button as it was
        if pressed && code == KeyCode::Escape && self.menus.rebinding_pad.take().is_some() {
            return;
        }
        // a binding waiting for a key takes it, Escape leaves it as it was
        if let (true, Some(index)) = (pressed, self.menus.rebinding) {
            self.menus.rebinding = None;
            if code != KeyCode::Escape {
                if let Some((_, key)) = self.settings.keys.all_mut().into_iter().nth(index) {
                    *key = code;
                }
                self.apply_settings();
            }
            return;
        }
        if code == KeyCode::Tab && !event.repeat && !self.settings.keys.binds(KeyCode::Tab) {
            // fast forward while it's held
            self.fast_forward_key = pressed && self.game.is_some();
        }
        // the controller's menu from the keyboard: F2 opens it, arrows move and change, Enter picks, Q and E change tabs, Esc or F2 closes
        if self.pad_panel.open && self.menus.rebinding_pad.is_none() {
            let button = match code {
                KeyCode::ArrowUp => Some(gilrs::Button::DPadUp),
                KeyCode::ArrowDown => Some(gilrs::Button::DPadDown),
                KeyCode::ArrowLeft => Some(gilrs::Button::DPadLeft),
                KeyCode::ArrowRight => Some(gilrs::Button::DPadRight),
                KeyCode::Enter | KeyCode::Space => Some(gilrs::Button::South),
                KeyCode::KeyQ | KeyCode::PageUp => Some(gilrs::Button::LeftTrigger),
                KeyCode::KeyE | KeyCode::PageDown => Some(gilrs::Button::RightTrigger),
                KeyCode::Escape | KeyCode::Backspace | KeyCode::F2 => Some(gilrs::Button::East),
                _ => None,
            };
            if let Some(button) = button {
                if pressed {
                    let rows = self.panel_rows(self.pad_panel.tab).len();
                    if let Some(press) = self.pad_panel.button(button, rows) {
                        self.panel_press(press);
                    }
                }
                return;
            }
        }
        if pressed && !event.repeat && code == KeyCode::F2 && self.land() && !self.menus.over_game() && !self.settings.keys.binds(KeyCode::F2) {
            self.pad_panel.show();
            self.keyboard.release();
            return;
        }
        if pressed && !event.repeat {
            match code {
                KeyCode::Escape if self.game.is_some() => {
                    self.menus.menu_open = !self.menus.menu_open;
                    self.keyboard.release();
                    return;
                }
                KeyCode::F1 => {
                    self.paused = !self.paused;
                    log::info!("{}", if self.paused { "paused" } else { "resumed" });
                }
                KeyCode::F9 => self.set_layout(self.active.layout.next()),
                KeyCode::F10 if self.active.layout.other_screen() != self.active.layout => self.set_layout(self.active.layout.other_screen()),
                KeyCode::F11 => self.toggle_fullscreen(),
                KeyCode::F5 if self.game.is_some() => self.save_state(),
                KeyCode::F8 if self.game.is_some() => self.load_state(),
                KeyCode::F7 if self.game.is_some() => {
                    let name = zakuro_core::services::hid::cycle_gyroscope_signs();
                    log::info!("{name}");
                }
                _ => {}
            }
        }
        let to_game = self.game.is_some()
            && !self.menus.over_game()
            && !consumed
            && !self.gui.as_ref().is_some_and(Gui::wants_keyboard);
        // blowing into the mic while M is held
        if code == KeyCode::KeyM && !event.repeat && !self.settings.keys.binds(KeyCode::KeyM) && (to_game || !pressed) {
            self.blow(pressed);
        }
        // letting go always gets thru, so no button stays held
        if to_game || !pressed {
            // Super Mario 3D Land through Mario's eyes, unless the player gave the key to something else
            if code == KeyCode::KeyV {
                self.v_down = pressed && !self.settings.keys.binds(KeyCode::KeyV);
            }
            self.keyboard.key(event.physical_key, pressed);
        }
    }

    /// takes in the controllers' buttons, a binding waiting for one takes it, and Home opens and closes the menu over the game
    fn poll_gamepads(&mut self) {
        // the smart layout's right stick: a click shows both screens, holding it in half a second turns the bottom one off or on
        if let Some(down) = self.right_stick_down {
            let held = self.gamepads.holding(gilrs::Button::RightThumb);
            if held && down.elapsed() >= Duration::from_millis(500) {
                self.right_stick_down = None;
                self.bottom_off = !self.bottom_off;
                self.menus.toast = Some((format!("Bottom screen {}", if self.bottom_off { "off" } else { "on" }), Instant::now()));
                log::info!("the smart layout's bottom screen is {}", if self.bottom_off { "off" } else { "on" });
            } else if !held {
                self.right_stick_down = None;
                self.inset = !self.inset;
                self.menus.toast = Some((if self.inset { "Both screens" } else { "Screens follow the game" }.to_owned(), Instant::now()));
            }
        }
        // X held half a second opens the controller's menu, during gameplay
        if let Some(down) = self.pad_panel.x_down {
            if !self.gamepads.holding(if self.land() { gilrs::Button::Select } else { gilrs::Button::West }) {
                self.pad_panel.x_down = None;
            } else if down.elapsed() >= pad_panel::HOLD {
                self.pad_panel.x_down = None;
                if self.context.gameplay || self.land() {
                    self.pad_panel.show();
                    self.keyboard.release();
                } else {
                    self.menus.toast = Some(("Cheats open during gameplay".to_owned(), Instant::now()));
                }
            }
        }
        for button in self.gamepads.poll() {
            if self.pad_panel.open && self.menus.rebinding_pad.is_none() && button != gilrs::Button::Mode {
                let rows = self.panel_rows(self.pad_panel.tab).len();
                if let Some(press) = self.pad_panel.button(button, rows) {
                    self.panel_press(press);
                }
                continue;
            }
            // Super Mario 3D Land runs w/ X held, there it's Back
            if button == (if self.land() { gilrs::Button::Select } else { gilrs::Button::West }) && self.game.is_some() && !self.menus.over_game() {
                // a tap goes to the game like always, held it opens the menu
                self.pad_panel.x_down = Some(Instant::now());
            }
            if let Some(index) = self.menus.rebinding_pad.take() {
                if let Some((_, bound)) = self.settings.pad.all_mut().into_iter().nth(index) {
                    *bound = button;
                }
                self.apply_settings();
            } else if button == gilrs::Button::RightThumb && self.game.is_some() && self.active.smart_layout {
                // a click or a hold, told apart when it's let go or held long enough
                self.right_stick_down = Some(Instant::now());
            } else if button == gilrs::Button::RightThumb && self.game.is_some() && self.layout == Screens::TopOnly {
                self.inset = !self.inset;
                log::info!("the bottom screen's corner picture is {}", if self.inset { "on" } else { "off" });
                let screens = self.screens();
                if let Some(backend) = &mut self.backend {
                    backend.set_layout(screens);
                }
            } else if button == gilrs::Button::Mode && self.game.is_some() {
                self.menus.menu_open = !self.menus.menu_open;
                self.keyboard.release();
            }
        }
    }

    /// how the screens are arranged now, the top screen alone getting the bottom one in its corner when that's on
    fn screens(&self) -> zakuro_gpu::ScreenLayout {
        if let Some(view) = self.view() {
            view.layout
        } else if self.inset && self.layout == Screens::TopOnly {
            zakuro_gpu::ScreenLayout::TopWithInset
        } else {
            self.layout.screens()
        }
    }

    /// is the pointer busy w/ something other than the game
    fn pointer_taken(&self, consumed: bool) -> bool {
        consumed || self.game.is_none() || self.menus.menu_open || self.gui.as_ref().is_some_and(Gui::wants_pointer)
    }

    /// touches the bottom screen while the button is down over it
    fn touch(&mut self) {
        let Some(window) = &self.window else { return };
        let size = window.inner_size();
        let orientation = self.shown_orientation();
        let (_, bottom) = layout(size.width, size.height, self.screens(), orientation.screen_orientation(), self.shown_top_width(), self.active.integer_scale);
        // a piece of the bottom screen touches where it came from
        let piece = (self.screens() == zakuro_gpu::ScreenLayout::TopWithPiece).then(zakuro_gpu::bottom_piece).flatten();
        // w/ the top screen alone there's nothing to touch
        let Some(bottom) = bottom else {
            self.keyboard.touch(None);
            return;
        };
        let x = self.cursor.0 - bottom.x;
        let y = self.cursor.1 - bottom.y;
        let inside = x >= 0.0 && y >= 0.0 && x < bottom.width && y < bottom.height;
        self.keyboard.touch((self.mouse_down && inside).then(|| {
            let (u, v) = (x / bottom.width, y / bottom.height);
            let (u, v) = match orientation {
                Orientation::North => (u, v),
                Orientation::East => (v, 1.0 - u),
                Orientation::South => (1.0 - u, 1.0 - v),
                Orientation::West => (1.0 - v, u),
            };
            // a wide giant battle's half shows more than the bottom screen, a touch past its edge is at the edge
            let (u, v) = if self.screens() == zakuro_gpu::ScreenLayout::Giant {
                let [x, y, width, height] = zakuro_gpu::widescreen::GIANT_BOTTOM;
                (((u - x) / width).clamp(0.0, 1.0), ((v - y) / height).clamp(0.0, 1.0))
            } else {
                (u, v)
            };
            let (u, v) = match piece {
                Some(piece) => (piece.from[0] + u * piece.from[2], piece.from[1] + v * piece.from[3]),
                None => (u, v),
            };
            (((u * 320.0) as u16).min(319), ((v * 240.0) as u16).min(239))
        }));
    }

    /// tilts the console while the right button's held, toward where the pointer went and by how far,
    /// like Citra's motion emulation, which titles were tried w/, letting go stands it upright again
    fn tilt(&mut self) {
        // radians a pixel, and the furthest it goes, a quarter turn
        const PER_PIXEL: f32 = 0.01;
        let tilt = match (self.tilting_from, &self.window) {
            (Some((x, y)), Some(window)) => {
                let scale = window.scale_factor() as f32;
                let (dx, dy) = ((self.cursor.0 - x) / scale, (self.cursor.1 - y) / scale);
                let distance = dx.hypot(dy);
                let angle = (distance * PER_PIXEL).min(std::f32::consts::FRAC_PI_2);
                if distance > 0.0 { [dx / distance * angle, dy / distance * angle] } else { [0.0; 2] }
            }
            _ => [0.0; 2],
        };
        self.keyboard.tilt(tilt);
    }

    fn toggle_fullscreen(&mut self) {
        if let Some(window) = &self.window {
            let full = window.fullscreen().is_some();
            if !full {
                self.maximized_before_full_screen = window.is_maximized();
                self.resize_after_full_screen = false;
            }
            window.set_fullscreen((!full).then_some(Fullscreen::Borderless(None)));
            // the layout may have changed meanwhile, full screen kept the window's size thru it
            // a window maximized b4 comes back maximized, resizing it would take it out of that
            if full && self.resize_after_full_screen && !self.maximized_before_full_screen {
                let _ = window.request_inner_size(self.window_size());
            }
        }
    }

    fn apply_volume(&self) {
        if let Some(audio) = &self.audio {
            audio.set_volume(if self.settings.mute { 0.0 } else { self.settings.volume });
        }
    }

    /// saves the settings and puts to use what can change right away
    fn apply_settings(&mut self) {
        self.settings.save();
        self.active = self.settings.for_game(self.program_id());
        self.apply_widescreen();
        if let Some(game) = &mut self.game {
            if game.system.gpu.interpolates() != self.active.frame_interpolation {
                let on = game.system.set_interpolation(self.active.frame_interpolation);
                log::info!("frame interpolation {}", if on { "on" } else { "off" });
            }
            // games read the 3D slider every frame
            let slider = self.active.slider_3d();
            if game.system.config.slider_3d != slider {
                game.system.set_slider_3d(slider);
            }
        }
        self.apply_odyssey();
        self.apply_camera();
        self.apply_microphone();
        self.keyboard.set_keys(self.settings.keys.clone());
        self.gamepads.set_buttons(self.settings.pad.clone());
        self.apply_volume();
        self.apply_layout();
    }

    /// whether the game running is one of Super Mario 3D Land's
    fn land(&self) -> bool {
        self.game.as_ref().is_some_and(|game| zakuro_core::odyssey::fits(&game.system))
    }

    fn choose_odyssey_files(&mut self) {
        let picked = rfd::FileDialog::new().set_title("The folder with your Super Mario Odyssey files (romfs or ObjectData)").pick_folder();
        if let Some(folder) = picked {
            self.settings.odyssey_files = Some(folder);
            self.settings.odyssey_moves = 2;
            self.apply_settings();
        }
    }

    /// Super Mario 3D Land's moves and camera as the settings say
    fn apply_odyssey(&mut self) {
        use zakuro_core::{freecam::{Boss, Mode}, odyssey::Moves};
        let land = self.land();
        self.pad_panel.land = land;
        if !pad_panel::Tab::all(land).contains(&self.pad_panel.tab) {
            self.pad_panel.tab = pad_panel::Tab::default();
        }
        self.menus.odyssey = land.then_some((self.settings.odyssey_moves.min(2), [self.settings.free_camera.min(2), self.settings.boss_camera.min(2)], self.settings.switches.clone()));
        let Some(game) = self.game.as_mut().filter(|_| land) else { return };
        let moves = [Moves::Game, Moves::Style, Moves::Files][usize::from(self.settings.odyssey_moves.min(2))];
        if let Err(error) = zakuro_core::odyssey::set(&mut game.system, moves, self.settings.odyssey_files.as_deref()) {
            log::warn!("odyssey: {error}");
            self.menus.toast = Some((format!("Odyssey's own looks are off: {error}"), Instant::now()));
        }
        self.settings.switches.apply(&mut game.system);
        game.system.freecam.mode = [Mode::Off, Mode::Free, Mode::Behind][usize::from(self.settings.free_camera.min(2))];
        game.system.freecam.boss = [Boss::Same, Boss::Above, Boss::Own][usize::from(self.settings.boss_camera.min(2))];
    }

    /// gives the running game's cameras what the settings say they see, when it isn't what they have
    fn apply_camera(&mut self) {
        let wanted = (self.settings.camera, self.settings.camera_picture.clone());
        let Some(game) = &mut self.game else { return };
        if self.camera.as_ref() == Some(&wanted) {
            return;
        }
        game.system.camera = match &wanted {
            (CameraSource::Webcam, _) => Some(Box::new(camera::Webcam::default())),
            (CameraSource::Picture, Some(path)) => match camera::picture(path) {
                Ok(picture) => {
                    log::info!("the cameras see {}", path.display());
                    Some(Box::new(picture))
                }
                Err(error) => {
                    self.menus.message = Some(error);
                    None
                }
            },
            _ => None,
        };
        self.camera = Some(wanted);
    }

    /// gives the running game's mic what the settings say it hears, when it isn't what it has
    fn apply_microphone(&mut self) {
        let wanted = self.settings.microphone;
        let Some(game) = &mut self.game else { return };
        if self.microphone == Some(wanted) {
            return;
        }
        let device = wanted == MicrophoneSource::Computer;
        let mut microphone = microphone::HostMicrophone::new(device, self.blowing.clone());
        // a game already listening goes on listening to the new one
        if game.system.services.mic.is_sampling() {
            zakuro_core::microphone::Microphone::sampling(&mut microphone, true);
        }
        game.system.microphone = Some(Box::new(microphone));
        self.microphone = Some(wanted);
    }

    /// starts or stops blowing into the mic
    fn blow(&mut self, on: bool) {
        if self.blowing.swap(on, std::sync::atomic::Ordering::Relaxed) != on {
            log::debug!("{} into the microphone", if on { "blowing" } else { "no longer blowing" });
        }
    }

    /// the game's 3D drawn as wide as the top screen's shown, when that's wider than the console's and it's wanted
    fn apply_widescreen(&self) {
        let aspect = if self.active.widescreen_3d { self.active.top_shape.width() / 240.0 } else { 0.0 };
        zakuro_gpu::widescreen::set_aspect(aspect);
    }

    /// puts the screens' arrangement and the window scale to use, sizing the window to them
    fn apply_layout(&mut self) {
        if let Some(backend) = &mut self.backend {
            backend.set_top_width(self.active.top_shape.width());
            backend.set_scaling(self.active.filter.screens(), self.active.integer_scale);
            backend.set_stereo(self.active.stereo());
        }
        let scale = if self.options.scale.is_none() { self.active.scale.max(1) } else { self.scale };
        if scale != self.scale || self.active.layout != self.layout || self.active.orientation != self.orientation || self.active.top_shape != self.top_shape {
            self.scale = scale;
            self.layout = self.active.layout;
            self.orientation = self.active.orientation;
            self.top_shape = self.active.top_shape;
            let screens = self.screens();
            if let Some(backend) = &mut self.backend {
                backend.set_layout(screens);
                backend.set_orientation(self.orientation.screen_orientation());
            }
            // a full screen or maximized window keeps its size, resizing it would take it out of that, full screen fits it on leaving
            match &self.window {
                Some(window) if window.fullscreen().is_some() => self.resize_after_full_screen = true,
                Some(window) if !window.is_maximized() => {
                    let _ = window.request_inner_size(self.window_size());
                }
                _ => {}
            }
        }
    }

    /// the window size that fits the screens at the chosen scale
    fn window_size(&self) -> winit::dpi::Size {
        let (width, height) = self.layout.screens().size(self.top_shape.width());
        let (width, height) = match self.orientation.screen_orientation().is_portrait() {
            true => (height, width),
            false => (width, height)
        };
        // scaled by whole numbers, a desktop scaled by 125% say would leave a border,
        // so the window gets whole multiples of the screens' pixels
        if let (true, Some(window)) = (self.active.integer_scale, &self.window) {
            let times = (self.scale as f64 * window.scale_factor()).round().max(1.0) as u32;
            return winit::dpi::PhysicalSize::new(width * times, height * times).into();
        }
        winit::dpi::LogicalSize::new(width * self.scale, height * self.scale).into()
    }

    /// what to recompile w/, the computer's C compiler, or the Zig Zakuro downloaded,
    /// or else Zig downloaded first when the player said yes to it
    /// w/ none of those there's none, it asks whether to download Zig for games, or says what's missing
    fn toolchain(&mut self, games: &[Wanted]) -> Option<Toolchain> {
        let tools = zig::tools_dir(self.data_dir.as_deref());
        let error = match recomp3ds::compile::check(None) {
            Ok(compiler) => return Some(Toolchain::Ready(compiler)),
            Err(error) => error,
        };
        if let Some(compiler) = tools.as_deref().and_then(zig::installed) {
            return Some(Toolchain::Ready(compiler));
        }
        match tools {
            Some(tools) if self.download_compiler && zig::download_size().is_some() && zig::can_download() => return Some(Toolchain::Download(tools)),
            Some(_) if zig::download_size().is_some() && zig::can_download() => self.menus.compiler_offer = Some(games.to_vec()),
            Some(_) if zig::download_size().is_some() => {
                self.menus.message = Some(format!("Recompiling needs a C compiler, gcc or clang, or curl or wget for Zakuro to download one: {error}."));
            }
            _ => self.menus.message = Some(format!("Recompiling needs a C compiler: {error}.")),
        }
        None
    }

    /// puts games in line to recompile after the ones already there, each getting its turn once the one b4 it is done
    /// download says the player agreed to download a compiler if there's none
    fn recompile(&mut self, games: Vec<Wanted>, download: bool) {
        self.download_compiler = download;
        if self.toolchain(&games).is_none() {
            return;
        }
        for game in games {
            let running = self.jobs.iter().any(|job| job.program_id == game.program_id && !job.stage().finished());
            if !running && !self.waiting.iter().any(|waiting| waiting.program_id == game.program_id) {
                self.waiting.push(game);
            }
        }
        self.next_recompile();
    }

    /// starts the game next in line, when none is recompiling
    fn next_recompile(&mut self) {
        if self.waiting.is_empty() || self.jobs.iter().any(|job| !job.stage().finished()) {
            return;
        }
        // a compiler can have stopped being there (its download failed or got cancelled), and it asks again for the ones left
        let Some(toolchain) = self.toolchain(&self.waiting.clone()) else {
            self.waiting.clear();
            return;
        };
        self.download_compiler = false;
        let wanted = self.waiting.remove(0);
        self.jobs.retain(|job| job.program_id != wanted.program_id);
        // a scan may have taken it out of the library meanwhile
        if let Some(game) = self.library.games.iter().find(|game| game.path == wanted.path) {
            let update = game.update.as_ref().map(|update| update.path.as_path());
            self.jobs.push(Job::start(&game.path, update, game.program_id, &game.name, self.data_dir.as_deref(), toolchain));
        }
    }

    /// tells about recompiles as they finish, and starts the next
    fn poll_jobs(&mut self) {
        let mut finished = Vec::new();
        for job in &mut self.jobs {
            if !job.announced && job.stage().finished() {
                job.announced = true;
                finished.push((job.program_id, job.name.clone(), job.stage()));
            }
        }
        for (program_id, name, stage) in finished {
            match stage {
                Stage::Done => {
                    self.library.recompiled(program_id);
                    // a game told to run on the interpreter stays on it
                    let playing = self.game.as_ref().is_some_and(|game| {
                        game.system.config.find_recompiled && game.system.title.as_ref().is_some_and(|title| title.program_id() == program_id)
                    });
                    let installed = zakuro_core::recompiled::installed(program_id);
                    if let (true, Some(game), Some(path)) = (playing, self.game.as_mut(), installed) {
                        // from here on the game runs on the new code, no reset needed
                        match zakuro_core::loader::swap_recompiled(&mut game.system, &path) {
                            Ok(()) => self.menus.message = Some(format!("{name} is recompiled, and it runs on the new code now.")),
                            Err(error) => {
                                log::warn!("could not switch {name} to its new code, {error}");
                                self.menus.message = Some(format!("{name} is recompiled. Reset it from the menu, Esc, to run it on the new code."));
                            }
                        }
                    }
                }
                // others can fail b4 anyone reads this, in a long line
                Stage::Failed(error) if error != "cancelled" => {
                    let failed = format!("Recompiling {name} failed, {error}");
                    self.menus.message = Some(self.menus.message.take().map_or(failed.clone(), |earlier| format!("{earlier}\n\n{failed}")));
                }
                _ => {}
            }
        }
        self.next_recompile();
    }

    fn act(&mut self, action: Action, event_loop: &ActiveEventLoop) {
        match action {
            Action::Play(path) => {
                if let Err(error) = self.play(&path) {
                    self.menus.message = Some(error);
                }
            }
            Action::Recompile(games) => self.recompile(games, false),
            Action::DownloadCompiler(games) => self.recompile(games, true),
            Action::Mods(program_id) => {
                if let Some(data_dir) = &self.data_dir {
                    let folder = zakuro_core::mods::dir(data_dir, program_id);
                    let made = std::fs::create_dir_all(folder.join("romfs")).and_then(|()| std::fs::create_dir_all(folder.join("textures")));
                    match made {
                        Ok(()) => show_folder(&folder),
                        Err(error) => self.menus.message = Some(format!("The mods folder can't be made: {error}")),
                    }
                }
            }
            Action::CancelRecompile(program_id) => {
                self.waiting.retain(|waiting| waiting.program_id != program_id);
                for job in self.jobs.iter().filter(|job| job.program_id == program_id) {
                    job.cancel();
                }
            }
            Action::CancelWaiting => self.waiting.clear(),
            Action::ChooseFolder => {
                if let Some(folder) = rfd::FileDialog::new().set_title("Where your games are").pick_folder() {
                    self.settings.games = Some(folder.clone());
                    self.settings.save();
                    self.library.scan(&folder);
                }
            }
            Action::SaveState => self.save_state(),
            Action::LoadState => self.load_state(),
            Action::HostRoom => self.host_room(),
            Action::JoinRoom => {
                let address = self.settings.room_address.clone();
                self.join_room(&address);
            }
            Action::LeaveRoom => self.leave_room(),
            Action::DlpJoin(index) => self.join_download_play(index),
            Action::DlpLeave => {
                if let Some(guest) = &mut self.dlp_guest {
                    guest.leave();
                }
                self.dlp_own = None;
            }
            Action::ChooseCameraPicture => {
                let picked = rfd::FileDialog::new()
                    .set_title("A picture for the cameras")
                    .add_filter("Pictures", &["png", "jpg", "jpeg", "webp", "bmp"])
                    .pick_file();
                if let Some(file) = picked {
                    self.settings.camera = CameraSource::Picture;
                    self.settings.camera_picture = Some(file);
                    self.apply_settings();
                }
            }
            Action::Odyssey(moves, camera, extras) => {
                self.settings.switches = extras;
                self.settings.keep_switches();
                (self.settings.odyssey_moves, [self.settings.free_camera, self.settings.boss_camera]) = (moves, camera);
                self.apply_settings();
            }
            Action::ChooseOdysseyFiles => self.choose_odyssey_files(),
            Action::ChooseBackground => {
                let picked = rfd::FileDialog::new()
                    .set_title("A picture for the library")
                    .add_filter("Pictures", &["png", "jpg", "jpeg", "webp", "bmp"])
                    .pick_file();
                if let Some(file) = picked {
                    self.settings.background = Some(file);
                    self.settings.save();
                }
            }
            Action::Rescan => {
                if let Some(folder) = self.settings.games.clone() {
                    self.library.scan(&folder);
                }
            }
            Action::Resume => {
                self.menus.menu_open = false;
                self.keyboard.release();
            }
            Action::Reset => {
                if let Some(path) = self.game.as_ref().map(|game| game.path.clone()) {
                    if let Err(error) = self.play(&path) {
                        self.menus.message = Some(error);
                    }
                }
            }
            Action::Library => self.back_to_library(),
            Action::Fullscreen => self.toggle_fullscreen(),
            Action::CopyReport => {
                if let (Some(game), Some(gui)) = (&self.game, &self.gui) {
                    gui.ctx.copy_text(report::text(&game.name, &game.system));
                    self.menus.message = Some("The game's details and the end of the log are copied. Paste them in your report and fill in what happens.".into());
                }
            }
            Action::Cheat(index, on) => {
                let Some(game) = &mut self.game else { return };
                let program_id = game.system.title.as_ref().map_or(0, |title| title.program_id());
                let Some(cheat) = game.system.cheats.get_mut(index) else { return };
                cheat.enabled = on;
                log::info!("{} {} {}", if cheat.builtin { "enhancement" } else { "cheat" }, cheat.name, if on { "on" } else { "off" });
                if cheat.builtin {
                    // an enhancement stays on for the game in the settings
                    let names = self.settings.enhancements.entry(format!("{program_id:016X}")).or_default();
                    names.retain(|name| *name != cheat.name);
                    if on {
                        names.push(cheat.name.clone());
                    }
                    self.settings.save();
                } else {
                    self.save_cheats();
                }
            }
            Action::AddCheat(name, code) => {
                let lines: Vec<String> = code.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_owned).collect();
                if lines.iter().any(|line| !zakuro_core::cheats::is_code(line)) {
                    self.menus.message = Some("Some of those lines aren't codes like 00000000 00000000, the cheat skips them.".into());
                }
                if let Some(game) = &mut self.game {
                    let name = match name.trim() {
                        "" => format!("Cheat {}", game.system.cheats.len() + 1),
                        name => name.to_owned(),
                    };
                    let mut cheat = zakuro_core::cheats::Cheat::new(&name, lines, Vec::new());
                    cheat.enabled = true;
                    game.system.cheats.push(cheat);
                }
                self.save_cheats();
            }
            Action::ReloadCheats => {
                if let (Some(path), Some(game)) = (self.cheats_path(), &mut self.game) {
                    let enhancements: Vec<_> = game.system.cheats.drain(..).filter(|cheat| cheat.builtin).collect();
                    game.system.cheats = zakuro_core::cheats::load(&path);
                    game.system.cheats.extend(enhancements);
                }
            }
            Action::CheatsFolder => {
                if let Some(folder) = self.cheats_path().and_then(|path| path.parent().map(Path::to_owned)) {
                    match std::fs::create_dir_all(&folder) {
                        Ok(()) => show_folder(&folder),
                        Err(error) => self.menus.message = Some(format!("The cheats folder can't be made: {error}")),
                    }
                }
            }
            Action::Quit => event_loop.exit(),
            Action::Settings => self.apply_settings(),
            Action::Keyboard(text, button) => {
                if let Some(game) = &mut self.game {
                    game.system.answer_keyboard(&text, button);
                }
            }
        }
    }

    fn step(&mut self, event_loop: &ActiveEventLoop) {
        if self.stop {
            event_loop.exit();
            return;
        }
        let now = Instant::now();
        if now > self.next_frame + CATCH_UP_LIMIT {
            self.next_frame = now;
        }
        self.library.poll();
        self.poll_jobs();
        self.poll_gamepads();
        // a room that went away takes the game's local wireless w/ it
        if self.room.as_ref().is_some_and(|room| !room.open()) {
            self.leave_room();
            self.menus.message = Some("The room closed, or the connection to it was lost.".into());
        }
        self.download_play();

        // a game waiting on its keyboard waits for the user, not running
        let typing = self.game.as_ref().is_some_and(|game| game.system.keyboard_request().is_some());
        let playing = self.game.is_some() && !self.paused && !self.menus.over_game() && !typing;
        // Tab or a controller's right trigger when no console button is on it. the right stick's click shows the bottom screen's corner picture
        let free = |button: gilrs::Button| self.settings.pad.map().iter().all(|&(_, bound)| bound != button);
        let trigger = [gilrs::Button::RightTrigger2].into_iter().find(|&button| free(button));
        let pad = self.focused || !self.options.focus_pad;
        let held = self.fast_forward_key || (pad && trigger.is_some_and(|trigger| self.gamepads.holding(trigger)));
        // fast text hurries thru the talking at 4 times
        let hurry = self.fast_text && self.talking && self.context.gameplay && !self.context.battle;
        let speed = if hurry { self.speed.max(4) } else { self.speed };
        let fast = playing && (held || speed > 1);
        if fast {
            // the output waits out fast forward instead of running dry
            if let Some(audio) = &self.audio {
                audio.hold();
            }
        }
        if fast != self.fast_forwarding {
            self.fast_forwarding = fast;
            if !fast {
                // back at the console's pace, w/ no sound piled up
                if let Some(audio) = &self.audio {
                    audio.clear();
                }
                self.next_frame = Instant::now();
            }
        }
        if playing {
            let start = Instant::now();
            self.emulate();
            self.spent.emulating.add(start.elapsed());
        } else if let Some(audio) = &self.audio {
            // the sound stops w/ the game, which isn't falling behind
            audio.hold();
        }

        self.next_frame += FRAME_TIME;
        if fast {
            self.next_frame = match if held { self.options.fast_forward } else { Some(speed) } {
                // n frames in one frame's time, never more than a frame behind
                Some(times) => (self.next_frame - FRAME_TIME + FRAME_TIME / times).max(Instant::now() - FRAME_TIME),
                // nothing to wait for
                None => Instant::now(),
            };
        }
        // behind the schedule, showing the frame would wait on the display, so it goes unshown, a few at most
        // a presenter that doesn't wait (mailbox mode) shows them all, a game that couldn't keep up showed a fifth of its frames
        // fast forward shows them at the console's frame rate, waiting on the display for no more
        let behind = Instant::now() > self.next_frame;
        let waits = self.backend.as_ref().is_some_and(Backend::waits_for_display);
        let unshown = if fast { Instant::now() < self.next_shown } else { skips_showing(playing, behind, waits, self.skipped) };
        if unshown {
            self.skipped += 1;
        } else {
            self.skipped = 0;
            let start = Instant::now();
            self.present(event_loop);
            // the next one a frame later, or right away after falling behind, at the console's rate on average
            self.next_shown = (self.next_shown + FRAME_TIME).max(Instant::now() - FRAME_TIME);
            self.spent.showing.add(start.elapsed());
            self.shown += 1;
        }

        if self.last_title_update.elapsed() >= Duration::from_millis(500) {
            let shown = self.shown as f32 / self.last_title_update.elapsed().as_secs_f32();
            self.shown = 0;
            self.last_title_update = Instant::now();
            if let Some(game) = &self.game {
                let Spent { emulating, showing } = std::mem::take(&mut self.spent);
                log::debug!(
                    target: "zakuro::fps",
                    "{:.1} frames emulated and {shown:.1} shown a second, emulating took {emulating}, showing {showing}{}",
                    game.fps,
                    if !game.system.ahead.on { "" } else if game.system.ahead.both() { ", buttons quickest" } else { ", buttons quick" }
                );
            }
            if let Some(window) = &self.window {
                let title = match &self.game {
                    Some(game) => format!(
                        "Zakuro - {} - {} | {} [F7]",
                        game.name,
                        game.system.status_line(),
                        zakuro_core::services::hid::gyroscope_signs_name()
                    ),
                    None => "Zakuro".to_owned(),
                };
                window.set_title(&title);
            }
            let underruns = self.audio.as_ref().map_or(0, |audio| audio.take_underruns());
            if underruns > 0 && playing {
                log::warn!("the sound ran dry {underruns} times, the emulation is falling behind");
            }
        }

        let now = Instant::now();
        if now < self.next_frame {
            std::thread::sleep(self.next_frame - now);
        }
    }

    /// runs one frame of the game
    fn emulate(&mut self) {
        self.emulate_frame();
        if let Some(view) = self.smart_next.take() {
            self.apply_view(view);
        }
    }

    /// the smart layout's view when it's on and has one
    fn view(&self) -> Option<smart_layout::View> {
        if self.active.smart_layout && self.game.is_some() { self.smart.shown } else { None }
    }

    fn shown_orientation(&self) -> Orientation {
        self.view().map_or(self.orientation, |view| view.orientation)
    }

    fn shown_top_width(&self) -> f32 {
        match self.view() {
            Some(view) if !view.wide => zakuro_gpu::backend::TOP_WIDTH,
            _ => self.top_shape.width(),
        }
    }

    /// shows the screens like the smart layout's view says
    fn apply_view(&mut self, view: smart_layout::View) {
        log::info!("smart layout: {}", view.name);
        zakuro_gpu::set_bottom_piece(view.piece);
        zakuro_gpu::set_backdrop(view.backdrop);
        zakuro_gpu::widescreen::set_giant(view.layout == zakuro_gpu::ScreenLayout::Giant);
        let width = if view.wide { self.active.top_shape.width() } else { zakuro_gpu::backend::TOP_WIDTH };
        let aspect = if view.wide && self.active.widescreen_3d { self.active.top_shape.width() / 240.0 } else { 0.0 };
        zakuro_gpu::widescreen::set_aspect(aspect);
        if let Some(backend) = &mut self.backend {
            backend.set_layout(view.layout);
            backend.set_orientation(view.orientation.screen_orientation());
            backend.set_top_width(width);
        }
    }

    fn emulate_frame(&mut self) {
        let Some(game) = &mut self.game else { return };
        let mut input = match &mut game.replay {
            Some(replay) => replay.input(game.frame),
            // with --focus-pad, a window in front of the game keeps the controller
            None if self.options.focus_pad && !self.focused => self.keyboard.state(),
            // the controller drives the cheats menu while it's open, not the game
            None if self.pad_panel.open => self.keyboard.state(),
            None => self.gamepads.apply(self.keyboard.state()),
        };
        game.frame += 1;
        if self.active.invert_stick_x {
            input.c_stick_x = -input.c_stick_x;
        }
        if self.active.invert_stick_y {
            input.c_stick_y = -input.c_stick_y;
        }
        let device_turn = if self.active.device_gyro {
            let gyro = self.device_gyro.get_or_insert_with(device_gyro::DeviceGyro::open);
            let [right, up] = gyro.take_turn().map(|rate| rate * self.active.device_gyro_sensitivity);
            let flip = |value: f32, invert: bool| if invert { -value } else { value };
            [flip(right, self.active.invert_gyro_x), flip(up, self.active.invert_gyro_y)]
        } else {
            [0.0; 2]
        };
        if let Ok(mut aim) = zakuro_core::services::hid::AIM.lock() {
            *aim = zakuro_core::services::hid::Aim { stick_speed: self.active.stick_aim_speed, device_turn };
        }
        if let Some(recorder) = &mut game.recorder {
            recorder.record(input);
        }
        // fast text presses A for a couple of frames out of every 8 while people talk on the field
        if self.fast_text && self.talking && self.context.gameplay && !self.context.battle && game.frame % 8 < 2 {
            input.buttons |= zakuro_core::services::hid::PadState::A;
        }
        if self.settings.swap_shoulders && zakuro_core::odyssey::fits(&game.system) {
            zakuro_core::backstage::swap_shoulders(&mut input.buttons);
        }
        // Super Mario 3D Land in a level: the right stick turns the camera a step at a time like the D-pad (the free
        // camera has the stick to itself), and L2 or R2 use the spare item, which a 3DS does by touching it
        if zakuro_core::odyssey::fits(&game.system) && matches!(self.land_place, Some(land::Place::Level { .. })) {
            use zakuro_core::services::hid::PadState;
            game.system.freecam.click = self.gamepads.holding(gilrs::Button::LeftThumb) || self.v_down;
            if game.system.freecam.mode == zakuro_core::freecam::Mode::Off && input.c_stick_x.abs() > 0.5 {
                input.buttons |= if input.c_stick_x > 0.0 { PadState::RIGHT } else { PadState::LEFT };
            }
            if input.buttons.intersects(PadState::ZL | PadState::ZR) && input.touch.is_none() {
                input.touch = Some(land::ITEM);
            }
        }
        game.system.set_input(input);
        let outcome = game.system.run_frame();
        // every frame, so a battle cheat never runs a frame into the field after a battle
        self.context = pad_panel::Context::of(&game.system);
        pad_panel::gate(&mut game.system, self.context);
        if self.fast_text && game.frame % 3 == 0 {
            self.talking = smart_layout::talking(&game.system.read_screen(zakuro_common::Screen::Bottom));
        } else if !self.fast_text {
            self.talking = false;
        }
        if zakuro_core::odyssey::fits(&game.system) {
            if game.frame % 6 == 0 && !game.system.snapshot.busy() {
                self.land_place = Some(land::place(&game.system.read_screen(zakuro_common::Screen::Bottom)));
            }
            self.land_cheats.frame(&mut game.system, self.land_place);
            zakuro_core::backstage::run(&mut game.system, self.land_place == Some(land::Place::Map));
            game.system.snapshot.level = matches!(self.land_place, Some(land::Place::Level { .. }));
            game.system.rumble.enabled = self.settings.vibration;
            zakuro_core::rumble::run(&mut game.system);
            if let Some(shake) = game.system.rumble.take() {
                self.gamepads.shake(shake);
            }
        }
        if self.active.smart_layout && game.frame % 6 == 0 && !game.system.snapshot.busy() {
            let modules: Vec<String> = game.system.cro.modules.iter().map(|module| module.name.clone()).collect();
            let modules: Vec<&str> = modules.iter().map(String::as_str).collect();
            let (top, bottom) = (game.system.read_screen(zakuro_common::Screen::Top), game.system.read_screen(zakuro_common::Screen::Bottom));
            let last = self.smart.shown.map(|view| view.name);
            let view = if zakuro_core::odyssey::fits(&game.system) {
                land::decide(if game.system.guide.covers() { land::Place::Level { item: false } } else { land::place(&bottom) }, self.active.top_shape.width(), self.inset, self.bottom_off)
            } else {
                (!smart_layout::giant_loading(&modules))
                    .then(|| smart_layout::decide(&modules, &top, &bottom, self.active.top_shape.width(), self.inset, self.bottom_off, self.active.widescreen_3d, last))
            };
            if let Some(view) = view.and_then(|view| self.smart.update(view)) {
                self.smart_next = Some(view);
            }
        }
        // the overlay reads the game the program was built on, not another one its library opened
        let ours = self.linked.as_ref().is_none_or(|linked| game.system.title.as_ref().is_some_and(|title| title.program_id() == linked.program_id()));
        if let Some(overlay) = self.overlay.as_mut().filter(|_| ours) {
            let text = overlay.frame(&mut game.system.memory);
            self.overlay_corner = text.corner;
            if let Some(notice) = text.notice {
                self.menus.toast = Some((notice, Instant::now()));
            }
        }
        game.count_frame();
        let sound = game.system.take_audio();
        // fast forward plays no sound, there's too much of it too soon
        if let (Some(audio), false) = (&self.audio, self.fast_forwarding) {
            audio.push(&sound);
        }
        match outcome {
            FrameOutcome::Completed => {}
            FrameOutcome::Exited => {
                log::info!("the title exited");
                self.back_to_library();
            }
            FrameOutcome::Faulted => {
                log::error!("the title stopped on a fault");
                let errors = game.system.fatal_errors.join("; ");
                if !errors.is_empty() {
                    log::error!("{errors}");
                }
                let message = format!("The game stopped on a fault. {errors}");
                self.menus.report = Some((message.clone(), report::text(&game.name, &game.system)));
                self.menus.message = Some(message);
                self.back_to_library();
            }
        }
    }

    /// the name the player goes by, the console's too
    fn nickname(&self) -> String {
        match self.settings.nickname.trim() {
            "" => "Player".into(),
            name => name.chars().take(10).collect(),
        }
    }

    /// gives the running game the room the player's in, and tells the room the game
    fn link_room(&mut self) {
        let Some(game) = &mut self.game else { return };
        game.system.room = self.room.as_ref().map(|room| room.link());
        if let Some(room) = &self.room {
            room.playing(&game.name);
        }
    }

    /// opens a room on the port chosen, and joins it
    fn host_room(&mut self) {
        let name = match self.settings.room_name.trim() {
            "" => format!("{}'s room", self.nickname()),
            name => name.to_owned(),
        };
        let password = self.menus.room_password.clone();
        match zakuro_core::room::Server::start(self.settings.room_port, &name, &password, 16) {
            Ok(server) => {
                let address = format!("127.0.0.1:{}", server.port());
                self.room_server = Some(server);
                self.join_room(&address);
                if self.room.is_none() {
                    self.room_server = None;
                }
            }
            Err(error) => self.menus.message = Some(format!("The room could not be opened on port {}, {error}", self.settings.room_port)),
        }
    }

    /// joins the room at address
    fn join_room(&mut self, address: &str) {
        let password = self.menus.room_password.clone();
        match zakuro_core::room::Connection::join(address.trim(), &self.nickname(), &password) {
            Ok(room) => {
                self.room = Some(room);
                self.link_room();
            }
            Err(error) => self.menus.message = Some(format!("Could not join the room, {error}.")),
        }
    }

    /// leaves the room, and closes it when it's this program's
    fn leave_room(&mut self) {
        self.dlp_guest = None;
        self.room = None;
        self.room_server = None;
        if let Some(game) = &mut self.game {
            game.system.room = None;
        }
    }

    /// Download Play as a guest, hears the offers in the room while no game runs and starts the child once the host's game begins
    fn download_play(&mut self) {
        let Some(room) = self.room.as_ref().filter(|_| self.game.is_none()) else {
            self.dlp_guest = None;
            return;
        };
        let guest = self.dlp_guest.get_or_insert_with(|| zakuro_core::download_play::Guest::new(room.link()));
        guest.poll();
        match guest.end() {
            Some(zakuro_core::download_play::Phase::Begun { child, reboot }) => {
                let own = self.dlp_own.take();
                let path = match child {
                    Some(child) => self.keep_child(&child),
                    None => own.ok_or_else(|| "the game to download went missing".to_owned()),
                };
                let started = path.and_then(|path| {
                    self.wireless_reboot = Some(reboot);
                    self.play(&path)
                });
                if let Err(error) = started {
                    self.wireless_reboot = None;
                    self.menus.message = Some(format!("Download Play could not start the game, {error}."));
                }
            }
            Some(zakuro_core::download_play::Phase::Failed(why)) => {
                self.dlp_own = None;
                self.menus.message = Some(format!("Download Play stopped, {why}."));
            }
            _ => {}
        }
    }

    /// takes part in the Download Play offer at index, w/ the player's own copy of the child when the folder has one
    fn join_download_play(&mut self, index: usize) {
        let node = zakuro_core::download_play::node(self.settings.console_id, &self.nickname());
        let Some(guest) = &mut self.dlp_guest else { return };
        let Some(heard) = guest.offers().get(index) else { return };
        let (host, child) = (heard.host, heard.offer.child);
        self.dlp_own = self.library.children.iter().find(|own| own.title_id == child).map(|own| own.path.clone());
        guest.join(host, node, self.dlp_own.is_some());
    }

    /// keeps a child the host sent, for it to run from
    fn keep_child(&self, child: &[u8]) -> Result<PathBuf, String> {
        let cia = zakuro_fs::Cia::read(child).map_err(|_| "the host sent something that isn't a game".to_owned())?;
        let folder = self.data_dir.clone().unwrap_or_else(std::env::temp_dir).join("dlp");
        let path = folder.join(format!("{:016X}.cia", cia.title_id));
        std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&path, child)).map_err(|error| error.to_string())?;
        Ok(path)
    }

    /// the file of a slot of the running game's save states
    fn state_path(&self, slot: u8) -> Option<PathBuf> {
        let program_id = self.game.as_ref()?.system.title.as_ref()?.program_id();
        Some(self.data_dir.as_ref()?.join("states").join(format!("{program_id:016X}")).join(format!("{slot}.state")))
    }

    /// saves the running game's state to the slot chosen
    fn save_state(&mut self) {
        let slot = self.menus.slot;
        let Some(path) = self.state_path(slot) else { return };
        self.save_state_to(path, format!("slot {slot}"));
    }

    /// saves the running game's state to a file, named in what's told the player
    fn save_state_to(&mut self, path: PathBuf, slot: String) {
        let Some(game) = &mut self.game else { return };
        let started = Instant::now();
        let saved = game.system.save_state().and_then(|bytes| {
            let parent = path.parent().expect("a state's file is in a folder");
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            // written beside it first, so a state cut short never replaces a whole one
            let partial = path.with_extension("state.new");
            std::fs::write(&partial, &bytes).and_then(|()| std::fs::rename(&partial, &path)).map_err(|error| error.to_string())
        });
        match saved {
            Ok(()) => {
                let place = if zakuro_core::odyssey::fits(&game.system) { land::words(self.land_place).to_owned() } else { pad_panel::place(&game.system) };
                let _ = std::fs::write(path.with_extension("txt"), place);
                log::info!("saved the state to {} in {:?}", path.display(), started.elapsed());
                self.menus.toast = Some((format!("Saved to slot {slot}"), Instant::now()));
            }
            Err(error) => self.menus.message = Some(format!("The state could not be saved, {error}")),
        }
        // the time it took isn't the game's to make up
        self.next_frame = Instant::now();
    }

    /// loads the running game's state from the slot chosen
    fn load_state(&mut self) {
        let slot = self.menus.slot;
        let Some(path) = self.state_path(slot) else { return };
        self.load_state_from(path, format!("Slot {slot}"));
    }

    /// loads the running game's state from a file, named in what's told the player
    fn load_state_from(&mut self, path: PathBuf, slot: String) {
        let Some(game) = &mut self.game else { return };
        let loaded = std::fs::read(&path)
            .map_err(|error| match error.kind() {
                std::io::ErrorKind::NotFound => format!("{slot} has no state saved."),
                _ => format!("The state could not be read, {error}"),
            })
            .and_then(|bytes| game.system.load_state(&bytes).map_err(|error| format!("The state could not be loaded, {error}.")));
        match loaded {
            Ok(()) => {
                log::info!("loaded the state from {}", path.display());
                self.menus.toast = Some((format!("Loaded {}", slot.to_lowercase()), Instant::now()));
                self.menus.menu_open = false;
                // the overlay's line was about the memory b4, the next frame gives the one about the state
                self.overlay_corner = None;
                if let Some(audio) = &self.audio {
                    audio.clear();
                }
            }
            Err(error) => self.menus.message = Some(error),
        }
        self.next_frame = Instant::now();
    }

    /// the cheats the controller's menu lists, the player's, by their place in the game's list
    fn panel_cheats(&self) -> Vec<usize> {
        let Some(game) = &self.game else { return Vec::new() };
        game.system.cheats.iter().enumerate().filter(|(_, cheat)| !cheat.builtin).map(|(index, _)| index).collect()
    }

    /// the save state taken right b4 a jump to a test spot
    fn back_path(&self) -> Option<PathBuf> {
        Some(self.state_path(0)?.with_file_name("before-test-spot.state"))
    }

    /// the running game's own settings, made when it has none yet, the display tab changes them
    fn own_settings(&mut self) -> Option<&mut settings::GameSettings> {
        let id = self.program_id()?;
        Some(self.settings.per_game.entry(settings::game_key(id)).or_default())
    }

    /// the rows of a tab of the controller's menu
    fn panel_rows(&mut self, tab: pad_panel::Tab) -> Vec<pad_panel::Row> {
        use pad_panel::{Row, Tab};
        let on = |yes: bool| Some(if yes { "On" } else { "Off" }.to_owned());
        if let (Tab::Backstage(page), Some(game)) = (tab, &mut self.game) {
            return zakuro_core::backstage::lines(&mut game.system, page, self.data_dir.as_deref()).into_iter().map(|line| Row::new(line.label, line.value, line.note)).collect();
        }
        let Some(game) = &self.game else { return Vec::new() };
        match tab {
            Tab::Cheats if self.land() => vec![
                Row::new("Game speed", Some(format!("{}x", self.speed)), "Everything runs faster, sound off while it does. Left and right change it."),
                Row::new("Infinite lives", on(self.land_cheats.keep_lives), "Falling doesn't cost a life. Off again each time the game starts."),
                Row::new("Stop the clock", on(self.land_cheats.stop_clock), "Take as long as you like in a level."),
                Row::new("Infinite Odyssey health", on(self.land_cheats.endless[0]), "Hits cost Mario none of his hearts. For Odyssey's health. Off again each time the game starts."),
                Row::new("Infinite 3D Land health", on(self.land_cheats.endless[1]), "Hits never make Mario small for long. For the game's own health. Off again each time the game starts."),
            ],
            Tab::Cheats => [
                Row::new("Game speed", Some(format!("{}x", self.speed)), "Everything runs faster, sound off while it does. Left and right change it."),
                Row::new("Fast text", on(self.fast_text), "Presses A for you and runs at 4x while people talk or subtitles show. Picks the first answer in questions."),
            ]
            .into_iter()
            .chain(self
                .panel_cheats()
                .into_iter()
                .map(|index| &game.system.cheats[index])
                .map(|cheat| {
                    let state = match (cheat.enabled, cheat.paused) {
                        (true, true) => "On, next battle",
                        (true, false) => "On",
                        _ => "Off",
                    };
                    Row::new(cheat.name.clone(), Some(state.to_owned()), cheat.notes.join(" "))
                }))
                .collect(),
            Tab::Display => vec![
                Row::new("Smart layout", on(self.active.smart_layout), if self.land() { "Levels fill the screen, menus show both screens." } else { "Screens follow the game: map, subtitles, battles, giant battles." }),
                Row::new("Layout", Some(self.active.layout.name().to_owned()), "Used when the smart layout is off."),
                Row::new("Top screen shape", Some(self.active.top_shape.name().to_owned()), "16:9 fills a wide screen."),
                Row::new("Widescreen 3D", on(self.active.widescreen_3d), "The game's 3D drawn wide instead of stretched, giant battles as one 16:9 picture."),
                Row::new("Bottom screen", on(!self.bottom_off), "Off hides it in the smart layout. Same as holding the right stick."),
                Row::new("Both screens", on(self.inset), "Side by side in the smart layout. Same as clicking the right stick."),
                Row::new("Show FPS", on(self.settings.show_fps), ""),
                Row::new("Filter", Some(self.active.filter.name().to_owned()), "Smooth, sharper edges, or the 3DS's own pixels as squares."),
            ],
            Tab::Backstage(_) => Vec::new(),
            Tab::Controls => vec![
                Row::new("Swap LB/RB and LT/RT", on(self.settings.swap_shoulders), "The triggers crouch, LB and RB use the spare item. In this menu nothing changes."),
                Row::new("Vibration", on(self.settings.vibration), "Shakes when Mario gets hurt, lands hard, rolls or jumps on an enemy, at the checkpoint and the goal, and when Bowser stomps or breathes fire."),
            ],
            Tab::Odyssey if !self.land() => Vec::new(),
            Tab::Odyssey => {
                use zakuro_core::switches::{self, Item};
                let (open, real) = (self.settings.extras_open, self.settings.odyssey_moves == 2);
                switches::items(open, true)
                    .into_iter()
                    .map(|item| match item {
                        Item::Moves => Row::new("Mario moves like in Odyssey (beta)", Some(pad_panel::MOVES[usize::from(self.settings.odyssey_moves.min(2))].to_owned()), "X or Y throws Cappy, hold it to keep him out and jump on him. LB then X dives in the air and rolls on the run. Turn the stick around to spin."),
                        Item::Files => Row::new("Your Odyssey files", Some(self.settings.odyssey_files.as_ref().map_or_else(|| "none picked".to_owned(), |folder| folder.display().to_string())), "From your own copy: the folder with ObjectData in it. Gives Mario his Odyssey animations and the real Cappy."),
                        Item::Camera => Row::new("Camera", Some(pad_panel::CAMERAS[usize::from(self.settings.free_camera.min(2))].to_owned()), "Free and Behind Mario turn with the right stick. Some places keep the game's own camera."),
                        Item::Bosses => Row::new("Camera with bosses", Some(pad_panel::BOSS_CAMERAS[usize::from(self.settings.boss_camera.min(2))].to_owned()), "Where Mario fights Boom Boom, Pom Pom or Bowser. From above shows all around him, also with the camera on The game's own."),
                        item => item.line(&self.settings.switches, open, real).map(|(label, value, note)| Row::new(label, Some(value), note)).unwrap_or_default(),
                    })
                    .collect()
            }
            Tab::TestSpots => {
                let id = self.program_id().unwrap_or(0);
                let spots = pad_panel::test_spots(id);
                if spots.is_empty() {
                    return Vec::new();
                }
                let back = self.back_path().and_then(|path| std::fs::metadata(path).ok()?.modified().ok()).map(ago);
                let mut rows = vec![Row::new("Back to before the last jump", Some(back.unwrap_or_else(|| "none yet".to_owned())), "Every jump saves the moment before it first.")];
                rows.extend(spots.iter().map(|spot| Row::new(spot.name, None, spot.note)));
                rows
            }
            Tab::SaveStates => {
                let mut rows = vec![Row::new("Save here", Some(format!("slot {}", self.menus.slot)), "D-pad left and right pick the slot, A saves.")];
                for slot in 1..=9u8 {
                    let about = self.state_path(slot).and_then(|path| {
                        let when = std::fs::metadata(&path).ok()?.modified().ok().map(ago)?;
                        let place = std::fs::read_to_string(path.with_extension("txt")).unwrap_or_default();
                        Some(if place.is_empty() { when } else { format!("{place}, {when}") })
                    });
                    rows.push(Row::new(format!("Load slot {slot}"), Some(about.unwrap_or_else(|| "empty".to_owned())), ""));
                }
                rows
            }
        }
    }

    /// does what the controller's menu was asked
    fn panel_press(&mut self, press: pad_panel::Press) {
        use pad_panel::{Press, Tab};
        let (tab, row, step) = match press {
            Press::Close => return,
            Press::Pick(tab, row) => (tab, row, 0),
            Press::Change(tab, row, step) => (tab, row, step),
        };
        let cycle = |at: usize, count: usize| ((at as i32 + if step == 0 { 1 } else { step }).rem_euclid(count as i32)) as usize;
        match tab {
            Tab::Cheats if row == 0 => {
                const SPEEDS: [u32; 3] = [1, 2, 4];
                let at = SPEEDS.iter().position(|&speed| speed == self.speed).unwrap_or(0);
                self.speed = SPEEDS[cycle(at, SPEEDS.len())];
                self.menus.toast = Some((format!("Game speed {}x", self.speed), Instant::now()));
            }
            Tab::Cheats if self.land() && row == 1 => self.land_cheats.keep_lives = !self.land_cheats.keep_lives,
            Tab::Cheats if self.land() && (row == 3 || row == 4) => self.land_cheats.endless[row - 3] = !self.land_cheats.endless[row - 3],
            Tab::Cheats if self.land() => self.land_cheats.stop_clock = !self.land_cheats.stop_clock,
            Tab::Cheats if row == 1 => {
                self.fast_text = !self.fast_text;
                self.menus.toast = Some((format!("Fast text {}", if self.fast_text { "on" } else { "off" }), Instant::now()));
            }
            Tab::Cheats => {
                let Some(&index) = self.panel_cheats().get(row - 2) else { return };
                let Some(game) = &mut self.game else { return };
                let cheat = &mut game.system.cheats[index];
                cheat.enabled = !cheat.enabled;
                let text = format!("{} {}", cheat.name, if cheat.enabled { "on" } else { "off" });
                log::info!("cheat {text}");
                self.menus.toast = Some((text, Instant::now()));
                self.save_cheats();
            }
            Tab::Display => {
                match row {
                    0 => {
                        let smart = !self.active.smart_layout;
                        if let Some(own) = self.own_settings() {
                            own.smart_layout = Some(smart);
                        }
                        // back to the plain layout, or the smart one starting over
                        self.smart = smart_layout::Smart::default();
                        self.smart_next = None;
                        zakuro_gpu::set_bottom_piece(None);
                        zakuro_gpu::set_backdrop(false);
                        zakuro_gpu::widescreen::set_giant(false);
                    }
                    1 => {
                        let all = Screens::ALL;
                        let at = all.iter().position(|&layout| layout == self.active.layout).unwrap_or(0);
                        let layout = all[cycle(at, all.len())];
                        if let Some(own) = self.own_settings() {
                            own.layout = Some(layout);
                        }
                    }
                    2 => {
                        let all = settings::TopShape::ALL;
                        let at = all.iter().position(|&shape| shape == self.active.top_shape).unwrap_or(0);
                        let shape = all[cycle(at, all.len())];
                        if let Some(own) = self.own_settings() {
                            own.top_shape = Some(shape);
                        }
                        self.smart_next = None;
                    }
                    3 => self.settings.widescreen_3d = !self.settings.widescreen_3d,
                    4 => self.bottom_off = !self.bottom_off,
                    5 => self.inset = !self.inset,
                    6 => self.settings.show_fps = !self.settings.show_fps,
                    7 => {
                        let all = settings::Filter::ALL;
                        let at = all.iter().position(|&filter| filter == self.active.filter).unwrap_or(0);
                        let filter = all[cycle(at, all.len())];
                        if let Some(own) = self.own_settings() {
                            own.filter = Some(filter);
                        }
                    }
                    _ => return,
                }
                self.apply_settings();
                // the smart layout's view drawn again w/ what changed
                if self.active.smart_layout {
                    if let Some(view) = self.smart.shown {
                        self.apply_view(view);
                    }
                } else {
                    zakuro_gpu::set_bottom_piece(None);
                    zakuro_gpu::set_backdrop(false);
                    zakuro_gpu::widescreen::set_giant(false);
                    let screens = self.screens();
                    let orientation = self.orientation.screen_orientation();
                    let width = self.active.top_shape.width();
                    if let Some(backend) = &mut self.backend {
                        backend.set_layout(screens);
                        backend.set_orientation(orientation);
                        backend.set_top_width(width);
                    }
                }
            }
            Tab::Controls => {
                match row {
                    0 => self.settings.swap_shoulders = !self.settings.swap_shoulders,
                    _ => self.settings.vibration = !self.settings.vibration,
                }
                self.apply_settings();
            }
            Tab::Backstage(page) => {
                let Some(game) = &mut self.game else { return };
                if let Some(text) = zakuro_core::backstage::act(&mut game.system, page, row, step) {
                    log::info!("backstage: {text}");
                    self.menus.toast = Some((text, Instant::now()));
                }
                if game.system.backstage.moves() {
                    self.pad_panel.open = false;
                }
            }
            Tab::Odyssey => {
                use zakuro_core::switches::{self, Item};
                let Some(&item) = switches::items(self.settings.extras_open, true).get(row) else { return };
                match item {
                    Item::Moves => self.settings.odyssey_moves = cycle(usize::from(self.settings.odyssey_moves), 3) as u8,
                    Item::Camera => self.settings.free_camera = cycle(usize::from(self.settings.free_camera), 3) as u8,
                    Item::Bosses => self.settings.boss_camera = cycle(usize::from(self.settings.boss_camera), 3) as u8,
                    Item::Files => {
                        if step == 0 {
                            self.choose_odyssey_files();
                        }
                        return;
                    }
                    Item::Group(group) => {
                        self.settings.extras_open ^= 1 << group;
                        self.settings.save();
                        return;
                    }
                    Item::Enemies => {
                        let round = cycle(usize::from(self.settings.switches.enemies()), 4) as u8;
                        self.settings.switches.set_enemies(round);
                        self.settings.keep_switches();
                    }
                    Item::Switch(which) => {
                        let on = self.settings.switches.at(which);
                        self.settings.switches.set(which, !on);
                        self.settings.keep_switches();
                    }
                }
                self.apply_settings();
            }
            Tab::TestSpots => {
                if step != 0 {
                    return;
                }
                if row == 0 {
                    let Some(path) = self.back_path() else { return };
                    self.load_state_from(path, "The moment before the last jump".to_owned());
                    self.pad_panel.open = false;
                    return;
                }
                let id = self.program_id().unwrap_or(0);
                let Some(spot) = pad_panel::test_spots(id).get(row - 1) else { return };
                // the moment b4, to come back to if the spot goes wrong
                if let Some(path) = self.back_path() {
                    self.save_state_to(path, "the moment before the jump".to_owned());
                }
                let Some(game) = &mut self.game else { return };
                let text = match pad_panel::go(&mut game.system, spot) {
                    Ok(()) => {
                        self.pad_panel.open = false;
                        format!("Going to {}", spot.name)
                    }
                    Err(error) => error,
                };
                log::info!("test spot {}: {text}", spot.name);
                self.menus.toast = Some((text, Instant::now()));
            }
            Tab::SaveStates => match (row, step) {
                (0, 0) => {
                    self.save_state();
                }
                (0, step) => self.menus.slot = ((self.menus.slot as i32 - 1 + step).rem_euclid(9) + 1) as u8,
                (slot, 0) => {
                    self.menus.slot = slot as u8;
                    self.load_state();
                    self.pad_panel.open = false;
                }
                _ => {}
            },
        }
    }

    /// what the controller's menu shows now
    fn panel_shown(&mut self) -> Option<pad_panel::Shown> {
        let rows = if self.pad_panel.open { self.panel_rows(self.pad_panel.tab) } else { Vec::new() };
        let game = self.game.as_ref().filter(|_| self.pad_panel.open)?;
        Some(pad_panel::Shown { rows, place: if self.land() { land::words(self.land_place).to_owned() } else { pad_panel::place(&game.system) } })
    }

    /// the file of the running game's cheats
    fn cheats_path(&self) -> Option<PathBuf> {
        let program_id = self.game.as_ref()?.system.title.as_ref()?.program_id();
        Some(zakuro_core::cheats::path(self.data_dir.as_ref()?, program_id))
    }

    /// writes the running game's cheats to their file
    fn save_cheats(&mut self) {
        let (Some(path), Some(game)) = (self.cheats_path(), &self.game) else { return };
        if let Err(error) = zakuro_core::cheats::save(&path, &game.system.cheats) {
            self.menus.message = Some(format!("The cheats can't be saved: {error}"));
        }
    }

    /// the menus, and the actions they asked for, done
    fn interface(&mut self, event_loop: &ActiveEventLoop) -> Overlay {
        // when the chosen slot was saved to, while the menu shows it
        let saved = self
            .menus
            .menu_open
            .then(|| self.state_path(self.menus.slot))
            .flatten()
            .and_then(|path| std::fs::metadata(path).ok()?.modified().ok())
            .map(ago);
        let program_id = self.program_id();
        let panel = self.panel_shown();
        let level = self.game.as_ref().filter(|_| matches!(self.land_place, Some(land::Place::Level { .. })));
        let map = self.game.as_ref().filter(|_| self.land_place == Some(land::Place::Map));
        let shown = level.map(|game| game.system.shown()).or_else(|| map.map(|game| game.system.shown_on_map())).or_else(|| self.game.as_ref().map(|game| game.system.shown_between()).filter(|shown| shown.any()));
        let shape = (self.view().map_or_else(|| self.screens(), |view| view.layout), self.shown_orientation().screen_orientation(), self.shown_top_width());
        let (Some(gui), Some(window)) = (&mut self.gui, &self.window) else { return Overlay::default() };
        let show_fps = self.settings.show_fps;
        let game = self.game.as_ref().map(|game| (game.name.clone(), game.fps, game.system.recompiled.is_some()));
        let fast = self.fast_forwarding;
        let keyboard = self.game.as_ref().and_then(|game| game.system.keyboard_request().cloned());
        let room = self.room.as_ref().filter(|_| self.menus.multiplayer_open).map(|connection| {
            let members = connection.members();
            menus::RoomView {
                name: connection.room().to_owned(),
                download_play: self.dlp_guest.as_ref().map(|guest| download_play_view(guest, &members, &self.library)),
                members: members.into_iter().map(|member| (member.nickname, member.game)).collect(),
                port: self.room_server.as_ref().map(|server| server.port()),
            }
        });
        let cheats = self.game.as_ref().filter(|_| self.menus.cheats_open).map(|game| {
            game.system.cheats.iter().map(|cheat| (cheat.name.clone(), cheat.enabled, cheat.notes.join("\n"), cheat.builtin)).collect::<Vec<_>>()
        });
        let corner = self.overlay_corner.clone().filter(|_| game.is_some());
        let top = {
            let size = window.inner_size();
            hud::top_screen(size.width, size.height, window.scale_factor() as f32, shape.0, shape.1, shape.2)
        };
        let pad_panel = &self.pad_panel;
        let (menus, library, settings, jobs, waiting) = (&mut self.menus, &self.library, &mut self.settings, &self.jobs, &self.waiting);
        let mut actions = Vec::new();
        zakuro_gpu::set_counter(None);
        let overlay = gui.frame(window, |ui| {
            if let (Some(top), Some(shown)) = (top, &shown) {
                hud::all(ui.ctx(), top, shown, shape.0);
            }
            match &game {
                Some((name, fps, recompiled)) => {
                    actions.extend(menus.game(ui, name, program_id, show_fps.then_some(*fps), *recompiled, fast, jobs, waiting.len(), saved.as_deref()));
                    if let Some(text) = &corner {
                        menus::corner(ui.ctx(), text);
                    }
                }
                None => actions.extend(menus.library(ui, library, settings, jobs, waiting)),
            }
            let own = program_id.is_some_and(|id| settings.has_own(id));
            actions.extend(menus.settings(ui.ctx(), settings, own));
            actions.extend(menus.game_settings(ui.ctx(), settings));
            if menus.multiplayer_open {
                actions.extend(menus.multiplayer(ui.ctx(), settings, room.as_ref()));
            }
            if let Some(cheats) = &cheats {
                actions.extend(menus.cheats(ui.ctx(), cheats));
            }
            if let Some(request) = &keyboard {
                actions.extend(menus.keyboard(ui.ctx(), request));
            }
            if let Some(shown) = &panel {
                pad_panel.draw(ui.ctx(), shown);
            }
            actions.extend(menus.compiler_offer(ui.ctx()));
            menus.message(ui.ctx());
        });
        self.library.changed = false;
        for action in actions {
            self.act(action, event_loop);
        }
        overlay
    }

    fn present(&mut self, event_loop: &ActiveEventLoop) {
        let overlay = self.interface(event_loop);
        let blank = |screen: Screen| ((std::sync::Arc::new(Vec::new()), screen.width(), screen.height()), None);
        // the right eye's picture only while the 3D shows
        let stereo = self.active.stereo != settings::Stereo3d::Off;
        let (top, bottom, right) = match &mut self.game {
            Some(game) => (
                shown(&mut game.system, Screen::Top),
                shown(&mut game.system, Screen::Bottom),
                stereo.then(|| shown_right(&mut game.system)).flatten(),
            ),
            None => (blank(Screen::Top), blank(Screen::Bottom), None),
        };
        let right = right.unwrap_or_else(|| blank(Screen::Top));
        let Some(backend) = &mut self.backend else { return };
        let (((top, top_width, top_height), top_gpu), ((bottom, bottom_width, bottom_height), bottom_gpu)) = (top, bottom);
        let ((right, right_width, right_height), right_gpu) = right;
        let result = backend.present(
            ScreenImage { width: top_width, height: top_height, pixels: &top, gpu: top_gpu },
            ScreenImage { width: bottom_width, height: bottom_height, pixels: &bottom, gpu: bottom_gpu },
            ScreenImage { width: right_width, height: right_height, pixels: &right, gpu: right_gpu },
            &overlay,
        );
        match result {
            Ok(()) | Err(PresentError::OutOfDate) => {}
            Err(error) => {
                log::error!("presentation failed: {error}");
                event_loop.exit();
            }
        }
    }
}

/// what the multiplayer window shows of Download Play, the offers in the room and where the guest is
fn download_play_view(guest: &zakuro_core::download_play::Guest, members: &[zakuro_core::room::Member], library: &Library) -> menus::DlpView {
    use zakuro_core::download_play::Phase;
    let offers = guest
        .offers()
        .iter()
        .map(|heard| {
            let offer = &heard.offer;
            let smdh = library::Smdh::parse(&offer.smdh);
            let own = library.children.iter().any(|own| own.title_id == offer.child);
            let blocked = if offer.guests >= offer.most {
                Some("The host's game takes no more guests.".to_owned())
            } else if !offer.sends_child && !own {
                Some(
                    "The game to download is encrypted on the card, so either player needs a decrypted copy of it: \
                     decrypt the .cia in the card's Download Play partition with GodMode9 and put it in the games folder."
                        .to_owned(),
                )
            } else {
                None
            };
            menus::OfferView {
                child: offer.child,
                title: smdh.as_ref().map(|smdh| smdh.name.clone()).filter(|name| !name.is_empty()).unwrap_or_else(|| format!("{:016X}", offer.child)),
                host: members.iter().find(|member| member.mac == heard.host).map(|member| member.nickname.clone()).unwrap_or_default(),
                icon: smdh.map(|smdh| smdh.icon),
                guests: offer.guests,
                most: offer.most,
                blocked,
            }
        })
        .collect();
    let doing = guest.phase().map(|phase| match phase {
        Phase::Asking => ("Asking the host to join.".to_owned(), None),
        Phase::Waiting => ("Joined. The game downloads once the host starts it.".to_owned(), None),
        Phase::Receiving { got, total } => ("Downloading the game.".to_owned(), Some(*got as f32 / (*total).max(1) as f32)),
        Phase::Ready => ("Ready. Waiting for the host to start the game.".to_owned(), None),
        Phase::Begun { .. } => ("Starting the game.".to_owned(), None),
        Phase::Failed(why) => (why.clone(), None),
    });
    menus::DlpView { offers, doing }
}

/// a screen as the presenter takes it, straight from the GPU when it shares the renderer's device and the GPU drew
/// what the screen shows, otherwise its pixels
fn shown(system: &mut System, screen: Screen) -> (zakuro_core::Screen, Option<GpuScreen>) {
    if let Some(gpu) = system.gpu_screen(screen) {
        let scale = system.gpu.scale();
        return ((std::sync::Arc::new(Vec::new()), screen.width() * scale, screen.height() * scale), Some(gpu));
    }
    (system.read_screen_scaled(screen), None)
}

/// the top screen's picture for the right eye, like shown gives the screens, when the game draws in 3D
fn shown_right(system: &mut System) -> Option<(zakuro_core::Screen, Option<GpuScreen>)> {
    if let Some(gpu) = system.gpu_right_eye() {
        let scale = system.gpu.scale();
        return Some(((std::sync::Arc::new(Vec::new()), Screen::Top.width() * scale, Screen::Top.height() * scale), Some(gpu)));
    }
    system.read_right_eye_scaled().map(|screen| (screen, None))
}

/// keeps the renderer kind referenced even when a backend feature is off
const _: RendererKind = RendererKind::Software;

#[cfg(test)]
mod tests {
    use super::*;

    /// a frame only goes unshown while the game runs behind w/ a presenter that waits for the display, a few in a row at most
    #[test]
    fn frames_go_unshown_only_when_showing_would_wait() {
        assert!(skips_showing(true, true, true, 0));
        assert!(skips_showing(true, true, true, MAX_SKIPPED - 1));
        assert!(!skips_showing(true, true, true, MAX_SKIPPED), "a few in a row at most");
        assert!(!skips_showing(true, true, false, 0), "mailbox shows every frame");
        assert!(!skips_showing(true, false, true, 0), "on time");
        assert!(!skips_showing(false, true, true, 0), "paused");
    }
}
