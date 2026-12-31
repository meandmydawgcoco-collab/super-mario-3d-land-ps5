//! the Claude world in Super Mario 3D Land (European build): what's said there. The story on a dark picture when it's entered
//! for the first time, and people who say something when Mario comes near. Some want Power Moons of their level, and
//! once he has found enough of them something new is there for him.
use crate::System;
use zakuro_cpu::Bus;

/// the story, a page at a time
const STORY: &[&str] = &[
    "A tinkerer called Claude once drew eight places\nnobody had ever been to.",
    "One night, the drawings woke up.",
    "Their Power Moons rolled off in every direction,\nand the folk who live there could use a hand.",
    "Go on, Mario. Take a good look around.\nNobody has before you!",
];
/// and why Mario comes back to the kingdoms: the drawings' moons rolled further than anybody thought
const CAP: &[&str] = &[
    "When Claude's drawings woke up, a few of their\nmoons rolled clean off the page.",
    "They landed in places Mario has been before.\nCappy's mailbox hasn't closed since.",
    "\"Dear Cappy: strange moons in the gutters, and a\npainting nobody painted. Do come home!\"",
    "So it's back on the road, to see old friends.\nFirst stop: where the houses are hats.",
    "The ships are hats, too.\nHold on to yours, Mario!",
];
/// and of the third world, where the lost things are
const LOST: &[&str] = &[
    "Everything that gets lost ends up somewhere.\nIt turns out it's always the same place.",
    "Socks, umbrellas, one very big button.\nAnd lately, a good many moons.",
    "Nobody there has lost anything themselves.\nThey just never found the way out.",
    "Mind the shelves, Mario.\nAnd keep a hand on your cap!",
];
/// what the hat people say, in the order of `kingdom::FOLK`: whoever has nothing here says what the one before does
const FOLK: [&[&str]; 16] = [
    &["Welcome back! You kept the cap.\nIt suits you.", "The ground looks like fur because it is.\nPlease wipe your boots."],
    &["I float. You walk.\nWe all have our thing."],
    &["From up here you can see the whole kingdom.\nIt is mostly mist. Lovely mist, though."],
    &["Someone climbed the tower before you did.\nHe had a hat on his hat. Show-off."],
    &["Jump, throw, dive, land on your cap.\nI've only read about it, of course."],
    &["Mind the frogs. They mean well,\nbut they jump first and think later."],
    &["A spark runs along that wire.\nThrow your cap at it and hold on!"],
    &["My house has a very nice brim.\nThe neighbors say it's a bit wide."],
    &["We used to argue about whose hat is tallest.\nThen the tower was built."],
    &["Lost something? Look behind the big things.\nEverybody forgets the back."],
    &["I polished the moon this morning.\nIt's evening now. It's a big moon."],
    &["If it glows, pick it up.\nThat's our whole guidebook.", "The painting on the plaza? It wasn't there\nyesterday. It smells of warm sand."],
    &["He asked how I drink tea without hands.\nA lady never tells."],
    &["Fashion tip: one hat is plenty.\nUnless you're a tower."],
    &["You can hear the mist if you're quiet.\nIt mostly says shhh."],
    &["Nearly at the top!\nDon't look down. There isn't any."],
];
/// frames a page takes to come, how long it stays by itself, and how long the picture takes to clear up at the end
const COMES: u32 = 24;
const STAYS: u32 = 330;
const CLEARS: u32 = 50;
/// how near he comes to someone who talks, and how long one thing they say is there
const NEAR: f32 = 420.0;
const SAID: u32 = 210;

/// someone in one of the levels
struct Person {
    stage: &'static str,
    name: &'static str,
    at: [f32; 3],
    /// how many of the level's moons they need, and which one doesn't count: it's the thank-you
    wants: u32,
    thanks: usize,
    before: &'static [&'static str],
    after: &'static [&'static str],
    /// what's there from then on: a piece of the level's
    gives: &'static str,
}

