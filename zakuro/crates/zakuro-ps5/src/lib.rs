//! the PS5 app's Rust half for Super Mario 3D Land. entry.c calls zakuro_ps5_main, which runs the core's PS5
//! runner w/ a smart layout (land.rs: the screens follow the game), modern controls (the right stick turns the camera, L2 or R2
//! uses the spare item, always run) and a controller menu (cheats, display, controls, save states, the app's settings).
//! The touchpad's click opens and closes the menu, clicking the right stick shows both screens.

#[path = "../../zakuro/src/smart_layout.rs"]
#[allow(dead_code)]
mod smart_layout;
#[path = "../../zakuro/src/pad_panel.rs"]
#[allow(dead_code)]
mod pad_panel;
mod land;
mod menu;
#[path = "../../zakuro/src/hud.rs"]
mod hud;
mod settings;
#[cfg(test)]
mod pc_test;

/// the controller menu's buttons for pad_panel.rs (the desktop app's are gilrs')
#[allow(dead_code)]
mod pad_button {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Button {
        South,
        East,
        West,
        Start,
        DPadUp,
        DPadDown,
        DPadLeft,
        DPadRight,
        LeftTrigger,
        RightTrigger,
    }
}

use std::ffi::{c_char, c_int};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

use zakuro_core::backstage::{self, Page};
use zakuro_core::freecam::{Boss, Mode};
use zakuro_core::odyssey::{self, Moves};
use zakuro_core::ps5::{app, button, set_app, Effects, Extras, APP_ROWS};
use zakuro_core::services::hid::{InputState, PadState};
use zakuro_core::switches::{self, Item, Switches};
use zakuro_core::System;
use zakuro_gpu::{Overlay, ScreenLayout, ScreenOrientation};

use pad_panel::Row;

/// the game, its update, its PS5 file and the data folder, from entry.c's main
///
/// # Safety
/// game and data_dir are C strings, update and code C strings or null
#[no_mangle]
pub unsafe extern "C" fn zakuro_ps5_main(game: *const c_char, update: *const c_char, code: *const c_char, data_dir: *const c_char) -> c_int {
    let mut extras = Land::default();
    // test builds only (built w/ ZAKURO_TEST_AUTOPLAY): w/ a folder called test-data in the data folder, that's the
    // data folder instead, so a playtest has its own saves, states and settings and never opens the player's
    let test_dir = option_env!("ZAKURO_TEST_AUTOPLAY").and_then(|_| {
        let dir = Path::new(unsafe { std::ffi::CStr::from_ptr(data_dir) }.to_str().ok()?).join("test-data");
        dir.is_dir().then(|| std::ffi::CString::new(dir.to_str()?).ok()).flatten()
    });
    let data_dir = test_dir.as_ref().map_or(data_dir, |dir| dir.as_ptr());
    unsafe { zakuro_core::ps5::main_with(game, update, code, data_dir, &mut extras) }
}

/// the screens w/ the smart layout off, as the desktop app names them
const LAYOUTS: [(ScreenLayout, &str); 5] = [
    (ScreenLayout::Stacked, "Top over bottom"),
    (ScreenLayout::SideBySide, "Side by side"),
    (ScreenLayout::TopOnly, "Top only"),
    (ScreenLayout::BottomOnly, "Bottom only"),
    (ScreenLayout::LargeTop, "Large top"),
];
/// the top screen's shape: its width at 240 high
const SHAPES: [(f32, &str); 3] = [(400.0, "Console"), (240.0 * 16.0 / 9.0, "16:9"), (560.0, "21:9")];
/// Super Mario 3D Land EUR
const LAND_EU: u64 = 0x0004_0000_0005_3F00;
const SPEEDS: [u32; 3] = [1, 2, 4];

/// the Display tab's settings, kept in <data>/mario-3d-land-ps5.txt, the desktop app's per-game ones
#[derive(Debug, Clone)]
struct Display {
    smart: bool,
    layout: u8,
    shape: u8,
    wide_3d: bool,
    /// dash all the time, the dash buttons walk
    always_run: bool,
    /// the right stick turns the camera: 0 off, 1 on, 2 the other way round
    camera: u8,
    /// L2 and R2 use the spare item
    item_button: bool,
    /// Mario moves like in Odyssey: 0 no, 1 yes, 2 yes and w/ the files of the player's own copy
    moves: u8,
    /// a camera of its own on the right stick: 0 the game's, 1 free, 2 behind Mario
    free_camera: u8,
    /// and in the bosses' rooms: 0 the same, 1 from above, 2 the game's own
    boss_camera: u8,
    /// everything else for the game, see zakuro_core::switches, and the groups of its menu that are open
    switches: Switches,
    open: u8,
    /// L1 and L2 in each other's place, R1 and R2 too
    swap: bool,
    /// the controller's motors, off until the player turns them on
    vibration: bool,
}

