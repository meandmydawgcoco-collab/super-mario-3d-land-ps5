//! another look at a scene that stands still: the game goes on drawing it from where its camera is, and everything w/ a
//! perspective gets moved into the view of another one on the way to the screen. Flat things (counters, texts) are left out
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use crate::shader::{Vec4, FLOAT_UNIFORMS};

/// where 3D Land's shaders have the projection
const PROJECTION: usize = 86;

/// from the game's view to the other one: three rows of four
pub type Move = [[f32; 4]; 3];

static ON: AtomicBool = AtomicBool::new(false);
static MOVE: Mutex<Move> = Mutex::new([[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]]);

pub fn set(to: Option<Move>) {
    if let (Some(to), Ok(mut own)) = (to, MOVE.lock()) {
        *own = to;
    }
    ON.store(to.is_some(), Ordering::Relaxed);
}

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// the projection w/ the other view before it
pub fn look(uniforms: &mut [Vec4; FLOAT_UNIFORMS]) {
    let Ok(by) = MOVE.lock().map(|by| *by) else { return };
    for row in &mut uniforms[PROJECTION..PROJECTION + 4] {
        let own = *row;
        *row = std::array::from_fn(|c| (0..3).map(|k| own[k] * by[k][c]).sum::<f32>() + if c == 3 { own[3] } else { 0.0 });
    }
}
