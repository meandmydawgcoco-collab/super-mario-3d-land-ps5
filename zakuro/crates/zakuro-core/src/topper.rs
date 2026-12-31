//! Topper from Super Mario Odyssey on top of the Top-Hat Tower, made from the player's own files: he wears a stack of hats, and
//! every throw of Cappy's takes one off. Without any he panics and runs, and Mario jumps on his head. Then the hats come out
//! spinning. Three times, and the flagpole is there.
use zakuro_cpu::Bus;

use crate::knuckle::near;
use crate::odyssey::pointer;
use crate::solid::V;
use crate::System;

pub(crate) const HIM: &str = "TopperOne";
pub(crate) const HAT: &str = "TopperHat";
pub(crate) const HATS: usize = 6;
/// the middle of the roof
pub(crate) const MIDDLE: V = [6293.0, 7550.0, -5303.0];
/// how far from it he goes, and from where on he notices Mario
const ROOM: f32 = 950.0;
const SEES: f32 = 1250.0;
/// from one hat of the stack to the next
const STEP: f32 = 66.0;
const HITS: usize = 3;
/// the game's flagpole
const POLE: u32 = 0x003D_4148;
/// how long he walks about, runs from Mario and the hats fly
const WALKS: u32 = 150;
const RUNS: u32 = 420;
const FLIES: u32 = 400;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Does {
    #[default]
    Sleeps,
    Comes,
    Walks,
    Signs,
    Sweeps,
    Recovers,
    /// the last hat is gone
    Startles,
    Runs,
    /// Mario was too slow: the hats come back
    Resets,
    Hurt,
    Calls,
    Swarms,
    Settles,
    Ends,
    Beaten,
}

/// where a hat is
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Hat {
    #[default]
    Away,
    /// that many from his head
    Worn(usize),
    /// knocked off: how long ago, and where it goes
    Flies(u32, V),
    Lies,
    Spins,
}

#[derive(Default)]
pub struct Topper {
    who: Option<(u32, Vec<u32>)>,
    pole: Vec<u32>,
    look: u32,
    does: Does,
    age: u32,
    hits: usize,
    at: V,
    faces: f32,
    hats: [Hat; HATS],
    places: [V; HATS],
    spin: f32,
    /// frames till he can be hit again, and Mario
    struck: u32,
    calm: u32,
    off: Vec<(u32, u32)>,
    waits: bool,
}

impl Topper {
    fn goes(&mut self, does: Does) {
        log::debug!("bosses: Topper {does:?} after {} frames, {} hits", self.age, self.hits);
        (self.does, self.age) = (does, 0);
    }

    fn stack(&self) -> usize {
        3 + self.hits
    }

    fn worn(&self) -> usize {
        self.hats.iter().filter(|hat| matches!(hat, Hat::Worn(_))).count()
    }

