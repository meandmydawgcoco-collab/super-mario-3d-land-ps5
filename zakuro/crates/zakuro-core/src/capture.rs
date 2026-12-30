//! Capturing in Super Mario 3D Land, like in Super Mario Odyssey: Cappy lands on a creature's head and Mario is it. The game's
//! own creature stays what's seen, w/ its own animations. It thinks nothing meanwhile and goes where Mario goes, who walks and
//! jumps under it unseen. Crouching lets go of it.
use crate::odyssey::pointer;
use crate::System;
use zakuro_cpu::Bus;

type V = [f32; 3];

/// how one gets about
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Way {
    Walks,
    /// flaps up while the button is held, and falls slowly
    Flaps,
    /// always straight on, steered w/ the stick, until it hits something or its time is up
    Shoots,
    /// anywhere in the water
    Swims,
    /// gets about in hops, and throws what it has
    Hops,
    /// on a chain: pulls back and dashes
    Lunges,
    /// through lava, and out of it in leaps
    Leaps,
}

/// one kind of creature: its class in the game, what its animations are called and how it gets about
#[derive(Debug, PartialEq)]
pub struct Kind {
    pub class: u32,
    pub name: &'static str,
    /// where a cap sits over its feet, and how high it stands: one on another's head is that far up
    pub head: f32,
    pub high: f32,
    /// the fastest it goes over the ground
    pub pace: f32,
    pub way: Way,
    wait: &'static str,
    walk: &'static str,
    run: &'static str,
    rise: &'static str,
    fall: &'static str,
    land: &'static str,
}

const KINDS: [Kind; 14] = [
    Kind { class: 0x003D_2CE8, name: "Goomba", head: 124.0, high: 100.0, pace: 15.0, way: Way::Walks, wait: "Wait", walk: "Walk", run: "Run", rise: "JumpStart", fall: "FallLoop", land: "Land" },
    Kind { class: 0x003C_49E0, name: "Tail Goomba", head: 124.0, high: 100.0, pace: 15.0, way: Way::Walks, wait: "Walk", walk: "Walk", run: "Walk", rise: "Jump", fall: "JumpWait", land: "Land" },
    Kind { class: BIG, name: "Giant Tail Goomba", head: 365.0, high: 0.0, pace: 15.0, way: Way::Walks, wait: "Walk", walk: "Walk", run: "Walk", rise: "Jump", fall: "JumpWait", land: "Land" },
    Kind { class: 0x003C_4D50, name: "Paragoomba", head: 134.0, high: 100.0, pace: 15.0, way: Way::Flaps, wait: "Fly", walk: "Fly", run: "Fly", rise: "Fly", fall: "Fly", land: "Fly" },
    Kind { class: 0x003D_2C4C, name: "Bullet Bill", head: 110.0, high: 0.0, pace: 24.0, way: Way::Shoots, wait: "Wait", walk: "Wait", run: "Wait", rise: "Wait", fall: "Wait", land: "Wait" },
    Kind { class: 0x003C_4944, name: "Tail Bullet Bill", head: 110.0, high: 0.0, pace: 24.0, way: Way::Shoots, wait: "Wait", walk: "Wait", run: "Wait", rise: "Wait", fall: "Wait", land: "Wait" },
    Kind { class: 0x003C_71C8, name: "Banzai Bill", head: 235.0, high: 0.0, pace: 22.0, way: Way::Shoots, wait: "Wait", walk: "Wait", run: "Wait", rise: "Wait", fall: "Wait", land: "Wait" },
    Kind { class: 0x003D_4200, name: "Cheep Cheep", head: 132.0, high: 0.0, pace: 20.0, way: Way::Swims, wait: "SwimWait", walk: "SwimWait", run: "SwimWait", rise: "SwimWait", fall: "SwimWait", land: "SwimWait" },
    Kind { class: 0x003C_C998, name: "Cheep Cheep", head: 132.0, high: 0.0, pace: 20.0, way: Way::Swims, wait: "SwimWait", walk: "SwimWait", run: "SwimWait", rise: "SwimWait", fall: "SwimWait", land: "SwimWait" },
    Kind { class: 0x003C_FD1C, name: "Cheep Cheep", head: 132.0, high: 0.0, pace: 20.0, way: Way::Swims, wait: "SwimWait", walk: "SwimWait", run: "SwimWait", rise: "SwimWait", fall: "SwimWait", land: "SwimWait" },
    Kind { class: 0x003C_47D0, name: "Hammer Bro", head: 215.0, high: 0.0, pace: 13.0, way: Way::Hops, wait: "Wait", walk: "Wait", run: "Wait", rise: "JumpStart", fall: "Jump", land: "JumpEnd" },
    Kind { class: 0x003C_7BA8, name: "Boomerang Bro", head: 215.0, high: 0.0, pace: 13.0, way: Way::Hops, wait: "Wait", walk: "Wait", run: "Wait", rise: "JumpStart", fall: "Jump", land: "JumpEnd" },
    Kind { class: 0x003D_3148, name: "Chain Chomp", head: 118.0, high: 0.0, pace: 8.0, way: Way::Lunges, wait: "Wait", walk: "Wait", run: "Wait", rise: "Wait", fall: "Wait", land: "Wait" },
    Kind { class: 0x003D_27E4, name: "Lava Bubble", head: 105.0, high: 0.0, pace: 15.0, way: Way::Leaps, wait: "WaitUp", walk: "WaitUp", run: "WaitUp", rise: "WaitUp", fall: "WaitDown", land: "WaitUp" },
];

