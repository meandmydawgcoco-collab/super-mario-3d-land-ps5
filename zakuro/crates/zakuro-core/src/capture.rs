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
    /// up in one great leap, higher the longer the button is held
    Springs,
    /// gets about in hops, and throws what it has
    Hops,
    /// on a chain: pulls back and dashes
    Lunges,
    /// through lava, and out of it in leaps
    Leaps,
    /// walks, and slides along in its shell
    Slides,
    /// walks, falls apart where nothing can hurt it, and shoots up out of that
    Crumbles,
    /// walks, all spikes: whatever it touches falls over
    Spikes,
    /// walks, w/ a fuse
    Burns,
    /// up into the air, and down w/ all its weight
    Slams,
    /// grows as long as the button is held
    Stretches,
    /// floats, and can't be seen
    Haunts,
    /// through the water in jets
    Jets,
    /// along a wire
    Rides,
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

/// in an old-school wall
const FLAT: usize = 4;

const KINDS: [Kind; 31] = [
    // Knucklotec's, and only while it sticks in the ground
    Kind { class: 0, name: "Knucklotec's Hand", head: 232.0, high: 0.0, pace: 21.0, way: Way::Shoots, wait: "Wait", walk: "Wait", run: "Wait", rise: "Wait", fall: "Wait", land: "Wait" },
    // Madame Broode's, and only while it's dizzy
    Kind { class: 0, name: "Broode's Chain Chomp", head: 212.0, high: 0.0, pace: 8.0, way: Way::Lunges, wait: "Wait", walk: "Wait", run: "Wait", rise: "Wait", fall: "Wait", land: "Wait" },
    Kind { class: 0, name: "Spark Light", head: 14.0, high: 0.0, pace: 0.0, way: Way::Rides, wait: "Wait", walk: "Wait", run: "Wait", rise: "Wait", fall: "Wait", land: "Wait" },
    Kind { class: 0, name: "Zipper Tab", head: -40.0, high: 0.0, pace: 0.0, way: Way::Rides, wait: "Wait", walk: "Wait", run: "Wait", rise: "Wait", fall: "Wait", land: "Wait" },
    Kind { class: 0, name: "Old-School Wall", head: 0.0, high: 0.0, pace: 0.0, way: Way::Rides, wait: "Wait", walk: "Wait", run: "Wait", rise: "Wait", fall: "Wait", land: "Wait" },
    Kind { class: 0, name: "Frog", head: 96.0, high: 0.0, pace: 15.0, way: Way::Springs, wait: "Wait", walk: "Wait", run: "Wait", rise: "Wait", fall: "Wait", land: "Wait" },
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
    Kind { class: 0x003D_4018, name: "Koopa Troopa", head: 165.0, high: 0.0, pace: 13.0, way: Way::Slides, wait: "Wait", walk: "Walk", run: "Walk", rise: "Fall", fall: "Fall", land: "Land" },
    Kind { class: 0x003D_2434, name: "Dry Bones", head: 165.0, high: 0.0, pace: 12.0, way: Way::Crumbles, wait: "Wait", walk: "Walk", run: "Run", rise: "Wait", fall: "Wait", land: "Wait" },
    Kind { class: 0x003D_3018, name: "Spiny", head: 108.0, high: 0.0, pace: 12.0, way: Way::Spikes, wait: "Wait", walk: "Walk", run: "Run", rise: "Run", fall: "Run", land: "Wait" },
    Kind { class: 0x003D_3278, name: "Bob-omb", head: 122.0, high: 0.0, pace: 14.0, way: Way::Burns, wait: "Walk", walk: "Walk", run: "Run", rise: "Fall", fall: "Fall", land: "Land" },
    Kind { class: 0x003C_58F8, name: "Tail Bob-omb", head: 122.0, high: 0.0, pace: 14.0, way: Way::Burns, wait: "Walk", walk: "Walk", run: "Run", rise: "Fall", fall: "Fall", land: "Land" },
    Kind { class: 0x003D_29AC, name: "Thwomp", head: 285.0, high: 0.0, pace: 13.0, way: Way::Slams, wait: "Wait", walk: "Wait", run: "Wait", rise: "Wait", fall: "Wait", land: "Land" },
    Kind { class: 0x003C_45B0, name: "Tail Thwomp", head: 285.0, high: 0.0, pace: 13.0, way: Way::Slams, wait: "Wait", walk: "Wait", run: "Wait", rise: "Wait", fall: "Wait", land: "Land" },
    Kind { class: 0x003D_538C, name: "Pokey", head: 120.0, high: 0.0, pace: 10.0, way: Way::Stretches, wait: "Wait", walk: "Move", run: "Move", rise: "Wait", fall: "Wait", land: "Wait" },
    Kind { class: 0x003D_2F68, name: "Boo", head: 135.0, high: 0.0, pace: 15.0, way: Way::Haunts, wait: "Wait", walk: "Chase", run: "Chase", rise: "Chase", fall: "Wait", land: "Wait" },
    Kind { class: 0x003C_53C8, name: "Boo", head: 135.0, high: 0.0, pace: 15.0, way: Way::Haunts, wait: "Wait", walk: "Wait", run: "Wait", rise: "Wait", fall: "Wait", land: "Wait" },
    Kind { class: 0x003D_2304, name: "Blooper", head: 112.0, high: 0.0, pace: 17.0, way: Way::Jets, wait: "Wait", walk: "Wait", run: "Wait", rise: "Chase", fall: "Wait", land: "Wait" },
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
/// what a boomerang does on its way back, how near he catches it, and the steps after which it's in the hand anyway
const COMES_BACK: u32 = 0x003F_2F98;
const CATCHES: f32 = 150.0;
const LATE: u32 = 90;
/// Mario himself, his body and hands, shadows and Cappy: none to hit
const NONE_TO_HIT: [u32; 6] = [0x003C_6828, 0x003C_6A14, 0x003D_64F8, 0x003D_6C48, 0x003C_C900, 0x003C_B000];

/// the giant one is no class of its own: the level calls it KuriboTailBig, a Tail Goomba w/ another model
const BIG: u32 = 1;
const THWOMP: u32 = 0x003D_29AC;
const TAILED: u32 = 0x003C_49E0;
const CALLED: u32 = 0x10;

/// in the list of an actor's switches (number, kind): the one that takes it away
const SWITCH_KILL: u32 = 8;

/// for tests
pub fn can(system: &mut System, actor: u32) -> bool {
    kind_of(system, actor).is_some()
}

/// which one this is
fn kind_of(system: &mut System, actor: u32) -> Option<usize> {
    let mut class = system.memory.read32(actor);
    let name = if class == THWOMP { system.memory.read32(actor + CALLED) } else { 0 };
    if name != 0 && system.memory.mapping_at(name).is_some() {
        let name = system.memory.read_cstring(name, 24);
        // people, Topper and his hats aren't Thwomps, whatever the game takes them for
        if ["HatFolk", "Topper", "Riddle"].iter().any(|own| name.starts_with(own)) {
            return None;
        }
        if let Some(kind) = ["Knuckle", "Broode", "Spark", "Zip", "Dot", "Frog"].iter().position(|own| name.starts_with(own)) {
            return (system.knuckle.open(actor) || system.broode.open(actor) || system.spark.open(actor) || system.zips.open(actor) || system.dots.open(actor) || system.alive.open(actor) || system.odyssey.has(actor)).then_some(kind);
        }
    }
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
/// how near somebody is that it runs into, and how far its bang goes
const RAMS: f32 = 125.0;
const BLAST: f32 = 260.0;

#[derive(Debug, Clone, Copy)]
pub(crate) struct One {
    pub(crate) actor: u32,
    /// what it was doing
    did: u32,
    shown: &'static str,
}

/// Piranha Plants. Like in Odyssey they get Cappy stuck in the mouth, choke on him for a while and spit him out. A jump on one
/// that chokes is the end of it
const PLANTS: [u32; 3] = [0x003C_747C, 0x003C_4C58, 0x003D_512C];
/// Odyssey's own times, in steps: it starts to choke, three rounds of choking, it spits
const CHOKE_STARTS: u32 = 24;
const CHOKE_ROUND: u32 = 80;
const CHOKES: u32 = CHOKE_STARTS + 3 * CHOKE_ROUND;
const SPITS: u32 = 62;
/// where its mouth is: over the ground, and to the front
const MOUTH: [f32; 2] = [125.0, 62.0];

#[derive(Debug, Clone, Copy)]
struct Choke {
    plant: One,
    at: V,
    front: (f32, f32),
    steps: u32,
}

/// what a plant does w/ Cappy
pub enum Mouthful {
    Nothing,
    Holds(V),
    /// he's free again, and in the air there
    Spits(V),
    /// jumped on
    Beaten,
}

#[derive(Debug, Clone, Default)]
pub struct Capture {
    kind: usize,
    /// from the bottom up, the one w/ the cap is the last
    pub(crate) all: Vec<One>,
    /// the switches of the level that would take them away, and which they were
    spared: Vec<(u32, u32)>,
    /// the boss says it's over
    pub(crate) bang: bool,
    pub steps: u32,
    pub from: V,
    landed: u32,
    /// where one that shoots looks, how high it is, and where it was; how one that swims moves
    front: (f32, f32),
    pub level: f32,
    was: V,
    stuck: u32,
    /// a frog on its great leap
    leapt: bool,
    /// where its cap is, if it moves about
    cap: Option<V>,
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
    /// Dry Bones is in lava, or has jumped up from it
    pub wading: bool,
    /// its own trick: steps since it began (many: it doesn't do it now), and whether the button is still held
    pub trick: u32,
    held: bool,
    /// how far a Pokey is stretched, 0 to 1, and what it stands on
    pub stretch: f32,
    parts: Vec<u32>,
    bodies: Vec<One>,
    count: u32,
    choke: Option<Choke>,
    /// the nerve that does nothing
    idle: u32,
    feels: u32,
    /// a slide's or a slam's own hits, forgotten now and then
    since_hit: u32,
}

/// not doing its trick
const RESTING: u32 = 9999;
/// how many parts a Pokey's head knows of
const HAS: u32 = 0x74;
/// what it feels the ground with, and where it is put when there's none
const FEELS: u32 = 0x40;
const BACK: u32 = 0x68;
/// steps a fuse burns, and how wide that bang is
pub const FUSE: u32 = 100;
const BANG: f32 = 420.0;
/// what a Pokey stands on, how high each is, and how much longer it gets
const PART: u32 = 0x003D_52F4;
const PART_HIGH: f32 = 115.0;
const LONGER: f32 = 1.35;

impl Capture {
    pub fn on(&self) -> bool {
        !self.all.is_empty()
    }

    pub fn kind(&self) -> &'static Kind {
        &KINDS[self.kind]
    }

    pub fn dives(&self) -> bool {
        self.on() && self.steps < self.takes()
    }

    pub fn flat(&self) -> bool {
        self.on() && self.kind == FLAT
    }

    /// steps he takes to get in
    pub fn takes(&self) -> u32 {
        if self.kind().way == Way::Rides { crate::spark::DIVES } else { DIVES }
    }

    /// how high over Mario's feet the cap is
    pub fn head(&self) -> f32 {
        self.kind().head + self.kind().high * (self.all.len().max(1) - 1) as f32 + self.tall()
    }

    /// where the cap sits from its feet
    pub fn hat(&self) -> V {
        self.cap.filter(|_| self.kind().way == Way::Springs).unwrap_or([0.0, self.head(), 0.0])
    }

    /// how high over the ground a Pokey's head is
    pub fn tall(&self) -> f32 {
        self.parts.len() as f32 * PART_HIGH * (1.0 + self.stretch * LONGER)
    }

    /// in its shell, in pieces, burning or coming down
    pub fn tricks(&self) -> bool {
        self.trick != RESTING
    }

    /// the button for its trick, once a step. Tells how the step goes: how long it's at it already
    pub fn trick(&mut self, wants: bool, over: bool) -> Option<u32> {
        let fresh = wants && !self.held;
        self.held = wants;
        self.since_hit += 1;
        if self.since_hit > 24 {
            self.since_hit = 0;
            self.struck.clear();
        }
        if self.trick != RESTING {
            self.trick += 1;
            if over {
                self.trick = RESTING;
            }
        } else if fresh && !over {
            self.trick = 0;
            self.struck.clear();
        }
        (self.trick != RESTING).then_some(self.trick)
    }

    /// the way a shell goes, and off a wall again
    pub fn bounces(&mut self, at: V) -> bool {
        let far = (at[0] - self.was[0]).hypot(at[2] - self.was[2]);
        self.was = at;
        self.stuck = if self.trick > 3 && self.trick != RESTING && far < 8.0 { self.stuck + 1 } else { 0 };
        if self.stuck < 2 {
            return false;
        }
        (self.front, self.stuck) = ((-self.front.0, -self.front.1), 0);
        true
    }

    pub fn looks(&mut self, front: (f32, f32)) {
        self.front = front;
    }

    /// what those that run into things do to them
    pub fn touches(&mut self, system: &mut System, falling: bool) {
        let Some(one) = self.all.first().copied().filter(|_| !self.dives()) else { return };
        match self.kind().way {
            Way::Slides if self.trick != RESTING => self.strike(system, one.actor, 135.0),
            Way::Spikes => self.strike(system, one.actor, 125.0),
            Way::Slams if self.trick != RESTING && falling => self.strike(system, one.actor, 230.0),
            _ => {}
        }
    }

    /// the creature Cappy is about to land on
    pub fn near(&mut self, system: &mut System, cappy: V, wet: bool) -> Option<(u32, V)> {
        let mut best: Option<(f32, u32, V)> = None;
        for actor in crate::pipes::actors(system) {
            if !kind_of(system, actor).is_some_and(|kind| kind != FLAT && (matches!(KINDS[kind].way, Way::Swims | Way::Jets) || !wet)) || system.memory.read16(actor + 0x54) != 0 || self.dazed.iter().any(|(one, _)| one.actor == actor) {
                continue;
            }
            let Some(at) = crate::pipes::place(system, actor) else { continue };
            let far = (at[0] - cappy[0]).hypot(at[2] - cappy[2]);
            // the brothers are tall, and in the air half of the time
            let tall = kind_of(system, actor).is_some_and(|kind| matches!(KINDS[kind].way, Way::Hops | Way::Leaps));
            // a Pokey's head is up on its parts, any of them will do
            let pile = kind_of(system, actor).is_some_and(|kind| KINDS[kind].way == Way::Stretches);
            let light = kind_of(system, actor).is_some_and(|kind| KINDS[kind].way == Way::Rides);
            let (middle, sees, room) = if light { (-40.0, 300.0, 150.0) } else if pile { (-120.0, 420.0, 300.0) } else if tall { (100.0, 420.0, 130.0) } else { (45.0, 200.0, 130.0) };
            if far > COMES || (at[1] + middle - cappy[1]).abs() > sees || pointer(system, actor + NERVES).is_none_or(|nerves| GONE.contains(&now(system, nerves))) {
                continue;
            }
            if !self.off.iter().any(|(_, owner)| *owner == actor) {
                crate::odyssey::pass_through(system, &mut self.off, actor);
                if pile {
                    for part in under(system, at) {
                        crate::odyssey::pass_through(system, &mut self.off, part);
                    }
                }
            }
            let wide = kind_of(system, actor).map_or(0.0, |kind| KINDS[kind].head * 0.5 - 60.0).max(0.0);
            if far < REACH + wide && (at[1] + middle - cappy[1]).abs() < room + wide && best.is_none_or(|(nearest, ..)| far < nearest) {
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
        (self.trick, self.held, self.stretch, self.parts, self.since_hit) = (RESTING, true, 0.0, Vec::new(), 0);
        match self.kind().way {
            Way::Lunges => {
                let stake = if self.kind().class == 0 { system.broode.stake() } else { spot(system, STAKE) };
                self.stake = stake;
                let away = |system: &mut System, one: u32| crate::pipes::place(system, one).map_or(f32::MAX, |to| (to[0] - stake[0]).hypot(to[2] - stake[2]));
                let mut links: Vec<_> = crate::pipes::actors(system).into_iter().filter_map(|one| (system.memory.read32(one) == LINK).then(|| (away(system, one), one))).filter(|(far, _)| *far < CHAIN + 100.0).collect();
                links.sort_by(|a, b| a.0.total_cmp(&b.0));
                links.truncate(5);
                self.links = links.into_iter().map(|(_, one)| one).collect();
            }
            Way::Leaps => self.level = spot(system, LAVA)[1] + FLOATS,
            Way::Stretches => {
                self.parts = under(system, at);
                for part in self.parts.clone() {
                    if let Some(one) = self.hold(system, page, part) {
                        self.bodies.push(one);
                    }
                }
                // the head sets them down one on the other in every step of its own: for now it has none
                self.count = system.memory.read32(actor + HAS);
                system.memory.write32(actor + HAS, 0);
                self.feels = system.memory.read32(actor + FEELS);
                system.memory.write32(actor + FEELS, 0);
                if let Some(own) = crate::pipes::place(system, actor) {
                    for (k, v) in own.into_iter().enumerate() {
                        system.memory.write32(actor + BACK + 4 * k as u32, v.to_bits());
                    }
                }
                log::debug!("capture: a Pokey of {} parts", self.parts.len());
            }
            _ => {}
        }
        self.spare(system, actor);
        self.weapons = crate::pipes::actors(system).into_iter().filter(|&own| WEAPONS.contains(&system.memory.read32(own)) && system.memory.read32(own + WHOSE) == actor).collect();
        for own in self.weapons.clone() {
            crate::odyssey::pass_through(system, &mut self.off, own);
        }
        true
    }

    /// the level takes some away by a switch, the Boomerang Bros of the last castle when Bowser comes: not the one Mario is in
    fn spare(&mut self, system: &mut System, actor: u32) {
        // what has switches is the fourth of the things an actor is
        let actor = actor + 0xC;
        let table = system.memory.read32(actor);
        if system.memory.mapping_at(table).is_none() {
            return;
        }
        let function = system.memory.read32(table);
        if system.memory.mapping_at(function).is_none() {
            return;
        }
        log::debug!("capture: asks {function:06X}");
        let Ok(keeper) = system.call_guest(function, &[actor], 10_000) else { return };
        let Some(switches) = Some(keeper).filter(|&at| at != 0 && at & 3 == 0 && system.memory.mapping_at(at).is_some()).and_then(|at| pointer(system, at)) else { return };
        let (which, kind) = (system.memory.read32(switches + SWITCH_KILL), system.memory.read32(switches + SWITCH_KILL + 4));
        if matches!(kind, 1 | 2) && which < 0x1000 {
            log::debug!("capture: switch {which} would take it away");
            system.memory.write32(switches + SWITCH_KILL, u32::MAX);
            self.spared.push((switches + SWITCH_KILL, which));
        }
    }

    /// it does nothing by itself from now on, and nobody feels it
    fn hold(&mut self, system: &mut System, page: u32, actor: u32) -> Option<One> {
        let nerves = pointer(system, actor + NERVES)?;
        let did = now(system, nerves);
        system.memory.write32(page + IDLE, page + IDLE + 8);
        system.memory.write32(page + IDLE + 8, NOTHING);
        system.memory.write32(page + IDLE + 12, NOTHING);
        self.idle = page + IDLE;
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
    pub fn boom(&mut self, system: &mut System, at: V) -> bool {
        if std::mem::take(&mut self.bang) && self.on() && !self.dives() {
            return true;
        }
        if self.on() && self.kind().way == Way::Burns {
            return self.trick != RESTING && self.trick >= FUSE;
        }
        if !self.on() || self.dives() || self.kind().way != Way::Shoots {
            return false;
        }
        let far = (at[0] - self.was[0]).hypot(at[2] - self.was[2]);
        self.was = at;
        self.stuck = if self.steps > DIVES + 4 && far < self.kind().pace * 0.4 { self.stuck + 1 } else { 0 };
        self.stuck > 2 || self.steps > BURNS || self.rams(system, at)
    }

    /// a Bullet Bill he's in has run into somebody: another Bullet Bill, or whoever is in its way
    fn rams(&mut self, system: &mut System, at: V) -> bool {
        // the ones that came out of the same launcher are still close at first. The hand fights its own way
        if self.kind().class == 0 || self.steps < DIVES + 20 {
            return false;
        }
        let wide = RAMS + (self.kind().head * 0.5 - 55.0).max(0.0);
        crate::pipes::actors(system).into_iter().any(|actor| {
            let class = system.memory.read32(actor);
            if system.memory.read16(actor + 0x54) != 0 || NONE_TO_HIT.contains(&class) || self.all.iter().any(|one| one.actor == actor) || !kind_of(system, actor).is_some_and(|kind| KINDS[kind].class != 0 && KINDS[kind].way != Way::Rides) {
                return false;
            }
            let hit = crate::pipes::place(system, actor).is_some_and(|to| (to[0] - at[0]).hypot(to[2] - at[2]) < wide && (to[1] - at[1]).abs() < wide);
            if hit {
                log::debug!("capture: rams {class:06X}");
            }
            hit
        })
    }

    /// the bang of a Bullet Bill: other Bullet Bills go off w/ it, everybody else near feels it
    fn blast(&mut self, system: &mut System, page: u32, own: u32) {
        let Some(at) = crate::pipes::place(system, own) else { return };
        self.struck.clear();
        for actor in crate::pipes::actors(system) {
            let flies = actor != own && system.memory.read16(actor + 0x54) == 0 && kind_of(system, actor).is_some_and(|kind| KINDS[kind].class != 0 && KINDS[kind].way == Way::Shoots);
            if flies && crate::pipes::place(system, actor).is_some_and(|to| [0, 1, 2].map(|i| (to[i] - at[i]).powi(2)).iter().sum::<f32>() < BLAST * BLAST) {
                crate::odyssey::emit(system, page, actor, "Explosion");
                crate::odyssey::put_away(system, actor);
                self.struck.push(actor);
            }
        }
        self.strike(system, own, BLAST);
    }

    pub fn explode(&mut self, system: &mut System, page: u32) {
        if let Some(one) = self.all.first().copied().filter(|_| self.kind().way == Way::Shoots && self.kind().class != 0) {
            self.blast(system, page, one.actor);
        }
        if let Some(one) = self.all.first().copied().filter(|_| self.kind().way == Way::Burns) {
            self.struck.clear();
            self.strike(system, one.actor, BANG);
        }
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
        // out of the picture for a moment and back in it the game wakes it up, and it would hit Mario, who is in it
        for i in 0..self.all.len() {
            crate::odyssey::pass_through(system, &mut self.off, self.all[i].actor);
        }
        self.landed = if grounded { self.landed.saturating_add(1) } else { 0 };
        let fast = speed[0].hypot(speed[2]);
        let kind = self.kind();
        // each its own way: one w/ a tail has other animations
        let shows = |kind: &Kind| match () {
            _ if kind.way == Way::Hops && self.swung < SWING + 9 => "Attack",
            _ if kind.way == Way::Lunges && kind.class != 0 && self.dash < PULLS => "AttackSign",
            _ if kind.way == Way::Lunges && kind.class != 0 && self.dash < DASHES => "AttackLoop",
            _ if kind.way == Way::Slides && self.trick != RESTING => "Trample",
            _ if kind.way == Way::Crumbles && self.trick < 14 => "Break",
            _ if kind.way == Way::Crumbles && self.trick != RESTING => "Down",
            _ if kind.way == Way::Burns && self.trick != RESTING => "Run",
            _ if kind.way == Way::Slams && self.trick != RESTING => if grounded { "Land" } else { "Fall" },
            _ if self.steps < DIVES + 8 => kind.rise,
            _ if !grounded && speed[1] > 4.0 => kind.rise,
            _ if !grounded => kind.fall,
            _ if self.landed < 6 && fast < 6.0 => kind.land,
            _ if fast < 1.0 => kind.wait,
            _ if fast < 9.0 => kind.walk,
            _ => kind.run,
        };
        // a shell spins, a burning Bob-omb shakes
        let turned = front.0.atan2(front.1) + match kind.way {
            Way::Slides if self.trick != RESTING => self.trick as f32 * 0.55,
            // a spark tumbles, a tab stays as it is
            Way::Rides if self.kind().name == "Spark Light" => self.steps as f32 * 2.4,
            Way::Burns if self.trick != RESTING => (self.trick as f32 * 1.9).sin() * 0.25 * (self.trick as f32 / FUSE as f32),
            _ => 0.0,
        };
        let tall = self.tall();
        // its parts sway a little, the higher the more
        for (i, part) in self.parts.clone().into_iter().enumerate() {
            if system.memory.mapping_at(part).is_none() || system.memory.read32(part) != PART {
                continue;
            }
            let Some(pose) = pointer(system, part + 0x14) else { continue };
            let sway = (self.steps as f32 * 0.12 + i as f32 * 0.7).sin() * 9.0;
            let to = [at[0] + speed[0] + sway, at[1] + if grounded { 0.0 } else { speed[1] } + tall * i as f32 / self.parts.len() as f32, at[2] + speed[2]];
            for (k, v) in to.into_iter().enumerate() {
                system.memory.write32(pose + 4 + 4 * k as u32, v.to_bits());
            }
            face(system, pose, turned);
            call(system, STOP, &[part]);
        }
        for (i, one) in self.all.iter_mut().enumerate() {
            let Some(pose) = pointer(system, one.actor + 0x14) else { continue };
            // the game puts it there in its next step, w/ Mario already on
            let to = [at[0] + speed[0], at[1] + if grounded { 0.0 } else { speed[1] } + kind.high * i as f32 + tall, at[2] + speed[2]];
            for (k, v) in to.into_iter().enumerate() {
                system.memory.write32(pose + 4 + 4 * k as u32, v.to_bits());
            }
            if kind.way == Way::Stretches {
                for (k, v) in to.into_iter().enumerate() {
                    system.memory.write32(one.actor + BACK + 4 * k as u32, v.to_bits());
                }
            }
            face(system, pose, turned);
            call(system, STOP, &[one.actor]);
            let name = kind_of(system, one.actor).map_or(kind.wait, |own| shows(&KINDS[own]));
            if one.shown != name {
                one.shown = name;
                play(system, page, one.actor, name);
            }
            if kind.way == Way::Springs {
                // Odyssey's own
                let does = match () {
                    _ if self.steps < DIVES + 24 => "HackStart",
                    _ if !grounded && speed[1] > 0.0 && (self.leapt || speed[1] > 45.0) => "HighJump",
                    _ if !grounded && speed[1] > 0.0 => "Jump",
                    _ if !grounded && self.leapt => "HighFall",
                    _ if !grounded => "Fall",
                    _ if self.landed < 12 && fast < 1.0 => "Land",
                    _ if fast < 1.0 => "Wait",
                    _ if fast < 9.0 => "RunSlow",
                    _ => "RunFast",
                };
                self.leapt = !grounded && (self.leapt || speed[1] > 45.0);
                system.alive.does(one.actor, does, 1.0);
                self.cap = system.alive.cap(one.actor, front);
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
            if log::log_enabled!(log::Level::Trace) {
                let nerve = pointer(system, own + NERVES).map(|nerves| now(system, nerves));
                log::trace!("capture: {own:08X} at {:.0?}, he at {at:.0?}, step {steps}, does {nerve:06X?}", crate::pipes::place(system, own));
            }
            // on its way back it goes where its owner was, he may be somewhere else by now: he catches it when it's near, or at last
            let back = system.memory.read32(own) == WEAPONS[1] && pointer(system, own + NERVES).is_some_and(|nerves| now(system, nerves) == COMES_BACK);
            let near = crate::pipes::place(system, own).is_some_and(|to| (to[0] - at[0]).hypot(to[2] - at[2]) < CATCHES);
            if back && (near || steps > LATE) {
                method(system, own, TAKES, &[]);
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

    /// a Piranha Plant and Cappy, once a step. `cappy`: where he flies, `falls`: Mario comes down. Told is what to be heard
    pub fn chokes(&mut self, system: &mut System, page: u32, cappy: Option<V>, mario: V, falls: bool, calm: bool) -> (Mouthful, Option<&'static str>) {
        let Some(mut choke) = self.choke.take() else {
            let Some(cappy) = cappy.filter(|_| calm) else { return (Mouthful::Nothing, None) };
            for actor in crate::pipes::actors(system) {
                if !PLANTS.contains(&system.memory.read32(actor)) || system.memory.read16(actor + 0x54) != 0 || self.dazed.iter().any(|(one, _)| one.actor == actor) {
                    continue;
                }
                let Some(at) = crate::pipes::place(system, actor) else { continue };
                let (far, high) = ((at[0] - cappy[0]).hypot(at[2] - cappy[2]), (at[1] + MOUTH[0] - cappy[1]).abs());
                if far > COMES || high > 260.0 {
                    continue;
                }
                if !self.off.iter().any(|(_, owner)| *owner == actor) {
                    crate::odyssey::pass_through(system, &mut self.off, actor);
                }
                if far > 120.0 || high > 140.0 {
                    continue;
                }
                let Some(plant) = self.hold(system, page, actor) else { continue };
                let flower = system.memory.read32(actor) == PLANTS[0];
                play(system, page, actor, if flower { "Attack" } else { "AttackSign" });
                let (x, z) = (mario[0] - at[0], mario[2] - at[2]);
                let long = x.hypot(z).max(0.01);
                log::debug!("capture: a Piranha Plant has Cappy in its mouth");
                let choke = Choke { plant, at, front: (x / long, z / long), steps: 0 };
                self.choke = Some(choke);
                return (Mouthful::Holds(choke.mouth()), Some("PackunChokeStart"));
            }
            return (Mouthful::Nothing, None);
        };
        choke.steps += 1;
        let actor = choke.plant.actor;
        let there = system.memory.mapping_at(actor).is_some() && PLANTS.contains(&system.memory.read32(actor)) && system.memory.read16(actor + 0x54) == 0;
        if !there || pointer(system, actor + NERVES).is_none_or(|nerves| now(system, nerves) != self.idle) {
            log::debug!("capture: the Piranha Plant is gone");
            return (Mouthful::Beaten, None);
        }
        let high = mario[1] - choke.at[1];
        if calm && falls && (mario[0] - choke.at[0]).hypot(mario[2] - choke.at[2]) < 150.0 && (70.0..320.0).contains(&high) {
            // it feels him again, the rest is the game's
            log::debug!("capture: jumped on the Piranha Plant after {} steps", choke.steps);
            self.dazed.push((choke.plant, 45));
            let (mut its, others): (Vec<_>, Vec<_>) = std::mem::take(&mut self.off).into_iter().partition(|(_, owner)| *owner == actor);
            self.off = others;
            crate::odyssey::let_feel(system, &mut its);
            return (Mouthful::Beaten, None);
        }
        if choke.steps >= CHOKES || !calm {
            log::debug!("capture: Cappy is spat out");
            self.dazed.push((choke.plant, SPITS));
            play(system, page, actor, "Attack");
            return (Mouthful::Spits(choke.mouth()), Some("PackunVomit"));
        }
        let round = choke.steps.checked_sub(CHOKE_STARTS).map(|steps| steps % CHOKE_ROUND);
        if choke.steps == CHOKE_STARTS {
            play(system, page, actor, "Wait");
        }
        // it shakes its head, w/ a heave each time it chokes
        if let Some(pose) = pointer(system, actor + 0x14) {
            let heave = round.map_or(0.0, |step| [5, 45].iter().map(|&at| if (at..at + 26).contains(&step) { 1.0 - (step - at) as f32 / 26.0 } else { 0.0 }).sum::<f32>());
            face(system, pose, choke.front.0.atan2(choke.front.1) + (choke.steps as f32 * 0.8).sin() * (0.08 + 0.45 * heave));
        }
        self.choke = Some(choke);
        let heard = match round {
            Some(5 | 45) => Some("Choke"),
            Some(70) => Some("vCapChoke"),
            _ => None,
        };
        (Mouthful::Holds(choke.mouth()), heard)
    }

    /// he's out again, they come to themselves in a moment
    pub fn end(&mut self, system: &mut System) {
        log::debug!("capture: over after {} steps", self.steps);
        for (at, which) in std::mem::take(&mut self.spared) {
            // not when the level is another one by now
            if system.memory.mapping_at(at).is_some() && system.memory.read32(at) == u32::MAX && matches!(system.memory.read32(at + 4), 1 | 2) {
                system.memory.write32(at, which);
            }
        }
        crate::cappy::show_again(system, &mut self.hidden);
        for one in &mut self.all {
            if system.memory.mapping_at(one.actor).is_some() {
                call(system, STOP, &[one.actor]);
            }
        }
        if let Some(one) = self.all.first().filter(|_| self.kind().way == Way::Stretches) {
            if system.memory.mapping_at(one.actor).is_some() && system.memory.read32(one.actor + HAS) == 0 {
                system.memory.write32(one.actor + HAS, std::mem::take(&mut self.count));
                system.memory.write32(one.actor + FEELS, std::mem::take(&mut self.feels));
            }
        }
        // a Pokey's parts are themselves again first, its head comes down onto them
        self.dazed.extend(self.bodies.drain(..).map(|one| (one, 2)));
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
            if system.memory.mapping_at(one.actor).is_none() || !(KINDS.iter().any(|kind| kind.class == system.memory.read32(one.actor)) || system.memory.read32(one.actor) == PART || PLANTS.contains(&system.memory.read32(one.actor))) {
                continue;
            }
            // one that was hit in the meantime has other things to do
            if pointer(system, one.actor + NERVES).is_some_and(|nerves| now(system, nerves) == self.idle) {
                call(system, DOES, &[one.actor, one.did]);
            }
            let (mut its, others): (Vec<_>, Vec<_>) = std::mem::take(&mut self.off).into_iter().partition(|(_, owner)| *owner == one.actor);
            self.off = others;
            crate::odyssey::let_feel(system, &mut its);
        }
    }
}

impl Choke {
    fn mouth(&self) -> V {
        let shake = (self.steps as f32 * 0.8).sin() * 5.0;
        [self.at[0] + self.front.0 * MOUTH[1] + self.front.1 * shake, self.at[1] + MOUTH[0], self.at[2] + self.front.1 * MOUTH[1] - self.front.0 * shake]
    }
}

/// what a Pokey's head is on, from the ground up
fn under(system: &mut System, at: V) -> Vec<u32> {
    let mut all: Vec<(f32, u32)> = Vec::new();
    for part in crate::pipes::actors(system) {
        if system.memory.read32(part) != PART || system.memory.read16(part + 0x54) != 0 {
            continue;
        }
        let Some(to) = crate::pipes::place(system, part) else { continue };
        if (to[0] - at[0]).hypot(to[2] - at[2]) < 110.0 && (-20.0..900.0).contains(&(at[1] - to[1])) {
            all.push((to[1], part));
        }
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.into_iter().map(|(_, part)| part).collect()
}

/// which way it looks: the game keeps that as a direction, as angles or as a turn
pub(crate) fn face(system: &mut System, pose: u32, turned: f32) {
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

/// it does that next
pub(crate) fn does(system: &mut System, actor: u32, nerve: u32) {
    call(system, DOES, &[actor, nerve]);
}

/// it does nothing by itself, and nobody feels it
pub(crate) fn still(system: &mut System, page: u32, actor: u32, off: &mut Vec<(u32, u32)>) {
    if system.memory.read32(NOTHING) != 0xE12F_FF1E || system.memory.read32(DOES) != 0xE92D_4010 {
        return;
    }
    system.memory.write32(page + IDLE, page + IDLE + 8);
    system.memory.write32(page + IDLE + 8, NOTHING);
    system.memory.write32(page + IDLE + 12, NOTHING);
    does(system, actor, page + IDLE);
    call(system, STOP, &[actor]);
    if system.memory.read32(actor) == THWOMP {
        // or its fall is heard for good
        play(system, page, actor, "Wait");
    }
    crate::odyssey::pass_through(system, off, actor);
}

/// Cappy on a head: he faces where it does, and doesn't turn
pub fn sits(system: &mut System, page: u32, cappy: u32, turned: f32) {
    if let Some(pose) = pointer(system, cappy + 0x14) {
        face(system, pose, turned);
    }
    play(system, page, cappy, "Normal");
}

/// what it does, or goes on to do
pub(crate) fn now(system: &mut System, nerves: u32) -> u32 {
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
