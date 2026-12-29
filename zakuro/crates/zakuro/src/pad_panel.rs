//! the controller's own menu over the game, X held half a second opens it during gameplay:
//! a Cheats tab, codes tested on this game, and a Debug tab of test spots to save and go back to,
//! LB and RB go from one tab to the other, the d-pad moves, A picks, B or X closes

use std::time::{Duration, Instant};

use crate::pad_button::Button;
use zakuro_core::backstage::Page;
use zakuro_core::System;

/// how long X is held to open it, a tap still goes to the game
pub const HOLD: Duration = Duration::from_millis(500);
/// Mario & Luigi: Dream Team Bros., Europe
pub const DREAM_TEAM_EU: u64 = 0x0004_0000_000D_9000;
/// Dream Team's modules where it's played, not set up: the two worlds, battles, minigames
const GAMEPLAY: &[&str] = &["FReal", "FDream", "BNormal", "HugeBattle", "MiniGame", "Puzzle", "Colosseum"];
/// and its battles, where the battle cheats work, out of them they'd write over the field's memory
const BATTLES: &[&str] = &["BNormal", "HugeBattle"];

/// a cheat this menu brings for a game
pub struct Known {
    pub name: &'static str,
    pub note: &'static str,
    pub battle_only: bool,
    pub code: &'static str,
}

/// Dream Team EU w/ its 1.1 update, the codes from the CTRPF-AR-CHEAT-CODES list (by its contributors),
/// each checked here writing where it should
const DREAM_TEAM_CHEATS: &[Known] = &[
    Known { name: "999,999 Coins", note: "Coins set to 999,999.", battle_only: false, code: "006E85EC 000F423F" },
    Known {
        name: "All Items x99",
        note: "Mushrooms, nuts, syrups and the rest at 99.",
        battle_only: false,
        code: "006E85F0 63636363\n006E85F4 63636363\n006E85F8 63636363\n006E85FC 63636363\n006E8600 00636363",
    },
    Known {
        name: "All Beans x99",
        note: "Every kind of bean at 99.",
        battle_only: false,
        code: "006E8603 63636363\n106E8607 00006363\n006E860D 63636363\n106E8611 00006363",
    },
    Known {
        name: "All Gear x99",
        note: "Rings and other protective gear at 99.",
        battle_only: false,
        code: "006E869E 63636363\n006E86A2 63636363\n006E86A6 63636363\n006E86AA 63636363\n006E86AE 63636363\n006E86B2 63636363\n006E86B6 00006363",
    },
    Known {
        name: "Mario Max Stats",
        note: "Mario's HP, BP and stats at 999.",
        battle_only: false,
        code: "006E841E 03E703E7\n006E8422 03E703E7\n006E8426 03E703E7\n006E842A 03E703E7",
    },
    Known {
        name: "Luigi Max Stats",
        note: "Luigi's HP, BP and stats at 999.",
        battle_only: false,
        code: "006E8506 03E703E7\n006E850A 03E703E7\n006E850E 03E703E7\n006E8512 03E703E7",
    },
    Known {
        name: "Infinite Mushrooms in Battle",
        note: "Battle items never run out. Works in battles only.",
        battle_only: true,
        code: "D3000000 148EB2A0\n50000000 00000000\n20000003 00000001\nD2000000 00000000",
    },
    Known {
        name: "Win Battles Instantly",
        note: "Enemies fall at once. Battles only, not the final boss.",
        battle_only: true,
        code: "D3000000 1485D110\nC0000000 00000064\n20000000 00000000\nDC000000 00000294\nD1000000 00000000\nD2000000 00000000",
    },
];

/// the cheats this menu brings for a game, the codes fit one version, so only w/ the update they're for
pub fn known(program_id: u64, updated: bool) -> &'static [Known] {
    if program_id == DREAM_TEAM_EU && updated { DREAM_TEAM_CHEATS } else { &[] }
}

