//! widescreen for games that never had it: the top screen's 3D drawn wider, so a 16:9 top screen shows more of the
//! scene instead of stretching it
//!
//! a game hands the vertex shader its projection as four rows of float uniforms. a perspective one, alone or already
//! multiplied into the model and view, has a last row that isn't (0, 0, 0, 1), and on the top screen its across row
//! is 240/400 the length of its up and down one. scaling that across row by 5:3 over the wider shape draws that much
//! more of the scene into the same 400 pixels, which the presenter then shows that much wider. flat 2D projections,
//! the HUD's and menus', have the plain last row and are left alone, so they keep their shape

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::shader::{Vec4, FLOAT_UNIFORMS};

/// the top screen's shape as width over height, 0 for the console's own, which turns this off
static ASPECT: AtomicU32 = AtomicU32::new(0);

/// the console's top screen, 400 by 240
const CONSOLE_ASPECT: f32 = 400.0 / 240.0;

/// how close a matrix's across row has to be to 240/400 of its up and down one
const TOLERANCE: f32 = 0.01;

/// sets the shape the top screen's shown at, width over height, the console's own 5:3 or less turning widescreen off
pub fn set_aspect(aspect: f32) {
    let aspect = if aspect > CONSOLE_ASPECT + 0.01 { aspect } else { 0.0 };
    ASPECT.store(aspect.to_bits(), Ordering::Relaxed);
}

fn aspect() -> Option<f32> {
    let aspect = f32::from_bits(ASPECT.load(Ordering::Relaxed));
    (aspect > 0.0).then_some(aspect)
}

/// is this draw going to the top screen, a 240 by 400 buffer, the console's screens being on their sides
pub fn draws_top_screen(dimensions: u32) -> bool {
    let width = dimensions & 0x7FF;
    let height = ((dimensions >> 12) & 0x3FF) + 1;
    // some games (Mario & Luigi: Dream Team) draw it into a 256 by 416 one and copy the 240 by 400 out
    (width == 240 && height == 400) || (width == 256 && height == 416)
}

/// logs each new projection Dream Team draws with (rows c86 to c89), with the viewport and buffer it's for (ZAKURO_WS_DEBUG)
pub fn debug(dimensions: u32, viewport: (f32, f32), buffer: u32, uniforms: &[Vec4; FLOAT_UNIFORMS]) {
    use std::sync::Mutex;
    static SEEN: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let (width, height) = (dimensions & 0x7FF, ((dimensions >> 12) & 0x3FF) + 1);
    let rows: Vec<Vec4> = uniforms[86..90].iter().map(|row| row.map(|v| (v * 1000.0).round() / 1000.0)).collect();
    let key = format!("{width}x{height} at {buffer:08X} viewport {viewport:?} rows {rows:?}");
    let mut seen = SEEN.lock().unwrap();
    if seen.len() < 400 && !seen.contains(&key) {
        log::info!("ws-debug: {key}");
        seen.push(key);
    }
}

fn length([x, y, z, _]: Vec4) -> f32 {
    (x * x + y * y + z * z).sqrt()
}

/// do these two rows, of these lengths, point the same way or the opposite one
fn parallel(a: Vec4, b: Vec4, lengths: f32) -> bool {
    (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).abs() > 0.999 * lengths
}

/// where Super Mario 3D Land's shaders have the projection, always. its other uniforms are bones, texture matrices and
/// colours, and some look like a projection for a frame or two: those things jumped around the screen
const PROJECTION: usize = 86;

/// widens the perspective projection in the uniforms, giving back how many it changed. none while it's off
pub fn widen(uniforms: &mut [Vec4; FLOAT_UNIFORMS]) -> usize {
    widen_in(uniforms, PROJECTION..PROJECTION + 4)
}