impl Default for Display {
    fn default() -> Self {
        Display { smart: true, layout: 0, shape: 1, wide_3d: true, always_run: false, camera: 1, item_button: true, moves: 0, free_camera: 0, boss_camera: 0, switches: Switches::default(), open: 1, swap: false, vibration: false }
    }
}

impl Display {
    fn file(data_dir: &Path) -> PathBuf {
        data_dir.join("mario-3d-land-ps5.txt")
    }

    fn load(data_dir: &Path) -> Display {
        let text = std::fs::read_to_string(Display::file(data_dir)).unwrap_or_default();
        let get = |key: &str| text.lines().filter_map(|line| line.split_once('=')).find(|(name, _)| name.trim() == key).and_then(|(_, value)| value.trim().parse::<u8>().ok());
        let default = Display::default();
        Display {
            smart: get("smart_layout").map_or(default.smart, |value| value != 0),
            layout: get("layout").unwrap_or(default.layout).min(LAYOUTS.len() as u8 - 1),
            shape: get("top_shape").unwrap_or(default.shape).min(SHAPES.len() as u8 - 1),
            wide_3d: get("widescreen_3d").map_or(default.wide_3d, |value| value != 0),
            always_run: get("always_run").map_or(default.always_run, |value| value != 0),
            camera: get("camera_stick").unwrap_or(default.camera).min(2),
            item_button: get("item_button").map_or(default.item_button, |value| value != 0),
            moves: get("odyssey_moves").unwrap_or(default.moves).min(2),
            free_camera: get("free_camera").unwrap_or(default.free_camera).min(2),
            boss_camera: get("boss_camera").unwrap_or(default.boss_camera).min(2),
            switches: Switches::load(|key| get(key).map(|value| value != 0)),
            open: get("extras_open").unwrap_or(default.open),
            swap: get("swap_shoulders").map_or(default.swap, |value| value != 0),
            vibration: get("vibration").map_or(default.vibration, |value| value != 0),
        }
    }

    fn save(&self, data_dir: &Path) {
        let mut text = format!(
            "smart_layout = {}\nlayout = {}\ntop_shape = {}\nwidescreen_3d = {}\nalways_run = {}\ncamera_stick = {}\nitem_button = {}\nodyssey_moves = {}\nfree_camera = {}\nboss_camera = {}\nextras_open = {}\nswap_shoulders = {}\nvibration = {}\n",
            u8::from(self.smart),
            self.layout,
            self.shape,
            u8::from(self.wide_3d),
            u8::from(self.always_run),
            self.camera,
            u8::from(self.item_button),
            self.moves,
            self.free_camera,
            self.boss_camera,
            self.open,
            u8::from(self.swap),
            u8::from(self.vibration)
        );
        for (key, on) in self.switches.all() {
            text += &format!("{key} = {}\n", u8::from(on));
        }
        if let Err(error) = std::fs::write(Display::file(data_dir), text) {
            log::warn!("the display settings weren't saved: {error}");
        }
    }

    fn width(&self) -> f32 {
        SHAPES[usize::from(self.shape)].0
    }
}

#[derive(Default)]
struct Land {
    menu: menu::Menu,
    data_dir: Option<PathBuf>,
    program_id: u64,
    display: Display,
    /// what the Odyssey tab says about the moves
    odyssey_note: String,
    smart: smart_layout::Smart,
    /// the screens' arrangement to send the presenter, when it changed
    view: Option<(ScreenLayout, ScreenOrientation, f32)>,
    /// the plain layout to be put on screen again (a setting changed, or the smart layout went off)
    refresh: bool,
    /// both screens side by side (the right stick's click), the bottom one hidden
    inset: bool,
    bottom_off: bool,
    speed: u32,
    place: Option<land::Place>,
    cheats: land::Cheats,
    /// for the log (test builds): when the last 600 frames began, the last frame, and the longest one
    timing: Option<(Instant, Instant, f32, u32)>,
    frame: u64,
    held: u32,
    /// the save state slot the Save here row saves to
    slot: u8,
    fps_count: u32,
    fps_since: Option<Instant>,
    /// for playtesting w/o Remote Play (test builds only), in the data folder: a file called shots saves both screens
    /// as PNGs to shot-pictures every 5 seconds; a file called press is read, deleted and its lines pressed
    /// (`<frames from now> <frames held> <buttons a+b|touch x y|stick x y>`, `repeat <every> <times>`)
    shots: Option<PathBuf>,
    shot_count: u64,
    /// every how many frames, and from which to which
    shot_when: (u64, u64, u64),
    press_dir: Option<PathBuf>,
    press_steps: Vec<PressStep>,
    press_checked: u64,
    press_last: (String, u64),
}

