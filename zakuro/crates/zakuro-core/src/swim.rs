//! Swimming like in Super Mario Odyssey, for Super Mario 3D Land: strokes that carry, slow sinking, floating at the surface
//! and the quick swim out of the pound. The game goes on w/ its own moves, only how fast he goes in them is Odyssey's.

use crate::System;
use crate::odyssey::pointer;
use zakuro_cpu::Bus;

type V = [f32; 3];

/// a stroke: what it adds a step, for how many, and the most it gets to; then sinking
const STROKE: f32 = 2.4;
const STROKE_STEPS: u32 = 5;
const RISE: f32 = 15.0;
const SINK: f32 = 1.0;
const SINK_MAX: f32 = 13.0;
/// sideways: what the stick adds a step, the most right after a stroke, later and at the surface, and how it wears off
const PUSH: f32 = 1.0;
const FAST: f32 = 15.0;
const SLOW: f32 = 13.0;
const SURFACE_FAST: f32 = 18.0;
const EASE: f32 = 0.95;
const FAST_STEPS: u32 = 17;
/// how far his feet are under the surface when he floats, and how near he has to be to be held there or to jump out
const FLOAT: f32 = 80.0;
const NEAR: f32 = 125.0;
/// the pound: how fast, and how that wears off
const POUND: f32 = 54.0;
pub const POUND_LEAST: f32 = 15.0;
/// the quick swim: its speeds and steps
const QUICK: (f32, u32) = (30.0, 8);
const QUICK_END: (f32, u32) = (20.0, 30);
const QUICK_LEAST: f32 = 16.0;

#[derive(Debug, Clone, Default)]
pub struct Swim {
    on: bool,
    speed: V,
    last: V,
    rise: u32,
    since: u32,
    /// steps of a quick swim, and which way
    quick: Option<(u32, (f32, f32))>,
}

/// what he can do in a step
pub struct Wish {
    pub stick: (f32, f32),
    pub facing: (f32, f32),
    pub stroke: bool,
    /// the button for diving and throwing
    pub dive: bool,
}

impl Swim {
    pub fn quick(&self) -> bool {
        self.quick.is_some()
    }

    pub fn over(&mut self) {
        *self = Swim::default();
    }

    /// starts a quick swim out of the pound
    pub fn dash(&mut self, facing: (f32, f32)) {
        self.quick = Some((0, facing));
        self.rise = 0;
    }

    /// a small push up, throwing Cappy
    pub fn lift(&mut self) {
        self.speed[1] = self.speed[1].max(7.0);
    }

    /// his speed from here on. `name` is the game's move, `page` some memory to ask it w/
    pub fn step(&mut self, system: &mut System, page: u32, name: &str, at: V, now: V, wish: &Wish) -> V {
        if !self.on {
            // in from above, that wears off quickly
            *self = Swim { on: true, speed: now, last: at, since: 99, quick: self.quick, rise: 0 };
        } else {
            // something was in the way
            let moved: V = std::array::from_fn(|i| at[i] - self.last[i]);
            for i in 0..3 {
                if self.speed[i].abs() > 2.0 && moved[i] / self.speed[i] < 0.4 {
                    self.speed[i] = if moved[i] * self.speed[i] > 0.0 { moved[i] } else { 0.0 };
                }
            }
        }
        self.last = at;
        self.since = self.since.saturating_add(1);
        if name.starts_with("SwimHipDropStart") && self.quick.is_none() {
            self.speed = [0.0; 3];
            return self.speed;
        }
        if name == "SwimHipDrop" && self.quick.is_none() {
            let before = if self.speed[1] > -POUND_LEAST { POUND } else { -self.speed[1] };
            self.speed = [0.0, -(before * 0.96 - 0.8).max(POUND_LEAST), 0.0];
            return self.speed;
        }
        let push = wish.stick.0.hypot(wish.stick.1);
        if let Some((steps, mut way)) = self.quick.take() {
            if push > 0.3 {
                // it can be steered a little
                let to = (way.0 + wish.stick.0 / push * 0.06, way.1 + wish.stick.1 / push * 0.06);
                let long = to.0.hypot(to.1).max(1e-3);
                way = (to.0 / long, to.1 / long);
            }
            let fast = if steps < QUICK.1 {
                QUICK.0
            } else if steps < QUICK_END.1 {
                QUICK.0 + (QUICK_END.0 - QUICK.0) * (steps - QUICK.1) as f32 / (QUICK_END.1 - QUICK.1) as f32
            } else {
                QUICK_END.0 - (steps - QUICK_END.1) as f32 * 1.0
            };
            let stopped = steps > 2 && self.speed[0].hypot(self.speed[2]) < fast * 0.4;
            if fast > QUICK_LEAST && !wish.stroke && !stopped {
                self.quick = Some((steps + 1, way));
                self.speed = [way.0 * fast, 0.0, way.1 * fast];
                return self.speed;
            }
        }
        let surface = surface(system, page, at);
        if wish.stroke {
            self.rise = STROKE_STEPS;
            self.since = 0;
            self.speed[1] = self.speed[1].max(0.0);
        }
        let mut up = self.speed[1];
        if self.rise > 0 {
            self.rise -= 1;
            up = (up + STROKE).min(RISE.max(up));
        } else if let Some(over) = surface.filter(|over| *over < NEAR && up < 14.0) {
            up = (up + (over - FLOAT) * 0.12) * 0.86;
        } else if up < -SINK_MAX {
            up = (up * 0.8).min(-SINK_MAX);
        } else {
            up = (up - SINK).max(-SINK_MAX);
        }
        let most = if surface.is_some_and(|over| over < NEAR) { SURFACE_FAST } else if self.since < FAST_STEPS { FAST } else { SLOW };
        let (mut x, mut z) = (self.speed[0], self.speed[2]);
        let before = x.hypot(z);
        if push > 0.15 {
            (x, z) = (x + wish.stick.0 * PUSH, z + wish.stick.1 * PUSH);
            let fast = x.hypot(z);
            let limit = (most * push.min(1.0)).max(before * EASE);
            if fast > limit {
                (x, z) = (x / fast * limit, z / fast * limit);
            }
        } else {
            (x, z) = (x * EASE, z * EASE);
        }
        self.speed = [x, up, z];
        self.speed
    }
}

/// the game's own question whether a place is in an area of some kind, and that kind's name in it
const INSIDE: u32 = 0x0026_DD74;
const WATER: u32 = 0x002C_D0A0;

fn wet(system: &mut System, page: u32, at: V) -> bool {
    if system.memory.read32(WATER) != u32::from_le_bytes(*b"Wate") {
        return true;
    }
    for (i, v) in at.iter().enumerate() {
        system.memory.write32(page + 0x90 + 4 * i as u32, v.to_bits());
    }
    system.call_guest(INSIDE, &[WATER, page + 0x90], 100_000).is_ok_and(|area| area != 0)
}

/// how far the surface is over a place in the water, if it's near
fn surface(system: &mut System, page: u32, at: V) -> Option<f32> {
    let (mut low, mut high) = (0.0, 200.0);
    if page == 0 || wet(system, page, [at[0], at[1] + high, at[2]]) {
        return None;
    }
    for _ in 0..6 {
        let middle = (low + high) / 2.0;
        if wet(system, page, [at[0], at[1] + middle, at[2]]) { low = middle } else { high = middle }
    }
    Some(low)
}

/// whether the function is what it's taken for
pub fn fits(system: &mut System) -> bool {
    pointer(system, crate::odyssey::APPLICATION).is_some() && system.memory.read32(INSIDE) >> 16 == 0xE92D
}