/// is something drawn w/ a perspective, not flat like the counters
pub fn deep(uniforms: &[Vec4; FLOAT_UNIFORMS]) -> bool {
    let rows = &uniforms[PROJECTION..PROJECTION + 4];
    let (depth, w) = (length(rows[2]), length(rows[3]));
    length(rows[0]) > 1e-4 && length(rows[1]) > 1e-4 && w > 1e-4 && depth > 1e-4 && parallel(rows[2], rows[3], depth * w)
}

/// widens every perspective projection in these uniforms
fn widen_in(uniforms: &mut [Vec4; FLOAT_UNIFORMS], within: std::ops::Range<usize>) -> usize {
    let Some(aspect) = aspect() else { return 0 };
    let squeeze = CONSOLE_ASPECT / aspect;
    let expected = 1.0 / CONSOLE_ASPECT;
    let mut widened = 0;
    let mut i = within.start;
    while i + 4 <= within.end {
        let rows = [uniforms[i], uniforms[i + 1], uniforms[i + 2], uniforms[i + 3]];
        let (a, b, depth, w) = (length(rows[0]), length(rows[1]), length(rows[2]), length(rows[3]));
        // a perspective's last row reaches into x, y or z, and its depth row's there too
        // and both go by the distance from the camera, so they point the same way. rows of model matrices next to each
        // other can have the lengths too, by chance, but not that
        if w > 1e-4 && depth > 1e-4 && a > 1e-4 && b > 1e-4 && parallel(rows[2], rows[3], depth * w) {
            let (across, ratio) = if a < b { (i, a / b) } else { (i + 1, b / a) };
            if (ratio - expected).abs() < TOLERANCE {
                uniforms[across] = uniforms[across].map(|v| v * squeeze);
                widened += 1;
                // its four rows are spoken for
                i += 4;
                continue;
            }
        }
        i += 1;
    }
    widened
}

/// Dream Team's giant battles as one wide picture, both screens' halves drawn out to it
static GIANT: AtomicBool = AtomicBool::new(false);

/// how far each screen's middle is from the picture's, in half screen heights, the same in all of them: the game
/// draws both w/ one camera, this far off its axis either way, and leaves out what's behind the hinge between them
const GIANT_OFFSET: f32 = 1.391;

/// how far the wide picture's edge is from its middle in the same measure: 16:9 w/ the screens' 400 as its height
const GIANT_REACH: f32 = 400.0 * 16.0 / 9.0 / 240.0;

/// how wide each half of the picture is, in the console's pixels, its height being 400
pub const GIANT_HALF: f32 = GIANT_REACH * 120.0;

/// the part of the bottom screen's half that the console would show, as the fractions x, y, width and height of it
pub const GIANT_BOTTOM: [f32; 4] = [0.1, (GIANT_OFFSET - 1.0) / GIANT_REACH, 0.8, 2.0 / GIANT_REACH];

/// turns the wide giant battles on or off
pub fn set_giant(on: bool) {
    GIANT.store(on, Ordering::Relaxed);
}

/// is a giant battle loaded, and has one drawn anything yet. it takes a second, the field's last picture showing meanwhile
static GIANT_AWAITED: AtomicBool = AtomicBool::new(false);
static GIANT_DRAWN: AtomicBool = AtomicBool::new(false);

/// says if a giant battle's loaded, giving back if it's drawn anything
pub fn await_giant(loaded: bool) -> bool {
    GIANT_AWAITED.store(loaded, Ordering::Relaxed);
    if !loaded {
        GIANT_DRAWN.store(false, Ordering::Relaxed);
    }
    GIANT_DRAWN.load(Ordering::Relaxed)
}

pub(crate) fn giant_awaited() -> bool {
    GIANT_AWAITED.load(Ordering::Relaxed) || giant()
}

/// does anything get drawn wider now
pub(crate) fn on() -> bool {
    giant_awaited() || aspect().is_some()
}

pub fn giant() -> bool {
    GIANT.load(Ordering::Relaxed)
}

/// is the bottom screen's half what draws now, told by its 3D. speech bubbles' tails there get a viewport of the top one's size
static GIANT_BOTTOM_NOW: AtomicBool = AtomicBool::new(false);

