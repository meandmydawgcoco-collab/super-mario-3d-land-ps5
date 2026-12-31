//! what shows over Super Mario 3D Land with the Odyssey moves, shared by the desktop app and the PS5: the health

use egui::{pos2, vec2, Color32, Pos2, Rect, Stroke};
use zakuro_core::hearts::{Health, FULL};
use zakuro_core::medals::Medals;
use zakuro_core::minimap::{Kind, View, REACH};
use zakuro_core::moons::Count;
use zakuro_core::shown::{Bubble, Shown};
use zakuro_core::timer::{text, Clock};

/// where the top screen is in a window that big, both in pixels; scale how many there are to one of egui's points
pub fn top_screen(width: u32, height: u32, scale: f32, layout: zakuro_gpu::ScreenLayout, orientation: zakuro_gpu::ScreenOrientation, top_width: f32) -> Option<Rect> {
    use zakuro_gpu::backend::{place, Shown, Stereo};
    let (view, _) = place(width, height, layout, orientation, top_width, false, Stereo::default(), false).into_iter().find(|(_, shown)| *shown == Shown::Top)?;
    Some(Rect::from_min_size(pos2(view.x / scale, view.y / scale), vec2(view.width / scale, view.height / scale)))
}

/// all of it over the top screen
pub fn all(ctx: &egui::Context, top: Rect, shown: &Shown, layout: zakuro_gpu::ScreenLayout) {
    use zakuro_gpu::ScreenLayout;
    if let Some(age) = shown.snapshot {
        return snapshot(ctx, top, age);
    }
    if let Some(here) = &shown.gates {
        gates(ctx, top, here);
    }
    if let Some(page) = &shown.claude {
        claude(ctx, top, page);
        if !matches!(page, zakuro_core::claude::Page::Going { seen, .. } if *seen < 1.0) {
            return;
        }
    }
    if let Some(bubble) = shown.bubble {
        self::bubble(ctx, top, bubble);
    }
    if let Some(ghost) = shown.ghost {
        self::ghost(ctx, top, ghost);
    }
    if let Some(view) = shown.guide {
        guide(ctx, top, view);
        if matches!(view, zakuro_core::guide::View::Open { .. }) {
            return;
        }
    }
    hints(ctx, top, &shown.hints, shown.hints_beside);
    if let Some(words) = &shown.words {
        said(ctx, top, words);
        if words.dark > 0.0 {
            return;
        }
    }
    if let Some(count) = shown.moons {
        moon_name(ctx, top, count);
        // while he shows a moon there's nothing else
        if count.alone() {
            return;
        }
        buried(ctx, top, count);
    }
    if let Some((coins, paid)) = shown.coins {
        purse(ctx, top, coins, paid);
    }
    if let Some(view) = &shown.map {
        map(ctx, top, view, layout == ScreenLayout::TopWithPiece, shown);
    }
    let medals = shown.medals.filter(|_| matches!(layout, ScreenLayout::TopOnly | ScreenLayout::TopWithPiece));
    if let Some(count) = medals {
        self::medals(ctx, top, count);
    }
    if let Some(count) = shown.moons {
        moons(ctx, top, count, usize::from(medals.is_some()));
    }
    if let Some(health) = shown.health {
        self::health(ctx, top, health);
    }
    if let Some(clock) = shown.clock {
        self::clock(ctx, top, clock);
    }
}

/// what the buttons do, for a moment
/// every move and how it's done, on paper over the paused game
fn guide(ctx: &egui::Context, top: Rect, view: zakuro_core::guide::View) {
    use zakuro_core::guide::{View, PAGES};
    let one = top.height() / 720.0;
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("guide"))).with_clip_rect(top);
    let (paper, ink, red) = (Color32::from_rgb(255, 246, 226), Color32::from_rgb(58, 40, 30), Color32::from_rgb(214, 52, 44));
    let plain = |at: Pos2, to: egui::Align2, text: &str, size: f32, color: Color32| painter.text(at, to, text, egui::FontId::proportional(size * one), color);
    let (left, middle) = (egui::Align2::LEFT_CENTER, egui::Align2::CENTER_CENTER);
    let button = |at: Pos2, name: &str, text: &str, color: Color32| {
        painter.circle_filled(at, 18.0 * one, ink);
        plain(at, middle, name, 23.0, paper);
        plain(at + vec2(30.0, 0.0) * one, left, text, 25.0, color);
    };
    let View::Open { page: which, age } = view else {
        let strip = Rect::from_min_size(top.left_bottom() + vec2(26.0, -78.0) * one, vec2(226.0, 52.0) * one);
        painter.rect_filled(strip, 26.0 * one, paper);
        button(strip.left_center() + vec2(28.0, 0.0) * one, "Y", "Action guide", ink);
        return;
    };
    let page = &PAGES[which];
    painter.rect_filled(top, 0.0, paper);
    painter.rect_filled(Rect::from_min_size(top.min, vec2(top.width(), 112.0 * one)), 0.0, red);
    plain(top.left_top() + vec2(50.0, 44.0) * one, left, page.name, 46.0, paper);
    plain(top.left_top() + vec2(52.0, 88.0) * one, left, page.about, 24.0, Color32::from_rgb(255, 214, 200));
    for i in 0..PAGES.len() {
        let at = top.right_top() + vec2(-50.0 - 34.0 * (PAGES.len() - 1 - i) as f32, 56.0) * one;
        if i == which { painter.circle_filled(at, 11.0 * one, paper) } else { painter.circle_stroke(at, 9.0 * one, Stroke::new(3.0 * one, paper)) };
    }
    for (i, (name, how)) in page.moves.iter().enumerate() {
        // one after another they slide in
        let seen = ((age as f32 - 2.0 * i as f32) / 10.0).clamp(0.0, 1.0);
        let y = top.top() + (160.0 + 66.0 * i as f32) * one;
        let x = top.left() + (50.0 - 40.0 * (1.0 - seen).powi(2)) * one;
        plain(pos2(x, y), left, name, 31.0, red.gamma_multiply(seen));
        plain(pos2(x + top.width() * 0.34, y), left, how, 27.0, ink.gamma_multiply(seen));
        painter.line_segment([pos2(top.left() + 50.0 * one, y + 33.0 * one), pos2(top.right() - 50.0 * one, y + 33.0 * one)], Stroke::new(1.5 * one, ink.gamma_multiply(0.16)));
    }
    let low = top.bottom() - 40.0 * one;
    button(pos2(top.left() + 68.0 * one, low), "B", "Back", ink);
    button(pos2(top.right() - 290.0 * one, low), "L", "", ink);
    button(pos2(top.right() - 244.0 * one, low), "R", "Turn the page", ink);
}

fn snapshot(ctx: &egui::Context, top: Rect, age: u32) {
    let seen = ((240.0 - age as f32) / 30.0).clamp(0.0, 1.0);
    if seen > 0.0 {
        let one = top.height() / 720.0;
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("snapshot"))).with_clip_rect(top);
        line(&painter, pos2(top.center().x, top.bottom() - 40.0 * one), "Sticks: move and turn    L / R: zoom    D-pad left / right: tilt    X: start over    B: back", 21.0 * one, seen);
    }
}