type PressStep = (u64, u64, PadState, Option<(u16, u16)>, (f32, f32));

/// how many shots are kept, the newest
const SHOTS_KEPT: u64 = 400;

/// a press file's lines as steps from frame start on; a line that can't be read is left out, and said in the log
fn press_steps(text: &str, start: u64) -> Vec<PressStep> {
    let mut steps: Vec<PressStep> = Vec::new();
    for line in text.lines() {
        let words: Vec<&str> = line.split('#').next().unwrap_or("").split_whitespace().collect();
        let step = || -> Option<Vec<PressStep>> {
            if words.first() == Some(&"repeat") {
                let (every, times): (u64, u64) = (words.get(1)?.parse().ok()?, words.get(2)?.parse().ok()?);
                let last = *steps.last()?;
                return Some((1..=times.min(10_000)).map(|n| (last.0 + every * n, last.1, last.2, last.3, last.4)).collect());
            }
            let (at, held): (u64, u64) = (words.first()?.parse().ok()?, words.get(1)?.parse().ok()?);
            let mut step: PressStep = (start + at, held, PadState::empty(), None, (0.0, 0.0));
            match *words.get(2)? {
                "touch" => step.3 = Some((words.get(3)?.parse().ok()?, words.get(4)?.parse().ok()?)),
                "stick" => step.4 = (words.get(3)?.parse().ok()?, words.get(4)?.parse().ok()?),
                buttons => {
                    for button in buttons.split('+') {
                        step.2 |= PadState::from_name(&button.to_uppercase())?;
                    }
                }
            }
            Some(vec![step])
        };
        match step() {
            Some(more) => steps.extend(more),
            None if words.is_empty() => {}
            None => log::warn!("test: press line not understood: {line}"),
        }
    }
    steps
}

impl Extras for Land {
    fn start(&mut self, system: &mut System, data_dir: &Path) {
        self.program_id = system.title.as_ref().map_or(0, |title| title.program_id());
        self.data_dir = Some(data_dir.to_path_buf());
        self.display = Display::load(data_dir);
        self.odyssey(system);
        self.speed = 1;
        self.slot = 1;
        self.refresh = true;
        if option_env!("ZAKURO_TEST_AUTOPLAY").is_some() {
            if data_dir.join("shots").is_file() {
                let dir = data_dir.join("shot-pictures");
                let _ = std::fs::create_dir_all(&dir);
                log::info!("test: shots on, both screens saved to {} every 5 seconds", dir.display());
                self.shots = Some(dir);
                let text = std::fs::read_to_string(data_dir.join("shots")).unwrap_or_default();
                let when: Vec<u64> = text.split_whitespace().filter_map(|word| word.parse().ok()).collect();
                self.shot_when = if let [every, from, to] = when[..] { (every.max(1), from, to) } else { (300, 0, u64::MAX) };
            }
            self.cheats.keep_lives = data_dir.join("cheats-on").is_file();
            self.cheats.stop_clock = self.cheats.keep_lives;
            self.press_dir = Some(data_dir.to_owned());
        }
        log::info!(
            "3d land: {} cheats, smart layout {}",
            system.cheats.len(),
            self.display.smart
        );
    }

