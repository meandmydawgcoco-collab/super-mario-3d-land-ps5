//! Madame Broode from Super Mario Odyssey where Pom Pom waits otherwise, made from the player's own files, in a fight of her own:
//! she hops after Mario and shakes the ground, then throws her Chain Chomp. That one lies there dizzy at the end of its chain,
//! Cappy gets it, and Mario pulls it back and lets it dash into her. From the second round on it wears a cap that has to come off
//! first, and in the last one she swings it all around herself.
use zakuro_cpu::Bus;

use crate::knuckle::{near, sound, switch, LANDS};
use crate::odyssey::pointer;
use crate::solid::V;
use crate::System;

/// her, her Chain Chomp, its cap, and the links of the chain
pub(crate) const NAMES: [&str; 6] = ["BroodeLady", "BroodeChomp", "BroodeCap", "BroodeLinkA", "BroodeLinkB", "BroodeLinkC"];
const LADY: usize = 0;
const CHOMP: usize = 1;
const CAP: usize = 2;
const LINK: usize = 3;

/// frames of a hop: she gets ready, is in the air, and stands there after it
const READY: u32 = 20;
const AIR: u32 = 38;
const STANDS: u32 = 26;
/// how far the ground shakes
const SHAKES: f32 = 340.0;
/// the throw: she aims, it flies, it lies there
const AIMS: u32 = 74;
const FLIES: u32 = 24;
const LIES: u32 = 260;
/// once and a half around her
const SWEEPS: u32 = 126;
const REELS: u32 = 140;
const HITS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Does {
    #[default]
    Sleeps,
    Comes,
    /// how many hops there are after this one
    Hops(u32),
    Aims,
    Throws,
    Sweeps,
    /// it's dizzy
    Lies,
    /// Mario is in it
    Held,
    Reels,
    Ends,
    Beaten,
}

#[derive(Default)]
pub struct Broode {
    who: Option<[u32; 6]>,
    look: u32,
    does: Does,
    age: u32,
    hits: usize,
    middle: V,
    at: [V; 6],
    faces: f32,
    chomp_faces: f32,
    /// where a hop or a throw goes from and to
    way: [V; 2],
    /// it wears its cap, it went up in smoke, it has thrown her once
    capped: bool,
    gone: bool,
    swept: bool,
    calm: u32,
    /// how much lower the ground is around the platform in the middle
    step: f32,
    off: Vec<(u32, u32)>,
    turns: bool,
}

/// what she and it sound like in Odyssey, by what she does and the frame of it
fn cues(does: Does, age: u32) -> &'static [&'static str] {
    match (does, age) {
        (Does::Comes, 1) => &["Breeda:VDemoBattleStart2ndZoom"],
        (Does::Comes, 60) => &["Breeda:VDemoBattleStart1stLaugh"],
        (Does::Hops(_), 2) => &["Breeda:SlapSign"],
        (Does::Hops(_), 8) => &["Breeda:VSlapSign"],
        (Does::Aims | Does::Sweeps, 4) => &["Breeda:CatchWanwan"],
        (Does::Aims, 10) => &["Breeda:ThrowWanwanSign", "Breeda:VThrowWanwanSign"],
        (Does::Sweeps, 10) => &["BreedaWanwan:SpinAttack", "BreedaWanwan:SpinAttack2", "Breeda:VSlapAngry"],
        (Does::Throws, 1) => &["Breeda:ThrowWanwan", "BreedaWanwan:VBark", "BreedaWanwan:ChainRattleBase"],
        (Does::Throws, 7) => &["Breeda:VThrowWanwan"],
        (Does::Lies, 1) => &["BreedaWanwan:AttackEnd", "BreedaWanwan:Chain", "BreedaWanwan:ChainSub"],
        (Does::Lies, 12) => &["BreedaWanwan:SwoonLoop"],
        (Does::Held, 1) => &["Breeda:VPanicStart"],
        (Does::Held, 30) => &["Breeda:VPanicPull_loop"],
        (Does::Reels, 1) => &["Breeda:Damage"],
        (Does::Reels, 3) => &["Breeda:VDamage"],
        (Does::Reels, 46) => &["Breeda:VDamage2"],
        (Does::Reels, 136) => &["Breeda:VDamageRecover"],
        (Does::Ends, 1) => &["Breeda:Damage", "Breeda:VDemoBattleEnd00DamageLast"],
        (Does::Ends, 80) => &["Breeda:VDemoBattleEnd01Writhe"],
        (Does::Beaten, 0) => &["Breeda:VDemoBattleEnd03Dead", "BreedaWanwan:DemoBattleEndExplosion"],
        _ => &[],
    }
}