/// the ghost of the best run: Mario's shape in pale light, his cap on and no legs
fn ghost(ctx: &egui::Context, top: Rect, ghost: Bubble) {
    let half = top.height() / 2.0;
    let middle = top.center() + vec2(ghost.at[0], -ghost.at[1]) * half;
    let one = ghost.size * half;
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("ghost"))).with_clip_rect(top);
    let color = |[r, g, b]: [u8; 3], part: f32| Color32::from_rgba_unmultiplied(r, g, b, (255.0 * part * ghost.seen) as u8);
    let shape = |points: Vec<[f32; 2]>, color: Color32| {
        // all of them can be seen from their middle
        let (n, mut mesh) = (points.len() as u32, egui::Mesh::default());
        let sum = points.iter().fold([0.0, 0.0], |s, p| [s[0] + p[0], s[1] + p[1]]);
        mesh.colored_vertex(middle + vec2(sum[0], -sum[1]) / n as f32 * one, color);
        points.iter().for_each(|p| mesh.colored_vertex(middle + vec2(p[0], -p[1]) * one, color));
        (0..n).for_each(|i| mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n));
        painter.add(egui::Shape::mesh(mesh));
    };
    let time = ctx.input(|input| input.time) as f32;
    // the body, w/ a hem that waves
    let mut body: Vec<[f32; 2]> = (0..=12).map(|i| (i as f32 / 12.0 * std::f32::consts::PI).sin_cos()).map(|(s, c)| [0.52 * c, 0.05 + 0.42 * s]).collect();
    body.extend((0..=12).map(|i| [-0.52 + i as f32 / 12.0 * 1.04, -0.82 + 0.09 * (i as f32 * 1.57 + time * 7.0).sin()]));
    shape(body, color([170, 210, 255], 0.75));
    let round = |x: f32, y: f32, w: f32, h: f32| (0..20).map(|i| (i as f32 / 20.0 * std::f32::consts::TAU).sin_cos()).map(|(s, c)| [x + w * c, y + h * s]).collect::<Vec<_>>();
    shape(round(0.0, 0.42, 0.46, 0.42), color([215, 235, 255], 0.95));
    let cap = (0..=14).map(|i| (i as f32 / 14.0 * std::f32::consts::PI).sin_cos()).map(|(s, c)| [0.5 * c, 0.58 + 0.42 * s]).collect();
    shape(cap, color([120, 170, 255], 1.0));
    shape(round(0.0, 0.58, 0.56, 0.09), color([95, 145, 240], 1.0));
    for x in [-0.15, 0.15] {
        shape(round(x, 0.36, 0.06, 0.12), color([40, 60, 120], 1.0));
    }
}

/// the bubble that brings Mario back: thin and clear in its middle, bright at its edge, w/ a light on it
fn bubble(ctx: &egui::Context, top: Rect, bubble: Bubble) {
    let half = top.height() / 2.0;
    let middle = top.center() + vec2(bubble.at[0], -bubble.at[1]) * half;
    let size = bubble.size * half;
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("bubble"))).with_clip_rect(top);
    const AROUND: u32 = 48;
    // from its middle out: how far, its colour and how thick that is
    let rings = [(0.0, [225, 245, 255], 0.05), (0.62, [200, 235, 255], 0.10), (0.86, [170, 215, 255], 0.28), (0.965, [240, 250, 255], 0.72), (1.0, [255, 255, 255], 0.0)];
    let mut mesh = egui::Mesh::default();
    for (far, [r, g, b], thick) in rings {
        for i in 0..AROUND {
            let turn = i as f32 / AROUND as f32 * std::f32::consts::TAU;
            // a little pink on one side and green on the other, like soap
            let soap = (turn * 2.0).sin() * 28.0 * far;
            let color = Color32::from_rgba_unmultiplied((r as f32 + soap).clamp(0.0, 255.0) as u8, (g as f32 - soap).clamp(0.0, 255.0) as u8, b, (255.0 * thick * bubble.seen) as u8);
            mesh.colored_vertex(middle + vec2(turn.cos(), turn.sin()) * size * far, color);
        }
    }
    for ring in 0..rings.len() as u32 - 1 {
        for i in 0..AROUND {
            let (a, b) = (ring * AROUND + i, ring * AROUND + (i + 1) % AROUND);
            mesh.add_triangle(a, b, a + AROUND);
            mesh.add_triangle(b, b + AROUND, a + AROUND);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
    let light = Color32::from_white_alpha((190.0 * bubble.seen) as u8);
    let arc: Vec<Pos2> = (0..=10).map(|i| {
        let turn = (195.0 + 5.5 * i as f32).to_radians();
        middle + vec2(turn.cos(), turn.sin()) * size * 0.76
    }).collect();
    for &end in [arc[0], arc[10]].iter() {
        painter.circle_filled(end, size * 0.035, light);
    }
    painter.add(egui::Shape::line(arc, Stroke::new(size * 0.07, light)));
    painter.circle_filled(middle + vec2(0.45, 0.55) * size, size * 0.045, light);
}

/// the level's time, and the best one under it
fn clock(ctx: &egui::Context, top: Rect, clock: Clock) {
    let one = top.height() / 720.0;
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("speedrun timer"))).with_clip_rect(top);
    let middle = pos2(top.center().x, top.top() + 34.0 * one);
    let now = ctx.input(|input| input.time);
    let new = clock.done == Some(true);
    // a new best time blinks
    let seen = if new && now % 0.6 > 0.42 { 0.35 } else { 1.0 };
    let said = line(&painter, middle, &text(clock.now), 40.0 * one, seen);
    let under = match (clock.done, clock.best) {
        (Some(true), Some(best)) => format!("NEW BEST  -{}", text(best - clock.now.min(best))),
        (Some(true), None) => "NEW BEST".to_owned(),
        (Some(false), Some(best)) => format!("+{}", text(clock.now.saturating_sub(best))),
        (_, Some(best)) => format!("BEST {}", text(best)),
        _ => return,
    };
    line(&painter, pos2(middle.x, said.bottom() + 10.0 * one), &under, 20.0 * one, 1.0);
}

/// how far a hit throws it, by sixtieths of a second since: its x, then its y
const SHAKE_X: [(f32, f32); 9] = [(0.0, 0.0), (2.0, -8.0), (4.0, 0.0), (6.0, -6.0), (8.0, 0.0), (10.0, -4.0), (12.0, 0.0), (14.0, -2.0), (16.0, 0.0)];
const SHAKE_Y: [(f32, f32); 10] = [(0.0, 0.0), (1.0, 8.0), (3.0, -8.0), (5.0, 6.0), (7.0, -6.0), (9.0, 4.0), (11.0, -4.0), (13.0, 2.0), (15.0, -2.0), (16.0, 0.0)];

fn along(keys: &[(f32, f32)], at: f32) -> f32 {
    keys.windows(2).find(|two| (two[0].0..two[1].0).contains(&at)).map_or(0.0, |two| two[0].1 + (two[1].1 - two[0].1) * (at - two[0].0) / (two[1].0 - two[0].0))
}

fn mix(from: Color32, to: Color32, part: f32) -> Color32 {
    let one = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * part.clamp(0.0, 1.0)) as u8;
    Color32::from_rgb(one(from.r(), to.r()), one(from.g(), to.g()), one(from.b(), to.b()))
}

/// the strokes of 1 to 6, around their middle, 30 high
fn digit(left: u8) -> Vec<Pos2> {
    let arc = |x: f32, y: f32, r: f32, from: f32, to: f32| (0..=10).map(move |i| {
        let turn = (from + (to - from) * i as f32 / 10.0).to_radians();
        pos2(x + r * turn.sin(), y - r * turn.cos())
    });
    match left {
        1 => vec![pos2(-5.0, -9.0), pos2(1.0, -13.0), pos2(1.0, 13.0)],
        2 => arc(0.0, -6.0, 7.0, -80.0, 125.0).chain([pos2(-8.0, 13.0), pos2(8.5, 13.0)]).collect(),
        4 => vec![pos2(4.0, 13.0), pos2(4.0, -13.0), pos2(-9.0, 6.0), pos2(9.0, 6.0)],
        5 => [pos2(8.0, -13.0), pos2(-6.0, -13.0), pos2(-7.0, -1.0)].into_iter().chain(arc(0.0, 4.5, 8.5, -50.0, 235.0)).collect(),
        6 => [pos2(5.0, -13.0), pos2(-4.0, -4.0)].into_iter().chain(arc(0.0, 5.0, 8.0, -75.0, 285.0)).collect(),
        _ => arc(0.0, -6.5, 6.5, -70.0, 180.0).chain(arc(0.0, 6.5, 7.0, 0.0, 250.0)).collect(),
    }
}

