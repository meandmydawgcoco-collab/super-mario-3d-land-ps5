//! the PS5 runner: no window, no desktop libraries, the game straight to the TV
//! picture through PS5_Vulkan's driver, buttons from the DualSense (scePad), sound to sceAudioOut,
//! all three thru small C functions in ps5/src/entry.c
//! its shape follows the Kid Icarus Uprising PS5 port's bring-up (KongaTime, MIT, Zakuro too)

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};

use zakuro_gpu::backend::vulkan::VulkanPresenter;
use zakuro_gpu::backend::{Overlay, Presenter, ScreenFilter, ScreenImage};

use crate::services::hid::{InputState, PadState};
use crate::{loader, Config, FrameOutcome, System};

extern "C" {
    /// the PS5's start-up screen covers the app till it's hidden; entry.c hides it before the game loads, which can
    /// leave the app behind it (the TV on the home screen's background), so it's hidden again once there's a picture
    fn sceSystemServiceHideSplashScreen() -> i32;
    fn zakuro_ps5_log(message: *const c_char);
    fn zakuro_ps5_game_code(
        abi: *mut u32,
        entries: *mut *const c_void,
        count: *mut u32,
        modules: *mut *const c_void,
        module_count: *mut u32,
        generation: *mut u32,
        origins: *mut *const c_void,
    ) -> i32;
    /// the game the separate code file is from, 0 when the code is built into the app
    fn zakuro_ps5_game_code_id() -> u64;
    fn zakuro_ps5_vulkan_resolver() -> *mut c_void;
    fn zakuro_ps5_pad_open() -> i32;
    fn zakuro_ps5_pad_poll(handle: i32, sample: *mut Sample);
    fn zakuro_ps5_pad_close(handle: i32);
    fn zakuro_ps5_pad_motors(handle: i32, large: u8, small: u8) -> i32;
    fn zakuro_ps5_pad_light(handle: i32, red: u8, green: u8, blue: u8) -> i32;
    fn zakuro_ps5_pad_triggers(handle: i32, mode: u32, first: u8, second: u8, third: u8) -> i32;
    fn zakuro_ps5_audio_start() -> i32;
    fn zakuro_ps5_audio_push(samples: *const i16, count: usize);
    fn zakuro_ps5_audio_queued() -> u32;
    fn zakuro_ps5_audio_stop();
}

/// straight to storage, the caller waits for it: while the app starts and ends, so the last line outlives a crash
fn report_now(message: &str) {
    if let Ok(message) = CString::new(message) {
        unsafe { zakuro_ps5_log(message.as_ptr()) };
    }
}

/// while the game runs: storage takes milliseconds a line, so another thread writes what's there in one go. The picture never waits
static LATER: std::sync::Mutex<Option<std::sync::mpsc::SyncSender<String>>> = std::sync::Mutex::new(None);

fn report(message: &str) {
    let later = LATER.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    match &*later {
        // full, a line is lost rather than waited for
        Some(lines) => drop(lines.try_send(message.to_owned())),
        None => {
            drop(later);
            report_now(message);
        }
    }
}

/// from here on lines are written by the side, till it's dropped: what's left is written then
struct Aside(Option<std::thread::JoinHandle<()>>);

impl Aside {
    fn begin() -> Aside {
        let (lines, written) = std::sync::mpsc::sync_channel::<String>(1024);
        let thread = std::thread::Builder::new().name("log".into()).stack_size(1 << 18).spawn(move || {
            while let Ok(first) = written.recv() {
                report_now(&together(first, written.try_iter().take(255)));
                // the next ones gather meanwhile
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
        });
        match thread {
            Ok(thread) => {
                *LATER.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(lines);
                Aside(Some(thread))
            }
            Err(_) => Aside(None),
        }
    }
}

impl Drop for Aside {
    fn drop(&mut self) {
        *LATER.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        if let Some(thread) = self.0.take() {
            let _ = thread.join();
        }
    }
}

/// lines as one text, the same one again and again only counted
fn together(first: String, more: impl Iterator<Item = String>) -> String {
    let (mut text, mut last, mut again) = (first.clone(), first, 0);
    for line in more {
        if line == last {
            again += 1;
            continue;
        }
        if again > 0 {
            text += &format!(" (and {again} more)");
            again = 0;
        }
        text.push('\n');
        text += &line;
        last = line;
    }
    if again > 0 {
        text += &format!(" (and {again} more)");
    }
    text
}

#[cfg(test)]
mod log_tests {
    #[test]
    fn the_same_line_is_only_counted() {
        let of = |lines: &[&str]| super::together(lines[0].into(), lines[1..].iter().map(|line| line.to_string()));
        assert_eq!(of(&["a"]), "a");
        assert_eq!(of(&["a", "a", "a", "b", "a"]), "a (and 2 more)\nb\na");
        assert_eq!(of(&["a", "b", "b"]), "a\nb (and 1 more)");
    }
}

struct PadLog;

impl log::Log for PadLog {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        // a file called zakuro-debug-cue in the app's folder adds the block cue's own workings (for tests)
        (metadata.level() <= log::Level::Info && (!metadata.target().starts_with("cranelift") || metadata.level() <= log::Level::Warn))
            || (metadata.target().ends_with("sticker_star") && DEBUG_CUE.load(std::sync::atomic::Ordering::Relaxed))
    }

    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            report(&format!("{}: {}", record.target(), record.args()));
        }
    }

    fn flush(&self) {}
}