    fn input(&mut self, system: &mut System, buttons: u32, input: &mut InputState) {
        if let Some(dir) = &self.press_dir {
            let now = self.frame;
            if now >= self.press_checked + 20 || now < self.press_checked {
                self.press_checked = now;
                let path = dir.join("press");
                if let Ok(text) = std::fs::read_to_string(&path) {
                    let _ = std::fs::remove_file(&path);
                    if self.press_last.0 != text || now >= self.press_last.1 + 180 {
                        self.press_steps = press_steps(&text, now + 2);
                        log::info!("test: press file read at frame {now}, {} steps", self.press_steps.len());
                        self.press_last = (text, now);
                    }
                }
            }
        }
        let pressed = buttons & !self.held;
        self.held = buttons;
        let rows = if self.menu.open { self.rows(system, self.menu.tab).len() } else { 0 };
        let (taken, asked) = self.menu.input(buttons, rows);
        if let Some((tab, row, step)) = asked {
            self.act(system, tab, row, step);
        }
        // the game waits while the menu's open, so its rows are filled here, not on a game frame
        if self.menu.open {
            self.menu.rows = self.rows(system, self.menu.tab);
            self.menu.place = self.whereabouts();
        }
        if taken {
            *input = InputState::default();
            return;
        }
        if self.display.swap {
            backstage::swap_shoulders(&mut input.buttons);
        }
        // the right stick's click: both screens side by side in the smart layout, and back
        if pressed & button::R3 != 0 {
            self.inset = !self.inset;
            self.menu.toast(if self.inset { "Both screens" } else { "Screens follow the game" }.to_owned());
        }
        if self.press_dir.as_ref().is_some_and(|dir| dir.join("fight").is_file()) {
            zakuro_core::board::Board::plays_itself(system, input);
        }
        for &(at, held, pressed, touch, stick) in &self.press_steps {
            if self.frame >= at && self.frame < at + held {
                input.buttons |= pressed;
                if touch.is_some() {
                    input.touch = touch;
                }
                if stick != (0.0, 0.0) {
                    (input.circle_x, input.circle_y) = stick;
                }
            }
        }
        system.freecam.click = false;
        if matches!(self.place, Some(land::Place::Level { .. })) {
            system.freecam.click = buttons & button::L3 != 0 && !self.menu.open;
            // the D-pad turns the camera a step at a time, the only way on a 3DS: the right stick does it too
            let turn = match self.display.camera {
                // the free camera has the stick, and turns it its own way
                _ if system.freecam.mode != Mode::Off => 0.0,
                0 => 0.0,
                1 => input.c_stick_x,
                _ => -input.c_stick_x,
            };
            if turn > 0.5 {
                input.buttons |= PadState::RIGHT;
            } else if turn < -0.5 {
                input.buttons |= PadState::LEFT;
            }
            if system.freecam.mode != Mode::Off && self.display.camera == 2 {
                input.c_stick_x = -input.c_stick_x;
            }
            // the spare item's used by touching it
            if self.display.item_button && input.buttons.intersects(PadState::ZL | PadState::ZR) && input.touch.is_none() {
                input.touch = Some(land::ITEM);
            }
            // always run: X held, Y still throws and spins, and X itself lets go of it, to walk
            if self.display.always_run && !system.odyssey.enabled {
                input.buttons.toggle(PadState::X);
            }
        }
    }

    fn paused(&self) -> bool {
        self.menu.open
    }

    fn speed(&self) -> u32 {
        self.speed
    }

    fn view(&mut self) -> Option<(ScreenLayout, ScreenOrientation, f32)> {
        self.menu.view = self.view.or(self.menu.view);
        self.view.take()
    }

    fn overlay(&mut self, width: u32, height: u32) -> Option<Overlay> {
        self.menu.overlay(width, height)
    }

    fn frame(&mut self, system: &mut System, frame: u64, effects: &mut Effects) {
        self.frame = frame;
        if let Some(dir) = self.shots.as_ref().filter(|_| frame % self.shot_when.0.max(1) == 0 && (self.shot_when.1..self.shot_when.2).contains(&frame)) {
            let n = self.shot_count;
            self.shot_count += 1;
            for (screen, name) in [(zakuro_common::Screen::Top, "top"), (zakuro_common::Screen::Bottom, "bottom")] {
                let pixels = system.read_screen(screen);
                let path = dir.join(format!("{n:05}_{name}.png"));
                if let Err(error) = image::save_buffer(&path, &pixels, screen.width(), screen.height(), image::ExtendedColorType::Rgba8) {
                    log::warn!("test: could not save {}: {error}", path.display());
                }
                if n >= SHOTS_KEPT {
                    let _ = std::fs::remove_file(dir.join(format!("{:05}_{name}.png", n - SHOTS_KEPT)));
                }
            }
            log::info!("test: shot {n} at frame {frame}, {}", self.whereabouts());
        }
        if frame % 6 == 0 && !system.snapshot.busy() {
            let place = land::place(&system.read_screen(zakuro_common::Screen::Bottom));
            self.place = Some(place);
            if self.display.smart {
                if let Some(view) = land::decide(if system.guide.covers() { land::Place::Level { item: false } } else { place }, self.display.width(), self.inset, self.bottom_off).and_then(|view| self.smart.update(view)) {
                    self.apply_view(view);
                }
            }
        }
        if self.display.smart {
            self.refresh = false;
        } else if std::mem::take(&mut self.refresh) {
            self.plain_layout();
        }
        self.cheats.frame(system, self.place);
        system.snapshot.level = matches!(self.place, Some(land::Place::Level { .. }));
        backstage::run(system, self.place == Some(land::Place::Map));
        if option_env!("ZAKURO_TEST_AUTOPLAY").is_some() {
            let now = Instant::now();
            let (since, last, longest, slow) = self.timing.get_or_insert((now, now, 0.0, 0));
            let took = (now - *last).as_secs_f32() * 1000.0;
            *last = now;
            *longest = longest.max(took);
            *slow += u32::from(took > 20.0);
            if frame % 1800 == 0 {
                let seconds = (now - *since).as_secs_f32();
                log::info!("timing: 1800 frames in {seconds:.2} s, {:.1} fps, longest {longest:.0} ms, {slow} over 20 ms, {:?}", 1800.0 / seconds, self.place);
                self.timing = Some((now, now, 0.0, 0));
            }
        }
        // frames a second for Show FPS
        self.fps_count += 1;
        let since = self.fps_since.get_or_insert_with(Instant::now).elapsed().as_secs_f32();
        if since >= 1.0 {
            self.menu.fps = Some(self.fps_count as f32 / since);
            self.fps_count = 0;
            self.fps_since = Some(Instant::now());
        }
        let level = matches!(self.place, Some(land::Place::Level { .. }));
        self.menu.shown = if level {
            system.shown()
        } else if self.place == Some(land::Place::Map) {
            system.shown_on_map()
        } else {
            system.shown_between()
        };
        if self.menu.open {
            self.menu.rows = self.rows(system, self.menu.tab);
            self.menu.place = self.whereabouts();
        }
        system.rumble.enabled = self.display.vibration;
        zakuro_core::rumble::run(system);
        if let Some(shake) = system.rumble.take().filter(|_| !self.menu.open) {
            effects.rumble = Some((shake.big, shake.small, shake.ms));
        }
        // the light bar: Mario's red
        effects.light = Some([230, 20, 10]);
    }
}

