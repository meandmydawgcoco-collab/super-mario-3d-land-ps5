//! Snapshot mode like Super Mario Odyssey's, for Super Mario 3D Land: down on the D-pad stops everything, and the picture can
//! be taken from anywhere. The game pauses itself, w/ its own button, and only its picture is moved: nothing in it changes.
use crate::services::hid::{InputState, PadState};
use crate::System;
use zakuro_cpu::Bus;

type V = [f32; 3];

/// frames the game has to stand still for, and how long to wait for that
const STILL: u32 = 6;
const WAITS: u32 = 50;
/// frames START is held for the game
const PRESS: u32 = 4;
const RESTS: u32 = 40;
/// how far around, up and down, and near or far it goes
const FLAT: f32 = 1.45;
const NEAR: (f32, f32) = (0.12, 2.5);
const AWAY: f32 = 1800.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Stage {
    #[default]
    Off,
    /// pausing: frames so far
    Coming(u32),
    On,
    /// going on: frames so far
    Going(u32),
}

/// where it's looked from, next to the game's own camera
#[derive(Debug, Clone, Copy, PartialEq)]
struct Eye {
    yaw: f32,
    pitch: f32,
    roll: f32,
    /// how far away, 1 is the game's
    far: f32,
    /// what it looks at, moved: right, up, forward
    by: V,
}

const OWN: Eye = Eye { yaw: 0.0, pitch: 0.0, roll: 0.0, far: 1.0, by: [0.0; 3] };

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub enabled: bool,
    /// a level is being played, the program knows: the title screen has a Mario too
    pub level: bool,
    stage: Stage,
    eye: Eye,
    down: PadState,
    count: u32,
    still: u32,
    /// frames it's been on, for the words that say what the buttons do
    age: u32,
    /// frames until the pause menu is gone after it
    rest: u32,
}

impl Default for Snapshot {
    fn default() -> Self {
        Snapshot { enabled: false, level: false, stage: Stage::Off, eye: OWN, down: PadState::empty(), count: 0, still: 0, age: 0, rest: 0 }
    }
}

impl Snapshot {
    /// true from the button on until the game goes on again: its bottom screen is the pause menu's, but he's still in the level
    pub fn busy(&self) -> bool {
        self.stage != Stage::Off || self.rest > 0
    }

    /// frames since it's on, when it is
    pub fn age(&self) -> Option<u32> {
        (self.stage == Stage::On).then_some(self.age)
    }

    pub(crate) fn loaded(&mut self) {
        *self = Snapshot { enabled: self.enabled, level: self.level, ..Default::default() };
        zakuro_gpu::snapshot::set(None);
    }

    /// once a frame before the game gets its buttons: it takes them while it's on
    pub(crate) fn frame(&mut self, system: &mut System) {
        let input = system.services.hid.input;
        let new = input.buttons - self.down;
        self.down = input.buttons;
        let there = if self.enabled || self.stage != Stage::Off { crate::odyssey::doing(system).filter(|_| crate::odyssey::fits(system)) } else { None };
        let Some((doing, count)) = there else {
            if self.stage != Stage::Off {
                self.loaded();
            }
            return;
        };
        self.still = if count == self.count { self.still + 1 } else { 0 };
        self.count = count;
        self.rest = if self.stage == Stage::Off { self.rest.saturating_sub(1) } else { RESTS };
        match self.stage {
            Stage::Off => {
                if self.level && new.contains(PadState::DOWN) && self.still < 3 && !["Goal", "Die", "Dead", "Demo", "Dokan"].iter().any(|own| doing.contains(own)) {
                    self.stage = Stage::Coming(0);
                }
            }
            Stage::Coming(frames) => {
                system.services.hid.input = InputState { buttons: if frames < PRESS { PadState::START } else { PadState::empty() }, ..Default::default() };
                self.stage = if self.still >= STILL && frames > PRESS + 2 {
                    (self.eye, self.age) = (OWN, 0);
                    log::debug!("snapshot: on");
                    Stage::On
                } else if frames > WAITS {
                    // it couldn't be paused now
                    Stage::Off
                } else {
                    Stage::Coming(frames + 1)
                };
            }
            Stage::On => {
                self.age = self.age.saturating_add(1);
                system.services.hid.input = InputState::default();
                if self.still < STILL {
                    // the game goes on by itself
                    self.loaded();
                    return;
                }
                if new.intersects(PadState::DOWN | PadState::B | PadState::START) {
                    log::debug!("snapshot: off");
                    zakuro_gpu::snapshot::set(None);
                    self.stage = Stage::Going(0);
                    return;
                }
                if new.contains(PadState::X) {
                    self.eye = OWN;
                }
                if let Some((from, to, up)) = camera(system) {
                    self.eye.turn(&input, far(from, to));
                    zakuro_gpu::snapshot::set(Some(self.eye.moved(from, to, up)));
                }
            }
            Stage::Going(frames) => {
                // the button that ended it stays unseen until it's let go
                let hold = input.buttons.intersects(PadState::DOWN | PadState::B | PadState::START);
                system.services.hid.input = InputState { buttons: if frames < PRESS { PadState::START } else { PadState::empty() }, ..Default::default() };
                self.stage = if frames > PRESS && !hold || frames > 120 { Stage::Off } else { Stage::Going(frames + 1) };
            }
        }
    }
}