/// puts the menu's cheats the game's cheat file doesn't have yet in its list, off, they're saved w/ it once one's turned on
pub fn add_known(system: &mut System) {
    let Some(program_id) = system.title.as_ref().map(|title| title.program_id()) else { return };
    for known in known(program_id, system.config.update.is_some()) {
        if !system.cheats.iter().any(|cheat| cheat.name == known.name) {
            let lines = known.code.lines().map(str::to_owned).collect();
            system.cheats.push(zakuro_core::cheats::Cheat::new(known.name, lines, vec![known.note.to_owned()]));
        }
    }
    // out of battle from the first frame
    let context = Context::of(system);
    gate(system, context);
}

/// what the game's doing, by its modules, for the menu and the battle cheats
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Context {
    pub gameplay: bool,
    pub battle: bool,
}

impl Context {
    pub fn of(system: &System) -> Context {
        let Some(program_id) = system.title.as_ref().map(|title| title.program_id()) else { return Context::default() };
        if program_id != DREAM_TEAM_EU {
            // a game it doesn't know is gameplay all the time
            return Context { gameplay: true, battle: false };
        }
        let has = |names: &[&str]| system.cro.modules.iter().any(|module| names.contains(&module.name.as_str()));
        Context { gameplay: has(GAMEPLAY), battle: has(BATTLES) }
    }
}

/// holds the battle cheats back out of battle, called every frame
pub fn gate(system: &mut System, context: Context) {
    // the giant battles are played w/ the console held like a book
    let book = system.cro.modules.iter().any(|module| module.name == "HugeBattle");
    zakuro_core::services::hid::BOOK.store(book, std::sync::atomic::Ordering::Relaxed);
    let Some(program_id) = system.title.as_ref().map(|title| title.program_id()) else { return };
    let known = known(program_id, system.config.update.is_some());
    for cheat in &mut system.cheats {
        if known.iter().any(|known| known.battle_only && known.name == cheat.name) {
            cheat.paused = !context.battle;
        }
    }
}

/// a word of the game's memory
fn word(system: &mut System, addr: u32) -> u32 {
    let mut bytes = [0u8; 4];
    system.memory.read_bytes(addr, &mut bytes);
    u32::from_le_bytes(bytes)
}

/// Dream Team's field system, FieldSystem::_Sys, the real or dream world's while one's loaded
const FIELD_SYSTEM: u32 = 0x006D_1648;
/// FieldSystem's virtual function that starts giant battle n, the one the field's events call
const START_GIANT_BATTLE_SLOT: u32 = 17;

/// starts one of Dream Team's giant battles from the field, the way the story's events do
pub fn start_giant_battle(system: &mut System, number: u32) -> Result<(), String> {
    if !Context::of(system).gameplay || Context::of(system).battle {
        return Err("Giant battles start from the field".to_owned());
    }
    let field = word(system, FIELD_SYSTEM);
    if field == 0 {
        return Err("The field isn't loaded".to_owned());
    }
    let table = word(system, field);
    let function = word(system, table + START_GIANT_BATTLE_SLOT * 4);
    system.call_guest(function, &[field, number], 200_000).map(|_| ())
}

/// a place in the game to jump to for testing, started the way the game's own scripts start it
pub struct TestSpot {
    pub name: &'static str,
    pub note: &'static str,
    pub kind: SpotKind,
}

pub enum SpotKind {
    /// FieldSystem's giant battle of this number
    GiantBattle(u32),
    /// a field map and the entrance to come in by
    Warp(u16, u16),
}

const GIANT: &str = "Starts it from the field, the way the story does.";
const REAL: &str = "Warps the field there. Works best while walking around, not in a cutscene.";
const DREAM: &str = "Warps into this dream world. Works best while walking around, not in a cutscene.";