impl Land {
    /// gives the game the moves and the camera the settings say
    fn odyssey(&mut self, system: &mut System) {
        let folder = self.data_dir.as_ref().map(|data_dir| data_dir.join("odyssey"));
        let moves = [Moves::Game, Moves::Style, Moves::Files][usize::from(self.display.moves).min(2)];
        let result = odyssey::set(system, moves, folder.as_deref());
        const KEYS: &str = "Square or Triangle throws Cappy, hold it to keep him out and jump on him. With Cappy with every power-up on, Triangle is Cappy while Mario has one and Square is the power-up. L1 then Square dives in the air and rolls on the run. Turn the stick around to spin.";
        self.odyssey_note = match (moves, &result) {
            (Moves::Game, _) => "Triple jump, dive, roll, spin jump, wall slide and Cappy, in every level.".to_owned(),
            (Moves::Style, Ok(())) => format!("Simple: moves made for this app, without Odyssey's animations and sounds. One step on is Real Odyssey, with your own files. {KEYS}"),
            (_, Ok(())) => format!("Odyssey's own animations, from your files. {KEYS}"),
            (_, Err(error)) => {
                log::warn!("odyssey: {error}");
                format!("Your Odyssey files aren't there, so it runs without them. Put these from your own copy into {}: {}.", folder.map_or_else(String::new, |folder| folder.display().to_string()), zakuro_core::smo::FILES.map(|name| format!("{name}.szs")).join(", "))
            }
        };
        self.display.switches.apply(system);
        system.freecam.mode = [Mode::Off, Mode::Free, Mode::Behind][usize::from(self.display.free_camera).min(2)];
        system.freecam.boss = [Boss::Same, Boss::Above, Boss::Own][usize::from(self.display.boss_camera).min(2)];
        if !odyssey::fits(system) {
            system.freecam.mode = Mode::Off;
            system.freecam.boss = Boss::Same;
        }
    }

    /// the smart layout's view on screen, the way the desktop app shows it
    fn apply_view(&mut self, view: smart_layout::View) {
        log::info!("smart layout: {}", view.name);
        zakuro_gpu::set_bottom_piece(view.piece);
        zakuro_gpu::set_backdrop(view.backdrop);
        zakuro_gpu::widescreen::set_giant(view.layout == ScreenLayout::Giant);
        let width = if view.wide { self.display.width() } else { zakuro_gpu::backend::TOP_WIDTH };
        let aspect = if view.wide && self.display.wide_3d { self.display.width() / 240.0 } else { 0.0 };
        zakuro_gpu::widescreen::set_aspect(aspect);
        self.view = Some((view.layout, view.orientation.screen_orientation(), width));
    }

    /// the layout picked by hand, w/ the smart layout off
    fn plain_layout(&mut self) {
        zakuro_gpu::set_bottom_piece(None);
        zakuro_gpu::set_backdrop(false);
        zakuro_gpu::widescreen::set_giant(false);
        let width = self.display.width();
        zakuro_gpu::widescreen::set_aspect(if self.display.wide_3d && width > 400.0 { width / 240.0 } else { 0.0 });
        let layout = LAYOUTS[usize::from(self.display.layout)].0;
        log::info!("screens: {layout:?}, {}", SHAPES[usize::from(self.display.shape)].1);
        self.view = Some((layout, ScreenOrientation::North, width));
    }

