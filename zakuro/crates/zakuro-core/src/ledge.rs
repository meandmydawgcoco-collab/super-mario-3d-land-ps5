//! Ledges like in Super Mario Odyssey, for Super Mario 3D Land: Mario takes hold of an edge he falls past, moves along it,
//! climbs up or lets go. As there he stands on top the whole time as far as the game knows, only his body hangs below.

use crate::System;
use crate::services::hid::PadState;
use crate::walls::Walls;

type V = [f32; 3];

/// how far in from the edge he stands, and out from it when he lets go
const IN: f32 = 35.0;
const OUT: f32 = 30.0;
/// under the edge then
const UNDER: f32 = 150.0;
/// how far over his feet an edge may be to take hold of it
const OVER: (f32, f32) = (5.0, 150.0);
/// from his middle to a wall he touches, w/ what he moves in a step
const NEAR: f32 = 62.0;
/// along the edge a hand further takes this many steps
const HAND: f32 = 70.0;
const HANDS: [f32; 5] = [0.24, 0.5, 0.72, 0.89, 1.0];
/// steps he hangs before he can climb, and those of the climb
const HANG: u32 = 10;
const CLIMB: u32 = 17;
/// steps after letting go without a new hold
const PAUSE: u32 = 8;

#[derive(Debug, Clone, Default)]
pub struct Ledge {
    walls: Walls,
    hold: Option<Hold>,
    pause: u32,
}

#[derive(Debug, Clone, Copy)]
struct Hold {
    /// out of the wall, flat
    out: (f32, f32),
    /// where he stands, for the game
    at: V,
    steps: u32,
    /// along the edge: from where to where, the steps of it so far, and which way
    hand: Option<(V, V, usize, bool)>,
    /// steps of climbing up
    climb: Option<u32>,
    /// steps the game has had him off the ground
    off: u32,
}