/// Odyssey's health: a ring in three pieces around a heart, under the game's own clock. top is where the top screen shows
fn health(ctx: &egui::Context, top: Rect, health: Health) {
    let now = ctx.input(|input| input.time);
    // it comes in from the right when it wasn't there
    let id = egui::Id::new("health shown");
    // a picture that came late isn't one without it: it was in the last one drawn
    let pass = ctx.cumulative_pass_nr();
    let since = ctx.data(|data| data.get_temp::<(f64, f64, u64)>(id)).filter(|(_, last, drawn)| now - last < 0.5 || pass - drawn <= 1).map_or(now, |(since, ..)| since);
    ctx.data_mut(|data| data.insert_temp(id, (since, now, pass)));
    let coming = (((now - since) * 60.0 / 20.0) as f32).clamp(0.0, 1.0);
    let coming = 1.0 - (1.0 - coming).powi(2);

    // its sizes are for a picture 720 high
    let one = top.height() / 720.0;
    let age = health.age as f32 * 2.0;
    let shake = if health.hit { vec2(along(&SHAKE_X, age), along(&SHAKE_Y, age)) } else { egui::Vec2::ZERO };
    let middle = top.right_top() + (vec2(-84.0 + 36.0 * (1.0 - coming), 142.0) + shake) * one;
    let turned = -60.0 * (1.0 - coming);
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("health"))).with_clip_rect(top);
    let fade = |color: Color32| color.gamma_multiply(coming);

    let ring = |from: f32, to: f32, radius: f32, thick: f32, color: Color32| {
        let count = ((to - from) / 5.0) as usize + 1;
        let points: Vec<Pos2> = (0..=count)
            .map(|i| {
                let turn = (from + (to - from) * i as f32 / count as f32 + turned).to_radians();
                middle + vec2(turn.sin(), -turn.cos()) * radius * one
            })
            .collect();
        painter.add(egui::Shape::line(points, Stroke::new(thick * one, fade(color))));
    };
    ring(0.0, 360.0, 35.5, 15.0, Color32::from_black_alpha(110));
    let color = match health.left {
        0 | 1 => Color32::from_rgb(240, 0, 5),
        2 => Color32::from_rgb(255, 255, 0),
        _ => Color32::from_rgb(0, 255, 0),
    };
    for piece in 0..health.left.min(FULL) {
        let from = 120.0 * f32::from(piece);
        ring(from + 4.0, from + 116.0, 35.5, 9.0, color);
    }
    // a Life-Up Heart's three are a second ring around it
    if health.more {
        ring(0.0, 360.0, 49.0, 12.0, Color32::from_black_alpha(110));
        for piece in 0..health.left.saturating_sub(FULL) {
            let from = 120.0 * f32::from(piece);
            ring(from + 3.0, from + 117.0, 49.0, 7.0, Color32::from_rgb(0, 255, 255));
        }
    }

    // the heart, white, and red in turns at the last piece
    let blink = if health.left <= 1 {
        let at = (now * 60.0 % 30.0) as f32;
        if at < 2.0 { at / 2.0 } else { 1.0 - (at - 2.0) / 9.0 }
    } else {
        0.0
    };
    let heart = mix(Color32::WHITE, Color32::from_rgb(240, 0, 5), blink);
    let edge: Vec<Pos2> = (0..48)
        .map(|i| {
            let t = i as f32 / 48.0 * std::f32::consts::TAU;
            let x = 16.0 * t.sin().powi(3);
            let y = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
            middle + vec2(x * 1.45, -y * 1.35) * one
        })
        .collect();
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(middle, fade(heart));
    for (i, &point) in edge.iter().enumerate() {
        mesh.colored_vertex(point, fade(heart));
        mesh.add_triangle(0, i as u32 + 1, (i as u32 + 1) % edge.len() as u32 + 1);
    }
    painter.add(egui::Shape::mesh(mesh));
    painter.add(egui::Shape::closed_line(edge, Stroke::new(1.5 * one, fade(heart))));

    if health.left > 0 {
        let points: Vec<Pos2> = digit(health.left).into_iter().map(|at| middle + (egui::emath::Rot2::from_angle(0.05) * (at.to_vec2() * 0.78) + vec2(0.0, -3.0)) * one).collect();
        let dark = fade(Color32::from_rgb(40, 40, 45));
        for &end in [points[0], points[points.len() - 1]].iter() {
            painter.circle_filled(end, 2.6 * one, dark);
        }
        painter.add(egui::Shape::line(points, Stroke::new(5.2 * one, dark)));
    }
}

/// the edge of a crescent like a Power Moon's, 2 high and around its middle, and its triangles
fn crescent() -> (Vec<Pos2>, Vec<[u32; 3]>) {
    const PARTS: usize = 14;
    // its outer side is most of a circle, the inner one a smaller circle's, and both meet at the tips
    let tip = 62.0f32.to_radians();
    let inner = 0.74f32;
    let shift = tip.cos() + (inner * inner - tip.sin().powi(2)).max(0.0).sqrt();
    let side = |radius: f32, from: f32, to: f32, x: f32| (0..=PARTS).map(move |i| {
        let turn = from + (to - from) * i as f32 / PARTS as f32;
        pos2(x + radius * turn.cos(), -radius * turn.sin())
    });
    let reach = std::f32::consts::PI - (tip.sin() / inner).min(1.0).asin();
    let outer: Vec<Pos2> = side(1.0, tip, std::f32::consts::TAU - tip, 0.0).collect();
    let hollow: Vec<Pos2> = side(inner, reach, std::f32::consts::TAU - reach, shift).collect();
    let mut triangles = Vec::new();
    for i in 0..PARTS as u32 {
        let (a, b) = (i, i + PARTS as u32 + 1);
        triangles.extend([[a, a + 1, b], [a + 1, b + 1, b]]);
    }
    let edge = outer.iter().chain(&hollow).copied().collect();
    (edge, triangles)
}

fn moon(painter: &egui::Painter, middle: Pos2, size: f32, color: Color32, edge: Color32) {
    let (corners, triangles) = crescent();
    let lean = egui::emath::Rot2::from_angle(-0.35);
    let at = |p: Pos2| middle + lean * (p.to_vec2() * size);
    let half = corners.len() / 2;
    let line: Vec<Pos2> = corners[..half].iter().chain(corners[half..].iter().rev()).map(|&p| at(p)).collect();
    painter.add(egui::Shape::closed_line(line, Stroke::new(size * 0.34, edge)));
    let mut mesh = egui::Mesh::default();
    corners.iter().for_each(|&p| mesh.colored_vertex(at(p), color));
    triangles.iter().for_each(|t| mesh.add_triangle(t[0], t[1], t[2]));
    painter.add(egui::Shape::mesh(mesh));
    if size > 9.0 {
        for y in [-0.16, 0.2] {
            painter.circle_filled(at(pos2(-0.62, y)), size * 0.09, Color32::from_black_alpha(color.a()));
        }
    }
}

fn star(painter: &egui::Painter, middle: Pos2, size: f32, color: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(middle, color);
    for i in 0..10 {
        let turn = i as f32 * std::f32::consts::PI / 5.0;
        mesh.colored_vertex(middle + vec2(turn.sin(), -turn.cos()) * size * if i % 2 == 0 { 1.0 } else { 0.44 }, color);
    }
    (0..10).for_each(|i| mesh.add_triangle(0, i + 1, (i + 1) % 10 + 1));
    painter.add(egui::Shape::mesh(mesh));
}

/// what's left to find while he looks around: a moon or a medal in a dark ring, and how many steps it is to there
fn hints(ctx: &egui::Context, top: Rect, hints: &[zakuro_core::spyglass::Hint], beside: [u32; 2]) {
    let (one, half) = (top.height() / 720.0, top.height() / 2.0);
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("hints"))).with_clip_rect(top);
    for hint in hints {
        let middle = top.center() + vec2(hint.at.at[0], -hint.at.at[1]) * half;
        let color = |r, g, b, a: f32| Color32::from_rgba_unmultiplied(r, g, b, (a * hint.at.seen) as u8);
        painter.circle(middle, 25.0 * one, color(20, 20, 40, 165.0), Stroke::new(3.0 * one, color(255, 255, 255, 220.0)));
        if hint.moon {
            moon(&painter, middle + vec2(4.0, 0.0) * one, 13.0 * one, color(255, 214, 40, 255.0), color(150, 96, 0, 255.0));
        } else {
            star(&painter, middle, 17.0 * one, color(255, 214, 40, 255.0));
        }
        line(&painter, middle + vec2(0.0, 42.0) * one, &hint.far.to_string(), 21.0 * one, hint.at.seen);
    }
    // and how many are further left or right than the picture goes
    for (side, count) in [(-1.0, beside[0]), (1.0, beside[1])].into_iter().filter(|(_, count)| *count > 0) {
        let edge = if side < 0.0 { top.left_center() } else { top.right_center() };
        let tip = edge - vec2(side * 18.0, 0.0) * one;
        let back = tip - vec2(side * 24.0, 0.0) * one;
        painter.add(egui::Shape::convex_polygon(vec![tip, back - vec2(0.0, 20.0) * one, back + vec2(0.0, 20.0) * one], Color32::WHITE, Stroke::new(3.0 * one, Color32::from_black_alpha(150))));
        line(&painter, back - vec2(side * 24.0, 0.0) * one, &count.to_string(), 30.0 * one, 1.0);
    }
}

