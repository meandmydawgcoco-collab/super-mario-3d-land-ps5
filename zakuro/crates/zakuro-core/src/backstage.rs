//! The pages behind the scenes for Super Mario 3D Land (European build), the same in the desktop app and on the PS5:
//! going to any level or spot, the room of leftovers, a way out when he's stuck, and what Nintendo left in the game.
use crate::odyssey::{actor, fits, player, pointer};
use crate::services::hid::PadState;
use crate::{leftovers, pipes, rooms, System};
use zakuro_cpu::Bus;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Teleport,
    Leftovers,
    Debug,
    Nerds,
}

impl Page {
    pub const ALL: [Page; 4] = [Page::Teleport, Page::Leftovers, Page::Debug, Page::Nerds];

    pub fn name(self) -> &'static str {
        match self {
            Page::Teleport => "Teleport",
            Page::Leftovers => "Leftovers",
            Page::Debug => "Debug",
            Page::Nerds => "For nerds",
        }
    }
}

/// a row of a page: what it's called, what's on the right, and what it says when it's picked
pub struct Line {
    pub label: String,
    pub value: Option<String>,
    pub note: String,
}

fn line(label: impl Into<String>, value: Option<String>, note: impl Into<String>) -> Line {
    Line { label: label.into(), value, note: note.into() }
}

#[derive(Debug, Clone, Default)]
pub struct Backstage {
    world: usize,
    suit: usize,
    /// where he last stood still on the ground, and for how many frames he does by now
    safe: Option<[f32; 3]>,
    stood: u32,
    last: [f32; 3],
    /// where to put him, for the few frames it takes the game to notice
    put: Option<([f32; 3], u32)>,
    /// the blocks w/ the lives and the clock, and frames till they're looked for again
    blocks: [u32; 2],
    wait: [u32; 2],
    /// frames he has been small w/ the cheat on
    small: u32,
}

impl Backstage {
    /// Mario is about to be put somewhere
    pub fn moves(&self) -> bool {
        self.put.is_some()
    }

    /// what it knew of the level, after a save state
    pub(crate) fn forget(&mut self) {
        *self = Backstage { world: self.world, suit: self.suit, blocks: self.blocks, ..Default::default() };
    }
}

/// L and ZL in each other's place, R and ZR too
pub fn swap_shoulders(buttons: &mut PadState) {
    let was = *buttons;
    for (one, other) in [(PadState::L, PadState::ZL), (PadState::R, PadState::ZR)] {
        buttons.set(one, was.contains(other));
        buttons.set(other, was.contains(one));
    }
}

/// what a course of the map is
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Level,
    Box,
    Toad,
    Castle,
}
use Kind::*;