const PEOPLE: &[Person] = &[Person {
    stage: crate::newworld::STAGE,
    name: "Explorer",
    at: crate::newworld::EXPLORER,
    wants: 4,
    thanks: 8,
    before: &[
        "Oh! A visitor! My kites used to fly on moonlight, and now they won't leave the ground.",
        "Bring me 4 Power Moons from around the sundial, and I'll get them up again!",
        "Between us: a good pound on the golden stones changes what time it is here.",
    ],
    after: &[
        "Look at them go! You're a true friend of the sands.",
        "Hop on, they'll carry you. I tied something nice to the highest one!",
    ],
    gives: "ClaudeKites",
}, Person {
    stage: crate::marsh::STAGE,
    name: "Lamplighter",
    at: crate::marsh::KEEPER,
    wants: 4,
    thanks: 7,
    before: &[
        "Shh. The marsh is asleep, and so is my tower. It hasn't shone in years.",
        "Three lamps, three islands. Give each one a good pound, and its light will hold you!",
        "And if you find 4 Power Moons out there, I could get my paper lanterns to float again.",
    ],
    after: &[
        "Look, they're rising! I'd forgotten how pretty that is.",
        "They're sturdier than they look. Go on, hop up!",
    ],
    gives: "MarshFloats",
}, Person {
    stage: crate::orchard::STAGE,
    name: "Orchard keeper",
    at: crate::orchard::KEEPER,
    wants: 4,
    thanks: 7,
    before: &[
        "Mind your step! This orchard runs like a clock, and it likes to turn when you least expect it.",
        "Pound a switch and the whole row goes a quarter further. It never turns back, though!",
        "It's been running dry. 4 Power Moons would do for oil, if you come across any.",
    ],
    after: &[
        "Hear that? Not a squeak! And look, the old leaves are up in the air again.",
        "They'll hold you. The best view is from the last one!",
    ],
    gives: "OrchardLeaves",
}, Person {
    stage: crate::reef::STAGE,
    name: "Shell collector",
    at: crate::reef::KEEPER,
    wants: 4,
    thanks: 7,
    before: &[
        "Don't look down, look up! That's the good sea. This one's only for paddling.",
        "The coral grows out of it, all the way down to us. Climb it, then jump right in from below!",
        "I'd trade my finest shells for 4 Power Moons. Fair's fair!",
    ],
    after: &[
        "A deal's a deal! Biggest shells on the whole reef, and I put them out just for you.",
        "Go on, they don't bite. Not anymore.",
    ],
    gives: "ReefShells",
}, Person {
    stage: crate::kiln::STAGE,
    name: "Potter",
    at: crate::kiln::KEEPER,
    wants: 4,
    thanks: 7,
    before: &[
        "Careful, it's all still wet! The ovens went out, and nobody's had a proper bowl since.",
        "There's one on the east terrace and one on the west. A good pound gets them going again!",
        "I'm making something big, and 4 Power Moons would give it just the right shine.",
    ],
    after: &[
        "There! My finest work. All right, I may have stacked it a little high.",
        "It's meant to wobble. Probably. Up you go!",
    ],
    gives: "KilnBowls",
}, Person {
    stage: crate::glacier::STAGE,
    name: "Glassblower",
    at: crate::glacier::KEEPER,
    wants: 4,
    thanks: 7,
    before: &[
        "Brr! Best glass in the world up here, and it's all just frozen water. Don't tell my customers.",
        "The switch on the tall crystal stops the fall cold. The one by the lamp warms things up again!",
        "My fire's gone out, though. 4 Power Moons should be bright enough to work by.",
    ],
    after: &[
        "Toasty! I've blown you a few discs. Thin as a breath, strong as a rock.",
        "Up they go! Mind the last one, it's still a bit warm.",
    ],
    gives: "GlacierDiscs",
}, Person {
    stage: crate::folds::STAGE,
    name: "Paper folder",
    at: crate::folds::KEEPER,
    wants: 4,
    thanks: 7,
    before: &[
        "Watch the edges, they're sharper than they look! Everything here is one sheet of paper. Well, a few.",
        "I folded the stairs away for the night. A pound on the switch and they open right up.",
        "My birds won't fly without a bit of shine. Would you have 4 Power Moons?",
    ],
    after: &[
        "Look how still they hold! They like you.",
        "Step lightly and they'll take you all the way up.",
    ],
    gives: "FoldsBirds",
}, Person {
    stage: crate::canyon::STAGE,
    name: "Tailor",
    at: crate::canyon::KEEPER,
    wants: 4,
    thanks: 7,
    before: &[
        "Forty coats, and every one of them a button short. You haven't seen it, have you? It's about as big as a house.",
        "Give the round ones a good pound: red goes, blue comes. The square ones do green and yellow.",
        "With 4 Power Moons to sew by, I could finally get some work done.",
    ],
    after: &[
        "Look at that light! I piled up the spare ones for you. Climb away!",
        "Red goes with everything. Except when it goes.",
    ],
    gives: "CanyonThanks",
}, Person {
    stage: crate::library::STAGE,
    name: "Librarian",
    at: crate::library::KEEPER,
    wants: 4,
    thanks: 7,
    before: &[
        "SHHH! Sorry. It's so quiet in here, I've forgotten how loud I am.",
        "See the gold bookmarks? A cap in the right place and the whole shelf lies down. The pages don't hold for long, though.",
        "There are 4 Power Moons somewhere between the chapters. They're terribly overdue.",
    ],
    after: &[
        "ALL RETURNED! I mean, all returned. I stacked a few good ones for you. Up you go!",
        "No fine this time. You have an honest cap.",
    ],
    gives: "LibraryThanks",
}, Person {
    stage: crate::marble::STAGE,
    name: "Foreman",
    at: crate::marble::KEEPER,
    wants: 4,
    thanks: 7,
    before: &[
        "Watch your toes! We've lost all our marbles. Well, not lost. They just won't stop.",
        "The pins only go down for a proper roll. Ground pound, then keep rolling. Show them how it's done!",
        "Bring me 4 Power Moons and I'll stack you something nice. The marbles used to carry them around, you see.",
    ],
    after: &[
        "Four! Now that's what I call a good run. The crates are yours to climb.",
        "The big one means no harm. It just never learned to go around people.",
    ],
    gives: "MarbleThanks",
}, Person {
    stage: crate::harbor::STAGE,
    name: "Sailor",
    at: crate::harbor::KEEPER,
    wants: 4,
    thanks: 7,
    before: &[
        "I've searched the whole harbor, and my boat is nowhere to be seen. It's red. It has a sail. You can't miss it!",
        "The red umbrellas like the rain, the yellow ones like the sun. When the weather turns, step lively!",
        "With 4 Power Moons for a lantern I could look all night. I'd share my barrels with you.",
    ],
    after: &[
        "What a light! And would you look at that. It was behind me the whole time. The barrels are yours!",
        "Red sky at night, sailor's delight. Red boat by day, well, it's in the way.",
    ],
    gives: "HarborThanks",
}, Person {
    stage: crate::train::STAGE,
    name: "Conductor",
    at: crate::train::KEEPER,
    wants: 4,
    thanks: 7,
    before: &[
        "Tickets, please! No? Nobody ever has one. That's how they all ended up on this train.",
        "Signal bridge ahead means heads down! The open wagons are nice and low. The roofs are not.",
        "We've been late since I can remember. 4 Power Moons would light the way to the next stop, if there is one.",
    ],
    after: &[
        "Light on the line! We're only a little late now. Please mind the luggage, it's yours to climb.",
        "Next stop: somewhere. Change here for elsewhere.",
    ],
    gives: "TrainThanks",
}, Person {
    stage: crate::board::STAGE,
    name: "Draftsman",
    at: crate::board::KEEPER,
    wants: 4,
    thanks: 7,
    before: &[
        "Careful, wet ideas! Nothing here is finished. The lines only hold where someone walks.",
        "There's an eraser on the loose up there. When it's stuck, give it a good pound. They wear down, you know.",
        "I'd love to add some color, but I'm all out. 4 Power Moons would do it.",
    ],
    after: &[
        "Yellow! I'd forgotten how nice yellow is.",
        "It's only a sketch, but it'll hold. Go on up!",
    ],
    gives: "BoardThanks",
}];