/// what a chain is made of, how far it lets a Chain Chomp go, and where in it that is what it's tied to
const LINK: u32 = 0x003C_B48C;
pub const CHAIN: f32 = 620.0;
const STAKE: u32 = 0x6C;
/// steps it pulls back, and the dash after that, and until the next one
pub const PULLS: u32 = 14;
pub const DASHES: u32 = 32;
const RESTS: u32 = 46;
/// where a Lava Bubble came from, and how far over that it swims
const LAVA: u32 = 0x74;
const FLOATS: f32 = 90.0;

/// what those that hop throw: their classes, from each to whose it is, and where Mario was when it was thrown
const WEAPONS: [u32; 2] = [0x003C_BBE4, 0x003D_019C];
const WHOSE: u32 = 0x64;
const AIMED: u32 = 0x84;
/// in the table of a weapon's functions: into the hand, and thrown
const TAKES: u32 = 3 * 4;
const THROWS: u32 = 25 * 4;
/// the game's own messages for being hit by Mario's boomerang, from sensor to sensor: for what falls over, and for blocks and the like
const HITS: [u32; 2] = [0x001E_6690, 0x001E_7258];
/// steps from one throw to the next, and until it leaves the hand
const PAUSE: u32 = 26;
const SWING: u32 = 7;
/// how fast a boomerang flies, and what one does that's in the hand again
const QUICK: f32 = 24.0;
const HELD: [u32; 2] = [0x003F_2FEC, 0x003F_2F88];
/// Mario himself, his body and hands, shadows and Cappy: none to hit
const NONE_TO_HIT: [u32; 6] = [0x003C_6828, 0x003C_6A14, 0x003D_64F8, 0x003D_6C48, 0x003C_C900, 0x003C_B000];

/// the giant one is no class of its own: the level calls it KuriboTailBig, a Tail Goomba w/ another model
const BIG: u32 = 1;
const TAILED: u32 = 0x003C_49E0;
const CALLED: u32 = 0x10;

/// for tests
pub fn can(system: &mut System, actor: u32) -> bool {
    kind_of(system, actor).is_some()
}