/// each checked to load w/o a crash from the field, map 0x62 and the cutscene maps (area 0xFE) crash, so they're left out
const DREAM_TEAM_SPOTS: &[TestSpot] = &[
    TestSpot { name: "Giant battle: Torkscrew", note: GIANT, kind: SpotKind::GiantBattle(0) },
    TestSpot { name: "Giant battle: Earthwake", note: GIANT, kind: SpotKind::GiantBattle(1) },
    TestSpot { name: "Giant battle: beach", note: GIANT, kind: SpotKind::GiantBattle(2) },
    TestSpot { name: "Giant battle: Zeekeeper", note: GIANT, kind: SpotKind::GiantBattle(3) },
    TestSpot { name: "Giant battle: final (Bowser)", note: GIANT, kind: SpotKind::GiantBattle(4) },
    TestSpot { name: "Castle gardens", note: REAL, kind: SpotKind::Warp(0x5B, 0) },
    TestSpot { name: "Castle dungeon", note: REAL, kind: SpotKind::Warp(0x94, 0) },
    TestSpot { name: "Forest", note: REAL, kind: SpotKind::Warp(0x0B, 0) },
    TestSpot { name: "House inside", note: REAL, kind: SpotKind::Warp(0x40, 0) },
    TestSpot { name: "Crystal cave", note: REAL, kind: SpotKind::Warp(0x77, 0) },
    TestSpot { name: "Sea cave", note: REAL, kind: SpotKind::Warp(0x49, 0) },
    TestSpot { name: "Meadow cliffs", note: REAL, kind: SpotKind::Warp(0x18E, 0) },
    TestSpot { name: "Lava castle", note: REAL, kind: SpotKind::Warp(0x155, 0) },
    TestSpot { name: "Dream: castle", note: DREAM, kind: SpotKind::Warp(0xDB, 0) },
    TestSpot { name: "Dream: sky", note: DREAM, kind: SpotKind::Warp(0x2F, 0) },
    TestSpot { name: "Dream: desert", note: DREAM, kind: SpotKind::Warp(0xE9, 0) },
    TestSpot { name: "Dream: tile road", note: DREAM, kind: SpotKind::Warp(0x127, 0) },
    TestSpot { name: "Dream: snow", note: DREAM, kind: SpotKind::Warp(0x200, 0) },
    TestSpot { name: "Dream: beach", note: DREAM, kind: SpotKind::Warp(0x174, 0) },
    TestSpot { name: "Dream: lava", note: DREAM, kind: SpotKind::Warp(0x26B, 0) },
    TestSpot { name: "Dream: starry void", note: DREAM, kind: SpotKind::Warp(0xF8, 0) },
];

/// the test spots of a game, the jumps fit one version, so only w/ the update
pub fn test_spots(program_id: u64) -> &'static [TestSpot] {
    if program_id == DREAM_TEAM_EU { DREAM_TEAM_SPOTS } else { &[] }
}

/// jumps to a test spot
pub fn go(system: &mut System, spot: &TestSpot) -> Result<(), String> {
    if system.config.update.is_none() {
        return Err("Test spots need the game's 1.1 update".to_owned());
    }
    match spot.kind {
        SpotKind::GiantBattle(number) => start_giant_battle(system, number),
        SpotKind::Warp(map, entrance) => warp(system, map, entrance),
    }
}

/// where FieldMainBase, at FieldSystem + 0xBC, keeps the map it's asked to go to: a request kind (odd ones go to a map,
/// 9 is the story's, 1 what's used here),
/// the map, the entrance, and at + 0xC a -2 the game's own map changes write
const MAP_REQUEST: u32 = 0x13D40;

/// sends the field to a map, the way a door or a story event does, the field loads it itself
pub fn warp(system: &mut System, map: u16, entrance: u16) -> Result<(), String> {
    let context = Context::of(system);
    if !context.gameplay || context.battle {
        return Err("Warps work from the field".to_owned());
    }
    let field = word(system, FIELD_SYSTEM);
    if field == 0 {
        return Err("The field isn't loaded".to_owned());
    }
    let main = word(system, field + 0xBC);
    if main == 0 {
        return Err("The field isn't loaded".to_owned());
    }
    system.memory.write_bytes(main + MAP_REQUEST, &1u16.to_le_bytes());
    let mut target = map.to_le_bytes().to_vec();
    target.extend_from_slice(&entrance.to_le_bytes());
    system.memory.write_bytes(main + MAP_REQUEST + 4, &target);
    system.memory.write_bytes(main + MAP_REQUEST + 0xC, &(-2i32).to_le_bytes());
    Ok(())
}

