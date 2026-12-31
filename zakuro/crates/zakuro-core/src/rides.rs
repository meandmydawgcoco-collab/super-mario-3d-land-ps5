//! Lifts, poles and trucks that leave once and never come back. The game starts the level again when Mario falls off one, so
//! it needs no way back for them. With the bubble he stands where he got on, and the ride is gone: so it goes back too, and
//! waits until he's where he was when it left.
use crate::pipes::{actors, place};
use crate::System;
use zakuro_cpu::Bus;

type V = [f32; 3];

/// what moves from place to place, along a rail, and the ones he drives himself, each with the state it waits in
/// and what sends it off (none: he only has to be on it)
const KINDS: [(u32, u32, u32); 6] = [
    (0x003C_A6CC, 0x003F_28A4, 0x0015_E4C0),
    (0x003C_CA78, 0x003F_2B1C, 0x0017_66D4),
    (0x003C_6BDC, 0, 0),
    (0x003C_CE38, 0x003F_25F0, 0),
    (0x003C_EA08, 0x003F_2C14, 0),
    (0x003C_93FC, 0x003F_2B80, 0),
];
/// walls and gates are of the same kinds, and stay as they are
const NAMES: [&str; 8] = ["Lift", "lift", "Pole", "Elevator", "UpStep", "Cloud", "Truck", "Coaster"];
/// where its own numbers begin, after what everything in the game has, and the most there can be
const OWN: u32 = 0x60;
const MOST: u32 = 0x400;
/// farther from its start than this it has left
const LEFT: f32 = 60.0;
/// how close he has to be to where he was when it left, or to the ride itself, and for how many steps
const THERE: f32 = 420.0;
const ON: f32 = 260.0;
const STAYS: u32 = 10;

#[derive(Debug, Clone)]
struct Ride {
    one: u32,
    kind: usize,
    name: String,
    /// its own numbers while it waited, where it stood, and which of its stops was next
    was: Vec<(u32, u32)>,
    /// its "isn't there" flag then
    gone: u32,
    start: V,
    /// where he was when it left
    from: Option<V>,
    /// it went back and waits for him, steps he's been there
    waits: Option<u32>,
}

#[derive(Debug, Clone, Default)]
pub struct Rides {
    all: Vec<Ride>,
    steps: u32,
}

fn far(a: V, b: V) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

/// a place in memory, which is never put back: what's linked to it may be elsewhere by now. The states are the exception
fn points(word: u32) -> bool {
    (0x0010_0000..0x0060_0000).contains(&word) && !(0x003F_0000..0x003F_4000).contains(&word) || (0x0800_0000..0x2000_0000).contains(&word)
}

fn state(system: &mut System, one: u32) -> [u32; 2] {
    let nerves = system.memory.read32(one + 0x2C);
    if system.memory.mapping_at(nerves + 8).is_some() { [4, 8].map(|o| system.memory.read32(nerves + o)) } else { [0; 2] }
}

impl Ride {
    fn waiting(&self, system: &mut System) -> bool {
        let wait = KINDS[self.kind].1;
        wait == 0 || state(system, self.one).contains(&wait)
    }

    fn there(&self, system: &mut System) -> bool {
        system.memory.mapping_at(self.one).is_some() && system.memory.read32(self.one) == KINDS[self.kind].0
    }

    /// back to its start, the way it was
    fn returns(&mut self, system: &mut System) {
        const TO_START: u32 = 0x0027_3F7C;
        const BECOMES: u32 = 0x0028_0610;
        let one = self.one;
        if system.memory.read8(one + 0x54) as u32 != self.gone {
            crate::odyssey::bring_back(system, one);
        }
        let call = |system: &mut System, function: u32, with: &[u32]| {
            if let Err(error) = system.call_guest(function, with, 200_000) {
                log::warn!("rides: {error}");
            }
        };
        if self.kind != 0 && system.memory.read32(one + 0x40) != 0 {
            call(system, TO_START, &[one]);
        }
        let wait = KINDS[self.kind].1;
        if wait != 0 && !self.waiting(system) {
            call(system, BECOMES, &[one, wait]);
        }
        for &(at, was) in &self.was {
            let is = system.memory.read32(at);
            if is != was && !points(is) && !points(was) {
                log::trace!("rides: +{:X} {is:08X} -> {was:08X}", at.wrapping_sub(one));
                system.memory.write32(at, was);
            }
        }
        self.waits = (KINDS[self.kind].2 != 0).then_some(0);
        log::debug!("rides: {} {one:08X} is back at {:.0?}", self.name, self.start);
    }
}