impl Broode {
    /// can Cappy take this one now?
    pub(crate) fn open(&self, actor: u32) -> bool {
        self.who.is_some_and(|who| who[CHOMP] == actor) && (self.does == Does::Held || self.does == Does::Lies && !self.capped)
    }

    /// that way, or to her if it isn't far off
    pub(crate) fn aims(&self, from: V, front: [f32; 2]) -> [f32; 2] {
        let far = near(from, self.at[LADY]).max(1.0);
        let to = [(self.at[LADY][0] - from[0]) / far, (self.at[LADY][2] - from[2]) / far];
        if to[0] * front[0] + to[1] * front[1] > 0.6 { to } else { front }
    }

    /// what the chain hangs on
    pub(crate) fn stake(&self) -> V {
        self.at[LADY]
    }

    /// for tests, a player who knows how it goes: where to push the stick, and the buttons (jump, throw)
    pub fn player(&self, system: &mut System) -> Option<([f32; 2], bool, bool)> {
        if self.does == Does::Beaten {
            // and off he goes, round in circles
            let angle = self.look as f32 * 0.03;
            return Some(([angle.sin(), angle.cos()], self.look % 90 < 8, false));
        }
        self.who.filter(|_| !matches!(self.does, Does::Sleeps | Does::Comes))?;
        let (block, _, _) = crate::odyssey::player(system)?;
        let me = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(block + k)));
        let to = |at: V| {
            let far = near(at, me).max(1.0);
            ([(at[0] - me[0]) / far, (at[2] - me[2]) / far], far)
        };
        let still = [0.0, 0.0];
        let beat = self.look % 40;
        let ([x, z], far) = to(self.at[LADY]);
        Some(match self.does {
            // up in the air when she comes down
            Does::Hops(_) => (if far < 300.0 { [-x, -z] } else { still }, (READY + AIR - 14..READY + AIR + 6).contains(&self.age), false),
            Does::Sweeps => (still, (0..2).any(|_| near(self.at[CHOMP], me) < 330.0), false),
            // out of the line
            Does::Aims | Does::Throws => ([-z, x], false, false),
            Does::Lies => {
                let (way, far) = to(self.at[CHOMP]);
                if far > 420.0 || beat < 3 { (way, false, false) } else { (still, false, beat == 6 || beat == 7) }
            }
            // away from her, and let go
            Does::Held => match self.age % 90 {
                0..=11 => ([x, z], false, false),
                20..=22 => ([x, z], false, true),
                _ => (still, false, false),
            },
            _ => (still, false, false),
        })
    }

    fn goes(&mut self, does: Does) {
        log::debug!("bosses: Broode {does:?} after {} frames, {} hits, {:.0} lower", self.age, self.hits, self.step);
        (self.does, self.age, self.turns) = (does, 0, true);
    }

    fn drift(&mut self, part: usize, to: V, by: f32) {
        self.at[part] = [0, 1, 2].map(|k| self.at[part][k] + (to[k] - self.at[part][k]) * by);
    }

    /// that place, but in her room
    fn inside(&self, at: V, most: f32) -> V {
        [self.middle[0] + (at[0] - self.middle[0]).clamp(-most, most), at[1], self.middle[2] + (at[2] - self.middle[2]).clamp(-most, most)]
    }

    pub(crate) fn frame(&mut self, system: &mut System) {
        let Some((block, _, _)) = crate::odyssey::player(system) else {
            self.leaves(system);
            return;
        };
        self.look += 1;
        let Some(who) = self.who else {
            if self.look % 30 == 1 && system.odyssey.real.is_some() {
                self.find(system);
            }
            return;
        };
        if self.does == Does::Beaten {
            return;
        }
        let page = system.odyssey.at_page();
        if system.memory.mapping_at(who[0]).is_none() || page == 0 {
            self.leaves(system);
            return;
        }
        let mario = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(block + k)));
        if self.does == Does::Sleeps {
            // out of sight till Mario is in the room
            let m = self.middle;
            if self.age == 0 {
                self.age = 1;
                for one in who {
                    crate::capture::still(system, page, one, &mut self.off);
                    crate::odyssey::put_away(system, one);
                }
            } else if near(mario, m) < 1000.0 && (-60.0..700.0).contains(&(mario[1] - m[1])) {
                for one in who {
                    crate::odyssey::bring_back(system, one);
                    crate::capture::still(system, page, one, &mut self.off);
                }
                crate::odyssey::put_away(system, who[CAP]);
                self.at = [[m[0], m[1] + 1000.0, m[2]]; 6];
                self.goes(Does::Comes);
            }
            return;
        }
        self.age += 1;
        self.calm = self.calm.saturating_sub(1);
        if near(mario, self.middle) > 400.0 && (-70.0..0.0).contains(&(mario[1] - self.middle[1])) {
            self.step = self.step.max(self.middle[1] - mario[1]);
        }
        sound(system, cues(self.does, self.age));
        self.step(system, page, who, mario);
        if std::mem::take(&mut self.turns) {
            crate::sounds::boss_stops(&mut system.mixer);
            sound(system, cues(self.does, 0));
        }
        self.chain();
        for (part, one) in who.into_iter().enumerate() {
            let theirs = part == CHOMP && (self.gone || self.does == Does::Held);
            if theirs || system.memory.read16(one + 0x54) != 0 {
                continue;
            }
            let mut at = self.at[part];
            if near(at, self.middle) > 370.0 && at[1] < self.middle[1] + 150.0 {
                at[1] -= self.step;
            }
            crate::odyssey::move_to(system, one, at);
            if let Some(pose) = pointer(system, one + 0x14) {
                let angle = match part {
                    LADY if matches!(self.does, Does::Reels) => self.faces + self.age as f32 * 0.2 * (1.0 - self.age as f32 / REELS as f32),
                    LADY => self.faces,
                    CHOMP | CAP => self.chomp_faces,
                    _ => self.look as f32 * 0.03 + part as f32,
                };
                crate::capture::face(system, pose, angle);
            }
        }
    }

    fn leaves(&mut self, system: &mut System) {
        if self.who.is_some() {
            crate::sounds::boss_stops(&mut system.mixer);
            *self = Broode::default();
        }
    }

    fn find(&mut self, system: &mut System) {
        let mut who = [0; 6];
        for actor in crate::pipes::actors(system) {
            let name = system.memory.read32(actor + 0x10);
            if system.memory.mapping_at(name).is_some() {
                let name = system.memory.read_cstring(name, 24);
                if let Some(which) = NAMES.iter().position(|own| *own == name) {
                    who[which] = actor;
                }
            }
        }
        if who.contains(&0) {
            return;
        }
        self.middle = crate::pipes::place(system, who[LADY]).unwrap_or_default();
        self.middle[1] = f32::from_bits(system.memory.read32(who[LADY] + LANDS + 4));
        log::info!("bosses: Madame Broode waits at {:.0?}", self.middle);
        self.who = Some(who);
    }

    /// the links between her hand and it
    fn chain(&mut self) {
        let hand = self.hand();
        for i in 0..3 {
            let part = (i + 1) as f32 / 4.0;
            let sag = (part * std::f32::consts::PI).sin() * 50.0;
            let to = self.at[CHOMP];
            self.at[LINK + i] = [hand[0] + (to[0] - hand[0]) * part, (hand[1] + (to[1] + 60.0 - hand[1]) * part - sag).max(self.middle[1]), hand[2] + (to[2] - hand[2]) * part];
        }
        self.at[CAP] = [self.at[CHOMP][0], self.at[CHOMP][1] + 190.0, self.at[CHOMP][2]];
    }

    fn hand(&self) -> V {
        let (sin, cos) = self.faces.sin_cos();
        [self.at[LADY][0] + cos * 170.0 + sin * 90.0, self.at[LADY][1] + 130.0, self.at[LADY][2] - sin * 170.0 + cos * 90.0]
    }

    /// it touched him, or the ground did
    fn hurts(&mut self, system: &mut System) {
        if self.calm == 0 {
            system.odyssey.struck();
            self.calm = 130;
        }
    }

    fn turn(&mut self, to: V, most: f32) {
        let want = (to[0] - self.at[LADY][0]).atan2(to[2] - self.at[LADY][2]);
        let by = (want - self.faces + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        self.faces += by.clamp(-most, most);
    }

    fn step(&mut self, system: &mut System, page: u32, who: [u32; 6], mario: V) {
        let floor = self.middle[1];
        let (sin, cos) = self.faces.sin_cos();
        let beside = [self.at[LADY][0] + cos * 300.0, floor, self.at[LADY][2] - sin * 300.0];
        let low = mario[1] < floor + 260.0;
        // nobody walks through her
        if !matches!(self.does, Does::Comes | Does::Reels | Does::Ends | Does::Held) && low && self.at[LADY][1] < floor + 120.0 && near(self.at[LADY], mario) < 165.0 {
            self.hurts(system);
        }
        match self.does {
            Does::Comes => {
                if self.age == 1 {
                    switch(system, 7);
                }
                let fall = (self.age as f32 / 40.0).min(1.0);
                self.at[LADY] = [self.middle[0], floor + 1000.0 * (1.0 - fall * fall), self.middle[2] - 220.0];
                self.at[CHOMP] = [self.at[LADY][0] + 300.0, self.at[LADY][1], self.at[LADY][2]];
                if self.age == 40 {
                    self.lands(system, page, who);
                }
                if self.age > 130 {
                    self.hop(1, mario);
                }
            }
            Does::Hops(left) => {
                self.turn(mario, 0.06);
                self.bring(system, page, who);
                let there = |age: u32| (age.saturating_sub(READY) as f32 / AIR as f32).min(1.0);
                let (part, [from, to]) = (there(self.age), self.way);
                self.at[LADY] = [from[0] + (to[0] - from[0]) * part, floor + (part * std::f32::consts::PI).sin().max(0.0) * 270.0, from[2] + (to[2] - from[2]) * part];
                // it hops along behind
                self.drift(CHOMP, [beside[0], floor + (self.look as f32 * 0.16).sin().abs() * 60.0, beside[2]], 0.12);
                self.chomp_faces = self.faces;
                if self.age == READY + AIR {
                    self.at[LADY][1] = floor;
                    self.lands(system, page, who);
                    if near(self.at[LADY], mario) < SHAKES && mario[1] < floor + 25.0 {
                        self.hurts(system);
                    }
                }
                if self.age > READY + AIR + STANDS {
                    match left {
                        0 if self.hits == 2 && !std::mem::take(&mut self.swept) => {
                            self.swept = true;
                            self.goes(Does::Sweeps);
                        }
                        0 => {
                            self.swept = false;
                            self.goes(Does::Aims);
                        }
                        left => self.hop(left - 1, mario),
                    }
                }
            }
            Does::Aims => {
                // she swings it over her head, and in the end holds still
                if self.age < AIMS - 18 {
                    self.turn(mario, 0.08);
                }
                self.capped = self.hits > 0;
                if self.capped && self.age == 2 {
                    crate::odyssey::bring_back(system, who[CAP]);
                    crate::capture::still(system, page, who[CAP], &mut self.off);
                }
                let round = self.age as f32 * 0.2;
                let far = 200.0;
                let to = if self.age < AIMS - 18 {
                    [self.at[LADY][0] + round.sin() * far, floor + 330.0, self.at[LADY][2] + round.cos() * far]
                } else {
                    [self.at[LADY][0] - sin * 240.0, floor + 200.0, self.at[LADY][2] - cos * 240.0]
                };
                self.drift(CHOMP, to, 0.25);
                self.chomp_faces = self.faces;
                if self.age > AIMS {
                    let end = self.inside([self.at[LADY][0] + sin * 640.0, floor, self.at[LADY][2] + cos * 640.0], 560.0);
                    self.way = [self.at[CHOMP], end];
                    self.goes(Does::Throws);
                }
            }
            Does::Throws => {
                let part = self.age as f32 / FLIES as f32;
                let [from, to] = self.way;
                self.at[CHOMP] = [from[0] + (to[0] - from[0]) * part, floor + 200.0 * (1.0 - part).powi(2), from[2] + (to[2] - from[2]) * part];
                if low && near(self.at[CHOMP], mario) < 150.0 {
                    self.hurts(system);
                }
                if self.age >= FLIES {
                    crate::odyssey::emit(system, page, who[CHOMP], "Land");
                    self.goes(Does::Lies);
                }
            }
            Does::Sweeps => {
                // faster and faster, right above the ground
                let round = self.faces + (self.age as f32 / SWEEPS as f32).powf(1.4) * 3.0 * std::f32::consts::PI;
                let far = 170.0 + 260.0 * (self.age as f32 / 30.0).min(1.0);
                self.at[CHOMP] = self.inside([self.at[LADY][0] + round.sin() * far, floor, self.at[LADY][2] + round.cos() * far], 640.0);
                self.chomp_faces = round + std::f32::consts::FRAC_PI_2;
                if mario[1] < floor + 120.0 && near(self.at[CHOMP], mario) < 140.0 && self.age > 12 {
                    self.hurts(system);
                }
                if self.age > SWEEPS {
                    self.goes(Does::Aims);
                }
            }
            Does::Lies => {
                self.turn(self.at[CHOMP], 0.02);
                self.chomp_faces += (self.age as f32 * 0.12).sin() * 0.02;
                if self.capped {
                    if let Some(cappy) = system.odyssey.cappy_at(system) {
                        if near(cappy, self.at[CHOMP]) < 190.0 && (-60.0..330.0).contains(&(cappy[1] - floor)) {
                            self.capped = false;
                            crate::odyssey::emit(system, page, who[CAP], "Hit");
                            crate::odyssey::put_away(system, who[CAP]);
                            sound(system, &["BreedaWanwan:HitDull"]);
                            // long enough for another throw
                            self.age = self.age.min(LIES - 170);
                            log::debug!("bosses: its cap is off");
                        }
                    }
                }
                if system.odyssey.has(who[CHOMP]) {
                    self.goes(Does::Held);
                } else if self.age > LIES {
                    if self.capped {
                        crate::odyssey::put_away(system, who[CAP]);
                    }
                    self.hop(1 + self.hits as u32, mario);
                }
            }
            Does::Held => {
                // she tugs at the chain
                if self.age % 4 == 0 {
                    log::trace!("bosses: held at {:.0?}, she's at {:.0?}, {} {}", self.at[CHOMP], self.at[LADY], system.odyssey.dashes(), self.age % 90);
                }
                self.at[CHOMP] = crate::pipes::place(system, who[CHOMP]).unwrap_or(self.at[CHOMP]);
                self.turn(self.at[CHOMP], 0.05);
                let side = (self.age as f32 * (0.03 + 0.012 * self.hits as f32)).sin() * 4.5 * (1.0 + self.hits as f32 * 0.5);
                let to = self.inside([self.at[LADY][0] + cos * side, floor, self.at[LADY][2] - sin * side], 420.0);
                self.at[LADY] = to;
                if !system.odyssey.has(who[CHOMP]) {
                    self.gone = system.memory.read16(who[CHOMP] + 0x54) != 0;
                    self.hop(1, mario);
                } else if near(self.at[CHOMP], self.at[LADY]) < 270.0 && system.odyssey.dashes() {
                    self.hits += 1;
                    self.gone = true;
                    system.odyssey.bang();
                    crate::odyssey::emit(system, page, who[LADY], "Explosion");
                    self.goes(if self.hits >= HITS { Does::Ends } else { Does::Reels });
                }
            }
            Does::Reels => {
                let away = self.way_out();
                let speed = 8.0 * (1.0 - self.age as f32 / REELS as f32);
                self.at[LADY] = self.inside([self.at[LADY][0] + away[0] * speed, floor, self.at[LADY][2] + away[2] * speed], 420.0);
                if self.age > REELS {
                    self.hop(self.hits as u32, mario);
                }
            }
            Does::Ends => {
                self.faces += 0.04 + self.age as f32 * 0.002;
                self.at[LADY][0] += (self.age as f32 * 2.3).sin() * 8.0;
                if self.age % 24 == 1 {
                    crate::odyssey::emit(system, page, who[LADY], "Explosion");
                }
                if self.age > 150 {
                    for one in who {
                        crate::odyssey::emit(system, page, one, "Explosion");
                        crate::odyssey::put_away(system, one);
                    }
                    switch(system, 27);
                    log::info!("bosses: Madame Broode is beaten");
                    self.goes(Does::Beaten);
                }
            }
            Does::Sleeps | Does::Beaten => {}
        }
    }

    /// from the chomp that hit her to her
    fn way_out(&self) -> V {
        let (from, to) = (self.at[CHOMP], self.at[LADY]);
        let far = near(from, to).max(1.0);
        [(to[0] - from[0]) / far, 0.0, (to[2] - from[2]) / far]
    }

    fn hop(&mut self, left: u32, mario: V) {
        let from = self.at[LADY];
        let far = near(from, mario).max(1.0);
        let step = far.min(360.0) / far;
        let to = self.inside([from[0] + (mario[0] - from[0]) * step, from[1], from[2] + (mario[2] - from[2]) * step], 430.0);
        self.way = [from, to];
        self.goes(Does::Hops(left));
    }

    fn lands(&mut self, system: &mut System, page: u32, who: [u32; 6]) {
        crate::odyssey::emit(system, page, who[LADY], "Land");
        sound(system, &["Breeda:DemoBattleEndFoot1", "BreedaWanwan:EmLandM"]);
    }

    /// a chomp that went up in smoke comes back
    fn bring(&mut self, system: &mut System, page: u32, who: [u32; 6]) {
        if std::mem::take(&mut self.gone) {
            self.at[CHOMP] = [self.at[LADY][0], self.middle[1] + 500.0, self.at[LADY][2]];
            crate::odyssey::move_to(system, who[CHOMP], self.at[CHOMP]);
            crate::odyssey::bring_back(system, who[CHOMP]);
            crate::capture::still(system, page, who[CHOMP], &mut self.off);
        }
    }
}