/// a finished picture got copied out, after the bottom screen's the top one's comes next
pub fn giant_copied(output_dimensions: u32) {
    if output_dimensions >> 16 == 320 {
        GIANT_BOTTOM_NOW.store(false, Ordering::Relaxed);
    }
}

/// draws a giant battle's 3D out to its screen's half of the wide picture, when it's one of their projections
pub fn widen_giant(uniforms: &mut [Vec4; FLOAT_UNIFORMS]) -> bool {
    let mut widened = false;
    for i in 0..FLOAT_UNIFORMS - 3 {
        let [up, across, _, w] = [uniforms[i], uniforms[i + 1], uniforms[i + 2], uniforms[i + 3]];
        // across the hinge comes first, the screens being on their sides
        let projects = (w[2] + 1.0).abs() < 1e-3 && w[0].abs() + w[1].abs() + w[3].abs() < 1e-3 && up[0].abs() < 1e-4 && up[1].abs() > 1e-3 && across[0].abs() > 1e-3 && across[1].abs() < 1e-4;
        if !projects || (up[2].abs() - GIANT_OFFSET).abs() > 0.01 {
            continue;
        }
        let (scale, shift) = giant_map(up[2] > 0.0);
        GIANT_BOTTOM_NOW.store(up[2] < 0.0, Ordering::Relaxed);
        for k in 0..4 {
            uniforms[i][k] = up[k] * scale + w[k] * shift;
        }
        // the bottom screen is 320 long, its half of the picture 400
        let ratio = up[1].abs() / across[0].abs();
        if ratio < 1.5 {
            uniforms[i + 1] = across.map(|v| v * 0.8);
        }
        widened = true;
        GIANT_DRAWN.store(true, Ordering::Relaxed);
    }
    widened
}

/// where a place across a screen, -1 to 1, goes in its half of the wide picture: times the first, plus the second
fn giant_map(top: bool) -> (f32, f32) {
    let scale = 2.0 / GIANT_REACH;
    let edge = scale * GIANT_OFFSET - 1.0;
    (scale, if top { edge } else { -edge })
}

/// where a giant battle's flat things (words, buttons, health) draw so they stay where the console shows them, at their
/// own shape: the viewport's x, y, width and height, from the one the game set for the screen
pub fn giant_viewport(width: f32, height: f32) -> Option<[f32; 4]> {
    if width != 240.0 || (height != 400.0 && height != 320.0) {
        return None;
    }
    giant_place(height, height == 320.0 || GIANT_BOTTOM_NOW.load(Ordering::Relaxed))
}