static LOG: PadLog = PadLog;

/// a row of the PS5 app's own settings: the desktop app's Settings window, the parts a PS5 has
pub struct AppRow {
    pub key: &'static str,
    pub label: &'static str,
    pub choices: &'static [&'static str],
    pub default: u8,
    pub note: &'static str,
}

/// the app's settings, kept in <data>/ps5-settings.txt as key = number lines
pub const APP_ROWS: &[AppRow] = &[
    AppRow { key: "layout", label: "Screens", choices: &["Smart (follows the game)", "Both, stacked", "Both, side by side", "Top screen only", "Large top, small bottom"], default: 0,
        note: "How the two 3DS screens sit on the TV. Smart shows what the game needs (the remaster's one-screen layout must be on). Changes at once." },
    AppRow { key: "filter", label: "Picture filter", choices: &["Smooth", "Sharp", "Pixels"], default: 0,
        note: "Smooth blends the picture, Sharp keeps edges crisp, Pixels shows square pixels. Changes at once." },
    AppRow { key: "integer", label: "Whole-number scaling", choices: &["Off", "On"], default: 0,
        note: "On: the screens are only scaled by whole numbers, so every pixel is the same size (with borders). Changes at once." },
    AppRow { key: "resolution", label: "Resolution", choices: &["1x (3DS, 240p)", "2x (480p)", "3x (720p)", "5x (1200p, for 1080p TVs)", "6x (1440p)", "9x (4K)"], default: 4,
        note: "How sharp the game's 3D is drawn. From the next start." },
    AppRow { key: "interpolate", label: "Frame interpolation", choices: &["Off", "On"], default: 0,
        note: "Smooths a 30 fps game's motion by adding in-between frames. From the next start." },
    AppRow { key: "texture_packs", label: "Texture packs", choices: &["Off", "On"], default: 1,
        note: "The texture packs you installed. Off: the game's own pictures. From the next start." },
    AppRow { key: "romfs_mods", label: "Game file mods", choices: &["Off", "On"], default: 1,
        note: "Mods that replace the game's files (look, music, boss defense...). Off: the game's own files. From the next start." },
    AppRow { key: "language", label: "Language", choices: &["English", "French", "German", "Italian", "Spanish"], default: 0,
        note: "The console language the game reads, for games that have it. From the next start." },
    AppRow { key: "volume", label: "Volume", choices: &["Mute", "10%", "20%", "30%", "40%", "50%", "60%", "70%", "80%", "90%", "100%"], default: 10,
        note: "The game's sound. Changes at once." },
    AppRow { key: "buttons", label: "Button layout", choices: &["Nintendo: Circle is A", "PlayStation: Cross is A"], default: 1,
        note: "Which button is the 3DS's A (confirm) and which is B (back), in the game and in this menu. Changes at once." },
    AppRow { key: "invert_x", label: "Invert left stick left/right", choices: &["Off", "On"], default: 0, note: "Changes at once." },
    AppRow { key: "invert_y", label: "Invert left stick up/down", choices: &["Off", "On"], default: 0, note: "Changes at once." },
    AppRow { key: "show_fps", label: "Show FPS", choices: &["Off", "On"], default: 0, note: "Frames a second in the top left corner. Changes at once." },
];

static APP: std::sync::Mutex<Option<(PathBuf, Vec<u8>)>> = std::sync::Mutex::new(None);

/// the app's settings read from <data>/ps5-settings.txt, the defaults where it says nothing (the resolution's
/// from the old zakuro-resolution.txt then, if there is one)
fn load_app(data_dir: &Path) {
    let file = data_dir.join("ps5-settings.txt");
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let values = APP_ROWS
        .iter()
        .map(|row| {
            let said = text.lines().filter_map(|line| line.split_once('=')).find(|(key, _)| key.trim() == row.key).and_then(|(_, value)| value.trim().parse::<u8>().ok());
            let old = (row.key == "resolution")
                .then(|| std::fs::read_to_string("/app0/zakuro-resolution.txt").ok().and_then(|text| text.trim().parse::<u8>().ok()))
                .flatten()
                .map(|scale| scale.clamp(1, 5) - 1);
            said.or(old).unwrap_or(row.default).min(row.choices.len() as u8 - 1)
        })
        .collect();
    *APP.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((file, values));
}

