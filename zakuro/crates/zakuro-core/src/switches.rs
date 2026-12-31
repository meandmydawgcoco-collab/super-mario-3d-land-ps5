//! Super Mario 3D Land's extras, one switch each, in the groups the menus show them in: the desktop app and the PS5
//! both draw this list, so a new one is a line here and the place that asks for it

use crate::System;

/// what a group holds: its name, and what it's about
pub const GROUPS: [(&str, &str); 6] = [
    ("Moves and Cappy", "What Mario and Cappy can do."),
    ("Power Moons", "Moons to find in every level."),
    ("Health", "Odyssey's hearts instead of power-ups."),
    ("On the screen", "Map, timer and pictures."),
    ("Challenges", "For when you know every level by heart. Each works on its own or with the others."),
    ("New worlds", "Places that were never in the game, made for these moves."),
];

pub struct Switch {
    /// its name in the settings file
    pub key: &'static str,
    pub group: usize,
    pub name: &'static str,
    pub about: &'static str,
    /// nothing happens without the player's own Odyssey files
    pub files: bool,
    pub start: bool,
}

const fn one(key: &'static str, group: usize, name: &'static str, files: bool, start: bool, about: &'static str) -> Switch {
    Switch { key, group, name, about, files, start }
}

pub const SWITCHES: [Switch; 41] = [
    one("odyssey_cappy", 0, "Cappy", false, true, "Off keeps the cap on Mario's head, all the other moves stay."),
    one("cappy_collects", 0, "Cappy collects", false, true, "On, Cappy brings back the coins, Star Medals and items he flies through. Off, only Mario collects them. Blocks and enemies he hits either way."),
    one("cappy_homing", 0, "Homing throw", false, false, "Throw again while Cappy is out and he goes after the nearest enemy. Off, he flies where Mario throws him and nowhere else."),
    one("odyssey_every_powerup", 0, "Cappy with every power-up", false, false, "Cappy also goes with fire, Tanooki, boomerang and the rest. While Mario has one of those, one button throws Cappy and the other stays the power-up's."),
    one("captures", 0, "Captures", true, false, "Throw Cappy at a creature and Mario takes it over: Goombas, Koopas, Bullet Bills, Cheep Cheeps, Bloopers, Bros, Chain Chomps, Bob-ombs, Thwomps, Pokeys, Boos and more. The throw button is its special move, crouch lets go. Piranha Plants choke on him: jump on them then!"),
    one("odyssey_pipes", 0, "Quicker pipes", false, false, "Rolling or ground pounding into a pipe goes straight in, like in Odyssey."),
    one("quick_cannons", 0, "Quicker cannons", false, true, "A ground pound into a cannon goes straight in, with the sound of an Odyssey pipe."),
    one("odyssey_sounds", 0, "Odyssey sounds", true, false, "Mario's moves and Cappy sound like in Odyssey. Needs SoundData in your files."),
    one("quick_buttons", 0, "Quick buttons", false, true, "What Mario does shows up sooner after a press, about a twentieth of a second. He moves the same as ever. Off, it takes as long as on a 3DS."),
    one("odyssey_moons", 1, "Power Moons", true, false, "Seven to nine in every level, hidden away from the Star Medals. Mario or Cappy takes them, and they give all the health back. The ones found before are blue. From the next start of the game on."),
    one("buried_moons", 1, "Buried moons", true, true, "From World 2 on, most levels have a moon under the ground. The signal at the bottom left gets quicker the nearer Mario is. Ground pound right there!"),
    one("moon_rumors", 1, "Moon rumors", true, true, "In the new worlds there's always somebody who heard about a moon Mario hasn't found yet. They only know what it's called. The rest is up to you!"),
    one("moon_gates", 1, "Moons open the gates", true, true, "Levels locked behind Star Medals also open with that many Power Moons. Either one will do."),
    one("odyssey_health", 2, "Odyssey health", true, false, "Three hits instead of power-ups and small Mario. A coin gives one back, a power-up all three. The star still makes him invincible. Some levels hide a Life-Up Heart: with it there are six."),
    one("bubble_rescue", 2, "Bubble rescue", false, false, "A fall into a pit costs one heart, or the power-up, and a bubble carries Mario back to safe ground. With his last heart, or small, he's lost like always. Lava is still lava."),
    one("no_timer", 3, "No timer", false, false, "No clock in the corner and no time running out. Stop, look around, enjoy the trip!"),
    one("mini_map", 3, "Mini map", false, false, "Where Mario is in the level from above, with its coins, Star Medals, moons, enemies, pipes and flags. North is up."),
    one("speedrun_timer", 3, "Speedrun timer", false, false, "Times every level to the flagpole and keeps the best one. Pauses don't count."),
    one("ghost_run", 3, "Ghost of the best run", false, false, "Mario's fastest run through a level comes along as a ghost, from the second time on. Beat it to the flagpole."),
    one("snapshot_mode", 3, "Snapshot mode", false, false, "Down on the D-pad stops the game for a picture from anywhere, like in Odyssey. Sticks move and turn, L and R zoom, left and right tilt, X starts over, B goes on."),
    one("action_guide", 3, "Action guide", false, true, "Pause in a level and press Y: every Odyssey move, and how it's done. Even the ones nobody needs."),
    one("first_person", 3, "Through Mario's eyes", false, true, "Click the left stick to look around the way Mario sees it. Click again and he's off. On a keyboard it's V."),
    one("hints", 3, "Hints", false, false, "Stuck? Look through Mario's eyes, and the Star Medals and Power Moons still out there light up, with the way to go in steps. What's under the ground stays a secret."),
    one("coin_purse", 2, "Coins instead of lives", false, false, "Coins add up from level to level, up to 9999, and the screen shows them all. Losing a try costs 10 of them and no life. With none left it's free."),
    one("daredevil", 4, "Daredevil", false, false, "One hit and it's over, whatever Mario has on. No bubble comes for him either."),
    one("moon_gravity", 4, "Moon gravity", false, false, "Mario jumps and falls like in the Moon Kingdom. Everybody else stays on the ground."),
    one("night", 4, "Night", false, false, "The sun is down in every level. Mind the edges."),
    one("super_speed", 4, "Super speed", false, false, "Mario runs almost twice as fast. The edges come almost twice as fast too."),
    one("no_autoscroll", 4, "No autoscrolling", false, false, "Levels that move on by themselves wait for Mario instead. Take in the view, there's no rush."),
    one("mirror_mode", 4, "Mirror mode", false, false, "Every level the other way round: left is right, and nothing is where Mario remembers it."),
    one("new_bosses", 4, "New bosses", true, false, "Two big names from Odyssey board the airships, in fights made for Cappy. Knucklotec: take over the hand that sticks in the ground and fly it into his face! Madame Broode: take her Chain Chomp, pull back and let go! From the next start of the game on."),
    one("power_lines", 5, "Power lines", true, false, "Live wires like the ones over New Donk City. Throw Cappy at the light on a pole, become a spark and zip along the wire. Press the throw button on the way to leap for the coins! From the next start of the game on."),
    one("zippers", 5, "Zippers", true, false, "Lace curtains from the Lake Kingdom, zipped shut. Throw Cappy at the tab, pull it along the teeth and see what they were hiding! From the next start of the game on."),
    one("old_school", 5, "Old-school walls", true, false, "Some walls hide a world of dots! Walk into the pipe and run, jump and stomp like it's 1985. From the next start of the game on."),
    one("claude_world", 5, "The Claude world", true, true, "A tab of its own on the level select: levels nobody has seen before, drawn for Cappy and full of Power Moons. Press X on the map. Needs the Power Moons. What you finish there doesn't touch your save file."),
    one("odyssey_music", 5, "Odyssey's music in the Claude world", true, false, "Off, every level of the Claude world has a song of its own. On, they play music from your own Odyssey files. Counts from the next level Mario goes into."),
    one("odyssey_kingdoms", 5, "Odyssey's kingdoms", true, false, "World 2 on the level select: places Mario and Cappy have been to before, built from your own Odyssey files. First stop, the Cap Kingdom! Press X on the map, L and R go from world to world. Needs the Power Moons. From the next start of the game on."),
    one("riddle_keeper", 5, "Riddle keeper", true, true, "Somebody large sits on the Cap Kingdom's bridge and lets nobody over who can't solve three riddles. Off, he has the day off."),
    one("hatless", 5, "Without a hat", true, true, "There's a hat stand on the Cap Kingdom's bridge. Throw Cappy at it and he takes a break, and something comes up out of the mist. Twenty seconds, no cap! Off, what comes up is always there."),
    one("paintings", 5, "The painting", true, true, "Somebody left a painting of the Sundial Oasis on the Cap Kingdom's plaza. It's so good you could walk right into it."),
    one("lost_and_found", 5, "The Lost and Found", true, true, "World 3 on the levels' page, where lost things end up. Needs Odyssey's moves and Cappy. Five levels so far, from Umbrella Harbor to The Night Train, and more are being drawn."),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Switches([bool; SWITCHES.len()], u8);

/// not ready to be played yet: in no menu, and off whatever was saved
const LATER: &[&str] = &["lost_and_found"];

impl Switch {
    /// whether the menus show it
    pub fn ready(&self) -> bool {
        !LATER.contains(&self.key)
    }
}

/// how many enemies, saved as two more switches, a bit each
const ENEMIES: [&str; 2] = ["more_enemies", "many_more_enemies"];
pub const CHALLENGES: usize = 4;
pub const ENEMIES_NAME: &str = "Enemies";
pub const ENEMIES_ABOUT: &str = "More of the ones each level has, in places of their own: Extra adds about half as many, High as many again, Extreme twice as many and some tough ones. From the next start of the game on.";

impl Default for Switches {
    fn default() -> Self {
        Switches(std::array::from_fn(|i| SWITCHES[i].start), 0)
    }
}

impl Switches {
    /// as they were saved: what isn't there is how it starts
    pub fn load(mut saved: impl FnMut(&str) -> Option<bool>) -> Switches {
        let enemies = ENEMIES.map(|key| u8::from(saved(key).unwrap_or(false)));
        Switches(std::array::from_fn(|i| saved(SWITCHES[i].key).unwrap_or(SWITCHES[i].start)), enemies[0] | enemies[1] << 1)
    }

    /// each w/ its name in the settings file
    pub fn all(&self) -> impl Iterator<Item = (&'static str, bool)> + '_ {
        SWITCHES.iter().zip(self.0).map(|(switch, on)| (switch.key, on)).chain((0..2).map(|bit| (ENEMIES[bit], self.1 >> bit & 1 == 1)))
    }

    /// how many enemies: 0 the game's own, up to 3
    pub fn enemies(&self) -> u8 {
        self.1
    }

    pub fn set_enemies(&mut self, round: u8) {
        self.1 = round & 3;
    }

    pub fn at(&self, which: usize) -> bool {
        self.0[which]
    }

    pub fn set(&mut self, which: usize, on: bool) {
        self.0[which] = on;
    }

    pub fn on(&self, key: &str) -> bool {
        let which = SWITCHES.iter().position(|switch| switch.key == key);
        debug_assert!(which.is_some(), "no switch {key}");
        which.is_some_and(|which| self.0[which] && SWITCHES[which].ready())
    }

    /// gives them to the running game
    pub fn apply(&self, system: &mut System) {
        system.odyssey.extras = crate::odyssey::Extras {
            cappy: self.on("odyssey_cappy"),
            pipes: self.on("odyssey_pipes"),
            cannons: self.on("quick_cannons"),
            sounds: self.on("odyssey_sounds"),
            suits: self.on("odyssey_every_powerup"),
            collects: self.on("cappy_collects"),
            homing: self.on("cappy_homing"),
            hearts: self.on("odyssey_health"),
            moons: self.on("odyssey_moons"),
            buried: self.on("buried_moons"),
            rumors: self.on("moon_rumors"),
            rescue: self.on("bubble_rescue"),
            daredevil: self.on("daredevil"),
            floaty: self.on("moon_gravity"),
            captures: self.on("captures"),
            fast: self.on("super_speed"),
        };
        system.timer.enabled = self.on("speedrun_timer");
        system.snapshot.enabled = self.on("snapshot_mode");
        system.painting.enabled = self.on("paintings");
        system.hatless.enabled = self.on("hatless");
        system.riddle.enabled = self.on("riddle_keeper");
        system.guide.enabled = self.on("action_guide");
        system.quick = self.on("quick_buttons");
        system.night = self.on("night");
        system.mirror = self.on("mirror_mode");
        system.freecam.first_person = self.on("first_person");
        system.spyglass.enabled = self.on("hints");
        system.freecam.waits = self.on("no_autoscroll");
        system.ghost.enabled = self.on("ghost_run");
        system.timer.follow = self.on("ghost_run");
        system.gates.enabled = self.on("odyssey_moons") && self.on("moon_gates");
        system.claude.odyssey_music = self.on("odyssey_music");
        system.claude.purse = self.on("coin_purse");
        system.claude.worlds = [self.on("claude_world"), self.on("odyssey_kingdoms") && system.config.kingdoms.is_some(), self.on("claude_world") && self.on("lost_and_found")];
        system.claude.lost = system.claude.worlds[2];
        system.claude.enabled = self.on("odyssey_moons") && system.claude.worlds != [false; 3];
        system.untimed.enabled = self.on("no_timer");
        system.minimap.shown = self.on("mini_map");
    }
}

/// one line of the menu
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Moves,
    /// picking the folder w/ the player's files, where the app has that
    Files,
    Camera,
    Bosses,
    Group(usize),
    Switch(usize),
    /// how many enemies there are
    Enemies,
}

/// the lines w/ those groups open (a bit each)
pub fn items(open: u8, files: bool) -> Vec<Item> {
    let mut items = vec![Item::Moves];
    items.extend(files.then_some(Item::Files));
    items.extend([Item::Camera, Item::Bosses]);
    for group in 0..GROUPS.len() {
        items.push(Item::Group(group));
        if open >> group & 1 == 1 {
            items.extend((0..SWITCHES.len()).filter(|&i| SWITCHES[i].group == group && SWITCHES[i].ready()).map(Item::Switch));
            items.extend((group == CHALLENGES).then_some(Item::Enemies));
        }
    }
    items
}

impl Item {
    /// a group's or a switch's line: what it's called, what it says, and what it's about
    pub fn line(self, switches: &Switches, open: u8, real: bool) -> Option<(String, String, String)> {
        match self {
            Item::Group(group) => {
                let (name, about) = GROUPS[group];
                let of = SWITCHES.iter().zip(switches.0).filter(|(switch, _)| switch.group == group && switch.ready());
                let (on, all) = of.fold((0, 0), |(on, all), (_, is)| (on + usize::from(is), all + 1));
                let (on, all) = if group == CHALLENGES { (on + usize::from(switches.1 > 0), all + 1) } else { (on, all) };
                let open = open >> group & 1 == 1;
                Some((format!("{} {name}", if open { "-" } else { "+" }), format!("{on} of {all} on"), about.to_owned()))
            }
            Item::Switch(which) => {
                let switch = &SWITCHES[which];
                let about = if switch.files && !real { format!("Only with the moves on Real Odyssey. {}", switch.about) } else { switch.about.to_owned() };
                Some((format!("      {}", switch.name), if switches.0[which] { "On" } else { "Off" }.to_owned(), about))
            }
            Item::Enemies => Some((format!("      {ENEMIES_NAME}"), crate::crowd::ROUNDS[usize::from(switches.1 & 3)].to_owned(), ENEMIES_ABOUT.to_owned())),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_switch_is_in_a_group_and_asked_for_by_its_name() {
        for (i, switch) in SWITCHES.iter().enumerate() {
            assert!(switch.group < GROUPS.len());
            assert!(SWITCHES.iter().skip(i + 1).all(|other| other.key != switch.key));
        }
        // apply() asks for each by name: a name that isn't there stops here
        let source = include_str!("switches.rs");
        for key in source.split("self.on(\"").skip(1).filter_map(|rest| rest.split('"').next()) {
            assert!(SWITCHES.iter().any(|switch| switch.key == key) || key.contains(')'), "{key}");
        }
    }

    #[test]
    fn a_group_opens_and_closes() {
        assert_eq!(items(0, true).len(), 4 + GROUPS.len());
        assert_eq!(items(0xFF, false).len(), 4 + GROUPS.len() + SWITCHES.len() - LATER.len());
        assert_eq!(items(0b10, false)[5], Item::Switch(SWITCHES.iter().position(|switch| switch.group == 1).unwrap_or(0)));
    }

    #[test]
    fn what_was_saved_comes_back() {
        let mut switches = Switches::default();
        switches.set(9, true);
        switches.set_enemies(2);
        let saved: Vec<_> = switches.all().collect();
        assert_eq!(Switches::load(|key| saved.iter().find(|(name, _)| *name == key).map(|&(_, on)| on)), switches);
        assert_eq!(Switches::load(|_| None), Switches::default());
    }
}