/// the game's camera: from where, to where, and what's up
pub(crate) fn camera(system: &mut System) -> Option<(V, V, V)> {
    let camera = crate::odyssey::actor(system).and_then(|actor| crate::freecam::current(system, actor))?;
    let mut read = |at: u32| -> V { [0, 4, 8].map(|o| f32::from_bits(system.memory.read32(camera + at + o))) };
    let (from, to, up) = (read(0x14), read(0x20), read(0x2C));
    ([from, to, up].iter().flatten().all(|v| v.is_finite()) && far(from, to) > 1.0).then_some((from, to, up))
}

/// a camera's own right, up and back, in the world
pub(crate) fn axes(from: V, to: V, up: V) -> [V; 3] {
    let back = unit(sub(from, to));
    let right = unit(cross(up, back));
    [right, cross(back, right), back]
}

impl Eye {
    fn turn(&mut self, input: &InputState, far: f32) {
        let dead = |v: f32| if v.abs() < 0.15 { 0.0 } else { v };
        let held = |button: PadState| if input.buttons.intersects(button) { 1.0f32 } else { 0.0 };
        self.yaw += dead(input.c_stick_x) * 0.035;
        self.pitch += dead(input.c_stick_y) * 0.025;
        self.far = (self.far * (1.0 + 0.018 * (held(PadState::L | PadState::ZL) - held(PadState::R | PadState::ZR)))).clamp(NEAR.0, NEAR.1);
        self.roll += 0.02 * (held(PadState::RIGHT) - held(PadState::LEFT));
        let pace = far * self.far * 0.014;
        self.by[0] = (self.by[0] + dead(input.circle_x) * pace).clamp(-AWAY, AWAY);
        self.by[1] = (self.by[1] + dead(input.circle_y) * pace).clamp(-AWAY, AWAY);
    }

    /// what takes the game's view to this one
    fn moved(&mut self, from: V, to: V, up: V) -> zakuro_gpu::snapshot::Move {
        let own = axes(from, to, up);
        let back = sub(from, to);
        let long = far(from, to);
        // around the world's up, and over and under
        let level = (back[1] / long).clamp(-1.0, 1.0).asin();
        self.pitch = self.pitch.clamp(-FLAT - level, FLAT - level);
        let (yaw, pitch) = (back[0].atan2(back[2]) - self.yaw, level + self.pitch);
        let way = [yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()];
        let far = long * self.far;
        let flat = axes(way, [0.0; 3], [0.0, 1.0, 0.0]);
        let target: V = std::array::from_fn(|i| to[i] + flat[0][i] * self.by[0] + flat[1][i] * self.by[1]);
        let eye: V = std::array::from_fn(|i| target[i] + way[i] * far);
        let (sin, cos) = self.roll.sin_cos();
        let next = [std::array::from_fn(|i| flat[0][i] * cos + flat[1][i] * sin), std::array::from_fn(|i| flat[1][i] * cos - flat[0][i] * sin), flat[2]];
        // a point in the game's view: out into the world w/ its axes, into the other one w/ that one's
        let start = sub(from, eye);
        std::array::from_fn(|r| std::array::from_fn(|c| if c < 3 { dot(next[r], own[c]) } else { dot(next[r], start) }))
    }
}

/// where something is in the picture: right and up of its middle and how big one unit is there, in halves of its height
/// is that place right of where the camera looks?
pub(crate) fn to_the_right((from, to, up): (V, V, V), at: V) -> bool {
    dot(sub(at, from), axes(from, to, up)[0]) > 0.0
}

pub(crate) fn place((from, to, up): (V, V, V), angle: f32, at: V) -> Option<[f32; 3]> {
    let [right, over, back] = axes(from, to, up);
    let by = sub(at, from);
    let deep = -dot(by, back);
    let lens = 1.0 / (angle.to_radians() / 2.0).tan();
    (deep > 100.0).then(|| [dot(by, right) / deep * lens, dot(by, over) / deep * lens, lens / deep])
}

fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}

fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(v: V) -> V {
    let long = dot(v, v).sqrt().max(1e-6);
    v.map(|v| v / long)
}

fn far(a: V, b: V) -> f32 {
    dot(sub(a, b), sub(a, b)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOK: (V, V, V) = ([100.0, 600.0, 900.0], [80.0, 200.0, -300.0], [0.0, 1.0, 0.0]);

    fn close(a: &[f32], b: &[f32]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.01)
    }

    /// as the game has it nothing moves
    #[test]
    fn the_games_own_view_stays() {
        let by = OWN.clone().moved(LOOK.0, LOOK.1, LOOK.2);
        for (r, row) in by.iter().enumerate() {
            assert!(close(row, &std::array::from_fn::<f32, 4, _>(|c| if c == r { 1.0 } else { 0.0 })), "{by:?}");
        }
    }

    /// around the thing it looks at: that stays in the middle, as far away
    #[test]
    fn it_turns_around_what_it_looks_at() {
        let mut eye = Eye { yaw: 1.2, pitch: 0.3, ..OWN };
        let by = eye.moved(LOOK.0, LOOK.1, LOOK.2);
        let long = far(LOOK.0, LOOK.1);
        let seen: V = std::array::from_fn(|r| -by[r][2] * long + by[r][3]);
        assert!(close(&seen, &[0.0, 0.0, -long]), "{seen:?}");
    }

    #[test]
    fn the_middle_of_the_picture_is_what_it_looks_at() {
        let [x, y, size] = place(LOOK, 45.0, LOOK.1).unwrap();
        assert!(close(&[x, y], &[0.0, 0.0]) && size > 0.0);
        let [x, y, _] = place(LOOK, 45.0, [200.0, 300.0, -300.0]).unwrap();
        assert!(x > 0.0 && y > 0.0);
    }
}