fn giant_place(height: f32, bottom: bool) -> Option<[f32; 4]> {
    let (scale, shift) = giant_map(!bottom);
    let (y, squeeze) = if bottom { (32.0, 0.8) } else { (0.0, 1.0) };
    Some([(1.0 + shift - scale) * 120.0, y, scale * 240.0, squeeze * height])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_matrix(at: usize, rows: [Vec4; 4]) -> Box<[Vec4; FLOAT_UNIFORMS]> {
        let mut uniforms = Box::new([[0.0; 4]; FLOAT_UNIFORMS]);
        uniforms[at..at + 4].copy_from_slice(&rows);
        uniforms
    }

    /// a top screen perspective, turned on its side like the console's, the across row 0.6 of the other
    fn perspective() -> [Vec4; 4] {
        let cot = 1.5;
        [[0.0, cot, 0.0, 0.0], [-cot * 0.6, 0.0, 0.0, 0.0], [0.0, 0.0, -1.01, -2.0], [0.0, 0.0, -1.0, 0.0]]
    }

    #[test]
    fn a_perspective_is_drawn_wider() {
        set_aspect(16.0 / 9.0);
        let mut uniforms = with_matrix(PROJECTION, perspective());
        assert_eq!(widen(&mut uniforms), 1);
        let squeeze = (400.0 / 240.0) / (16.0 / 9.0);
        assert!((uniforms[PROJECTION + 1][0] - (-1.5 * 0.6 * squeeze)).abs() < 1e-5, "{:?}", uniforms[PROJECTION + 1]);
        assert_eq!(uniforms[PROJECTION], [0.0, 1.5, 0.0, 0.0], "the up and down row stays");
    }

    #[test]
    fn a_bone_that_looks_like_a_projection_is_left_alone() {
        set_aspect(16.0 / 9.0);
        assert_eq!(widen(&mut with_matrix(25, perspective())), 0);
    }

    #[test]
    fn the_hud_keeps_its_shape() {
        set_aspect(16.0 / 9.0);
        // 400 by 240 flat, its last row plain
        let ortho = [[0.0, 2.0 / 240.0, 0.0, -1.0], [-2.0 / 400.0, 0.0, 0.0, 1.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];
        let mut uniforms = with_matrix(PROJECTION, ortho);
        assert_eq!(widen(&mut uniforms), 0);
        assert_eq!(uniforms[PROJECTION + 1], ortho[1]);
    }

    #[test]
    fn the_consoles_own_shape_changes_nothing() {
        set_aspect(400.0 / 240.0);
        let mut uniforms = with_matrix(PROJECTION, perspective());
        assert_eq!(widen(&mut uniforms), 0);
        set_aspect(16.0 / 9.0);
    }

    #[test]
    fn only_the_top_screens_buffer_counts() {
        assert!(draws_top_screen(240 | (399 << 12) | 1 << 24));
        assert!(!draws_top_screen(240 | (319 << 12) | 1 << 24));
    }

    /// where a point of the scene lands, across the hinge and along it, -1 to 1
    fn lands(rows: &[Vec4], [x, y, z]: [f32; 3]) -> (f32, f32) {
        let dot = |r: Vec4| r[0] * x + r[1] * y + r[2] * z + r[3];
        (dot(rows[0]) / dot(rows[3]), dot(rows[1]) / dot(rows[3]))
    }

    /// both halves of the wide picture meet in the middle, and what the console showed is where giant_viewport puts flat things
    #[test]
    fn giant_battles_halves_meet() {
        let zoom = 6.423;
        let screen = |offset: f32, across: f32| with_matrix(86, [[0.0, zoom, offset, 0.0], [-across, 0.0, 0.0, 0.0], [0.0, 0.0, 1.001, 10.0], [0.0, 0.0, -1.0, 0.0]]);
        let (mut top, mut bottom) = (screen(GIANT_OFFSET, zoom * 0.6), screen(-GIANT_OFFSET, zoom * 0.75));
        let (top_before, bottom_before) = (top.clone(), bottom.clone());
        assert!(widen_giant(&mut top) && widen_giant(&mut bottom));
        // the camera's own axis is the edge both share, at the same place along it
        let (a, b) = (lands(&top[86..90], [2.0, 0.0, -10.0]), lands(&bottom[86..90], [2.0, 0.0, -10.0]));
        assert!((a.0 + 1.0).abs() < 1e-4 && (b.0 - 1.0).abs() < 1e-4 && (a.1 - b.1).abs() < 1e-4, "{a:?} {b:?}");
        for (after, before, height, point) in [(&top, &top_before, 400.0, [0.5, 2.0, -10.0]), (&bottom, &bottom_before, 320.0, [0.5, -2.0, -10.0])] {
            let [x, y, width, tall] = giant_place(height, height == 320.0).unwrap();
            let (was, is) = (lands(&before[86..90], point), lands(&after[86..90], point));
            assert!((x + (was.0 + 1.0) / 2.0 * width - (is.0 + 1.0) * 120.0).abs() < 1e-2, "{was:?} {is:?}");
            assert!((y + (was.1 + 1.0) / 2.0 * tall - (is.1 + 1.0) / 2.0 * height).abs() < 1e-2, "{was:?} {is:?}");
        }
        // any other projection is left alone
        assert!(!widen_giant(&mut with_matrix(86, perspective())));
    }
}
