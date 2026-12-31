//! a painting of the Sundial Oasis in the Cap Kingdom in Super Mario 3D Land (European build). Whoever walks into it is there:
//! in a small piece of it under its own sky, far beside the kingdom, w/ a painting that leads back. As high as the kingdom is: the
//! game's camera follows quickly to the side, but only 25 a frame upwards.
use crate::solid::{Corner, Piece, V};
use crate::talk::Words;
use crate::System;
use zakuro_cpu::Bus;

type Rgb = [f32; 3];
/// the painting here, the piece of the other world, and the painting there
pub(crate) const NAMES: [&str; 3] = ["OdyPaintingA", "OdyPocket", "OdyPaintingB"];
/// where the one here stands: it looks to where Mario comes from
pub(crate) const HERE: V = [-5000.0, -452.0, 10440.0];
const LOOKS: f32 = 45.0;
/// the middle of the other world's ground, and the way back at its far end
pub(crate) const THERE: V = [-26000.0, -450.0, 10440.0];
const BACK: V = [0.0, 0.0, -1050.0];
/// what's to find there
pub(crate) const HEART: [i16; 3] = [-26000, 110, 10440];
const ROUND: f32 = 1500.0;
const SKY: f32 = 5200.0;
/// half as wide as the canvas is, and how high
const WIDE: f32 = 190.0;
const HIGH: f32 = 300.0;
/// frames until it's dark, and until it's light again
const DARK: u32 = 14;
const LIGHT: u32 = 34;

const SAND: Rgb = [0.98, 0.70, 0.42];
const STONE: Rgb = [0.97, 0.86, 0.66];
const SIDE: Rgb = [0.84, 0.62, 0.58];
const TEAL: Rgb = [0.24, 0.72, 0.70];
const CREAM: Rgb = [1.0, 0.94, 0.78];
const GOLD: Rgb = [0.98, 0.80, 0.34];
const NIGHT: Rgb = [0.30, 0.32, 0.52];
const MIST: Rgb = [0.72, 0.74, 0.92];
const HAT: Rgb = [0.16, 0.14, 0.22];

/// a frame, and what's painted in it: shapes of one color, each a little nearer than the one before
fn frame(shapes: &[(&[[f32; 2]], Rgb)], [low, up]: [Rgb; 2]) -> Piece {
    let mut all = Piece::default();
    let (w, h, b) = (WIDE, HIGH, 34.0);
    for (from, to) in [([-w - b, 0.0, -26.0], [w + b, b, 26.0]), ([-w - b, b + h, -26.0], [w + b, 2.0 * b + h, 26.0]), ([-w - b, b, -26.0], [-w, b + h, 26.0]), ([w, b, -26.0], [w + b, b + h, 26.0])] {
        all.cube(from, to, 100.0, GOLD, GOLD.map(|v| v * 0.82), true);
    }
    all.quad([[w, b, -20.0], [-w, b, -20.0], [-w, b + h, -20.0], [w, b + h, -20.0]], 100.0, [GOLD.map(|v| v * 0.5); 4], false);
    all.quad([[-w, b, 4.0], [w, b, 4.0], [w, b + h, 4.0], [-w, b + h, 4.0]], 100.0, [low, low, up, up], false);
    for (i, (shape, color)) in shapes.iter().enumerate() {
        let at = |p: [f32; 2]| Corner { at: [p[0] * w, b + p[1] * h, 6.0 + 2.0 * i as f32], up: [0.0, 0.0, 1.0], uv: [0.0; 2], tint: *color };
        for k in 1..shape.len() - 1 {
            all.tri([at(shape[0]), at(shape[k]), at(shape[k + 1])], false);
        }
    }
    all
}

fn disc(x: f32, y: f32, wide: f32) -> Vec<[f32; 2]> {
    (0..16).map(|i| { let (s, c) = (std::f32::consts::TAU * i as f32 / 16.0).sin_cos(); [x + c * wide, y + s * wide * WIDE / HIGH] }).collect()
}