/// calls FieldSystem's virtual function of this slot w/ these args, a dev tool for finding what each does
pub fn call_field(system: &mut System, slot: u32, args: &[u32]) -> Result<u32, String> {
    let field = word(system, FIELD_SYSTEM);
    if field == 0 {
        return Err("The field isn't loaded".to_owned());
    }
    let table = word(system, field);
    let function = word(system, table + slot * 4);
    let mut all = vec![field];
    all.extend_from_slice(args);
    system.call_guest(function, &all, 200_000)
}

/// a name for where the game is/// a name for where the game is, for the debug tab and a spot's label
pub fn place(system: &System) -> String {
    let names: Vec<&str> = system.cro.modules.iter().map(|module| module.name.as_str()).filter(|name| !name.starts_with('|')).collect();
    let friendly = |name: &str| match name {
        "FReal" => "Real world",
        "FDream" => "Dream world",
        "BNormal" => "Battle",
        "HugeBattle" => "Giant battle",
        "MiniGame" => "Minigame",
        "Puzzle" => "Puzzle",
        "Colosseum" => "Colosseum",
        "Menu" => "Menu",
        "Shop" => "Shop",
        "Save" => "Saving",
        "Load" => "Loading",
        "Title" => "Title screen",
        "StaffRoll" => "Credits",
        _ => "",
    };
    let known: Vec<String> = names.iter().map(|name| match friendly(name) {
        "" => (*name).to_owned(),
        friendly => friendly.to_owned(),
    }).collect();
    if known.is_empty() { "Starting up".to_owned() } else { known.join(" + ") }
}

/// the menu's tabs, LB and RB go round them
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Cheats,
    Display,
    Odyssey,
    Controls,
    TestSpots,
    SaveStates,
    Backstage(Page),
}

impl Tab {
    /// a game's tabs, `land`: it's Super Mario 3D Land
    pub fn all(land: bool) -> Vec<Tab> {
        let mut tabs = vec![Tab::Cheats, Tab::Display];
        if land {
            tabs.extend([Tab::Controls, Tab::Odyssey]);
        }
        tabs.push(Tab::SaveStates);
        if land {
            tabs.extend(Page::ALL.map(Tab::Backstage));
        }
        tabs
    }

    pub fn name(self) -> &'static str {
        match self {
            Tab::Cheats => "Cheats",
            Tab::Display => "Display",
            Tab::Odyssey => "Odyssey (beta)",
            Tab::Controls => "Controls",
            Tab::Backstage(page) => page.name(),
            Tab::TestSpots => "Test spots",
            Tab::SaveStates => "Save states",
        }
    }
}

/// what can be had or left w/ the moves
pub const EXTRAS: [&str; 5] = ["Cappy", "Quicker pipes", "Odyssey sounds", "Cappy with every power-up", "Cappy collects coins"];
/// the choices on the Odyssey tab
pub const MOVES: [&str; 3] = ["Off", "Simple", "Real Odyssey (your files)"];
pub const CAMERAS: [&str; 3] = ["The game's own", "Free", "Behind Mario"];
pub const BOSS_CAMERAS: [&str; 3] = ["Same as everywhere", "From above", "The game's own"];

/// one line of a tab: what it is, its value when it has one (d-pad left and right change it), and a note shown when it's picked
#[derive(Debug, Clone, Default)]
pub struct Row {
    pub label: String,
    pub value: Option<String>,
    pub note: String,
}

impl Row {
    pub fn new(label: impl Into<String>, value: Option<String>, note: impl Into<String>) -> Row {
        Row { label: label.into(), value, note: note.into() }
    }
}

/// what a press asks of the app: A on a row, or d-pad left or right on it
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Pick(Tab, usize),
    Change(Tab, usize, i32),
    Close,
}

#[derive(Debug, Default)]
pub struct PadPanel {
    pub open: bool,
    pub tab: Tab,
    pub row: usize,
    /// since when X is held, till it opens or is let go
    pub x_down: Option<Instant>,
    /// it's Super Mario 3D Land's
    pub land: bool,
}

/// what the menu shows, taken from the app each frame: each tab's rows, and where the game is
pub struct Shown {
    pub rows: Vec<Row>,
    pub place: String,
}

impl PadPanel {
    pub fn show(&mut self) {
        self.open = true;
        self.row = 0;
    }

