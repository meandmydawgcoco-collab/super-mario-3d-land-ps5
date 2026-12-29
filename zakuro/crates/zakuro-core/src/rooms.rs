//! Super Mario 3D Land (European build): any stage as the next one entered from the map. The game keeps a record for each
//! course of the map: the stage's name, its scenario and the model that stands on the map. While a stage is picked every
//! course says that one; they're all put back once he's on the map again. What he finishes counts for the stage he was in.
use crate::System;
use zakuro_common::memory_map::PAGE_SIZE;
use zakuro_cpu::Bus;

/// where the records are, in the heap the game keeps from its start to its end
const RECORDS: std::ops::Range<u32> = 0x1610_0000..0x1630_0000;
/// how long a stage's name can be: stages that aren't on the map lend this one's, a Toad house
pub(crate) const SPARE: &str = "KinopioHouseItemPresentStage";

/// a course's record: where it is, its stage and where that name is, its scenario
#[derive(Debug, Clone, PartialEq)]
struct Course {
    at: u32,
    stage: String,
    name: u32,
    scenario: u32,
}

#[derive(Debug, Clone, Default)]
struct Led {
    /// addresses and what was there
    was: Vec<(u32, u32)>,
    name: Option<u32>,
    stage: String,
    /// he was on the map since, and in it after that
    mapped: bool,
    entered: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Rooms {
    led: Option<Led>,
}

impl Rooms {
    /// whether he has been in it
    pub fn entered(&self) -> bool {
        self.led.as_ref().is_some_and(|led| led.entered)
    }

    /// the stage the map leads to
    pub fn leads_to(&self) -> Option<&str> {
        self.led.as_ref().map(|led| led.stage.as_str())
    }
}

fn text(system: &mut System, at: u32) -> String {
    if (0x1400_0000..0x1800_0000).contains(&at) && system.memory.mapping_at(at).is_some() { system.memory.read_cstring(at, 48) } else { String::new() }
}

fn courses(system: &mut System) -> Vec<Course> {
    let mut found = Vec::new();
    if !crate::odyssey::fits(system) {
        return found;
    }
    let mut there = false;
    for at in RECORDS.step_by(4) {
        if at % PAGE_SIZE == 0 {
            there = system.memory.mapping_at(at).is_some() && system.memory.mapping_at(at + PAGE_SIZE).is_some();
        }
        // a name, a small number, a name
        if !there || !(1..32).contains(&system.memory.read32(at + 4)) {
            continue;
        }
        let (name, model) = (system.memory.read32(at), system.memory.read32(at + 8));
        if text(system, model).starts_with("Miniature") {
            let stage = text(system, name);
            if stage.ends_with("Stage") {
                found.push(Course { at, stage, name, scenario: system.memory.read32(at + 4) });
            }
        }
    }
    found
}

/// the next course entered is this stage, whichever one is picked on the map
pub fn lead(system: &mut System, stage: &str, scenario: u32) -> Result<(), String> {
    give_back(system);
    let courses = courses(system);
    // picked in a level, he has to come to the map first
    let mapped = crate::odyssey::actor(system).is_none();
    let mut led = Led { stage: stage.to_owned(), mapped, ..Default::default() };
    let name = match courses.iter().find(|course| course.stage == stage) {
        Some(course) => course.name,
        None => {
            let spare = courses.iter().find(|course| course.stage == SPARE).ok_or("The map isn't there yet. Pick a save file first.")?.name;
            if stage.len() > SPARE.len() {
                return Err("That stage's name is too long.".to_owned());
            }
            let mut text = stage.as_bytes().to_vec();
            text.resize(SPARE.len(), 0);
            system.memory.write_bytes(spare, &text);
            led.name = Some(spare);
            spare
        }
    };
    for course in &courses {
        led.was.extend([(course.at, course.name), (course.at + 4, course.scenario)]);
        system.memory.write32(course.at, name);
        system.memory.write32(course.at + 4, scenario);
    }
    log::info!("rooms: the next of {} courses leads to {stage}, scenario {scenario}", courses.len());
    system.rooms.led = Some(led);
    Ok(())
}

/// the map as it was
pub fn give_back(system: &mut System) {
    let Some(led) = system.rooms.led.take() else { return };
    for (at, value) in led.was {
        system.memory.write32(at, value);
    }
    if let Some(at) = led.name {
        system.memory.write_bytes(at, SPARE.as_bytes());
    }
}

/// the map as it was for a moment, and back
pub(crate) fn lay_down(system: &mut System) -> Vec<(u32, u32)> {
    let was = system.rooms.led.as_ref().map(|led| led.was.clone()).unwrap_or_default();
    swap(system, &was)
}

pub(crate) fn take_up(system: &mut System, led: Vec<(u32, u32)>) {
    swap(system, &led);
}

fn swap(system: &mut System, to: &[(u32, u32)]) -> Vec<(u32, u32)> {
    to.iter()
        .map(|&(at, value)| {
            let now = system.memory.read32(at);
            system.memory.write32(at, value);
            (at, now)
        })
        .collect()
}

/// `on_map`: the game shows its map. Back there the courses are the game's own again
pub fn run(system: &mut System, on_map: bool) {
    let playing = !on_map && crate::odyssey::actor(system).is_some();
    let Some(led) = &mut system.rooms.led else { return };
    led.mapped |= on_map;
    led.entered |= playing && led.mapped;
    if led.entered && on_map {
        log::info!("rooms: back on the map, the courses are the game's own again");
        give_back(system);
    }
}

/// what's in the level: which kind each is, where, and what its first words point to
pub fn things(system: &mut System) -> Vec<(u32, u32, [f32; 3], Vec<(u32, String)>)> {
    let mut found = Vec::new();
    for one in crate::pipes::actors(system) {
        let Some(at) = crate::pipes::place(system, one) else { continue };
        let kind = system.memory.read32(one);
        let mut names = Vec::new();
        for o in (4..0x60).step_by(4) {
            let to = system.memory.read32(one + o);
            if system.memory.mapping_at(to).is_some() && to >= 0x0010_0000 {
                let name = system.memory.read_cstring(to, 40);
                if name.len() > 3 && name.bytes().all(|c| c.is_ascii_alphanumeric()) {
                    names.push((o, name));
                }
            }
        }
        found.push((one, kind, at, names));
    }
    found
}