/// what's said now
#[derive(Debug, Clone, PartialEq)]
pub struct Words {
    /// nobody: it's the story, on a dark picture
    pub who: Option<&'static str>,
    pub text: String,
    /// how much of the words can be seen, and of the dark behind the story
    pub seen: f32,
    pub dark: f32,
    /// what can be answered, and which one is picked
    pub answers: Option<([&'static str; 3], usize)>,
}

#[derive(Default)]
pub struct Talk {
    /// the page of the story, and frames it's been there
    story: Option<(usize, u32)>,
    told: u8,
    tells: &'static [&'static str],
    pressed: bool,
    /// whom he's with, what they say of it and for how long
    with: Option<(usize, u32)>,
    /// which of the hat people he's with, and for how long
    folk: Option<(usize, u32)>,
    /// the kites and such: put away until they're given
    given: Vec<(u32, bool)>,
    age: u32,
    /// what they heard about a moon, and how many times somebody was met
    rumor: Option<String>,
    met: usize,
}

/// which of the hat people hears about moons: the first one he meets
const GOSSIP: usize = 0;
/// how they put it
const RUMORS: [&str; 5] = [
    "Word is there's a moon around here called\n\"{}\". That's all I've got!",
    "Ever heard of \"{}\"?\nIt's a moon. You didn't get that from me.",
    "Somebody whispered \"{}\" to me last night.\nIt sounded shiny.",
    "\"{}\"... now where did I hear that one?\nIt's out there somewhere!",
    "One moon here goes by \"{}\".\nLovely name. No idea where it is.",
];

/// the level's moons that were found, and whether they're enough for that one
fn enough(system: &System, person: &Person) -> (u16, bool) {
    let found = system.moons.bits();
    (found, (found & !(1 << person.thanks)).count_ones() >= person.wants)
}

impl Talk {
    /// after a saved state
    pub(crate) fn loaded(&mut self) {
        *self = Talk { told: 3, ..Default::default() };
    }