type Course = (&'static str, u32, Kind);
const WORLDS: [&[Course]; 16] = [
    &[("First", 1, Level), ("CaveInk", 1, Level), ("MysteryBoxNormal", 1, Box), ("DownHill", 1, Level), ("BalanceTruck", 1, Level), ("KinopioHouseItemPresent", 1, Toad), ("KoopaFirst", 1, Castle)],
    &[("FieldWalk", 1, Level), ("CavePatan", 1, Level), ("DotCoin", 1, Level), ("JumpFlipGenerator", 1, Level), ("BattleShipKiller", 1, Castle)],
    &[("DesertRuin", 1, Level), ("AquariumSwim", 1, Level), ("KinopioHouseAlbum", 1, Toad), ("SkyChikuwa", 1, Level), ("MountainRope", 1, Level), ("SweetsScroll", 1, Level), ("FortressSpike", 1, Castle)],
    &[("UpUpLand", 1, Level), ("CaveClimb", 1, Level), ("SkyRotateBlock", 1, Level), ("FlashTeresa", 1, Level), ("SkyPatan", 1, Level), ("BattleShipPanel", 1, Castle)],
    &[("BoomerangMountain", 1, Level), ("DungeonTrap", 1, Level), ("SkyLift", 1, Level), ("TunnelMaze", 1, Level), ("ProperaBlock", 1, Level), ("KoopaSecond", 1, Castle)],
    &[("BridgePukupuku", 1, Level), ("PyramidSpike", 1, Level), ("TrickTeresa", 1, Level), ("BeatKabehei", 1, Level), ("MoveTrampoline", 1, Level), ("BattleShipSpike", 1, Castle)],
    &[("UnderseaTunnel", 1, Level), ("NeedleRoller", 1, Level), ("RopeClimb", 1, Level), ("InsideClock", 1, Level), ("WoodFall", 1, Level), ("BattleShipRoller", 1, Castle)],
    &[("FortressGorori", 1, Level), ("CanyonPole", 1, Level), ("StopRotate", 1, Level), ("LiftTeresa", 1, Level), ("CanyonPanel", 1, Level), ("KoopaThird", 1, Castle), ("LavaWheel", 1, Level), ("KoopaLavaTruck", 1, Castle), ("KoopaLast", 1, Castle)],
    &[("FieldWalk", 2, Level), ("CaveInk", 2, Level), ("KinopioHouseItemPresentSp", 1, Toad), ("DotCannon", 1, Level), ("BridgePukupukuSp1", 1, Level), ("KoopaFirst", 2, Castle)],
    &[("CloudLiftScroll", 1, Level), ("AquariumSwim", 2, Level), ("BalanceTruckSp1", 1, Level), ("KinopioHouseItemPresentSp", 2, Toad), ("MoveTrampoline", 2, Level), ("SkyPatan", 2, Level), ("FortressSpike", 2, Castle)],
    &[("SwingLiftFallSp", 1, Level), ("SkyRotateBlockSp", 1, Level), ("RopeClimb", 2, Level), ("NeedleRoller", 2, Level), ("BeatKabehei", 2, Level), ("BattleShipKillerSp2", 1, Castle)],
    &[("EnemyLiftTowerSp", 1, Level), ("FlashTeresa", 2, Level), ("BridgePukupukuSp2", 1, Level), ("KinopioHouseItemPresentSp", 3, Toad), ("DownHill", 2, Level), ("SkyChikuwaSp", 1, Level), ("BossParadeSp", 1, Castle)],
    &[("JumpFlipGeneratorSp", 1, Level), ("NeedleRoller", 3, Level), ("BalanceTruckSp2", 1, Level), ("SweetsScrollSp", 1, Level), ("TrickTeresaSp", 1, Level), ("KoopaSecond", 2, Castle)],
    &[("DesertRuin", 2, Level), ("SkyChikuwa", 2, Level), ("CavePatan", 2, Level), ("SkyRotateBlock", 2, Level), ("LiftTeresa", 2, Level), ("BattleShipPanelSp", 1, Castle)],
    &[("MountainRope", 2, Level), ("BeatKabehei", 3, Level), ("InsideClockSp", 1, Level), ("JumpFlipGenerator", 2, Level), ("BattleShipRollerSp", 1, Level), ("KoopaFirst", 3, Castle)],
    &[("CaveInk", 3, Level), ("StopRotateSp", 1, Level), ("KoopaSecond", 3, Level), ("LavaWheel", 2, Level), ("BattleShipRollerSp", 2, Level), ("KoopaThird", 2, Castle), ("ChampionshipSp", 1, Level)],
];

fn world(at: usize) -> String {
    if at < 8 { format!("World {}", at + 1) } else { format!("Special {}", at - 7) }
}

/// a course as the map calls it: 1-1, Special 3-castle
fn course(world: usize, at: usize) -> String {
    let (stage, _, kind) = WORLDS[world][at];
    let short = if world < 8 { (world + 1).to_string() } else { format!("S{}", world - 7) };
    match kind {
        _ if stage == "KoopaLast" => "The last Bowser".to_owned(),
        Level => format!("{short}-{}", WORLDS[world][..=at].iter().filter(|(_, _, kind)| *kind == Level).count()),
        Castle if stage.starts_with("BattleShip") || stage.starts_with("FortressSpike") => format!("{short} airship"),
        Castle => format!("{short} castle"),
        Box => "Mystery box".to_owned(),
        Toad => "Toad house".to_owned(),
    }
}

/// the marks the game puts on what a level has: a pole at its end, and by name the rest
const GOAL: u32 = 0x003D_4148;
const PLACES: [(&str, &str); 3] = [("RestartObj", "Checkpoint flag"), ("CoinCollect", "Star Medal"), ("Dokan", "Pipe")];

/// where one can go in the level he's in
fn spots(system: &mut System) -> Vec<(String, [f32; 3])> {
    if actor(system).is_none() {
        return Vec::new();
    }
    let mut found: Vec<(usize, [f32; 3])> = Vec::new();
    for one in pipes::actors(system) {
        let Some(at) = pipes::place(system, one).filter(|at| *at != [0.0; 3]) else { continue };
        if system.memory.read32(one) == GOAL {
            found.push((PLACES.len(), at));
        } else if let Some(name) = pointer_text(system, one + 0x10) {
            if let Some(which) = PLACES.iter().position(|(mark, _)| *mark == name) {
                found.push((which, at));
            }
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0).then(a.1[0].total_cmp(&b.1[0])));
    let mut spots = Vec::new();
    for (i, &(which, [x, y, z])) in found.iter().enumerate() {
        let (name, up) = match which {
            3 => ("Goal pole", 300.0),
            2 => ("Pipe", 200.0),
            _ => (PLACES[which].1, 60.0),
        };
        let number = found[..=i].iter().filter(|other| other.0 == which).count();
        let name = if found.iter().filter(|other| other.0 == which).count() > 1 { format!("{name} {number}") } else { name.to_owned() };
        spots.push((name, [x, y + up, z]));
    }
    spots
}

fn pointer_text(system: &mut System, at: u32) -> Option<String> {
    let to = system.memory.read32(at);
    system.memory.mapping_at(to)?;
    Some(system.memory.read_cstring(to, 24))
}

/// the game's own blocks of memory w/ the lives and a level's clock: how big each is, how far from the one before, and
/// where in it the number is. Where they are depends on how many files the game has, mods included
const LIVES: (u32, u32, u32) = (0x120, 0xD8, 0x46);
const CLOCK: (u32, u32, u32) = (0x38, 0x78, 0x20);
const BLOCKS: std::ops::Range<u32> = 0x1618_0000..0x161B_0000;

fn is_block(system: &mut System, at: u32, (size, gap, _): (u32, u32, u32)) -> bool {
    system.memory.read32(at) == size && system.memory.read32(at - 4) == at + size + 8 && system.memory.read32(at - 8) == at - gap
}

fn number(system: &mut System, which: usize) -> Option<u32> {
    if !fits(system) || system.memory.mapping_at(BLOCKS.start).is_none() || system.memory.mapping_at(BLOCKS.end - 4).is_none() {
        return None;
    }
    let block = [LIVES, CLOCK][which];
    let known = system.backstage.blocks[which];
    if known != 0 && is_block(system, known, block) {
        return Some(known + block.2);
    }
    // not on every frame when it isn't there
    let wait = &mut system.backstage.wait[which];
    if *wait > 0 {
        *wait -= 1;
        return None;
    }
    *wait = 30;
    let at = BLOCKS.step_by(4).skip(2).find(|&at| is_block(system, at, block))?;
    system.backstage.blocks[which] = at;
    log::info!("backstage: the {} are at {:#x}", ["lives", "clock's steps"][which], at + block.2);
    Some(at + block.2)
}

/// where the lives are, 16 bits
pub fn lives(system: &mut System) -> Option<u32> {
    number(system, 0)
}

/// where the level's clock is, 30 of it a second
pub fn clock(system: &mut System) -> Option<u32> {
    number(system, 1)
}

/// what he can wear, as the game counts it
const SUITS: [(u32, &str); 7] = [(0, "Super"), (1, "Small"), (2, "Fire"), (3, "Tanooki"), (4, "Boomerang"), (5, "Statue"), (6, "Invincible")];
/// from his speed block to that, and the game's function that dresses him
const FIGURE: u32 = 0x9C;
pub(crate) const DRESS: u32 = 0x0018_270C;

/// why nothing can be done here, if so
fn closed(system: &mut System) -> bool {
    !fits(system)
}

const HOW: &str = "Then enter any level on the map: it leads here. What you finish counts for the level you were in. Back on the map everything leads where it should again.";

pub fn lines(system: &mut System, page: Page, data_dir: Option<&std::path::Path>) -> Vec<Line> {
    if closed(system) && page != Page::Nerds {
        return Vec::new();
    }
    let ahead = system.rooms.leads_to().map(|stage| stage.trim_end_matches("Stage").to_owned());
    match page {
        Page::Teleport => {
            let here = spots(system);
            let mut lines: Vec<Line> = here.into_iter().map(|(name, _)| line(format!("Here: {name}"), None, "Puts Mario there, in the level he's in.")).collect();
            let state = &system.backstage;
            lines.push(line("World", Some(world(state.world)), "Left and right pick one."));
            for (at, &(stage, scenario, _)) in WORLDS[state.world].iter().enumerate() {
                let picked = ahead.as_deref() == Some(stage);
                let name = if scenario > 1 { format!("{stage}, version {scenario}") } else { stage.to_owned() };
                lines.push(line(course(state.world, at), Some(if picked { "next".to_owned() } else { name }), HOW));
            }
            if ahead.is_some() {
                lines.push(line("Never mind", None, "The map leads where it should again."));
            }
            lines
        }
        Page::Leftovers => {
            if !data_dir.is_some_and(leftovers::ready) {
                return vec![line("The room isn't there", None, "It's made from your own game when the game starts. Mods have to be on. Start the game again to try once more.")];
            }
            let inside = in_room(system);
            let mut lines = vec![line(
                "Go to the room",
                Some(if inside { "you're in it" } else if ahead.as_deref() == Some("TestGoharaBeat03") { "next" } else { "" }.to_owned()),
                format!("A copy of World 1-1 with {} things that were made for the game but stand in no level. {HOW}", leftovers::LEFTOVERS.len()),
            )];
            for leftover in &leftovers::LEFTOVERS {
                let about = if leftover.about.is_empty() { String::new() } else { format!("{} ", leftover.about) };
                lines.push(line(leftover.label, None, format!("{about}The game calls it {}. {}", leftover.name, if inside { "Picking it takes Mario there." } else { "Go to the room to see it." })));
            }
            lines
        }
        Page::Debug => {
            let place = position(system);
            let state = &system.backstage;
            vec![
                line("Back to safe ground", None, "Where Mario last stood still. For when he's stuck or fell somewhere he can't leave."),
                line("Lift Mario up", None, "A bit higher than he is, out of a wall or a floor."),
                line("Give up this try", None, "Lets the clock run out. He starts again at the last checkpoint and it costs a life. Doesn't work while the clock is stopped."),
                line("Power-up", Some(SUITS[state.suit].1.to_owned()), "Left and right pick one, the confirm button gives it to him."),
                line("The map is wrong", None, "Puts all courses back if you teleported and something on the map looks off."),
                line("Where he is", Some(place.map_or_else(|| "not in a level".to_owned(), |[x, y, z]| format!("{x:.0}, {y:.0}, {z:.0}"))), "Handy in a bug report."),
            ]
        }
        Page::Nerds => NERDS.iter().map(|(label, note)| line(*label, None, *note)).collect(),
    }
}

/// what was picked on a page (`step` 0 is the confirm button, else left or right), and what to tell the player
pub fn act(system: &mut System, page: Page, row: usize, step: i32) -> Option<String> {
    if closed(system) || page == Page::Nerds {
        return None;
    }
    let turn = |at: usize, count: usize| (at as i32 + step).rem_euclid(count as i32) as usize;
    match page {
        Page::Teleport => {
            let spots = spots(system);
            if let Some((name, at)) = spots.get(row) {
                return (step == 0).then(|| {
                    system.backstage.put = Some((*at, 4));
                    name.clone()
                });
            }
            let row = row - spots.len();
            let world = system.backstage.world;
            if row == 0 {
                system.backstage.world = turn(world, WORLDS.len());
                return None;
            }
            if step != 0 {
                return None;
            }
            match WORLDS[world].get(row - 1) {
                Some(&(stage, scenario, _)) => Some(go(system, &format!("{stage}Stage"), scenario, &course(world, row - 1))),
                None => {
                    rooms::give_back(system);
                    Some("The map is as it was".to_owned())
                }
            }
        }
        Page::Leftovers if step != 0 => None,
        Page::Leftovers if row == 0 => Some(go(system, leftovers::ROOM, 1, "the leftovers")),
        Page::Leftovers => {
            let leftover = leftovers::LEFTOVERS.get(row - 1)?;
            if !in_room(system) {
                return Some("Go to the room first".to_owned());
            }
            let [x, y, z] = leftover.at;
            // blocks hang in the air: below them. anything else a step in front
            let at = if leftover.name.starts_with("Block") { [x, if x == -1000.0 { -990.0 } else { -1070.0 }, z] } else if z > -5400.0 { [x - 260.0, y + 60.0, z] } else { [x, y + 60.0, z + 260.0] };
            system.backstage.put = Some((at, 4));
            Some(leftover.label.to_owned())
        }
        Page::Debug => {
            if row == 3 && step != 0 {
                system.backstage.suit = turn(system.backstage.suit, SUITS.len());
                return None;
            }
            if step != 0 || row > 4 {
                return None;
            }
            if row == 4 {
                rooms::give_back(system);
                return Some("The map is as it was".to_owned());
            }
            let Some([x, y, z]) = position(system) else { return Some("Only in a level".to_owned()) };
            let (to, text) = match row {
                0 => (system.backstage.safe?, "Back on safe ground"),
                1 => ([x, y + 350.0, z], "Up he goes"),
                2 => {
                    let Some(clock) = clock(system) else { return Some("Not here".to_owned()) };
                    system.memory.write32(clock, 30);
                    return Some("The clock runs out".to_owned());
                }
                _ => {
                    let (suit, name) = SUITS[system.backstage.suit];
                    if system.odyssey.borrows() {
                        return Some("Not while Cappy's out".to_owned());
                    }
                    let (block, _, animation) = player(system)?;
                    let clothes = pointer(system, animation - 0x38 + 8)?;
                    system.memory.write32(block + FIGURE, suit);
                    if let Err(error) = system.call_guest(DRESS, &[clothes, block + FIGURE], 9_000_000) {
                        log::warn!("backstage: he keeps his clothes, {error:?}");
                    }
                    return Some(format!("Power-up: {name}"));
                }
            };
            system.backstage.put = Some((to, 4));
            Some(text.to_owned())
        }
        Page::Nerds => None,
    }
}

/// a cheat: hits never make him small for long, w/o Odyssey's health
pub fn stays_big(system: &mut System) {
    system.odyssey.endless(system.endless[0]);
    let small = system.endless[1] && fits(system) && !system.odyssey.wants_hearts() && !system.odyssey.borrows() && player(system).is_some_and(|(block, ..)| system.memory.read32(block + FIGURE) == 1);
    system.backstage.small = if small { system.backstage.small + 1 } else { 0 };
    // once the hit is over: the game has him blink that long anyway
    if system.backstage.small < 50 {
        return;
    }
    system.backstage.small = 0;
    let Some((block, _, animation)) = player(system) else { return };
    let Some(clothes) = pointer(system, animation - 0x38 + 8) else { return };
    system.memory.write32(block + FIGURE, 0);
    if let Err(error) = system.call_guest(DRESS, &[clothes, block + FIGURE], 9_000_000) {
        log::warn!("backstage: he stays small, {error:?}");
    }
}

fn go(system: &mut System, stage: &str, scenario: u32, name: &str) -> String {
    match rooms::lead(system, stage, scenario) {
        Ok(()) => format!("Enter any level: it leads to {name}"),
        Err(error) => error,
    }
}

fn in_room(system: &mut System) -> bool {
    actor(system).is_some() && system.rooms.entered() == Some(leftovers::ROOM)
}

fn position(system: &mut System) -> Option<[f32; 3]> {
    let (speed, _, _) = player(system)?;
    Some([0, 4, 8].map(|o| f32::from_bits(system.memory.read32(speed + o))))
}

/// once a frame of the game. `on_map`: it shows its map
pub fn run(system: &mut System, on_map: bool) {
    if !fits(system) {
        return;
    }
    rooms::run(system, on_map);
    let mut claude = std::mem::take(&mut system.claude);
    claude.frame(system, on_map);
    system.claude = claude;
    let Some((speed, ground, _)) = player(system) else {
        system.backstage.forget();
        return;
    };
    if let Some((to, left)) = system.backstage.put {
        for (i, value) in to.iter().enumerate() {
            system.memory.write32(speed + 4 * i as u32, value.to_bits());
        }
        system.backstage.put = (left > 1).then_some((to, left - 1));
        system.backstage.stood = 0;
        return;
    }
    let at = [0, 4, 8].map(|o| f32::from_bits(system.memory.read32(speed + o)));
    let on = system.memory.read8(ground) != 0;
    let state = &mut system.backstage;
    state.stood = if on && at == state.last { state.stood + 1 } else { 0 };
    state.last = at;
    if state.stood == 20 {
        system.backstage.safe = Some(at);
    }
}

/// what's odd in the game's files and code, all of it seen in the European version
const NERDS: &[(&str, &str)] = &[
    ("The list of everything", "The game has a list of 1423 names of things that can be put into a level. 423 of them are in none of the 418 level files."),
    ("Parts with surnames", "Many of those 423 are test parts named after somebody: AoyagiFixMap, HayashidaClockParts, IwasaRotateParts, YonezuSwingParts. More than 20 surnames are in the list, some with ten parts each. Their models aren't in the game."),
    ("TestHogeMap", "\"Hoge\" is what Japanese programmers type when they need any word at all, like \"foo\" in English."),
    ("MileStone2010OctMap", "A map part named after a milestone in October 2010. The game came out in November 2011."),
    ("Made for E3", "KoopaLv1ForE3StepA and KoopaLv1ForE3Lava sound like parts of a Bowser level for the E3 show. Two sounds have E3 in their name as well: SeSyE3MenuAppear and SeSyDecideStageE3."),
    ("Three lost test levels", "The code still names TestAoyagiBeatBlockStage, TestGoharaBeat03Stage and TestGoharaBeat04Stage. The levels aren't in the game. This app's room of leftovers borrows the second name."),
    ("KoopaLastTestRoom", "A test room for the last fight with Bowser. Only its name is left."),
    ("A boomerang mushroom", "KinokoBoomerang is in the list, and kinoko means mushroom. The game has a Boomerang Flower instead. Why is anyone's guess."),
    ("SkippingRope", "There's a name for a skipping rope, and nothing else of it."),
    ("Fast mushrooms that stand still", "KinokoOneUpFast, KinokoSuperFast and KinokoPoisonFast have fast in their name, but don't move when you place them. Only the Super one is used, in a single crate."),
    ("Boxes that stop the game", "PatanBox, StickNeedle, BeatBlockBox and a few more are still in the list, but the files they need are gone. Place one and the level never loads."),
    ("SeOjSyPowerDown", "That's the name of the sound when Mario loses a power-up."),
    ("One level, several courses", "Many Special World levels are the same stage with another scenario number, which picks what stands in it. Special 1-1 is 2-1 with number 2."),
    ("Things disappear at 2000", "What's farther than about 2000 units from the camera isn't drawn, around 13 times Mario's height. On a 3DS you hardly see it. With a free camera you'd see things pop up, so this app lifts that limit then."),
    ("Forgotten test menus", "Two layout files are named FileSelect_Test and Cursor_Test."),
    ("SkyMachBandsTest", "A sky, by its name for looking at mach bands: the stripes you see in a smooth gradient when a screen has too few colours."),
    ("How Cappy flies", "Not Nintendo's doing: with the Odyssey moves on, Cappy borrows the code of the Boomerang Flower's boomerang."),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn courses_have_their_names() {
        assert_eq!(course(0, 0), "1-1");
        assert_eq!(course(0, 3), "1-3");
        assert_eq!(course(1, 4), "2 airship");
        assert_eq!(course(2, 6), "3 airship");
        assert_eq!(course(8, 0), "S1-1");
        // a stage the map doesn't know borrows a name, w/ no room for more
        assert!("TestGoharaBeat03Stage".len() <= crate::rooms::SPARE.len());
    }
}