    /// where the game is, in words, for the menu and the save states
    fn whereabouts(&self) -> String {
        land::words(self.place).to_owned()
    }

    fn states_dir(&self) -> Option<PathBuf> {
        Some(self.data_dir.as_ref()?.join("states").join(format!("{:016X}", self.program_id)))
    }

    fn state_path(&self, slot: u8) -> Option<PathBuf> {
        Some(self.states_dir()?.join(format!("slot{slot}.state")))
    }

    fn save_state(&mut self, system: &mut System, path: PathBuf, slot: &str) {
        let saved = system.save_state().and_then(|bytes| {
            std::fs::create_dir_all(path.parent().expect("a state's file is in a folder")).map_err(|error| error.to_string())?;
            let partial = path.with_extension("state.new");
            std::fs::write(&partial, &bytes).and_then(|()| std::fs::rename(&partial, &path)).map_err(|error| error.to_string())
        });
        let text = match saved {
            Ok(()) => {
                let _ = std::fs::write(path.with_extension("txt"), self.whereabouts());
                format!("Saved to {slot}")
            }
            Err(error) => format!("The state could not be saved, {error}"),
        };
        log::info!("save state: {text}");
        self.menu.toast(text);
    }

    fn load_state(&mut self, system: &mut System, path: PathBuf, slot: &str) {
        let loaded = std::fs::read(&path)
            .map_err(|error| match error.kind() {
                std::io::ErrorKind::NotFound => format!("{slot} has no state saved."),
                _ => format!("The state could not be read, {error}"),
            })
            .and_then(|bytes| system.load_state(&bytes).map_err(|error| format!("The state could not be loaded, {error}.")));
        let text = match loaded {
            Ok(()) => {
                self.menu.open = false;
                self.smart = smart_layout::Smart::default();
                format!("Loaded {}", slot.to_lowercase())
            }
            Err(error) => error,
        };
        log::info!("load state: {text}");
        self.menu.toast(text);
    }

    /// the player's cheats, by their place in the game's list
    fn cheats(system: &System) -> Vec<usize> {
        system.cheats.iter().enumerate().filter(|(_, cheat)| !cheat.builtin).map(|(index, _)| index).collect()
    }