    /// the level waits
    pub(crate) fn holds(&self) -> bool {
        self.story.is_some_and(|(page, _)| page < self.tells.len())
    }

    /// the clock does
    pub(crate) fn waits(&self) -> bool {
        self.holds() || self.with.is_some()
    }

    pub fn words(&self) -> Option<Words> {
        if let Some((page, age)) = self.story {
            let Some(text) = self.tells.get(page) else {
                return Some(Words { who: None, text: String::new(), seen: 0.0, dark: 1.0 - age as f32 / CLEARS as f32, answers: None });
            };
            return Some(Words { who: None, text: text.to_string(), seen: (age as f32 / COMES as f32).min(1.0), dark: 1.0, answers: None });
        }
        if let Some((who, age)) = self.folk {
            let lines = FOLK[who];
            let seen = (age as f32 / 8.0).min((SAID - age % SAID) as f32 / 8.0).min(1.0);
            return Some(Words { who: Some(if who == GOSSIP && self.rumor.is_some() { "Moongazer" } else { "Bonneter" }), text: self.says(lines, age, who == GOSSIP), seen, dark: 0.0, answers: None });
        }
        let (person, age) = self.with?;
        let person = &PEOPLE[person];
        let lines = if self.given.iter().any(|given| given.1) { person.after } else { person.before };
        let seen = (age as f32 / 8.0).min((SAID - age % SAID) as f32 / 8.0).min(1.0);
        Some(Words { who: Some(person.name), text: self.says(lines, age, true), seen, dark: 0.0, answers: None })
    }

    /// their lines one after another, and the rumor at the end
    fn says(&self, lines: &[&str], age: u32, gossips: bool) -> String {
        let rumor = self.rumor.as_ref().filter(|_| gossips);
        let which = (age / SAID) as usize % (lines.len() + usize::from(rumor.is_some()));
        lines.get(which).map(|line| line.to_string()).or_else(|| rumor.cloned()).unwrap_or_default()
    }

    /// what someone he has just met heard: a name, and not a word more
    fn hears(&mut self, system: &System) {
        self.met += 1;
        self.rumor = system.odyssey.extras.rumors.then(|| match system.moons.unfound(self.met + system.moons.bits() as usize) {
            Some(name) => RUMORS[self.met % RUMORS.len()].replace("{}", name),
            None => "Rumors? I'm fresh out.\nYou found every last moon here!".to_string(),
        });
        log::debug!("talk: rumor {:?}", self.rumor);
    }

    /// what's pressed goes to the story while it's there
    pub(crate) fn input(&mut self, input: &mut crate::InputState) {
        if self.holds() {
            use crate::services::hid::PadState;
            self.pressed = input.buttons.intersects(PadState::A | PadState::B | PadState::START);
            *input = Default::default();
        }
    }

    fn file(system: &System, name: &str) -> Option<std::path::PathBuf> {
        Some(system.config.data_dir.as_ref()?.join(name))
    }

