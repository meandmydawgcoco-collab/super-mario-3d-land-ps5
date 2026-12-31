//! Odyssey-style movement for Super Mario 3D Land (European build), an option that is off by default.
//! The game keeps Mario's position, direction and speed in one block, stepped 30 times a second. After a frame in which it
//! stepped, this changes the speed it left there. Nothing in the game's code changes, so turning it off is immediate.
//! Speeds are units per step: Odyssey steps 60 times a second, so its speeds count twice here and its accelerations four times.

use crate::System;
use crate::services::hid::PadState;
use zakuro_cpu::Bus;

pub const TITLE: u64 = 0x0004_0000_0005_3F00;
/// where the game keeps the pointer to its application object
pub(crate) const APPLICATION: u32 = 0x003E_23C4;
/// how long he's proud of a triple jump
const PROUD_STEPS: u32 = 34;
/// jumps in a row need a landing at most this many steps ago (10 frames in Odyssey)
const CHAIN_STEPS: u32 = 5;
/// the first jump, standing and at full speed, and the second in a row
const FIRST_JUMP: Leap = Leap { rise: 34.0, gravity: 6.0, speed: 0.0, top: 28.0, hold: 4 };
const FIRST_RISE: f32 = 39.0;
const SECOND_JUMP: Leap = Leap { rise: 42.0, gravity: 6.0, speed: 0.0, top: 28.0, hold: 4 };
/// how far the stick has to go before the game lets him walk
const LEAST: f32 = 0.42;
/// Odyssey's slowest and fastest run, what it gains a step on the way up (22 over 20 steps) and loses on the way down
const RUN_MIN: f32 = 6.0;
const RUN_MAX: f32 = 28.0;
/// w/ super speed
const RUN_FAST: f32 = 50.0;
const RUN_GAIN: f32 = 1.0;
const RUN_BRAKE: f32 = 5.6;
/// faster than running, after a dive or a roll, wears off this slowly while the stick's held
const RUN_EASE: f32 = 0.5;
/// slowest speed that still counts as running into the next jump
const CHAIN_SPEED: f32 = 6.0;
/// how far a jump went for the next to count as one more in a row
const CHAIN_WAY: f32 = 120.0;

/// flying over the ground like in Odyssey: the speed he left the ground with stays when the stick's let go, forward builds up,
/// back brakes and turns him round, and to the side comes on top
#[derive(Debug, Clone, Copy)]
struct Air {
    speed: (f32, f32),
    front: (f32, f32),
    /// what forward and back stop at
    base: f32,
    steering: Steering,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Steering {
    front: f32,
    back: f32,
    side: f32,
    /// the least `base`
    base: f32,
}

const STEER: Steering = Steering { front: 2.0, back: 4.0, side: 1.2, base: 22.0 };
const STEER_FLIP: Steering = Steering { front: 0.8, back: 0.8, side: 0.8, base: 18.0 };
const STEER_SIDE_FLIP: Steering = Steering { front: 1.0, back: 2.0, side: 0.3, base: 18.0 };
const STEER_THROW: Steering = Steering { front: 2.0, back: 4.0, side: 1.2, base: 14.0 };
const STEER_SPIN: Steering = Steering { front: 2.0, back: 2.0, side: 2.0, base: 16.0 };
/// a dive goes where it began: the stick only slows it and moves it a little to the side
const STEER_DIVE: Steering = Steering { front: 0.0, back: 2.0, side: 0.5, base: 40.0 };
const DIVE_LEAST: f32 = 5.0;
/// a long jump: the stick slows it down to nearly nothing, speeds it up again or moves it to the side
const STEER_LONG: Steering = Steering { front: 1.0, back: 2.0, side: 1.0, base: 46.0 };
const AIR_MAX: f32 = 60.0;

impl Air {
    fn new(speed: (f32, f32), facing: (f32, f32), steering: Steering) -> Air {
        let fast = speed.0.hypot(speed.1);
        let front = if fast > 1.0 { (speed.0 / fast, speed.1 / fast) } else { facing };
        Air { speed, front, base: fast.max(steering.base), steering }
    }