/// which one this is
fn kind_of(system: &mut System, actor: u32) -> Option<usize> {
    let mut class = system.memory.read32(actor);
    if class == TAILED {
        let name = system.memory.read32(actor + CALLED);
        if system.memory.mapping_at(name + 13).is_some() && *b"Big" == [10, 11, 12].map(|i| system.memory.read8(name + i)) {
            class = BIG;
        }
    }
    KINDS.iter().position(|kind| kind.class == class)
}

/// the game's own: what one does next, an animation and standing still
const DOES: u32 = 0x0028_0610;
const PLAY: u32 = 0x0027_F244;
const STOP: u32 = 0x0027_A000;
/// an empty function of the game's: what a captured one does by itself
const NOTHING: u32 = 0x0033_6F6C;
/// where the page has that
const IDLE: u32 = 0xD00;
/// from the creature to what it's doing
const NERVES: u32 = 0x2C;

/// how near Cappy has to come
const REACH: f32 = 150.0;
/// from here on it doesn't feel him: he'd knock it over
const COMES: f32 = 420.0;
/// knocked over or trodden on, that's none to be
const GONE: [u32; 3] = [0x003F_21E8, 0x003F_21E4, 0x003F_21D4];
/// steps Mario takes to get in, and those after letting go in which it doesn't hurt him
pub const DIVES: u32 = 9;
const DAZED: u32 = 45;
/// how far round one that shoots turns in a step, and the steps it flies
const TURN: f32 = 0.075;
const BURNS: u32 = 300;

#[derive(Debug, Clone, Copy)]
struct One {
    actor: u32,
    /// what it was doing
    did: u32,
    shown: &'static str,
}

#[derive(Debug, Clone, Default)]
pub struct Capture {
    kind: usize,
    /// from the bottom up, the one w/ the cap is the last
    all: Vec<One>,
    pub steps: u32,
    pub from: V,
    landed: u32,
    /// where one that shoots looks, how high it is, and where it was; how one that swims moves
    front: (f32, f32),
    pub level: f32,
    was: V,
    stuck: u32,
    pub glide: V,
    /// their sensors
    off: Vec<(u32, u32)>,
    /// the parts of Mario that are out of sight
    pub hidden: Vec<u32>,
    /// let go of: steps left until it's itself again
    dazed: Vec<(One, u32)>,
    /// what it throws, which of them are on their way and for how long, and whom they've hit
    weapons: Vec<u32>,
    thrown: Vec<(u32, u32)>,
    struck: Vec<u32>,
    hand: Option<u32>,
    swung: u32,
    /// a Chain Chomp's: what it's tied to, the links between, steps since it began to pull
    pub stake: V,
    links: Vec<u32>,
    pub dash: u32,
    /// a Lava Bubble's: steps on dry land
    pub ashore: u32,
}

impl Capture {
    pub fn on(&self) -> bool {
        !self.all.is_empty()
    }