/// what comes of a step on an edge
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Now {
    /// stays there, shown like this, turned this way, and moved there if he moved
    Holds(&'static str, (f32, f32), Option<V>),
    /// up on his feet
    Up,
    /// up w/ a jump
    Jumps,
    /// let go, from here on he falls
    Drops(V),
    /// something else has happened to him
    Lost,
}

impl Ledge {
    pub fn holds(&self) -> bool {
        self.hold.is_some()
    }

    /// where he stands from now on, right after he took hold
    pub fn start(&self) -> Option<V> {
        self.hold.filter(|hold| hold.steps == 0).map(|hold| hold.at)
    }

    pub fn forget(&mut self) {
        self.hold = None;
    }

    /// an edge in reach in front of someone falling: `facing` is where he looks, flat
    pub fn take(&mut self, system: &mut System, collider: u32, feet: V, facing: (f32, f32)) -> bool {
        if self.pause > 0 {
            self.pause -= 1;
            return false;
        }
        let Some((at, out)) = self.edge(system, collider, feet, facing, NEAR) else { return false };
        // Odyssey wants him within 43 degrees of the wall
        if -(out.0 * facing.0 + out.1 * facing.1) < 0.731 {
            return false;
        }
        log::debug!("odyssey: takes hold of an edge at {at:.0?}, {:.0} over his feet", at[1] - feet[1]);
        self.hold = Some(Hold { out, at, steps: 0, hand: None, climb: None, off: 0 });
        true
    }

    /// the top of the wall in front: where he'd stand on it, and which way the wall faces
    fn edge(&mut self, system: &mut System, collider: u32, feet: V, facing: (f32, f32), near: f32) -> Option<(V, (f32, f32))> {
        let around = self.walls.around(system, collider, [feet[0], feet[1] + 90.0, feet[2]], 230.0);
        if around.is_empty() {
            return None;
        }
        let from = |up: f32| [feet[0] - facing.0 * 10.0, feet[1] + up, feet[2] - facing.1 * 10.0];
        let long = near + 10.0;
        let ahead = [facing.0 * long, 0.0, facing.1 * long];
        let (way, front) = [140.0, 100.0, 60.0, 20.0].iter().find_map(|&up| around.hit(from(up), ahead).filter(|(_, front)| front[1].abs() < 0.35))?;
        let flat = front[0].hypot(front[2]);
        let out = (front[0] / flat, front[2] / flat);
        let wall = (from(0.0)[0] + ahead[0] * way, from(0.0)[2] + ahead[2] * way);
        // down onto it from over his head
        let (high, low) = (feet[1] + OVER.1 + 40.0, feet[1] + OVER.0);
        let top = |deep: f32| {
            let at = [wall.0 - out.0 * deep, high, wall.1 - out.1 * deep];
            around.hit(at, [0.0, low - high, 0.0]).filter(|(_, front)| front[1] > 0.7).map(|(way, _)| high + (low - high) * way)
        };
        let edge = top(8.0)?;
        let floor = top(IN)?;
        if edge > feet[1] + OVER.1 || (floor - edge).abs() > 25.0 {
            return None;
        }
        // room to climb: up past the edge, over it, and for him to stand there
        let before = [wall.0 + out.0 * 25.0, feet[1] + 40.0, wall.1 + out.1 * 25.0];
        let over = [before[0], edge + 60.0, before[2]];
        let stand = [wall.0 - out.0 * IN, floor + 3.0, wall.1 - out.1 * IN];
        let clear = |from: V, by: V| around.hit(from, by).is_none();
        if !clear(before, [0.0, over[1] - before[1], 0.0]) || !clear(over, [stand[0] - over[0], 0.0, stand[2] - over[2]]) || !clear(stand, [0.0, 110.0, 0.0]) {
            return None;
        }
        Some(([stand[0], floor, stand[2]], out))
    }

    /// one step on the edge: `stick` is where it points in the world, `at` where the game has him
    pub fn step(&mut self, system: &mut System, collider: u32, at: V, grounded: bool, stick: (f32, f32), jump: bool) -> Now {
        let Some(mut hold) = self.hold.take() else { return Now::Lost };
        hold.steps += 1;
        hold.off = if grounded { 0 } else { hold.off + 1 };
        let moved = (at[0] - hold.at[0]).hypot(at[2] - hold.at[2]).max((at[1] - hold.at[1]).abs());
        // what he holds on to may move, or be gone
        if hold.off > 4 || moved > 90.0 && hold.steps > 2 {
            log::debug!("odyssey: the edge is gone, {moved:.0} away, {} steps off", hold.off);
            return Now::Lost;
        }
        let turned = (-hold.out.0, -hold.out.1);
        if let Some(steps) = hold.climb {
            if jump && (3..=CLIMB - 2).contains(&steps) {
                self.pause = PAUSE;
                return Now::Jumps;
            }
            if steps + 1 >= CLIMB {
                return Now::Up;
            }
            hold.climb = Some(steps + 1);
            hold.at = at;
            self.hold = Some(hold);
            return Now::Holds("LedgeUp", turned, None);
        }
        if let Some((from, to, steps, left)) = hold.hand {
            let on = HANDS[steps];
            // what he holds on to carried him since
            let by: V = std::array::from_fn(|i| at[i] - hold.at[i]).map(|by: f32| if by.abs() < 15.0 { 0.0 } else { by });
            let (from, to): (V, V) = (std::array::from_fn(|i| from[i] + by[i]), std::array::from_fn(|i| to[i] + by[i]));
            let next: V = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * on);
            hold.hand = (steps + 1 < HANDS.len()).then_some((from, to, steps + 1, left));
            hold.at = next;
            self.hold = Some(hold);
            return Now::Holds(if left { "LedgeLeft" } else { "LedgeRight" }, turned, Some(next));
        }
        hold.at = at;
        let push = stick.0.hypot(stick.1);
        let (into, along) = (stick.0 * turned.0 + stick.1 * turned.1, stick.0 * turned.1 - stick.1 * turned.0);
        if hold.steps > HANG && (jump || push > 0.5 && into > push * 0.766) {
            hold.climb = Some(0);
            self.hold = Some(hold);
            return Now::Holds("LedgeUp", turned, None);
        }
        if hold.steps > HANG && push > 0.5 && into < push * -0.766 {
            self.pause = PAUSE;
            let by = IN + OUT;
            return Now::Drops([at[0] + hold.out.0 * by, at[1] - UNDER, at[2] + hold.out.1 * by]);
        }
        if hold.steps > 4 && push > 0.5 && into.abs() <= push * 0.766 {
            // along > 0 is to his left
            let left = along > 0.0;
            let way = if left { (turned.1, -turned.0) } else { (-turned.1, turned.0) };
            let feet = [at[0] + hold.out.0 * (IN + OUT) + way.0 * HAND, at[1] - 90.0, at[2] + hold.out.1 * (IN + OUT) + way.1 * HAND];
            if let Some((to, out)) = self.edge(system, collider, feet, turned, 110.0).filter(|(to, out)| (to[1] - at[1]).abs() < 60.0 && out.0 * hold.out.0 + out.1 * hold.out.1 > 0.7) {
                hold.out = out;
                hold.hand = Some((at, to, 1, left));
                let next: V = std::array::from_fn(|i| at[i] + (to[i] - at[i]) * HANDS[0]);
                hold.at = next;
                self.hold = Some(hold);
                return Now::Holds(if left { "LedgeLeft" } else { "LedgeRight" }, (-out.0, -out.1), Some(next));
            }
        }
        self.hold = Some(hold);
        Now::Holds(if hold.steps < 27 { "LedgeGrab" } else { "LedgeHang" }, turned, None)
    }
}

/// what the game doesn't get to see while he hangs there
pub const HIDDEN: PadState = PadState::A.union(PadState::B).union(PadState::X).union(PadState::Y).union(PadState::L).union(PadState::R);
