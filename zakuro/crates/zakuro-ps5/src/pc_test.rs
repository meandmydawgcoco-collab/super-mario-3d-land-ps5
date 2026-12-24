//! the app itself on a PC, w/o a presenter: the shape changed in the menu on the world map, then a level w/ jumps.
//! LAND_GAME (the .cia), LAND_CODE (its recompiled DLL), LAND_DATA and LAND_OUT (pictures) say where things are, LAND_STEPS how many
//! times right is pressed on Top screen shape, LAND_WIDE3D=1 toggles Widescreen 3D too
use super::*;
use zakuro_core::{loader, Config};

#[test]
#[ignore = "needs the game"]
fn the_shape_changed_on_the_map() {
    struct Out;
    impl log::Log for Out {
        fn enabled(&self, _: &log::Metadata) -> bool { true }
        fn log(&self, r: &log::Record) { if r.target().starts_with("zakuro_ps5") { println!("  {}", r.args()) } }
        fn flush(&self) {}
    }
    let _ = log::set_boxed_logger(Box::new(Out)).map(|()| log::set_max_level(log::LevelFilter::Info));
    let var = |name: &str| std::env::var(name).ok();
    let data = PathBuf::from(var("LAND_DATA").unwrap());
    let out = PathBuf::from(var("LAND_OUT").unwrap());
    let steps: u64 = var("LAND_STEPS").and_then(|v| v.parse().ok()).unwrap_or(1);
    let config = Config { hardware_renderer: true, resolution: 1, recompiled: var("LAND_CODE").map(PathBuf::from), data_dir: Some(data.clone()), ..Config::default() };
    let mut system = loader::load(Path::new(&var("LAND_GAME").unwrap()), config).unwrap();
    let mut land = Land::default();
    land.start(&mut system, &data);
    let mut view = None;
    // what's pressed while the menu's open: the Display tab, its third row, right, (the row below), closed again
    let mut taps = vec![button::TOUCHPAD, button::R1, button::DOWN, button::DOWN];
    taps.extend((0..steps).map(|_| button::RIGHT));
    if var("LAND_WIDE3D").is_some() {
        taps.extend([button::DOWN, button::RIGHT]);
    }
    taps.push(button::TOUCHPAD);
    let mut frame = 0u64;
    let mut place = None;
    let mut open_at = 1130;
    while frame < 2300 {
        let (mut held, mut buttons) = (0, PadState::empty());
        if frame == open_at && !taps.is_empty() {
            held = taps.remove(0);
        } else if frame == open_at {
            open_at = 0;
        }
        let on = |at: u64| frame >= at && frame < at + 6;
        if on(400) || on(490) || [1200, 1260, 1320, 1380, 1440].into_iter().any(on) || (frame >= 1900 && frame % 100 < 24) {
            buttons |= PadState::A;
        }
        if (1000..1060).contains(&frame) {
            buttons |= PadState::RIGHT;
        }
        let mut input = InputState { buttons, ..InputState::default() };
        land.input(&mut system, held, &mut input);
        if held != 0 {
            // let go of it
            land.input(&mut system, 0, &mut InputState::default());
        }
        system.set_input(input);
        if !land.paused() {
            system.run_frame();
            land.frame(&mut system, frame, &mut Effects::default());
            frame += 1;
        }
        if let Some(new) = land.view() {
            println!("frame {frame}: {new:?}");
            view = Some(new);
        }
        if land.place != place {
            place = land.place;
            println!("frame {frame}: {place:?}");
        }
        if frame >= 1100 && frame % 10 == 0 && !land.paused() {
            let pixels = system.read_screen(zakuro_common::Screen::Top);
            let width = view.map_or(0.0, |v| v.2) as u32;
            let _ = image::save_buffer(out.join(format!("{frame:05}-{width}.png")), &pixels, 400, 240, image::ExtendedColorType::Rgba8);
        }
    }
}

/// what the console gives the app, never called here
macro_rules! stand_ins {
    ($($name:ident)*) => { $(#[no_mangle] #[allow(non_snake_case)] extern "C" fn $name() -> i32 { unreachable!("only on the console") })* };
}
stand_ins!(zakuro_ps5_audio_stop zakuro_ps5_log zakuro_ps5_vulkan_resolver zakuro_ps5_pad_open zakuro_ps5_audio_start zakuro_ps5_game_code zakuro_ps5_pad_close
    zakuro_ps5_pad_poll zakuro_ps5_pad_rumble zakuro_ps5_pad_triggers zakuro_ps5_pad_light zakuro_ps5_audio_queued zakuro_ps5_audio_push sceSystemServiceHideSplashScreen);