    pub fn kind(&self) -> &'static Kind {
        &KINDS[self.kind]
    }

    pub fn dives(&self) -> bool {
        self.on() && self.steps < DIVES
    }

    /// how high over Mario's feet the cap is
    pub fn head(&self) -> f32 {
        self.kind().head + self.kind().high * (self.all.len().max(1) - 1) as f32
    }

    /// the creature Cappy is about to land on
    pub fn near(&mut self, system: &mut System, cappy: V, wet: bool) -> Option<(u32, V)> {
        let mut best: Option<(f32, u32, V)> = None;
        for actor in crate::pipes::actors(system) {
            if !kind_of(system, actor).is_some_and(|kind| KINDS[kind].way == Way::Swims || !wet) || system.memory.read16(actor + 0x54) != 0 || self.dazed.iter().any(|(one, _)| one.actor == actor) {
                continue;
            }
            let Some(at) = crate::pipes::place(system, actor) else { continue };
            let far = (at[0] - cappy[0]).hypot(at[2] - cappy[2]);
            // the brothers are tall, and in the air half of the time
            let tall = kind_of(system, actor).is_some_and(|kind| matches!(KINDS[kind].way, Way::Hops | Way::Leaps));
            let (middle, sees) = if tall { (100.0, 420.0) } else { (45.0, 200.0) };
            if far > COMES || (at[1] + middle - cappy[1]).abs() > sees || pointer(system, actor + NERVES).is_none_or(|nerves| GONE.contains(&now(system, nerves))) {
                continue;
            }
            if !self.off.iter().any(|(_, owner)| *owner == actor) {
                crate::odyssey::pass_through(system, &mut self.off, actor);
            }
            let wide = kind_of(system, actor).map_or(0.0, |kind| KINDS[kind].head * 0.5 - 60.0).max(0.0);
            if far < REACH + wide && (at[1] + middle - cappy[1]).abs() < 130.0 + wide && best.is_none_or(|(nearest, ..)| far < nearest) {
                best = Some((far, actor, at));
            }
        }
        best.map(|(_, actor, at)| (actor, at))
    }

    /// Cappy is back or gone: those he didn't get feel again
    pub fn leave(&mut self, system: &mut System) {
        let (mut its, others): (Vec<_>, Vec<_>) = std::mem::take(&mut self.off).into_iter().partition(|(_, owner)| !self.all.iter().chain(self.dazed.iter().map(|(one, _)| one)).any(|one| one.actor == *owner));
        self.off = others;
        crate::odyssey::let_feel(system, &mut its);
    }

    /// Cappy is on its head
    pub fn start(&mut self, system: &mut System, page: u32, actor: u32, mario: V) -> bool {
        let Some(kind) = kind_of(system, actor) else { return false };
        if page == 0 || system.memory.read32(NOTHING) != 0xE12F_FF1E || system.memory.read32(DOES) != 0xE92D_4010 {
            return false;
        }
        let Some(one) = self.hold(system, page, actor) else { return false };
        log::debug!("capture: a {}, it did {:06X}", KINDS[kind].name, one.did);
        (self.kind, self.steps, self.from, self.landed) = (kind, 0, mario, 99);
        let at = crate::pipes::place(system, actor).unwrap_or(mario);
        (self.level, self.was, self.stuck, self.glide) = (at[1], at, 0, [0.0; 3]);
        let away = (at[0] - mario[0], at[2] - mario[2]);
        let far = away.0.hypot(away.1).max(0.01);
        self.front = (away.0 / far, away.1 / far);
        self.all = vec![one];
        (self.thrown, self.struck, self.hand, self.swung) = (Vec::new(), Vec::new(), None, 99);
        let spot = |system: &mut System, at: u32| [0, 4, 8].map(|i| f32::from_bits(system.memory.read32(actor + at + i)));
        (self.dash, self.ashore, self.links) = (99, 0, Vec::new());
        match self.kind().way {
            Way::Lunges => {
                let stake = spot(system, STAKE);
                self.stake = stake;
                let away = |system: &mut System, one: u32| crate::pipes::place(system, one).map_or(f32::MAX, |to| (to[0] - stake[0]).hypot(to[2] - stake[2]));
                let mut links: Vec<_> = crate::pipes::actors(system).into_iter().filter_map(|one| (system.memory.read32(one) == LINK).then(|| (away(system, one), one))).filter(|(far, _)| *far < CHAIN + 100.0).collect();
                links.sort_by(|a, b| a.0.total_cmp(&b.0));
                links.truncate(5);
                self.links = links.into_iter().map(|(_, one)| one).collect();
            }
            Way::Leaps => self.level = spot(system, LAVA)[1] + FLOATS,
            _ => {}
        }
        self.weapons = crate::pipes::actors(system).into_iter().filter(|&own| WEAPONS.contains(&system.memory.read32(own)) && system.memory.read32(own + WHOSE) == actor).collect();
        for own in self.weapons.clone() {
            crate::odyssey::pass_through(system, &mut self.off, own);
        }
        true
    }

    /// it does nothing by itself from now on, and nobody feels it
    fn hold(&mut self, system: &mut System, page: u32, actor: u32) -> Option<One> {
        let nerves = pointer(system, actor + NERVES)?;
        let did = now(system, nerves);
        system.memory.write32(page + IDLE, page + IDLE + 8);
        system.memory.write32(page + IDLE + 8, NOTHING);
        system.memory.write32(page + IDLE + 12, NOTHING);
        call(system, DOES, &[actor, page + IDLE]);
        call(system, STOP, &[actor]);
        crate::odyssey::pass_through(system, &mut self.off, actor);
        Some(One { actor, did, shown: "" })
    }

    /// another one like it under his feet joins from below
    pub fn stack(&mut self, system: &mut System, page: u32, at: V, falls: bool) -> Option<V> {
        if !falls || self.kind().way != Way::Walks || self.kind().high == 0.0 || self.dives() || self.all.len() >= 10 {
            return None;
        }
        // any that walks will do, also one w/ a tail
        for actor in crate::pipes::actors(system) {
            if !kind_of(system, actor).is_some_and(|kind| KINDS[kind].way == Way::Walks && KINDS[kind].high > 0.0) || system.memory.read16(actor + 0x54) != 0 || self.all.iter().any(|one| one.actor == actor) {
                continue;
            }
            let Some(to) = crate::pipes::place(system, actor) else { continue };
            if (to[0] - at[0]).hypot(to[2] - at[2]) < 75.0 && (30.0..140.0).contains(&(at[1] - to[1])) {
                let one = self.hold(system, page, actor)?;
                self.all.insert(0, one);
                log::debug!("capture: {} on top of each other", self.all.len());
                return Some(to);
            }
        }
        None
    }

    /// turns a little at a time
    pub fn steer(&mut self, to: Option<(f32, f32)>) -> (f32, f32) {
        if let Some(to) = to {
            let now = self.front.0.atan2(self.front.1);
            let by = (to.0.atan2(to.1) - now + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            let now = now + by.clamp(-TURN, TURN);
            self.front = (now.sin(), now.cos());
        }
        self.front
    }

    /// up against something, or its time is over
    pub fn boom(&mut self, _: &mut System, at: V) -> bool {
        if !self.on() || self.dives() || self.kind().way != Way::Shoots {
            return false;
        }
        let far = (at[0] - self.was[0]).hypot(at[2] - self.was[2]);
        self.was = at;
        self.stuck = if self.steps > DIVES + 4 && far < self.kind().pace * 0.4 { self.stuck + 1 } else { 0 };
        self.stuck > 2 || self.steps > BURNS
    }

    pub fn explode(&mut self, system: &mut System, page: u32) {
        for one in std::mem::take(&mut self.all) {
            crate::odyssey::emit(system, page, one.actor, "Explosion");
            crate::odyssey::put_away(system, one.actor);
        }
    }

    /// they're gone w/o a bang
    pub fn vanish(&mut self, system: &mut System) {
        for one in std::mem::take(&mut self.all) {
            crate::odyssey::put_away(system, one.actor);
        }
    }

    /// its own kind takes him for one of them
    pub fn friends(&mut self, system: &mut System, at: V) {
        let (class, walks) = (self.kind().class, self.kind().way == Way::Walks);
        for actor in crate::pipes::actors(system) {
            let friend = system.memory.read32(actor) == class || walks && kind_of(system, actor).is_some_and(|kind| KINDS[kind].way == Way::Walks);
            if !friend || system.memory.read16(actor + 0x54) != 0 || self.off.iter().any(|(_, owner)| *owner == actor) {
                continue;
            }
            if crate::pipes::place(system, actor).is_some_and(|to| (to[0] - at[0]).hypot(to[2] - at[2]) < COMES) {
                crate::odyssey::pass_through(system, &mut self.off, actor);
            }
        }
    }

    /// they are where he is, and look like what he does
    pub fn step(&mut self, system: &mut System, page: u32, at: V, front: (f32, f32), speed: V, grounded: bool) {
        self.steps += 1;
        self.landed = if grounded { self.landed.saturating_add(1) } else { 0 };
        let fast = speed[0].hypot(speed[2]);
        let kind = self.kind();
        // each its own way: one w/ a tail has other animations
        let shows = |kind: &Kind| match () {
            _ if kind.way == Way::Hops && self.swung < SWING + 9 => "Attack",
            _ if kind.way == Way::Lunges && self.dash < PULLS => "AttackSign",
            _ if kind.way == Way::Lunges && self.dash < DASHES => "AttackLoop",
            _ if self.steps < DIVES + 8 => kind.rise,
            _ if !grounded && speed[1] > 4.0 => kind.rise,
            _ if !grounded => kind.fall,
            _ if self.landed < 6 && fast < 6.0 => kind.land,
            _ if fast < 1.0 => kind.wait,
            _ if fast < 9.0 => kind.walk,
            _ => kind.run,
        };
        let turned = front.0.atan2(front.1);
        for (i, one) in self.all.iter_mut().enumerate() {
            let Some(pose) = pointer(system, one.actor + 0x14) else { continue };
            // the game puts it there in its next step, w/ Mario already on
            let to = [at[0] + speed[0], at[1] + if grounded { 0.0 } else { speed[1] } + kind.high * i as f32, at[2] + speed[2]];
            for (k, v) in to.into_iter().enumerate() {
                system.memory.write32(pose + 4 + 4 * k as u32, v.to_bits());
            }
            face(system, pose, turned);
            call(system, STOP, &[one.actor]);
            let name = kind_of(system, one.actor).map_or(kind.wait, |own| shows(&KINDS[own]));
            if one.shown != name {
                one.shown = name;
                play(system, page, one.actor, name);
            }
        }
    }

    /// a Chain Chomp: the button makes it pull back and dash, `false` for as long as it goes its own pace
    pub fn lunges(&mut self, wants: bool) -> bool {
        self.dash = self.dash.saturating_add(1);
        if wants && self.dash >= RESTS {
            self.dash = 0;
            self.struck.clear();
        }
        self.dash < DASHES
    }

    /// its chain, and whom it runs into
    pub fn tied(&mut self, system: &mut System, at: V) {
        let Some(one) = self.all.first().copied().filter(|_| self.kind().way == Way::Lunges && !self.dives()) else { return };
        let (stake, count) = (self.stake, self.links.len() as f32);
        for (i, link) in self.links.clone().into_iter().enumerate() {
            let part = (i + 1) as f32 / (count + 1.0);
            if system.memory.mapping_at(link).is_none() || system.memory.read32(link) != LINK {
                continue;
            }
            let Some(pose) = pointer(system, link + 0x14) else { continue };
            for k in 0..3 {
                let v = stake[k] + (at[k] - stake[k]) * part + if k == 1 { 60.0 * part } else { 0.0 };
                system.memory.write32(pose + 4 + 4 * k as u32, v.to_bits());
            }
        }
        if (PULLS..DASHES + 4).contains(&self.dash) {
            self.strike(system, one.actor, 190.0);
        }
    }

    /// Hammer Bro and his brother: a throw as long as the button is held, and what's in the air hits like Mario's own would
    pub fn arms(&mut self, system: &mut System, page: u32, wants: bool, at: V, front: (f32, f32)) {
        self.swung = self.swung.saturating_add(1);
        let Some(one) = self.all.first().copied().filter(|_| self.kind().way == Way::Hops && !self.dives()) else { return };
        let gone = |system: &mut System, own: u32| system.memory.mapping_at(own).is_none() || system.memory.read32(own + WHOSE) != one.actor;
        for (own, steps) in std::mem::take(&mut self.thrown) {
            if gone(system, own) || system.memory.read16(own + 0x54) != 0 || steps > 200 || steps > 3 && pointer(system, own + NERVES).is_some_and(|nerves| HELD.contains(&now(system, nerves))) {
                continue;
            }
            self.strike(system, own, 120.0);
            self.thrown.push((own, steps + 1));
        }
        if wants && self.swung >= PAUSE && self.hand.is_none() {
            let free = self.weapons.iter().copied().find(|own| !self.thrown.iter().any(|(other, _)| other == own));
            if let Some(own) = free.filter(|&own| !gone(system, own)) {
                method(system, own, TAKES, &[]);
                (self.hand, self.swung) = (Some(own), 0);
            }
        }
        if let Some(own) = self.hand.filter(|_| self.swung >= SWING) {
            self.hand = None;
            if gone(system, own) {
                return;
            }
            // it flies the way he looks, and as far as at one far away
            if let Some(pose) = pointer(system, own + 0x14) {
                face(system, pose, front.0.atan2(front.1));
            }
            if system.memory.read32(own) == WEAPONS[0] {
                for (k, v) in [at[0] + front.0 * 2000.0, at[1], at[2] + front.1 * 2000.0].into_iter().enumerate() {
                    system.memory.write32(own + AIMED + 4 * k as u32, v.to_bits());
                }
                method(system, own, THROWS, &[]);
            } else {
                // from where and how fast
                let (from, fast) = (page + IDLE + 0x40, page + IDLE + 0x4C);
                for (k, v) in [at[0] + front.0 * 70.0, at[1] + 90.0, at[2] + front.1 * 70.0, front.0 * QUICK, 0.0, front.1 * QUICK].into_iter().enumerate() {
                    system.memory.write32(from + 4 * k as u32, v.to_bits());
                }
                method(system, own, THROWS, &[from, 0, fast]);
            }
            crate::odyssey::pass_through(system, &mut self.off, own);
            self.struck.clear();
            self.thrown.push((own, 0));
            log::debug!("capture: threw {own:08X}");
        }
    }

    fn strike(&mut self, system: &mut System, own: u32, wide: f32) {
        let (Some(at), Some(&with)) = (crate::pipes::place(system, own), crate::odyssey::sensors(system, own).first()) else { return };
        for actor in crate::pipes::actors(system) {
            let class = system.memory.read32(actor);
            if NONE_TO_HIT.contains(&class) || class == LINK || WEAPONS.contains(&class) || system.memory.read16(actor + 0x54) != 0 || self.struck.contains(&actor) || self.all.iter().any(|one| one.actor == actor) {
                continue;
            }
            let Some(to) = crate::pipes::place(system, actor) else { continue };
            if (to[0] - at[0]).hypot(to[2] - at[2]) > wide || !(-160.0..110.0).contains(&(to[1] - at[1])) {
                continue;
            }
            let all: Vec<_> = crate::odyssey::sensors(system, actor).into_iter().flat_map(|sensor| HITS.map(|says| (sensor, says))).collect();
            for (sensor, says) in all {
                match system.call_guest(says, &[sensor, with], 400_000) {
                    Ok(0) => {}
                    Ok(_) => {
                        log::debug!("capture: hit {class:06X}");
                        self.struck.push(actor);
                        break;
                    }
                    Err(error) => log::warn!("capture: {error}"),
                }
            }
        }
    }

    /// where the one w/ the cap is
    pub fn goal(&self, system: &mut System) -> Option<V> {
        self.all.last().and_then(|one| crate::pipes::place(system, one.actor))
    }

    /// is what he's in still there?
    pub fn holds(&self, system: &mut System) -> bool {
        self.all.iter().all(|one| system.memory.mapping_at(one.actor).is_some() && kind_of(system, one.actor).is_some() && system.memory.read8(one.actor + 0x54) == 0)
    }

    /// he's out again, they come to themselves in a moment
    pub fn end(&mut self, system: &mut System) {
        log::debug!("capture: over after {} steps", self.steps);
        crate::cappy::show_again(system, &mut self.hidden);
        for one in &mut self.all {
            if system.memory.mapping_at(one.actor).is_some() {
                call(system, STOP, &[one.actor]);
            }
        }
        self.dazed.extend(self.all.drain(..).map(|one| (one, DAZED)));
    }

    /// at once, before a save state
    pub fn over(&mut self, system: &mut System) {
        if self.on() {
            self.end(system);
        }
        self.dazed.iter_mut().for_each(|(_, left)| *left = 1);
        self.wake(system);
    }

    /// once a step, for those he let go of
    pub fn wake(&mut self, system: &mut System) {
        if self.dazed.is_empty() {
            return;
        }
        for (_, left) in &mut self.dazed {
            *left -= 1;
        }
        let awake: Vec<One> = self.dazed.iter().filter(|(_, left)| *left == 0).map(|(one, _)| *one).collect();
        self.dazed.retain(|(_, left)| *left > 0);
        for one in awake {
            if system.memory.mapping_at(one.actor).is_none() || !KINDS.iter().any(|kind| kind.class == system.memory.read32(one.actor)) {
                continue;
            }
            call(system, DOES, &[one.actor, one.did]);
            let (mut its, others): (Vec<_>, Vec<_>) = std::mem::take(&mut self.off).into_iter().partition(|(_, owner)| *owner == one.actor);
            self.off = others;
            crate::odyssey::let_feel(system, &mut its);
        }
    }
}