pub(crate) fn pieces() -> [Piece; 3] {
    let (sun, moon) = (disc(0.5, 0.76, 0.24), disc(-0.45, 0.78, 0.2));
    let oasis = frame(&[
        (&sun, CREAM), (&[[-1.0, 0.0], [1.0, 0.0], [1.0, 0.34], [0.1, 0.42], [-1.0, 0.30]], SAND),
        (&[[-0.72, 0.28], [0.42, 0.28], [-0.15, 0.72]], SIDE), (&[[-0.72, 0.28], [0.06, 0.28], [-0.15, 0.72]], STONE),
        (&[[-1.0, 0.0], [1.0, 0.0], [1.0, 0.16], [-1.0, 0.24]], [0.92, 0.58, 0.36]),
    ], [CREAM, TEAL]);
    let tower = frame(&[
        (&moon, CREAM), (&[[-1.0, 0.0], [1.0, 0.0], [1.0, 0.26], [-1.0, 0.18]], MIST),
        (&[[-0.12, 0.12], [0.62, 0.12], [0.50, 0.66], [0.0, 0.66]], HAT), (&[[-0.24, 0.62], [0.74, 0.62], [0.74, 0.68], [-0.24, 0.68]], GOLD),
        (&[[0.02, 0.68], [0.48, 0.68], [0.44, 0.90], [0.06, 0.90]], HAT),
    ], [MIST, NIGHT]);
    let mut there = Piece::default();
    there.ring([0.0, -420.0, 0.0], ROUND * 0.55, [0.0, 0.0, 0.0], ROUND, 28, 400.0, [SIDE.map(|v| v * 0.7), SAND.map(|v| v * 0.9)], true);
    let rim = |i: u32| { let (s, c) = (std::f32::consts::TAU * i as f32 / 28.0).sin_cos(); [s * ROUND, 0.0, c * ROUND] };
    for i in 0..28 {
        let corner = |at: V, tint| Corner { at, up: [0.0, 1.0, 0.0], uv: [0.0; 2], tint };
        there.tri([corner([0.0; 3], SAND), corner(rim(i), SAND.map(|v| v * 0.92)), corner(rim(i + 1), SAND.map(|v| v * 0.92))], true);
    }
    // the pyramid, four steps a jump high each
    for i in 0..4 {
        let (half, low) = (470.0 - 110.0 * i as f32, 105.0 * i as f32);
        there.cube([-half, low, -half], [half, low + 105.0, half], 300.0, STONE.map(|v| v * (0.70 + 0.05 * i as f32)), SIDE.map(|v| v * 0.86), false);
    }
    for i in 0..5 {
        let (s, c) = (0.9 + i as f32 * 1.27f32).sin_cos();
        let foot = [s * 1120.0, 0.0, c * 1120.0];
        let top = [foot[0] + 50.0, 360.0 + 30.0 * (i % 3) as f32, foot[2] + 20.0];
        there.ring(foot, 32.0, top, 20.0, 6, 120.0, [[0.62, 0.40, 0.28], [0.74, 0.52, 0.34]], true);
        for k in 0..6 {
            let (s, c) = (std::f32::consts::TAU * k as f32 / 6.0).sin_cos();
            let out = |far: f32, down: f32, aside: f32| [top[0] + s * far + c * aside, top[1] - down, top[2] + c * far - s * aside];
            let four = [out(0.0, -10.0, 0.0), out(110.0, -30.0, -46.0), out(230.0, 70.0, 0.0), out(110.0, -30.0, 46.0)];
            there.quad(four, 200.0, [[0.24, 0.60, 0.34]; 4], false);
            there.quad([four[3], four[2], four[1], four[0]], 200.0, [[0.20, 0.50, 0.30]; 4], false);
        }
    }
    // a sea of sand below, over the kingdom's mist
    for i in 0..20 {
        let at = |j: i32, far: f32| { let (s, c) = (std::f32::consts::TAU * j as f32 / 20.0).sin_cos(); [s * far, -1230.0, c * far] };
        let (near, far) = ([0.95, 0.66, 0.44], [1.0, 0.80, 0.58]);
        let corner = |at: V, tint| Corner { at, up: [0.0, 1.0, 0.0], uv: [0.0; 2], tint };
        there.tri([corner(at(0, 0.0), near), corner(at(i, SKY), far), corner(at(i + 1, SKY), far)], false);
    }
    // its sky all around, seen from within
    let spot = |tilt: f32, turn: f32| [turn.sin() * tilt.cos() * SKY, tilt.sin() * SKY, turn.cos() * tilt.cos() * SKY];
    let glow = [1.0, 0.80, 0.58];
    for (a, b, low, up) in [(-1.57f32, -0.2f32, glow, glow), (-0.2, 0.25, glow, CREAM), (0.25, 0.7, CREAM, TEAL), (0.7, 1.57, TEAL, [0.16, 0.56, 0.64])] {
        for i in 0..20 {
            let turn = |j: i32| std::f32::consts::TAU * j as f32 / 20.0;
            there.quad([spot(a, turn(i + 1)), spot(a, turn(i)), spot(b, turn(i)), spot(b, turn(i + 1))], 9000.0, [low, low, up, up], false);
        }
    }
    [oasis, there, tower]
}

