//! Super Mario 3D Land's menu on the PS5: Cheats, Display, Controls, Save states and the
//! PS5 app's own settings, a tab each. The touchpad's click opens and closes it over the game, L1 and R1 go from tab
//! to tab, up and down pick, left and right change, the confirm button picks, the back button closes. Drawn w/ egui
//! into the overlay the presenter draws over the screens, like the Sticker Star app's menu.

use std::time::Instant;

use egui::epaint::Primitive;
use egui::{Align2, Color32, RichText, TextureId, ViewportId};
use zakuro_core::ps5::{app, button};
use zakuro_gpu::{Overlay, OverlayMesh, OverlayTexture, OverlayVertex};

use crate::pad_panel::Row;

/// how many of the overlay's points the picture is high, 4K or 1080p: big enough to read from a couch
const HIGH: f32 = 540.0;
/// how long a toast stays, in seconds
const TOAST: f64 = 4.0;

pub const CHEATS: usize = 0;
pub const DISPLAY: usize = 1;
pub const CONTROLS: usize = 2;
pub const ODYSSEY: usize = 3;
pub const SAVE_STATES: usize = 4;
pub const APP: usize = 5;
/// the pages of teleports, leftovers, the way out when stuck and what Nintendo left, from there on
pub const BACKSTAGE: usize = 6;
pub const TABS: [&str; 10] = ["Cheats", "Display", "Controls", "Odyssey (beta)", "Save states", "App", "Teleport", "Leftovers", "Debug", "For nerds"];

pub struct Menu {
    ctx: egui::Context,
    start: Instant,
    pub open: bool,
    pub tab: usize,
    row: usize,
    held: u32,
    toasts: Vec<(f64, String)>,
    drawn: bool,
    /// what the open tab shows, and where the game is, filled in by the app each frame while it's open
    pub rows: Vec<Row>,
    pub place: String,
    pub fps: Option<f32>,
    /// what's drawn over a level, and how the screens show
    pub shown: zakuro_core::shown::Shown,
    pub view: Option<(zakuro_gpu::ScreenLayout, zakuro_gpu::ScreenOrientation, f32)>,
}

impl Default for Menu {
    fn default() -> Self {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|style| {
            style.visuals.window_fill = Color32::from_rgba_unmultiplied(20, 18, 30, 235);
            style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        });
        Menu {
            ctx,
            start: Instant::now(),
            open: false,
            tab: 0,
            row: 0,
            held: 0,
            toasts: Vec::new(),
            drawn: false,
            rows: Vec::new(),
            place: String::new(),
            fps: None,
            shown: Default::default(),
            view: None,
        }
    }
}

impl Menu {
    pub fn toast(&mut self, text: String) {
        let now = self.start.elapsed().as_secs_f64();
        self.toasts.push((now, text));
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
    }

    /// the DualSense's buttons this frame (Circle the game's A, Cross its B, as the settings swap them), rows the open
    /// tab's count: whether the menu has them (the game gets none), and a row's confirm (step 0) or left/right asked
    pub fn input(&mut self, buttons: u32, rows: usize) -> (bool, Option<(usize, usize, i32)>) {
        let pressed = buttons & !self.held;
        self.held = buttons;
        let press = |bit: u32| pressed & bit != 0;
        if press(button::TOUCHPAD) && buttons & button::OPTIONS == 0 {
            self.open = !self.open;
            self.row = 0;
            return (true, None);
        }
        if !self.open {
            return (false, None);
        }
        if press(button::R1) {
            self.tab = (self.tab + 1) % TABS.len();
            self.row = 0;
        }
        if press(button::L1) {
            self.tab = (self.tab + TABS.len() - 1) % TABS.len();
            self.row = 0;
        }
        if rows > 0 {
            if press(button::UP) {
                self.row = (self.row + rows - 1) % rows;
            }
            if press(button::DOWN) {
                self.row = (self.row + 1) % rows;
            }
        }
        if press(button::CROSS) {
            self.open = false;
            return (true, None);
        }
        let asked = if self.row >= rows {
            None
        } else if press(button::CIRCLE) {
            Some((self.tab, self.row, 0))
        } else if press(button::RIGHT) {
            Some((self.tab, self.row, 1))
        } else if press(button::LEFT) {
            Some((self.tab, self.row, -1))
        } else {
            None
        };
        (true, asked)
    }