    /// a tab's rows, the desktop app's controller menu's, and the PS5 app's settings
    fn rows(&self, system: &mut System, tab: usize) -> Vec<Row> {
        let on = |yes: bool| Some(if yes { "On" } else { "Off" }.to_owned());
        match tab {
            menu::CHEATS => [
                Row::new("Game speed", Some(format!("{}x", self.speed)), "Everything runs faster, sound off while it does. Left and right change it."),
                Row::new("Infinite lives", on(self.cheats.keep_lives), "Falling doesn't cost a life. Off again each time the game starts."),
                Row::new("Stop the clock", on(self.cheats.stop_clock), "Take as long as you like in a level."),
                Row::new("Infinite Odyssey health", on(self.cheats.endless[0]), "Hits cost Mario none of his hearts. For Odyssey's health. Off again each time the game starts."),
                Row::new("Infinite 3D Land health", on(self.cheats.endless[1]), "Hits never make Mario small for long. For the game's own health. Off again each time the game starts."),
            ]
            .into_iter()
            .chain(Land::cheats(system).into_iter().map(|index| &system.cheats[index]).map(|cheat| {
                let state = match (cheat.enabled, cheat.paused) {
                    (true, true) => "On, next battle",
                    (true, false) => "On",
                    _ => "Off",
                };
                Row::new(cheat.name.clone(), Some(state.to_owned()), cheat.notes.join(" "))
            }))
            .collect(),
            menu::DISPLAY => vec![
                Row::new("Smart layout", on(self.display.smart), "Levels fill the TV, menus show both screens."),
                Row::new("Layout", Some(LAYOUTS[usize::from(self.display.layout)].1.to_owned()), "Used when the smart layout is off."),
                Row::new("Top screen shape", Some(SHAPES[usize::from(self.display.shape)].1.to_owned()), "16:9 fills the TV."),
                Row::new("Widescreen 3D", on(self.display.wide_3d), "Shows more of the level instead of stretching it."),
                Row::new("Bottom screen", on(!self.bottom_off), "Off hides the spare item and the map in the smart layout. Menus still show."),
                Row::new("Both screens", on(self.inset), "Side by side in the smart layout. Same as clicking the right stick."),
                Row::new("Show FPS", on(app("show_fps") == 1), ""),
                Row::new("Filter", Some(["Smooth", "Sharp", "Pixels"][usize::from(app("filter")).min(2)].to_owned()), "Smooth, sharper edges, or the 3DS's own pixels as squares."),
            ],
            menu::CONTROLS => vec![
                Row::new("Always run", on(self.display.always_run), "No need to hold a button to run. Hold Triangle to walk."),
                Row::new("Right stick turns the camera", Some(["Off", "On", "On, inverted"][usize::from(self.display.camera).min(2)].to_owned()), "The 3DS game only had the D-pad for this. The D-pad still works."),
                Row::new("L2 and R2 use the spare item", on(self.display.item_button), "Instead of touching it. The touchpad works too."),
                Row::new("Swap L1/R1 and L2/R2", on(self.display.swap), "L2 and R2 crouch, L1 and R1 use the spare item. In the menu nothing changes."),
                Row::new("Vibration", on(self.display.vibration), "New, and tried on one PS5 so far. If the PS5 ever acts up with it, leave it off. Shakes for hits, hard landings, enemies, the checkpoint, the goal, Bowser and buried moons."),
            ]
            .into_iter()
            .skip(self.no_run_button())
            .collect(),
            menu::ODYSSEY if !odyssey::fits(system) => Vec::new(),
            menu::ODYSSEY => switches::items(self.display.open, false)
                .into_iter()
                .map(|item| match item {
                    Item::Moves => Row::new("Mario moves like in Odyssey (beta)", Some(["Off", "Simple", "Real Odyssey"][usize::from(self.display.moves).min(2)].to_owned()), &self.odyssey_note),
                    Item::Camera => Row::new("Camera", Some(["The game's own", "Free", "Behind Mario"][usize::from(self.display.free_camera).min(2)].to_owned()), "Free and Behind Mario turn with the right stick in any direction. Some places keep the game's own camera."),
                    Item::Bosses => Row::new("Camera with bosses", Some(["Same as everywhere", "From above", "The game's own"][usize::from(self.display.boss_camera).min(2)].to_owned()), "Where Mario fights Boom Boom, Pom Pom or Bowser. From above shows all around him, also with the camera on The game's own."),
                    item => {
                        let (label, value, note) = item.line(&self.display.switches, self.display.open, self.display.moves == 2).unwrap_or_default();
                        Row::new(label, Some(value), &note)
                    }
                })
                .collect(),
            menu::SAVE_STATES => {
                let mut rows = vec![Row::new("Save here", Some(format!("slot {}", self.slot)), "Left and right pick the slot, the confirm button saves.")];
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
            tab if tab >= menu::BACKSTAGE => {
                let page = Page::ALL[(tab - menu::BACKSTAGE).min(3)];
                backstage::lines(system, page, self.data_dir.as_deref()).into_iter().map(|line| Row::new(line.label, line.value, line.note)).collect()
            }
            _ => app_rows()
                .map(|row| Row::new(row.label, Some(row.choices[usize::from(app(row.key)).min(row.choices.len() - 1)].to_owned()), row.note))
                .collect(),
        }
    }

    /// rows the menu leaves out: w/ Odyssey's moves only the stick says how fast he runs, there's no button for it
    fn no_run_button(&self) -> usize {
        usize::from(self.display.moves != 0)
    }

    /// does what the menu was asked: confirm on a row (step 0) or left and right on it
    fn act(&mut self, system: &mut System, tab: usize, row: usize, step: i32) {
        let cycle = |at: usize, count: usize| ((at as i32 + if step == 0 { 1 } else { step }).rem_euclid(count as i32)) as usize;
        match tab {
            menu::CHEATS if row == 0 => {
                let at = SPEEDS.iter().position(|&speed| speed == self.speed).unwrap_or(0);
                self.speed = SPEEDS[cycle(at, SPEEDS.len())];
                self.menu.toast(format!("Game speed {}x", self.speed));
            }
            menu::CHEATS if row == 1 => self.cheats.keep_lives = !self.cheats.keep_lives,
            menu::CHEATS if row == 2 => self.cheats.stop_clock = !self.cheats.stop_clock,
            menu::CHEATS if row == 3 || row == 4 => self.cheats.endless[row - 3] = !self.cheats.endless[row - 3],
            menu::CHEATS => {
                let Some(&index) = Land::cheats(system).get(row - 5) else { return };
                let cheat = &mut system.cheats[index];
                cheat.enabled = !cheat.enabled;
                let text = format!("{} {}", cheat.name, if cheat.enabled { "on" } else { "off" });
                log::info!("cheat {text}");
                self.menu.toast(text);
                if let Some(data_dir) = &self.data_dir {
                    if let Err(error) = zakuro_core::cheats::save(&zakuro_core::cheats::path(data_dir, self.program_id), &system.cheats) {
                        self.menu.toast(format!("The cheats can't be saved: {error}"));
                    }
                }
            }
            menu::DISPLAY => {
                match row {
                    0 => {
                        self.display.smart = !self.display.smart;
                        self.smart = smart_layout::Smart::default();
                    }
                    1 => self.display.layout = cycle(usize::from(self.display.layout), LAYOUTS.len()) as u8,
                    2 => self.display.shape = cycle(usize::from(self.display.shape), SHAPES.len()) as u8,
                    3 => self.display.wide_3d = !self.display.wide_3d,
                    4 => self.bottom_off = !self.bottom_off,
                    5 => self.inset = !self.inset,
                    6 => set_app("show_fps", u8::from(app("show_fps") == 0)),
                    7 => set_app("filter", cycle(usize::from(app("filter")), 3) as u8),
                    _ => return,
                }
                if let Some(data_dir) = &self.data_dir {
                    self.display.save(data_dir);
                }
                // the view drawn again w/ what changed
                match self.smart.shown.filter(|_| self.display.smart) {
                    Some(view) => self.apply_view(view),
                    None => self.refresh = true,
                }
            }
            menu::CONTROLS => {
                match row + self.no_run_button() {
                    0 => self.display.always_run = !self.display.always_run,
                    1 => self.display.camera = cycle(usize::from(self.display.camera), 3) as u8,
                    2 => self.display.item_button = !self.display.item_button,
                    3 => self.display.swap = !self.display.swap,
                    4 => self.display.vibration = !self.display.vibration,
                    _ => return,
                }
                if let Some(data_dir) = &self.data_dir {
                    self.display.save(data_dir);
                }
            }
            menu::ODYSSEY => {
                match switches::items(self.display.open, false).get(row) {
                    Some(Item::Moves) => self.display.moves = cycle(usize::from(self.display.moves), 3) as u8,
                    Some(Item::Camera) => self.display.free_camera = cycle(usize::from(self.display.free_camera), 3) as u8,
                    Some(Item::Bosses) => self.display.boss_camera = cycle(usize::from(self.display.boss_camera), 3) as u8,
                    Some(&Item::Group(group)) => self.display.open ^= 1 << group,
                    Some(Item::Enemies) => {
                        let round = cycle(usize::from(self.display.switches.enemies()), 4) as u8;
                        self.display.switches.set_enemies(round);
                    }
                    Some(&Item::Switch(which)) => {
                        let on = self.display.switches.at(which);
                        self.display.switches.set(which, !on);
                    }
                    _ => return,
                }
                self.odyssey(system);
                if let Some(data_dir) = &self.data_dir {
                    self.display.save(data_dir);
                }
            }
            menu::SAVE_STATES => match (row, step) {
                (0, 0) => {
                    let slot = self.slot;
                    if let Some(path) = self.state_path(slot) {
                        self.save_state(system, path, &format!("slot {slot}"));
                    }
                }
                (0, step) => self.slot = ((i32::from(self.slot) - 1 + step).rem_euclid(9) + 1) as u8,
                (slot, 0) => {
                    self.slot = slot as u8;
                    if let Some(path) = self.state_path(slot as u8) {
                        self.load_state(system, path, &format!("Slot {slot}"));
                    }
                }
                _ => {}
            },
            tab if tab >= menu::BACKSTAGE => {
                if let Some(text) = backstage::act(system, Page::ALL[(tab - menu::BACKSTAGE).min(3)], row, step) {
                    log::info!("backstage: {text}");
                    self.menu.toast(text);
                }
                // he's put there on the game's next frame, which waits for the menu
                if system.backstage.moves() {
                    self.menu.open = false;
                }
            }
            _ => {
                let Some(entry) = app_rows().nth(row) else { return };
                let count = entry.choices.len();
                set_app(entry.key, cycle(usize::from(app(entry.key)), count) as u8);
            }
        }
    }
}

/// the PS5 app's settings this game's App settings tab shows: the screens are the Display tab's here
fn app_rows() -> impl Iterator<Item = &'static zakuro_core::ps5::AppRow> {
    APP_ROWS.iter().filter(|row| !matches!(row.key, "layout" | "filter" | "show_fps"))
}

/// how long ago a file was written, in words
fn ago(when: SystemTime) -> String {
    let seconds = SystemTime::now().duration_since(when).map_or(0, |since| since.as_secs());
    match seconds {
        0..=59 => "just now".to_owned(),
        60..=3599 => format!("{} min ago", seconds / 60),
        3600..=86_399 => format!("{} h ago", seconds / 3600),
        _ => format!("{} days ago", seconds / 86_400),
    }
}