/// one of the app's settings, the choice's number
pub fn app(key: &str) -> u8 {
    let at = APP_ROWS.iter().position(|row| row.key == key);
    let guard = APP.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    match (at, guard.as_ref()) {
        (Some(at), Some((_, values))) => values[at],
        (Some(at), None) => APP_ROWS[at].default,
        _ => 0,
    }
}

/// one of the app's settings changed and kept
pub fn set_app(key: &str, value: u8) {
    let Some(at) = APP_ROWS.iter().position(|row| row.key == key) else { return };
    let mut guard = APP.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some((file, values)) = guard.as_mut() else { return };
    values[at] = value.min(APP_ROWS[at].choices.len() as u8 - 1);
    let text: String = APP_ROWS.iter().zip(values.iter()).map(|(row, value)| format!("{} = {value}\n", row.key)).collect();
    if let Err(error) = std::fs::write(&*file, text) {
        report(&format!("the settings weren't saved: {error}"));
    }
}

/// the app's Circle and Cross as the game's A and B: swapped w/ the PlayStation layout
fn swap_confirm(buttons: u32) -> u32 {
    if app("buttons") == 0 {
        return buttons;
    }
    let (circle, cross) = (buttons & button::CIRCLE != 0, buttons & button::CROSS != 0);
    let mut out = buttons & !(button::CIRCLE | button::CROSS);
    if circle {
        out |= button::CROSS;
    }
    if cross {
        out |= button::CIRCLE;
    }
    out
}

static DEBUG_CUE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// what a program linking the core in adds to the game on the PS5 (the remaster, in the zakuro-ps5 crate)
pub trait Extras {
    /// once the game is loaded
    fn start(&mut self, _system: &mut System, _data_dir: &Path) {}
    /// the 3DS's buttons as the DualSense gives them, before the frame, to change; buttons are the DualSense's own
    /// (the button module's bits)
    fn input(&mut self, _system: &mut System, _buttons: u32, _input: &mut InputState) {}
    /// while true the game stands still (a menu that pauses it)
    fn paused(&self) -> bool {
        false
    }
    /// how the screens are laid out, when that changes: the arrangement, their turn and the top screen's width
    fn view(&mut self) -> Option<(zakuro_gpu::ScreenLayout, zakuro_gpu::ScreenOrientation, f32)> {
        None
    }
    /// what to draw over the game, in the picture's pixels (width by height)
    fn overlay(&mut self, _width: u32, _height: u32) -> Option<Overlay> {
        None
    }
    /// after each frame, saying what the DualSense does
    fn frame(&mut self, _system: &mut System, _frame: u64, _effects: &mut Effects) {}
    /// how many of the game's frames run for each one shown: more is fast forward, w/o sound
    fn speed(&self) -> u32 {
        1
    }
}

/// the game w/ nothing added
pub struct NoExtras;
impl Extras for NoExtras {}

/// the DualSense's own features, asked for by a frame: each stays as it is when it's None
#[derive(Default)]
pub struct Effects {
    /// the big and the small motor (0 to 255), for so many milliseconds
    pub rumble: Option<(u8, u8, u32)>,
    pub light: Option<[u8; 3]>,
    /// both adaptive triggers
    pub triggers: Option<Trigger>,
}

/// what the adaptive triggers do (scePadSetTriggerEffect's modes; positions 0 to 9, strengths 1 to 8)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trigger {
    Off,
    /// resistance from position on
    Feedback { position: u8, strength: u8 },
    /// shaking from position on
    Vibration { position: u8, amplitude: u8, frequency: u8 },
}

/// the game, its update, its PS5 file and the data folder, from entry.c's main
///
/// # Safety
/// game and data_dir are C strings, update and code C strings or null
#[cfg(not(feature = "ps5-extras"))]
#[no_mangle]
pub unsafe extern "C" fn zakuro_ps5_main(game: *const c_char, update: *const c_char, code: *const c_char, data_dir: *const c_char) -> c_int {
    unsafe { main_with(game, update, code, data_dir, &mut NoExtras) }
}

/// zakuro_ps5_main w/ extras
///
/// # Safety
/// as zakuro_ps5_main
pub unsafe fn main_with(game: *const c_char, update: *const c_char, code: *const c_char, data_dir: *const c_char, extras: &mut dyn Extras) -> c_int {
    let path = |text: *const c_char| (!text.is_null()).then(|| PathBuf::from(unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned()));
    let (Some(game), Some(data_dir)) = (path(game), path(data_dir)) else { return 3 };
    let (update, code) = (path(update), path(code));
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&game, update, code, &data_dir, extras))) {
        Ok(Ok(())) => 0,
        Ok(Err(error)) => {
            report(&format!("stopped: {error}"));
            1
        }
        Err(_) => {
            report("stopped: a Rust panic");
            2
        }
    }
}

