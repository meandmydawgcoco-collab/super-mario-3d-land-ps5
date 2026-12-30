//! Super Mario 3D Land's extras, one switch each, in the groups the menus show them in: the desktop app and the PS5
//! both draw this list, so a new one is a line here and the place that asks for it

use crate::System;

/// what a group holds: its name, and what it's about
pub const GROUPS: [(&str, &str); 5] = [
    ("Moves and Cappy", "What Mario and Cappy can do."),
    ("Power Moons", "Moons to find in every level."),
    ("Health", "Odyssey's hearts instead of power-ups."),
    ("On the screen", "Map, timer and pictures."),
    ("Challenges", "For when you know every level by heart. Each works on its own or with the others."),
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

pub const SWITCHES: [Switch; 23] = [
    one("odyssey_cappy", 0, "Cappy", false, true, "Off keeps the cap on Mario's head, all the other moves stay."),
    one("cappy_collects", 0, "Cappy collects", false, true, "On, Cappy brings back the coins, Star Medals and items he flies through. Off, only Mario collects them. Blocks and enemies he hits either way."),
    one("cappy_homing", 0, "Homing throw", false, false, "Throw again while Cappy is out and he goes after the nearest enemy. Off, he flies where Mario throws him and nowhere else."),
    one("odyssey_every_powerup", 0, "Cappy with every power-up", false, false, "Cappy also goes with fire, Tanooki, boomerang and the rest. While Mario has one of those, one button throws Cappy and the other stays the power-up's."),
    one("captures", 0, "Captures", true, false, "Throw Cappy at a Goomba, Paragoomba, Bullet Bill, Cheep Cheep, Hammer or Boomerang Bro, Chain Chomp or Lava Bubble and Mario takes it over. The throw button is its special move. Crouch lets go."),
    one("odyssey_pipes", 0, "Quicker pipes", false, false, "Rolling or ground pounding into a pipe goes straight in, like in Odyssey."),
    one("odyssey_sounds", 0, "Odyssey sounds", true, false, "Mario's moves and Cappy sound like in Odyssey. Needs SoundData in your files."),
    one("odyssey_moons", 1, "Power Moons", true, false, "Seven to nine in every level, hidden away from the Star Medals. Mario or Cappy takes them, and they give all the health back. The ones found before are blue. From the next start of the game on."),
    one("buried_moons", 1, "Buried moons", true, true, "From World 2 on, most levels have a moon under the ground. The signal at the bottom left gets quicker the nearer Mario is. Ground pound right there!"),
    one("moon_gates", 1, "Moons open the gates", true, true, "Levels locked behind Star Medals also open with that many Power Moons. Either one will do."),
    one("odyssey_health", 2, "Odyssey health", true, false, "Three hits instead of power-ups and small Mario. A coin gives one back, a power-up all three. The star still makes him invincible. Some levels hide a Life-Up Heart: with it there are six."),
    one("bubble_rescue", 2, "Bubble rescue", false, false, "A fall into a pit costs one heart, or the power-up, and a bubble carries Mario back to safe ground. With his last heart, or small, he's lost like always. Lava is still lava."),
    one("mini_map", 3, "Mini map", false, false, "Where Mario is in the level from above, with its coins, Star Medals, moons, enemies, pipes and flags. North is up."),
    one("speedrun_timer", 3, "Speedrun timer", false, false, "Times every level to the flagpole and keeps the best one. Pauses don't count."),
    one("ghost_run", 3, "Ghost of the best run", false, false, "Mario's fastest run through a level comes along as a ghost, from the second time on. Beat it to the flagpole."),
    one("snapshot_mode", 3, "Snapshot mode", false, false, "Down on the D-pad stops the game for a picture from anywhere, like in Odyssey. Sticks move and turn, L and R zoom, left and right tilt, X starts over, B goes on."),
    one("first_person", 3, "Through Mario's eyes", false, true, "Click the left stick to look around the way Mario sees it. Click again and he's off. On a keyboard it's V."),
    one("daredevil", 4, "Daredevil", false, false, "One hit and it's over, whatever Mario has on. No bubble comes for him either."),
    one("moon_gravity", 4, "Moon gravity", false, false, "Mario jumps and falls like in the Moon Kingdom. Everybody else stays on the ground."),
    one("night", 4, "Night", false, false, "The sun is down in every level. Mind the edges."),
    one("super_speed", 4, "Super speed", false, false, "Mario runs almost twice as fast. The edges come almost twice as fast too."),
    one("no_autoscroll", 4, "No autoscrolling", false, false, "Levels that move on by themselves wait for Mario instead. Take in the view, there's no rush."),
    one("mirror_mode", 4, "Mirror mode", false, false, "Every level the other way round: left is right, and nothing is where Mario remembers it."),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Switches([bool; SWITCHES.len()]);

impl Default for Switches {
    fn default() -> Self {
        Switches(std::array::from_fn(|i| SWITCHES[i].start))
    }
}

impl Switches {
    /// as they were saved: what isn't there is how it starts
    pub fn load(mut saved: impl FnMut(&str) -> Option<bool>) -> Switches {
        Switches(std::array::from_fn(|i| saved(SWITCHES[i].key).unwrap_or(SWITCHES[i].start)))
    }

    /// each w/ its name in the settings file
    pub fn all(&self) -> impl Iterator<Item = (&'static str, bool)> + '_ {
        SWITCHES.iter().zip(self.0).map(|(switch, on)| (switch.key, on))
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
        which.is_some_and(|which| self.0[which])
    }

    /// gives them to the running game
    pub fn apply(&self, system: &mut System) {
        system.odyssey.extras = crate::odyssey::Extras {
            cappy: self.on("odyssey_cappy"),
            pipes: self.on("odyssey_pipes"),
            sounds: self.on("odyssey_sounds"),
            suits: self.on("odyssey_every_powerup"),
            collects: self.on("cappy_collects"),
            homing: self.on("cappy_homing"),
            hearts: self.on("odyssey_health"),
            moons: self.on("odyssey_moons"),
            buried: self.on("buried_moons"),
            rescue: self.on("bubble_rescue"),
            daredevil: self.on("daredevil"),
            floaty: self.on("moon_gravity"),
            captures: self.on("captures"),
            fast: self.on("super_speed"),
        };
        system.timer.enabled = self.on("speedrun_timer");
        system.snapshot.enabled = self.on("snapshot_mode");
        system.night = self.on("night");
        system.mirror = self.on("mirror_mode");
        system.freecam.first_person = self.on("first_person");
        system.freecam.waits = self.on("no_autoscroll");
        system.ghost.enabled = self.on("ghost_run");
        system.timer.follow = self.on("ghost_run");
        system.gates.enabled = self.on("odyssey_moons") && self.on("moon_gates");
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
}

/// the lines w/ those groups open (a bit each)
pub fn items(open: u8, files: bool) -> Vec<Item> {
    let mut items = vec![Item::Moves];
    items.extend(files.then_some(Item::Files));
    items.extend([Item::Camera, Item::Bosses]);
    for group in 0..GROUPS.len() {
        items.push(Item::Group(group));
        if open >> group & 1 == 1 {
            items.extend((0..SWITCHES.len()).filter(|&i| SWITCHES[i].group == group).map(Item::Switch));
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
                let of = SWITCHES.iter().zip(switches.0).filter(|(switch, _)| switch.group == group);
                let (on, all) = of.fold((0, 0), |(on, all), (_, is)| (on + usize::from(is), all + 1));
                let open = open >> group & 1 == 1;
                Some((format!("{} {name}", if open { "-" } else { "+" }), format!("{on} of {all} on"), about.to_owned()))
            }
            Item::Switch(which) => {
                let switch = &SWITCHES[which];
                let about = if switch.files && !real { format!("Only with the moves on Real Odyssey. {}", switch.about) } else { switch.about.to_owned() };
                Some((format!("      {}", switch.name), if switches.0[which] { "On" } else { "Off" }.to_owned(), about))
            }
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
        assert_eq!(items(0xFF, false).len(), 3 + GROUPS.len() + SWITCHES.len());
        assert_eq!(items(0b10, false)[5], Item::Switch(SWITCHES.iter().position(|switch| switch.group == 1).unwrap_or(0)));
    }

    #[test]
    fn what_was_saved_comes_back() {
        let mut switches = Switches::default();
        switches.set(9, true);
        let saved: Vec<_> = switches.all().collect();
        assert_eq!(Switches::load(|key| saved.iter().find(|(name, _)| *name == key).map(|&(_, on)| on)), switches);
        assert_eq!(Switches::load(|_| None), Switches::default());
    }
}