    /// one of the game's steps with the stick at `stick`, in the world
    fn step(&mut self, stick: (f32, f32)) {
        let side = (self.front.1, -self.front.0);
        let dot = |a: (f32, f32), b: (f32, f32)| a.0 * b.0 + a.1 * b.1;
        let (mut ahead, mut across) = (dot(self.speed, self.front), dot(self.speed, side));
        let (push, slant) = (dot(stick, self.front), dot(stick, side));
        // against the way he flies it brakes, with it he gets faster
        ahead = if push * ahead < 0.0 {
            let braked = ahead + push * self.steering.back;
            if braked * ahead < 0.0 { 0.0 } else { braked }
        } else if ahead.abs() < self.base {
            (ahead + push * self.steering.front).clamp(-self.base, self.base)
        } else {
            ahead
        };
        if self.steering == STEER_DIVE || self.steering == STEER_LONG {
            ahead = ahead.max(DIVE_LEAST);
        }
        across += slant * self.steering.side;
        let fast = ahead.hypot(across);
        let most = if fast > AIR_MAX { AIR_MAX / fast } else { 1.0 };
        (ahead, across) = (ahead * most, across * most);
        self.speed = (self.front.0 * ahead + side.0 * across, self.front.1 * ahead + side.1 * across);
    }
}

/// how fast he turns to the stick in the air, in degrees in one of Odyssey's frames (JumpTurnAngle... in its PlayerConst):
/// from 1 to 6 within 20 of them, and at once 25 for as long as it's more than 135 to go
#[derive(Debug, Clone, Copy, Default)]
struct AirTurn(f32);

impl AirTurn {
    /// one of the game's steps, two of Odyssey's frames
    fn step(&mut self, front: (f32, f32), to: (f32, f32)) -> (f32, f32) {
        let mut angle = front.1.atan2(front.0);
        for _ in 0..2 {
            let left = (to.1.atan2(to.0) - angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            self.0 = if left.abs() > 135_f32.to_radians() { 25.0 } else if self.0 > 6.0 { (self.0 - 3.2).max(6.0) } else { (self.0 + 0.25).clamp(1.0, 6.0) };
            let most = self.0.to_radians();
            angle += left.clamp(-most, most);
        }
        (angle.cos(), angle.sin())
    }
}

/// where the stick points in the world, seen through the game's camera, and how far it's pushed
fn stick(system: &mut System) -> Option<(f32, f32)> {
    let input = system.services.hid.input;
    let push = input.circle_x.hypot(input.circle_y);
    if push < 0.15 {
        return Some((0.0, 0.0));
    }
    let most = push.max(1.0);
    let (x, y) = (input.circle_x / most, input.circle_y / most);
    let actor = actor(system)?;
    let (x_, z_) = crate::freecam::looking(system, actor)?;
    Some((x_ * y - z_ * x, z_ * y + x_ * x))
}

/// whether the stick is anywhere but the middle
fn pushed(system: &System) -> bool {
    let input = system.services.hid.input;
    input.circle_x.hypot(input.circle_y) > 0.3
}

/// a jump with Odyssey's own rise and gravity, instead of the game's
#[derive(Debug, Clone, Copy, PartialEq)]
struct Leap {
    rise: f32,
    gravity: f32,
    /// speed over the ground at the start, and what it may grow to with the stick held (a step at a time)
    speed: f32,
    top: f32,
    /// steps it goes on rising as fast while the jump button is down
    hold: u32,
}

const LONG_JUMP: Leap = Leap { rise: 24.6, gravity: 1.92, speed: 28.0, top: 46.0, hold: 0 };
const BACKFLIP: Leap = Leap { rise: 64.0, gravity: 4.0, speed: 10.0, top: 18.0, hold: 0 };
const SIDE_FLIP: Leap = Leap { rise: 64.0, gravity: 4.0, speed: 18.0, top: 18.0, hold: 0 };
const WALL_JUMP: Leap = Leap { rise: 46.0, gravity: 3.8, speed: 17.2, top: 17.2, hold: 0 };
/// a little over the backflip
const POUND_JUMP: Leap = Leap { rise: 80.0, gravity: 6.0, speed: 0.0, top: 12.0, hold: 0 };

/// the third jump in a row, over himself
const THIRD_JUMP: Leap = Leap { rise: 50.0, gravity: 4.0, speed: 0.0, top: 28.0, hold: 4 };
/// off Cappy, in the air and when he runs into him on the ground
const CAP_JUMP: Leap = Leap { rise: 44.0, gravity: 4.0, speed: 0.0, top: 32.0, hold: 0 };
const CAP_JUMP_GROUND: Leap = Leap { rise: 64.0, gravity: 4.0, speed: 0.0, top: 48.0, hold: 0 };
/// a jump just as Cappy comes back, on the ground or once in the air, and the steps after it in which it counts
const CATCH_JUMP: Leap = Leap { rise: 44.0, gravity: 5.2, speed: 0.0, top: 28.0, hold: 4 };
const CATCH_STEPS: u32 = 5;
/// throwing in the air keeps him up for a moment
const AIR_THROW: Leap = Leap { rise: 12.0, gravity: 1.2, speed: 0.0, top: 14.0, hold: 0 };
const THROW_STEPS: u32 = 12;
/// how long he turns round in the air when Cappy can't be thrown again
const WHIRL_STEPS: u32 = 18;
/// how long he lands out of a spinning pound
const SETTLES: u32 = 17;
/// out of a ground pound, head first and down on the belly; then what he loses a step sliding, and the speed he gets up at
const DIVE: Leap = Leap { rise: 56.0, gravity: 8.0, speed: 40.0, top: 40.0, hold: 0 };
/// jumping out of a spin: high and slow to come down, and the drop when he crouches in it
const SPIN_JUMP: Leap = Leap { rise: 40.0, gravity: 1.6, speed: 0.0, top: 16.0, hold: 0 };
const SPIN_FALL: Leap = Leap { rise: -76.0, gravity: 3.0, speed: 0.0, top: 6.0, hold: 0 };
/// down a wall: what it gains a step, and the most
const WALL_SLIDE: (f32, f32) = (2.0, 20.0);
/// how far the stick is pushed at a wall to hold on to it, how close that is and at what height, and within 60 degrees
const WALL_PUSH: f32 = 0.5;
const WALL_NEAR: f32 = 80.0;
const WALL_UP: f32 = 60.0;
const WALL_FACING: f32 = 0.5;
const FALL_CAP: f32 = -70.0;
/// how much of gravity there is on the moon here, and how fast he falls there at most
const FLOATY: f32 = 0.42;
const FLOATY_CAP: f32 = -30.0;
const SPIN_FALL_CAP: f32 = -82.0;
/// steps a spin lasts once the stick went round, and how near Cappy circles in a spin throw
const SPIN_STEPS: u32 = 45;
const SPIN_SPEED: f32 = 16.0;
/// how far from Mario Cappy is in each step of a spin throw and how far round in degrees, off a film of Odyssey: out, back
/// past him, and then round him wider and wider
const SPIN_WAY: [(f32, f32); 16] = [
    (219.0, 0.0),
    (340.0, 9.0),
    (449.0, 16.0),
    (520.0, 26.0),
    (535.0, 37.0),
    (470.0, 49.0),
    (338.0, 60.0),
    (134.0, 93.0),
    (76.0, 178.0),
    (101.0, 211.0),
    (124.0, 249.0),
    (135.0, 277.0),
    (139.0, 312.0),
    (137.0, 348.0),
    (127.0, 391.0),
    (135.0, 437.0),
];
/// what a step after those adds, the widest, and how many steps it all takes
const SPIN_ROUND: f32 = 37.4;
const SPIN_WIDER: f32 = 11.2;
const SPIN_WIDEST: f32 = 405.0;
const SPIN_TIME: usize = 54;
/// steps Mario turns in it
const SPIN_SWING: u32 = 24;
/// how far up Cappy flies and how far low over the ground; how fast he goes after an enemy and from how near
const UP_THROW: f32 = 420.0;
const LOW_THROW: f32 = 900.0;
const HOMING: f32 = 70.0;
/// and once Mario bounced off him
const HURRY: f32 = 210.0;
const HOMING_REACH: f32 = 1100.0;
/// a press this many frames early still counts
const EARLY: u32 = 8;
/// two buttons meant for the same moment are at most that many frames apart
const TOGETHER: u32 = 4;
const CROUCH: PadState = PadState::L.union(PadState::R).union(PadState::ZL).union(PadState::ZR);
/// steps after turning back on the run in which a jump is a side flip
/// a hit throws him up and back, 12 and 2 a frame there w/ a gravity of 0.95; lying there he can get up after 45 of its frames
const HURT_RISE: f32 = 24.0;
const HURT_GRAVITY: f32 = 3.8;
const HURT_BACK: f32 = 4.0;
/// further than this in one step nobody jumps
const FLUNG: f32 = 2000.0;
const HURT_STEPS: u32 = 22;
const HURT_LAND: u32 = 39;
const FLIP_STEPS: u32 = 10;
/// off again after turning back: the speed he starts with, what he gains a step, and for how long
const TURN_RUN: f32 = 14.0;
const TURN_GAIN: f32 = 2.4;
const TURN_STEPS: u32 = 15;
/// moves of the game's, from the player's object to their nodes in its graph of them: falling and rolling
const FALL: u32 = 0x9C8;
const HIP_DROP: u32 = 0xDEC;
const ROLL: u32 = 0xFE4;
const WALL_HIT: u32 = 0x1264;
const MOVE: u32 = 0x878;
const SWIM: u32 = 0x1394;
/// speed of a roll at first and after another press, what it loses a step, and how it ends
const ROLL_SPEED: f32 = 40.0;
const ROLL_BOOST: f32 = 60.0;
/// how long it goes on w/o crouch held
const ROLL_STEPS: u32 = 23;
const ROLL_KEEP: f32 = 0.995;
const UNROLL: f32 = 0.95 * 0.95;
const ROLL_MIN: f32 = 34.0;
/// downhill it gains, up to a slope of 30 degrees, and uphill it loses half as much
const ROLL_HILL: f32 = 2.4;
const ROLL_MAX: f32 = 70.0;
/// how far the stick turns a roll in a step, in radians: Odyssey's goes round 1.25 degrees in one of its frames
const ROLL_TURN: f32 = 0.0436;
const BROAD: u32 = 0xF08;
const NODES: u32 = 0x003C_C3F8;
/// the power-up whose attack throws something that comes back
const BOOMERANG: u32 = 4;
/// steps of Cappy's flight for which Mario has it
const LENT: u32 = 3;
/// and for so many steps after that the game may still say he lost a power-up
const RETURNED: u32 = 6;
/// where Mario's class keeps the box he has on, and whether he has
const HELMET: u32 = 0x34C;
/// steps after which a throw the game hasn't begun isn't coming, w/ a Propeller Box on in the air: Cappy flies by himself
const REFUSED: u32 = 8;
const SLUNG: (f32, f32) = (45.0, 480.0);
/// from the speed block to the power-up Mario attacks with
const FIGURE: u32 = 0x9C;
/// the last of them
const SUITS: u32 = 6;
/// from the player's object to its on-the-ground byte
const GROUND: u32 = 0x4B0;
/// how many steps Cappy may be held out there, and how near Mario must come to bounce off (sideways, under and over his feet)
const HOLD_STEPS: u32 = 62;
/// how far behind Mario Cappy is once he rolled over him
const UNDER: f32 = 110.0;
/// how far he flies in each step (Odyssey's MarioCapCommonInfo: 32 a frame for 500, then 10 frames to stop), how long he
/// stands there at least (20 frames), and how fast he comes home: 18 more each frame up to 80, 20 in the water
const OUT: [f32; 13] = [64.0, 64.0, 64.0, 64.0, 64.0, 64.0, 64.0, 64.0, 54.4, 41.6, 28.8, 16.0, 3.2];
const STOPS: u32 = 10;
/// less than this part of what he should have flown in a step, and a wall stopped him
const AGAINST: f32 = 0.35;
const COMES: (f32, f32, f32) = (18.0, 80.0, 20.0);
/// how much nearer the game takes him in a step
const CREEP: f32 = 40.0;
/// a throw pressed this many frames before he's back counts
const WANTS: u32 = 13;
/// steps after a pound in which a roll out of it goes off fast
const POUND_ROLL: u32 = 12;
/// where the game keeps the place a boomerang was at a step before
const LAST_AT: u32 = 0x1F0;
/// its speed, from the place it is at
const SPEED: u32 = 0x28;
const REACH: (f32, f32, f32) = (110.0, -140.0, 60.0);

/// from the player's object to its count of steps
const COUNT: u32 = 0xEC;
/// frames without a step of the game after which it's in a scene of its own
const SCENE: u32 = 8;

/// Cappy on his way, thrown the way the game throws a boomerang
#[derive(Debug, Clone, Default)]
struct Cap {
    /// Mario bounced off him: he hurries back
    quick: bool,
    /// the power-up Mario really has, to put back
    own: u32,
    steps: u32,
    last: [f32; 3],
    /// he reached the far end, where a boomerang stops for a moment, and the steps he has been held there
    turned: bool,
    held: u32,
    /// thrown in a spin: he goes round Mario
    round: bool,
    /// which way round, and the angle he starts from
    wise: f32,
    from: Option<f32>,
    /// thrown up or low over the ground, from where and which way
    path: Option<(bool, [f32; 3], (f32, f32))>,
    /// the game wouldn't throw him: he flies all by himself
    slung: bool,
    /// steps he's back at Mario and the game doesn't take him, w/ a Propeller Box on
    there: u32,
    /// he needs showing the way home
    home: bool,
    /// steps he stands at the far end even w/ the button let go
    stop: u32,
    /// how fast he's on his way home, in a frame of Odyssey's
    fast: f32,
    /// the way he was thrown
    way: Option<(f32, f32)>,
    /// the enemy he was sent after, the game's object
    after: Option<u32>,
    /// he left the hand, and the steps since
    flew: bool,
    flying: u32,
}

/// thrown back by a hit
#[derive(Debug, Clone, Copy)]
struct Hurt {
    steps: u32,
    rise: f32,
    front: (f32, f32),
    down: bool,
    swims: bool,
    /// who did it
    by: Option<u32>,
}

/// he has a Power Moon: down to the ground with it, then he shows it
#[derive(Debug, Clone, Copy)]
struct Won {
    moon: u32,
    steps: u32,
    down: bool,
    front: (f32, f32),
}

/// the leap that starts when the game goes from one move to another, both by the names of their animations
fn leap(from: &str, to: &str) -> Option<Leap> {
    match to {
        // a note block or a trampoline throws him higher than a pound jump
        "JumpNote" | "JumpTrampolineHigh" | "JumpTrampolineLow" => None,
        _ if from == "HipDropLand" && to.starts_with("Jump") => Some(POUND_JUMP),
        "JumpBroad" => Some(LONG_JUMP),
        "JumpBack" | "JumpBackHigh" => Some(BACKFLIP),
        "JumpTurn" => Some(SIDE_FLIP),
        "WallJump" => Some(WALL_JUMP),
        _ => None,
    }
}

/// what of Odyssey's can be had or left on its own
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extras {
    /// Y or X throws Cappy
    pub cappy: bool,
    /// rolling and pounding into a pipe goes in quicker
    pub pipes: bool,
    /// a ground pound into a cannon goes straight in too
    pub cannons: bool,
    /// Odyssey's sounds for Odyssey's moves, from the player's own files
    pub sounds: bool,
    /// Cappy goes w/ every power-up: X throws him then, Y stays the power-up's own
    pub suits: bool,
    /// Cappy picks up coins and items
    pub collects: bool,
    /// another press sends a Cappy who is out after the nearest enemy
    pub homing: bool,
    /// Odyssey's health instead of power-ups and small Mario, w/ Odyssey's own animations
    pub hearts: bool,
    /// Power Moons in the levels: they have to be in `Config` when the game starts too
    pub moons: bool,
    /// one in each level from World 2 on is under the ground
    pub buried: bool,
    /// people in the new worlds know the name of a moon that's still out there
    pub rumors: bool,
    /// a bubble takes him out of a pit for a piece of his health
    pub rescue: bool,
    /// one hit is the last
    pub daredevil: bool,
    /// he falls like on the moon
    pub floaty: bool,
    /// Cappy takes over creatures
    pub captures: bool,
    /// he runs much faster than he should
    pub fast: bool,
}

impl Default for Extras {
    fn default() -> Self {
        Extras { cappy: true, pipes: false, cannons: false, sounds: false, suits: false, collects: true, homing: false, hearts: false, moons: false, buried: true, rumors: true, rescue: false, daredevil: false, floaty: false, captures: false, fast: false }
    }
}

#[derive(Default, Debug, Clone)]
pub struct Odyssey {
    pub enabled: bool,
    pub extras: Extras,
    last: [u32; 6],
    grounded: bool,
    since_landing: u32,
    /// steps since the game's own roll began: his pushes start the count in `roll` over, not this one
    rolled: u32,
    /// which of the suits' effects are left out, and for whom: see `dust`
    dusted: Option<([u32; 8], [bool; 2], u32)>,
    jump: usize,
    /// the speed the game started this jump with, 0 when not rising from a jump
    /// running speed built up so far
    run: f32,
    /// the move the game is in, by its animation's name
    name: String,
    /// the leap going on, how fast it rises now and its speed over the ground
    leap: Option<(Leap, f32, f32)>,
    cap: Option<Cap>,
    /// sensors that don't feel him for now, whose they are and how far they feel
    numb: Vec<(u32, u32, u32)>,
    hat: crate::cappy::Hat,
    pipes: crate::pipes::Pipes,
    ledge: crate::ledge::Ledge,
    swim: crate::swim::Swim,
    /// the jump button does nothing until it's let go, after a throw out of a roll
    hush: bool,
    /// which way round the stick went last
    wise: f32,
    /// how fast he slides down a wall
    slide: f32,
    /// the game takes no throw in a roll: pictures until it gets the button once more, out of it
    late: u32,
    /// Odyssey's sounds: the list, what Mario and his arm are doing, and the game's own that are silent
    book: Option<std::sync::Arc<crate::sounds::Book>>,
    moves: crate::sounds::Moves,
    arm: crate::sounds::Moves,
    quiet: crate::sounds::Quiet,
    threw: &'static str,
    /// Mario has a power-up w/ something on the buttons itself, and Cappy goes w/ it: he has X to himself
    suited: bool,
    out: bool,
    heard: (u32, String, bool, &'static str),
    /// how fast he turns in the air after a throw there
    air_turn: AirTurn,
    /// diving or sliding after a dive
    dive: bool,
    /// steps left of a spin, and how far the stick has gone round so far (its angle a frame ago, the turn, frames since it moved)
    spin: u32,
    stick: Vec<(f32, f32)>,
    drill: bool,
    /// steps left in which a jump out of its landing goes as high as one at full speed
    drilled: u32,
    /// steps left of the landing out of it
    settles: u32,
    /// which way he ran, and steps left in which a jump is a side flip after turning back
    way: (f32, f32),
    flip: u32,
    /// he slides to a stop before he turns back
    skid: bool,
    /// who plays, for which of the game's objects this was asked, and whether it's Luigi
    who: (u32, bool),
    /// a roll got faster, for the sound of it
    boosted: bool,
    /// how fast he went up or down a step ago, for the splash
    fell: f32,
    /// the shown jump is over, the game's is still going
    over: bool,
    /// steps since he turned back, he's quicker off then
    turned: u32,
    /// the speed of a roll and its steps so far
    roll: Option<(f32, u32)>,
    /// a roll is over and he slows down from it
    unroll: bool,
    /// crouch was pressed or held in a dive: the game doesn't see it until it's let go or he lands, Odyssey has no pound there
    veil: bool,
    /// which of the long jumps in a row this is, and where and which way he jumped last
    broad: usize,
    /// the last jump was one of them
    broadly: bool,
    /// steps he has stood with the stick pushed
    deaf: u32,
    leapt_from: [f32; 4],
    /// frames since Y or X was pressed
    since_press: u32,
    /// and since a throw began
    tossed: u32,
    /// frames left in which a throw asked for with Cappy still out counts, and steps left to roll out of a pound
    wanted: u32,
    /// steps in the air as a ball w/o crouch held
    balled: u32,
    /// the hits he takes, and what one does to him: the steps so far, how fast he rises, and whether he's down again
    hits: crate::hits::Hits,
    hearts: crate::hearts::Hearts,
    hurt: Option<Hurt>,
    won: Option<Won>,
    rescue: crate::rescue::Rescue,
    capture: crate::capture::Capture,
    /// where Cappy is stuck
    stuck: Option<[f32; 3]>,
    /// he sits on a hat stand, until that's nothing again
    pub(crate) parked: Option<[f32; 3]>,
    sat: bool,
    /// he jumps out of a creature in this step
    pops: bool,
    /// he stands over something buried
    pub(crate) digs: bool,
    /// who did it feels nothing meanwhile: his sensors, each with its owner
    passed: Vec<(u32, u32)>,
    /// the game shot him somewhere far away (into the clouds) and brings him down onto the ground there by itself
    flung: bool,
    /// steps until the next thing he does when he just stands there
    rest: f32,
    pounded: u32,
    /// frames since a button or a touch that can pause the game
    since_menu: u32,
    /// the game's steps since it last stood still
    stirred: u32,
    /// one bounce off Cappy until the next landing, one throw in the air and one jump off a catch there
    bounced: bool,
    thrown: bool,
    /// steps since he turned round in the air for a throw he can't do any more, 0 as long as he can
    whirl: u32,
    caught: bool,
    /// steps since Cappy came back, and frames since the jump button was pressed
    since_catch: u32,
    /// steps left in which a landing is one from a triple jump, and those of being proud of it
    flipped: u32,
    proud: u32,
    since_jump: u32,
    jumping: bool,
    /// how many of Odyssey's frames the jump button was down the last time
    pushed_for: u32,
    /// it was pressed right after a catch
    catching: bool,
    /// frames since a crouch button was pressed, and whether one is down
    since_crouch: u32,
    crouching: bool,
    /// how he moves over the ground in the air
    air: Option<Air>,
    /// steps of the leap so far
    leapt: u32,
    /// how far he is under where the leap has him, made up over the next steps
    owed: f32,
    /// steps left of the throw's own swing
    swing: u32,
    /// the game's own throw animations while Odyssey's are in their place, to put back
    lent: Vec<(u32, u32, u32)>,
    /// a page of the game's memory for names handed to it, and the animation shown over the game's own
    page: u32,
    shown: &'static str,
    poses: crate::poses::Poses,
    pub clips: Vec<crate::poses::Clip>,
    /// the player's own Odyssey files, when the moves are to look like there
    pub real: Option<std::sync::Arc<crate::smo::Smo>>,
    /// read once, for switching back and forth
    files: Option<(std::path::PathBuf, std::sync::Arc<crate::smo::Smo>)>,
    /// its animations on this skeleton, and where they took the place of the game's
    real_clips: Vec<crate::poses::Clip>,
    swaps: crate::poses::Swaps,
    /// for looking at animations: from which frame which one
    pub tries: Vec<(u32, &'static str)>,
    frame: u32,
    /// the game's count of the player's steps, and frames since it last went on: it stands still in menus
    count: u32,
    idle: u32,
    /// steps since he gave the boomerang's suit back: the game notices a little later
    returned: u32,
    /// frames since he last had it, and since something hit him
    since_lent: u32,
    sore: u32,
    /// which of Y and X were down a frame ago: one can hold Cappy while the other dives
    pressed: PadState,
}

impl Odyssey {
    /// from the start, but what it made in the game's memory stays
    fn fresh(self) -> Odyssey {
        // through a pipe the level goes on
        let hearts = if self.name.starts_with("Dokan") || self.name.is_empty() { self.hearts } else { Default::default() };
        Odyssey { hearts, enabled: self.enabled, extras: self.extras, numb: self.numb, hat: self.hat, page: self.page, poses: self.poses, clips: self.clips, tries: self.tries, real: self.real, files: self.files, real_clips: self.real_clips, swaps: self.swaps, book: self.book, quiet: self.quiet, ..Default::default() }
    }
}

/// what Mario does by the name of its animation, and the count of the game's steps, when he's in a level
pub(crate) fn doing(system: &mut System) -> Option<(String, u32)> {
    let (_, ground, name) = player(system)?;
    Some((called(system, name), system.memory.read32(ground - GROUND + COUNT)))
}

impl Odyssey {
    /// the bubble that carries him out of a pit
    pub fn bubble(&self) -> Option<crate::rescue::Bubble> {
        self.rescue.bubble()
    }

    /// a cheat: hits cost none of Odyssey's health
    pub(crate) fn endless(&mut self, on: bool) {
        if on && !self.hearts.endless && self.hearts.health().left > 0 {
            self.hearts.fill();
        }
        self.hearts.endless = on;
    }

    /// for tests: as if he had been hit
    pub fn loses_a_heart(&mut self) {
        self.hearts.hit();
    }

    /// Life-Up Hearts are there only w/ Odyssey's health
    pub(crate) fn wants_hearts(&self) -> bool {
        self.enabled && self.real.is_some() && self.extras.hearts
    }

    /// can he take one now
    pub(crate) fn life_up(&self) -> bool {
        self.wants_hearts() && self.idle < 4 && self.hearts.health().left > 0
    }

    /// where Cappy flies now
    /// Cappy is made again: Mario has another cap on
    pub(crate) fn new_hat(&mut self) {
        self.hat.changes();
    }

    /// what he does, for the log
    pub(crate) fn doing(&self) -> String {
        format!("{} as {}", self.name, self.shown)
    }

    pub(crate) fn cappy_at(&self, _: &System) -> Option<[f32; 3]> {
        self.cap.as_ref().filter(|cap| cap.flew && cap.steps > 2).map(|cap| cap.last)
    }

    /// Odyssey's health, while Mario is in a level w/ it
    pub fn health(&self) -> Option<crate::hearts::Health> {
        (self.enabled && self.real.is_some() && self.extras.hearts && self.idle <= 60 && !self.name.is_empty()).then(|| self.hearts.health())
    }

    /// the game takes Mario into a pipe only with crouch held, a ground pound over one does it here
    pub fn held(&self) -> PadState {
        let throws = if self.enabled && (1..=4).contains(&self.late) { PadState::Y } else { PadState::empty() };
        throws | if self.enabled && self.pipes.crouch() { PadState::L } else { PadState::empty() }
    }

    /// the stick as the game gets it: 3D Land stands still until it's more than a third of the way, Odyssey walks slowly
    pub fn pushed(&self, x: f32, y: f32) -> (f32, f32) {
        let push = x.hypot(y);
        if self.enabled && self.idle < 4 && self.reels() {
            return (0.0, 0.0);
        }
        if !self.enabled || self.real.is_none() || self.idle >= 4 || !(0.15..LEAST).contains(&push) {
            return (x, y);
        }
        (x / push * LEAST, y / push * LEAST)
    }

    /// up and down on the D-pad aim Cappy in a level, the game would switch its 3D view with them; menus still get them
    pub fn hidden(&self, down: PadState) -> PadState {
        if self.enabled && self.idle < 4 && self.reels() {
            return down - (PadState::START | PadState::SELECT);
        }
        let aims = if self.enabled && self.idle < 4 { PadState::UP | PadState::DOWN } else { PadState::empty() };
        // throwing and jumping at once in a roll only throws, and jumping alone is a long jump of ours
        let cancels = self.name == "Rolling";
        let jumps = if self.enabled && self.idle < 4 && (self.hush || cancels) { PadState::A | PadState::B } else { PadState::empty() };
        let throws = if self.enabled && self.late > 0 { PadState::Y | PadState::X } else if self.enabled && self.suited && self.cap.is_none() && self.idle < 4 { PadState::X } else { PadState::empty() };
        let crouch = if self.enabled && self.veil && self.idle < 4 { CROUCH } else { PadState::empty() };
        // a creature walks and jumps, no more
        let captured = if self.enabled && self.capture.on() && self.idle < 4 { PadState::Y | PadState::X | CROUCH | if self.capture.dives() { PadState::A | PadState::B } else { PadState::empty() } } else { PadState::empty() };
        captured | aims | jumps | throws | crouch | if self.hangs() { crate::ledge::HIDDEN } else { PadState::empty() }
    }

    /// he comes down on the ground w/ all his weight right now
    pub(crate) fn pounds(&self) -> bool {
        self.name.starts_with("HipDropLand")
    }

    /// he rolls along as a ball
    pub(crate) fn balls(&self) -> bool {
        self.name.starts_with("Rolling")
    }

    /// frames of him showing a moon he got: how far that is, 0 at first and 1 when he's done
    pub(crate) fn wins(&self) -> Option<f32> {
        self.won.map(|won| won.steps as f32 / WON_STEPS as f32)
    }

    /// a hit threw him: nothing he can do until he may get up
    fn reels(&self) -> bool {
        self.won.is_some() || self.hurt.is_some_and(|hurt| !hurt.down || hurt.steps < HURT_STEPS)
    }

    /// turning back out of a run he comes to a stop first, the game would stop him dead
    pub fn skids(&self) -> bool {
        self.enabled && self.skid && self.idle < 4
    }

    /// in a dive and a long jump the stick moves him a little, but he never turns to it
    pub fn flies_on(&self) -> bool {
        self.enabled && self.idle < 4 && self.air.as_ref().is_some_and(|air| air.steering == STEER_DIVE || air.steering == STEER_LONG)
    }

    /// Mario holds on to an edge: the stick and the buttons are for that. Not while the game's paused
    pub fn hangs(&self) -> bool {
        self.enabled && self.ledge.holds() && self.idle < 4
    }
}

/// how Mario moves in Super Mario 3D Land
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Moves {
    /// as the game has it
    #[default]
    Game,
    /// like in Super Mario Odyssey, w/ animations made for this
    Style,
    /// like in Super Mario Odyssey, w/ the animations and the Cappy of the player's own copy
    Files,
}

/// whether these are made for the running game: the European Super Mario 3D Land, whose memory they know
pub fn fits(system: &System) -> bool {
    system.kernel.program_id == 0x0004_0000_0005_3F00
}

/// changes how Mario moves, any time, also in the middle of a jump. `folder` has the player's Odyssey files, without them
/// or when something is wrong w/ them `Files` is `Style`, and the error says what's wrong
pub fn set(system: &mut System, moves: Moves, folder: Option<&std::path::Path>) -> Result<(), String> {
    let moves = if fits(system) { moves } else { Moves::Game };
    let mut result = Ok(());
    let real = if moves == Moves::Files {
        let kept = system.odyssey.files.clone().filter(|(from, _)| Some(from.as_path()) == folder);
        match kept.map(Ok).or_else(|| folder.map(|folder| crate::smo::Smo::open(folder).map(|smo| (folder.to_owned(), std::sync::Arc::new(smo))))) {
            Some(Ok((from, smo))) => {
                system.odyssey.files = Some((from, smo.clone()));
                Some(smo)
            }
            Some(Err(error)) => {
                result = Err(error);
                None
            }
            None => {
                result = Err("no folder with Odyssey's files is set".into());
                None
            }
        }
    } else {
        None
    };
    system.odyssey.enabled = moves != Moves::Game;
    system.odyssey.real = real;
    result
}

/// what a saved state has to know to go on from: where things of these are in the game's memory. Empty when there are none
pub(crate) fn words(system: &System) -> Vec<u32> {
    let (state, camera) = (&system.odyssey, &system.freecam);
    let taken = camera.taken.unwrap_or_default();
    let mut words = vec![state.page, u32::from(!state.shown.is_empty()), state.cap.as_ref().map_or(0, |cap| cap.own + 1), state.poses.memory, camera.room, taken.0, taken.1, state.swaps.memory, state.swaps.room];
    words.extend(state.hat.words());
    words.extend(state.swaps.list.iter().flat_map(|one| [one.0, one.1, one.2]));
    if words.iter().all(|&word| word == 0) { Vec::new() } else { words }
}

/// goes on from a loaded state's words, w/ what the player has set now. A state without any starts from nothing
pub(crate) fn from_words(system: &mut System, words: &[u32]) {
    let old = std::mem::take(&mut system.odyssey);
    let mut state = Odyssey { enabled: old.enabled, extras: old.extras, real: old.real, files: old.files, tries: old.tries, book: old.book, ..Default::default() };
    system.mixer.silence();
    if fits(system) {
        crate::sounds::loaded(system);
    }
    let mut camera = (0, None);
    if let Some((head, rest)) = words.split_first_chunk::<9>() {
        if let Some((hat, list)) = rest.split_first_chunk::<12>() {
            state.page = head[0];
            state.hearts = crate::hearts::Hearts::loaded(system, head[0]);
            // whatever it was, it isn't what is shown next, so it ends
            state.shown = if head[1] != 0 { "loaded" } else { "" };
            state.cap = (head[2] != 0).then(|| Cap { own: head[2] - 1, held: HOLD_STEPS, ..Default::default() });
            state.poses.memory = head[3];
            camera = (head[4], (head[5] != 0).then_some((head[5], head[6])));
            state.swaps.memory = head[7];
            state.swaps.room = head[8];
            state.hat = crate::cappy::Hat::from_words(hat);
            state.swaps.list = list.chunks_exact(3).map(|one| (one[0], one[1], one[2])).collect();
        }
    }
    system.odyssey = state;
    crate::freecam::loaded(system, camera.0, camera.1);
}

/// how one of Odyssey's animations goes into 3D Land: as long as the game's own (it waits for the end of some), or as long
/// as in Odyssey, or so many times round within the game's length
enum Long {
    Own,
    Odyssey,
    Rounds(f32),
}

/// the game's animations and what they're called in Odyssey
const REAL: [(&str, &str, Long); 90] = [
    ("DokanPlayerOut", "DokanOut", Long::Own),
    ("DokanPlayerOutSide", "DokanSideOut", Long::Own),
    ("WaitBattle", "BattleWait", Long::Odyssey),
    ("RunEnd", "Brake", Long::Own),
    ("JumpNote", "JumpObjectReaction", Long::Odyssey),
    ("JumpTrampolineHigh", "JumpObjectReaction", Long::Odyssey),
    ("JumpTrampolineLow", "JumpObjectReaction", Long::Odyssey),
    ("LandBack", "Land", Long::Own),
    ("LuigiWait", "Wait", Long::Own),
    ("LuigiRun", "Run", Long::Own),
    ("LuigiDash", "Run", Long::Own),
    ("Wait", "Wait", Long::Own),
    ("Walk", "Walk", Long::Own),
    ("WalkSoft", "WalkSoft", Long::Own),
    ("Run", "Run", Long::Own),
    ("Dash", "Run", Long::Own),
    ("Turn", "Turn", Long::Own),
    ("Push", "Push", Long::Own),
    ("Jump", "Jump", Long::Odyssey),
    ("JumpReverse", "JumpReverse", Long::Odyssey),
    ("Jump2", "Jump2", Long::Odyssey),
    ("Jump2Reverse", "Jump2", Long::Odyssey),
    ("Jump3", "Jump3", Long::Odyssey),
    ("Jump3Reverse", "Jump3", Long::Odyssey),
    ("JumpBack", "JumpBack", Long::Odyssey),
    ("JumpTurn", "JumpTurn", Long::Odyssey),
    ("JumpBroad", "JumpBroad", Long::Own),
    ("Fall", "Fall", Long::Own),
    ("Land", "Land", Long::Own),
    ("LandTurn", "LandTurn", Long::Own),
    ("LandRolling", "LandRolling", Long::Own),
    ("SquatLand", "SquatLand", Long::Own),
    ("SquatStart", "SquatStart", Long::Own),
    ("SquatEnd", "SquatEnd", Long::Own),
    ("SquatWait", "SquatWait", Long::Odyssey),
    ("SquatWalk", "SquatWalk", Long::Own),
    ("Rolling", "Rolling", Long::Rounds(3.0)),
    ("HipDropStart", "HipDropStart", Long::Own),
    ("HipDrop", "HipDrop", Long::Own),
    ("HipDropLand", "HipDropLand", Long::Own),
    ("WallKeep", "WallKeep", Long::Own),
    ("WallKeepReverse", "WallKeepReverse", Long::Own),
    ("WallSlideL", "WallSlideL", Long::Odyssey),
    ("WallSlideR", "WallSlideR", Long::Odyssey),
    ("WallJump", "WallJump", Long::Odyssey),
    ("SwimWait", "SwimWait", Long::Own),
    ("SwimWalk", "SwimWalk", Long::Own),
    ("SwimStand", "SwimStand", Long::Own),
    ("SwimStandWait", "SwimStandWait", Long::Own),
    ("SwimStandMove", "SwimStandMove", Long::Own),
    ("SwimDive", "SwimDive", Long::Own),
    ("SwimLand", "SwimLand", Long::Own),
    ("SwimHipDropStart", "SwimHipDropStart", Long::Own),
    ("SwimHipDrop", "SwimHipDrop", Long::Own),
    ("SwimHipDropLand", "SwimHipDropLand", Long::Own),
    ("SwimSquat", "SwimSquat", Long::Own),
    ("SwimSquatWalk", "SwimSquatWalk", Long::Own),
    ("SwimTrample", "SwimTrample", Long::Own),
    ("SwimTrampoline", "SwimTrampoline", Long::Own),
    ("TrampleJump", "Jump", Long::Odyssey),
    ("TrampleJumpBack", "Jump", Long::Odyssey),
    ("DieOver", "Dead", Long::Own),
    ("SwimDieOver", "SwimDieOver", Long::Own),
    ("SwimStandSurface", "SwimStandSurface", Long::Own),
    ("DokanIn", "DokanIn", Long::Own),
    ("DokanOut", "DokanOut", Long::Own),
    ("DokanJump", "DokanJump", Long::Own),
    ("DokanReady", "DokanReady", Long::Own),
    ("DokanSideIn", "DokanSideIn", Long::Own),
    ("DokanSideOut", "DokanSideOut", Long::Own),
    ("DoorIn", "DoorIn", Long::Own),
    ("DoorOut", "DoorOut", Long::Own),
    ("Kick", "Kick", Long::Own),
    ("LandStiffen", "LandStiffen", Long::Own),
    ("TurnPoint", "TurnPoint", Long::Own),
    ("TreeWait", "PoleWait", Long::Own),
    ("TreeTurn", "PoleTurn", Long::Own),
    ("TreeHandStandStart", "PoleHandStandStart", Long::Own),
    ("TreeHandStandWait", "PoleHandStandWait", Long::Own),
    ("TreeHandStandTurn", "PoleHandStandTurn", Long::Own),
    ("TreeHandStandEnd", "PoleHandStandEnd", Long::Own),
    ("TreeHandStandJump", "PoleHandStandJump", Long::Own),
    ("SquarePoleWait", "PoleWait", Long::Own),
    ("SquarePoleClimb", "PoleClimb", Long::Own),
    ("SquarePoleFall", "PoleFall", Long::Own),
    ("SquarePoleTurnL", "PoleTurn", Long::Own),
    ("SquarePoleTurnR", "PoleTurn", Long::Own),
    ("RollingAir", "Rolling", Long::Rounds(2.0)),
    ("RollingAirShort", "Rolling", Long::Rounds(1.0)),
    ("RollingShort", "Rolling", Long::Rounds(1.0)),
];

/// what he does when he's left standing, one after the other, and how many times each before the next
const RESTS: [(&str, f32); 6] = [("Relax", 1.0), ("Relaxed", 1.0), ("Nod", 1.0), ("Nodding", 3.0), ("Doze", 1.0), ("Dozing", f32::MAX)];
/// steps until he begins with that
const RESTLESS: u32 = 300;
/// steps a ball in the air takes to open once crouch is let go (5 frames in Odyssey, UnRollFrame)
const UNBALL: u32 = 3;
/// steps after landing out of a spin's pound in which a jump goes higher
const DRILL_STEPS: u32 = 10;
/// steps on the ground after which the next long jump is a first one again
const BROAD_STEPS: u32 = 8;
/// the clips here that have a real one
const SHOWN: [(&str, &str, bool); 55] = [
    ("Tired", "DamageWait", true),
    ("BubbleStart", "TractorBubbleStart", false),
    ("BubbleWait", "TractorBubbleWait", true),
    ("BubbleEnd", "TractorBubbleEnd", false),
    ("Dig", "WaitDigPoint", true),
    ("Won", "DemoGetShine", false),
    ("Relax", "WaitRelaxStart", false),
    ("Relaxed", "WaitRelax", false),
    ("Nod", "SnoozeStart", false),
    ("Nodding", "Snooze", true),
    ("Doze", "SleepStart", false),
    ("Dozing", "Sleep", true),
    ("Damage", "DamageDown", false),
    ("DamageLand", "DamageLand", false),
    ("DamageSwim", "DamageSwim", false),
    ("Broad2", "JumpBroad2", false),
    ("Broad3", "JumpBroad3", false),
    ("BounceAir", "Jump", false),
    ("Proud", "LandJump3", false),
    ("ThrowSwim", "SwimSpinCapStart", false),
    ("CatchCap", "CatchCap", false),
    ("Skid", "Brake", false),
    ("SkidTurn", "Turn", false),
    ("ThrowSpinL", "SpinCapStartDoubleLeft", false),
    ("ThrowSpinR", "SpinCapStartDoubleRight", false),
    ("SpinOutL", "SpinCapStartDoubleLeft", false),
    ("SpinOutR", "SpinCapStartDoubleRight", false),
    ("SpinR", "SpinGroundR", true),
    ("SpinFallR", "SpinJumpDownFallR", true),
    ("ThrowRoll", "SpinCapStartRolling", false),
    ("RollStart", "RollingStart", false),
    ("SwimDash", "SwimHeadSlidingStart", false),
    ("LedgeJump", "WallCatchEndJump", false),
    ("LedgeGrab", "WallCatchStart", false),
    ("LedgeHang", "WallCatch", true),
    ("LedgeLeft", "WallCatchMoveL", true),
    ("LedgeRight", "WallCatchMoveR", true),
    ("LedgeUp", "WallCatchEndFast", false),
    ("Throw", "SpinCapStart", false),
    ("ThrowLeft", "SpinCapStartLeft", false),
    ("ThrowRight", "SpinCapStartRight", false),
    ("ThrowAir", "SpinCapAirStart", false),
    ("Whirl", "SpinSeparate", false),
    ("DrillLand", "LandDownFall", false),
    ("ThrowUp", "SpinCapStartDoubleUp", false),
    ("ThrowDown", "SpinCapStartDoubleDown", false),
    ("Slide", "HeadSliding", true),
    ("PoundJump", "JumpHipDrop", false),
    ("Catch", "JumpCapCatchCommon", false),
    ("SpinFall", "SpinJumpDownFallL", true),
    ("Dive", "HeadSlidingStart", false),
    ("Spin", "SpinGroundL", true),
    ("SpinJump", "SpinJumpLoop", true),
    ("Flip", "Jump3", false),
    ("Bounce", "JumpCapLeapFrog", false),
];

/// left alone he stretches, sits down and falls asleep
fn rest(system: &mut System, state: &mut Odyssey, _block: u32, name: u32, busy: bool) {
    // on his last health he's out of breath, and doesn't sit down or sleep
    let worn = state.wants_hearts() && state.hearts.health().left == 1;
    let now = RESTS.iter().position(|(own, _)| *own == state.shown);
    let left = state.real.is_some() && !busy && !pushed(system) && state.cap.is_none() && state.hurt.is_none() && state.won.is_none() && called(system, name) == "Wait" && (state.shown.is_empty() || now.is_some() || matches!(state.shown, "Dig" | "Tired"));
    if !left {
        state.rest = RESTLESS as f32;
        if now.is_some() || matches!(state.shown, "Dig" | "Tired") {
            show(system, state, "");
        }
        return;
    }
    if state.digs != (state.shown == "Dig") {
        // something under his feet
        show(system, state, if state.digs { "Dig" } else { "" });
        state.rest = RESTLESS as f32;
    }
    if state.digs {
        return;
    }
    if worn != (state.shown == "Tired") {
        show(system, state, if worn { "Tired" } else { "" });
        state.rest = RESTLESS as f32;
    }
    if worn {
        return;
    }
    state.rest -= 1.0;
    if state.rest > 0.0 {
        return;
    }
    let next = now.map_or(0, |now| now + 1);
    let Some((name, times)) = RESTS.get(next) else { return };
    state.rest = state.clips.iter().find(|clip| clip.name == *name).map_or(f32::MAX, |clip| clip.frames * times);
    show(system, state, name);
}

/// Odyssey's own animations in place of the game's, in every model the player can change into
fn real(system: &mut System, state: &mut Odyssey, animator: u32) {
    let Some(smo) = state.real.clone() else { return };
    let mut models = vec![system.memory.read32(animator + 4)];
    if let Some(suits) = pointer(system, animator + 8) {
        models.extend((0..8).filter_map(|suit| pointer(system, suits + suit * 4 + 0x10)));
    }
    if state.real_clips.is_empty() {
        let Some(actor) = actor(system) else { return };
        let Some(joints) = crate::cappy::joints(system, actor) else {
            log::warn!("odyssey: this model's skeleton can't be read");
            state.real = None;
            return;
        };
        for (name, there, long) in &REAL {
            let Some((own, looped)) = models.iter().find_map(|&model| crate::poses::length(system, model, name)) else { continue };
            let (frames, rounds) = match long {
                Long::Own => (Some(own), 1.0),
                Long::Odyssey => (None, 1.0),
                Long::Rounds(rounds) => (Some(own), *rounds),
            };
            state.real_clips.extend(smo.clip(there, name, &joints, frames, rounds, looped));
        }
        let mut clips: Vec<_> = SHOWN.iter().filter_map(|(name, there, looped)| smo.clip(there, name, &joints, matches!(*name, "LedgeLeft" | "LedgeRight").then_some(5.0), 1.0, *looped)).collect();
        clips.extend(crate::poses::parse(include_str!("poses.txt")));
        state.clips = clips;
    }
    let clips = std::mem::take(&mut state.real_clips);
    state.swaps.on(system, &models, &clips);
    state.real_clips = clips;
}

/// from the animator to how far his feet are in their round: the frame, how many there are, and how many go by in a step
const FEET: u32 = 0xBC;

/// how many of 60 frames of a round of walking Odyssey plays in one of its own: 1 up to a speed of 6 of its frames, 3.5 at a
/// run (14), and a bit more when he's faster than that
fn round(speed: f32) -> f32 {
    let speed = speed / 2.0;
    if speed < 14.0 { 1.0 + 2.5 * ((speed - 6.0) / 8.0).max(0.0) } else { 3.5 + 0.5 * ((speed - 14.0) / 12.0).min(1.0) }
}

/// his legs go as fast as Odyssey's for how fast he is; the game has its own idea, half as fast again at a run. Every body mixes
/// five animations (slow to fast) that each count for themselves and add the game's in its next step, so what's too much is
/// taken off here
fn stride(system: &mut System, animator: u32, speed: f32) {
    if system.memory.mapping_at(animator + FEET + 8).is_none() {
        return;
    }
    let read = |system: &mut System, at: u32| f32::from_bits(system.memory.read32(at));
    let [frame, long, by] = [0, 4, 8].map(|o| read(system, animator + FEET + o));
    if !(5.0..=120.0).contains(&long) || !(0.0..=long).contains(&frame) || !(0.05..=long / 2.0).contains(&by) {
        return;
    }
    let mine = round(speed) * long / 30.0;
    // the part of a round that's too much
    let much = (by - mine) / long;
    let back = |system: &mut System, at: u32, long: f32| {
        let now = read(system, at) - much * long;
        system.memory.write32(at, now.rem_euclid(long).to_bits());
    };
    back(system, animator + FEET, long);
    let mut moved = 0;
    for model in models(system, animator) {
        let Some(layers) = pointer(system, model + 0x28).and_then(|at| pointer(system, at + 0x30)).and_then(|at| pointer(system, at + 0x14)) else { continue };
        for layer in (0x44..0x58).step_by(4) {
            let Some(at) = pointer(system, layers + layer) else { continue };
            if system.memory.mapping_at(at + 0x4C).is_none() || system.memory.read32(at + 0x30) != COUNTER {
                continue;
            }
            let (long, its) = (read(system, at + 0x48), read(system, at + 0x40));
            // only those in step with him
            if !(5.0..=120.0).contains(&long) || (its / long - by / (read(system, animator + FEET + 4))).abs() > 0.002 {
                continue;
            }
            back(system, at + 0x38, long);
            moved += 1;
        }
    }
    log::trace!("odyssey: feet {frame:.1} of {long}, {by:.2} a step, {mine:.2} at {speed:.1}, {moved} counters");
}

/// how much of the walk, the run and the dash Odyssey shows at a speed (PlayerConst: borders 8 and 15, soft over 2 and 1)
fn mix(speed: f32) -> [f32; 3] {
    let speed = speed / 2.0;
    let run = ((speed - 8.0) / 2.0).clamp(0.0, 1.0);
    let dash = (speed - 15.0).clamp(0.0, 1.0);
    [1.0 - run, run - dash, dash]
}

/// the game walks at every speed until the run button's held. Odyssey only knows how fast he is
fn gait(system: &mut System, animator: u32, speed: f32) {
    let mix = mix(speed);
    for model in models(system, animator) {
        let Some(layers) = pointer(system, model + 0x28).and_then(|at| pointer(system, at + 0x30)).and_then(|at| pointer(system, at + 0x14)) else { continue };
        // only while all five of them move his feet
        let feet = (0..5).all(|slot| pointer(system, layers + 0x44 + slot * 4).is_some_and(|at| system.memory.mapping_at(at + 0x4C).is_some() && system.memory.read32(at + 0x30) == COUNTER));
        if !feet || system.memory.mapping_at(layers + 0x80).is_none() {
            continue;
        }
        for slot in 0..5 {
            let part = mix.get(slot as usize).copied().unwrap_or(0.0).to_bits();
            // as it was set and as it's used
            system.memory.write32(layers + 0x58 + slot * 4, part);
            system.memory.write32(layers + 0x6C + slot * 4, part);
        }
    }
}

/// what the game's counter of an animation's frames begins with
const COUNTER: u32 = 0x3D_91E8;

/// where the player's speed block, the on-the-ground byte and the animation's name are now, None outside levels
/// for tests: nothing hurts him for a while
pub fn spared(system: &mut System) {
    if let Some((_, ground, _)) = player(system) {
        crate::hits::spare(system, ground - GROUND, 90);
    }
}

impl Odyssey {
    pub(crate) fn at_page(&self) -> u32 {
        self.page
    }

    /// is that what Mario is in?
    pub(crate) fn has(&self, actor: u32) -> bool {
        self.capture.all.iter().any(|one| one.actor == actor)
    }

    /// the folder w/ Odyssey's models
    pub(crate) fn folder(&self) -> Option<std::path::PathBuf> {
        self.files.as_ref().and_then(|(folder, _)| crate::smo::objects(folder))
    }

    /// a heart: one of three back
    pub(crate) fn heals(&mut self) {
        self.hearts.one_up();
    }

    /// a Chain Chomp w/ him in it is let go
    pub(crate) fn dashes(&self) -> bool {
        (crate::capture::PULLS..crate::capture::DASHES + 6).contains(&self.capture.dash)
    }

    /// Odyssey's sounds, if they are wanted
    pub(crate) fn heard(&self) -> Option<std::sync::Arc<crate::sounds::Book>> {
        self.book.clone().filter(|_| self.extras.sounds)
    }

    /// what he's in goes up in smoke
    pub(crate) fn bang(&mut self) {
        self.capture.bang = true;
    }

    /// something that isn't the game's own hits him
    pub(crate) fn struck(&mut self) {
        self.hits.ours = true;
    }
}

/// the thing in the level that is Mario
pub(crate) fn body(system: &mut System) -> Option<u32> {
    player(system)?;
    actor(system)
}

pub(crate) fn player(system: &mut System) -> Option<(u32, u32, u32)> {
    let application = pointer(system, APPLICATION)?;
    let actor = pointer(system, application + 0x5C)?;
    let player = pointer(system, actor + 0x74)?;
    let speed = pointer(system, player)?;
    system.memory.mapping_at(speed + 0x2C)?;
    system.memory.mapping_at(player + GROUND)?;
    let animator = pointer(system, player + 0x1CC)?;
    system.memory.mapping_at(animator + 0x58)?;
    Some((speed, player + GROUND, animator + 0x38))
}

/// the name of the animation there; Luigi stands and runs in his own way w/ names of its own, the moves are the same
pub(crate) fn called(system: &mut System, at: u32) -> String {
    let name: String = (0..32).map(|i| system.memory.read8(at + i)).take_while(|&c| c != 0).map(char::from).collect();
    name.strip_prefix("Luigi").map(str::to_owned).unwrap_or(name)
}

pub(crate) fn pointer(system: &mut System, at: u32) -> Option<u32> {
    system.memory.mapping_at(at)?;
    let to = system.memory.read32(at);
    (to & 3 == 0 && system.memory.mapping_at(to).is_some()).then_some(to)
}

/// the box on his head, if he has one: the game keeps it w/ him here
pub(crate) fn helmet(system: &mut System, ground: u32) -> Option<u32> {
    let one = pointer(system, ground - GROUND + HELMET)?;
    (system.memory.read32(ground - GROUND + HELMET - 0x18) != 0).then_some(one)
}

/// once a frame, after the game's own
pub fn run(system: &mut System) {
    act(system);
    hear(system);
    // whatever way the game takes to the sound of a lost power-up, it isn't one he lent himself. A real hit is heard
    let state = &mut system.odyssey;
    let hit = ["Damage", "Dead", "Reaction"].iter().any(|own| state.name.starts_with(own));
    state.since_lent = if state.cap.is_some() || state.returned > 0 { 0 } else { state.since_lent.saturating_add(1) };
    state.sore = if hit { 0 } else { state.sore.saturating_add(1) };
    system.services.dsp.voices.keep_out = state.enabled && state.extras.cappy && state.since_lent < 90 && state.sore > 30;
    if system.odyssey.cap.is_none() {
        settle(system);
    }
}

/// before a save state: whoever Mario passes through right now can feel again. The next frame sees to it anew
pub(crate) fn whole(system: &mut System) {
    let mut passed = std::mem::take(&mut system.odyssey.passed);
    let_feel(system, &mut passed);
    let mut capture = std::mem::take(&mut system.odyssey.capture);
    capture.over(system);
    settle(system);
}

/// nothing in the level is left numb
pub(crate) fn settle(system: &mut System) {
    let mut numb = std::mem::take(&mut system.odyssey.numb);
    feel_again(system, &mut numb);
}

impl Odyssey {
    /// Mario has the boomerang's suit for a throw, or just gave it back
    pub(crate) fn borrows(&self) -> bool {
        self.cap.as_ref().is_some_and(|cap| cap.flying <= LENT + 1) || self.returned > 0
    }
}

/// the sounds of what Mario does now, from the player's copy of Odyssey
fn hear(system: &mut System) {
    let mut state = std::mem::take(&mut system.odyssey);
    let Extras { pipes, cannons, sounds, .. } = state.extras;
    let wanted = state.enabled && state.real.is_some() && (pipes || cannons || sounds);
    let here = player(system).zip(actor(system));
    if !wanted {
        state.moves.rest(&mut system.mixer);
        // w/o Odyssey's sounds only the one for the power-up Mario borrows to throw is too much
        match here.filter(|_| state.enabled && state.idle <= 3) {
            Some((_, actor)) => {
                page(system, &mut state);
                let borrowed = state.borrows();
                if state.page != 0 {
                    state.quiet.set(system, state.page, actor, [false, false, false, false, false, borrowed]);
                }
            }
            None if state.enabled && here.is_none() => state.quiet.gone(system),
            None if state.enabled => state.quiet.rest(system),
            None if fits(system) => state.quiet.set(system, 0, 0, [false; 6]),
            None => {}
        }
        system.odyssey = state;
        return;
    }
    if state.book.is_none() {
        let list = state.files.as_ref().and_then(|(folder, _)| crate::smo::objects(folder)).ok_or("no folder".to_owned()).and_then(|folder| crate::sounds::Book::open(&folder));
        // an empty one says nothing, and isn't looked for again
        state.book = Some(std::sync::Arc::new(list.unwrap_or_else(|error| {
            log::warn!("sounds: {error}");
            Default::default()
        })));
    }
    let book = state.book.clone().unwrap_or_default();
    // no level, a menu or a scene
    if here.is_none() || state.idle > 3 {
        if here.is_none() {
            state.quiet.gone(system);
        } else {
            state.quiet.rest(system);
        }
        // what goes round and round (Cappy in the air) has nobody left to end it: he died, left the level or paused
        state.moves.rest(&mut system.mixer);
    }
    let Some(((block, ..), actor)) = here.filter(|_| state.count != state.heard.0 && !book.is_empty()) else {
        system.odyssey = state;
        return;
    };
    page(system, &mut state);
    let page = state.page;
    // the voice in Odyssey's files is Mario's
    if state.who.0 != actor {
        state.who = (actor, crate::sounds::luigi(system));
        log::debug!("odyssey: {}", if state.who.1 { "Luigi" } else { "Mario" });
        if log::log_enabled!(log::Level::Trace) {
            log::trace!("odyssey: effects {:?}", effects(system, actor));
            if let Some(suit) = suit(system) {
                log::trace!("odyssey: his suit's effects {:?}", effects(system, suit));
            }
        }
    }
    let luigi = state.who.1;
    if page != 0 {
        let borrowed = state.borrows();
        state.quiet.set(system, page, actor, [sounds, sounds && state.cap.is_some(), true, sounds && !luigi, sounds && !luigi && state.cap.is_some(), borrowed]);
    }
    let speed = [0x24, 0x2C].map(|o| f32::from_bits(system.memory.read32(block + o)));
    let speed = speed[0].hypot(speed[1]) / 2.0;
    let rise = f32::from_bits(system.memory.read32(block + 0x28));
    // how far Cappy is from Odyssey's camera, were it here: behind Mario as this one looks, and over him
    let mario = [0, 4, 8].map(|o| f32::from_bits(system.memory.read32(block + o)));
    let (x, z) = crate::freecam::looking(system, actor).unwrap_or((0.0, -1.0));
    let eye = [mario[0] - x * 1160.0, mario[1] + 600.0, mario[2] - z * 1160.0];
    let cappy = state.cap.as_ref().filter(|cap| cap.flew).map_or(mario, |cap| cap.last);
    let far = (0..3).map(|i| (cappy[i] - eye[i]).powi(2)).sum::<f32>().sqrt();
    system.mixer.cappy_at(far);
    let (_, before, inside, shown) = std::mem::replace(&mut state.heard, (state.count, state.name.clone(), state.pipes.inside(), state.shown));
    let mixer = &mut system.mixer;
    if state.pipes.inside() && !inside {
        crate::sounds::event(mixer, &book, "DokanDirectIn", speed);
    } else if before == "DokanReady" && state.name != before && state.name.starts_with("Dokan") && !state.pipes.inside() {
        crate::sounds::event(mixer, &book, "DokanIn", speed);
    }
    // the same coming out
    if state.name != before && ["DokanPlayerOut", "DokanOut", "DokanSideOut"].iter().any(|out| state.name.starts_with(out)) && before != "DokanReady" {
        crate::sounds::event(mixer, &book, "DokanIn", speed);
    }
    if sounds {
        // the splash, by how fast he came down
        let swims = [&before, &state.name].map(|name| name.starts_with("Swim"));
        let fell = std::mem::replace(&mut state.fell, rise);
        match swims {
            [false, true] if !before.is_empty() => crate::sounds::event(mixer, &book, if fell < -20.0 { "PlWaterIn" } else { "PlWaterInMedSlow" }, speed),
            [true, false] if rise > 0.0 => crate::sounds::event(mixer, &book, "PlWaterOut", speed),
            _ => {}
        }
        let action = match (state.shown, state.name.as_str()) {
            ("Catch", _) => if state.caught { "JumpCapCatchAir" } else { "JumpCapCatch" },
            ("SpinJump", _) => "StartSpinJumpL",
            ("" | "loaded", "Rolling") => "RollingStart",
            ("" | "loaded", "RollingAir" | "RollingAirShort" | "JumpSuperStar" | "JumpNote") => "Jump",
            ("" | "loaded", "RunEnd") => "Brake",
            ("" | "loaded", "RopeJump" | "RopeJumpHigh" | "JumpWarpPorter") => "PoleHandStandJump",
            ("" | "loaded", name) if name.starts_with("JumpTrampoline") => "JumpObjectReaction",
            ("" | "loaded", name) => REAL.iter().find(|(own, ..)| *own == name).map_or(name, |(_, there, _)| there),
            (shown, _) => SHOWN.iter().find(|(own, ..)| *own == shown).map_or(shown, |(_, there, _)| there),
        };
        let again = state.shown != shown && !state.shown.is_empty() || state.shown.is_empty() && state.name != before;
        // a jump shown as another ends with that one, it doesn't start over
        state.over = state.name == before && state.name.starts_with("Jump") && state.shown.is_empty() && (state.over || !shown.is_empty());
        // what is left of a spin throw has been heard with its beginning
        if !state.over && !state.shown.starts_with("SpinOut") {
            state.moves.step(mixer, &book, action, again, speed, !luigi);
        }
        let threw = std::mem::take(&mut state.threw);
        let swing = SHOWN.iter().find(|(own, ..)| *own == threw).map_or("", |(_, there, _)| there);
        if !swing.is_empty() || state.swing > 0 {
            state.arm.step(mixer, &book, swing, !swing.is_empty(), speed, !luigi);
        }
        if std::mem::take(&mut state.boosted) {
            crate::sounds::event(mixer, &book, "Accel", speed);
        }
        let out = state.cap.as_ref().is_some_and(|cap| cap.flew);
        if out != state.out {
            crate::sounds::event(mixer, &book, if out { "Throw" } else { "Catch" }, speed);
        }
        state.out = out;
        // nothing goes on over a pause, a death or the end of a level
        state.moves.cap(mixer, &book, if !out || state.idle > 6 || ["Die", "Dead", "Goal", "Demo"].iter().any(|own| state.name.contains(own)) { "" } else if state.shown.starts_with("Bounce") { "Trample" } else { "FlyingWait" });
    }
    system.odyssey = state;
}

/// Mario's moves
fn act(system: &mut System) {
    if !system.odyssey.enabled || system.odyssey.real.is_none() {
        let mut swaps = std::mem::take(&mut system.odyssey.swaps);
        swaps.off(system);
        system.odyssey.swaps = swaps;
        if system.odyssey.page != 0 {
            if let Some((_, ground, _)) = player(system) {
                let (mut hits, page) = (std::mem::take(&mut system.odyssey.hits), system.odyssey.page);
                hits.off(system, page, ground - GROUND);
                crate::hearts::Hearts::off(system, page, ground - GROUND);
                system.odyssey.hits = hits;
            }
        }
        if !std::mem::take(&mut system.odyssey.real_clips).is_empty() {
            system.odyssey.clips = Vec::new();
        }
    }
    if !system.odyssey.enabled {
        if system.odyssey.dusted.take().is_some() {
            if let Some((_, _, at)) = player(system) {
                let suits = suits(system, at - 0x38);
                dust(system, suits, [false; 2]);
            }
        }
        let mut passed = std::mem::take(&mut system.odyssey.passed);
        let_feel(system, &mut passed);
        // switched off w/ Cappy out or in a move of these: Mario gets his own power-up, his cap and the game's animation back
        if system.odyssey.cap.is_some() || !system.odyssey.shown.is_empty() {
            let mut state = std::mem::take(&mut system.odyssey);
            show(system, &mut state, "");
            let place = player(system);
            // a Cappy who is out comes home first
            if let (Some((block, ground, _)), Some(cap)) = (place, state.cap.as_mut()) {
                (cap.round, cap.path, cap.after, cap.held) = (false, None, None, HOLD_STEPS);
                cap.home |= cap.flying > 0;
                let count = system.memory.read32(ground - GROUND + COUNT);
                if count != state.count {
                    state.count = count;
                    self::cap(system, &mut state, block, 0.0, false);
                }
                if state.cap.is_some() {
                    system.odyssey = state;
                    return;
                }
            }
            state.hat.take_off(system);
            give_back(system, &mut state);
            show(system, &mut state, "");
            system.odyssey = state.fresh();
        }
        return;
    }
    let Some((block, ground, name)) = player(system) else {
        // the level is over, with Cappy out maybe: the boomerang is one again, the next level draws it from the same place
        let mut state = std::mem::take(&mut system.odyssey);
        state.hat.take_off(system);
        system.odyssey = state.fresh();
        return;
    };
    {
        let suits = suits(system, name - 0x38);
        let own = system.odyssey.cap.as_ref().map_or_else(|| system.memory.read32(block + FIGURE), |cap| cap.own);
        let out = [true, own != BOOMERANG];
        // now and then all over again: a snapshot brings back the names of its time
        let count = system.memory.read32(ground - GROUND + COUNT) / 64;
        if system.odyssey.dusted != Some((suits, out, count)) {
            dust(system, suits, out);
            system.odyssey.dusted = Some((suits, out, count));
        }
    }
    let mut now = [0u32; 6];
    for (i, word) in now.iter_mut().enumerate() {
        *word = system.memory.read32(block + [0, 4, 8, 0x24, 0x28, 0x2C][i]);
    }
    let mut state = std::mem::take(&mut system.odyssey);
    if state.shown == "loaded" {
        show(system, &mut state, "");
    }
    if state.real.is_some() {
        real(system, &mut state, name - 0x38);
    }
    let down = system.services.hid.input.buttons & (PadState::Y | PadState::X);
    let own = state.cap.as_ref().map_or_else(|| system.memory.read32(block + FIGURE), |cap| cap.own);
    state.suited = state.extras.cappy && state.extras.suits && (2..=SUITS).contains(&own);
    let throws = if state.suited { PadState::X } else { PadState::Y | PadState::X };
    let held = down.intersects(throws);
    let calls = (down - state.pressed).intersects(throws);
    let press = !(down - state.pressed).is_empty();
    let mut threw = false;
    let jumps = system.services.hid.input.buttons.intersects(PadState::A | PadState::B);
    state.hush &= jumps;
    state.late = state.late.saturating_sub(1);
    let cancels = calls && jumps && state.grounded && state.name == "Rolling";
    // a ball in the air, over an edge: every way out of a jump gets him out of it
    let ball = !state.grounded && state.name.starts_with("Rolling");
    let low = ["Squat", "Rolling", "HipDrop", "SwimHipDrop", "SwimLand", "SwimSquat", "SwimDie", "Pole", "WallHit", "Damage", "Reaction", "Dead", "Cannon", "Dokan"].iter().any(|move_| state.name.starts_with(move_));
    state.wanted = if calls && state.cap.is_some() && !low && !state.dive { WANTS } else { state.wanted.saturating_sub(1) };
    let press_ = press;
    // crouch and this one together in the air are a dive: he pounds first, and it isn't a throw
    let crouches = system.services.hid.input.buttons.intersects(CROUCH);
    let pounds = !state.grounded && !ball && !state.dive && crouches && (!state.crouching || state.since_crouch <= EARLY);
    if pounds {
        state.wanted = 0;
    }
    // a throw that began a moment before crouch: the hands weren't quite together
    let together = crouches && !state.crouching && !state.grounded && !state.dive && state.tossed <= TOGETHER;
    state.tossed = state.tossed.saturating_add(1);
    let press = calls || state.wanted > 0 && state.cap.is_none();
    if press && !pounds && state.extras.cappy && state.cap.is_none() && (!low || cancels || ball) && !state.dive && state.idle < 3 {
        let own = system.memory.read32(block + FIGURE);
        let up = !state.grounded;
        if (own < 2 || state.suited && !away(system)) && !(up && state.thrown) {
            if up {
                // breaks off a long jump, like in Odyssey
                if state.name == "JumpBroad" || ball {
                    go(system, ground, FALL);
                    state.roll = None;
                    state.air = None;
                }
                // the game lets a boomerang go in the air once, and forgets to allow the next when it's not the suit he lands in
                if let Some(throws) = pointer(system, ground - GROUND + THROWS_AT).filter(|&throws| system.memory.read32(throws + 0x50) == THROWS_KIND) {
                    system.memory.write8(throws + MAY_THROW, 1);
                }
                // he turns to where the stick points and throws that way, also out of a backflip
                if let Some((x, z)) = stick(system).filter(|(x, z)| x.hypot(*z) > 0.3) {
                    let push = x.hypot(z);
                    for (o, v) in [(0xC, x / push), (0x14, z / push)] {
                        system.memory.write32(block + o, v.to_bits());
                    }
                }
                state.thrown = true;
                state.leap = Some((AIR_THROW, AIR_THROW.rise, f32::from_bits(now[3]).hypot(f32::from_bits(now[5])).min(AIR_THROW.top)));
                state.leapt = 0;
                show(system, &mut state, "");
            }
            state.swing = THROW_STEPS;
            state.wanted = 0;
            threw = true;
            if cancels && go(system, ground, MOVE) {
                log::debug!("odyssey: throw out of a roll");
                state.roll = None;
                state.hush = true;
                state.late = 8;
            }
            system.memory.write32(block + FIGURE, BOOMERANG);
            let buttons = system.services.hid.input.buttons;
            let path = (buttons.intersects(PadState::UP | PadState::DOWN) && state.spin == 0).then(|| {
                let at = [0, 1, 2, 3, 5].map(|i| f32::from_bits(system.memory.read32(block + i * 4)));
                (buttons.intersects(PadState::UP), [at[0], at[1], at[2]], (at[3], at[4]))
            });
            let swing = match path {
                _ if state.spin > 0 && state.real.is_some() => if state.wise < 0.0 { "ThrowSpinR" } else { "ThrowSpinL" },
                _ if state.spin > 0 => "",
                Some((true, ..)) => "ThrowUp",
                Some((false, ..)) => "ThrowDown",
                _ if state.name.starts_with("Swim") && state.real.is_some() => "ThrowSwim",
                _ if up => "ThrowAir",
                _ if cancels && state.real.is_some() => "ThrowRoll",
                _ => "Throw",
            };
            state.cap = Some(Cap { own, round: state.spin > 0, wise: state.wise, path, ..Default::default() });
            state.threw = swing;
            if swing.starts_with("ThrowSpin") {
                state.spin = 0;
                state.swing = SPIN_SWING;
            }
            if !swing.is_empty() {
                show(system, &mut state, "");
                lend(system, &mut state, swing);
            }
            if let Some(actor) = actor(system) {
                let real = state.real.clone();
                let dressed = std::mem::take(&mut system.dress);
                state.hat.put_on(system, actor, dressed.hat().or(real.as_ref().and_then(|real| real.cappy.as_ref())));
                system.dress = dressed;
            }
        }
    }
    // no throw left in the air: he turns round on the spot, which keeps him up as long as a throw does
    let whirls = calls && !threw && !pounds && state.extras.cappy && state.thrown && state.whirl == 0 && !state.grounded && !low && !ball && !state.dive && !state.drill && state.idle < 3;
    if whirls && !state.capture.on() && ["Jump", "Fall"].iter().any(|own| state.name.starts_with(own)) {
        log::debug!("odyssey: turns round in the air");
        if state.name == "JumpBroad" {
            go(system, ground, FALL);
        }
        state.air = None;
        state.leap = Some((AIR_THROW, AIR_THROW.rise, f32::from_bits(now[3]).hypot(f32::from_bits(now[5])).min(AIR_THROW.top)));
        state.leapt = 0;
        state.whirl = 1;
        state.wanted = 0;
        threw = true;
        show(system, &mut state, "");
        let turning = if state.real.is_some() { "Whirl" } else { "Spin" };
        show(system, &mut state, turning);
    }
    let press = press_;
    state.since_press = if press { 0 } else { state.since_press.saturating_add(1) };
    turn(system, &mut state);
    // pressed a moment before the pound counts too
    if threw {
        state.since_press = 99;
        state.tossed = 0;
    }
    if together {
        state.since_press = 0;
    }
    if state.since_press <= EARLY && matches!(state.name.as_str(), "HipDropStart" | "HipDrop") && !state.dive && go(system, ground, FALL) {
        state.dive = true;
        state.leap = Some((DIVE, DIVE.rise, DIVE.speed));
        let front = [3, 5].map(|i| f32::from_bits(system.memory.read32(block + i * 4)));
        let length = front[0].hypot(front[1]).max(0.01);
        let front = (front[0] / length, front[1] / length);
        state.air = Some(Air::new((front.0 * DIVE.speed, front.1 * DIVE.speed), front, STEER_DIVE));
        state.leapt = 0;
        state.since_press = 99;
        log::debug!("odyssey: dive");
        show(system, &mut state, "Dive");
    }
    if state.since_jump == 0 && !state.grounded {
        if let Some(one) = helmet(system, ground) {
            log::debug!("odyssey: jump pressed in the air w/ a box on ({one:X}, {:X}), {}", system.memory.read32(one), state.name);
            // out of a backflip or a long jump too, like out of any other: those would keep him to themselves
            if ["JumpBack", "JumpBroad", "JumpTurn", "WallJump"].iter().any(|own| state.name.starts_with(own)) && go(system, ground, FALL) {
                (state.leap, state.air, state.broad) = (None, None, 0);
                show(system, &mut state, "");
            }
        }
    }
    // the only jump out of a roll is a long one, with or without crouch
    if state.since_jump == 0 && state.name == "Rolling" && state.grounded && !state.hush && go(system, ground, BROAD) {
        log::debug!("odyssey: long jump out of a roll");
        state.roll = None;
    }
    // a roll out of a pound, as long as crouch is held
    if state.since_press <= EARLY && state.pounded > 0 && state.grounded && !state.dive && !state.drill && system.services.hid.input.buttons.intersects(CROUCH) && ["HipDropLand", "Land", "Squat", "Move", "Wait"].iter().any(|own| state.name.starts_with(own)) && go(system, ground, ROLL) {
        let front = [3, 5].map(|i| f32::from_bits(system.memory.read32(block + i * 4)));
        let to = stick(system).filter(|to| to.0.hypot(to.1) > 0.3).unwrap_or((front[0], front[1]));
        let length = to.0.hypot(to.1).max(0.01);
        log::debug!("odyssey: roll out of a pound");
        (now[3], now[5]) = ((to.0 / length * ROLL_BOOST).to_bits(), (to.1 / length * ROLL_BOOST).to_bits());
        system.memory.write32(block + 0x24, now[3]);
        system.memory.write32(block + 0x2C, now[5]);
        state.run = ROLL_BOOST;
        state.roll = Some((ROLL_BOOST, 0));
        state.rolled = 0;
        (state.pounded, state.drilled) = (0, 0);
        state.since_press = 99;
        state.boosted = true;
        hop(system, &mut state);
        puff(system, &state, "DashStart");
    }
    state.pressed = down;
    let jump = system.services.hid.input.buttons.intersects(PadState::A | PadState::B);
    if jump && !state.jumping {
        state.catching = state.since_catch <= CATCH_STEPS;
    }
    state.since_jump = if jump && !state.jumping { 0 } else { state.since_jump.saturating_add(1) };
    if jump {
        state.pushed_for = if state.jumping { state.pushed_for.saturating_add(1) } else { 1 };
    }
    state.jumping = jump;
    let crouch = system.services.hid.input.buttons.intersects(CROUCH);
    state.since_crouch = if crouch && !state.crouching { 0 } else { state.since_crouch.saturating_add(1) };
    state.crouching = crouch;
    state.veil = !state.grounded && (state.dive || state.veil && crouch);
    if !state.tries.is_empty() {
        state.frame += 1;
        if let Some(&(_, name)) = state.tries.iter().rev().find(|(at, _)| state.frame >= *at) {
            show(system, &mut state, name);
        }
    }
    // Cappy goes by the game's steps, Mario may stand still while he flies
    let count = system.memory.read32(ground - GROUND + COUNT);
    let stepped = count != state.count;
    // the game's own landing begins a step later and ends what was shown before
    if stepped && state.settles > 0 {
        state.settles -= 1;
        if state.settles + 1 == SETTLES {
            puff(system, &state, "HipDropLand");
        }
    }
    if state.shown == "DrillLand" && stepped {
        if state.settles == 0 || !["Fall", "Land", "Squat", "Wait"].iter().any(|own| state.name.starts_with(own)) || !state.grounded && state.settles + 2 < SETTLES {
            show(system, &mut state, "");
        }
    }
    if state.whirl > 0 && stepped {
        state.whirl += 1;
        if state.whirl == WHIRL_STEPS && matches!(state.shown, "Whirl" | "Spin") {
            show(system, &mut state, "");
        }
    }
    if stepped {
        state.pounded = if state.name == "HipDrop" { POUND_ROLL } else { state.pounded.saturating_sub(1) };
        state.flip = state.flip.saturating_sub(1);
        state.turned = state.turned.saturating_add(1);
    }
    state.count = count;
    state.idle = if stepped { 0 } else { state.idle.saturating_add(1) };
    if stepped {
        state.returned = state.returned.saturating_sub(1);
    }
    // the level is over in the middle of a throw: the game would keep the suit he only borrowed, and he'd wear it on the map
    if state.idle >= 4 && system.memory.read32(block + FIGURE) == BOOMERANG {
        if let Some(own) = state.cap.as_ref().filter(|cap| cap.flying < LENT).map(|cap| cap.own) {
            system.memory.write32(block + FIGURE, own);
            state.returned = RETURNED;
        }
    }
    // a text comes up: the game holds him where he is, but not his animation
    if state.idle == 8 && ["Spin", "SpinR"].contains(&state.shown) {
        state.spin = 0;
        show(system, &mut state, "");
    }
    let input = system.services.hid.input;
    let menu = input.buttons.intersects(PadState::START | PadState::SELECT) || input.touch.is_some();
    state.since_menu = if menu { 0 } else { state.since_menu.saturating_add(1) };
    if stepped && state.grounded && state.roll.is_none() && ["Move", "Run", "Walk", "Dash"].iter().any(|own| state.name.starts_with(own)) {
        stride(system, name - 0x38, state.run);
        if state.real.is_some() {
            gait(system, name - 0x38, state.run);
        }
    }
    // the game stands still and nobody paused it: a scene, where Mario has his cap on. It's back in the air after
    state.stirred = if state.idle >= SCENE { 0 } else { state.stirred.saturating_add(u32::from(stepped)) };
    if state.stirred > 5 {
        state.hat.away(system, false);
    } else if state.idle == SCENE && state.since_menu > SCENE + 20 {
        state.hat.away(system, true);
    }
    if stepped {
        state.since_catch = state.since_catch.saturating_add(1);
        state.swing = state.swing.saturating_sub(1);
        if state.swing == 0 {
            if state.shown.starts_with("SpinOut") {
                show(system, &mut state, "");
            }
            give_back(system, &mut state);
        }
    }
    // the level is over for him, and so is that
    if state.capture.on() && ["Goal", "Die", "Dead", "Demo", "Dokan"].iter().any(|own| called(system, name).starts_with(own)) {
        let mut capture = std::mem::take(&mut state.capture);
        page(system, &mut state);
        puff(system, &state, "Appear");
        capture.vanish(system);
        capture.end(system);
        state.capture = capture;
        // Cappy flies again, so he can come home
        if let Some(keeper) = boomerang(system).and_then(|at| pointer(system, at - THROWN_AT + 0x2C)) {
            system.memory.write32(keeper + 8, FLY);
        }
    }
    // at the flagpole everything is the game's: no spin, no dive, no sound goes on, and Cappy is back
    if called(system, name).starts_with("Goal") {
        if state.cap.is_some() || !state.shown.is_empty() || !state.lent.is_empty() {
            log::debug!("odyssey: at the flagpole");
        }
        if let Some(cap) = state.cap.as_mut() {
            (cap.round, cap.path, cap.after, cap.held, cap.home) = (false, None, None, HOLD_STEPS, true);
        }
        if stepped && state.cap.is_some() {
            self::cap(system, &mut state, block, 0.0, false);
        }
        give_back(system, &mut state);
        show(system, &mut state, "");
        (state.leap, state.air, state.roll) = (None, None, None);
        (state.dive, state.drill, state.skid, state.unroll, state.veil) = (false, false, false, false, false);
        (state.spin, state.swing, state.flip) = (0, 0, 0);
        state.name = called(system, name);
        state.run = 0.0;
        state.last = now;
        system.odyssey = state;
        return;
    }
    if stepped && ride(system, &mut state, block, ground, name, &mut now) {
        system.odyssey = state;
        return;
    }
    if state.real.is_some() {
        page(system, &mut state);
        if state.extras.hearts {
            let page = state.page;
            state.hearts.frame(system, page, ground - GROUND);
            if stepped {
                state.hearts.step(system, page);
            }
            // whatever he has on he takes off, and small he grows
            let own = state.cap.as_ref().map_or_else(|| system.memory.read32(block + FIGURE), |cap| cap.own);
            let free = ["Wait", "Move", "Run", "Walk", "Jump", "Fall", "Land", "Dash", "Brake", "Squat", "Swim"].iter().any(|own| state.name.starts_with(own));
            if stepped && own != 0 && free {
                wear(system, &mut state, block, name, 0);
            }
        } else {
            crate::hearts::Hearts::off(system, state.page, ground - GROUND);
        }
        if state.hits.step(system, state.page, ground - GROUND) && !state.capture.wading && state.won.is_none() && !system.spark.has_him() && !system.zips.has_him() && !system.dots.has_him() && !state.rescue.flies() {
            hurt(system, &mut state, block, ground, name);
        }
        if stepped && state.won.is_some() && win(system, &mut state, block, ground, name, &mut now) {
            system.odyssey = state;
            return;
        }
        // knocked into a pit he's caught too
        if stepped && state.hurt.is_some() && (rescue(system, &mut state, block, ground, name, &mut now) || reel(system, &mut state, block, ground, name, &mut now)) {
            system.odyssey = state;
            return;
        }
    }
    if state.real.is_none() && state.extras.daredevil {
        page(system, &mut state);
        if state.hits.step(system, state.page, ground - GROUND) {
            crate::hits::die(system, ground - GROUND);
        }
    }
    if stepped && rescue(system, &mut state, block, ground, name, &mut now) {
        system.odyssey = state;
        return;
    }
    if stepped && (state.extras.pipes || state.extras.cannons) {
        let name = called(system, name);
        let at = [now[0], now[1], now[2]].map(f32::from_bits);
        let mut pipes = std::mem::take(&mut state.pipes);
        page(system, &mut state);
        let shows = if state.page != 0 { pipes.step(system, state.page, at, &state.name, &name, [state.extras.pipes, state.extras.cannons]) } else { None };
        state.pipes = pipes;
        if let Some(pose) = shows {
            show(system, &mut state, pose);
            state.leap = None;
            state.dive = false;
            state.drill = false;
            state.roll = None;
            state.name = name;
            state.last = now;
            system.odyssey = state;
            return;
        }
        if state.name.starts_with("Dokan") && matches!(state.shown, "HipDrop" | "Rolling") {
            show(system, &mut state, "");
        }
    }
    if stepped && ledge(system, &mut state, block, ground, name, &mut now) {
        system.odyssey = state;
        return;
    }
    let out = state.cap.as_ref().is_some_and(|cap| cap.flew);
    let ball = !state.grounded && state.name.starts_with("Rolling");
    state.balled = if ball && !state.crouching { state.balled + u32::from(stepped) } else { 0 };
    // off an edge the hop he starts with is over, he goes on turning
    if stepped && ball && state.shown == "RollStart" {
        show(system, &mut state, "");
    }
    // once he threw in the air he turns to the stick, and a dive goes where he looks by then: also back at Cappy out of a backflip
    let airs = state.thrown && !state.grounded && !state.dive && !state.drill && ["Jump", "Fall", "Boomerang"].iter().any(|own| state.name.starts_with(own));
    if stepped && airs {
        let front = [0xC, 0x14].map(|o| f32::from_bits(system.memory.read32(block + o)));
        match stick(system).filter(|(x, z)| x.hypot(*z) > 0.3) {
            Some(to) if front[0].hypot(front[1]) > 0.01 => {
                let (x, z) = state.air_turn.step((front[0], front[1]), to);
                for (o, v) in [(0xC, x), (0x14, z)] {
                    system.memory.write32(block + o, v.to_bits());
                }
            }
            _ => state.air_turn = AirTurn::default(),
        }
    } else if stepped {
        state.air_turn = AirTurn::default();
    }
    // pressing crouch anew pounds out of a ball, letting go of it opens it
    if stepped && ball && !state.dive && (state.since_crouch <= EARLY && state.crouching || state.balled > UNBALL) {
        let to = if state.crouching { HIP_DROP } else { FALL };
        if go(system, ground, to) {
            log::debug!("odyssey: out of the ball in the air");
            state.roll = None;
            state.balled = 0;
        }
    }
    // the game has no ground pound right after a throw in the air, Odyssey does, and the dive comes out of it
    if stepped && out && !state.grounded && !state.dive && !state.drill && (3..EARLY + 2).contains(&state.since_crouch) && ["Jump", "Fall"].iter().any(|own| state.name.starts_with(own)) && go(system, ground, HIP_DROP) {
        log::debug!("odyssey: pound after a throw");
        // the rest of the throw would cover it
        state.swing = 0;
        give_back(system, &mut state);
        state.shown = "Throw";
        show(system, &mut state, "");
        state.leap = None;
        state.air = None;
        state.since_crouch = 99;
    }
    // also when he doesn't get anywhere: spinning on the spot he stands still for the game
    if stepped && state.spin > 0 {
        state.spin -= 1;
        if state.spin == 0 && matches!(state.shown, "Spin" | "SpinR") {
            show(system, &mut state, "");
        }
    }
    let off = stepped && cap(system, &mut state, block, f32::from_bits(now[4]), held);
    let pops = std::mem::take(&mut state.pops);
    if (off || pops) && !state.name.starts_with("Swim") {
        let ground_ = state.grounded || pops;
        log::debug!("odyssey: off the cap{}", if ground_ { " on the ground" } else { "" });
        let leap = if ground_ { CAP_JUMP_GROUND } else { CAP_JUMP };
        state.leap = Some((leap, leap.rise, f32::from_bits(now[3]).hypot(f32::from_bits(now[5]))));
        state.leapt = 0;
        state.bounced = !ground_ && !pops;
        state.thrown = false;
        state.whirl = 0;
        state.dive = false;
        state.drill = false;
        // he comes back right after
        if let Some(cap) = state.cap.as_mut() {
            (cap.home, cap.quick, cap.held, cap.after) = (true, true, HOLD_STEPS.saturating_sub(8), None);
        }
        if ground_ {
            go(system, ground, FALL);
            state.grounded = false;
            state.roll = None;
        }
        state.spin = 0;
        show(system, &mut state, "");
        // over him in a roll he somersaults, off a dive it's a jump like any other
        show(system, &mut state, if ground_ { "Bounce" } else { "BounceAir" });
    } else if out && state.cap.is_none() {
        state.since_catch = 0;
        if state.real.is_some() && state.grounded && state.name == "Wait" && state.shown.is_empty() {
            show(system, &mut state, "CatchCap");
        }
    }
    // after a triple jump he throws his arms up, if he's left standing
    if stepped {
        state.flipped = if state.shown == "Flip" { 5 } else { state.flipped.saturating_sub(1) };
        state.proud = state.proud.saturating_add(1);
    }
    if state.shown == "Proud" && (state.proud >= PROUD_STEPS || pushed(system) || jump || crouch || held || !["Land", "Wait", "Move", "Run", "Brake"].iter().any(|own| called(system, name).starts_with(own))) {
        show(system, &mut state, "");
    }
    if stepped {
        rest(system, &mut state, block, name, jump || crouch || held);
    }
    if state.shown == "CatchCap" && (state.since_catch >= 6 || state.name != "Wait") {
        show(system, &mut state, "");
    }
    // caught in the air and jumping right then
    if stepped && state.since_catch <= CATCH_STEPS && state.since_jump <= EARLY && !state.grounded && !state.caught && !state.dive && ["Jump", "Fall"].iter().any(|own| state.name.starts_with(own)) {
        log::debug!("odyssey: jump off the catch");
        state.leap = Some((CATCH_JUMP, CATCH_JUMP.rise, f32::from_bits(now[3]).hypot(f32::from_bits(now[5]))));
        state.leapt = 0;
        state.caught = true;
        state.thrown = false;
        state.whirl = 0;
        state.since_catch = 99;
        show(system, &mut state, "");
        show(system, &mut state, "Catch");
    }
    // hanging in the water before a pound he doesn't move at all
    // nor does he once he got up from a bump against a wall: what he does next counts all the same, else Cappy waits for a step
    if now != state.last || stepped && (state.name == "SwimHipDropStart" || ![state.name.as_str(), "DashSign"].contains(&called(system, name).as_str())) {
        log::trace!("odyssey: at {:.1} {:.1} {:.1}, {}", f32::from_bits(now[0]), f32::from_bits(now[1]), f32::from_bits(now[2]), state.name);
        let [mut vx, mut vy, mut vz] = [now[3], now[4], now[5]].map(f32::from_bits);
        // thrown off the ground by Cappy he's still on it for the game
        let vaults = state.leapt == 0 && matches!(state.leap, Some((leap, ..)) if leap == CAP_JUMP_GROUND);
        let grounded = system.memory.read8(ground) == 1 && !vaults;
        let name = called(system, name);
        if name != state.name {
            let node = system.memory.read32(ground - GROUND + 0x48);
            let node = system.memory.read32(node).wrapping_sub(ground - GROUND);
            log::debug!("odyssey: {} -> {name}, state {node:X}, rising {vy:.1}, {:.1} over the ground", state.name, vx.hypot(vz));
            // a leap goes on through a change of animation in the air
            if let Some(new) = leap(&state.name, &name) {
                state.leap = Some((new, new.rise, new.speed));
                state.leapt = 0;
                let broadly = std::mem::replace(&mut state.broadly, new == LONG_JUMP);
                if new == POUND_JUMP {
                    show(system, &mut state, "PoundJump");
                }
                if new == LONG_JUMP {
                    // three in a row look and sound different, when each comes within 15 of Odyssey's frames
                    state.broad = if state.since_landing <= BROAD_STEPS && broadly { (state.broad + 1) % 3 } else { 0 };
                    if state.real.is_some() && state.broad > 0 {
                        let name = ["", "Broad2", "Broad3"][state.broad];
                        show(system, &mut state, name);
                    }
                }
            } else if name.starts_with("Jump") && state.grounded && state.catching && state.since_jump <= EARLY && state.spin == 0 && state.flip == 0 {
                log::debug!("odyssey: jump off the catch on the ground");
                state.leap = Some((CATCH_JUMP, CATCH_JUMP.rise, vx.hypot(vz)));
                state.leapt = 0;
                state.since_catch = 99;
                state.catching = false;
                show(system, &mut state, "Catch");
            } else if name.starts_with("Jump") && state.flip > 0 && (state.grounded || state.name == "Wait") && (state.skid || vx.hypot(vz) < 2.0) {
                // still sliding, or just stopped: off the other way
                let over = SIDE_FLIP.speed;
                (vx, vz) = (-state.way.0 * over, -state.way.1 * over);
                for (i, v) in [(3usize, vx), (5, vz)] {
                    now[i] = v.to_bits();
                    system.memory.write32(block + [0, 4, 8, 0x24, 0x28, 0x2C][i], now[i]);
                }
                for (o, v) in [(0xC, -state.way.0), (0x14, -state.way.1)] {
                    system.memory.write32(block + o, v.to_bits());
                }
                state.leap = Some((SIDE_FLIP, SIDE_FLIP.rise, over));
                state.leapt = 0;
                state.skid = false;
                show(system, &mut state, "");
                show(system, &mut state, "JumpTurn");
            } else if name.starts_with("Jump") && state.flip > 0 && state.grounded && vx * state.way.0 + vz * state.way.1 < -0.3 * vx.hypot(vz) {
                state.leap = Some((SIDE_FLIP, SIDE_FLIP.rise, SIDE_FLIP.speed));
                state.leapt = 0;
                show(system, &mut state, "JumpTurn");
            } else if name.starts_with("Jump") && state.spin > 0 && state.grounded {
                let over = vx.hypot(vz).min(SPIN_JUMP.top);
                state.leap = Some((SPIN_JUMP, SPIN_JUMP.rise, over));
                state.leapt = 0;
                show(system, &mut state, "SpinJump");
            } else if name == "HipDropStart" && state.shown == "SpinJump" && go(system, ground, FALL) {
                state.leap = Some((SPIN_FALL, SPIN_FALL.rise, 0.0));
                state.drill = true;
                state.spin = 0;
                state.leapt = 0;
                let falls = if state.wise < 0.0 && state.real.is_some() { "SpinFallR" } else { "SpinFall" };
                show(system, &mut state, falls);
            }
            if matches!(state.shown, "Broad2" | "Broad3" | "Flip" | "SpinJump" | "JumpTurn" | "Catch" | "Whirl" | "PoundJump" | "LedgeJump" | "Bounce" | "BounceAir" | "Spin" | "SpinR") && !["Fall", "Jump"].iter().any(|own| name.starts_with(own)) && !(state.shown.starts_with("Spin") && state.shown.len() < 6 && ["Move", "Wait", "Turn", "Brake"].iter().any(|own| name.starts_with(own))) && !state.drill {
                show(system, &mut state, "");
                state.spin = 0;
            }
            // up from a slide, into a wall or hit: the game's move and its animation again
            if state.dive && !["Fall", "Land", "Hip", "Jump"].iter().any(|own| name.starts_with(own)) || state.dive && state.grounded && name.starts_with("Jump") {
                state.dive = false;
                show(system, &mut state, "");
            }
            state.name = name;
        }
        state.drilled = state.drilled.saturating_sub(1);
        let deep = state.name.starts_with("Swim") && !["SwimDieOver", "SwimLand", "SwimSquat", "SwimHipDropLand", "SwimBlowDown", "SwimReaction", "SwimTrampoline"].iter().any(|own| state.name.starts_with(own));
        if deep && !grounded && crate::swim::fits(system) {
            (state.leap, state.air, state.roll) = (None, None, None);
            (state.dive, state.drill) = (false, false);
            swim(system, &mut state, block, ground, &mut now);
            state.grounded = false;
            state.last = now;
            system.odyssey = state;
            return;
        }
        if state.shown == "SwimDash" {
            show(system, &mut state, "");
        }
        state.swim.over();
        if grounded && vy < 5.0 {
            let mut drills = false;
            // down from a long jump with crouch held he rolls on, as fast as he flew
            let rolls = !state.grounded && state.crouching && !state.dive && matches!(state.leap, Some((leap, ..)) if leap == LONG_JUMP);
            let speed = vx.hypot(vz);
            state.leap = None;
            if rolls && speed > 10.0 && go(system, ground, ROLL) {
                log::debug!("odyssey: long jump lands, rolls on at {speed:.0}");
                state.roll = Some((speed.min(ROLL_MAX), 0));
                state.run = speed.min(ROLL_MAX);
            }
            if state.drill {
                log::debug!("odyssey: down out of a spin");
                state.drilled = DRILL_STEPS;
                drills = true;
                state.pounded = POUND_ROLL;
            }
            state.drill = false;
            if matches!(state.shown, "Broad2" | "Broad3" | "Flip" | "SpinJump" | "JumpTurn" | "Catch" | "Whirl" | "PoundJump" | "LedgeJump" | "Bounce" | "BounceAir" | "SpinFall" | "SpinFallR") || matches!(state.shown, "Spin" | "SpinR") && state.spin == 0 {
                show(system, &mut state, "");
            }
            // he lands out of it in his own way, until he does something else
            if drills {
                state.settles = SETTLES;
                if state.real.is_some() {
                    show(system, &mut state, "DrillLand");
                }
            }
            if state.dive {
                // Odyssey has no slide: with crouch held it goes on as a roll, with the stick he runs on at that speed, else he stops
                let input = system.services.hid.input;
                let push = input.circle_x.hypot(input.circle_y) > 0.5;
                let rolls = input.buttons.intersects(CROUCH) && go(system, ground, ROLL);
                state.dive = false;
                state.leap = None;
                show(system, &mut state, "");
                let speed = if rolls { DIVE.speed } else if push { state.run.min(DIVE.speed) } else { 0.0 };
                log::debug!("odyssey: dive lands, {}", if rolls { "rolls on" } else if push { "runs on" } else { "stops" });
                if rolls {
                    state.roll = Some((ROLL_SPEED, 0));
                }
                let front = [3, 5].map(|i| f32::from_bits(system.memory.read32(block + i * 4)));
                let length = front[0].hypot(front[1]).max(0.01);
                (now[3], now[5]) = ((front[0] / length * speed).to_bits(), (front[1] / length * speed).to_bits());
                system.memory.write32(block + 0x24, now[3]);
                system.memory.write32(block + 0x2C, now[5]);
                state.run = speed;
                state.grounded = true;
                state.since_landing = 0;
                state.last = now;
                system.odyssey = state;
                return;
            }
        }
        // down a wall he slides slowly at first
        if !grounded && vy < 5.0 && ["WallKeep", "WallSlide"].iter().any(|own| state.name.starts_with(own)) {
            state.slide = (state.slide - WALL_SLIDE.0).max(-WALL_SLIDE.1);
            vy = state.slide;
            now[4] = vy.to_bits();
            system.memory.write32(block + 0x28, now[4]);
            state.leap = None;
        } else {
            state.slide = 0.0;
        }
        if grounded && vy < 5.0 && state.flipped > 0 && (state.name.starts_with("Land") || state.name == "Wait") && state.shown.is_empty() && !pushed(system) && !jump && !crouch && !held {
            state.flipped = 0;
            state.proud = 0;
            show(system, &mut state, "Proud");
        }
        if grounded {
            state.bounced = false;
            state.thrown = false;
            state.whirl = 0;
            state.caught = false;
        }
        if state.dive && !grounded == !state.grounded {
            let moved = (f32::from_bits(now[0]) - f32::from_bits(state.last[0])).hypot(f32::from_bits(now[2]) - f32::from_bits(state.last[2]));
            if state.run > 15.0 && moved < state.run * 0.4 {
                log::debug!("odyssey: dive into something, {moved:.1} of {:.1}", state.run);
                state.dive = false;
                state.leap = None;
                state.air = None;
                state.run = 0.0;
                show(system, &mut state, "");
                // head first into a wall: the game's own bump, stars and all
                if go(system, ground, WALL_HIT) {
                    for i in [3, 5] {
                        now[i] = 0;
                        system.memory.write32(block + [0, 4, 8, 0x24, 0x28, 0x2C][i], 0);
                    }
                }
            }
        }
        // out of a backflip or another special jump into a wall he can slide down it like out of any other, as soon as he falls
        // and the stick is pushed at the wall, whichever way he looks: Odyssey's own rule. The game's fall does the rest
        if !grounded && !state.grounded && !state.dive && !state.drill && vy < 0.0 && state.leapt > 4 && matches!(&state.leap, Some((leap, ..)) if [BACKFLIP, SIDE_FLIP, POUND_JUMP, SPIN_JUMP, LONG_JUMP].contains(leap)) {
            let at = [0, 1, 2].map(|i| f32::from_bits(now[i]));
            let toward = stick(system).filter(|to| to.0.hypot(to.1) > WALL_PUSH).map(|to| (to.0 / to.0.hypot(to.1), to.1 / to.0.hypot(to.1)));
            let collider = system.memory.read32(ground - GROUND + 8);
            let wall = toward.and_then(|to| {
                let near = state.rescue.walls().around(system, collider, [at[0], at[1] + WALL_UP, at[2]], WALL_NEAR + 60.0);
                if log::log_enabled!(log::Level::Trace) {
                    log::trace!("odyssey: walls {:?}", [0.0, 30.0, 60.0, 90.0, 120.0].map(|up| near.hit([at[0], at[1] + up, at[2]], [to.0 * 110.0, 0.0, to.1 * 110.0]).map(|(part, _)| part * 110.0)));
                }
                near.hit([at[0], at[1] + WALL_UP, at[2]], [to.0 * WALL_NEAR, 0.0, to.1 * WALL_NEAR]).map(|(_, front)| front)
                    .filter(|front| front[1].abs() < 0.3 && -(front[0] * to.0 + front[2] * to.1) > WALL_FACING * front[0].hypot(front[2]))
            });
            if let Some(front) = wall.filter(|_| go(system, ground, FALL)) {
                log::debug!("odyssey: into a wall out of {}", state.name);
                let length = front[0].hypot(front[2]);
                for (o, v) in [(0xC, -front[0] / length), (0x14, -front[2] / length)] {
                    system.memory.write32(block + o, v.to_bits());
                }
                state.leap = None;
                state.jump = 0;
                show(system, &mut state, "");
            }
        }
        // a pound ends the jump it comes out of: he hangs there for the flip and drops at full speed
        if matches!(state.name.as_str(), "HipDropStart" | "HipDrop") && !state.dive && !state.drill && !grounded {
            state.leap = None;
            state.air = None;
            state.owed = 0.0;
            if state.name == "HipDrop" && (-88.0..-20.0).contains(&vy) {
                vy = POUND_FALL;
                system.memory.write32(block + 0x28, vy.to_bits());
                now[4] = vy.to_bits();
            }
        }
        // over the ground in the air it goes Odyssey's way, whichever jump it is
        let steering = match &state.leap {
            Some((leap, ..)) if *leap == DIVE => Some(STEER_DIVE),
            _ if state.dive => Some(STEER_DIVE),
            Some((leap, ..)) if *leap == LONG_JUMP => Some(STEER_LONG),
            Some((leap, ..)) if [WALL_JUMP, SPIN_FALL].contains(leap) => None,
            Some((leap, ..)) if [BACKFLIP, POUND_JUMP].contains(leap) => Some(STEER_FLIP),
            Some((leap, ..)) if *leap == SIDE_FLIP => Some(STEER_SIDE_FLIP),
            Some((leap, ..)) if *leap == SPIN_JUMP => Some(STEER_SPIN),
            Some((leap, ..)) if *leap == AIR_THROW => Some(STEER_THROW),
            Some(_) => Some(STEER),
            None => ["Jump", "Fall", "Boomerang"].iter().any(|own| state.name.starts_with(own)).then_some(STEER),
        };
        let off = !grounded || vy > 20.0 && state.leap.is_some();
        let steering = steering.filter(|_| off && !state.drill && (state.name != "JumpBroad" || matches!(&state.leap, Some((leap, ..)) if *leap == LONG_JUMP)));
        let before = [state.last[0], state.last[2]].map(f32::from_bits);
        let far = (0..3).any(|i| (f32::from_bits(now[i]) - f32::from_bits(state.last[i])).abs() > FLUNG);
        state.flung = !grounded && (far || state.flung) && state.leap.is_none() && ["Jump", "Fall"].iter().any(|own| state.name.starts_with(own));
        if state.flung {
            log::trace!("odyssey: flung, {vx:.1} {vy:.1} {vz:.1}, {}", state.name);
        }
        let steering = steering.filter(|_| !state.flung);
        match steering {
            None => state.air = None,
            Some(steering) => {
                let facing = (f32::from_bits(system.memory.read32(block + 0xC)), f32::from_bits(system.memory.read32(block + 0x14)));
                let mut air = match state.air {
                    Some(mut air) => {
                        // something in the way, a wall most of all: on w/ what's left
                        let moved = (f32::from_bits(now[0]) - before[0], f32::from_bits(now[2]) - before[1]);
                        let fast = air.speed.0.hypot(air.speed.1);
                        if !state.dive && fast > 6.0 && (moved.0 * air.speed.0 + moved.1 * air.speed.1) / fast < fast * 0.5 {
                            air.speed = moved;
                        }
                        if air.steering == steering && state.leapt != 0 || state.leap.is_none() && air.steering == steering { air } else { Air::new(air.speed, facing, steering) }
                    }
                    None => {
                        let start = match &state.leap {
                            Some((leap, ..)) if *leap == BACKFLIP => (-facing.0 * BACKFLIP.speed, -facing.1 * BACKFLIP.speed),
                            Some((leap, ..)) if *leap == POUND_JUMP => (0.0, 0.0),
                            Some((leap, ..)) if *leap == LONG_JUMP => {
                                // four of Odyssey's a frame on top of the run, within bounds
                                let over = (vx.hypot(vz).max(state.run) + 8.0).clamp(LONG_JUMP.speed, LONG_JUMP.top);
                                (facing.0 * over, facing.1 * over)
                            }
                            // he had this much running, the game may have taken some off for the jump
                            _ if state.grounded && vx.hypot(vz) > 0.5 && state.run > vx.hypot(vz) => (vx / vx.hypot(vz) * state.run, vz / vx.hypot(vz) * state.run),
                            _ => (vx, vz),
                        };
                        Air::new(start, facing, steering)
                    }
                };
                let most = match &state.leap {
                    Some((leap, ..)) if state.leapt == 0 && [AIR_THROW, CAP_JUMP, CAP_JUMP_GROUND, SIDE_FLIP, SPIN_JUMP].contains(leap) => if *leap == SIDE_FLIP { leap.speed } else { leap.top },
                    _ => AIR_MAX,
                };
                let fast = air.speed.0.hypot(air.speed.1);
                if fast > most {
                    air.speed = (air.speed.0 / fast * most, air.speed.1 / fast * most);
                    air.base = most.max(steering.base);
                }
                if let Some(stick) = stick(system) {
                    air.step(stick);
                }
                (now[3], now[5]) = (air.speed.0.to_bits(), air.speed.1.to_bits());
                system.memory.write32(block + 0x24, now[3]);
                system.memory.write32(block + 0x2C, now[5]);
                if steering == STEER_DIVE {
                    // and he looks where he dives
                    for (o, v) in [(0xC, air.front.0), (0x14, air.front.1)] {
                        system.memory.write32(block + o, v.to_bits());
                    }
                }
                state.air = Some(air);
            }
        }
        let (vx, vz) = (f32::from_bits(now[3]), f32::from_bits(now[5]));
        if let Some((leap, rise, over)) = state.leap {
            // the game takes off what it does each step, so that much more goes in; anything else it did means a ceiling or a hit
            let took = f32::from_bits(state.last[4]) - vy;
            let started = state.leapt == 0;
            if leap == AIR_THROW && state.leapt >= THROW_STEPS {
                // the throw is over, he falls as before
                state.leap = None;
            } else if !started && !(-1.0..10.0).contains(&took) && vy > -44.0 {
                log::debug!("odyssey: leap over, the game says {vy:.1}");
                state.leap = None;
            } else {
                let _took = if started { 0.0 } else { took.max(0.0) };
                let moved = f32::from_bits(now[1]) - f32::from_bits(state.last[1]);
                // off the ground the game has done the first step already, its own way
                let done = started && moved > 10.0 && [LONG_JUMP, BACKFLIP, SIDE_FLIP, WALL_JUMP, POUND_JUMP, SPIN_JUMP].contains(&leap);
                let (rise, before) = if done { (leap.rise - leap.gravity * 0.75, false) } else { (rise, started) };
                if before {
                    // off the ground the game's own first step was that much smaller
                    state.owed = if leap == CATCH_JUMP && (20.0..leap.rise).contains(&moved) { leap.rise - moved } else { 0.0 };
                } else {
                    state.owed = (if started { 0.0 } else { state.owed } + rise - moved).clamp(-60.0, 60.0);
                }
                state.leapt = if started { 1 } else { state.leapt + 1 };
                let holding = state.leapt <= leap.hold && state.jumping;
                // its brake for a button let go comes after the move, only what goes before it has to be made up for
                let took = if done { 3.8 } else if started { 0.0 } else { (f32::from_bits(state.last[4]) - moved).clamp(0.0, 4.0) };
                if leap.hold > 0 && rise == leap.rise && !state.jumping && state.leapt <= leap.hold + 1 {
                    // he rises for as many frames as the button was down, at least one: what was too much comes off
                    let much = (2 * state.leapt).min(2 * leap.hold + 2).saturating_sub(state.pushed_for.max(1));
                    state.owed -= much as f32 * leap.rise / 2.0;
                    log::debug!("odyssey: a short jump, {} frames, {much} too many", state.pushed_for);
                }
                // two of Odyssey's frames are one step here, and gravity comes in with the first
                let pull = if rise == leap.rise { 0.75 } else { 1.0 };
                let next = if holding { rise } else { (rise - leap.gravity * pull * if state.extras.floaty { FLOATY } else { 1.0 }).max(if state.extras.floaty { FLOATY_CAP } else if leap == SPIN_FALL { SPIN_FALL_CAP } else { FALL_CAP }) };
                vy = next + took + state.owed * 0.3;
                let stick = system.services.hid.input;
                let push = stick.circle_x.hypot(stick.circle_y).min(1.0);
                let over = if state.dive { leap.speed } else if push > 0.5 { if state.extras.fast { (over + 2.0).min(leap.top.max(RUN_FAST)) } else { (over + 1.0).min(leap.top) } } else { (over - 2.0).max(0.0) }.max(if started { leap.speed } else { 0.0 });
                state.leap = Some((leap, next, over));
                let (mut vx, mut vz) = (vx, vz);
                if state.dive && state.air.is_none() {
                    // straight ahead, the pound had stopped him
                    (vx, vz) = (f32::from_bits(system.memory.read32(block + 0xC)), f32::from_bits(system.memory.read32(block + 0x14)));
                }
                let speed = vx.hypot(vz);
                let over = if state.air.is_some() { speed } else { over };
                if state.air.is_none() && speed > 0.5 && leap.speed > 0.0 {
                    now[3] = (vx / speed * over).to_bits();
                    now[5] = (vz / speed * over).to_bits();
                    system.memory.write32(block + 0x24, now[3]);
                    system.memory.write32(block + 0x2C, now[5]);
                }
                system.memory.write32(block + 0x28, vy.to_bits());
                now[4] = vy.to_bits();
                state.grounded = false;
                state.since_landing = 0;
                state.run = over;
                state.last = now;
                system.odyssey = state;
                return;
            }
        }
        // the game's own falling, off an edge or out of a jump that's over
        if state.extras.floaty && !grounded && !state.grounded && !matches!(state.name.as_str(), "HipDrop" | "HipDropStart") && !["Swim", "Dokan", "Goal", "Pole", "Tree", "Rope", "Cannon", "Wall", "Die", "Demo", "Door"].iter().any(|own| state.name.starts_with(own)) {
            let took = f32::from_bits(state.last[4]) - vy;
            if (0.5..8.0).contains(&took) && vy < 30.0 {
                vy = (vy + took * (1.0 - FLOATY)).max(FLOATY_CAP);
                system.memory.write32(block + 0x28, vy.to_bits());
                now[4] = vy.to_bits();
            }
        }
        if grounded {
            state.since_landing = if state.grounded { state.since_landing.saturating_add(1) } else { 0 };
        } else if state.grounded && vy > 20.0 && !state.name.starts_with("Cannon") {
            // (out of a cannon he flies the way the game shoots him, that's no jump)
            // up and down in one spot (under a block) is no run-up, nor is turning back
            let at = [f32::from_bits(now[0]), f32::from_bits(now[2]), vx, vz];
            let from = std::mem::replace(&mut state.leapt_from, at);
            let way = (at[0] - from[0], at[1] - from[1]);
            // (real Odyssey, Dec 30: the second counts whichever way he turns, only the third wants him to go on)
            let on = state.jump == 0 || way.0.hypot(way.1) > CHAIN_WAY && way.0 * vx + way.1 * vz > 0.0;
            let fast = vx.hypot(vz) >= CHAIN_SPEED && (on || state.jump == 2);
            // Odyssey wants the next press a little sooner than this game does
            state.jump = if fast && state.since_landing <= CHAIN_STEPS { (state.jump + 1) % 3 } else { 0 };
            log::debug!("odyssey: jump {} at {vy}", state.jump + 1);
            // thrown up by something else, the game's strength stays
            if state.since_jump <= EARLY && vy < 45.0 {
                let over = vx.hypot(vz).max(state.run);
                // out of a spin's pound he jumps as high as out of any other
                let high = state.drilled > 0;
                if high {
                    state.jump = 0;
                }
                let mut leap = if high { POUND_JUMP } else { [FIRST_JUMP, SECOND_JUMP, THIRD_JUMP][state.jump] };
                if state.jump == 0 && !high {
                    leap.rise += (FIRST_RISE - leap.rise) * ((over - 10.0) / 19.0).clamp(0.0, 1.0);
                }
                if high {
                    show(system, &mut state, "PoundJump");
                } else if state.jump == 2 {
                    show(system, &mut state, "Flip");
                } else if state.name.starts_with("Jump3") || state.jump == 0 && state.name.starts_with("Jump2") {
                    // the game counts jumps in one spot too, Odyssey doesn't: a jump like any other
                    show(system, &mut state, "BounceAir");
                }
                if state.drilled > 0 {
                    puff(system, &state, "JumpBackHigh");
                }
                state.leapt = 1;
                // the game's own first step is that much smaller
                state.owed = 4.5;
                // the first step's pull is in that already
                let rise = leap.rise - if high { 7.2 } else { 0.0 };
                state.leap = Some((leap, rise, over));
                vy = rise;
                system.memory.write32(block + 0x28, vy.to_bits());
                now[4] = vy.to_bits();
            }
        }
        // running: Odyssey builds up from 6 to 28 in 40 of its frames and brakes in 10, the stick sets the goal
        let speed = vx.hypot(vz);
        if state.name != "Rolling" {
            state.unroll = grounded && (state.unroll || state.roll.is_some());
            if state.shown == "RollStart" {
                show(system, &mut state, "");
            }
            // the game's roll is over sooner than Odyssey's: it goes on as long as it's fast enough
            if let Some((fast, steps)) = state.roll.take().filter(|(fast, steps)| (*steps < ROLL_STEPS || state.crouching) && *fast > ROLL_MIN && grounded && state.since_jump > EARLY && ["Move", "Wait", "Squat", "Dash", "Run", "Land"].iter().any(|own| state.name.starts_with(own))) {
                if speed > 10.0 && go(system, ground, ROLL) {
                    log::debug!("odyssey: rolls on at {fast:.0}");
                    state.roll = Some((fast, steps));
                    state.rolled = 0;
                    state.run = fast;
                    for (i, v) in [(3usize, vx), (5, vz)] {
                        now[i] = (v / speed * fast).to_bits();
                        system.memory.write32(block + [0, 4, 8, 0x24, 0x28, 0x2C][i], now[i]);
                    }
                }
            }
        } else if grounded && speed > 10.0 {
            state.unroll = false;
            let starts = state.roll.is_none();
            let (mut fast, steps) = state.roll.unwrap_or((ROLL_SPEED.max(state.run), 0));
            state.rolled = if starts { 0 } else { state.rolled + 1 };
            // however often he's pushed on meanwhile: the beginning is over then, and would stand still at its end
            if state.shown == "RollStart" && state.rolled > 8 {
                show(system, &mut state, "");
            }
            // three turns are the game's whole roll: on with it before he gets up, a turn ends just there
            if state.rolled > 0 && state.rolled % 24 == 0 && (state.crouching || steps < ROLL_STEPS) && fast > ROLL_MIN {
                go(system, ground, ROLL);
            }
            // only faster: the turn he's in goes on, or he'd never get further than its beginning
            if steps > 6 && state.since_press <= EARLY {
                log::debug!("odyssey: roll on");
                fast = ROLL_BOOST.max(fast);
                state.boosted = true;
                state.since_press = EARLY + 1;
                state.roll = Some((fast, 0));
                puff(system, &state, "DashStart");
            } else {
                if starts {
                    hop(system, &mut state);
                }
                let down = (f32::from_bits(state.last[1]) - f32::from_bits(now[1])).atan2(speed).to_degrees() / 30.0;
                let down = down.clamp(-1.0, 1.0);
                fast = (fast * ROLL_KEEP + ROLL_HILL * if down > 0.0 { down } else { down * 0.5 }).min(ROLL_MAX);
                state.roll = Some((fast, steps + 1));
            }
            state.run = fast;
            let mut way = (vx / speed, vz / speed);
            if let Some(to) = stick(system) {
                let off = (way.0 * to.1 - way.1 * to.0).atan2(way.0 * to.0 + way.1 * to.1);
                let (sin, cos) = off.clamp(-ROLL_TURN, ROLL_TURN).sin_cos();
                way = (way.0 * cos - way.1 * sin, way.0 * sin + way.1 * cos);
                for (o, v) in [(0xC, way.0), (0x14, way.1)] {
                    system.memory.write32(block + o, v.to_bits());
                }
            }
            for (i, v) in [(3usize, way.0), (5, way.1)] {
                now[i] = (v * fast).to_bits();
                system.memory.write32(block + [0, 4, 8, 0x24, 0x28, 0x2C][i], now[i]);
            }
        }
        // only his own feet: rolling, crouching, sliding and walking under water stay as they are
        let runs = ["Move", "Dash", "Land", "Wait", "Run", "Walk", "Turn"].iter().any(|own| state.name.starts_with(own));
        if state.skid && (!grounded || !runs || state.roll.is_some()) {
            state.skid = false;
        }
        if state.shown == "Skid" && !state.skid && speed < 0.5 && runs && grounded && state.flip > 0 {
            show(system, &mut state, "SkidTurn");
        } else if state.shown.starts_with("Skid") && (!grounded || !runs || state.shown == "SkidTurn" && speed > 0.5 || state.shown == "Skid" && !state.skid && state.run < 6.0) {
            show(system, &mut state, "");
        }
        if state.roll.is_some() {
        } else if state.skid {
            state.run = (state.run - RUN_BRAKE).max(0.0);
            state.skid = state.run > 0.0;
            state.turned = 0;
            for (i, v) in [(3usize, state.way.0), (5, state.way.1)] {
                now[i] = (v * state.run).to_bits();
                system.memory.write32(block + [0, 4, 8, 0x24, 0x28, 0x2C][i], now[i]);
            }
            if !state.skid && state.real.is_some() {
                show(system, &mut state, "SkidTurn");
            }
        } else if grounded && !runs {
            state.run = speed;
        } else if grounded && speed > 0.5 {
            log::trace!("odyssey: ground, the game says {vx:.1} {vz:.1}, was {:.2}, stick {:.2} {:.2}, flip {} turned {}", state.run, system.services.hid.input.circle_x, system.services.hid.input.circle_y, state.flip, state.turned);
            let push = system.services.hid.input;
            let push = push.circle_x.hypot(push.circle_y).min(1.0);
            let way = (vx / speed, vz / speed);
            // the game brakes hard when the stick turns back; it knows best then, and jumping now is a side flip
            let written = f32::from_bits(state.last[3]).hypot(f32::from_bits(state.last[5]));
            // Luigi brakes softer, so the stick against his way counts too
            let against = stick(system).is_some_and(|to| to.0 * way.0 + to.1 * way.1 < -0.75 * to.0.hypot(to.1));
            if push > 0.5 && state.grounded && state.spin == 0 && written > 6.0 && (written - speed > (written * 0.6).min(8.0) || against) {
                state.flip = FLIP_STEPS;
                state.way = way;
                state.skid = true;
                state.run = written;
                if state.real.is_some() && state.swing == 0 && state.spin == 0 {
                    show(system, &mut state, "");
                    show(system, &mut state, "Skid");
                }
            } else if state.turned < 8 && push > 0.5 {
                state.run = state.run.max(TURN_RUN - TURN_GAIN);
            }
            let most = if state.extras.fast { RUN_FAST } else { RUN_MAX };
            let goal = if push < 0.15 { 0.0 } else if state.spin > 0 || state.swing > 0 { push * SPIN_SPEED } else { RUN_MIN + push * (most - RUN_MIN) };
            state.unroll &= state.run > goal;
            state.run = if state.unroll {
                // out of a roll Odyssey takes off a twentieth each of its frames
                (state.run * UNROLL).max(goal)
            } else if (state.spin > 0 || state.swing > 0) && state.run > goal {
                // spinning and throwing slow him down softly
                (state.run * 0.9).max(goal)
            } else if state.run < goal { (state.run + if state.turned < TURN_STEPS { TURN_GAIN } else { (RUN_GAIN + state.run * 0.035) * if state.extras.fast { 2.5 } else { 1.0 } }).min(goal) } else if goal > 20.0 && state.run > goal { (state.run - RUN_EASE).max(goal) } else { (state.run - RUN_BRAKE).max(goal) };
            // letting go at a run he leans back to stop
            if state.real.is_some() && !state.skid {
                if push < 0.15 && state.run > 14.0 && state.shown.is_empty() && state.swing == 0 && state.spin == 0 && state.name == "Move" {
                    show(system, &mut state, "Skid");
                } else if state.shown == "Skid" && push > 0.15 {
                    show(system, &mut state, "");
                }
            }
            for (i, v) in [(3usize, vx), (5, vz)] {
                now[i] = (v / speed * state.run).to_bits();
                system.memory.write32(block + [0, 4, 8, 0x24, 0x28, 0x2C][i], now[i]);
            }
        } else if grounded {
            state.run = 0.0;
        } else {
            state.run = speed;
        }
        state.grounded = grounded;
        state.last = now;
    } else if stepped && system.memory.read8(ground) == 1 {
        // standing still counts as standing
        state.grounded = true;
        state.run = 0.0;
        state.since_landing = state.since_landing.saturating_add(1);
    }
    system.odyssey = state;
}

/// a Power Moon is taken: its sound, a sparkle, all of the health, and it's gone
pub(crate) fn moon_taken(system: &mut System, moon: u32) {
    let mut state = std::mem::take(&mut system.odyssey);
    if state.extras.hearts {
        state.hearts.fill();
    }
    if let Some(book) = state.book.clone().filter(|_| state.extras.sounds) {
        crate::sounds::event(&mut system.mixer, &book, "GotShine", 1.0);
    }
    // inside a creature he goes on being it: no pose, which would call Cappy back and end it
    if state.capture.on() {
        if let Some(book) = state.book.clone().filter(|_| state.extras.sounds) {
            crate::sounds::event(&mut system.mixer, &book, crate::sounds::TUNE, 1.0);
        }
        let page = state.page;
        system.odyssey = state;
        emit(system, page, moon, "Get");
        put_away(system, moon);
        log::debug!("odyssey: a moon, and he stays what he is");
        return;
    }
    let last = state.won.take();
    (state.hurt, state.won) = (None, Some(Won { moon, steps: 0, down: false, front: (0.0, 1.0) }));
    if let Some(last) = last {
        put_away(system, last.moon);
    }
    system.odyssey = state;
}

/// a Life-Up Heart is taken: six pieces of health
pub(crate) fn heart_taken(system: &mut System, heart: u32) {
    let state = &mut system.odyssey;
    state.hearts.life_up();
    let page = state.page;
    if let Some(book) = state.book.clone().filter(|_| state.extras.sounds) {
        crate::sounds::event(&mut system.mixer, &book, "UiItemGet", 1.0);
        crate::sounds::event(&mut system.mixer, &book, crate::sounds::HEART, 1.0);
    }
    emit(system, page, heart, "Get");
    put_away(system, heart);
}

/// a step of having got a moon. False once he's himself again
fn win(system: &mut System, state: &mut Odyssey, block: u32, ground: u32, name: u32, now: &mut [u32; 6]) -> bool {
    let Some(mut won) = state.won.take() else { return false };
    let move_ = called(system, name);
    let free = ["Swim", "Fall", "Land", "Wait", "Move", "Jump", "Walk", "Run", "Dash", "Brake", "Turn", "Squat", "Roll", "Hip", "Boomerang", "Throw", "Trample", "Wall", "Kick"].iter().any(|own| move_.starts_with(own));
    let stands = system.memory.read8(ground) == 1;
    let swims = move_.starts_with("Swim");
    if won.steps == 0 && !won.down && free {
        give_back(system, state);
        show(system, state, "");
        (state.leap, state.air, state.roll) = (None, None, None);
        (state.dive, state.drill, state.skid, state.unroll, state.veil) = (false, false, false, false, false);
        (state.spin, state.swing, state.flip) = (0, 0, 0);
        if !swims {
            go(system, ground, if stands { MOVE } else { FALL });
        }
    }
    let ends = !free || won.down && won.steps >= WON_STEPS;
    if ends {
        emit(system, state.page, won.moon, "Get");
        put_away(system, won.moon);
        show(system, state, "");
        state.run = 0.0;
        return false;
    }
    if !won.down {
        (won.down, won.steps) = (true, 0);
        // he turns to whoever plays
        won.front = actor(system).and_then(|actor| crate::freecam::looking(system, actor)).map_or(won.front, |(x, z)| (-x, -z));
        show(system, state, "");
        show(system, state, "Won");
        if let Some(book) = state.book.clone().filter(|_| state.extras.sounds) {
            crate::sounds::event(&mut system.mixer, &book, crate::sounds::TUNE, 1.0);
            if !crate::sounds::luigi(system) {
                crate::sounds::event(&mut system.mixer, &book, "vDemoGetShine", 1.0);
            }
        }
    }
    // he looks at whoever plays, wherever the picture is taken from
    if let Some((x, z)) = actor(system).and_then(|actor| crate::freecam::looking(system, actor)) {
        won.front = (-x, -z);
    }
    let read = now.map(f32::from_bits);
    let speed = if won.down { [0.0, if stands { read[4] } else { 0.0 }, 0.0] } else { [read[3] * 0.8, read[4].min(0.0), read[5] * 0.8] };
    for (i, v) in speed.into_iter().enumerate() {
        now[3 + i] = v.to_bits();
        system.memory.write32(block + 0x24 + 4 * i as u32, now[3 + i]);
    }
    if won.down {
        for (o, v) in [(0xC, won.front.0), (0x14, won.front.1)] {
            system.memory.write32(block + o, v.to_bits());
        }
    }
    // the moon goes along over his hand
    let at = [read[0], read[1], read[2]];
    let hand = actor(system).and_then(|actor| crate::cappy::hand(system, actor, at)).filter(|_| won.down).unwrap_or([at[0], at[1] + 130.0, at[2]]);
    if let Some(pose) = pointer(system, won.moon + 0x14) {
        // between his hand and himself, or the picture would lean
        let near = if won.down { 0.6 } else { 1.0 };
        put(system, pose + 4, [at[0] + (hand[0] - at[0]) * near, hand[1] + WON_OVER, at[2] + (hand[2] - at[2]) * near]);
        if won.down {
            let left = (1.0 - won.steps as f32 / WON_TURN).max(0.0);
            let turned = won.front.0.atan2(won.front.1) + WON_FACE + left * left * std::f32::consts::TAU * 1.5;
            let (sin, cos) = (turned / 2.0).sin_cos();
            put(system, pose + 0x10, [0.0, sin, 0.0]);
            system.memory.write32(pose + 0x1C, cos.to_bits());
        }
    }
    won.steps += 1;
    state.won = Some(won);
    state.name = move_;
    state.run = 0.0;
    state.grounded = stands;
    state.since_landing = 0;
    state.last = *now;
    cap(system, state, block, read[4], false);
    true
}

/// Mario in a creature. True while he's nothing but that
fn ride(system: &mut System, state: &mut Odyssey, block: u32, ground: u32, name: u32, now: &mut [u32; 6]) -> bool {
    use crate::capture::Way;
    let mut capture = std::mem::take(&mut state.capture);
    capture.wake(system);
    let move_ = called(system, name);
    let read = now.map(f32::from_bits);
    let at = [read[0], read[1], read[2]];
    let stands = system.memory.read8(ground) == 1;
    let free = ["Wait", "Move", "Run", "Walk", "Jump", "Fall", "Land", "Dash", "Brake", "Turn", "Squat", "Trample", "Boomerang", "Throw", "Hip"].iter().any(|own| move_.starts_with(own));
    // one that swims only hops on land, all others are no use in the water
    let wet = move_.starts_with("Swim");
    let free = if capture.on() && !capture.dives() { if matches!(capture.kind().way, Way::Swims | Way::Jets) { wet || free } else { free } } else { free || wet };
    // creatures don't hold on to walls
    let wall = capture.on() && !capture.dives() && move_.starts_with("Wall");
    let calm = (free || wall) && state.hurt.is_none() && state.won.is_none() && !state.rescue.flies() && !state.pipes.crouch();
    if let Some(to) = state.parked.filter(|_| !capture.on() && state.cap.is_some()) {
        (state.stuck, state.sat) = (Some(to), true);
        state.capture = capture;
        return false;
    }
    if std::mem::take(&mut state.sat) {
        // he gets up and hurries back
        if let Some(cap) = state.cap.as_mut() {
            (cap.round, cap.path, cap.after, cap.held, cap.home, cap.turned, cap.quick) = (false, None, None, HOLD_STEPS, true, true, true);
        }
        if let Some(keeper) = boomerang(system).and_then(|at| pointer(system, at - THROWN_AT + 0x2C)) {
            system.memory.write32(keeper + 8, FLY);
        }
    }
    if !capture.on() && state.extras.captures && state.real.is_some() && state.cap.is_some() {
        use crate::capture::Mouthful;
        page(system, state);
        let cappy = state.cap.as_ref().filter(|cap| cap.flew && cap.flying > 2 && !cap.quick).map(|cap| cap.last);
        let (does, heard) = capture.chokes(system, state.page, cappy, at, read[4] < -2.0 && !stands, calm);
        if let (Some(name), Some(book)) = (heard, state.book.clone().filter(|_| state.extras.sounds)) {
            crate::sounds::event(&mut system.mixer, &book, name, 1.0);
            if name == "PackunVomit" && !crate::sounds::luigi(system) {
                crate::sounds::event(&mut system.mixer, &book, "vCapVomit", 1.0);
            }
        }
        state.stuck = None;
        match does {
            Mouthful::Holds(to) => {
                state.stuck = Some(to);
                state.capture = capture;
                return false;
            }
            Mouthful::Spits(_) | Mouthful::Beaten => {
                if let (Mouthful::Beaten, Some(thrown)) = (&does, boomerang(system)) {
                    // out of the way of Mario's feet
                    put(system, thrown, [at[0], at[1] + 160.0, at[2]]);
                }
                if let Some(cap) = state.cap.as_mut() {
                    (cap.round, cap.path, cap.after, cap.held, cap.home, cap.turned, cap.quick) = (false, None, None, HOLD_STEPS, true, true, true);
                }
                if let Some(keeper) = boomerang(system).and_then(|at| pointer(system, at - THROWN_AT + 0x2C)) {
                    system.memory.write32(keeper + 8, FLY);
                }
            }
            Mouthful::Nothing => {}
        }
    } else {
        state.stuck = None;
    }
    if !capture.on() {
        let cappy = state.cap.as_ref().filter(|cap| cap.flew && cap.flying > 2 && !cap.quick).map(|cap| cap.last);
        if cappy.is_none() || !calm {
            capture.leave(system);
        }
        if let (true, true, true, Some(cappy)) = (state.extras.captures, state.real.is_some(), calm, cappy) {
            if let Some((actor, _)) = capture.near(system, cappy, wet) {
                page(system, state);
                if capture.start(system, state.page, actor, at) {
                    give_back(system, state);
                    show(system, state, "");
                    (state.leap, state.air, state.roll) = (None, None, None);
                    (state.dive, state.drill, state.skid, state.unroll, state.veil) = (false, false, false, false, false);
                    (state.spin, state.swing, state.flip) = (0, 0, 0);
                    if !wet {
                        go(system, ground, FALL);
                    }
                }
            }
        }
        if !capture.on() && state.real.is_some() && calm && stands && state.cap.is_none() {
            // into an old-school wall by its pipe
            let dots = std::mem::take(&mut system.dots);
            let to = stick(system).unwrap_or_default();
            let door = dots.door(system, at, to);
            system.dots = dots;
            if let Some(runner) = door {
                page(system, state);
                if capture.start(system, state.page, runner, at) {
                    (state.leap, state.air, state.roll) = (None, None, None);
                    (state.dive, state.drill, state.skid, state.unroll, state.veil) = (false, false, false, false, false);
                    (state.spin, state.swing, state.flip) = (0, 0, 0);
                }
            }
        }
        if !capture.on() {
            state.capture = capture;
            return false;
        }
    }
    // in a wall there's no Cappy, and no way out but the pipes
    let flat = capture.flat();
    let own_cap = state.cap.is_some() || flat;
    let lets_go = !flat && !capture.dives() && state.since_crouch <= 1 && state.crouching;
    let dry = capture.ashore > DRIES;
    let boom = capture.boom(system, at) || wall && capture.kind().way == Way::Shoots;
    if wall {
        go(system, ground, FALL);
    }
    // a pit takes the creature, not him: he's himself again b4, for the bubble or the game to go on as ever
    page(system, state);
    let collider = system.memory.read32(ground - GROUND + 8);
    let swims = capture.kind().way == Way::Leaps;
    capture.wading &= !stands;
    // Dry Bones wades through lava
    let wades = (capture.kind().way == Way::Crumbles && !capture.dives()).then(|| state.rescue.lava(system, collider, at, (-read[4]).max(0.0) + WADES)).flatten();
    let pit = !swims && !stands && wades.is_none() && read[4] < -8.0 && !capture.dives() && if capture.kind().way == Way::Crumbles {
            crate::rescue::Rescue::deadly(system, state.page, at)
        } else {
            state.rescue.lost(system, state.page, collider, at, -read[4])
        };
    if stands && !swims && !capture.dives() && state.extras.rescue && !state.extras.daredevil {
        let collider = system.memory.read32(ground - GROUND + 8);
        state.rescue.know(system, collider);
        state.rescue.stands(at, true);
    }
    // along a wire it's told where he is
    let ride = if capture.kind().way == Way::Rides && !capture.dives() && calm && own_cap {
        // the state is out here: they still need its sounds
        (system.odyssey.book, system.odyssey.extras) = (state.book.clone(), state.extras);
        let mut spark = std::mem::take(&mut system.spark);
        let mut zips = std::mem::take(&mut system.zips);
        let mut dots = std::mem::take(&mut system.dots);
        let buttons = system.services.hid.input.buttons;
        let to = stick(system).unwrap_or_default();
        let light = capture.all[0].actor;
        let ride = if flat {
            dots.step(system, light, buttons.intersects(PadState::A | PadState::B), buttons.intersects(PadState::X | PadState::Y))
        } else if let Some(speed) = zips.lets_go().filter(|_| lets_go) {
            zips.ends(system);
            Some(crate::spark::Step::Out([at[0] + speed[0] * 5.0, at[1] + 40.0, at[2] + speed[2] * 5.0], speed))
        } else if zips.open(light) {
            zips.step(system, light, to)
        } else if lets_go {
            spark.ends(system, false);
            let front = [0xC, 0x14].map(|o| f32::from_bits(system.memory.read32(block + o)));
            Some(crate::spark::Step::Out(at, crate::spark::Spark::lets_go(front)))
        } else {
            spark.step(system, light, to, buttons.intersects(PadState::Y | PadState::X | PadState::A | PadState::B))
        };
        (system.spark, system.zips, system.dots) = (spark, zips, dots);
        ride
    } else {
        None
    };
    let flung = if let Some(crate::spark::Step::Out(from, speed)) = &ride { Some((*from, *speed)) } else { None };
    if flung.is_some() || pit || !calm || !own_cap || lets_go || boom || dry || !capture.holds(system) || !(state.extras.captures || flat) {
        if boom {
            capture.explode(system, state.page);
        }
        // off a Pokey he's as high up as it was
        let up = if lets_go && !pit { capture.tall() } else { 0.0 };
        log::debug!("odyssey: out of it, {move_}, calm {calm}, cap {own_cap}, pit {pit}, boom {boom}");
        capture.end(system);
        state.capture = capture;
        if up > 0.0 {
            put(system, block, [at[0], at[1] + up + 90.0, at[2]]);
            now[1] = (at[1] + up + 90.0).to_bits();
        }
        if let Some(cap) = state.cap.as_mut() {
            (cap.round, cap.path, cap.after, cap.held, cap.home, cap.turned, cap.quick) = (false, None, None, HOLD_STEPS, true, true, true);
            if let Some(keeper) = boomerang(system).and_then(|at| pointer(system, at - THROWN_AT + 0x2C)) {
                system.memory.write32(keeper + 8, FLY);
            }
        }
        state.since_crouch = 99;
        if let Some((from, speed)) = flung {
            log::debug!("odyssey: flung from {from:.0?} w/ {speed:.0?}");
            puff(system, state, "Appear");
            for (i, v) in from.into_iter().chain(speed).enumerate() {
                now[i] = v.to_bits();
                system.memory.write32(block + [0, 4, 8, 0x24, 0x28, 0x2C][i], now[i]);
            }
            let fast = speed[0].hypot(speed[2]).max(0.01);
            for (o, v) in [(0xC, speed[0] / fast), (0x14, speed[2] / fast)] {
                system.memory.write32(block + o, v.to_bits());
            }
            go(system, ground, FALL);
        } else if (lets_go || boom || dry) && calm && !pit {
            state.pops = true;
            // others stand right there: a moment to get away
            crate::hits::spare(system, ground - GROUND, SPARED);
        }
        return false;
    }
    let kind = capture.kind();
    let goal = capture.goal(system);
    let (mut speed, mut place) = ([read[3], read[4], read[5]], at);
    if capture.dives() {
        // Mario goes in head first
        let part = (capture.steps + 1) as f32 / capture.takes() as f32;
        if let Some(goal) = goal {
            place = [0, 1, 2].map(|i| capture.from[i] + (goal[i] - capture.from[i]) * part);
            if kind.way != Way::Rides {
                place[1] += (part * std::f32::consts::PI).sin() * 70.0 + 2.0;
            }
        }
        speed = [0.0; 3];
        show(system, state, if flat { "DokanSideIn" } else { "Dive" });
    } else {
        if !state.shown.is_empty() {
            show(system, state, "");
        }
        hide(system, &mut capture);
        if capture.steps == capture.takes() {
            puff(system, state, "Appear");
        }
        let buttons = system.services.hid.input.buttons;
        let faster = buttons.intersects(PadState::Y | PadState::X);
        let pace = if faster { kind.pace * 1.6 } else { kind.pace };
        let fast = speed[0].hypot(speed[2]);
        let to = stick(system).unwrap_or_default();
        let pushed = to.0.hypot(to.1).min(1.0);
        match kind.way {
            Way::Crumbles if wades.is_some() && !(capture.wading && speed[1] > 0.0) => {
                capture.trick(false, true);
                let level = wades.unwrap_or_default() + WADES;
                let glide = if capture.wading { capture.glide } else { speed };
                let want = [to.0 * pace, to.1 * pace];
                capture.glide = [glide[0] + (want[0] - glide[0]) * 0.2, 0.0, glide[2] + (want[1] - glide[2]) * 0.2];
                if !capture.wading {
                    log::debug!("odyssey: wades through lava at {level:.0}");
                }
                capture.wading = true;
                place[1] = if at[1] < level { level } else { (at[1] - 30.0).max(level) };
                speed = [capture.glide[0], if state.jumping && state.pushed_for < 8 && place[1] == level { WADE_JUMPS } else { 0.0 }, capture.glide[2]];
                // the lava's own burn doesn't reach it
                crate::hits::spare(system, ground - GROUND, 4);
            }
            Way::Rides => {
                speed = [0.0; 3];
                if let Some(crate::spark::Step::At(to)) = ride {
                    place = to;
                }
            }
            Way::Swims if !wet => {
                // out of the water it flounders along
                let pace = pace * FLOUNDERS;
                if fast > pace {
                    (speed[0], speed[2]) = (speed[0] / fast * pace, speed[2] / fast * pace);
                }
                if stands && fast > 2.0 {
                    speed[1] = HOPS;
                }
                capture.glide = speed;
            }
            Way::Slides | Way::Crumbles | Way::Spikes | Way::Burns => {
                let over = match kind.way {
                    Way::Slides => capture.trick > 8 && !faster && capture.tricks(),
                    Way::Crumbles => capture.trick > 24 && !faster && capture.tricks(),
                    Way::Spikes => true,
                    _ => false,
                };
                let was = capture.tricks();
                let trick = capture.trick(faster, over);
                match (kind.way, trick) {
                    (Way::Slides, Some(steps)) => {
                        if steps == 0 {
                            let front = [0xC, 0x14].map(|o| f32::from_bits(system.memory.read32(block + o)));
                            capture.looks((front[0], front[1]));
                        }
                        let front = if capture.bounces(at) { capture.steer(None) } else { capture.steer((pushed > 0.3).then_some(to)) };
                        (speed[0], speed[2]) = (front.0 * SLIDES, front.1 * SLIDES);
                        if stands {
                            speed[1] = speed[1].min(0.0);
                        }
                    }
                    (Way::Crumbles, Some(steps)) => {
                        // a heap of bones: nothing hurts it, and it goes nowhere
                        speed = [0.0, if stands { 0.0 } else { speed[1].min(0.0) }, 0.0];
                        if steps % 20 == 0 {
                            crate::hits::spare(system, ground - GROUND, 24);
                        }
                    }
                    _ => {
                        let pace = if kind.way == Way::Burns && trick.is_some() { kind.pace * 1.5 } else { pace };
                        if fast > pace {
                            (speed[0], speed[2]) = (speed[0] / fast * pace, speed[2] / fast * pace);
                        }
                        if kind.way == Way::Crumbles && was && stands {
                            speed[1] = SPRINGS;
                        }
                    }
                }
            }
            Way::Slams => {
                let over = capture.tricks() && stands && capture.trick > 22;
                let falls = capture.trick(faster && !stands, over).is_some();
                let glide = capture.glide;
                let want = if falls { 0.0 } else { kind.pace };
                let up = match () {
                    _ if falls => (glide[1] - 7.0).max(-62.0),
                    _ if state.jumping && place[1] < capture.level + RISES => 13.0,
                    _ if stands => 0.0,
                    _ => -2.0,
                };
                capture.glide = [glide[0] + (to.0 * want - glide[0]) * 0.15, if falls { up } else { glide[1] + (up - glide[1]) * 0.25 }, glide[2] + (to.1 * want - glide[2]) * 0.15];
                if stands {
                    capture.level = place[1];
                    if !(state.jumping && !falls) {
                        capture.glide[1] = 0.0;
                    }
                }
                speed = capture.glide;
                if falls && stands && !state.grounded {
                    puff(system, state, "Land");
                }
            }
            Way::Stretches => {
                let pace = pace * (1.0 - capture.stretch * 0.6);
                if fast > pace {
                    (speed[0], speed[2]) = (speed[0] / fast * pace, speed[2] / fast * pace);
                }
                speed[1] = speed[1].min(0.0);
                let want = if state.jumping || faster { 1.0 } else { 0.0 };
                capture.stretch += (want - capture.stretch) * 0.14;
            }
            Way::Haunts => {
                // it floats: up for a while, and slowly down
                if fast > pace {
                    (speed[0], speed[2]) = (speed[0] / fast * pace, speed[2] / fast * pace);
                }
                if stands {
                    capture.level = place[1];
                }
                let up = if state.jumping && place[1] < capture.level + RISES { 10.0 } else { -1.6 };
                capture.glide[1] += (up - capture.glide[1]) * 0.12;
                if !stands || state.jumping {
                    speed[1] = capture.glide[1];
                }
            }
            Way::Jets if !wet => {
                let pace = pace * FLOUNDERS;
                if fast > pace {
                    (speed[0], speed[2]) = (speed[0] / fast * pace, speed[2] / fast * pace);
                }
                if stands && fast > 2.0 {
                    speed[1] = HOPS;
                }
                capture.glide = speed;
            }
            Way::Jets => {
                // a squeeze, and off it shoots
                let up = if state.jumping { 1.0 } else if faster { -1.0 } else { 0.0 };
                let glide = capture.glide;
                let steps = capture.steps % JET_EVERY;
                let push = if steps < 6 && (pushed > 0.2 || up != 0.0) { 7.5 } else { 0.0 };
                capture.glide = [glide[0] * 0.94 + to.0 * push, glide[1] * 0.94 + up * push * 0.8, glide[2] * 0.94 + to.1 * push];
                let quick = capture.glide[0].hypot(capture.glide[2]);
                if quick > JETS {
                    (capture.glide[0], capture.glide[2]) = (capture.glide[0] / quick * JETS, capture.glide[2] / quick * JETS);
                }
                speed = capture.glide;
            }
            Way::Walks | Way::Flaps => {
                if fast > pace {
                    (speed[0], speed[2]) = (speed[0] / fast * pace, speed[2] / fast * pace);
                }
                if kind.way == Way::Flaps {
                    speed[1] = if state.jumping && state.pushed_for < 90 { (speed[1] + 7.0).min(15.0) } else { speed[1].max(-9.0) };
                }
            }
            Way::Lunges => {
                let front = [0xC, 0x14].map(|o| f32::from_bits(system.memory.read32(block + o)));
                if capture.lunges(faster) {
                    let along = if capture.dash < crate::capture::PULLS { -5.0 } else { LUNGE };
                    (speed[0], speed[2]) = (front[0] * along, front[1] * along);
                    if capture.dash >= crate::capture::PULLS && kind.class == 0 {
                        // Madame Broode stands on a platform: over its edge, and at her if that's about where he looks
                        if capture.dash == crate::capture::PULLS {
                            place[1] += 56.0;
                        }
                        let front = system.broode.aims(place, front);
                        speed = [front[0] * along, 0.0, front[1] * along];
                    }
                } else if fast > kind.pace {
                    (speed[0], speed[2]) = (speed[0] / fast * kind.pace, speed[2] / fast * kind.pace);
                }
                if stands && pushed > 0.2 && !state.jumping && capture.dash > crate::capture::DASHES {
                    speed[1] = CHOMP_HOPS;
                }
                // no further than its chain lets it
                let (x, z) = (place[0] + speed[0] - capture.stake[0], place[2] + speed[2] - capture.stake[2]);
                let far = x.hypot(z);
                if far > crate::capture::CHAIN {
                    let keep = crate::capture::CHAIN / far;
                    (speed[0], speed[2]) = (capture.stake[0] + x * keep - place[0], capture.stake[2] + z * keep - place[2]);
                }
            }
            Way::Leaps if place[1] <= capture.level + 12.0 || !stands => {
                capture.ashore += u32::from(capture.ashore > 0);
                let want = [to.0 * pace, to.1 * pace];
                let glide = capture.glide;
                capture.glide = [glide[0] + (want[0] - glide[0]) * 0.2, (glide[1] - SINKS).max(-24.0), glide[2] + (want[1] - glide[2]) * 0.2];
                speed[1] = capture.glide[1];
                (speed[0], speed[2]) = (capture.glide[0], capture.glide[2]);
                if place[1] + speed[1].min(0.0) <= capture.level {
                    // on the lava: up to its surface, and out w/ a leap
                    capture.ashore = 0;
                    place[1] += (capture.level - place[1]).clamp(-20.0, 20.0);
                    speed[1] = if state.jumping { LEAPS } else { 0.0 };
                    capture.glide[1] = speed[1];
                }
            }
            Way::Leaps => {
                // dry land isn't for it
                capture.ashore += 1;
                let pace = pace * FLOUNDERS;
                if fast > pace {
                    (speed[0], speed[2]) = (speed[0] / fast * pace, speed[2] / fast * pace);
                }
                speed[1] = HOPS;
                capture.glide = speed;
            }
            Way::Springs => {
                if fast > kind.pace {
                    (speed[0], speed[2]) = (speed[0] / fast * kind.pace, speed[2] / fast * kind.pace);
                }
                let up = capture.glide[1];
                speed[1] = if stands && state.jumping && state.pushed_for < 8 {
                    // w/ the button that makes others go faster it's the great leap
                    if faster { FROG_GREAT } else { FROG_LEAPS }
                } else if stands {
                    0.0
                } else {
                    // let go right away it's a little lower, as in Odyssey
                    let up = if up > FROG_TAPS && up < FROG_LEAPS && !state.jumping { FROG_TAPS } else { up };
                    (up - FROG_FALLS).max(-35.0)
                };
                if speed[1] >= FROG_LEAPS {
                    log::debug!("odyssey: a frog's leap w/ {:.1} from {:.0}", speed[1], place[1]);
                } else if up > 0.0 && speed[1] <= 0.0 {
                    log::debug!("odyssey: the frog is at {:.0}, its highest", place[1]);
                }
                capture.glide[1] = speed[1];
            }
            Way::Hops => {
                if fast > kind.pace {
                    (speed[0], speed[2]) = (speed[0] / fast * kind.pace, speed[2] / fast * kind.pace);
                }
                if stands && pushed > 0.2 && !state.jumping {
                    speed[1] = BRO_HOPS;
                }
            }
            Way::Shoots => {
                let front = capture.steer((pushed > 0.3).then_some(to));
                (speed[0], speed[1], speed[2]) = (front.0 * pace, 0.0, front.1 * pace);
                place[1] = capture.level;
            }
            Way::Swims => {
                let up = if state.jumping { 14.0 } else if faster { -14.0 } else { 0.0 };
                let want = [to.0 * kind.pace, up, to.1 * kind.pace];
                let glide = capture.glide;
                capture.glide = [0, 1, 2].map(|i| glide[i] + (want[i] - glide[i]) * 0.16);
                speed = capture.glide;
            }
        }
        page(system, state);
        if let Some(under) = capture.stack(system, state.page, at, speed[1] < 0.0) {
            place = under;
            speed[1] = 0.0;
        }
    }
    for (i, v) in place.into_iter().chain(speed).enumerate() {
        now[i] = v.to_bits();
        system.memory.write32(block + [0, 4, 8, 0x24, 0x28, 0x2C][i], now[i]);
    }
    let mut front = [0xC, 0x14].map(|o| f32::from_bits(system.memory.read32(block + o)));
    let (way, fast) = (kind.way, speed[0].hypot(speed[2]));
    if !capture.dives() && (way == Way::Shoots || (matches!(way, Way::Swims | Way::Leaps | Way::Jets) || way == Way::Slides && capture.tricks()) && fast > 3.0) {
        front = [speed[0] / fast, speed[2] / fast];
        for (o, v) in [0xC, 0x14].into_iter().zip(front) {
            system.memory.write32(block + o, v.to_bits());
        }
    }
    page(system, state);
    capture.friends(system, place);
    if !capture.dives() {
        capture.step(system, state.page, place, (front[0], front[1]), speed, stands || wades.is_some());
        let wants = system.services.hid.input.buttons.intersects(PadState::Y | PadState::X);
        capture.tied(system, place);
        capture.touches(system, speed[1] < -20.0 || stands);
        capture.arms(system, state.page, wants, place, (front[0], front[1]));
    } else {
        capture.steps += 1;
    }
    // Cappy sits on its head
    if let (Some(cap), Some(thrown)) = (state.cap.as_mut(), boomerang(system)) {
        let under = if capture.dives() { goal.unwrap_or(place) } else { [place[0] + speed[0], place[1] + if stands { 0.0 } else { speed[1] }, place[2] + speed[2]] };
        let hat = if capture.dives() { [0.0, capture.head(), 0.0] } else { capture.hat() };
        let to = [0, 1, 2].map(|k| under[k] + hat[k]);
        (cap.steps, cap.flying, cap.held, cap.round, cap.path, cap.after, cap.last) = (50, cap.flying.max(LENT + 1), 0, false, None, None, to);
        put(system, thrown, to);
        put(system, thrown + SPEED, [0.0; 3]);
        if let Some(body) = pointer(system, thrown - THROWN_AT + 0x20).filter(|body| system.memory.mapping_at(body + LAST_AT + 8).is_some()) {
            put(system, body + LAST_AT, to);
        }
        // the game's phase for one that isn't thrown does nothing at all
        if let Some(keeper) = pointer(system, thrown - THROWN_AT + 0x2C) {
            system.memory.write32(keeper + 8, if capture.dives() { FLY } else { IDLE });
        }
        if !capture.dives() {
            still(system, state.page, thrown - THROWN_AT, "Spin");
            crate::capture::sits(system, state.page, thrown - THROWN_AT, front[0].atan2(front[1]));
        }
        if system.memory.read32(block + FIGURE) == BOOMERANG {
            system.memory.write32(block + FIGURE, cap.own);
        }
    }
    state.capture = capture;
    state.name = move_;
    state.run = 0.0;
    state.grounded = stands;
    state.last = *now;
    true
}

/// everything there is in the level, its class and where it is, for tests
pub fn everything(system: &mut System) -> Vec<(u32, u32, [f32; 3])> {
    let all = crate::pipes::actors(system);
    all.into_iter().filter_map(|one| Some((one, system.memory.read32(one), crate::pipes::place(system, one)?))).collect()
}

/// where everything of one of the game's classes is, for tests
pub fn places(system: &mut System, class: u32) -> Vec<[f32; 3]> {
    let mut all = crate::pipes::actors(system);
    all.retain(|&one| system.memory.read32(one) == class && system.memory.read16(one + 0x54) == 0);
    all.into_iter().filter_map(|one| crate::pipes::place(system, one)).collect()
}

/// the nearest of them goes there, from where Mario is, for tests. Class 0 is any that can be captured, that far before him
pub fn bring(system: &mut System, class: u32, by: [f32; 3]) {
    if class == 0 && system.odyssey.capture.on() {
        return;
    }
    let Some((block, ..)) = player(system) else { return };
    let me = [0, 4, 8].map(|i| f32::from_bits(system.memory.read32(block + i)));
    let front = [0xC, 0x14].map(|i| f32::from_bits(system.memory.read32(block + i)));
    let by = if class == 0 { [front[0] * by[2].abs(), by[1], front[1] * by[2].abs()] } else { by };
    let mut all = crate::pipes::actors(system);
    all.retain(|&one| system.memory.read16(one + 0x54) == 0 && if class == 0 { crate::capture::can(system, one) } else { system.memory.read32(one) == class });
    let captured = system.odyssey.capture.on();
    let far = |system: &mut System, one: u32| crate::pipes::place(system, one).map_or(f32::MAX, |at| (at[0] - me[0]).hypot(at[2] - me[2]));
    if let Some((away, one)) = all.into_iter().map(|one| (far(system, one), one)).filter(|(away, _)| class == 0 || !captured || *away > 80.0).min_by(|a, b| a.0.total_cmp(&b.0)) {
        log::debug!("odyssey: brought {one:08X} from {away:.0} away, Mario at {me:.0?}");
        move_to(system, one, [0, 1, 2].map(|i| me[i] + by[i]));
    }
}

/// all of Mario, out of sight
fn hide(system: &mut System, capture: &mut crate::capture::Capture) {
    if let Some(actor) = actor(system) {
        crate::cappy::hide(system, actor, &mut capture.hidden);
        if let Some(at) = crate::pipes::place(system, actor).filter(|_| capture.flat()) {
            // on a wall he has none
            let shades = crate::cappy::shades(system, at, 90.0);
            crate::cappy::dims(system, &shades, &mut capture.hidden);
        }
    }
}

/// steps in which nothing hurts him after he gets out of a creature, as long as that one is dazed
const SPARED: u32 = 45;
/// a captured Cheep Cheep on land: how much of its pace is left, and how it hops along
const FLOUNDERS: f32 = 0.45;
/// a shell's speed, how Dry Bones shoots up out of its bones, how high a Thwomp and a Boo get over the ground, and a Blooper's jets
const SLIDES: f32 = 27.0;
const SPRINGS: f32 = 44.0;
/// how far over the lava the game takes Mario to be as Dry Bones wades through it, and how high that jumps out of it
const WADES: f32 = 85.0;
const WADE_JUMPS: f32 = 40.0;
const RISES: f32 = 620.0;
const JETS: f32 = 26.0;
const JET_EVERY: u32 = 34;
/// how fast a Chain Chomp dashes, how it hops along, and how high a Lava Bubble leaps
const LUNGE: f32 = 42.0;
const CHOMP_HOPS: f32 = 9.0;
const LEAPS: f32 = 47.0;
const SINKS: f32 = 1.5;
/// and steps until it's out, on dry land
const DRIES: u32 = 110;
/// and how high a Hammer Bro does w/ every step
const BRO_HOPS: f32 = 13.0;
/// a frog's leaps, as Odyssey's settings of it have them: the usual one, a short press, the great one, and how fast they end
const FROG_LEAPS: f32 = 40.7;
const FROG_TAPS: f32 = 38.0;
const FROG_GREAT: f32 = 53.0;
const FROG_FALLS: f32 = 1.5;
const HOPS: f32 = 15.0;
/// steps he shows it: 3.5 seconds in Odyssey, w/ the world standing still
const WON_STEPS: u32 = 105;
/// how far over his hand it is
const WON_OVER: f32 = 62.0;
/// steps it spins before it stands, and how far round it then shows itself
const WON_TURN: f32 = 26.0;
const WON_FACE: f32 = 0.0;

/// one of the game's things goes, like those that were taken
pub(crate) fn put_away(system: &mut System, actor: u32) {
    if system.memory.read32(PUT_AWAY) == 0xE92D_4010 {
        if let Err(error) = system.call_guest(PUT_AWAY, &[actor], 200_000) {
            log::warn!("odyssey: {error}");
        }
    }
}

/// puts a thing somewhere else
pub(crate) fn move_to(system: &mut System, actor: u32, at: [f32; 3]) {
    if let Some(pose) = pointer(system, actor + 0x14) {
        put(system, pose + 4, at);
    }
}

/// and comes back, the way its own kind does (`APPEAR` is the boomerang's alone)
pub(crate) fn bring_back(system: &mut System, actor: u32) {
    const COME: u32 = 0x0027_FF70;
    if system.memory.read32(COME) == 0xE590_1000 && system.memory.read32(COME + 8) == 0xE12F_FF11 {
        if let Err(error) = system.call_guest(COME, &[actor], 200_000) {
            log::warn!("odyssey: {error}");
        }
    }
}

/// the suit he has on, which has his dust
fn suit(system: &mut System) -> Option<u32> {
    let suit = player(system).and_then(|(_, _, at)| models(system, at - 0x38).last().copied())?;
    (system.memory.mapping_at(suit + 4).is_some() && (0x10_0000..0x40_0000).contains(&system.memory.read32(suit + 4))).then_some(suit)
}

/// one of the game's own puffs of particles where Mario is, by its name in the game's list
fn puff(system: &mut System, state: &Odyssey, name: &str) {
    let Some(actor) = actor(system) else { return };
    // his dust and streaks belong to the suit he has on, the hits to himself
    match suit(system) {
        Some(suit) if name != "Appear" => {
            emit(system, state.page, suit, name);
            // by the name it goes by while it's left out of the game's own moves
            if DUST.iter().any(|(own, _)| *own == name) {
                emit(system, state.page, suit, &name[1..]);
            }
        }
        _ => emit(system, state.page, actor, name),
    }
}

/// the same from anything in the game that has it
pub(crate) fn emit(system: &mut System, page: u32, actor: u32, name: &str) {
    const EMIT: u32 = 0x27_BEA0;
    if page == 0 || system.memory.read32(EMIT) & 0xFFFF_0000 != 0xE92D_0000 {
        return;
    }
    let at = page + 0xF80;
    let text: Vec<u8> = name.bytes().chain([0]).collect();
    system.memory.write_bytes(at, &text);
    if let Err(error) = system.call_guest(EMIT, &[actor + 4, at, 0], 200_000) {
        log::warn!("odyssey: {name}: {error}");
    }
}

/// ends one of the effects something in the game has
fn still(system: &mut System, page: u32, one: u32, name: &str) {
    const STOP: u32 = 0x1B_FA04;
    if page != 0 && system.memory.read32(STOP) == 0xE92D_4010 && system.memory.mapping_at(one + 4).is_some() {
        let at = page + 0xF80;
        let text: Vec<u8> = name.bytes().chain([0]).collect();
        system.memory.write_bytes(at, &text);
        if let Err(error) = system.call_guest(STOP, &[one + 4, at], 200_000) {
            log::warn!("odyssey: {name}: {error}");
        }
    }
}

/// every suit he can have on
fn suits(system: &mut System, animator: u32) -> [u32; 8] {
    let Some(suits) = pointer(system, animator + 8) else { return [0; 8] };
    std::array::from_fn(|i| pointer(system, suits + i as u32 * 4 + 0x10).unwrap_or(0))
}

/// what this game raises at his feet and Odyssey doesn't: dust with every step, and the flashes of a boomerang thrown and caught
const DUST: [(&str, usize); 7] = [("Walk", 0), ("Run", 0), ("DashLoop", 0), ("DashSign", 1), ("BoomerangCatch", 1), ("DashStart", 1), ("DashOneTime", 1)];

/// leaves those effects out, or has them back: the game looks for them by their names and does without one it can't find, so
/// the name of one that's out begins with its second letter
fn dust(system: &mut System, suits: [u32; 8], out: [bool; 2]) {
    for suit in suits {
        if suit == 0 || system.memory.mapping_at(suit + 4).is_none() || !(0x10_0000..0x40_0000).contains(&system.memory.read32(suit + 4)) {
            continue;
        }
        let get = system.memory.read32(suit + 4);
        let get = system.memory.read32(get);
        let Ok(keeper) = system.call_guest(get, &[suit + 4], 200_000) else { continue };
        if system.memory.mapping_at(keeper + 8).is_none() || system.memory.read32(keeper + 4) > 200 {
            continue;
        }
        let Some(list) = pointer(system, keeper + 8) else { continue };
        for i in 0..system.memory.read32(keeper + 4) {
            let Some(entry) = pointer(system, list + i * 4) else { continue };
            let name = system.memory.read32(entry);
            for (own, group) in DUST {
                if out[group] && is(system, name, own) {
                    system.memory.write32(entry, name + 1);
                } else if !out[group] && is(system, name, &own[1..]) && system.memory.read8(name - 1) == own.as_bytes()[0] {
                    system.memory.write32(entry, name - 1);
                }
            }
        }
    }
}

/// the names of the effects something in the game can show
#[allow(dead_code)]
fn effects(system: &mut System, one: u32) -> Vec<String> {
    let get = system.memory.read32(one + 4);
    let get = system.memory.read32(get);
    let Ok(keeper) = system.call_guest(get, &[one + 4], 200_000) else { return Vec::new() };
    if system.memory.mapping_at(keeper + 8).is_none() || system.memory.read32(keeper + 4) > 200 {
        return Vec::new();
    }
    let count = system.memory.read32(keeper + 4).min(200);
    let list = system.memory.read32(keeper + 8);
    (0..count).map(|i| {
        let name = pointer(system, list + i * 4).map_or(0, |entry| system.memory.read32(entry));
        if system.memory.mapping_at(name).is_none() {
            return String::new();
        }
        let mut text = [0u8; 40];
        system.memory.read_bytes(name, &mut text);
        String::from_utf8_lossy(&text[..text.iter().position(|&c| c == 0).unwrap_or(0)]).into_owned()
    }).collect()
}

/// has him put on another figure of the game's at once
fn wear(system: &mut System, state: &mut Odyssey, block: u32, name: u32, next: u32) {
    match state.cap.as_mut() {
        // the game must go on taking him for one with a boomerang
        Some(cap) => cap.own = next,
        None => system.memory.write32(block + FIGURE, next),
    }
    let clothes = pointer(system, name - 0x38 + 8);
    if let Some(clothes) = clothes.filter(|_| state.page != 0) {
        system.memory.write32(state.page + 0xF00, next);
        if let Err(error) = system.call_guest(crate::backstage::DRESS, &[clothes, state.page + 0xF00], 9_000_000) {
            log::warn!("odyssey: he keeps his clothes, {error}");
        }
    }
}

/// steps w/o another hit after one as somebody else
const SPARED_INSIDE: u32 = 60;

/// a hit: he loses what he has on, or his life, and is thrown back
fn hurt(system: &mut System, state: &mut Odyssey, block: u32, ground: u32, name: u32) {
    system.rumble.hit();
    let player = ground - GROUND;
    let own = state.cap.as_ref().map_or_else(|| system.memory.read32(block + FIGURE), |cap| cap.own);
    let hearts = state.extras.hearts;
    let had = state.hearts.health().more;
    let endless = system.endless[1];
    if state.extras.daredevil || hearts && state.hearts.hit() || !hearts && own == 1 && !endless {
        crate::hits::die(system, player);
        return;
    }
    if had && !state.hearts.health().more {
        if let Some(book) = state.book.clone().filter(|_| state.extras.sounds) {
            crate::sounds::event(&mut system.mixer, &book, "CounterLifeMaxLost", 1.0);
        }
    }
    if !hearts && !endless {
        let next = crate::hits::next(system, own);
        wear(system, state, block, name, next);
    }
    if state.capture.on() {
        // it costs him as much, but he stays in, and has a moment to get away
        log::debug!("odyssey: hurt as a {}", state.capture.kind().name);
        crate::hits::spare(system, player, SPARED_INSIDE);
        if let Some(book) = state.book.clone().filter(|_| state.extras.sounds) {
            crate::sounds::event(&mut system.mixer, &book, "vDamage", 1.0);
        }
        return;
    }
    give_back(system, state);
    show(system, state, "");
    (state.leap, state.air, state.roll) = (None, None, None);
    (state.dive, state.drill, state.skid, state.unroll, state.veil) = (false, false, false, false, false);
    (state.spin, state.swing, state.flip) = (0, 0, 0);
    let front = [0xC, 0x14].map(|o| f32::from_bits(system.memory.read32(block + o)));
    let move_ = called(system, name);
    // held by something of the game's he only blinks
    let swims = move_.starts_with("Swim");
    if ["Dokan", "Goal", "Die", "Demo", "Door", "Cannon", "Pole", "Tree", "Rope", "Square"].iter().any(|own| move_.starts_with(own)) || !swims && !go(system, ground, FALL) {
        return;
    }
    let at = [0, 4, 8].map(|o| f32::from_bits(system.memory.read32(block + o)));
    let by = enemy(system, at).filter(|&one| crate::pipes::place(system, one).is_some_and(|to| (to[0] - at[0]).hypot(to[2] - at[2]) < 500.0));
    state.hurt = Some(Hurt { steps: 0, rise: HURT_RISE, front: (front[0], front[1]), down: false, swims, by });
    show(system, state, if swims { "DamageSwim" } else { "Damage" });
}

/// a step of being thrown back. False once he's himself again
fn reel(system: &mut System, state: &mut Odyssey, block: u32, ground: u32, name: u32, now: &mut [u32; 6]) -> bool {
    let Some(mut hurt) = state.hurt.take() else { return false };
    let move_ = called(system, name);
    let own = if hurt.swims { &["Swim", "Fall"][..] } else { &["Fall", "Land", "Wait", "Move", "Jump", "Walk", "Run", "Dash", "Brake", "Turn", "Squat", "Roll", "Hip", "Boomerang", "Throw", "WallHit", "WallKeep"][..] };
    let input = system.services.hid.input;
    let wants = pushed(system) || !input.buttons.is_empty();
    let ends = if hurt.swims { hurt.steps >= HURT_STEPS } else if hurt.down { hurt.steps >= HURT_LAND || hurt.steps >= HURT_STEPS && wants } else { hurt.steps >= 60 };
    if ends || !own.iter().any(|own| move_.starts_with(own)) {
        show(system, state, "");
        let_feel(system, &mut state.passed);
        state.run = 0.0;
        return false;
    }
    let read = now.map(f32::from_bits);
    let stands = system.memory.read8(ground) == 1;
    if !hurt.swims {
        if !hurt.down && hurt.steps > 1 && stands {
            (hurt.down, hurt.steps) = (true, 0);
            show(system, state, "");
            show(system, state, "DamageLand");
        }
        let back = if hurt.down { 0.0 } else { HURT_BACK };
        let mut speed = [-hurt.front.0 * back, read[4], -hurt.front.1 * back];
        if !hurt.down {
            // what the game takes off by itself each step goes in on top
            let took = if hurt.steps == 0 { 0.0 } else { (f32::from_bits(state.last[4]) - (read[1] - f32::from_bits(state.last[1]))).clamp(0.0, 4.0) };
            speed[1] = hurt.rise + took;
            hurt.rise = (hurt.rise - HURT_GRAVITY).max(FALL_CAP);
        }
        for (i, v) in speed.into_iter().enumerate() {
            now[3 + i] = v.to_bits();
            system.memory.write32(block + 0x24 + 4 * i as u32, now[3 + i]);
        }
        for (o, v) in [(0xC, hurt.front.0), (0x14, hurt.front.1)] {
            system.memory.write32(block + o, v.to_bits());
        }
    }
    hurt.steps += 1;
    state.hurt = Some(hurt);
    state.name = move_;
    state.run = 0.0;
    state.grounded = stands;
    state.since_landing = 0;
    state.last = *now;
    // Cappy goes on meanwhile
    cap(system, state, block, read[4], false);
    // still in the one who did it he would come down on its head
    if let Some(one) = hurt.by.filter(|_| !hurt.down) {
        pass_through(system, &mut state.passed, one);
    } else {
        let_feel(system, &mut state.passed);
    }
    true
}

/// the hop every roll begins with, from Odyssey's files
fn hop(system: &mut System, state: &mut Odyssey) {
    if state.real.is_some() {
        show(system, state, "");
        show(system, state, "RollStart");
    }
}

/// his speed in the water, w/ the quick swim out of a pound
fn swim(system: &mut System, state: &mut Odyssey, block: u32, ground: u32, now: &mut [u32; 6]) {
    let read = now.map(f32::from_bits);
    let facing = [0xC, 0x14].map(|o| f32::from_bits(system.memory.read32(block + o)));
    let wish = crate::swim::Wish { stick: stick(system).unwrap_or_default(), facing: (facing[0], facing[1]), stroke: state.since_jump <= 1, dive: state.since_press <= EARLY };
    page(system, state);
    if wish.dive && state.name.starts_with("SwimHipDrop") && state.name != "SwimHipDropLand" && go(system, ground, SWIM) {
        log::debug!("odyssey: quick swim");
        state.swim.dash(wish.facing);
        state.since_press = 99;
        show(system, state, "");
        show(system, state, "SwimDash");
    }
    let mut swim = std::mem::take(&mut state.swim);
    let speed = swim.step(system, state.page, &state.name, [read[0], read[1], read[2]], [read[3], read[4], read[5]], &wish);
    state.swim = swim;
    if state.name == "SwimHipDrop" && speed[1] >= -crate::swim::POUND_LEAST {
        // it wears off before the ground
        go(system, ground, SWIM);
    }
    if state.shown == "SwimDash" && !state.swim.quick() {
        show(system, state, "");
    }
    for (i, v) in speed.into_iter().enumerate() {
        now[3 + i] = v.to_bits();
        system.memory.write32(block + 0x24 + 4 * i as u32, now[3 + i]);
    }
    state.run = speed[0].hypot(speed[2]);
}

/// letting go of an edge, and jumping off it
const LEDGE_DROP: Leap = Leap { rise: 24.0, gravity: 6.0, speed: 0.0, top: 22.0, hold: 0 };
const LEDGE_JUMP: Leap = Leap { rise: 40.0, gravity: 6.0, speed: 0.0, top: 22.0, hold: 0 };

/// a step of the bubble out of a pit, true when that's all he does
fn rescue(system: &mut System, state: &mut Odyssey, block: u32, ground: u32, name: u32, now: &mut [u32; 6]) -> bool {
    use crate::rescue::{Now, Rescue};
    if !state.extras.rescue || state.extras.daredevil {
        state.rescue.forget();
        return false;
    }
    let grounded = system.memory.read8(ground) == 1;
    let at = [now[0], now[1], now[2]].map(f32::from_bits);
    let move_ = called(system, name);
    state.rescue.rides.step(system, at);
    if !state.rescue.flies() {
        // out of any fall, also a jump off a tree's top or a wall: only not where the game has something else in mind for him
        let free = !["Goal", "Die", "Dead", "Dokan", "Demo", "Door", "PoleGoal", "Cannon", "Warp", "Swim"].iter().any(|own| move_.starts_with(own));
        let calm = ["Wait", "Move", "Run", "Walk", "Dash", "Squat", "Turn", "Brake", "Land"].iter().any(|own| move_.starts_with(own));
        if grounded && calm {
            let collider = system.memory.read32(ground - GROUND + 8);
            state.rescue.know(system, collider);
        }
        if grounded && calm {
            state.rescue.begins(at);
        }
        state.rescue.stands(at, grounded && calm && !state.ledge.holds());
        if grounded || !free || f32::from_bits(now[4]) > -8.0 || state.won.is_some() {
            return false;
        }
        page(system, state);
        let collider = system.memory.read32(ground - GROUND + 8);
        if !state.rescue.lost(system, state.page, collider, at, -f32::from_bits(now[4])) {
            return false;
        }
        // the last of his health isn't enough
        let own = state.cap.as_ref().map_or_else(|| system.memory.read32(block + FIGURE), |cap| cap.own);
        let hearts = state.wants_hearts();
        if hearts && state.hearts.health().left <= 1 && !state.hearts.endless || !hearts && own == 1 && !system.endless[1] {
            return false;
        }
        let mut rescue = std::mem::take(&mut state.rescue);
        let caught = rescue.catch(system, state.page, collider, at);
        state.rescue = rescue;
        if !caught {
            return false;
        }
        system.rumble.hit();
        if hearts {
            state.hearts.hit();
        } else if !system.endless[1] {
            let next = crate::hits::next(system, own);
            wear(system, state, block, name, next);
        }
        let_feel(system, &mut state.passed);
        give_back(system, state);
        show(system, state, "");
        (state.hurt, state.leap, state.air, state.roll) = (None, None, None, None);
        (state.dive, state.drill, state.skid, state.unroll, state.veil) = (false, false, false, false, false);
        (state.spin, state.swing, state.flip) = (0, 0, 0);
        if let Some(cap) = state.cap.as_mut() {
            (cap.round, cap.path, cap.after, cap.held, cap.home) = (false, None, None, HOLD_STEPS, true);
        }
    }
    let real = state.real.is_some();
    let collider = system.memory.read32(ground - GROUND + 8);
    page(system, state);
    let mut rescue = std::mem::take(&mut state.rescue);
    rescue.looks(system, state.page, collider);
    let next = rescue.step(grounded);
    state.rescue = rescue;
    match next {
        Now::Flies(to, pose) => {
            for (i, v) in [to[0], to[1], to[2], 0.0, 0.0, 0.0].into_iter().enumerate() {
                now[i] = v.to_bits();
                system.memory.write32(block + [0, 4, 8, 0x24, 0x28, 0x2C][i], now[i]);
            }
            if !move_.starts_with("Fall") {
                go(system, ground, FALL);
            }
            if real {
                show(system, state, pose);
            }
        }
        Now::Falls(first) => {
            // it's no hard landing: the fall is this short
            if first {
                go(system, ground, FALL);
                state.rescue.rides.returns(system, at);
            }
            for i in [3, 5] {
                now[i] = 0;
                system.memory.write32(block + [0, 4, 8, 0x24, 0x28, 0x2C][i], 0);
            }
        }
        Now::Done | Now::Nothing => {
            show(system, state, "");
            return false;
        }
    }
    state.name = move_;
    state.run = 0.0;
    state.grounded = false;
    state.since_landing = 0;
    (state.bounced, state.thrown, state.caught, state.whirl) = (false, false, false, 0);
    state.last = *now;
    cap(system, state, block, 0.0, false);
    true
}

/// a step at an edge, true when that's all he does
fn ledge(system: &mut System, state: &mut Odyssey, block: u32, ground: u32, name: u32, now: &mut [u32; 6]) -> bool {
    use crate::ledge::Now;
    let was = *now;
    let read = |i: usize| f32::from_bits(was[i]);
    let at = [read(0), read(1), read(2)];
    let grounded = system.memory.read8(ground) == 1;
    let collider = system.memory.read32(ground - GROUND + 8);
    let name = called(system, name);
    let mut put = |system: &mut System, at: [f32; 3], speed: f32| {
        for (i, v) in [at[0], at[1], at[2], 0.0, speed, 0.0].into_iter().enumerate() {
            now[i] = v.to_bits();
            system.memory.write32(block + [0, 4, 8, 0x24, 0x28, 0x2C][i], now[i]);
        }
    };
    if !state.ledge.holds() {
        let falls = ["Fall", "Jump", "WallSlide", "WallKeep"].iter().any(|own| name.starts_with(own)) && !grounded && read(4) < 0.0;
        if !falls || state.dive || state.drill {
            return false;
        }
        let facing = [0xC, 0x14].map(|o| f32::from_bits(system.memory.read32(block + o)));
        let mut ledge = std::mem::take(&mut state.ledge);
        let took = ledge.take(system, collider, at, (facing[0], facing[1]));
        state.ledge = ledge;
        if !took {
            return false;
        }
        (state.leap, state.air, state.roll, state.spin, state.run) = (None, None, None, 0, 0.0);
        (state.bounced, state.thrown, state.caught, state.whirl) = (false, false, false, 0);
    } else if !["Land", "Wait", "Move", "Fall", "Turn", "Squat", "Walk", "Run", "Jump", "Area", "WallSlide", "WallKeep"].iter().any(|own| name.starts_with(own)) {
        log::debug!("odyssey: off the edge, {name}");
        state.ledge.forget();
        show(system, state, "");
        return false;
    }
    let stick = stick(system).unwrap_or_default();
    let mut ledge = std::mem::take(&mut state.ledge);
    let first = ledge.start();
    let jump = state.since_jump <= 2;
    let next = ledge.step(system, collider, first.unwrap_or(at), grounded, stick, jump);
    log::trace!("odyssey: at {:.1} {:.1} {:.1}, edge {next:?}", at[0], at[1], at[2]);
    state.ledge = ledge;
    match next {
        Now::Holds(pose, facing, to) => {
            if let Some(to) = to.or(first) {
                put(system, to, 0.0);
            }
            system.memory.write32(block + 0xC, facing.0.to_bits());
            system.memory.write32(block + 0x14, facing.1.to_bits());
            show(system, state, pose);
        }
        Now::Up | Now::Lost => show(system, state, ""),
        Now::Drops(to) => {
            put(system, to, LEDGE_DROP.rise);
            go(system, ground, FALL);
            show(system, state, "");
            state.leap = Some((LEDGE_DROP, LEDGE_DROP.rise, 0.0));
        }
        Now::Jumps => {
            put(system, at, LEDGE_JUMP.rise);
            go(system, ground, FALL);
            show(system, state, "LedgeJump");
            state.leap = Some((LEDGE_JUMP, LEDGE_JUMP.rise, 6.0));
            state.since_jump = 99;
        }
    }
    (state.leapt, state.owed) = (1, 0.0);
    state.grounded = matches!(next, Now::Holds(..) | Now::Up);
    state.name = name;
    state.last = *now;
    true
}

/// the stick's last places count for a spin, this many at most, and how much it has to go round them: once is 3.1. As tried in
/// real Odyssey: 660 degrees at any speed from 10 a frame up, none at 8 a frame however long
const ROUNDS: usize = 72;
const ROUND: f32 = 5.5;
/// and never sooner than after so many frames: at 36 degrees a frame it took 29, at 45 one more
const SOONEST: usize = 28;
/// the stick may be let go of for so many between two pushes, as w/ keys one after another
const LOOSE: usize = 9;
/// less while he spins already
const ROUND_ON: f32 = 1.4;

/// how much the stick went round, by the area it swept: a dip, a pause or a twitch back only counts a little less, like in
/// Odyssey, which adds it up the same way. More to one side than the other is more than nothing
fn swept(places: &[(f32, f32)]) -> f32 {
    // pushed half the way is far enough
    let full = |(x, y): (f32, f32)| {
        let far = x.hypot(y).max(0.5);
        (x / far, y / far)
    };
    let mut pushed: Vec<(usize, (f32, f32))> = Vec::with_capacity(places.len());
    pushed.extend(places.iter().copied().enumerate().filter(|(_, (x, y))| x.hypot(*y) > 0.2));
    pushed.windows(2).filter(|two| two[1].0 - two[0].0 <= LOOSE).map(|two| {
        let ((ax, ay), (bx, by)) = (full(two[0].1), full(two[1].1));
        // between far apart ones a fast thumb took the curve and not the straight line
        let (cross, dot) = (ax * by - ay * bx, ax * bx + ay * by);
        if dot < -0.9 { 0.0 } else { cross.atan2(dot) * 0.5 * (ax.hypot(ay) * bx.hypot(by)).min(1.0) }
    }).sum()
}

/// whether it went round far enough and for long enough for a spin to begin
fn enough(places: &[(f32, f32)], round: f32) -> bool {
    round.abs() > ROUND && places.iter().position(|(x, y)| x.hypot(*y) > 0.2).is_some_and(|first| places.len() - first > SOONEST)
}

/// the stick going round nearly twice within a second is a spin, like in Odyssey
fn turn(system: &mut System, state: &mut Odyssey) {
    let stick = system.services.hid.input;
    let pushed = stick.circle_x.hypot(stick.circle_y) >= 0.7;
    // he stands there although the stick is pushed: the game doesn't listen (a text, the end of a level)
    state.deaf = if state.idle > 6 { 99 } else if pushed && state.name == "Wait" { state.deaf.saturating_add(1) } else { 0 };
    if state.deaf > 12 {
        state.spin = 0;
    }
    // a throw isn't cut short by the stick still going round
    if state.swing > 0 || state.deaf > 12 {
        state.stick.clear();
        return;
    }
    if state.stick.len() >= ROUNDS {
        state.stick.remove(0);
    }
    state.stick.push((stick.circle_x, stick.circle_y));
    let round = swept(&state.stick);
    if (if state.spin > 0 { round.abs() > ROUND_ON } else { enough(&state.stick, round) }) && state.leap.is_none() && !state.dive && state.grounded {
        if state.spin == 0 {
            log::debug!("odyssey: spinning");
        }
        state.spin = SPIN_STEPS;
        // the stick going round looked like turning back at first
        (state.flip, state.skid) = (0, false);
        state.wise = round.signum();
        show(system, state, if state.wise < 0.0 && state.real.is_some() { "SpinR" } else { "Spin" });
        state.stick.drain(..state.stick.len() - 1);
    }
    log::trace!("odyssey: stick {:.2} {:.2}, round {round:.2}, spin {}", stick.circle_x, stick.circle_y, state.spin);
}

/// sends the game's player into another of its moves with its next step, the way its own rules do
fn go(system: &mut System, ground: u32, node: u32) -> bool {
    let player = ground - GROUND;
    let Some(graph) = pointer(system, player + 0x48) else { return false };
    // the node must be one: its first word is their table
    if system.memory.read32(player + node) != NODES {
        return false;
    }
    system.memory.write32(graph + 4, player + node);
    true
}

/// follows Cappy for a step: holds him out there while the button is down, puts Mario's own power-up back when he returns.
/// True when Mario comes down on him.
/// Cappy goes past what there is to collect: coins and items he comes near don't feel anything for a frame.
/// Not those next to Mario, who still gets them. Enemies and switches feel him like always
fn leave_alone(system: &mut System, numb: &mut Vec<(u32, u32, u32)>, mario: [f32; 3], cappy: [f32; 3]) {
    let near = |at: [f32; 3], to: [f32; 3], far: f32| (0..3).map(|i| (at[i] - to[i]).powi(2)).sum::<f32>() < far * far;
    for one in crate::pipes::actors(system) {
        let Some(at) = crate::pipes::place(system, one) else { continue };
        if !near(at, cappy, 450.0) || near(at, mario, 260.0) {
            continue;
        }
        let name = system.memory.read32(one + 0x10);
        if system.memory.mapping_at(name).is_none() {
            continue;
        }
        let name = system.memory.read_cstring(name, 32);
        if !["Coin", "Kinoko", "Item", "SuperStar", "SuperLeaf", "FireFlower", "BoomerangFlower"].iter().any(|kind| name.starts_with(kind)) {
            continue;
        }
        let Some(group) = pointer(system, one + 0x30) else { continue };
        let Some(sensors) = pointer(system, group + 8) else { continue };
        for i in 0..system.memory.read32(group).min(8) {
            let Some(sensor) = pointer(system, sensors + i * 4) else { continue };
            let wide = system.memory.read32(sensor + WIDE);
            if wide != NOTHING {
                system.memory.write32(sensor + WIDE, NOTHING);
                numb.push((sensor, one, wide));
            }
        }
    }
}

/// the parts of one of the game's things that feel others
pub(crate) fn sensors(system: &mut System, one: u32) -> Vec<u32> {
    let Some(group) = pointer(system, one + 0x30) else { return Vec::new() };
    let Some(list) = pointer(system, group + 8) else { return Vec::new() };
    let count = system.memory.read32(group).min(8);
    (0..count).filter_map(|i| pointer(system, list + i * 4).filter(|&sensor| system.memory.mapping_at(sensor + 0x28).is_some() && system.memory.read32(sensor + 0x28) == one)).collect()
}

/// one of the game's things doesn't feel Mario any more, nor he it, `off` says which of its sensors that took
pub(crate) fn pass_through(system: &mut System, off: &mut Vec<(u32, u32)>, one: u32) {
    let others = sensors(system, one);
    for &sensor in &others {
        system.memory.write16(sensor + FELT, 0);
        if system.memory.read8(sensor + FEELS) == 1 && system.memory.read32(FEEL) == 0xE92D_4010 && system.memory.read32(FEEL_NOT) == 0xE92D_4010 {
            if let Err(error) = system.call_guest(FEEL_NOT, &[sensor], 100_000) {
                log::warn!("odyssey: {error}");
            }
            off.push((sensor, one));
        }
    }
    // what he has felt this step he acts on in the next
    let Some(mario) = actor(system) else { return };
    for sensor in sensors(system, mario) {
        let Some(list) = pointer(system, sensor + FELT + 2) else { continue };
        let count = u32::from(system.memory.read16(sensor + FELT)).min(64);
        let felt: Vec<u32> = (0..count).map(|i| system.memory.read32(list + 4 * i)).filter(|one| !others.contains(one)).collect();
        for (i, one) in felt.iter().enumerate() {
            system.memory.write32(list + 4 * i as u32, *one);
        }
        system.memory.write16(sensor + FELT, felt.len() as u16);
    }
}

/// and now it does
pub(crate) fn let_feel(system: &mut System, off: &mut Vec<(u32, u32)>) {
    for (sensor, owner) in off.drain(..) {
        if system.memory.mapping_at(sensor + 0x28).is_some() && system.memory.read32(sensor + 0x28) == owner && system.memory.read8(sensor + FEELS) == 0 {
            if let Err(error) = system.call_guest(FEEL, &[sensor], 100_000) {
                log::warn!("odyssey: {error}");
            }
        }
    }
}

/// they feel again
fn feel_again(system: &mut System, numb: &mut Vec<(u32, u32, u32)>) {
    for (sensor, owner, wide) in numb.drain(..) {
        if system.memory.mapping_at(sensor + 0x28).is_some() && system.memory.read32(sensor + 0x28) == owner {
            if system.memory.read32(sensor + WIDE) == NOTHING {
                system.memory.write32(sensor + WIDE, wide);
            }
        }
    }
}

/// how far round a sensor feels, and what leaves none w/ the 80 and 90 of Cappy's own two
const WIDE: u32 = 0x14;
const NOTHING: u32 = 0xC2AA_0000;
/// whether it feels at all, and the game's functions for that
const FEELS: u32 = 0x24;
const FEEL: u32 = 0x001E_B9FC;
const FEEL_NOT: u32 = 0x001E_BA48;
/// how many others it feels now, and after that the list of them
const FELT: u32 = 0x1A;

fn cap(system: &mut System, state: &mut Odyssey, block: u32, vy: f32, held: bool) -> bool {
    feel_again(system, &mut state.numb);
    let Some(mut cap) = state.cap.take() else { return false };
    let figure = block + FIGURE;
    if let (Some(to), Some(thrown)) = (state.stuck, boomerang(system)) {
        // in the mouth of a Piranha Plant
        (cap.steps, cap.flying, cap.held, cap.round, cap.path, cap.after, cap.last) = (50, cap.flying.max(LENT + 1), 0, false, None, None, to);
        put(system, thrown, to);
        put(system, thrown + SPEED, [0.0; 3]);
        if let Some(body) = pointer(system, thrown - THROWN_AT + 0x20).filter(|body| system.memory.mapping_at(body + LAST_AT + 8).is_some()) {
            put(system, body + LAST_AT, to);
        }
        if let Some(keeper) = pointer(system, thrown - THROWN_AT + 0x2C) {
            system.memory.write32(keeper + 8, IDLE);
        }
        if system.memory.read32(figure) == BOOMERANG {
            system.memory.write32(figure, cap.own);
        }
        state.cap = Some(cap);
        return false;
    }
    cap.steps += 1;
    let Some(at) = boomerang(system) else {
        if system.memory.read32(figure) == BOOMERANG {
            system.memory.write32(figure, cap.own);
        }
        state.hat.take_off(system);
        return false;
    };
    let read = |system: &mut System, from: u32| [0, 4, 8].map(|i| f32::from_bits(system.memory.read32(from + i)));
    let (mario, now) = (read(system, block), read(system, at));
    if !state.extras.collects {
        leave_alone(system, &mut state.numb, mario, now);
    }
    let far = (now[0] - mario[0]).hypot(now[2] - mario[2]);
    // a dive straight at him: he waits to be jumped on, as with the button down, instead of coming home into Mario's hands
    let held = held || state.dive && cap.turned && !state.grounded && !state.bounced && {
        let (way, to) = ([3, 5].map(|i| f32::from_bits(system.memory.read32(block + i * 4))), [cap.last[0] - mario[0], cap.last[2] - mario[2]]);
        let long = way[0].hypot(way[1]).max(0.01);
        (way[0] * to[0] + way[1] * to[1]) / long > 0.0 && ((way[0] * to[1] - way[1] * to[0]) / long).abs() < REACH.0
    };
    // the phase the game has him in, or goes to next
    let keeper = pointer(system, at - THROWN_AT + 0x2C);
    let body = pointer(system, at - THROWN_AT + 0x20).filter(|body| system.memory.mapping_at(body + LAST_AT + 8).is_some());
    let phase = keeper.map_or(0, |keeper| match system.memory.read32(keeper + 8) {
        0 => system.memory.read32(keeper + 4),
        next => next,
    });
    log::trace!("odyssey: cap step {} at {now:.0?}, {far:.0} out, held {}, phase {phase:X}", cap.steps, cap.held);
    // one that lay on the ground before is still in the hand
    cap.flew |= !matches!(phase, IDLE | LYING);
    if cap.steps == REFUSED && phase == IDLE && !cap.flew && cap.own != BOOMERANG {
        if let Some(keeper) = keeper {
            log::debug!("odyssey: Cappy flies by himself, {}", state.name);
            let front = [0xC, 0x14].map(|o| f32::from_bits(system.memory.read32(block + o)));
            let long = front[0].hypot(front[1]).max(0.01);
            (cap.slung, cap.flew) = (true, true);
            if cap.round {
                // turning on the spot the game throws nothing: he goes round Mario all the same, from the beginning
                if system.memory.read32(figure) == BOOMERANG {
                    state.returned = RETURNED;
                    system.memory.write32(figure, cap.own);
                }
            } else {
                (cap.path, cap.flying) = (Some((false, mario, (front[0] / long, front[1] / long))), LENT - 1);
            }
            // he was made ready for the game to bring him, which it won't: he'd fly unseen and touch nothing
            let thrown = at - THROWN_AT;
            if system.memory.read8(thrown + GONE) != 0 && system.memory.read32(APPEAR) == 0xE92D_4010 {
                if let Err(error) = system.call_guest(APPEAR, &[thrown], 200_000) {
                    log::warn!("odyssey: {error}");
                }
            }
            system.memory.write32(keeper + 8, FLY);
        }
    }
    // back in the hand, or never thrown, and nothing out there may last for good
    let back = cap.home && cap.held >= HOLD_STEPS && far < 30.0 && (now[1] - mario[1] - 45.0).abs() < 60.0;
    cap.there = if back { cap.there + 1 } else { 0 };
    let ignored = cap.there > 4;
    if ignored || phase == IDLE && (cap.flew && (!cap.slung || cap.steps > REFUSED + 3) || cap.steps > if cap.round { 30 } else { 14 }) || cap.steps > 200 {
        if system.memory.read32(figure) == BOOMERANG {
            state.returned = RETURNED;
            system.memory.write32(figure, cap.own);
        }
        let thrown = at - THROWN_AT;
        // the game takes away the ones it caught: one that's still there would hang in the air for good
        let hangs = cap.flew && !ignored && system.memory.read8(thrown + GONE) == 0;
        log::debug!("odyssey: Cappy is done after {} steps, {far:.0} out, phase {phase:X}{}", cap.steps, if hangs { ", still in the air" } else { "" });
        if (!cap.flew || ignored || hangs) && system.memory.read32(PUT_AWAY) == 0xE92D_4010 {
            // brought for a throw that never came, or nobody takes him: away again
            system.memory.write8(thrown + GONE, 0);
            if let Err(error) = system.call_guest(PUT_AWAY, &[thrown], 200_000) {
                log::warn!("odyssey: {error}");
            }
        }
        state.hat.take_off(system);
        return false;
    }
    // like in Odyssey he's in the hand while Mario winds up; the game only shows a boomerang from the moment it flies
    let real = !state.lent.is_empty() && state.real.is_some();
    if (!cap.round || real) && cap.flying == 0 && cap.steps < if real { LEAVES } else { 5 } {

        let hand = actor(system).and_then(|actor| crate::cappy::hand(system, actor, mario));
        if let Some(hand) = hand {
            // the joints are the ones of the last picture, he's a step ahead: as far round Mario as the hand went before
            let round = |at: [f32; 3]| ((at[2] - mario[2]).atan2(at[0] - mario[0]), (at[2] - mario[2]).hypot(at[0] - mario[0]));
            let ((angle, wide), (before, _)) = (round(hand), round(cap.last));
            let by = (angle - before + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            let angle = angle + if cap.steps > 2 && wide > 12.0 { by.clamp(-1.2, 1.2) } else { 0.0 };
            let there = [mario[0] + angle.cos() * wide, hand[1], mario[2] + angle.sin() * wide];
            cap.last = hand;
            let thrown = at - THROWN_AT;
            if phase == IDLE && cap.steps == 2 && system.memory.read8(thrown + GONE) != 0 && system.memory.read32(APPEAR) == 0xE92D_4010 {
                if let Err(error) = system.call_guest(APPEAR, &[thrown], 200_000) {
                    log::warn!("odyssey: {error}");
                }
            }
            if cap.steps > 1 {
                put(system, at, there);
                if let Some(body) = body {
                    put(system, body + LAST_AT, there);
                }
            }
            // the game only throws one that isn't there, and brings it then
            if phase == IDLE && cap.steps == 4 {
                system.memory.write8(thrown + GONE, 1);
            }
        }
        state.cap = Some(cap);
        return false;
    }
    if !cap.flew {
        state.cap = Some(cap);
        return false;
    }
    let mut now = now;
    if cap.flying == 0 {
        // he leaves from the hand of the suit Mario isn't wearing, which stands where the level began
        let front = [3, 5].map(|i| f32::from_bits(system.memory.read32(block + i * 4)));
        let on = LEAD / front[0].hypot(front[1]).max(0.01);
        now = [mario[0] - front[1] * HAND + front[0] * on, mario[1] + THROW_HIGH, mario[2] + front[0] * HAND + front[1] * on];
        put(system, at, now);
        // and flies the way that suit faces: Mario's own way, as fast
        let speeds = [0, 4, 8].map(|i| f32::from_bits(system.memory.read32(at + SPEED + i)));
        let (speed, length) = (speeds[0].hypot(speeds[2]), front[0].hypot(front[1]));
        if speed.is_finite() && length > 0.01 {
            put(system, at + SPEED, [front[0] / length * speed, speeds[1], front[1] / length * speed]);
        }
        // the game looks for walls between where he was and where he is: from the level's start he'd hang behind one
        if let Some(body) = body {
            put(system, body + LAST_AT, now);
        }
    }
    cap.flying += 1;
    // the streaks behind a boomerang aren't his
    still(system, state.page, at - THROWN_AT, "Spin");
    // on his way: from here on the game needs no boomerang suit, and whatever happens now (a hit, the end of the level) happens
    // to the Mario he really is
    if cap.flying == LENT && system.memory.read32(figure) == BOOMERANG {
        state.returned = RETURNED;
        system.memory.write32(figure, cap.own);
    }
    let out = cap.flying > 3;
    if cap.round && !cap.turned {
        let step = cap.flying as usize - 1;
        // the game's own throw is over long before he has stopped turning
        if step == 0 && real {
            show(system, state, if cap.wise < 0.0 { "SpinOutR" } else { "SpinOutL" });
        }
        // the game counts how long he's under way, and has Mario catch him from the tenth step on when he comes near
        if let Some(keeper) = keeper.filter(|&keeper| system.memory.read32(keeper + 0xC) > 5) {
            system.memory.write32(keeper + 0xC, 5);
        }
        let (wide, round) = SPIN_WAY.get(step).copied().unwrap_or_else(|| {
            let more = (step + 1 - SPIN_WAY.len()) as f32;
            ((SPIN_WAY[15].0 + more * SPIN_WIDER).min(SPIN_WIDEST), SPIN_WAY[15].1 + more * SPIN_ROUND)
        });
        let from = *cap.from.get_or_insert((cap.last[2] - mario[2]).atan2(cap.last[0] - mario[0]));
        let wise = if cap.wise < 0.0 { 1.0 } else { -1.0 };
        let angle = from + wise * round.to_radians();
        if let Some(keeper) = keeper.filter(|_| phase != FLY) {
            system.memory.write32(keeper + 8, FLY);
        }
        let at_step = [mario[0] + angle.cos() * wide, mario[1] + 70.0, mario[2] + angle.sin() * wide];
        put(system, at, at_step);
        if let Some(body) = body {
            put(system, body + LAST_AT, at_step);
        }
        cap.last = at_step;
        cap.turned = step > SPIN_TIME;
        cap.held = HOLD_STEPS;
        cap.home = true;
        state.cap = Some(cap);
        return false;
    }
    // up over his head, or fast and far along the ground
    if let Some((up, from, way)) = cap.path.filter(|(up, ..)| (out || *up) && !cap.turned) {
        let step = cap.flying as f32 - if up { 0.0 } else { 3.0 };
        let (along, height, last) = if cap.slung { (60.0 + step * SLUNG.0, THROW_HIGH, (SLUNG.1 - 60.0) / SLUNG.0) } else if up { (45.0, (100.0 + step * 60.0).min(UP_THROW), UP_THROW / 60.0 - 1.0) } else { (step * 75.0, 25.0, LOW_THROW / 75.0) };
        let place = |along: f32| [from[0] + way.0 * along, from[1] + height, from[2] + way.1 * along];
        let mut to = place(along);
        // the game doesn't look for walls in the way of one it never threw
        let mut wall = false;
        if cap.slung && cap.after.is_none() {
            let before = place(if along > 60.0 { along - SLUNG.0 } else { 0.0 });
            let collider = player(system).map_or(0, |(_, ground, _)| system.memory.read32(ground - GROUND + 8));
            if state.rescue.walls().free(system, collider, before, [0, 1, 2].map(|i| to[i] - before[i])) < 1.0 {
                log::debug!("odyssey: Cappy is up against something, {along:.0} out");
                (to, wall) = (before, true);
            }
        }
        put(system, at, to);
        // the game never threw this one: it would have him stop at once. And nobody catches him on his way out, as w/ the spin throw
        if let Some(keeper) = keeper.filter(|_| cap.slung) {
            if phase != FLY {
                system.memory.write32(keeper + 8, FLY);
            }
            if system.memory.read32(keeper + 0xC) > 5 {
                system.memory.write32(keeper + 0xC, 5);
            }
            if let Some(body) = body {
                put(system, body + LAST_AT, to);
            }
        }
        cap.last = to;
        cap.turned = wall || step >= last;
        cap.home = true;
        state.cap = Some(cap);
        return false;
    }
    // when that's wanted, another press while he is out sends him after the nearest enemy, also on his way home
    if out && state.extras.homing && cap.after.is_none() && state.since_press < 2 && !state.dive && !state.name.starts_with("HipDrop") {
        cap.after = enemy(system, now);
        if cap.after.is_some() {
            cap.held = 0;
            state.wanted = 0;
        }
    }
    // straight home, wherever Mario is by now: a boomerang would miss him when he moves
    if cap.home && (cap.held >= HOLD_STEPS || !held && cap.held >= cap.stop) && cap.after.is_none_or(|_| cap.held >= HOLD_STEPS) {
        let goal = [mario[0], mario[1] + 45.0, mario[2]];
        let by = [0, 1, 2].map(|i| goal[i] - cap.last[i]);
        let length = (by[0] * by[0] + by[1] * by[1] + by[2] * by[2]).sqrt();
        let most = if state.name.starts_with("Swim") { COMES.2 } else { COMES.1 };
        let comes: f32 = (0..2).map(|_| { cap.fast = (cap.fast + COMES.0).min(most); cap.fast }).sum();
        let part = (if cap.quick { HURRY } else { comes } / length.max(1.0)).min(1.0);
        cap.last = [0, 1, 2].map(|i| cap.last[i] + by[i] * part);
        put(system, at, cap.last);
        // no wall keeps him, and after a bump the game has him lie where he fell: on his way home it catches him
        if let Some(body) = body {
            put(system, body + LAST_AT, cap.last);
        }
        if let Some(keeper) = keeper.filter(|_| matches!(phase, FLY | DROPPED | FELL | LYING)) {
            system.memory.write32(keeper + 8, HOME);
        }
        cap.held = HOLD_STEPS;
        let near = mario[1] - cap.last[1];
        // only when he means to: diving at him or with the button down, else he catches him
        let bounce = !cap.quick && (state.dive || held) && length < REACH.0 && (REACH.1..REACH.2).contains(&near) && vy < 0.0 && !state.grounded && !state.bounced;
        state.cap = Some(cap);
        return bounce;
    }
    if let Some(enemy) = cap.after.filter(|_| cap.held < HOLD_STEPS) {
        let pose = system.memory.read32(enemy + 0x14);
        let goal = [4, 8, 12].map(|i| f32::from_bits(system.memory.read32(pose + i)));
        let goal = [goal[0], goal[1] + 45.0, goal[2]];
        let from = if cap.turned { cap.last } else { now };
        let by = [0, 1, 2].map(|i| goal[i] - from[i]);
        let length = (by[0] * by[0] + by[1] * by[1] + by[2] * by[2]).sqrt();
        let part = (HOMING / length.max(1.0)).min(1.0);
        let to = [0, 1, 2].map(|i| from[i] + by[i] * part);
        put(system, at, to);
        cap.last = to;
        cap.turned = true;
        cap.home = true;
        cap.held += 1;
        // there, or it's gone: home
        if part >= 1.0 || system.memory.read8(enemy + 0x54) != 0 {
            cap.held = HOLD_STEPS;
        }
        state.cap = Some(cap);
        return false;
    }
    // out as fast and as far as in Odyssey: the game moves him, w/ his speed set anew each step, so walls and enemies stay its own
    if !cap.turned && !cap.round && cap.path.is_none() && cap.after.is_none() && matches!(phase, IDLE | FLY | BRAKE) {
        let speeds = [0, 8].map(|i| f32::from_bits(system.memory.read32(at + SPEED + i)));
        let long = speeds[0].hypot(speeds[1]);
        if cap.way.is_none() && long.is_finite() && long > 1.0 {
            cap.way = Some((speeds[0] / long, speeds[1] / long));
        }
        if let Some(way) = cap.way {
            // hardly any further than in the step before: up against a wall, where the game would push him in and out
            let step = cap.flying as usize - 1;
            let on = (now[0] - cap.last[0]) * way.0 + (now[2] - cap.last[2]) * way.1;
            let hit = step > 3 && OUT.get(step - 1).is_some_and(|&far| far > 20.0 && on < far * AGAINST);
            match OUT.get(step).filter(|_| !hit) {
                Some(&far) => {
                    put(system, at + SPEED, [way.0 * far, 0.0, way.1 * far]);
                    if let Some(keeper) = keeper {
                        if phase == BRAKE {
                            system.memory.write32(keeper + 8, FLY);
                        }
                        if system.memory.read32(keeper + 0xC) > 5 {
                            system.memory.write32(keeper + 0xC, 5);
                        }
                    }
                }
                None => {
                    put(system, at + SPEED, [0.0; 3]);
                    if hit {
                        log::debug!("odyssey: Cappy is up against something after {step} steps");
                    }
                    (cap.turned, cap.stop, cap.last) = (true, STOPS, if on < 0.0 { cap.last } else { now });
                }
            }
        }
    }
    // nobody catches him while he stands there for Mario to jump on
    if let Some(keeper) = keeper.filter(|&keeper| cap.turned && held && system.memory.read32(keeper + 0xC) > 5) {
        system.memory.write32(keeper + 0xC, 5);
    }
    // at the far end, or off a wall or a block: any phase but the ones of flying out
    // or still under way for the game but going nowhere, up against something
    let stuck = phase == FLY && [0, 1, 2].iter().all(|&i| (now[i] - cap.last[i]).abs() < 1.0);
    cap.turned |= out && (stuck || !matches!(phase, IDLE | FLY | BRAKE));
    if cap.turned && (held || cap.held < cap.stop) && cap.held < HOLD_STEPS {
        // the game takes him a bit nearer from there with each step: with Mario rolling at him that must not get him caught
        let away = if state.name == "Rolling" { CREEP / (cap.last[0] - mario[0]).hypot(cap.last[2] - mario[2]).max(1.0) } else { 0.0 };
        put(system, at, [cap.last[0] + (cap.last[0] - mario[0]) * away, cap.last[1], cap.last[2] + (cap.last[2] - mario[2]) * away]);
        cap.held += 1;
        cap.home = true;
    } else {
        cap.last = now;
        cap.home |= cap.turned;
    }
    let over = mario[1] - cap.last[1];
    let apart = (cap.last[0] - mario[0]).hypot(cap.last[2] - mario[2]);
    let near = apart < REACH.0 && (REACH.1..REACH.2).contains(&over);
    // within reach the game has Mario catch him, before this looks again: a fast roll bounces when its next step would get there
    let nearly = apart < REACH.0 + state.run && (REACH.1..REACH.2).contains(&over);
    let turned = cap.turned;
    let ran = cap.turned && held && cap.held > 2 && state.grounded && state.run > RUN_MIN;
    if out && nearly && ran {
        // Mario rolled over him: he's at his heels, out of reach, and stays there for a moment
        let part = UNDER / apart.max(1.0);
        cap.last = [mario[0] - (cap.last[0] - mario[0]) * part, mario[1] + 10.0, mario[2] - (cap.last[2] - mario[2]) * part];
        put(system, at, cap.last);
        state.cap = Some(cap);
        return true;
    }
    state.cap = Some(cap);
    out && near && turned && vy < 0.0 && !state.grounded && !state.bounced
}

fn put(system: &mut System, at: u32, to: [f32; 3]) {
    for (i, v) in to.iter().enumerate() {
        system.memory.write32(at + i as u32 * 4, v.to_bits());
    }
}

fn is(system: &mut System, at: u32, text: &str) -> bool {
    system.memory.mapping_at(at).is_some() && text.bytes().chain([0]).enumerate().all(|(i, c)| system.memory.read8(at + i as u32) == c)
}

/// the enemy in play that is nearest to a place: the game marks them w/ a body that is hit and another that attacks
fn enemy(system: &mut System, near: [f32; 3]) -> Option<u32> {
    let application = pointer(system, APPLICATION)?;
    let scene = pointer(system, application + 0x54)?;
    let actors = pointer(system, scene + 0x3C)?;
    system.memory.mapping_at(actors + 0x10)?;
    let count = system.memory.read32(actors + 0xC);
    let list = pointer(system, actors + 0x10)?;
    let actor = actor(system)?;
    let own = pointer(system, actor + 0xE4)?;
    let mut best: Option<(f32, u32)> = None;
    for i in 0..count.min(0x600) {
        let Some(one) = pointer(system, list + i * 4) else { continue };
        // out of play or far off screen
        if one == own || system.memory.read32(one) == THROWN || system.memory.read16(one + 0x54) != 0 {
            continue;
        }
        let Some(pose) = pointer(system, one + 0x14) else { continue };
        let by = [4, 8, 12].iter().enumerate().map(|(i, o)| f32::from_bits(system.memory.read32(pose + o)) - near[i]).collect::<Vec<_>>();
        let far = by[0].hypot(by[2]);
        if far > HOMING_REACH || by[1].abs() > 400.0 || best.is_some_and(|(nearest, _)| far > nearest) {
            continue;
        }
        let Some(sensors) = pointer(system, one + 0x30) else { continue };
        let (n, Some(first)) = (system.memory.read32(sensors), pointer(system, sensors + 8)) else { continue };
        let (mut body, mut attack) = (false, false);
        for j in 0..n.min(8) {
            let Some(sensor) = pointer(system, first + j * 4) else { continue };
            let (name, kind) = (system.memory.read32(sensor), system.memory.read32(sensor + 4));
            body |= kind == 4 && is(system, name, "Body");
            attack |= matches!(kind, 4 | 6) && is(system, name, "Attack");
        }
        if body && attack {
            best = Some((far, one));
        }
    }
    log::debug!("odyssey: after {best:?}");
    best.map(|(_, one)| one)
}

/// the power-up's own boomerang is on its way
fn away(system: &mut System) -> bool {
    let Some(keeper) = boomerang(system).and_then(|at| pointer(system, at - THROWN_AT + 0x2C)) else { return false };
    let phase = match system.memory.read32(keeper + 8) {
        0 => system.memory.read32(keeper + 4),
        next => next,
    };
    !matches!(phase, 0 | IDLE | LYING)
}

/// the boomerang's phases that matter: in the hand and at the far end
const IDLE: u32 = 0x003E_F234;
const FLY: u32 = 0x003E_F238;
const HOME: u32 = 0x003E_F244;
const DROPPED: u32 = 0x003E_F250;
const FELL: u32 = 0x003E_F254;
const LYING: u32 = 0x003E_F260;
const BRAKE: u32 = 0x003E_F23C;
/// from the game's boomerang to its position, and how far to the side the throwing hand is
const THROWN_AT: u32 = 0xCC;
/// the byte that says it isn't there, and the game's function that brings it
const GONE: u32 = 0x54;
/// the game's own way to put it away
const PUT_AWAY: u32 = 0x0027_D250;
/// the boomerang's own way to come back, for nothing else
const APPEAR: u32 = 0x0016_19C0;
/// the step of Odyssey's throw he leaves the hand with
const LEAVES: u32 = 6;
/// from the player to what does his throws, a word it's known by, and its byte for one in the air
const THROWS_AT: u32 = 0x58;
const THROWS_KIND: u32 = 0x003F_0F80;
const MAY_THROW: u32 = 0x6D;
/// how fast a pound comes down
const POUND_FALL: f32 = -90.0;
const HAND: f32 = 50.0;
/// how high over Mario's feet Cappy flies (Odyssey's MarioCapCommonInfo), and how far ahead of him he starts: he comes to
/// a stop 676 away then, as read out of real Odyssey
const THROW_HIGH: f32 = 70.0;
const LEAD: f32 = 20.0;
/// the table of the game's boomerang
const THROWN: u32 = 0x003C_B000;

/// where the thrown thing's position is
/// Mario, all he can wear and Cappy
pub(crate) fn own(system: &mut System) -> Vec<u32> {
    let mut own: Vec<u32> = actor(system).into_iter().collect();
    if let Some((_, _, at)) = player(system) {
        let animator = at - 0x38;
        own.push(system.memory.read32(animator + 4));
        if let Some(suits) = pointer(system, animator + 8) {
            own.extend((0..8).filter_map(|suit| pointer(system, suits + suit * 4 + 0x10)));
        }
    }
    own.extend(boomerang(system).map(|at| at - THROWN_AT));
    own
}

fn boomerang(system: &mut System) -> Option<u32> {
    let actor = actor(system)?;
    let thrown = pointer(system, actor + 0xE4)?;
    system.memory.mapping_at(thrown + 0xE8)?;
    Some(thrown + 0x10 + THROWN_AT)
}

pub(crate) fn actor(system: &mut System) -> Option<u32> {
    let application = pointer(system, APPLICATION)?;
    pointer(system, application + 0x5C)
}

/// what the game plays when a boomerang is thrown
const THROWS: [&str; 2] = ["Boomerang", "DashSign"];

/// the game's own functions: showing an animation over the one its move plays, and back to that
const SHOW: u32 = 0x0014_F1F0;
const SHOW_OWN: u32 = 0x0014_F010;
const SAFE_STRING: u32 = 0x003D_9C3C;

/// puts one of the clips in the place of the game's throws, which start by themselves a step after the press
fn lend(system: &mut System, state: &mut Odyssey, name: &str) {
    give_back(system, state);
    let Some((_, _, at)) = player(system) else { return };
    if state.clips.is_empty() {
        state.clips = crate::poses::parse(include_str!("poses.txt"));
    }
    let Some(clip) = state.clips.iter().find(|clip| clip.name == name).cloned() else { return };
    // the suit changes with the throw, so every one of them gets it
    let animator = at - 0x38;
    let mut models = models(system, animator);
    if let Some(suits) = pointer(system, animator + 8) {
        for suit in 0..8 {
            if let Some(model) = pointer(system, suits + suit * 4 + 0x10).filter(|model| !models.contains(model)) {
                models.push(model);
            }
        }
    }
    for own in THROWS {
        let lent = state.poses.lend(system, &models, &clip, own);
        for &(entry, clip, _) in &lent {
            system.memory.write32(entry, clip);
        }
        log::debug!("odyssey: {name} in place of {own}, {} of {} models", lent.len(), models.len());
        state.lent.extend(lent);
    }
}

fn give_back(system: &mut System, state: &mut Odyssey) {
    for (entry, mine, own) in std::mem::take(&mut state.lent) {
        if system.memory.mapping_at(entry).is_some() && system.memory.read32(entry) == mine {
            system.memory.write32(entry, own);
        }
    }
}

/// the player's own model and the one of the suit he wears
fn models(system: &mut System, animator: u32) -> Vec<u32> {
    let mut models = vec![system.memory.read32(animator + 4)];
    if let Some(suits) = pointer(system, animator + 8) {
        let suit = system.memory.read32(suits + 0x2C);
        models.extend((suit < 8).then(|| pointer(system, suits + suit * 4 + 0x10)).flatten());
    }
    models
}

/// the file of the model he has on right now: small, tall, or a suit
pub(crate) fn worn(system: &mut System) -> Option<u32> {
    let (_, _, at) = player(system)?;
    let suits = pointer(system, at - 0x38 + 8)?;
    let suit = system.memory.read32(suits + 0x2C);
    let one = (suit < 8).then(|| pointer(system, suits + suit * 4 + 0x10)).flatten()?;
    crate::cappy::of(system, one).map(|(resource, _)| resource)
}

/// a page of memory to hand things to the game's functions in
fn page(system: &mut System, state: &mut Odyssey) {
    if state.page == 0 || system.memory.mapping_at(state.page).is_none() {
        let Some(block) = system.memory.phys.allocate_top(crate::memory::MemoryRegion::System, 0x1000) else {
            state.page = 0;
            return;
        };
        state.page = system.kernel.linear_base + (block.addr - zakuro_common::memory_map::FCRAM_PADDR);
        system.memory.map(state.page, block.addr, 0x1000, crate::memory::Permission::RW, crate::memory::MemoryState::Continuous);
    }
}

/// shows an animation over the one of the game's move, one of the clips here or else the game's by that name, "" ends it
pub fn show(system: &mut System, state: &mut Odyssey, name: &'static str) {
    if state.shown == name {
        return;
    }
    let Some((_, _, at)) = player(system) else { return };
    let animator = at - 0x38;
    // the function that shows one is the game's only when it looks like it
    if system.memory.read32(SHOW) != 0xE92D_4030 || system.memory.read32(SHOW_OWN) != 0xE92D_4070 {
        return;
    }
    state.shown = name;
    if name.is_empty() {
        if system.memory.read8(animator + 0x14) == 1 {
            if let Err(error) = system.call_guest(SHOW_OWN, &[animator], 200_000) {
                log::warn!("odyssey: {error}");
            }
        }
        return;
    }
    page(system, state);
    if state.page == 0 {
        return;
    }
    if state.clips.is_empty() {
        state.clips = crate::poses::parse(include_str!("poses.txt"));
    }
    let own = {
        // another of mine stands in for one only the real animations have
        let instead = match name {
            "Bounce" => "Flip",
            "SwimDash" => "Slide",
            _ => name,
        };
        let find = |name: &str| state.clips.iter().find(|clip| clip.name == name);
        find(name).or_else(|| find(instead)).cloned()
    };
    // the game's own jump without the real one
    let mut game = if name == "BounceAir" { "Jump" } else { name };
    let mut borrowed = Vec::new();
    if let Some(clip) = &own {
        let models = models(system, animator);
        borrowed = state.poses.prepare(system, &models, clip);
        if borrowed.is_empty() {
            return;
        }
        for &(entry, clip, _) in &borrowed {
            system.memory.write32(entry, clip);
        }
        game = crate::poses::BORROWED;
    }
    let mut bytes = game.as_bytes().to_vec();
    bytes.push(0);
    // a string of the game's: its table of functions, then the text
    system.memory.write_bytes(state.page + 0x10, &bytes);
    system.memory.write32(state.page, SAFE_STRING);
    system.memory.write32(state.page + 4, state.page + 0x10);
    if let Err(error) = system.call_guest(SHOW, &[animator, state.page], 200_000) {
        log::warn!("odyssey: {error}");
    }
    for (entry, _, before) in borrowed {
        system.memory.write32(entry, before);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// the stick going round `by` degrees a frame for so many turns, this far out: whether that's a spin
    fn spins(by: f32, turns: f32, far: f32, thumb: impl Fn(usize) -> f32) -> bool {
        after(by, turns, far, thumb).is_some()
    }

    /// and after how many frames
    fn after(by: f32, turns: f32, far: f32, thumb: impl Fn(usize) -> f32) -> Option<usize> {
        let mut places = Vec::new();
        (0..(turns * 360.0 / by) as usize).position(|i| {
            if places.len() >= ROUNDS {
                places.remove(0);
            }
            let (angle, far) = ((by * i as f32).to_radians(), far * thumb(i));
            places.push((far * angle.cos(), far * angle.sin()));
            enough(&places, swept(&places))
        })
    }

    /// degrees he turned after so many steps, measured in Odyssey: about 74 after 3 frames, 110 after 5, 125 after 7, 157 after 14
    #[test]
    fn turns_round_in_the_air_as_fast_as_in_odyssey() {
        let turned = |steps: usize, to: f32| {
            let (mut turn, mut front) = (AirTurn::default(), (1.0, 0.0));
            for _ in 0..steps {
                front = turn.step(front, (to.to_radians().cos(), to.to_radians().sin()));
            }
            front.1.atan2(front.0).to_degrees().abs()
        };
        assert!((80.0..100.0).contains(&turned(2, 179.0)), "{}", turned(2, 179.0));
        assert!((112.0..135.0).contains(&turned(3, 179.0)), "{}", turned(3, 179.0));
        assert!((150.0..175.0).contains(&turned(6, 179.0)), "{}", turned(6, 179.0));
        assert!((2.0..4.0).contains(&turned(1, 90.0)), "{}", turned(1, 90.0));
        assert!((turned(60, 90.0) - 90.0).abs() < 0.1);
    }

    #[test]
    fn a_turn_of_the_stick_is_a_spin() {
        // frames it took in real Odyssey
        for (by, took) in [(10.0, 67), (12.0, 54), (15.0, 45), (20.0, 33), (30.0, 29), (36.0, 29), (45.0, 30)] {
            let after = after(by, 4.0, 1.0, |_| 1.0).unwrap_or(0) as i32;
            assert!((after - took).abs() <= 5, "{by}: {after} for {took}");
        }
        // a thumb that doesn't reach the edge, and one that slips for a frame now and then
        assert!(spins(12.0, 2.0, 0.6, |_| 1.0));
        assert!(spins(15.0, 2.25, 1.0, |i| if i % 7 == 0 { 0.4 } else { 1.0 }));
    }

    #[test]
    fn keys_one_after_another_are_a_spin() {
        // up, right, down, left, up, each let go of before the next
        let keys = [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0), (0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0), (0.0, 1.0)];
        let gaps = |loose: usize| keys.iter().flat_map(|&key| [key; 5].into_iter().chain(std::iter::repeat_n((0.0, 0.0), loose))).collect::<Vec<_>>();
        assert!(swept(&gaps(0)).abs() > ROUND);
        assert!(swept(&gaps(4)).abs() > ROUND);
        assert!(swept(&gaps(12)).abs() < 0.1);
    }

    #[test]
    fn running_about_is_not() {
        assert!(!spins(5.0, 4.0, 1.0, |_| 1.0));
        assert!(!spins(12.0, 0.75, 1.0, |_| 1.0));
        // to and fro
        let places: Vec<_> = (0..50).map(|i| (if i / 5 % 2 == 0 { 1.0 } else { -1.0 }, 0.1)).collect();
        assert!(swept(&places).abs() < 1.0);
    }
}