/// what entry.c's zakuro_ps5_pad_poll fills in
#[repr(C)]
#[derive(Clone, Copy)]
struct Sample {
    buttons: u32,
    lx: u8,
    ly: u8,
    rx: u8,
    ry: u8,
    l2: u8,
    r2: u8,
    /// radians a second: pitch, yaw, roll
    gyro: [f32; 3],
    /// the first finger, in the touchpad's 1920x1080 grid, when touches > 0
    touch_x: u16,
    touch_y: u16,
    touches: u8,
}

impl Default for Sample {
    fn default() -> Self {
        Sample { buttons: 0, lx: 128, ly: 128, rx: 128, ry: 128, l2: 0, r2: 0, gyro: [0.0; 3], touch_x: 0, touch_y: 0, touches: 0 }
    }
}

/// DualSense buttons, as scePad reports them
pub mod button {
    pub const L3: u32 = 0x0000_0002;
    pub const R3: u32 = 0x0000_0004;
    pub const OPTIONS: u32 = 0x0000_0008;
    pub const UP: u32 = 0x0000_0010;
    pub const RIGHT: u32 = 0x0000_0020;
    pub const DOWN: u32 = 0x0000_0040;
    pub const LEFT: u32 = 0x0000_0080;
    pub const L1: u32 = 0x0000_0400;
    pub const R1: u32 = 0x0000_0800;
    pub const TRIANGLE: u32 = 0x0000_1000;
    pub const CIRCLE: u32 = 0x0000_2000;
    pub const CROSS: u32 = 0x0000_4000;
    pub const SQUARE: u32 = 0x0000_8000;
    pub const TOUCHPAD: u32 = 0x0010_0000;
}

struct Pad {
    handle: i32,
    sample: Sample,
}

impl Pad {
    fn open() -> Result<Pad, String> {
        let handle = unsafe { zakuro_ps5_pad_open() };
        if handle < 0 {
            return Err(format!("the DualSense couldn't be opened ({handle:#x})"));
        }
        Ok(Pad { handle, sample: Sample::default() })
    }

    fn poll(&mut self) -> Sample {
        unsafe { zakuro_ps5_pad_poll(self.handle, &mut self.sample) };
        self.sample
    }
}

impl Drop for Pad {
    fn drop(&mut self) {
        unsafe { zakuro_ps5_pad_close(self.handle) };
    }
}

fn axis(value: u8) -> f32 {
    let centred = (f32::from(value) - 128.0) / 127.0;
    if centred.abs() < 0.12 { 0.0 } else { centred.clamp(-1.0, 1.0) }
}

/// the 3DS's buttons from the DualSense's, Nintendo's layout: Circle is A, Cross is B,
/// Triangle is X, Square is Y, the touchpad's finger touches the bottom screen
fn console_input(sample: &Sample) -> InputState {
    let held = |bit: u32| sample.buttons & bit != 0;
    let mut input = InputState { circle_x: axis(sample.lx), circle_y: -axis(sample.ly), c_stick_x: axis(sample.rx), c_stick_y: -axis(sample.ry), ..InputState::default() };
    for (bit, pad) in [
        (button::OPTIONS, PadState::START),
        (button::UP, PadState::UP),
        (button::RIGHT, PadState::RIGHT),
        (button::DOWN, PadState::DOWN),
        (button::LEFT, PadState::LEFT),
        (button::L1, PadState::L),
        (button::R1, PadState::R),
        (button::CIRCLE, PadState::A),
        (button::CROSS, PadState::B),
        (button::TRIANGLE, PadState::X),
        (button::SQUARE, PadState::Y),
    ] {
        if held(bit) {
            input.buttons |= pad;
        }
    }
    // the touchpad's click is the program's (the remaster menu), the touchpad itself is the touch screen
    if sample.l2 >= 64 {
        input.buttons |= PadState::ZL;
    }
    if sample.r2 >= 64 {
        input.buttons |= PadState::ZR;
    }
    for (pushed, pad) in [
        (input.circle_x > 0.5, PadState::CIRCLE_RIGHT),
        (input.circle_x < -0.5, PadState::CIRCLE_LEFT),
        (input.circle_y > 0.5, PadState::CIRCLE_UP),
        (input.circle_y < -0.5, PadState::CIRCLE_DOWN),
    ] {
        if pushed {
            input.buttons |= pad;
        }
    }
    if sample.touches > 0 {
        let x = u32::from(sample.touch_x.min(1919)) * 320 / 1920;
        let y = u32::from(sample.touch_y.min(1079)) * 240 / 1080;
        input.touch = Some((x as u16, y as u16));
    }
    input
}