/// bigger for a moment when it was just taken
fn pop(taken: Option<(usize, u32)>, which: usize) -> f32 {
    taken.filter(|(one, age)| *one == which && *age < 24).map_or(1.0, |(_, age)| 1.0 + 0.9 * (1.0 - age as f32 / 24.0) * (age as f32 / 4.0).min(1.0))
}

/// on the world map: the levels of that world that open for moons, under its name
fn gates(ctx: &egui::Context, top: Rect, here: &zakuro_core::gates::Here) {
    let one = top.height() / 720.0;
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("gates"))).with_clip_rect(top);
    let (gold, edge) = (Color32::from_rgb(255, 214, 40), Color32::from_rgb(150, 96, 0));
    for (i, (name, needs)) in here.gates.iter().enumerate() {
        let open = here.moons >= *needs;
        let pill = Rect::from_min_size(top.left_top() + vec2(28.0, 104.0 + 56.0 * i as f32) * one, vec2(316.0, 48.0) * one);
        painter.rect_filled(pill, 24.0 * one, Color32::from_black_alpha(if open { 90 } else { 150 }));
        moon(&painter, pill.left_center() + vec2(178.0, 0.0) * one, 17.0 * one, gold, edge);
        let count = if open { "open".to_owned() } else { format!("{}/{needs}", here.moons) };
        line(&painter, pill.left_center() + vec2(250.0, 0.0) * one, &count, 27.0 * one, 1.0);
        line(&painter, pill.left_center() + vec2(84.0, 0.0) * one, name, 27.0 * one, if open { 0.7 } else { 1.0 });
    }
}

/// the level's three Star Medals under the coins, a small copy of the counter on the game's bottom screen: a piece of its
/// green bar, dashed rings, and the gold coins in them that Mario has
fn medals(ctx: &egui::Context, top: Rect, count: Medals) {
    let one = top.height() / 720.0;
    // the real one, the game's own counter off the bottom screen, w/ a frame around it
    let real = Rect::from_min_size(top.left_top() + vec2(16.0, 92.0) * one, vec2(196.0, 73.5) * one);
    let to = [(real.left() - top.left()) / top.width(), (real.top() - top.top()) / top.height(), real.width() / top.width(), real.height() / top.height()];
    if zakuro_gpu::set_counter(Some(zakuro_gpu::BottomPiece { from: [113.0 / 320.0, 3.0 / 240.0, 96.0 / 320.0, 36.0 / 240.0], to })) {
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("medals"))).with_clip_rect(top);
        painter.rect_stroke(real, 3.0 * one, Stroke::new(3.0 * one, Color32::from_black_alpha(120)), egui::StrokeKind::Outside);
        return;
    }
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("medals"))).with_clip_rect(top);
    let bar = Rect::from_min_size(top.left_top() + vec2(16.0, 96.0) * one, vec2(204.0, 64.0) * one);
    painter.rect_filled(bar, 14.0 * one, Color32::from_rgba_unmultiplied(82, 235, 82, 225));
    painter.rect_stroke(bar, 14.0 * one, Stroke::new(3.0 * one, Color32::from_rgb(30, 130, 40)), egui::StrokeKind::Inside);
    for (i, &found) in count.found.iter().enumerate() {
        let (middle, size) = (top.left_top() + vec2(52.0 + 66.0 * i as f32, 128.0) * one, 23.0 * one * pop(count.taken, i));
        if found {
            painter.circle(middle, size, Color32::from_rgb(255, 214, 40), Stroke::new(size * 0.16, Color32::from_rgb(120, 78, 0)));
            painter.circle_stroke(middle, size * 0.8, Stroke::new(size * 0.09, Color32::from_rgb(255, 246, 170)));
            star(&painter, middle, size * 0.62, Color32::from_rgb(255, 252, 225));
        } else {
            for dash in 0..12 {
                let at = |part: f32| {
                    let turn = (dash as f32 + part) * std::f32::consts::TAU / 12.0;
                    middle + vec2(turn.cos(), turn.sin()) * size
                };
                painter.line_segment([at(0.0), at(0.6)], Stroke::new(size * 0.17, Color32::from_rgb(20, 20, 20)));
            }
        }
    }
}

/// the level's Power Moons under them: gold ones were found
fn moons(ctx: &egui::Context, top: Rect, count: Count, row: usize) {
    let one = top.height() / 720.0;
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("moons"))).with_clip_rect(top);
    for (i, &found) in count.found.iter().take(count.of).enumerate() {
        let middle = top.left_top() + vec2(52.0 + 62.0 * (i % 5) as f32, 128.0 + 68.0 * row as f32 + 54.0 * (i / 5) as f32) * one;
        let (color, edge) = if found { (Color32::from_rgb(255, 214, 40), Color32::from_rgb(150, 96, 0)) } else { (Color32::from_black_alpha(70), Color32::from_rgba_unmultiplied(255, 255, 255, 150)) };
        moon(&painter, middle, 22.0 * one * pop(count.taken, i), color, edge);
    }
}

/// one line of white text w/ a soft dark edge, its middle at that point
fn line(painter: &egui::Painter, middle: Pos2, text: &str, size: f32, seen: f32) -> Rect {
    let font = egui::FontId::proportional(size);
    let edge = (size * 0.055).max(1.0);
    for i in 0..8 {
        let turn = i as f32 * std::f32::consts::TAU / 8.0;
        painter.text(middle + vec2(turn.cos(), turn.sin()) * edge, egui::Align2::CENTER_CENTER, text, font.clone(), Color32::from_black_alpha((90.0 * seen) as u8));
    }
    // a second time a hair further right: it's thicker that way
    painter.text(middle + vec2(size * 0.03, 0.0), egui::Align2::CENTER_CENTER, text, font.clone(), Color32::WHITE.gamma_multiply(seen));
    painter.text(middle, egui::Align2::CENTER_CENTER, text, font, Color32::WHITE.gamma_multiply(seen))
}

/// all of Mario's coins, where the game has its count of up to 99
fn purse(ctx: &egui::Context, top: Rect, coins: u32, paid: Option<(u32, u32)>) {
    let one = top.height() / 720.0;
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("purse"))).with_clip_rect(top);
    let pill = Rect::from_min_size(top.left_top() + vec2(10.0, 8.0) * one, vec2(236.0, 74.0) * one);
    painter.rect_filled(pill, 37.0 * one, Color32::from_rgb(44, 34, 30));
    let at = pill.left_center() + vec2(40.0, 0.0) * one;
    painter.circle(at, 25.0 * one, Color32::from_rgb(255, 214, 40), Stroke::new(4.0 * one, Color32::from_rgb(150, 96, 0)));
    painter.rect_filled(Rect::from_center_size(at, vec2(8.0, 26.0) * one), 4.0 * one, Color32::from_rgb(190, 130, 0));
    line(&painter, pill.left_center() + vec2(148.0, 0.0) * one, &coins.to_string(), 48.0 * one, 1.0);
    if let Some((cost, age)) = paid.filter(|(cost, _)| *cost > 0) {
        let age = age as f32;
        let seen = ((240.0 - age) / 30.0).clamp(0.0, 1.0);
        line(&painter, pill.right_center() + vec2(62.0, -(age * 0.3).min(14.0)) * one, &format!("-{cost}"), 48.0 * one, seen);
    }
}

