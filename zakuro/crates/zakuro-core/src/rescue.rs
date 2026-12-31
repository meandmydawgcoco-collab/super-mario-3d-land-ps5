//! The bubble that brings Mario back out of a pit in Super Mario 3D Land, like the one in Super Mario Odyssey: it takes him to
//! the last safe ground he stood on, for one piece of his health. Odyssey keeps one such place at a time, here there are
//! some to choose from: the ground under one may be gone since.
use crate::walls::Walls;
use crate::System;
use zakuro_cpu::Bus;

type V = [f32; 3];

/// the game's "is this place in a death area", and its first word
const DEADLY: u32 = 0x0026_D26C;
const DEADLY_IS: u32 = 0xE92D_4070;
/// how far under Mario it's asked for, so he's caught before the game takes him
const BELOW: f32 = 190.0;
/// how far the bubble itself stays away from one on its way, and how much higher it goes to do that
const AWAY: f32 = 110.0;
const HIGHER: f32 = 250.0;
const HIGHEST: f32 = 3000.0;
/// places kept, steps on the ground before one counts, and how far apart they are
const KEPT: usize = 24;
const STOOD: u32 = 8;
const APART: f32 = 130.0;
/// steps the bubble takes to close around him, and how high over the ground it bursts
const CLOSES: u32 = 14;
const OVER: f32 = 95.0;
/// its middle over his feet, and how big it is
const MIDDLE: f32 = 80.0;
const SIZE: f32 = 135.0;

/// the bubble for the picture
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bubble {
    pub at: V,
    pub size: f32,
    /// 1 is all of it, less while it bursts
    pub seen: f32,
}