/// the game's 32,728 Hz sound to 48 kHz, its pace nudged by up to half a percent to keep the queue steady
struct Sound {
    started: bool,
    previous: Option<[i16; 2]>,
    phase: f64,
    out: Vec<[i16; 2]>,
}

impl Sound {
    fn start() -> Sound {
        let status = unsafe { zakuro_ps5_audio_start() };
        if status < 0 {
            report(&format!("no sound: sceAudioOut said {status:#x}"));
        }
        Sound { started: status >= 0, previous: None, phase: 0.0, out: Vec::with_capacity(2048) }
    }

    fn push(&mut self, samples: &[[i16; 2]]) {
        if !self.started {
            return;
        }
        const TARGET: f64 = 3600.0;
        let queued = f64::from(unsafe { zakuro_ps5_audio_queued() });
        let step = 32_728.498 / 48_000.0 * (1.0 + 0.005 * ((queued - TARGET) / TARGET).clamp(-1.0, 1.0));
        self.out.clear();
        for &next in samples {
            if let Some(previous) = self.previous {
                while self.phase < 1.0 {
                    self.out.push(std::array::from_fn(|channel| {
                        let from = f64::from(previous[channel]);
                        (from + (f64::from(next[channel]) - from) * self.phase).round() as i16
                    }));
                    self.phase += step;
                }
                self.phase -= 1.0;
            }
            self.previous = Some(next);
        }
        // the settings menu's Volume, in tenths
        let volume = i32::from(app("volume").min(10));
        if volume < 10 {
            for frame in &mut self.out {
                for sample in frame.iter_mut() {
                    *sample = (i32::from(*sample) * volume / 10) as i16;
                }
            }
        }
        if !self.out.is_empty() {
            unsafe { zakuro_ps5_audio_push(self.out.as_ptr().cast(), self.out.len()) };
        }
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        if self.started {
            unsafe { zakuro_ps5_audio_stop() };
        }
    }
}

/// a screen as the presenter takes it, the renderer's own image when it drew on the GPU
fn shown(system: &mut System, screen: zakuro_common::Screen) -> (crate::Screen, Option<zakuro_gpu::GpuScreen>) {
    if let Some(gpu) = system.gpu_screen(screen) {
        let scale = system.gpu.scale();
        return ((std::sync::Arc::new(Vec::new()), screen.width() * scale, screen.height() * scale), Some(gpu));
    }
    (system.read_screen_scaled(screen), None)
}