    /// once a frame, after the moons
    pub(crate) fn frame(&mut self, system: &mut System) {
        let stage = system.moons.stage().filter(|stage| [crate::newworld::STAGE, crate::marsh::STAGE, crate::orchard::STAGE, crate::reef::STAGE, crate::kiln::STAGE, crate::glacier::STAGE, crate::folds::STAGE, crate::board::STAGE, crate::canyon::STAGE, crate::library::STAGE, crate::marble::STAGE, crate::harbor::STAGE, crate::train::STAGE, crate::kingdom::CAP].contains(stage));
        let (Some(stage), Some((mario, _, _))) = (stage, crate::odyssey::player(system)) else {
            if self.age > 0 {
                *self = Talk { told: self.told, ..Default::default() };
            }
            return;
        };
        if system.claude.covers() {
            return;
        }
        self.age += 1;
        let (which, name, tells) = if stage == crate::kingdom::CAP { (2, "cap-story-2.txt", CAP) } else if [crate::canyon::STAGE, crate::library::STAGE, crate::marble::STAGE, crate::harbor::STAGE, crate::train::STAGE].contains(&stage) { (4, "lost-story.txt", LOST) } else { (1, "claude-story.txt", STORY) };
        self.tells = tells;
        if self.age == 1 && self.told & which == 0 {
            self.told |= which;
            let file = Self::file(system, name);
            if !file.as_ref().is_some_and(|file| file.exists()) {
                self.story = Some((0, 0));
                if let Some(Err(error)) = file.map(|file| std::fs::write(file, "the story was told\n")) {
                    log::warn!("talk: {error}");
                }
            }
        }
        for person in PEOPLE.iter().filter(|person| person.stage == stage) {
            let (_, enough) = enough(system, person);
            // the first looks around take a moment: the level is still coming
            if self.given.is_empty() && self.age % 20 == 1 && self.age < 600 {
                for actor in crate::pipes::actors(system) {
                    let name = system.memory.read32(actor + 0x10);
                    if system.memory.mapping_at(name).is_some() && system.memory.read_cstring(name, 24) == person.gives {
                        // given on an earlier visit: it's there from the start
                        if !enough {
                            crate::odyssey::put_away(system, actor);
                        }
                        self.given.push((actor, enough));
                    }
                }
            }
        }
        if let Some((page, age)) = &mut self.story {
            *age += 1;
            let over = *page >= self.tells.len();
            if over && *age >= CLEARS {
                self.story = None;
            } else if !over && (*age > STAYS || *age > COMES && std::mem::take(&mut self.pressed)) {
                (*page, *age) = (*page + 1, 0);
                log::debug!("talk: the story, page {}", *page + 1);
            }
            return;
        }
        let at: [f32; 3] = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(mario + k)));
        if stage == crate::kingdom::CAP {
            let far = |who: usize| (0..3).map(|k| (at[k] - crate::kingdom::FOLK[who].0[k]).powi(2)).sum::<f32>().sqrt();
            let nearest = (0..FOLK.len()).min_by(|&a, &b| far(a).total_cmp(&far(b))).filter(|&who| far(who) < NEAR);
            if let Some(who) = nearest.filter(|&who| self.folk.is_none_or(|folk| folk.0 != who)) {
                log::debug!("talk: with hat person {who}");
                self.hears(system);
            }
            self.folk = nearest.map(|who| (who, self.folk.filter(|folk| folk.0 == who).map_or(0, |folk| folk.1 + 1)));
        }
        for (which, person) in PEOPLE.iter().enumerate().filter(|(_, person)| person.stage == stage) {
            let (found, enough) = enough(system, person);
            let far = (0..3).map(|k| (at[k] - person.at[k]).powi(2)).sum::<f32>().sqrt();
            if far > NEAR * if self.with.is_some() { 1.25 } else { 1.0 } {
                self.with = None;
                continue;
            }
            match &mut self.with {
                Some((_, age)) => *age += 1,
                with => {
                    if enough {
                        for (actor, there) in self.given.iter_mut().filter(|given| !given.1) {
                            crate::odyssey::bring_back(system, *actor);
                            *there = true;
                            log::info!("talk: {} has {}", person.name, person.gives);
                        }
                    }
                    log::debug!("talk: with {}, {} moons", person.name, found.count_ones());
                    *with = Some((which, 0));
                    self.hears(system);
                }
            }
        }
    }
}
