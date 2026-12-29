//! a game's 3D the other way round, left for right: the projection's row across the screen turns its sign, and what is culled
//! by the way it's wound turns too. Flat things and the counters stay as they are, so texts can be read
use std::sync::atomic::{AtomicBool, Ordering};

use crate::shader::{Vec4, FLOAT_UNIFORMS};

/// where 3D Land's shaders have the projection
const PROJECTION: usize = 86;

static ON: AtomicBool = AtomicBool::new(false);

pub fn set(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// the screen is on its side in the console: across is the first or the second row, the one that reaches less far
pub fn turn(uniforms: &mut [Vec4; FLOAT_UNIFORMS]) {
    let length = |row: Vec4| (row[0] * row[0] + row[1] * row[1] + row[2] * row[2]).sqrt();
    let across = if length(uniforms[PROJECTION]) < length(uniforms[PROJECTION + 1]) { PROJECTION } else { PROJECTION + 1 };
    uniforms[across] = uniforms[across].map(|v| -v);
}

/// front faces and back faces change places: 1 and 2, 0 keeps both
pub fn culls(mode: u32) -> u32 {
    match mode & 3 {
        1 => mode & !3 | 2,
        2 => mode & !3 | 1,
        _ => mode,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_turns_the_row_across_and_the_faces() {
        let mut uniforms = [[0.0; 4]; FLOAT_UNIFORMS];
        uniforms[PROJECTION] = [0.0, 1.7, 0.0, 0.0];
        uniforms[PROJECTION + 1] = [-1.0, 0.0, 0.1, 0.0];
        turn(&mut uniforms);
        assert_eq!(uniforms[PROJECTION], [0.0, 1.7, 0.0, 0.0]);
        assert_eq!(uniforms[PROJECTION + 1][0], 1.0);
        assert_eq!([0, 1, 2].map(culls), [0, 2, 1]);
    }
}