impl Rides {
    /// a step of the game: remembers the ones that wait, sees them leave, and lets the ones that came back go again
    pub fn step(&mut self, system: &mut System, him: V) {
        self.steps += 1;
        if self.steps % 15 == 1 {
            self.look(system);
        }
        let mut rides = std::mem::take(&mut self.all);
        rides.retain(|ride| ride.there(system));
        for ride in &mut rides {
            let Some(at) = place(system, ride.one) else { continue };
            if let Some(steps) = ride.waits {
                let near = |to: V, most: f32| far(him, to) < most;
                let here = ride.from.is_some_and(|from| near(from, THERE)) || (him[0] - at[0]).hypot(him[2] - at[2]) < ON && (him[1] - at[1]).abs() < 700.0;
                ride.waits = Some(if here { steps + 1 } else { 0 });
                if steps >= STAYS {
                    ride.waits = None;
                    log::debug!("rides: {} {:08X} leaves again", ride.name, ride.one);
                    if let Err(error) = system.call_guest(KINDS[ride.kind].2, &[ride.one], 200_000) {
                        log::warn!("rides: {error}");
                    }
                }
            } else if ride.from.is_none() && if KINDS[ride.kind].1 == 0 { far(at, ride.start) > LEFT } else { !ride.waiting(system) } {
                log::debug!("rides: {} {:08X} leaves {:.0?}, he's at {him:.0?}", ride.name, ride.one, ride.start);
                ride.from = Some(him);
            }
        }
        self.all = rides;
    }

    fn look(&mut self, system: &mut System) {
        for one in actors(system) {
            let class = system.memory.read32(one);
            let Some(kind) = KINDS.iter().position(|kind| kind.0 == class) else { continue };
            if self.all.iter().any(|ride| ride.one == one) {
                continue;
            }
            let name = system.memory.read32(one + 0x10);
            let name = if system.memory.mapping_at(name).is_some() { system.memory.read_cstring(name, 40) } else { String::new() };
            let Some(start) = place(system, one).filter(|_| NAMES.iter().any(|part| name.contains(part))) else { continue };
            // its own part ends where the first of what belongs to it begins
            let parts = (one + 0x14..one + OWN).step_by(4).map(|at| system.memory.read32(at)).filter(|part| (one + OWN..one + MOST).contains(part)).min();
            let mut words = (one + OWN..parts.unwrap_or(one + OWN)).step_by(4).collect::<Vec<_>>();
            let pose = system.memory.read32(one + 0x14);
            words.extend((4..0x20).step_by(4).map(|o| pose + o));
            let stops = system.memory.read32(one + OWN);
            if kind == 0 && system.memory.mapping_at(stops + 0x10).is_some() {
                words.extend([8, 0xC, 0x10].map(|o| stops + o));
            }
            words.retain(|&at| system.memory.mapping_at(at).is_some());
            let was = words.into_iter().map(|at| (at, system.memory.read32(at))).collect();
            let gone = system.memory.read8(one + 0x54) as u32;
            let ride = Ride { one, kind, name, was, gone, start, from: None, waits: None };
            if ride.waiting(system) {
                self.all.push(ride);
            }
        }
    }

    /// the bubble brought him to this place: the ones that left it come back, not the ones that already are where he is
    pub fn returns(&mut self, system: &mut System, to: V) {
        for ride in &mut self.all {
            if ride.from.is_none() || ride.waits.is_some() || !ride.there(system) {
                continue;
            }
            let Some(at) = place(system, ride.one) else { continue };
            let gone = system.memory.read8(ride.one + 0x54) as u32 != ride.gone;
            if gone || far(at, ride.start) > LEFT && far(to, ride.start) < far(to, at) {
                ride.returns(system);
            }
        }
    }

    pub fn forget(&mut self) {
        self.all.clear();
        self.steps = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// numbers and states are put back, links aren't
    #[test]
    fn only_links_stay() {
        for number in [0, 7, 1.0f32.to_bits(), (-7300.0f32).to_bits(), 0x003F_28A4, u32::MAX] {
            assert!(!points(number), "{number:08X}");
        }
        for link in [0x172E_17B8, 0x003C_A6CC, 0x0015_E4C0] {
            assert!(points(link), "{link:08X}");
        }
    }
}
