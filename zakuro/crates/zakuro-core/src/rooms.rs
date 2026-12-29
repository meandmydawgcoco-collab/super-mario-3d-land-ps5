//! Super Mario 3D Land (European build): any stage as the next one entered from the map. The game keeps a record for each
//! course of the map: the stage's name, its scenario and the model that stands on the map. While a stage is picked every
//! course says that one; they're all put back once he's on the map again. What he finishes counts for the stage he was in.
//! The records only change while the map is there: in a level the game looks its course up again when he loses a life, and a
//! different stage in there ends the game.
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
    /// what was picked away from the map, till it's there: a stage and its scenario, or none for the map as it was
    next: Option<Option<(String, u32)>>,
    on_map: bool,
}

impl Rooms {
    /// the stage the map led to that he has been in since
    pub fn entered(&self) -> Option<&str> {
        self.led.as_ref().filter(|led| led.entered).map(|led| led.stage.as_str())
    }

    /// the stage the map leads to
    pub fn leads_to(&self) -> Option<&str> {
        match &self.next {
            Some(next) => next.as_ref().map(|(stage, _)| stage.as_str()),
            None => self.led.as_ref().map(|led| led.stage.as_str()),
        }
    }

    /// what a save state needs to put the map right later
    pub(crate) fn words(&self) -> Vec<u32> {
        let Some(led) = &self.led else { return Vec::new() };
        let mut words = vec![u32::from(led.mapped) | u32::from(led.entered) << 1, led.name.unwrap_or(0), led.was.len() as u32];
        words.extend(led.was.iter().flat_map(|&(at, value)| [at, value]));
        words.extend(led.stage.bytes().map(u32::from));
        words
    }

    pub(crate) fn from_words(words: &[u32]) -> Rooms {
        let [flags, name, count, rest @ ..] = words else { return Rooms::default() };
        let Some((was, stage)) = rest.split_at_checked(2 * *count as usize) else { return Rooms::default() };
        let led = Led {
            was: was.chunks_exact(2).map(|pair| (pair[0], pair[1])).collect(),
            name: (*name != 0).then_some(*name),
            stage: stage.iter().map(|&c| char::from(c as u8)).collect(),
            mapped: flags & 1 != 0,
            entered: flags & 2 != 0,
        };
        Rooms { led: Some(led), ..Default::default() }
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
    if !system.rooms.on_map {
        // picked in a level, he has to come to the map first
        if courses(system).is_empty() {
            return Err("The map isn't there yet. Pick a save file first.".to_owned());
        }
        log::info!("rooms: {stage}, scenario {scenario}, once he's on the map");
        system.rooms.next = Some(Some((stage.to_owned(), scenario)));
        return Ok(());
    }
    put_back(system);
    let courses = courses(system);
    let mut led = Led { stage: stage.to_owned(), mapped: true, ..Default::default() };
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

/// the map as it was, once he's there
pub fn give_back(system: &mut System) {
    if system.rooms.on_map {
        put_back(system);
    } else {
        system.rooms.next = Some(None);
    }
}

fn put_back(system: &mut System) {
    system.rooms.next = None;
    let Some(led) = system.rooms.led.take() else { return };
    for (at, value) in led.was {
        system.memory.write32(at, value);
    }
    if let Some(at) = led.name {
        system.memory.write_bytes(at, SPARE.as_bytes());
    }
}

/// `on_map`: the game shows its map. Back there the courses are the game's own again
pub fn run(system: &mut System, on_map: bool) {
    system.rooms.on_map = on_map;
    let playing = !on_map && crate::odyssey::actor(system).is_some();
    if let Some(led) = &mut system.rooms.led {
        led.mapped |= on_map;
        led.entered |= playing && led.mapped;
        if led.entered && on_map {
            log::info!("rooms: back on the map, the courses are the game's own again");
            let next = system.rooms.next.take();
            put_back(system);
            system.rooms.next = next;
        }
    }
    if on_map {
        match system.rooms.next.take() {
            Some(Some((stage, scenario))) => {
                if let Err(error) = lead(system, &stage, scenario) {
                    log::warn!("rooms: {stage}: {error}");
                }
            }
            Some(None) => put_back(system),
            None => {}
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_save_state_knows_how_the_map_was() {
        let led = Led { was: vec![(0x1619_0000, 5), (0x1619_0004, 1)], name: Some(0x1620_0000), stage: "DownHillStage".to_owned(), mapped: true, entered: true };
        let rooms = Rooms { led: Some(led), ..Default::default() };
        let again = Rooms::from_words(&rooms.words());
        assert_eq!(format!("{:?}", again.led), format!("{:?}", rooms.led));
        assert!(Rooms::from_words(&[]).led.is_none() && Rooms::from_words(&[3, 0, 9, 1]).led.is_none());
    }
}