fn run(game: &Path, update: Option<PathBuf>, code: Option<PathBuf>, data_dir: &Path, extras: &mut dyn Extras) -> Result<(), Box<dyn std::error::Error>> {
    if log::set_logger(&LOG).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    if Path::new("/app0/zakuro-debug-cue").exists() {
        DEBUG_CUE.store(true, std::sync::atomic::Ordering::Relaxed);
        log::set_max_level(log::LevelFilter::Debug);
    }
    // zakuro-step.txt (read by entry.c): 2 stops here, 3 once the graphics driver is up
    let step: u32 = std::env::var("ZAKURO_PS5_STEP").ok().and_then(|step| step.parse().ok()).unwrap_or(0);
    report(&format!("the emulator started, game {}", game.display()));
    if step == 2 {
        report("step 2 done: stopping before the graphics driver");
        return Ok(());
    }
    report("starting the graphics driver");
    // the PS5's GPU shades the 3DS's vertices far faster than its CPU, and RADV calls it integrated,
    // which would otherwise keep them on the CPU (the Kid Icarus port's finding)
    // a PS5 title has no HOME or XDG folders: the shader cache goes beside the saves
    unsafe {
        std::env::set_var("ZAKURO_GPU_SHADERS", "1");
        std::env::set_var("XDG_CACHE_HOME", data_dir.join("cache"));
    }
    let mut presenter = unsafe { VulkanPresenter::new_direct_display_from(zakuro_ps5_vulkan_resolver()) }?;
    report(&format!("picture: {}", presenter.name()));
    if step == 3 {
        report("step 3 done: the graphics driver started, stopping before the game");
        return Ok(());
    }
    let mut pad = Pad::open()?;
    let mut sound = Sound::start();
    let device = presenter.shared_device().ok_or("the Vulkan device can't be shared with the renderer")?;
    // how many times the 3DS's size it draws at: 1 unless zakuro-resolution.txt in the app folder says 1 to 8
    // the settings menu's Resolution (zakuro-resolution.txt in the app folder when it was never set)
    load_app(data_dir);
    let scale = [1, 2, 3, 5, 6, 9][usize::from(app("resolution")).min(5)];
    report(&format!("drawing at {scale}x"));
    // zakuro-cpu-shaders in the app folder: the game's vertex shaders run on the CPU, as on a PC w/ an integrated GPU
    if std::path::Path::new("/app0/zakuro-cpu-shaders").exists() {
        // safe: no other thread runs yet
        unsafe { std::env::set_var("ZAKURO_CPU_SHADERS", "1") };
        report("vertex shaders on the CPU");
    }
    // zakuro-pack-hits in the app folder: each texture pack picture is logged the first time it's used
    if std::path::Path::new("/app0/zakuro-pack-hits").exists() {
        // safe: no other thread reads the environment
        unsafe { std::env::set_var("ZAKURO_PACK_HITS", "1") };
    }
    // zakuro-dump-textures in the app folder: the game's textures are saved to zakuro-data/texdump as they're first drawn
    if std::path::Path::new("/app0/zakuro-dump-textures").exists() {
        let _ = std::fs::create_dir_all("/app0/zakuro-data/texdump");
        // safe: no other thread reads the environment
        unsafe { std::env::set_var("ZAKURO_DUMP_TEXTURES", "/app0/zakuro-data/texdump") };
    }
    // the game's own code, recompiled ahead of time on the player's computer and linked into their eboot.bin
    // (ps5/wsl/04-game-code.sh): the PS5 can't load a library or make code at run time, so this is how it runs fast
    let linked = {
        let (mut abi, mut entries, mut count, mut modules, mut module_count, mut generation, mut origins) =
            (0, std::ptr::null(), 0, std::ptr::null(), 0, 0, std::ptr::null());
        // safe: entry.c fills these from the recompiler's tables, linked in w/ the app
        let present = unsafe {
            zakuro_ps5_game_code(&mut abi, &mut entries, &mut count, &mut modules, &mut module_count, &mut generation, &mut origins)
        } != 0;
        if present {
            let program_id = zakuro_fs::Title::load(game)?.program_id();
            report(&format!("the game's code is linked in: {count} functions, for {program_id:016X} if the game is"));
            // safe: entry.c only reads a number
            let from = unsafe { zakuro_ps5_game_code_id() };
            // another region's or game's code would run the wrong functions
            let wrong = from != 0 && from != program_id;
            if wrong {
                report(&format!("the game's code file is for {from:016X}, not this game: it isn't used"));
            }
            // safe: the tables are 3dsrecomp's, for the code linked in beside them
            (!wrong).then(|| unsafe { crate::recompiled::Linked::new(program_id, abi, entries, count, modules, module_count).with_origins(generation, origins) })
        } else {
            None
        }
    };
    let config = Config {
        linked,
        device: Some(device),
        hardware_renderer: true,
        resolution: scale,
        recompiled: code.clone(),
        update,
        data_dir: Some(data_dir.to_path_buf()),
        texture_packs: app("texture_packs") == 1,
        romfs_mods: app("romfs_mods") == 1,
        // they go into the levels before the game starts
        moons: std::fs::read_to_string(data_dir.join("mario-3d-land-ps5.txt")).is_ok_and(|text| ["odyssey_moons = 1", "odyssey_moves = 2"].iter().all(|line| text.lines().any(|have| have.trim() == *line))),
        enemies: std::fs::read_to_string(data_dir.join("mario-3d-land-ps5.txt")).map_or(0, |text| crate::switches::Switches::load(|key| text.lines().filter_map(|line| line.split_once('=')).find(|(name, _)| name.trim() == key).map(|(_, value)| value.trim() != "0")).enemies()),
        bosses: std::fs::read_to_string(data_dir.join("mario-3d-land-ps5.txt")).is_ok_and(|text| ["new_bosses = 1", "odyssey_moves = 2"].iter().all(|line| text.lines().any(|have| have.trim() == *line))).then(|| data_dir.join("odyssey")),
        lines: std::fs::read_to_string(data_dir.join("mario-3d-land-ps5.txt")).is_ok_and(|text| ["power_lines = 1", "odyssey_moves = 2"].iter().all(|line| text.lines().any(|have| have.trim() == *line))).then(|| data_dir.join("odyssey")),
        zippers: std::fs::read_to_string(data_dir.join("mario-3d-land-ps5.txt")).is_ok_and(|text| ["zippers = 1", "odyssey_moves = 2"].iter().all(|line| text.lines().any(|have| have.trim() == *line))).then(|| data_dir.join("odyssey")),
        old_school: std::fs::read_to_string(data_dir.join("mario-3d-land-ps5.txt")).is_ok_and(|text| ["old_school = 1", "odyssey_moves = 2"].iter().all(|line| text.lines().any(|have| have.trim() == *line))).then(|| data_dir.join("odyssey")),
        kingdoms: std::fs::read_to_string(data_dir.join("mario-3d-land-ps5.txt")).is_ok_and(|text| ["odyssey_kingdoms = 1", "odyssey_moons = 1", "odyssey_moves = 2"].iter().all(|line| text.lines().any(|have| have.trim() == *line))).then(|| data_dir.join("odyssey")),
        interpolate: app("interpolate") == 1,
        language: [1, 2, 3, 4, 5][usize::from(app("language")).min(4)],
        ..Config::default()
    };
    report(&format!("loading {}", game.display()));
    let mut system = loader::load(game, config)?;
    report("the game is loaded");
    report(match (&code, system.recompiled.is_some()) {
        (_, true) => "the game's own code is in use: full speed",
        (Some(_), false) => "the PS5 file didn't load: the interpreter runs the game, slowly",
        (None, _) => "no PS5 file: the interpreter runs the game, slowly",
    });
    extras.start(&mut system, data_dir);
    let mut tape = option_env!("ZAKURO_TEST_AUTOPLAY").and_then(|_| std::fs::File::create(data_dir.join("shot-pictures/sound.raw")).ok()).map(std::io::BufWriter::new);
    let screen_size = presenter.size();
    let overlay = Overlay::default();
    let mut frames: u64 = 0;
    // the frame the rumble stops at, and the triggers and light as they were set last
    let (mut rumble_until, mut triggers, mut light) = (None::<u64>, Trigger::Off, [0u8; 3]);
    let mut shown_scaling = (0u8, false);
    // test builds: how evenly frames reach the display, and how long the game's own work takes, for the log
    let mut handed = std::time::Instant::now();
    let (mut gaps, mut work) = (Vec::<f32>::new(), Vec::<f32>::new());
    let mut _aside = None;
    loop {
        let began = std::time::Instant::now();
        let sample = pad.poll();
        // Options + the touchpad's click: back to the home screen
        if sample.buttons & button::OPTIONS != 0 && sample.buttons & button::TOUCHPAD != 0 {
            report(&format!("quit after {frames} frames"));
            return Ok(());
        }
        // TODO(PS5): R3 + Right opens the Remaster menu (it lives in the desktop crate, `zakuro`, today)
        let _menu_combo = sample.buttons & button::R3 != 0 && sample.buttons & button::RIGHT != 0;
        let _ = button::L3;
        let sample = Sample { buttons: swap_confirm(sample.buttons), ..sample };
        let mut input = console_input(&sample);
        if app("invert_x") == 1 {
            input.circle_x = -input.circle_x;
        }
        if app("invert_y") == 1 {
            input.circle_y = -input.circle_y;
        }
        extras.input(&mut system, sample.buttons, &mut input);
        system.set_input(input);
        let paused = extras.paused();
        // the first frames one by one, to see where a crash comes
        let early = frames < 5 || (frames < 600 && frames % 60 == 0);
        if early {
            report(&format!("frame {frames}: running"));
        }
        // step 4: about ten seconds of the game, then back to the home screen
        if step == 4 && frames >= 600 {
            report("step 4 done: 600 frames ran");
            return Ok(());
        }
        // fast forward: the frames in between run w/o being shown or heard
        if !paused {
            for _ in 1..extras.speed().clamp(1, 8) {
                if system.run_frame() != FrameOutcome::Completed {
                    break;
                }
                let _ = system.take_audio();
            }
        }
        match if paused { FrameOutcome::Completed } else { system.run_frame() } {
            FrameOutcome::Completed => {}
            FrameOutcome::Exited => {
                report(&format!("the game closed itself after {frames} frames"));
                return Ok(());
            }
            FrameOutcome::Faulted => return Err(format!("the game stopped on an error after {frames} frames").into()),
        }
        if early {
            report(&format!("frame {frames}: emulated, drawing it"));
        }
        let played = began.elapsed();
        let mut effects = Effects::default();
        if !paused {
            extras.frame(&mut system, frames, &mut effects);
        }
        let scaling = (app("filter"), app("integer") == 1);
        if scaling != shown_scaling {
            let filter = [ScreenFilter::Smooth, ScreenFilter::Sharp, ScreenFilter::Pixels][usize::from(scaling.0).min(2)];
            presenter.set_scaling(filter, scaling.1);
            shown_scaling = scaling;
        }
        if let Some((layout, orientation, width)) = extras.view() {
            presenter.set_layout(layout);
            presenter.set_orientation(orientation);
            presenter.set_top_width(width);
        }
        if let Some((large, small, ms)) = effects.rumble {
            let said = unsafe { zakuro_ps5_pad_motors(pad.handle, large, small) };
            if said < 0 || rumble_until.is_none() {
                report(&format!("rumble {large} {small} for {ms} ms: {said:#x}"));
            }
            rumble_until = Some(frames + u64::from(ms).div_ceil(16).max(1));
        } else if rumble_until.is_some_and(|until| frames >= until) {
            unsafe { zakuro_ps5_pad_motors(pad.handle, 0, 0) };
            rumble_until = None;
        }
        if let Some(next) = effects.triggers.filter(|next| *next != triggers) {
            let (mode, a, b, c) = match next {
                Trigger::Off => (0, 0, 0, 0),
                Trigger::Feedback { position, strength } => (1, position, strength, 0),
                Trigger::Vibration { position, amplitude, frequency } => (3, position, amplitude, frequency),
            };
            let said = unsafe { zakuro_ps5_pad_triggers(pad.handle, mode, a, b, c) };
            report(&format!("adaptive triggers {next:?}: {said:#x}"));
            triggers = next;
        }
        if let Some(next) = effects.light.filter(|next| *next != light) {
            let said = unsafe { zakuro_ps5_pad_light(pad.handle, next[0], next[1], next[2]) };
            report(&format!("light bar {next:?}: {said:#x}"));
            light = next;
        }
        if !paused {
            let heard = system.take_audio();
            // a test build writes down what it sends to the TV: 16 bits, both channels
            if option_env!("ZAKURO_TEST_AUTOPLAY").is_some() {
                use std::io::Write;
                if let Some(file) = &mut tape {
                    let _ = file.write_all(&heard.iter().flatten().flat_map(|one| one.to_le_bytes()).collect::<Vec<u8>>());
                }
            }
            sound.push(&heard);
        }
        let done = began.elapsed();
        let (top, bottom) = (shown(&mut system, zakuro_common::Screen::Top), shown(&mut system, zakuro_common::Screen::Bottom));
        let (((top_pixels, top_width, top_height), top_gpu), ((bottom_pixels, bottom_width, bottom_height), bottom_gpu)) = (top, bottom);
        let empty = ScreenImage { width: 0, height: 0, pixels: &[], gpu: None };
        if option_env!("ZAKURO_TEST_AUTOPLAY").is_some() {
            work.push(began.elapsed().as_secs_f32() * 1000.0);
        }
        presenter.present(
            ScreenImage { width: top_width, height: top_height, pixels: &top_pixels, gpu: top_gpu },
            ScreenImage { width: bottom_width, height: bottom_height, pixels: &bottom_pixels, gpu: bottom_gpu },
            empty,
            extras.overlay(screen_size.0, screen_size.1).as_ref().unwrap_or(&overlay),
        )?;
        // a picture that stood still long enough to see says what took so long
        let whole = began.elapsed();
        if whole.as_millis() >= 60 && frames >= 5 {
            let ms = |time: std::time::Duration| time.as_secs_f32() * 1000.0;
            report(&format!("slow: frame {frames} took {:.0} ms: the game {:.0}, ours {:.0}, the picture {:.0}", ms(whole), ms(played), ms(done - played), ms(whole - done)));
        }
        if option_env!("ZAKURO_TEST_AUTOPLAY").is_some() {
            gaps.push(handed.elapsed().as_secs_f32() * 1000.0);
            handed = std::time::Instant::now();
            if gaps.len() == 1800 {
                gaps.sort_by(f32::total_cmp);
                work.sort_by(f32::total_cmp);
                let at = |of: &[f32], part: usize| of[(of.len() * part / 1000).min(of.len() - 1)];
                let late = gaps.iter().filter(|gap| **gap > 25.0).count();
                report(&format!(
                    "pacing: gaps 1% {:.1} half {:.1} 99% {:.1} most {:.1} ms, {late} late; work half {:.1} 90% {:.1} 99% {:.1} most {:.1} ms",
                    at(&gaps, 10), at(&gaps, 500), at(&gaps, 990), at(&gaps, 1000), at(&work, 500), at(&work, 900), at(&work, 990), at(&work, 1000)
                ));
                gaps.clear();
                work.clear();
            }
        }
        if early {
            report(&format!("frame {frames}: shown"));
        }
        if frames == 0 || frames == 60 {
            // safe: a system call w/ no arguments
            let hidden = unsafe { sceSystemServiceHideSplashScreen() };
            report(&format!("start-up screen hidden after frame {frames}: {hidden:#x}"));
        }
        frames += 1;
        // the first frames are written while they're waited for, in case one of them crashes
        if frames == 5 {
            _aside = Some(Aside::begin());
        }
        // the first minute only, to see how a start went
        if frames % 600 == 0 && frames <= 3600 {
            report(&format!("{frames} frames"));
        }
    }
}