/// which way it looks: the game keeps that as a direction, as angles or as a turn
fn face(system: &mut System, pose: u32, turned: f32) {
    let (sin, cos) = (turned / 2.0).sin_cos();
    let words: &[f32] = match system.memory.read32(pose) {
        0x003D_6DFC => &[turned.sin(), 0.0, turned.cos()],
        0x003D_6E94 => &[0.0, turned.to_degrees(), 0.0],
        0x003D_6E48 => &[0.0, sin, 0.0, cos],
        other => {
            log::debug!("capture: another kind of pose, {other:06X}");
            return;
        }
    };
    for (k, v) in words.iter().enumerate() {
        system.memory.write32(pose + 0x10 + 4 * k as u32, v.to_bits());
    }
}

/// Cappy on a head: he faces where it does, and doesn't turn
pub fn sits(system: &mut System, page: u32, cappy: u32, turned: f32) {
    if let Some(pose) = pointer(system, cappy + 0x14) {
        face(system, pose, turned);
    }
    play(system, page, cappy, "Normal");
}

/// what it does, or goes on to do
fn now(system: &mut System, nerves: u32) -> u32 {
    match system.memory.read32(nerves + 8) {
        0 => system.memory.read32(nerves + 4),
        next => next,
    }
}

fn call(system: &mut System, function: u32, with: &[u32]) {
    if system.memory.read32(function) & 0xFFFF_0000 != 0xE92D_0000 {
        return;
    }
    if let Err(error) = system.call_guest(function, with, 200_000) {
        log::warn!("capture: {error}");
    }
}

/// one of its own functions
fn method(system: &mut System, actor: u32, which: u32, with: &[u32]) {
    let table = system.memory.read32(actor);
    let function = system.memory.read32(table + which);
    if system.memory.mapping_at(function).is_some() {
        if let Err(error) = system.call_guest(function, &[&[actor], with].concat(), 400_000) {
            log::warn!("capture: {error}");
        }
    }
}

fn play(system: &mut System, page: u32, actor: u32, name: &str) {
    let at = page + IDLE + 0x20;
    let text: Vec<u8> = name.bytes().chain([0]).collect();
    system.memory.write_bytes(at, &text);
    call(system, PLAY, &[actor, at]);
}