pub(crate) fn places() -> [(&'static str, V, f32); 3] {
    [(NAMES[0], HERE, LOOKS), (NAMES[1], THERE, 0.0), (NAMES[2], std::array::from_fn(|k| THERE[k] + BACK[k]), 0.0)]
}

pub(crate) fn coins() -> impl Iterator<Item = V> {
    (0..12).map(|i| { let (s, c) = (std::f32::consts::TAU * i as f32 / 12.0).sin_cos(); [THERE[0] + s * 760.0, THERE[1] + 60.0, THERE[2] + c * 760.0] })
}

#[derive(Default)]
pub struct Painting {
    pub enabled: bool,
    look: u32,
    found: bool,
    /// the other world: only there while Mario is
    world: Vec<u32>,
    inside: bool,
    waits: u32,
    /// on the way: frames, and whether it goes there
    goes: Option<(u32, bool)>,
}

impl Painting {
    pub(crate) fn loaded(&mut self) {
        *self = Painting { enabled: self.enabled, ..Default::default() };
    }

    /// the dark between here and there
    pub fn words(&self) -> Option<Words> {
        let (age, _) = self.goes?;
        let dark = if age < DARK { age as f32 / DARK as f32 } else { 1.0 - (age - DARK) as f32 / LIGHT as f32 };
        Some(Words { who: None, text: String::new(), seen: 0.0, dark: dark.clamp(0.0, 1.0), answers: None })
    }

    pub(crate) fn frame(&mut self, system: &mut System) {
        let Some((block, _, _)) = crate::odyssey::player(system) else {
            if self.look > 0 {
                self.loaded();
            }
            return;
        };
        self.look += 1;
        if !self.found {
            if self.look > 30 && self.look % 20 == 0 && self.look < 600 && system.moons.stage() == Some(crate::kingdom::CAP) {
                let all: Vec<(u32, String)> = crate::pipes::actors(system).into_iter().map(|one| (one, crate::spark::called(system, one))).filter(|(_, name)| NAMES.contains(&name.as_str())).collect();
                self.found = all.len() == 3;
                if self.found {
                    log::info!("painting: it's there");
                }
                if self.found {
                    self.world = all.iter().filter(|one| one.1 != NAMES[0]).map(|one| one.0).collect();
                    all.iter().filter(|one| !self.enabled || one.1 != NAMES[0]).for_each(|one| crate::odyssey::put_away(system, one.0));
                }
            }
            return;
        }
        if !self.enabled {
            return;
        }
        let me = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(block + k)));
        if let Some((age, there)) = self.goes {
            let mut next = age + 1;
            if age + 1 == DARK {
                self.inside = there;
                for i in 0..self.world.len() {
                    if there { crate::odyssey::bring_back(system, self.world[i]) } else { crate::odyssey::put_away(system, self.world[i]) }
                }
                let (s, c) = LOOKS.to_radians().sin_cos();
                let at = if there { [THERE[0], THERE[1] + 40.0, THERE[2] + 1050.0] } else { [HERE[0] + s * 260.0, HERE[1] + 40.0, HERE[2] + c * 260.0] };
                (0..3).for_each(|k| system.memory.write32(block + 4 * k as u32, at[k].to_bits()));
                self.waits = 0;
                log::debug!("painting: Mario is {}", if there { "in it" } else { "back" });
            } else if age == DARK {
                // it stays dark until the camera is there too
                let eye = crate::snapshot::camera(system).map_or(me, |camera| camera.0);
                self.waits += 1;
                if self.waits < 8 || (0..3).map(|k| (eye[k] - me[k]).powi(2)).sum::<f32>().sqrt() > 2200.0 && self.waits < 120 {
                    next = age;
                } else {
                    log::debug!("painting: the camera's there after {} frames", self.waits);
                }
            }
            self.goes = Some((next, there)).filter(|_| next < DARK + LIGHT);
            return;
        }
        // he fell off the other world: he lands in it again
        if self.inside && me[1] < THERE[1] - 600.0 {
            self.goes = Some((0, true));
            return;
        }
        for (i, (_, at, looks)) in places().into_iter().enumerate().filter(|(i, _)| *i != 1) {
            let (s, c) = f32::to_radians(looks).sin_cos();
            let (x, z) = (me[0] - at[0], me[2] - at[2]);
            if (i == 2) != self.inside {
                continue;
            }
            // before the canvas, and near enough to touch it
            if (0.0..75.0).contains(&(x * s + z * c)) && (x * c - z * s).abs() < WIDE && (-20.0..HIGH).contains(&(me[1] - at[1])) {
                self.goes = Some((0, i == 0));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ways_through_dont_meet() {
        // where he comes out isn't where he goes in, on either side
        let (s, c) = LOOKS.to_radians().sin_cos();
        assert!((s * 260.0f32).hypot(c * 260.0) > 75.0 + 100.0);
        assert!(THERE[2] + 1050.0 - (THERE[2] + BACK[2]) > 1000.0);
        // the heart's over the pyramid, w/ room for him
        assert!(HEART[1] as f32 - THERE[1] > 420.0 + 60.0);
        // his world stands beside the kingdom, not in it
        assert!(THERE[0] + SKY < -15000.0);
    }
}