/// Claude's mark: twelve rays from the middle
fn mark(painter: &egui::Painter, middle: Pos2, size: f32, color: Color32) {
    for i in 0..12 {
        let turn = (i as f32 + 0.35) * std::f32::consts::TAU / 12.0;
        let (out, side) = (vec2(turn.cos(), turn.sin()), vec2(-turn.sin(), turn.cos()));
        let far = size * [1.0, 0.86, 0.95, 0.82][i % 4];
        let ray = vec![middle - side * size * 0.05, middle + out * far - side * size * 0.10, middle + out * far * 1.04, middle + out * far + side * size * 0.10, middle + side * size * 0.05];
        painter.add(egui::Shape::convex_polygon(ray, color, Stroke::NONE));
    }
    painter.circle_filled(middle, size * 0.22, color);
}

/// the Claude world on the level select: its tab, the page with its levels, and what covers the way in
fn claude(ctx: &egui::Context, top: Rect, page: &zakuro_core::claude::Page) {
    use zakuro_core::claude::{world, Page, PLACES, SIDE, WORLDS};
    let one = top.height() / 720.0;
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("claude"))).with_clip_rect(top);
    let (coral, cream, ink) = (Color32::from_rgb(217, 119, 87), Color32::from_rgb(250, 244, 230), Color32::from_rgb(52, 38, 36));
    let plain = |at: Pos2, anchor: egui::Align2, text: &str, size: f32, color: Color32| painter.text(at, anchor, text, egui::FontId::proportional(size * one), color);
    let middle = egui::Align2::CENTER_CENTER;
    let sky = |colors: [[u8; 3]; 3], seen: f32| {
        let [above, below, _] = colors.map(|[r, g, b]| Color32::from_rgb(r, g, b).gamma_multiply(seen));
        let mut mesh = egui::Mesh::default();
        for (at, color) in [(top.left_top(), above), (top.right_top(), above), (top.right_bottom(), below), (top.left_bottom(), below)] {
            mesh.colored_vertex(at, color);
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        painter.add(mesh);
    };
    // each world's own sign: the drawer's mark, and a hat for the kingdoms
    let night = Color32::from_rgb(62, 58, 84);
    let sign = |which: usize, at: Pos2, size: f32, seen: f32| {
        if which == 0 {
            return mark(&painter, at, size, coral.gamma_multiply(seen));
        }
        if which == 2 {
            // a big button with four holes
            painter.circle_filled(at, size, Color32::from_rgb(70, 120, 214).gamma_multiply(seen));
            painter.circle_stroke(at, size * 0.78, Stroke::new(size * 0.10, Color32::from_rgb(170, 200, 246).gamma_multiply(seen)));
            for (x, y) in [(-0.26, -0.26), (0.26, -0.26), (0.26, 0.26), (-0.26, 0.26)] {
                painter.circle_filled(at + vec2(x, y) * size, size * 0.13, night.gamma_multiply(seen));
            }
            return;
        }
        let (cloth, band) = (night.gamma_multiply(seen), Color32::from_rgb(244, 199, 92).gamma_multiply(seen));
        painter.add(egui::epaint::EllipseShape::filled(at + vec2(0.0, size * 0.62), vec2(size * 1.15, size * 0.30), cloth));
        painter.rect_filled(Rect::from_center_size(at - vec2(0.0, size * 0.12), vec2(size * 1.3, size * 1.45)), size * 0.18, cloth);
        painter.rect_filled(Rect::from_center_size(at + vec2(0.0, size * 0.32), vec2(size * 1.3, size * 0.26)), 0.0, band);
    };
    match page {
        Page::Tab { worlds } => {
            let count = worlds.iter().filter(|there| **there).count();
            let tab = Rect::from_min_size(top.left_bottom() + vec2(24.0, -92.0) * one, vec2(106.0 + 130.0 * count as f32, 60.0) * one);
            painter.rect_filled(tab, 14.0 * one, cream);
            painter.rect_stroke(tab, 14.0 * one, Stroke::new(4.0 * one, if worlds[0] { coral } else { night }), egui::StrokeKind::Inside);
            for (i, which) in (0..3).filter(|&which| worlds[which]).enumerate() {
                let at = tab.left_center() + vec2(40.0 + 130.0 * i as f32, 0.0) * one;
                sign(which, at, 21.0 * one, 1.0);
                plain(at + vec2(58.0, 0.0) * one, middle, &format!("- {}", which + 1), 36.0, ink);
            }
            painter.circle_filled(tab.right_center() - vec2(40.0, 0.0) * one, 19.0 * one, ink);
            plain(tab.right_center() - vec2(40.0, 0.0) * one, middle, "X", 24.0, cream);
        }
        Page::Shop { picked, slide, age, coins, has, wearing, says, pictures } => {
            use zakuro_core::outfit::OUTFITS;
            // a tent of red and white stripes, a counter, and the outfits on a rail
            painter.rect_filled(top, 0.0, Color32::from_rgb(255, 236, 206));
            let stripes = 16;
            for i in 0..stripes {
                let wide = top.width() / stripes as f32;
                let left = top.left() + wide * i as f32;
                let color = if i % 2 == 0 { Color32::from_rgb(214, 60, 52) } else { cream };
                painter.rect_filled(Rect::from_min_max(pos2(left, top.top()), pos2(left + wide + 1.0, top.top() + 92.0 * one)), 0.0, color);
                painter.circle_filled(pos2(left + wide / 2.0, top.top() + 92.0 * one), wide / 2.0, color);
            }
            painter.line_segment([pos2(top.left(), top.top() + 182.0 * one), pos2(top.right(), top.top() + 182.0 * one)], Stroke::new(8.0 * one, Color32::from_rgb(150, 104, 66)));
            painter.rect_filled(Rect::from_min_max(pos2(top.left(), top.bottom() - 176.0 * one), top.right_bottom()), 0.0, Color32::from_rgb(196, 138, 88));
            painter.rect_filled(Rect::from_min_max(pos2(top.left(), top.bottom() - 188.0 * one), pos2(top.right(), top.bottom() - 164.0 * one)), 0.0, Color32::from_rgb(224, 170, 116));
            let color = |[r, g, b]: [f32; 3]| Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8);
            for (at, outfit) in OUTFITS.iter().enumerate() {
                let off = at as f32 - slide;
                if off.abs() > 3.6 {
                    continue;
                }
                let size = one * (1.0 - 0.28 * off.abs().min(1.0));
                let sway = if at == *picked { (*age as f32 * 0.05).sin() * 4.0 } else { 0.0 };
                let on = |x: f32, y: f32| pos2(top.center().x + off * 260.0 * one + (x + sway * y / 200.0) * size, top.top() + 186.0 * one + y * size);
                let (cloth, blue) = (color(outfit.colors[0]), color(outfit.colors[1]));
                let shade = |c: Color32| Color32::from_rgb((c.r() as f32 * 0.78) as u8, (c.g() as f32 * 0.78) as u8, (c.b() as f32 * 0.78) as u8);
                let shape = |points: Vec<Pos2>, fill: Color32| {
                    painter.add(egui::Shape::convex_polygon(points, fill, Stroke::NONE));
                };
                let painted = pictures.iter().find(|(which, _)| *which == at);
                if let Some((_, picture)) = painted {
                    let (wide, high) = zakuro_core::dress::PORTRAIT;
                    let id = egui::Id::new(("an outfit", at));
                    let texture = ctx.data(|data| data.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
                        let texture = ctx.load_texture("an outfit", egui::ColorImage::from_rgba_unmultiplied([wide, high], picture), egui::TextureOptions::LINEAR);
                        ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
                        texture
                    });
                    painter.image(texture.id(), Rect::from_min_max(on(-134.0, -44.0), on(134.0, 268.0)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                } else {
                painter.line_segment([on(0.0, -8.0), on(0.0, 34.0)], Stroke::new(5.0 * size, Color32::from_rgb(120, 120, 126)));
                // shirt: arms, then body
                shape(vec![on(-58.0, 44.0), on(-34.0, 36.0), on(-40.0, 96.0), on(-104.0, 128.0), on(-116.0, 92.0)], shade(cloth));
                shape(vec![on(34.0, 36.0), on(58.0, 44.0), on(116.0, 92.0), on(104.0, 128.0), on(40.0, 96.0)], shade(cloth));
                shape(vec![on(-50.0, 38.0), on(50.0, 38.0), on(58.0, 130.0), on(-58.0, 130.0)], cloth);
                // overalls: straps, bib, legs, two buttons
                shape(vec![on(-46.0, 38.0), on(-24.0, 38.0), on(-22.0, 92.0), on(-46.0, 92.0)], blue);
                shape(vec![on(24.0, 38.0), on(46.0, 38.0), on(46.0, 92.0), on(22.0, 92.0)], blue);
                shape(vec![on(-50.0, 84.0), on(50.0, 84.0), on(66.0, 176.0), on(-66.0, 176.0)], blue);
                shape(vec![on(-66.0, 172.0), on(2.0, 172.0), on(-10.0, 250.0), on(-70.0, 250.0)], blue);
                shape(vec![on(-2.0, 172.0), on(66.0, 172.0), on(70.0, 250.0), on(10.0, 250.0)], shade(blue));
                for x in [-35.0, 35.0] {
                    painter.circle_filled(on(x, 90.0), 9.0 * size, Color32::from_rgb(255, 220, 70));
                }
                // the cap, on the hanger's hook
                painter.add(egui::epaint::EllipseShape::filled(on(16.0, 6.0), vec2(64.0, 15.0) * size, shade(cloth)));
                painter.add(egui::epaint::EllipseShape::filled(on(-6.0, -18.0), vec2(56.0, 34.0) * size, cloth));
                painter.circle_filled(on(8.0, -20.0), 17.0 * size, Color32::WHITE);
                plain(on(8.0, -20.0), middle, "M", 25.0 * size / one, cloth);
                }
                let (own, tag) = (has >> at & 1 == 1, on(0.0, 292.0));
                if own {
                    plain(tag, middle, if at == *wearing { "Wearing it" } else { "Yours" }, 26.0 * size / one, ink);
                } else {
                    painter.circle(tag - vec2(38.0, 0.0) * size, 15.0 * size, Color32::from_rgb(255, 214, 40), Stroke::new(3.0 * size, Color32::from_rgb(120, 78, 0)));
                    plain(tag + vec2(12.0, 0.0) * size, middle, &outfit.price.to_string(), 32.0 * size / one, ink);
                }
            }
            let outfit = &OUTFITS[*picked];
            line(&painter, top.left_top() + vec2(150.0, 56.0) * one, "Toad House", 44.0 * one, 1.0);
            let purse = Rect::from_min_size(top.right_top() + vec2(-200.0, 26.0) * one, vec2(176.0, 60.0) * one);
            painter.rect_filled(purse, 30.0 * one, ink);
            painter.circle(purse.left_center() + vec2(36.0, 0.0) * one, 19.0 * one, Color32::from_rgb(255, 214, 40), Stroke::new(3.0 * one, Color32::from_rgb(120, 78, 0)));
            plain(purse.left_center() + vec2(108.0, 0.0) * one, middle, &coins.to_string(), 36.0, cream);
            line(&painter, pos2(top.center().x, top.bottom() - 134.0 * one), outfit.name, 50.0 * one, 1.0);
            plain(pos2(top.center().x, top.bottom() - 90.0 * one), middle, if says.is_empty() { outfit.about } else { says }, 27.0, ink);
            let hint = |x: f32, button: &str, text: &str| {
                let at = pos2(x, top.bottom() - 40.0 * one);
                painter.circle_filled(at, 18.0 * one, ink);
                plain(at, middle, button, 23.0, cream);
                plain(at + vec2(30.0, 0.0) * one, egui::Align2::LEFT_CENTER, text, 25.0, ink);
            };
            hint(top.left() + 50.0 * one, "B", "Back");
            if pictures.len() > 1 {
                hint(top.left() + 176.0 * one, "L", "");
                hint(top.left() + 222.0 * one, "R", "Five further");
            }
            if picked != wearing {
                hint(top.right() - 176.0 * one, "A", if has >> picked & 1 == 1 { "Wear" } else { "Buy" });
            }
        }
        Page::Going { picked, seen } => {
            let place = &PLACES[*picked];
            sky(place.colors, *seen);
            if world(*picked) == 1 {
                painter.circle_filled(top.center() - vec2(0.0, 92.0) * one, 88.0 * one, cream.gamma_multiply(*seen));
            }
            sign(world(*picked), top.center() - vec2(0.0, 96.0) * one, if world(*picked) == 1 { 52.0 } else { 62.0 } * one, *seen);
            line(&painter, top.center() + vec2(0.0, 26.0) * one, place.name, 68.0 * one, *seen);
        }
        Page::Open { picked, slide, age, moons, medals, coins, picture, worlds } => {
            let own = &WORLDS[world(*picked)];
            let place = &PLACES[*picked];
            sky(place.colors, 1.0);
            let [r, g, b] = place.colors[2].map(u32::from);
            let ink_ = if r * 3 + g * 6 + b < 1100 { cream } else { ink };
            let ground = Color32::from_rgb(place.colors[2][0], place.colors[2][1], place.colors[2][2]);
            painter.add(egui::epaint::EllipseShape::filled(pos2(top.center().x, top.bottom() + 210.0 * one), vec2(top.width() * 0.75, 420.0 * one), ground));
            let hang = |at: usize| pos2(top.center().x + (at as f32 - slide) * 700.0 * one, top.top() + 318.0 * one);
            for at in own.clone() {
                let spot = hang(at) + vec2(0.0, (*age as f32 * 0.03 + at as f32).sin() * 5.0 * one);
                if (at as f32 - slide).abs() > 1.6 {
                    continue;
                }
                painter.add(egui::epaint::EllipseShape::filled(pos2(spot.x, top.top() + 520.0 * one), vec2(190.0, 26.0) * one, Color32::from_black_alpha(46)));
                if let Some(picture) = picture.as_ref().filter(|_| at == *picked) {
                    let image = egui::ColorImage::from_rgba_unmultiplied([SIDE, SIDE], picture);
                    let id = egui::Id::new("claude's model");
                    let kept = ctx.data(|data| data.get_temp::<egui::TextureHandle>(id));
                    let texture = match kept {
                        Some(mut texture) => {
                            texture.set(image, egui::TextureOptions::LINEAR);
                            texture
                        }
                        None => ctx.load_texture("claude's model", image, egui::TextureOptions::LINEAR),
                    };
                    painter.image(texture.id(), Rect::from_center_size(spot, vec2(470.0, 470.0) * one), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    ctx.data_mut(|data| data.insert_temp(id, texture));
                } else {
                    // not drawn yet, or on its way: a sheet of paper with a pencil's first lines
                    let sheet = Rect::from_center_size(spot, vec2(290.0, 290.0) * one);
                    painter.rect_filled(sheet, 10.0 * one, cream);
                    for i in 1..8 {
                        let y = sheet.top() + sheet.height() * i as f32 / 8.0;
                        painter.line_segment([pos2(sheet.left(), y), pos2(sheet.right(), y)], Stroke::new(1.5 * one, Color32::from_rgb(206, 218, 236)));
                    }
                    if PLACES[at].stage.is_none() {
                        plain(sheet.center(), middle, "?", 150.0, Color32::from_rgb(120, 150, 214));
                    }
                }
            }
            // the name of the world, like the map writes it
            if world(*picked) == 1 {
                painter.circle_filled(top.left_top() + vec2(62.0, 60.0) * one, 44.0 * one, cream);
            }
            sign(world(*picked), top.left_top() + vec2(62.0, 58.0) * one, if world(*picked) == 1 { 28.0 } else { 34.0 } * one, 1.0);
            line(&painter, top.left_top() + vec2(150.0, 58.0) * one, &if own.start == 0 { format!("- {}", picked + 1) } else { format!("{}-{}", world(*picked) + 1, picked - own.start + 1) }, 54.0 * one, 1.0);
            line(&painter, pos2(top.center().x, top.top() + 560.0 * one), place.name, 54.0 * one, 1.0);
            plain(pos2(top.center().x, top.top() + 606.0 * one), middle, place.about, 26.0, ink_);
            if moons.1 > 0 {
                let at = top.right_top() + vec2(-150.0, 58.0) * one;
                moon(&painter, at, 24.0 * one, Color32::from_rgb(255, 214, 40), Color32::from_rgb(150, 96, 0));
                line(&painter, at + vec2(76.0, 0.0) * one, &format!("{}/{}", moons.0, moons.1), 38.0 * one, 1.0);
            }
            let coin = |at: Pos2, size: f32| {
                painter.circle(at, size * one, Color32::from_rgb(255, 214, 40), Stroke::new(size * 0.16 * one, Color32::from_rgb(120, 78, 0)));
            };
            if place.stage.is_some() {
                for i in 0..3 {
                    let at = top.right_top() + vec2(-166.0 + 52.0 * i as f32, 116.0) * one;
                    if medals >> i & 1 == 1 {
                        coin(at, 20.0);
                        star(&painter, at, 13.0 * one, Color32::from_rgb(255, 252, 225));
                    } else {
                        painter.circle(at, 19.0 * one, Color32::from_black_alpha(40), Stroke::new(3.0 * one, cream));
                    }
                }
            }
            // what he has to spend
            coin(top.left_top() + vec2(62.0, 122.0) * one, 20.0);
            plain(top.left_top() + vec2(94.0, 122.0) * one, egui::Align2::LEFT_CENTER, &coins.to_string(), 34.0, if place.colors[0].iter().map(|&v| u32::from(v)).sum::<u32>() < 380 { cream } else { ink });
            // the way through them
            let step = 62.0 * one;
            let from = pos2(top.center().x - step * (own.len() - 1) as f32 / 2.0, top.bottom() - 62.0 * one);
            painter.line_segment([from, from + vec2(step * (own.len() - 1) as f32, 0.0)], Stroke::new(9.0 * one, cream));
            for (i, place) in PLACES.iter().enumerate().take(own.end).skip(own.start) {
                let at = from + vec2(step * (i - own.start) as f32, 0.0);
                let color = if place.stage.is_some() { coral } else { Color32::from_rgb(170, 160, 152) };
                painter.circle(at, if i == *picked { 21.0 } else { 13.0 } * one, color, Stroke::new(4.0 * one, cream));
            }
            let hint = |x: f32, button: &str, text: &str| {
                let at = pos2(x, top.bottom() - 62.0 * one);
                painter.circle_filled(at, 18.0 * one, ink);
                plain(at, middle, button, 23.0, cream);
                plain(at + vec2(30.0, 0.0) * one, egui::Align2::LEFT_CENTER, text, 25.0, ink_);
            };
            if place.stage.is_some() {
                hint(top.right() - 176.0 * one, "A", "Play");
            }
            hint(top.left() + 50.0 * one, "B", "Back");
            hint(top.left() + 176.0 * one, "Y", "Toad House");
            let other = zakuro_core::claude::next(worlds, world(*picked), 1);
            if other != world(*picked) {
                let button = "R";
                let at = top.right_center() + vec2(-58.0, -20.0) * one;
                painter.circle_filled(at, 46.0 * one, cream.gamma_multiply(0.85));
                sign(other, at - vec2(0.0, 4.0) * one, 24.0 * one, 1.0);
                painter.circle_filled(at + vec2(0.0, 58.0) * one, 18.0 * one, ink);
                plain(at + vec2(0.0, 58.0) * one, middle, button, 23.0, cream);
            }
        }
    }
}

/// what someone says, on a strip at the bottom like Odyssey's, or the story in the middle of a dark picture
fn said(ctx: &egui::Context, top: Rect, words: &zakuro_core::talk::Words) {
    let one = top.height() / 720.0;
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("said"))).with_clip_rect(top);
    let text = |size: f32, wide: f32, color: Color32| {
        let mut job = egui::text::LayoutJob::simple(words.text.clone(), egui::FontId::proportional(size * one), color, wide);
        job.halign = egui::Align::Center;
        painter.layout_job(job)
    };
    let Some(who) = words.who else {
        painter.rect_filled(top, 0.0, Color32::from_rgb(20, 16, 34).gamma_multiply(words.dark.clamp(0.0, 1.0)));
        if words.seen > 0.0 {
            let words = text(40.0, top.width() * 0.84, Color32::from_rgb(255, 240, 214).gamma_multiply(words.seen));
            painter.galley(pos2(top.center().x, top.center().y - words.size().y / 2.0), words, Color32::WHITE);
        }
        return;
    };
    let wide = (top.width() * 0.74).min(900.0 * one);
    let words_ = text(29.0, wide - 70.0 * one, Color32::WHITE.gamma_multiply(words.seen));
    let strip = Rect::from_center_size(pos2(top.center().x, top.bottom() - 92.0 * one), vec2(wide, words_.size().y + 40.0 * one));
    painter.rect_filled(strip, 26.0 * one, Color32::from_rgba_unmultiplied(24, 22, 34, 214).gamma_multiply(words.seen));
    if let Some((answers, picked)) = &words.answers {
        // in a row over the question
        let each = wide / 3.0;
        for (i, answer) in answers.iter().enumerate() {
            let at = Rect::from_min_size(pos2(strip.left() + each * i as f32, strip.top() - 104.0 * one), vec2(each - 14.0 * one, 62.0 * one));
            let on = i == *picked;
            painter.rect(at, 20.0 * one, if on { Color32::from_rgb(255, 206, 84) } else { Color32::from_rgba_unmultiplied(24, 22, 34, 214) }, Stroke::new(3.0 * one, Color32::from_rgb(255, 240, 214)), egui::StrokeKind::Inside);
            painter.text(at.center(), egui::Align2::CENTER_CENTER, answer, egui::FontId::proportional(24.0 * one), if on { Color32::from_rgb(40, 26, 12) } else { Color32::WHITE });
        }
        painter.text(pos2(strip.center().x, top.bottom() - 16.0 * one), egui::Align2::CENTER_CENTER, "Left and right: pick     A: answer     B: later", egui::FontId::proportional(19.0 * one), Color32::from_rgb(255, 240, 214));
    }
    let name = painter.layout_no_wrap(who.to_owned(), egui::FontId::proportional(23.0 * one), Color32::from_rgb(40, 26, 12).gamma_multiply(words.seen));
    let tag = Rect::from_min_size(strip.left_top() + vec2(26.0, -19.0) * one, name.size() + vec2(32.0, 10.0) * one);
    painter.rect_filled(tag, 16.0 * one, Color32::from_rgb(255, 206, 84).gamma_multiply(words.seen));
    painter.galley(tag.min + vec2(16.0, 5.0) * one, name, Color32::WHITE);
    painter.galley(pos2(strip.center().x, strip.center().y - words_.size().y / 2.0 + 3.0 * one), words_, Color32::WHITE);
}