    /// what to draw over the game, none when there's nothing (and was nothing last frame either)
    pub fn overlay(&mut self, width: u32, height: u32) -> Option<Overlay> {
        zakuro_gpu::set_counter(None);
        let now = self.start.elapsed().as_secs_f64();
        self.toasts.retain(|(when, _)| now - when < TOAST);
        let fps = self.fps.filter(|_| app("show_fps") == 1);
        let showing = self.open || !self.toasts.is_empty() || fps.is_some() || self.shown.any();
        if !showing && !self.drawn {
            return None;
        }
        self.drawn = showing;
        let scale = (height as f32 / HIGH).max(1.0);
        let size = egui::vec2(width as f32 / scale, height as f32 / scale);
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            time: Some(now),
            ..Default::default()
        };
        input.viewports.entry(ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
        let toasts: Vec<String> = self.toasts.iter().map(|(_, text)| text.clone()).collect();
        let ctx = self.ctx.clone();
        let mut output = ctx.run_ui(input, |ui| {
            let ctx = ui.ctx().clone();
            if let Some((top, layout)) = self.view.and_then(|(layout, orientation, wide)| crate::hud::top_screen(width, height, scale, layout, orientation, wide).map(|top| (top, layout))) {
                crate::hud::all(&ctx, top, &self.shown, layout);
            }
            if let Some(fps) = fps {
                egui::Area::new(egui::Id::new("fps")).anchor(Align2::LEFT_TOP, egui::vec2(8.0, 6.0)).show(&ctx, |ui| {
                    ui.label(RichText::new(format!("{fps:.0} FPS")).size(16.0).color(Color32::from_rgb(120, 255, 120)).background_color(Color32::from_black_alpha(160)));
                });
            }
            if self.open {
                self.draw(&ctx);
            }
            if !toasts.is_empty() {
                egui::Area::new(egui::Id::new("toasts")).anchor(Align2::CENTER_BOTTOM, egui::vec2(0.0, -24.0)).show(&ctx, |ui| {
                    for text in &toasts {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.label(RichText::new(text).size(16.0).color(Color32::WHITE));
                        });
                    }
                });
            }
        });
        Some(to_overlay(&ctx, &mut output, width, height))
    }

    fn draw(&self, ctx: &egui::Context) {
        let picked = Color32::from_rgb(120, 230, 120);
        egui::Window::new(RichText::new("Super Mario 3D Land").size(22.0).color(Color32::WHITE))
            .anchor(Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .fixed_size(egui::vec2(880.0, 0.0))
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("L1 <").size(15.0).color(Color32::from_gray(150)));
                    for (i, name) in TABS.iter().enumerate() {
                        let text = RichText::new(*name).size(15.5);
                        ui.label(if i == self.tab { text.color(picked).underline() } else { text.color(Color32::from_gray(170)) });
                    }
                    ui.label(RichText::new("> R1").size(15.0).color(Color32::from_gray(150)));
                });
                ui.separator();
                let mut note = "";
                if self.rows.is_empty() {
                    ui.label(RichText::new("Nothing here for this game.").size(17.0).color(Color32::from_gray(200)));
                }
                if self.row > 10 {
                    ui.label(RichText::new("   more above").size(13.0).color(Color32::from_gray(140)));
                }
                // a long tab scrolls w/ the row picked
                let first = self.row.saturating_sub(10);
                for (i, row) in self.rows.iter().enumerate().skip(first).take(11) {
                    let at = i == self.row;
                    let colour = if at { picked } else { Color32::from_gray(225) };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if at { ">" } else { "  " }).size(18.0).color(picked));
                        ui.label(RichText::new(&row.label).size(18.0).color(colour));
                        if let Some(value) = &row.value {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(RichText::new(if at { format!("< {value} >") } else { value.clone() }).size(18.0).color(colour));
                            });
                        }
                    });
                    if at {
                        note = &row.note;
                    }
                }
                if self.rows.len() > first + 11 {
                    ui.label(RichText::new("   more below").size(13.0).color(Color32::from_gray(140)));
                }
                ui.separator();
                ui.label(RichText::new(note).size(15.0).color(Color32::from_gray(190)));
                ui.label(RichText::new(format!("Now: {}", self.place)).size(14.0).color(Color32::from_gray(150)));
                let (yes, no) = if app("buttons") == 1 { ("Cross", "Circle") } else { ("Circle", "Cross") };
                ui.label(
                    RichText::new(format!("Up/Down pick | Left/Right change | {yes} select | L1/R1 tabs | {no} or touchpad close"))
                        .size(13.0)
                        .color(Color32::from_gray(150)),
                );
            });
    }
}

/// egui's output as the presenter's overlay, in the picture's pixels (the desktop app's gui.rs does the same)
fn to_overlay(ctx: &egui::Context, output: &mut egui::FullOutput, width: u32, height: u32) -> Overlay {
    let ppp = output.pixels_per_point;
    let textures = std::mem::take(&mut output.textures_delta.set)
        .into_iter()
        .flat_map(|(id, deltas)| {
            deltas.into_iter().map(move |delta| {
                let egui::ImageData::Color(image) = &delta.image;
                OverlayTexture {
                    id: texture(id),
                    offset: delta.pos.map(|[x, y]| [x as u32, y as u32]),
                    size: [image.width() as u32, image.height() as u32],
                    pixels: image.pixels.iter().flat_map(|color| color.to_array()).collect(),
                    linear: delta.options.magnification == egui::TextureFilter::Linear,
                }
            })
        })
        .collect();
    let meshes = ctx
        .tessellate(std::mem::take(&mut output.shapes), ppp)
        .into_iter()
        .filter_map(|clipped| {
            let Primitive::Mesh(mesh) = clipped.primitive else { return None };
            let rect = clipped.clip_rect;
            let pixel = |value: f32, most: u32| ((value * ppp).round().max(0.0) as u32).min(most);
            Some(OverlayMesh {
                texture: texture(mesh.texture_id),
                clip: [pixel(rect.min.x, width), pixel(rect.min.y, height), pixel(rect.max.x, width), pixel(rect.max.y, height)],
                vertices: mesh
                    .vertices
                    .iter()
                    .map(|vertex| OverlayVertex {
                        position: [vertex.pos.x * ppp, vertex.pos.y * ppp],
                        uv: [vertex.uv.x, vertex.uv.y],
                        color: vertex.color.to_array(),
                    })
                    .collect(),
                indices: mesh.indices,
            })
        })
        .collect();
    let free = std::mem::take(&mut output.textures_delta.free).into_iter().map(texture).collect();
    Overlay { textures, meshes, free }
}

fn texture(id: TextureId) -> u64 {
    match id {
        TextureId::Managed(n) => n * 2,
        TextureId::User(n) => n * 2 + 1,
    }
}
