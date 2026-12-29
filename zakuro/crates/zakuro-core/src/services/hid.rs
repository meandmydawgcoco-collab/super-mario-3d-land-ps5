//! hid:USER, buttons, circle pad, touch screen and motion sensors


use std::sync::atomic::{AtomicU8, Ordering};
use crate::kernel::ipc::{CommandBuffer, Descriptor, Header};
use crate::kernel::object::{KObject, SharedMemory};
use crate::kernel::sync::ResetType;
use crate::System;

pub const SHARED_MEMORY_SIZE: u32 = 0x2B0;

/// offsets of the four ring buffers in the shared block
const PAD_BASE: u32 = 0x00;
const TOUCH_BASE: u32 = 0xA8;
const ACCELEROMETER_BASE: u32 = 0x108;
const GYROSCOPE_BASE: u32 = 0x158;

/// where the motion sensors' samples start in their sections (past the header and the raw sample) and how many each keeps
const MOTION_ENTRIES: u32 = 0x20;
const ACCELEROMETER_SAMPLES: u32 = 8;
const GYROSCOPE_SAMPLES: u32 = 32;
/// what the accelerometer reads for one g
const ONE_G: f32 = 512.0;
/// what the gyroscope reads for one degree a second, what
/// GetGyroscopeLowRawToDpsCoefficient tells titles
const GYROSCOPE_PER_DPS: f32 = 14.375;
/// the unit point GetGyroscopeLowCalibrateParam gives each axis, what other emulators report and titles expect
const GYROSCOPE_UNIT: i16 = 6700;
/// how often the sensors get read, once a frame
const SAMPLE_RATE: f32 = 60.0;
/// how the frontend aims for titles that aim by turning the console: the C stick's speed at full lean, in degrees
/// a second, and how fast the computer itself is turning right and up, in radians a second, from its own gyroscope
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aim {
    pub stick_speed: f32,
    pub device_turn: [f32; 2],
}

pub const DEFAULT_STICK_SPEED: f32 = 270.0;

pub static AIM: std::sync::Mutex<Aim> = std::sync::Mutex::new(Aim { stick_speed: DEFAULT_STICK_SPEED, device_turn: [0.0; 2] });
/// how far up or down the C stick can point the console, short of straight up or down
const LOOK_PITCH_LIMIT: f32 = 1.3;
/// a little lean on the stick that doesn't turn anything, so a worn stick doesn't drift the view
const LOOK_DEADZONE: f32 = 0.12;

bitflags::bitflags! {
    /// button bits exactly like the hardware reports them
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
    pub struct PadState: u32 {
        const A = 1 << 0;
        const B = 1 << 1;
        const SELECT = 1 << 2;
        const START = 1 << 3;
        const RIGHT = 1 << 4;
        const LEFT = 1 << 5;
        const UP = 1 << 6;
        const DOWN = 1 << 7;
        const R = 1 << 8;
        const L = 1 << 9;
        const X = 1 << 10;
        const Y = 1 << 11;
        /// the New 3DS's and the Circle Pad Pro's, ir:rst reports them (not HID), same places
        const ZL = 1 << 14;
        const ZR = 1 << 15;
        const C_STICK_RIGHT = 1 << 24;
        const C_STICK_LEFT = 1 << 25;
        const C_STICK_UP = 1 << 26;
        const C_STICK_DOWN = 1 << 27;
        /// set by the driver when the circle pad is pushed far enough one way, games use these instead of reading the axes
        const CIRCLE_RIGHT = 1 << 28;
        const CIRCLE_LEFT = 1 << 29;
        const CIRCLE_UP = 1 << 30;
        const CIRCLE_DOWN = 1 << 31;
    }
}