/// "you got a moon" and which one, like Odyssey says it: from 1.2 seconds on, for almost four
fn moon_name(ctx: &egui::Context, top: Rect, count: Count) {
    let Some((name, place, age)) = count.name else { return };
    let at = age as f32;
    let seen = ((at - 70.0) / 8.0).min((300.0 - at) / 14.0).clamp(0.0, 1.0);
    if seen <= 0.0 {
        return;
    }
    let one = top.height() / 720.0;
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("moon name"))).with_clip_rect(top);
    let middle = pos2(top.center().x, top.top() + 508.0 * one);
    // it comes a little bigger and settles
    let grow = 1.0 + 0.25 * (1.0 - ((at - 70.0) / 10.0).clamp(0.0, 1.0)).powi(2);
    let said = line(&painter, middle, "YOU GOT A MOON!", 62.0 * one * grow, seen);
    let under = said.bottom() + 1.0 * one;
    let half = said.width() / 2.0 + 10.0 * one;
    painter.line_segment([pos2(middle.x - half, under), pos2(middle.x + half, under)], Stroke::new(4.0 * one, Color32::WHITE.gamma_multiply(seen)));
    line(&painter, pos2(middle.x, under + 32.0 * one), name, 34.0 * one, seen);
    line(&painter, pos2(middle.x, under + 68.0 * one), place, 20.0 * one, seen);
}