    /// a button pressed while it's open, rows is how many rows the open tab has
    pub fn button(&mut self, button: Button, rows: usize) -> Option<Press> {
        let all = Tab::all(self.land);
        let tabs = all.len();
        let at = all.iter().position(|&tab| tab == self.tab).unwrap_or(0);
        match button {
            Button::RightTrigger => {
                self.tab = all[(at + 1) % tabs];
                self.row = 0;
            }
            Button::LeftTrigger => {
                self.tab = all[(at + tabs - 1) % tabs];
                self.row = 0;
            }
            Button::DPadUp if rows > 0 => self.row = (self.row + rows - 1) % rows,
            Button::DPadDown if rows > 0 => self.row = (self.row + 1) % rows,
            Button::DPadLeft if self.row < rows => return Some(Press::Change(self.tab, self.row, -1)),
            Button::DPadRight if self.row < rows => return Some(Press::Change(self.tab, self.row, 1)),
            Button::South if self.row < rows => return Some(Press::Pick(self.tab, self.row)),
            Button::East | Button::West | Button::Start => {
                self.open = false;
                return Some(Press::Close);
            }
            _ => {}
        }
        None
    }

    /// draws it over the game, in the middle
    pub fn draw(&self, ctx: &egui::Context, shown: &Shown) {
        use egui::{Color32, RichText};
        if !self.open {
            return;
        }
        let accent = Color32::from_rgb(255, 200, 60);
        egui::Area::new(egui::Id::new("pad panel")).anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO).interactable(false).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).inner_margin(14.0).show(ui, |ui| {
                ui.set_width(if self.land { 760.0 } else { 560.0 });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("LB ◀").weak());
                    for tab in Tab::all(self.land) {
                        let text = RichText::new(tab.name()).size(if self.land { 15.0 } else { 18.0 });
                        ui.label(if tab == self.tab { text.strong().color(accent).underline() } else { text.weak() });
                    }
                    ui.label(RichText::new("▶ RB").weak());
                });
                ui.separator();
                if shown.rows.is_empty() {
                    ui.label("Nothing here for this game.");
                }
                egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                    for (index, row) in shown.rows.iter().enumerate() {
                        let selected = index == self.row;
                        let marker = if selected { "▶ " } else { "   " };
                        let text = match &row.value {
                            Some(value) if selected => format!("{marker}{}:  ◀ {value} ▶", row.label),
                            Some(value) => format!("{marker}{}:  {value}", row.label),
                            None => format!("{marker}{}", row.label),
                        };
                        let line = RichText::new(text).size(16.0);
                        let response = ui.label(if selected { line.strong().color(accent) } else { line });
                        if selected {
                            if !row.note.is_empty() {
                                ui.label(RichText::new(format!("      {}", row.note)).weak().small());
                            }
                            response.scroll_to_me(None);
                        }
                    }
                });
                ui.separator();
                ui.label(RichText::new(format!("Now: {}", shown.place)).weak());
                ui.label(RichText::new("D-pad move/change · A select · LB/RB tabs · B close").weak().small());
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_and_rows() {
        let mut panel = PadPanel::default();
        panel.show();
        assert_eq!(panel.button(Button::DPadUp, 3), None);
        assert_eq!(panel.row, 2, "up from the top goes round to the bottom");
        assert_eq!(panel.button(Button::South, 3), Some(Press::Pick(Tab::Cheats, 2)));
        panel.button(Button::LeftTrigger, 3);
        assert_eq!((panel.tab, panel.row), (Tab::SaveStates, 0), "LB from the first tab goes round to the last");
        panel.button(Button::RightTrigger, 3);
        panel.button(Button::RightTrigger, 3);
        assert_eq!(panel.tab, Tab::Display);
        assert_eq!(panel.button(Button::DPadRight, 3), Some(Press::Change(Tab::Display, 0, 1)));
        assert_eq!(panel.button(Button::South, 0), None, "a tab w/o rows has nothing to pick");
        assert_eq!(panel.button(Button::East, 3), Some(Press::Close));
        assert!(!panel.open);
    }

    #[test]
    fn codes_parse() {
        for known in DREAM_TEAM_CHEATS {
            assert!(known.code.lines().all(zakuro_core::cheats::is_code), "{}", known.name);
        }
    }
}