/// what the frontend feeds in each frame
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct InputState {
    pub buttons: PadState,
    /// circle pad, -1.0 to 1.0 on each axis
    pub circle_x: f32,
    pub circle_y: f32,
    /// the C stick, same deal
    pub c_stick_x: f32,
    pub c_stick_y: f32,
    /// touch position in screen pixels, when touched
    pub touch: Option<(u16, u16)>,
    /// how far the console's tilted from upright, in radians, toward the screen's right and toward its bottom,
    /// like dragging the mouse tilts it
    /// the sensors report that and how fast it changes
    pub tilt: [f32; 2],
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct HidState {
    pub shared_memory_handle: Option<u32>,
    pub shared_memory_address: u32,
    /// the physical pages behind the block
    pub shared_memory_paddr: u32,
    pub events: Vec<u32>,
    pub event_objects: Vec<crate::kernel::object::ObjectId>,
    pub previous: PadState,
    pub pad_index: u32,
    pub touch_index: u32,
    /// how many times a title turned each sensor on and not off yet, they only report while on
    pub accelerometer_users: u32,
    pub gyroscope_users: u32,
    pub accelerometer_index: u32,
    pub gyroscope_index: u32,
    /// the tick each section's ring last started over at, and the one b4, for the pad, touch, accelerometer and gyroscope
    pub reset_ticks: [(u64, u64); 4],
    /// how the console was turned a frame ago, for how fast it turns
    pub orientation: Option<Quaternion>,
    /// where the C stick has turned the console, round the upright axis then up or down, in radians,
    /// for titles that aim by turning the console, like Face Raiders
    #[serde(default)]
    pub look: [f32; 2],
    /// the part of a reading each sensor owes, it gives more than one a frame
    #[serde(default)]
    pub gyroscope_due: f32,
    #[serde(default)]
    pub accelerometer_due: f32,
    pub input: InputState,
}

pub fn handle(system: &mut System, buffer: &CommandBuffer, header: Header) -> bool {
    match header.command_id() {
        // GetIPCHandles => shared memory plus five event handles
        0x000A => {
            ensure_resources(system);
            let handle = system.services.hid.shared_memory_handle.unwrap_or(0);
            let events = system.services.hid.events.clone();

            buffer.set(&mut system.memory, 0, Header::new(0x000A, 1, 7).0);
            buffer.set(&mut system.memory, 1, 0);
            buffer.set(&mut system.memory, 2, Descriptor::handles(6));
            buffer.set(&mut system.memory, 3, handle);
            for (i, event) in events.iter().enumerate() {
                buffer.set(&mut system.memory, 4 + i as u32, *event);
            }
            true
        }
        // EnableAccelerometer / DisableAccelerometer / EnableGyroscopeLow /
        // DisableGyroscopeLow
        0x0011..=0x0014 => {
            let hid = &mut system.services.hid;
            match header.command_id() {
                0x0011 => hid.accelerometer_users += 1,
                0x0012 => hid.accelerometer_users = hid.accelerometer_users.saturating_sub(1),
                0x0013 => hid.gyroscope_users += 1,
                _ => hid.gyroscope_users = hid.gyroscope_users.saturating_sub(1),
            }
            buffer.reply(&mut system.memory, header.command_id(), &[]);
            true
        }
        // GetGyroscopeLowRawToDpsCoefficient
        0x0015 => {
            buffer.reply(&mut system.memory, 0x0015, &[(14.375f32).to_bits()]);
            true
        }
        // GetGyroscopeLowCalibrateParam, each axis's zero, plus one unit and minus one unit points as 16 bit values,
        // what a console's factory calibration gives. all zeros there make titles that scale by them read no turning at all
        0x0016 => {
            let axis = [0i16, GYROSCOPE_UNIT, -GYROSCOPE_UNIT];
            let halves: Vec<u16> = axis.iter().cycle().take(9).map(|&v| v as u16).chain([0]).collect();
            let words: Vec<u32> = halves.chunks(2).map(|pair| pair[0] as u32 | (pair[1] as u32) << 16).collect();
            buffer.reply(&mut system.memory, 0x0016, &words);
            true
        }
        // GetSoundVolume
        0x0017 => {
            buffer.reply(&mut system.memory, 0x0017, &[0x3F]);
            true
        }
        _ => false,
    }
}

fn ensure_resources(system: &mut System) {
    if system.services.hid.shared_memory_handle.is_some() {
        return;
    }

    let block = system
        .memory
        .phys
        .allocate(crate::memory::MemoryRegion::Base, SHARED_MEMORY_SIZE)
        .expect("HID shared memory");
    let object = system
        .kernel
        .objects
        .insert(KObject::SharedMemory(SharedMemory {
            name: "HID".into(),
            address: 0,
            size: SHARED_MEMORY_SIZE,
            paddr: block.addr,
            mapped_at: None,
        }));
    let handle = system
        .kernel
        .handles
        .create(&mut system.kernel.objects, object, "HID shared memory");
    system.services.hid.shared_memory_handle = Some(handle);

    for name in [
        "HID:PadOrTouch1",
        "HID:PadOrTouch2",
        "HID:Accelerometer",
        "HID:Gyroscope",
        "HID:DebugPad",
    ] {
        let (object, handle) = system.kernel.create_event(ResetType::OneShot, name);
        // signaled every frame, so kept whatever the title does w/ its handle, a closed one can't hand the event's place to the next object
        system.kernel.objects.add_ref(object);
        system.services.hid.events.push(handle);
        system.services.hid.event_objects.push(object);
    }
}

/// the C stick's direction bits
pub const C_STICK: PadState = PadState::C_STICK_RIGHT
    .union(PadState::C_STICK_LEFT)
    .union(PadState::C_STICK_UP)
    .union(PadState::C_STICK_DOWN);

/// the direction bits a stick pushed this far sets (right, left, up and down), past half way on an axis
pub fn directions(x: f32, y: f32, [right, left, up, down]: [PadState; 4]) -> PadState {
    const THRESHOLD: f32 = 0.5;
    let mut bits = PadState::empty();
    bits.set(right, x > THRESHOLD);
    bits.set(left, x < -THRESHOLD);
    bits.set(up, y > THRESHOLD);
    bits.set(down, y < -THRESHOLD);
    bits
}

/// offset of a section's ring of samples, past its header
const SECTION_ENTRIES: u32 = 0x28;

/// writes a word into the block's physical pages
fn put32(system: &mut System, paddr: u32, value: u32) {
    system.memory.write_physical(paddr, &value.to_le_bytes());
}

fn put16(system: &mut System, paddr: u32, value: u16) {
    system.memory.write_physical(paddr, &value.to_le_bytes());
}

/// the sections, in the order their reset ticks are kept
const PAD: usize = 0;
const TOUCH: usize = 1;
const ACCELEROMETER: usize = 2;
const GYROSCOPE: usize = 3;

/// writes the header every HID section starts w/,
/// the ticks its ring last started over at (latest then the one b4) and the index of the sample just written
/// readers count new samples by the index and take a changed tick as the ring having come round, so it only moves then
fn write_section_header(system: &mut System, section: u32, which: usize, index: u32, tick: u64) {
    let ticks = &mut system.services.hid.reset_ticks[which];
    if index == 0 {
        *ticks = (tick & 0x7FFF_FFFF_FFFF_FFFF, ticks.0);
    }
    let (latest, previous) = *ticks;
    put32(system, section, latest as u32);
    put32(system, section + 4, (latest >> 32) as u32);
    put32(system, section + 8, previous as u32);
    put32(system, section + 12, (previous >> 32) as u32);
    put32(system, section + 0x10, index);
}

/// appends one sample to each ring buffer and signals the pad event
pub fn update(system: &mut System, mut input: InputState) {
    if system.odyssey.hangs() || system.odyssey.skids() || system.odyssey.flies_on() {
        // the first two hold him there, the game thinks he stands; in a dive or a long jump it would turn him to the stick
        (input.circle_x, input.circle_y) = (0.0, 0.0);
    }
    let base = system.services.hid.shared_memory_paddr;
    if base == 0 {
        return;
    }

    // ZL, ZR and the C stick are ir:rst's to report
    let mut buttons = input.buttons & !(PadState::ZL | PadState::ZR | C_STICK | system.odyssey.hidden(input.buttons)) | system.odyssey.held();
    // the driver makes up the circle pad direction bits from the axes
    buttons |= directions(input.circle_x, input.circle_y, [
        PadState::CIRCLE_RIGHT,
        PadState::CIRCLE_LEFT,
        PadState::CIRCLE_UP,
        PadState::CIRCLE_DOWN,
    ]);

    let previous = system.services.hid.previous;
    let additions = buttons.bits() & !previous.bits();
    let removals = !buttons.bits() & previous.bits();
    system.services.hid.previous = buttons;

    let index = system.services.hid.pad_index;
    let next = (index + 1) % 8;
    system.services.hid.pad_index = next;

    let tick = system.cpu.cycles;
    write_section_header(system, base + PAD_BASE, PAD, next, tick);
    // the buttons held now, past the header
    put32(system, base + PAD_BASE + 0x1C, buttons.bits());

    // circle pad range is about ±150 on hardware
    let (push_x, push_y) = system.odyssey.pushed(input.circle_x, input.circle_y);
    let circle_x = (push_x.clamp(-1.0, 1.0) * 150.0) as i16;
    let circle_y = (push_y.clamp(-1.0, 1.0) * 150.0) as i16;

    let entry = base + PAD_BASE + SECTION_ENTRIES + next * 0x10;
    put32(system, entry, buttons.bits());
    put32(system, entry + 4, additions);
    put32(system, entry + 8, removals);
    put16(system, entry + 12, circle_x as u16);
    put16(system, entry + 14, circle_y as u16);

    // touch screen
    let touch_index = system.services.hid.touch_index;
    let touch_next = (touch_index + 1) % 8;
    system.services.hid.touch_index = touch_next;
    write_section_header(system, base + TOUCH_BASE, TOUCH, touch_next, tick);
    // the touch section's entries start earlier than the pad's, its header has no circle pad fields to make room for
    let touch_entry = base + TOUCH_BASE + 0x20 + touch_next * 8;
    match input.touch {
        Some((x, y)) => {
            put16(system, touch_entry, x);
            put16(system, touch_entry + 2, y);
            put32(system, touch_entry + 4, 1);
        }
        None => {
            put16(system, touch_entry, 0);
            put16(system, touch_entry + 2, 0);
            put32(system, touch_entry + 4, 0);
        }
    }

    let objects = system.services.hid.event_objects.clone();
    for object in objects.iter().take(2) {
        system.kernel.signal_event(*object);
    }

    // the sensors report the tilt and how fast it changes, tracked whether they're on or not, titles that turn one on wait for its event
    // while a title is reading the motion sensors the C stick turns the console, so a controller's right stick
    // (or a handheld's gyro mapped onto it) can aim. titles that use motion don't read the C stick for anything else
    let hid = &mut system.services.hid;
    if hid.gyroscope_users > 0 || hid.accelerometer_users > 0 {
        let aim = AIM.lock().map(|aim| *aim).unwrap_or(Aim { stick_speed: DEFAULT_STICK_SPEED, device_turn: [0.0; 2] });
        // a curve, so a little lean aims finely and a full one turns fast
        let lean = |v: f32| {
            let v = if v.abs() < LOOK_DEADZONE { 0.0 } else { v.clamp(-1.0, 1.0) };
            v.signum() * v.abs().powf(1.5)
        };
        let speed = aim.stick_speed.to_radians();
        let dt = 1.0 / SAMPLE_RATE;
        // right on the stick turns the console right, the way Face Raiders' radar expects
        let signs = GYROSCOPE_SIGNS.load(Ordering::Relaxed);
        let flip = |value: f32, bit: u8| if signs & bit == 0 { value } else { -value };
        // the stick's left and right run the other way from the handheld's own turning, which the player
        // confirmed against Face Raiders on an ROG Ally X w/ the default mode
        let turn = flip(-lean(input.c_stick_x) * speed + aim.device_turn[0], 1);
        let up = flip(lean(input.c_stick_y) * speed + aim.device_turn[1], 2);
        hid.look[0] = (hid.look[0] + turn * dt) % std::f32::consts::TAU;
        hid.look[1] = (hid.look[1] + up * dt).clamp(-LOOK_PITCH_LIMIT, LOOK_PITCH_LIMIT);
    }
    let [yaw, pitch] = hid.look;
    let tilt = [input.tilt[0], input.tilt[1] - pitch];
    let (gravity, rate) = motion(&mut system.services.hid, tilt, yaw, BOOK.load(Ordering::Relaxed));
    let accelerometer = gravity.map(|g| (g * ONE_G).round().clamp(-32768.0, 32767.0) as i16);
    // a real gyroscope is never quite still, its readings wobble a unit or so. some titles turn a reading into an axis
    // to rotate about and stop on one that's exactly zero, so the samples wobble by one unit, back and forth so it
    // all cancels out and the view never drifts
    let gyroscope = rate.map(|r| (r * GYROSCOPE_PER_DPS).round().clamp(-32768.0, 32767.0) as i16);
    // as many readings as the sensors give in a frame, a frame's worth of the same turn in each
    if system.services.hid.accelerometer_users > 0 {
        let hid = &mut system.services.hid;
        hid.accelerometer_due += ACCELEROMETER_RATE / SAMPLE_RATE;
        let count = hid.accelerometer_due.floor();
        hid.accelerometer_due -= count;
        for _ in 0..count as u32 {
            let index = (system.services.hid.accelerometer_index + 1) % ACCELEROMETER_SAMPLES;
            system.services.hid.accelerometer_index = index;
            let raw = accelerometer_raw(accelerometer);
            motion_sample(system, base + ACCELEROMETER_BASE, ACCELEROMETER, index, tick, accelerometer, raw);
        }
        if let Some(&event) = objects.get(2) {
            system.kernel.signal_event(event);
        }
    }
    if system.services.hid.gyroscope_users > 0 {
        let hid = &mut system.services.hid;
        hid.gyroscope_due += GYROSCOPE_RATE / SAMPLE_RATE;
        let count = hid.gyroscope_due.floor();
        hid.gyroscope_due -= count;
        for _ in 0..count as u32 {
            let index = (system.services.hid.gyroscope_index + 1) % GYROSCOPE_SAMPLES;
            system.services.hid.gyroscope_index = index;
            let wobble = if index % 2 == 0 { 1 } else { -1 };
            let sample = gyroscope.map(|v| (v as i32 + wobble).clamp(-32768, 32767) as i16);
            motion_sample(system, base + GYROSCOPE_BASE, GYROSCOPE, index, tick, sample, gyroscope_raw(sample));
        }
        if let Some(&event) = objects.get(3) {
            system.kernel.signal_event(event);
        }
    }
}

/// a rotation, w then x, y and z
pub type Quaternion = [f32; 4];

fn multiply([aw, ax, ay, az]: Quaternion, [bw, bx, by, bz]: Quaternion) -> Quaternion {
    [
        aw * bw - ax * bx - ay * by - az * bz,
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
    ]
}

fn inverse([w, x, y, z]: Quaternion) -> Quaternion {
    [w, -x, -y, -z]
}

/// v turned by q
fn rotate(q: Quaternion, [x, y, z]: [f32; 3]) -> [f32; 3] {
    let [_, x, y, z] = multiply(multiply(q, [0.0, x, y, z]), inverse(q));
    [x, y, z]
}

/// is the console held like a book, its top screen in the left hand, the way some titles ask for now and then.
/// the controls' turns stay the player's own right and up, the sensors read them from the side
pub static BOOK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// from lying flat to held like a book: the side on the left down, the touch screen facing the player, the top screen on the left
const BOOK_POSE: Quaternion = [0.5, -0.5, 0.5, -0.5];

/// what the accelerometer and gyroscope read w/ the console tilted like that,
/// gravity in g and how fast it turns in degrees a second, both the console's way round
/// the console turns about the axis across the tilt's direction and lies upright w/ gravity down its y axis,
/// like Citra's motion emulation, which titles were tried w/
fn motion(hid: &mut HidState, [x, y]: [f32; 2], yaw: f32, book: bool) -> ([f32; 3], [f32; 3]) {
    let angle = x.hypot(y);
    let tilt = if angle > 0.0 {
        let (sin, cos) = (angle / 2.0).sin_cos();
        [cos, -y / angle * sin, 0.0, x / angle * sin]
    } else {
        [1.0, 0.0, 0.0, 0.0]
    };
    // turned round the world's upright axis first, then tilted, so turning never moves gravity
    let (sin, cos) = (yaw / 2.0).sin_cos();
    let q = multiply([cos, 0.0, sin, 0.0], tilt);
    let previous = hid.orientation.replace(q).unwrap_or(q);
    // the world's turn against the console's own axes, which held like a book point another way
    let held = if book { multiply(q, BOOK_POSE) } else { q };
    let (turned, inverse) = (inverse(q), inverse(held));
    let gravity = rotate(inverse, [0.0, -1.0, 0.0]);
    // the derivative of q, twice, against q, turns a frame's change into radians a second about the world's axes
    let change = [q[0] - previous[0], q[1] - previous[1], q[2] - previous[2], q[3] - previous[3]];
    let [_, rx, ry, rz] = multiply(change, turned);
    let degrees = 2.0 * SAMPLE_RATE * 180.0 / std::f32::consts::PI;
    let rate = rotate(inverse, [rx * degrees, ry * degrees, rz * degrees]);
    (gravity, rate)
}

/// which way the controls turn the console, a bit each for left and right and for up and down, flipped live with
/// F7 while a game runs. the controls are what flip, never the sensors, so the gyroscope always agrees with gravity
/// starts on left and right flipped, which is how Face Raiders reads them
pub static GYROSCOPE_SIGNS: AtomicU8 = AtomicU8::new(1);

/// steps to the next of the four ways the controls can turn the console, and names it
pub fn cycle_gyroscope_signs() -> String {
    let next = (GYROSCOPE_SIGNS.load(Ordering::Relaxed) + 1) % 4;
    GYROSCOPE_SIGNS.store(next, Ordering::Relaxed);
    gyroscope_signs_name()
}

/// the current way, for the window's title
pub fn gyroscope_signs_name() -> String {
    let signs = GYROSCOPE_SIGNS.load(Ordering::Relaxed);
    let sign = |bit: u8| if signs & bit == 0 { '+' } else { '-' };
    format!("aim mode {} (turn {}, up/down {})", signs + 1, sign(1), sign(2))
}

/// how often the console's sensors report, a second, the gyroscope's and the accelerometer's.
/// titles that add up the gyroscope's readings expect this many of them, fewer turn the view too little
const GYROSCOPE_RATE: f32 = 101.0;
const ACCELEROMETER_RATE: f32 = 104.0;

/// the raw readings kept next to each ring, which the console keeps in the sensor chip's own axes:
/// the accelerometer's x, z, y doubled with x and z the other way, the gyroscope's x, z, y with y the other way
fn accelerometer_raw([x, y, z]: [i16; 3]) -> [i16; 3] {
    let double = |v: i16| v.saturating_mul(2);
    [double(x).saturating_neg(), double(z).saturating_neg(), double(y)]
}

fn gyroscope_raw([x, y, z]: [i16; 3]) -> [i16; 3] {
    [x, z, y.saturating_neg()]
}

/// writes a motion sensor's sample as both its raw one and entry index
fn motion_sample(system: &mut System, section: u32, which: usize, index: u32, tick: u64, sample: [i16; 3], raw: [i16; 3]) {
    write_section_header(system, section, which, index, tick);
    for (at, values) in [(section + 0x18, raw), (section + MOTION_ENTRIES + index * 6, sample)] {
        for (i, value) in values.iter().enumerate() {
            put16(system, at + i as u32 * 2, *value as u16);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3)
    }

    /// upright and still, gravity's down the console's y axis and nothing turns
    #[test]
    fn untilted_the_console_reads_upright_and_still() {
        let mut hid = HidState::default();
        let (gravity, rate) = motion(&mut hid, [0.0, 0.0], 0.0, false);
        assert!(close(gravity, [0.0, -1.0, 0.0]));
        assert!(close(rate, [0.0, 0.0, 0.0]));
    }

    /// held like a book, the side on the left's down and the player's own turns read round the console's other axes
    #[test]
    fn held_like_a_book_turns_read_from_the_side() {
        let mut hid = HidState::default();
        let (gravity, rate) = motion(&mut hid, [0.0, 0.0], 0.0, true);
        // x points to the D-pad's left, y out of the touch screen, z up the D-pad
        assert!(close(gravity, [1.0, 0.0, 0.0]), "{gravity:?}");
        assert!(close(rate, [0.0; 3]));
        // round the player's upright axis, and up
        let step = 1f32.to_radians() / SAMPLE_RATE;
        let (_, [x, y, z]) = motion(&mut hid, [0.0, 0.0], step, true);
        assert!((x + 1.0).abs() < 1e-2 && y.abs() < 1e-2 && z.abs() < 1e-2, "{x} {y} {z}");
        let mut hid = HidState::default();
        motion(&mut hid, [0.0, 0.0], 0.0, true);
        let (_, [x, y, z]) = motion(&mut hid, [0.0, step], 0.0, true);
        assert!(x.abs() < 1e-2 && y.abs() < 1e-2 && (z + 1.0).abs() < 1e-2, "{x} {y} {z}");
        // picking it up or putting it down isn't a turn
        let (_, rate) = motion(&mut hid, [0.0, step], 0.0, false);
        assert!(close(rate, [0.0; 3]), "{rate:?}");
    }

    /// tilted a quarter turn, gravity leaves the y axis for the one the tilt went toward, and a steady tilt doesn't turn
    #[test]
    fn a_tilt_moves_gravity_and_holding_it_stops_the_turning() {
        let quarter = std::f32::consts::FRAC_PI_2;
        let mut hid = HidState::default();
        motion(&mut hid, [quarter, 0.0], 0.0, false);
        let (gravity, rate) = motion(&mut hid, [quarter, 0.0], 0.0, false);
        assert!(close(gravity, [-1.0, 0.0, 0.0]) || close(gravity, [1.0, 0.0, 0.0]), "{gravity:?}");
        assert!(close(rate, [0.0, 0.0, 0.0]));
        let mut hid = HidState::default();
        motion(&mut hid, [0.0, quarter], 0.0, false);
        let (gravity, _) = motion(&mut hid, [0.0, quarter], 0.0, false);
        assert!(close(gravity, [0.0, 0.0, -1.0]) || close(gravity, [0.0, 0.0, 1.0]), "{gravity:?}");
    }

    /// tilting a little in a frame turns that much sixty times a second, about the axis across the tilt
    #[test]
    fn tilting_turns_as_fast_as_the_tilt_changes() {
        let mut hid = HidState::default();
        motion(&mut hid, [0.0, 0.0], 0.0, false);
        let step = 0.01f32;
        let (_, rate) = motion(&mut hid, [step, 0.0], 0.0, false);
        let expected = step.to_degrees() * SAMPLE_RATE;
        let speed = rate.iter().map(|r| r * r).sum::<f32>().sqrt();
        assert!((speed - expected).abs() < expected * 0.01, "{speed} against {expected}");
        assert!(rate[0].abs() < 1e-3 && rate[1].abs() < 1e-3, "{rate:?}");
    }

    /// turning round on the spot reads as a turn about the upright axis and leaves gravity alone
    #[test]
    fn turning_round_turns_about_the_upright_axis() {
        let step = 0.05;
        let mut hid = HidState::default();
        motion(&mut hid, [0.0, 0.0], 0.0, false);
        let (gravity, rate) = motion(&mut hid, [0.0, 0.0], step, false);
        assert!(close(gravity, [0.0, -1.0, 0.0]), "{gravity:?}");
        let expected = step.to_degrees() * SAMPLE_RATE;
        assert!((rate[1].abs() - expected).abs() < 1.0, "{rate:?}");
        assert!(rate[0].abs() < 1e-2 && rate[2].abs() < 1e-2, "{rate:?}");
    }

    /// the raw readings are in the sensor chip's own axes, the rings in the console's
    #[test]
    fn the_raw_readings_are_in_the_chips_axes() {
        assert_eq!(accelerometer_raw([1, 2, 3]), [-2, -6, 4]);
        assert_eq!(gyroscope_raw([1, 2, 3]), [1, 3, -2]);
    }
}