/// something's under the ground near by: rings that come quicker the nearer it is, at the bottom left
fn buried(ctx: &egui::Context, top: Rect, count: Count) {
    let Some((near, age)) = count.signal else { return };
    let one = top.height() / 720.0;
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("buried"))).with_clip_rect(top);
    let middle = top.left_bottom() + vec2(72.0, -72.0) * one;
    let gold = mix(Color32::from_rgb(170, 200, 255), Color32::from_rgb(255, 214, 40), near);
    painter.circle(middle, 27.0 * one, Color32::from_black_alpha(120), Stroke::new(3.0 * one, gold));
    let part = (age as f32 / 26.0).min(1.0);
    if part < 1.0 {
        painter.circle_stroke(middle, (27.0 + 24.0 * part) * one, Stroke::new(4.0 * one, gold.gamma_multiply(1.0 - part)));
    }
    let beat = 1.0 + 0.3 * (1.0 - age as f32 / 8.0).max(0.0);
    moon(&painter, middle, 15.0 * one * beat, gold, Color32::from_black_alpha(140));
}

/// the level around Mario from above, north up, in the bottom right corner of the top screen
/// `item`: the spare item is in that corner already
fn map(ctx: &egui::Context, top: Rect, view: &View, item: bool, shown: &Shown) {
    let one = top.height() / 720.0;
    let side = 205.0 * one;
    let frame = Rect::from_min_size(top.right_bottom() - vec2(side + 18.0 * one, side + if item { 176.0 } else { 18.0 } * one), vec2(side, side));
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("mini map"))).with_clip_rect(frame.intersect(top));
    painter.rect_filled(frame, side * 0.09, Color32::from_rgba_unmultiplied(15, 22, 40, 190));
    let scale = side / 2.0 / REACH;
    let across = if shown.mirror { -1.0 } else { 1.0 };
    let at = |x: f32, z: f32| frame.center() + vec2((x - view.mario[0]) * across, z - view.mario[2]) * scale;
    // what's a room or a storey away isn't around him
    let storey = |high: f32| (high - view.mario[1]).abs();
    let mut floors: Vec<(f32, [Pos2; 3])> = Vec::new();
    let mut edges: Vec<(f32, [Pos2; 2])> = Vec::new();
    for (piece, place) in view.pieces.iter().zip(&view.places) {
        let Some(place) = place else { continue };
        let near = (0..2).all(|k| {
            let from = place[2 * k] - view.mario[2 * k];
            from + piece.high[k] > -REACH && from + piece.low[k] < REACH
        });
        if !near {
            continue;
        }
        let put = |p: [f32; 2]| at(place[0] + p[0], place[2] + p[1]);
        for (corners, high) in &piece.floors {
            let points = corners.map(put);
            if storey(place[1] + high) < 2600.0 && Rect::from_points(&points).intersects(frame) {
                floors.push((place[1] + high, points));
            }
        }
        for (ends, high) in &piece.edges {
            let points = ends.map(put);
            if storey(place[1] + high) < 2600.0 && Rect::from_points(&points).intersects(frame) {
                edges.push((place[1] + high, points));
            }
        }
    }
    floors.sort_by(|a, b| a.0.total_cmp(&b.0));
    // the one at Mario's height is the lightest, lower and higher ones fade
    let shade = |high: f32| {
        let off = high - view.mario[1];
        let part = (off.abs() / 1400.0).min(1.0);
        if off > 160.0 { mix(Color32::from_rgb(120, 176, 190), Color32::from_rgb(96, 104, 150), part) } else { mix(Color32::from_rgb(104, 178, 160), Color32::from_rgb(34, 58, 84), part) }
    };
    for (_, points) in &edges {
        painter.line_segment(*points, Stroke::new((side * 0.018).max(1.5), Color32::from_rgb(16, 44, 60)));
    }
    let mut mesh = egui::Mesh::default();
    for (high, points) in &floors {
        let first = mesh.vertices.len() as u32;
        let color = shade(*high);
        points.iter().for_each(|&p| mesh.colored_vertex(p, color));
        mesh.add_triangle(first, first + 1, first + 2);
    }
    painter.add(egui::Shape::mesh(mesh));

    let inner = frame.shrink(side * 0.045);
    let small = side * 0.021;
    let mut things: Vec<_> = view.things.iter().collect();
    things.sort_by_key(|(kind, _)| match kind {
        Kind::Coin => 0,
        Kind::Block | Kind::Item => 1,
        Kind::Pipe | Kind::Checkpoint => 2,
        Kind::Enemy => 3,
        Kind::OldMoon | Kind::Goal => 4,
        Kind::Medal | Kind::Moon => 5,
    });
    let dark = Stroke::new((side * 0.008).max(1.0), Color32::from_black_alpha(200));
    if let Some(spot) = shown.ghost_at.map(|place| at(place[0], place[2])).filter(|&spot| inner.contains(spot)) {
        painter.circle(spot, small * 1.2, Color32::from_rgba_unmultiplied(190, 225, 255, 210), dark);
    }
    for (kind, place) in things {
        let mut spot = at(place[0], place[2]);
        if !inner.contains(spot) {
            // the ones worth going for wait at the edge
            if !matches!(kind, Kind::Medal | Kind::Moon | Kind::Goal) || !frame.expand(side * 0.6).contains(spot) {
                continue;
            }
            spot = pos2(spot.x.clamp(inner.left(), inner.right()), spot.y.clamp(inner.top(), inner.bottom()));
        }
        let dim = |color: Color32| if storey(place[1]) > 500.0 { color.gamma_multiply(0.55) } else { color };
        match kind {
            Kind::Coin => {
                painter.circle_filled(spot, small * 0.55, dim(Color32::from_rgb(255, 214, 40)));
            }
            Kind::Medal => {
                painter.circle(spot, small * 1.5, dim(Color32::from_rgb(255, 190, 20)), dark);
                star(&painter, spot, small * 1.15, dim(Color32::WHITE));
            }
            Kind::Moon => moon(&painter, spot, small * 1.7, dim(Color32::from_rgb(255, 226, 70)), Color32::from_black_alpha(220)),
            Kind::OldMoon => moon(&painter, spot, small * 1.5, dim(Color32::from_rgb(110, 170, 240)), Color32::from_black_alpha(200)),
            Kind::Enemy => {
                painter.circle(spot, small * 0.95, dim(Color32::from_rgb(230, 60, 50)), dark);
            }
            Kind::Block => {
                painter.rect(Rect::from_center_size(spot, vec2(1.6, 1.6) * small), small * 0.3, dim(Color32::from_rgb(255, 170, 40)), dark, egui::StrokeKind::Outside);
            }
            Kind::Item => {
                painter.circle(spot, small, dim(Color32::from_rgb(120, 230, 90)), dark);
            }
            Kind::Pipe => {
                painter.circle(spot, small * 1.35, dim(Color32::from_rgb(30, 160, 60)), dark);
                painter.circle_filled(spot, small * 0.7, Color32::from_rgb(8, 40, 16));
            }
            Kind::Checkpoint | Kind::Goal => {
                let (color, size) = if *kind == Kind::Goal { (Color32::from_rgb(255, 90, 200), 1.5) } else { (Color32::from_rgb(240, 240, 245), 1.15) };
                let foot = spot + vec2(-0.5, 1.2) * small * size;
                let head = foot - vec2(0.0, 2.4) * small * size;
                painter.line_segment([foot, head], Stroke::new(dark.width * 1.6, Color32::WHITE));
                painter.add(egui::Shape::convex_polygon(vec![head, head + vec2(1.7, 0.6) * small * size, head + vec2(0.0, 1.2) * small * size], dim(color), dark));
            }
        }
    }
    // Mario: a red arrow the way he goes
    let front = vec2(view.front[0] * across, view.front[1]);
    let across = vec2(-front.y, front.x);
    let size = small * 1.7;
    let middle = frame.center();
    painter.add(egui::Shape::convex_polygon(vec![middle + front * size * 1.25, middle + across * size * 0.85 - front * size * 0.8, middle - across * size * 0.85 - front * size * 0.8], Color32::from_rgb(235, 30, 35), Stroke::new((side * 0.012).max(1.2), Color32::WHITE)));
    painter.rect_stroke(frame, side * 0.09, Stroke::new((side * 0.012).max(1.2), Color32::from_rgba_unmultiplied(110, 235, 235, 150)), egui::StrokeKind::Inside);
}