    fn turn(&mut self, to: V, most: f32) {
        let want = (to[0] - self.at[0]).atan2(to[2] - self.at[2]);
        let by = (want - self.faces + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        self.faces += by.clamp(-most, most);
    }

    /// that way over the roof
    fn walks(&mut self, speed: f32) {
        let to = [self.at[0] + self.faces.sin() * speed, self.at[1], self.at[2] + self.faces.cos() * speed];
        let far = near(to, MIDDLE).max(1.0);
        let keep = (ROOM / far).min(1.0);
        self.at = [MIDDLE[0] + (to[0] - MIDDLE[0]) * keep, self.at[1], MIDDLE[2] + (to[2] - MIDDLE[2]) * keep];
        if keep < 1.0 {
            // along the edge and back in
            self.turn(MIDDLE, 0.12);
        }
    }

    fn hurts(&mut self, system: &mut System) {
        if self.calm == 0 {
            system.odyssey.struck();
            self.calm = 130;
        }
    }

    /// for tests, a player who knows how it goes: where to push the stick, and the buttons (jump, throw)
    pub fn player(&self, system: &mut System) -> Option<([f32; 2], bool, bool)> {
        self.who.as_ref().filter(|_| !matches!(self.does, Does::Sleeps | Does::Comes))?;
        let (block, _, _) = crate::odyssey::player(system)?;
        let me = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(block + k)));
        let far = near(self.at, me).max(1.0);
        let to = [(self.at[0] - me[0]) / far, (self.at[2] - me[2]) / far];
        let beat = self.look % 50;
        Some(match self.does {
            Does::Walks if far > 420.0 => (to, false, false),
            Does::Walks => if beat < 3 { (to, false, false) } else { ([0.0; 2], false, beat == 6 || beat == 7) },
            // to the side, and not off the roof
            Does::Signs | Does::Sweeps => {
                let out = near(me, MIDDLE).max(1.0);
                let back = if out > 800.0 { 1.0 } else { 0.0 };
                ([-to[1] + (MIDDLE[0] - me[0]) / out * back, to[0] + (MIDDLE[2] - me[2]) / out * back], far < 380.0, false)
            }
            Does::Startles | Does::Runs => (to, far < 260.0 && beat < 24, false),
            Does::Swarms => {
                let out = near(me, MIDDLE).max(1.0);
                let back = if out > 700.0 { 2.0 } else { 0.0 };
                ([-to[1] + (MIDDLE[0] - me[0]) / out * back, to[0] + (MIDDLE[2] - me[2]) / out * back], beat < 14, false)
            }
            // to the flagpole
            Does::Beaten => {
                let far = near(me, MIDDLE).max(1.0);
                ([(MIDDLE[0] - me[0]) / far, (MIDDLE[2] - me[2]) / far], far < 330.0 && self.look % 70 < 26, false)
            }
            _ => ([0.0; 2], false, false),
        })
    }

    pub(crate) fn frame(&mut self, system: &mut System) {
        let Some((block, _, _)) = crate::odyssey::player(system) else {
            if self.look > 0 {
                crate::sounds::boss_stops(&mut system.mixer);
                *self = Topper::default();
            }
            return;
        };
        self.look += 1;
        let Some((him, hats)) = self.who.clone() else {
            let (him, hats) = (system.alive.who(HIM), system.alive.who(HAT));
            if system.odyssey.real.is_some() && !him.is_empty() && hats.len() == HATS && self.look > 30 {
                self.pole = crate::pipes::actors(system).into_iter().filter(|&one| {
                    (system.memory.read32(one) == POLE || crate::spark::called(system, one) == "PoleGoalBall") && crate::pipes::place(system, one).is_some_and(|at| near(at, MIDDLE) < 90.0)
                }).collect();
                log::info!("bosses: Topper waits on the roof, {} parts of the flagpole wait for him", self.pole.len());
                for one in [him[0]].into_iter().chain(hats.iter().copied()).chain(self.pole.clone()) {
                    crate::odyssey::put_away(system, one);
                }
                self.who = Some((him[0], hats));
            }
            return;
        };
        let page = system.odyssey.at_page();
        if self.does == Does::Beaten || page == 0 || system.memory.mapping_at(him).is_none() {
            return;
        }
        let read = [0, 4, 8, 0x28].map(|k| f32::from_bits(system.memory.read32(block + k)));
        let (mario, falls) = ([read[0], read[1], read[2]], read[3]);
        if self.does == Does::Sleeps {
            if near(mario, MIDDLE) < SEES && (-40.0..500.0).contains(&(mario[1] - MIDDLE[1])) {
                crate::odyssey::bring_back(system, him);
                crate::capture::still(system, page, him, &mut self.off);
                // on the other side
                let far = near(mario, MIDDLE).max(1.0);
                self.at = [MIDDLE[0] - (mario[0] - MIDDLE[0]) / far * 420.0, MIDDLE[1] + 1100.0, MIDDLE[2] - (mario[2] - MIDDLE[2]) / far * 420.0];
                self.turn(mario, 9.0);
                self.wears(system, page, &hats);
                self.goes(Does::Comes);
            }
            return;
        }
        // Mario fell off the roof: he waits for him
        if mario[1] < MIDDLE[1] - 450.0 && self.does != Does::Ends {
            if !self.waits {
                crate::sounds::boss_stops(&mut system.mixer);
                system.alive.does(him, "Wait", 1.0);
                self.waits = true;
            }
            return;
        }
        self.waits = false;
        self.age += 1;
        self.calm = self.calm.saturating_sub(1);
        self.struck = self.struck.saturating_sub(1);
        if self.age % 60 == 0 {
            log::trace!("bosses: Mario at {mario:.0?}, falls {falls:.1}, {}, Topper at {:.0?}", system.odyssey.doing(), self.at);
        }
        self.step(system, page, him, &hats, mario);
        self.stomp(system, page, him, block, mario, falls);
        self.hits_hat(system, page, &hats);
        crate::odyssey::move_to(system, him, self.at);
        if let Some(pose) = pointer(system, him + 0x14) {
            crate::capture::face(system, pose, self.faces);
        }
        self.fly(system, page, him, &hats, mario);
        system.alive.bare = self.worn() == 0;
    }

    /// as many as this round has, on his head
    fn wears(&mut self, system: &mut System, page: u32, hats: &[u32]) {
        for (i, &one) in hats.iter().enumerate() {
            if i < self.stack() {
                if self.hats[i] == Hat::Away {
                    crate::odyssey::bring_back(system, one);
                    crate::capture::still(system, page, one, &mut self.off);
                    self.places[i] = [self.at[0], self.at[1] + 200.0 + STEP * i as f32, self.at[2]];
                }
                self.hats[i] = Hat::Worn(i);
            }
        }
    }

    fn step(&mut self, system: &mut System, page: u32, him: u32, hats: &[u32], mario: V) {
        let floor = MIDDLE[1];
        let does = |system: &mut System, name: &'static str| system.alive.does(him, name, 1.0);
        let low = mario[1] < self.at[1] + 150.0;
        if low && matches!(self.does, Does::Walks | Does::Signs | Does::Sweeps | Does::Recovers) && near(self.at, mario) < 125.0 && mario[1] < self.at[1] + 100.0 {
            self.hurts(system);
        }
        match self.does {
            Does::Comes => {
                let fall = (self.age as f32 / 45.0).min(1.0);
                self.at[1] = floor + 1100.0 * (1.0 - fall * fall);
                self.turn(mario, 0.1);
                if self.age == 1 {
                    does(system, "Wait");
                }
                if self.age == 45 {
                    crate::odyssey::emit(system, page, him, "Land");
                    crate::knuckle::sound(system, &["Stacker:DemoStartLand", "Stacker:DemoBattleStartLaugh"]);
                }
                if self.age > 150 {
                    self.goes(Does::Walks);
                }
            }
            Does::Walks => {
                does(system, "Walk");
                self.turn(mario, 0.03);
                self.walks(3.2 + self.hits as f32);
                if self.age > WALKS {
                    self.goes(Does::Signs);
                }
            }
            Does::Signs => {
                does(system, "AttackSign");
                self.turn(mario, 0.09);
                if self.age >= 69 {
                    self.goes(Does::Sweeps);
                }
            }
            Does::Sweeps => {
                // round and round, after him, w/ all the hats reaching out
                does(system, "Attack");
                self.turn(mario, 0.035);
                self.walks(9.0 + 1.5 * self.hits as f32);
                let reach = 150.0 + 38.0 * self.worn() as f32;
                if low && mario[1] < floor + 90.0 && near(self.at, mario) < reach {
                    self.hurts(system);
                }
                if self.age >= 162 {
                    self.goes(Does::Recovers);
                }
            }
            Does::Recovers => {
                does(system, "AttackEnd");
                if self.age >= 87 {
                    self.goes(Does::Walks);
                }
            }
            Does::Startles => {
                does(system, "PanicStart");
                if self.age >= 46 {
                    self.goes(Does::Runs);
                }
            }
            Does::Runs => {
                // out of breath now and then
                let rests = self.age % 150 > 90;
                does(system, if rests { "Panic" } else { "PanicRun" });
                let away = [2.0 * self.at[0] - mario[0], 0.0, 2.0 * self.at[2] - mario[2]];
                self.turn(away, 0.05);
                if !rests {
                    self.walks(6.0 + self.hits as f32 * 0.8);
                }
                if self.age > RUNS {
                    self.goes(Does::Resets);
                }
            }
            Does::Resets => {
                does(system, "Reset");
                if self.age == 20 {
                    self.wears(system, page, hats);
                    crate::knuckle::sound(system, &["Stacker:HatIn"]);
                }
                if self.age >= 64 {
                    self.goes(Does::Walks);
                }
            }
            Does::Hurt => {
                does(system, "Press");
                if self.age >= 60 {
                    self.goes(Does::Calls);
                }
            }
            Does::Calls => {
                does(system, "InvincibleAttackStart");
                if self.age == 69 {
                    // all of them, and one more
                    self.wears(system, page, hats);
                }
                if self.age >= 94 {
                    for hat in self.hats.iter_mut().filter(|hat| matches!(hat, Hat::Worn(_))) {
                        *hat = Hat::Spins;
                    }
                    crate::knuckle::sound(system, &["StackerCap:VRotate", "StackerCap:MoveFast"]);
                    self.goes(Does::Swarms);
                }
            }
            Does::Swarms => {
                does(system, "InvincibleAttack");
                self.turn(mario, 0.03);
                self.walks(2.0 + self.hits as f32);
                if self.age > FLIES {
                    crate::sounds::boss_stops(&mut system.mixer);
                    self.wears(system, page, hats);
                    self.goes(Does::Settles);
                }
            }
            Does::Settles => {
                does(system, "InvincibleAttackEnd");
                if self.age >= 90 {
                    self.goes(Does::Walks);
                }
            }
            Does::Ends => {
                does(system, "Die");
                if self.age % 26 == 1 {
                    crate::odyssey::emit(system, page, him, "Explosion");
                }
                if self.age > 100 {
                    crate::sounds::boss_stops(&mut system.mixer);
                    crate::knuckle::sound(system, &["Stacker:Vanish"]);
                    for &one in [him].iter().chain(hats) {
                        crate::odyssey::emit(system, page, one, "Explosion");
                        crate::odyssey::put_away(system, one);
                    }
                    for pole in self.pole.clone() {
                        crate::odyssey::bring_back(system, pole);
                    }
                    log::info!("bosses: Topper is beaten");
                    self.goes(Does::Beaten);
                }
            }
            Does::Sleeps | Does::Beaten => {}
        }
    }

    /// on his bare head
    fn stomp(&mut self, system: &mut System, page: u32, him: u32, block: u32, mario: V, falls: f32) {
        if !matches!(self.does, Does::Startles | Does::Runs) || falls >= 0.0 || near(mario, self.at) > 130.0 || !(60.0..230.0).contains(&(mario[1] - self.at[1])) {
            return;
        }
        system.memory.write32(block + 0x28, 30.0f32.to_bits());
        crate::odyssey::emit(system, page, him, "Hit");
        crate::knuckle::sound(system, &["Stacker:Stomped"]);
        self.hits += 1;
        self.goes(if self.hits >= HITS { Does::Ends } else { Does::Hurt });
    }

    /// Cappy takes the lowest one that isn't his last off, the others come down
    fn hits_hat(&mut self, system: &mut System, page: u32, hats: &[u32]) {
        if self.struck > 0 || !matches!(self.does, Does::Walks | Does::Signs | Does::Recovers | Does::Settles) {
            return;
        }
        let Some(cappy) = system.odyssey.cappy_at(system) else { return };
        if near(cappy, self.at) > 170.0 || !(-40.0..260.0 + STEP * self.worn() as f32).contains(&(cappy[1] - self.at[1])) {
            return;
        }
        let Some(first) = self.hats.iter().position(|hat| *hat == Hat::Worn(0)) else { return };
        for hat in &mut self.hats {
            if let Hat::Worn(at) = hat {
                *at = at.saturating_sub(1);
            }
        }
        let away = (self.at[0] - cappy[0]).atan2(self.at[2] - cappy[2]) + first as f32 * 0.9;
        let to = [self.at[0] + away.sin() * 420.0, MIDDLE[1], self.at[2] + away.cos() * 420.0];
        self.hats[first] = Hat::Flies(0, to);
        self.struck = 24;
        crate::odyssey::emit(system, page, hats[first], "Hit");
        crate::knuckle::sound(system, &["StackerCap:TakeOff", "Stacker:HitBound", "Stacker:VHatHit"]);
        log::debug!("bosses: a hat is off, {} left", self.worn());
        if self.worn() == 0 {
            self.goes(Does::Startles);
        }
    }

    fn fly(&mut self, system: &mut System, page: u32, him: u32, hats: &[u32], mario: V) {
        self.spin += if self.does == Does::Swarms { 0.34 } else { 0.0 };
        let front = (self.faces.sin(), self.faces.cos());
        // his head goes along w/ what he does
        let head = system.alive.cap(him, front).unwrap_or([0.0, 170.0, 0.0]);
        let (lean, count) = ([head[0] * 0.9, head[2] * 0.9], self.stack() as f32);
        for (i, &one) in hats.iter().enumerate() {
            let mut turned = self.faces;
            match self.hats[i] {
                Hat::Away => continue,
                Hat::Worn(up) => {
                    let up = up as f32;
                    let to = [self.at[0] + head[0] + lean[0] * up * 0.35, self.at[1] + head[1] + STEP * up, self.at[2] + head[2] + lean[1] * up * 0.35];
                    // the higher the later
                    let by = if near(self.places[i], to) > 400.0 { 0.12 } else { 1.0 / (1.0 + up * 0.35) };
                    self.places[i] = [0, 1, 2].map(|k| self.places[i][k] + (to[k] - self.places[i][k]) * by);
                }
                Hat::Flies(age, to) => {
                    let part = (age as f32 / 40.0).min(1.0);
                    let from = self.places[i];
                    let by = 1.0 / (41.0 - age.min(40) as f32);
                    self.places[i] = [from[0] + (to[0] - from[0]) * by, from[1] + (to[1] - from[1]) * by + (1.0 - part) * 14.0 * by.min(0.5) * 10.0, from[2] + (to[2] - from[2]) * by];
                    turned += part * 14.0;
                    self.hats[i] = if age >= 40 { Hat::Lies } else { Hat::Flies(age + 1, to) };
                    if age == 40 {
                        self.places[i] = to;
                        crate::odyssey::emit(system, page, one, "Land");
                        crate::knuckle::sound(system, &["StackerCap:Land"]);
                    }
                }
                Hat::Lies => turned = i as f32,
                Hat::Spins => {
                    // he is in the first one, the others go out and in again, all around him
                    let far = if i == 0 { 0.0 } else { 1.0 } * (170.0 + 330.0 * (self.age as f32 / FLIES as f32 * std::f32::consts::TAU * (1.0 + self.hits as f32 * 0.5)).sin().abs());
                    let angle = self.age as f32 * (0.026 + 0.006 * self.hits as f32) + i as f32 * std::f32::consts::TAU / (count - 1.0);
                    let to = [self.at[0] + angle.sin() * far, MIDDLE[1] + 12.0, self.at[2] + angle.cos() * far];
                    self.places[i] = [0, 1, 2].map(|k| self.places[i][k] + (to[k] - self.places[i][k]) * 0.2);
                    turned = self.spin;
                    if self.age > 24 && near(self.places[i], mario) < 105.0 && (-40.0..70.0).contains(&(mario[1] - self.places[i][1])) {
                        self.hurts(system);
                    }
                }
            }
            crate::odyssey::move_to(system, one, self.places[i]);
            if let Some(pose) = pointer(system, one + 0x14) {
                crate::capture::face(system, pose, turned);
            }
        }
    }
}
