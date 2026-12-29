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
    // LAND_ODYSSEY=2 picks the Odyssey tab's rows in the menu instead, the second movement and the second camera, by hand like a player
    if var("LAND_ODYSSEY").is_some() {
        taps = vec![button::TOUCHPAD, button::R1, button::R1, button::R1, button::RIGHT, button::RIGHT, button::DOWN, button::RIGHT, button::RIGHT, button::TOUCHPAD];
    }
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

/// the menu's picture, drawn w/o a graphics card, over what the pictures before it left in seen
fn drawn(menu: &mut menu::Menu, seen: &mut std::collections::HashMap<u64, ([u32; 2], Vec<u8>)>, width: u32, height: u32) -> Vec<u8> {
    let mut picture: Vec<[f32; 3]> = vec![[70.0, 110.0, 160.0]; (width * height) as usize];
    let Some(overlay) = menu.overlay(width, height) else { return Vec::new() };
    for texture in overlay.textures {
        let [w, h] = texture.size;
        let [x, y] = texture.offset.unwrap_or([0, 0]);
        let whole = seen.entry(texture.id).or_insert_with(|| (texture.size, vec![0; (w * h * 4) as usize]));
        if texture.offset.is_none() {
            *whole = (texture.size, vec![0; (w * h * 4) as usize]);
        }
        for row in 0..h {
            let (from, to) = ((row * w * 4) as usize, (((y + row) * whole.0[0] + x) * 4) as usize);
            whole.1[to..to + (w * 4) as usize].copy_from_slice(&texture.pixels[from..from + (w * 4) as usize]);
        }
    }
    for mesh in &overlay.meshes {
        let (size, pixels) = &seen[&mesh.texture];
        for three in mesh.indices.chunks(3) {
            let v = [0, 1, 2].map(|i| &mesh.vertices[three[i] as usize]);
            let [a, b, c] = v.map(|v| v.position);
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            if area.abs() < 1e-6 {
                continue;
            }
            let range = |i: usize, low: u32, high: u32| {
                let (least, most) = (a[i].min(b[i]).min(c[i]).floor().max(low as f32) as u32, a[i].max(b[i]).max(c[i]).ceil().clamp(0.0, high as f32) as u32);
                least..most
            };
            for y in range(1, mesh.clip[1], mesh.clip[3]) {
                for x in range(0, mesh.clip[0], mesh.clip[2]) {
                    let p = [x as f32 + 0.5, y as f32 + 0.5];
                    let side = |a: [f32; 2], b: [f32; 2]| ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) / area;
                    let w = [side(b, c), side(c, a), side(a, b)];
                    if w.iter().any(|&w| w < 0.0) {
                        continue;
                    }
                    let mix = |f: &dyn Fn(usize) -> f32| (0..3).map(|i| w[i] * f(i)).sum::<f32>();
                    let (tx, ty) = (mix(&|i| v[i].uv[0]) * size[0] as f32, mix(&|i| v[i].uv[1]) * size[1] as f32);
                    let at = ((ty.max(0.0) as u32).min(size[1] - 1) * size[0] + (tx.max(0.0) as u32).min(size[0] - 1)) as usize * 4;
                    let part = |n: usize| mix(&|i| f32::from(v[i].color[n])) * f32::from(pixels[at + n]) / 255.0;
                    let alpha = part(3) / 255.0;
                    let under = &mut picture[(y * width + x) as usize];
                    for n in 0..3 {
                        under[n] = part(n) + under[n] * (1.0 - alpha);
                    }
                }
            }
        }
    }
    picture.into_iter().flat_map(|pixel| pixel.map(|value| value.clamp(0.0, 255.0) as u8)).collect()
}

/// every page of the menu as a picture, in 1-1
#[test]
#[ignore = "needs the game"]
fn the_pages_of_the_menu() {
    let var = |name: &str| std::env::var(name).ok();
    let (data, out) = (PathBuf::from(var("LAND_DATA").unwrap()), PathBuf::from(var("LAND_OUT").unwrap()));
    let config = Config { hardware_renderer: false, resolution: 1, recompiled: var("LAND_CODE").map(PathBuf::from), data_dir: Some(data.clone()), ..Config::default() };
    let mut system = loader::load(Path::new(&var("LAND_GAME").unwrap()), config).unwrap();
    let mut land = Land::default();
    land.start(&mut system, &data);
    for frame in 0..2100u64 {
        let on = |at: u64| frame >= at && frame < at + 6;
        let buttons = if [400, 490, 1200, 1260, 1320, 1380, 1440].into_iter().any(on) { PadState::A } else { PadState::empty() };
        system.set_input(InputState { buttons, ..InputState::default() });
        system.run_frame();
        land.frame(&mut system, frame, &mut Effects::default());
    }
    let mut seen = std::collections::HashMap::new();
    let tap = |land: &mut Land, system: &mut System, held: u32| {
        land.input(system, held, &mut InputState::default());
        land.input(system, 0, &mut InputState::default());
    };
    tap(&mut land, &mut system, button::TOUCHPAD);
    for (tab, name) in menu::TABS.iter().enumerate() {
        let rows = land.menu.rows.len();
        for down in [0, rows.saturating_sub(1)] {
            for _ in 0..down {
                tap(&mut land, &mut system, button::DOWN);
            }
            // twice: the first picture of a window is only measured
            drawn(&mut land.menu, &mut seen, 1920, 1080);
            let pixels = drawn(&mut land.menu, &mut seen, 1920, 1080);
            image::save_buffer(out.join(format!("menu-{tab}-{}.png", usize::from(down != 0))), &pixels, 1920, 1080, image::ExtendedColorType::Rgb8).unwrap();
        }
        println!("{name}: {rows} rows");
        tap(&mut land, &mut system, button::R1);
    }
}

/// what the console gives the app, never called here
macro_rules! stand_ins {
    ($($name:ident)*) => { $(#[no_mangle] #[allow(non_snake_case)] extern "C" fn $name() -> i32 { unreachable!("only on the console") })* };
}
stand_ins!(zakuro_ps5_audio_stop zakuro_ps5_log zakuro_ps5_vulkan_resolver zakuro_ps5_pad_open zakuro_ps5_audio_start zakuro_ps5_game_code zakuro_ps5_game_code_id zakuro_ps5_pad_close
    zakuro_ps5_pad_poll zakuro_ps5_pad_rumble zakuro_ps5_pad_triggers zakuro_ps5_pad_light zakuro_ps5_audio_queued zakuro_ps5_audio_push sceSystemServiceHideSplashScreen);