#[derive(Debug, Clone, Copy)]
struct Flight {
    from: V,
    to: V,
    steps: u32,
    long: u32,
    /// how high its way bends
    arch: f32,
    /// steps since it burst
    burst: Option<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct Rescue {
    walls: Walls,
    spots: Vec<V>,
    stood: u32,
    fly: Option<Flight>,
    pub rides: crate::rides::Rides,
}

/// what he does in this step
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Now {
    Nothing,
    /// is there, and shows this
    Flies(V, &'static str),
    /// falls the last bit to the ground, true at first
    Falls(bool),
    /// himself again
    Done,
}

impl Rescue {
    pub fn flies(&self) -> bool {
        self.fly.is_some()
    }

    pub fn bubble(&self) -> Option<Bubble> {
        let fly = self.fly?;
        let (at, size, seen) = match fly.burst {
            None => {
                let grows = (fly.steps as f32 / 7.0).min(1.0);
                // it wobbles a little
                (fly.at(), SIZE * (0.4 + 0.6 * grows) * (1.0 + 0.025 * (fly.steps as f32 * 0.55).sin()), grows)
            }
            Some(steps) => {
                let gone = (steps as f32 / 5.0).min(1.0);
                (fly.to, SIZE * (1.0 + 0.35 * gone), 1.0 - gone)
            }
        };
        (seen > 0.0).then_some(Bubble { at: [at[0], at[1] + MIDDLE, at[2]], size, seen })
    }

    pub fn walls(&mut self) -> &mut Walls {
        &mut self.walls
    }

    /// before he's in the air
    pub fn know(&mut self, system: &mut System, collider: u32) {
        self.walls.know(system, collider);
    }

    /// he stands somewhere: is it a place to come back to?
    pub fn stands(&mut self, at: V, safe: bool) {
        self.stood = if safe { self.stood + 1 } else { 0 };
        if self.stood < STOOD || self.spots.last().is_some_and(|last| far(*last, at) < APART) {
            return;
        }
        if self.spots.len() >= KEPT {
            // where the level begins stays: the later ones may all be platforms that fall
            self.spots.remove(1);
        }
        log::trace!("rescue: {at:.0?} is safe");
        self.spots.push(at);
    }

    /// where the level begins is the first place, before he has stood anywhere for long
    pub fn begins(&mut self, at: V) {
        if self.spots.is_empty() {
            self.spots.push(at);
        }
    }

    /// would the game take him now?
    pub fn deadly(system: &mut System, page: u32, at: V) -> bool {
        Rescue::kills(system, page, [at[0], at[1] - BELOW, at[2]])
    }

    /// or does he fall into lava, that fast? Not only over it: from one platform to the next he jumps close above it
    pub fn lost(&mut self, system: &mut System, page: u32, collider: u32, at: V, falls: f32) -> bool {
        let soon = soon(falls);
        let lava = self.walls.around(system, collider, [at[0], at[1] - 80.0, at[2]], 200.0).lava([at[0], at[1] + 40.0, at[2]], [0.0, -40.0 - BELOW, 0.0]);
        // the game's own deadly places often begin right under the lava
        if lava {
            return self.walls.around(system, collider, [at[0], at[1] - 80.0, at[2]], 200.0).lava([at[0], at[1] + 40.0, at[2]], [0.0, -40.0 - soon, 0.0]);
        }
        Rescue::deadly(system, page, at)
    }

    /// how high up the lava is that he falls into in the next step, if he does
    pub fn lava(&mut self, system: &mut System, collider: u32, at: V, falls: f32) -> Option<f32> {
        let (up, down) = (60.0, falls + 60.0);
        let near = self.walls.around(system, collider, [at[0], at[1] + (up - down) / 2.0, at[2]], (up + down) / 2.0 + 60.0).to_lava([at[0], at[1] + up, at[2]], [0.0, -up - down, 0.0])?;
        Some(at[1] + up - (up + down) * near)
    }

    fn kills(system: &mut System, page: u32, at: V) -> bool {
        if page == 0 || system.memory.read32(DEADLY) != DEADLY_IS {
            return false;
        }
        let place = page + 0xFF0;
        for (i, v) in at.into_iter().enumerate() {
            system.memory.write32(place + 4 * i as u32, v.to_bits());
        }
        let is = system.call_guest(DEADLY, &[place], 200_000);
        is.is_ok_and(|is| is != 0)
    }

    /// the bubble closes around him, if there's a place to take him to
    pub fn catch(&mut self, system: &mut System, page: u32, collider: u32, at: V) -> bool {
        // ground all around is best, the way Odyssey moves its place away from an edge
        let mut fallback = None;
        let mut best = None;
        for &spot in self.spots.iter().rev() {
            let around = self.walls.around(system, collider, spot, 200.0);
            let under = |x: f32, z: f32| around.hit([spot[0] + x, spot[1] + 60.0, spot[2] + z], [0.0, -140.0, 0.0]).filter(|(_, front)| front[1] > 0.7);
            let Some((way, _)) = under(0.0, 0.0) else { continue };
            let on = [spot[0], spot[1] + 60.0 - 140.0 * way, spot[2]];
            fallback = fallback.or(Some(on));
            if [(60.0, 0.0), (-60.0, 0.0), (0.0, 60.0), (0.0, -60.0)].iter().all(|&(x, z)| under(x, z).is_some()) {
                best = Some(on);
                break;
            }
        }
        let Some(to) = best.or(fallback) else {
            log::debug!("rescue: no ground at any of {} places, last {:.0?}", self.spots.len(), self.spots.last());
            return false;
        };
        let to = [to[0], to[1] + OVER, to[2]];
        let mut fly = Flight { from: at, to, steps: 0, long: (far(at, to) / 38.0).clamp(24.0, 75.0) as u32, arch: 90.0, burst: None };
        // over all the pits on the way, or the game would take him out of the bubble
        while fly.arch < HIGHEST {
            let ways = (CLOSES + 3..CLOSES + fly.long).step_by(3).map(|steps| Flight { steps, ..fly }.at()).collect::<Vec<_>>();
            if !ways.into_iter().any(|at| Rescue::kills(system, page, [at[0], at[1] - AWAY, at[2]])) {
                break;
            }
            fly.arch += HIGHER;
        }
        self.fly = Some(fly);
        self.stood = 0;
        log::debug!("rescue: from {at:.0?} to {to:.0?}, {:.0} over them, {} places known", fly.arch, self.spots.len());
        true
    }

    /// the place he's taken to may fall into the lava meanwhile, as the blocks of a bridge do: then it's another one
    pub fn looks(&mut self, system: &mut System, page: u32, collider: u32) {
        let Some(fly) = self.fly.filter(|fly| fly.burst.is_none() && fly.steps % 3 == 0) else { return };
        let ground = [fly.to[0], fly.to[1] - OVER, fly.to[2]];
        let there = self.walls.around(system, collider, ground, 200.0).hit([ground[0], ground[1] + 60.0, ground[2]], [0.0, -90.0, 0.0]);
        if there.is_some_and(|(_, front)| front[1] > 0.7) {
            return;
        }
        log::debug!("rescue: {ground:.0?} is gone");
        self.spots.retain(|&spot| far(spot, ground) > APART);
        if self.catch(system, page, collider, fly.at()) {
            // the bubble is around him already
            if let Some(next) = &mut self.fly {
                next.steps = fly.steps.min(CLOSES);
            }
        } else {
            self.fly = Some(fly);
        }
    }

    pub fn step(&mut self, grounded: bool) -> Now {
        let Some(fly) = &mut self.fly else { return Now::Nothing };
        if let Some(burst) = &mut fly.burst {
            *burst += 1;
            if grounded && *burst > 2 || *burst > 40 {
                self.fly = None;
                return Now::Done;
            }
            return Now::Falls(*burst == 1);
        }
        fly.steps += 1;
        if fly.steps >= CLOSES + fly.long {
            fly.burst = Some(0);
            return Now::Flies(fly.to, "BubbleEnd");
        }
        Now::Flies(fly.at(), if fly.steps < CLOSES + 16 { "BubbleStart" } else { "BubbleWait" })
    }

    /// another level, or it isn't wanted
    pub fn forget(&mut self) {
        (self.spots, self.fly, self.stood) = (Vec::new(), None, 0);
        self.rides.forget();
    }
}

impl Flight {
    fn at(&self) -> V {
        let part = self.steps.saturating_sub(CLOSES) as f32 / self.long as f32;
        let part = part.min(1.0);
        // up first, then over there
        let across = part * part * (3.0 - 2.0 * part);
        // and down only once it's there
        let up = if self.to[1] > self.from[1] { 1.0 - (1.0 - part).powi(3) } else { part.powi(3) };
        let rise = (self.steps.min(CLOSES) as f32) * 2.0 + (part * std::f32::consts::PI).sin().max(0.0).sqrt() * self.arch;
        [
            self.from[0] + (self.to[0] - self.from[0]) * across,
            self.from[1] + (self.to[1] - self.from[1]) * up + rise * (1.0 - part * part),
            self.from[2] + (self.to[2] - self.from[2]) * across,
        ]
    }
}

/// how far down the next steps take him, at that speed
fn soon(falls: f32) -> f32 {
    (falls * 1.6 + 12.0).clamp(20.0, BELOW)
}

fn far(a: V, b: V) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// it starts where he is, ends over the ground, and lets go of him there
    #[test]
    fn a_bubble_takes_him_there_and_bursts() {
        let mut rescue = Rescue { fly: Some(Flight { from: [0.0, -900.0, 0.0], to: [500.0, 100.0, 0.0], steps: 0, long: 30, arch: 90.0, burst: None }), ..Default::default() };
        let (mut last, mut shown) = ([0.0, -900.0, 0.0], Vec::new());
        loop {
            match rescue.step(false) {
                Now::Flies(at, name) => {
                    assert!(far(last, at) < 150.0, "{last:?} to {at:?}");
                    (last, _) = (at, shown.push(name));
                }
                now => break assert_eq!(now, Now::Falls(true)),
            }
        }
        assert!(far(last, [500.0, 100.0, 0.0]) < 1.0);
        shown.dedup();
        assert_eq!(shown, ["BubbleStart", "BubbleWait", "BubbleEnd"]);
        rescue.step(false);
        assert_eq!(rescue.step(true), Now::Done);
        assert!(!rescue.flies());
    }

    #[test]
    fn a_hop_over_lava_is_none() {
        // at the end of a plain jump he falls at 30 or so: 80 over the lava is fine, 40 isn't
        assert!(soon(30.0) < 80.0 && soon(30.0) > 40.0);
        assert!(soon(300.0) <= BELOW);
    }

    /// a place counts after he stood there a while, and close ones only once
    #[test]
    fn places_are_kept_apart() {
        let mut rescue = Rescue::default();
        for step in 0..100 {
            rescue.stands([step as f32 * 10.0, 0.0, 0.0], true);
        }
        assert_eq!(rescue.spots.len(), 8);
        rescue.stands([5000.0, 0.0, 0.0], false);
        rescue.stands([5000.0, 0.0, 0.0], true);
        assert_eq!(rescue.spots.len(), 8);
    }
}
