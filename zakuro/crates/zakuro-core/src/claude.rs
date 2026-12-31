//! the Claude world in Super Mario 3D Land (European build): its own page on the level select. It shows the drawn levels as
//! little turning models and leads into them. Mario enters them through a course of the map, but what he does there isn't
//! that course's: the game's own record of what's finished is kept as it was, and the moons are written down elsewhere.
use crate::odyssey::pointer;
use crate::services::hid::PadState;
use crate::solid::{Piece, V};
use crate::outfit::OUTFITS;
use crate::{rooms, InputState, System};
use std::sync::{Arc, OnceLock};
use zakuro_cpu::Bus;

pub struct Place {
    pub name: &'static str,
    pub about: &'static str,
    /// none: it isn't drawn yet
    pub stage: Option<&'static str>,
    /// its sky from the top down, and its ground
    pub colors: [[u8; 3]; 3],
}

const fn place(name: &'static str, about: &'static str, stage: Option<&'static str>, colors: [[u8; 3]; 3]) -> Place {
    Place { name, about, stage, colors }
}

const SOON: &str = "This one is still being drawn.";
/// World 1 is the drawn one, World 2 are Odyssey's kingdoms, World 3 is the Lost and Found
pub const WORLDS: [std::ops::Range<usize>; 3] = [0..8, 8..9, 9..14];

/// the world a place is in
pub fn world(at: usize) -> usize {
    WORLDS.iter().position(|world| world.contains(&at)).unwrap_or(0)
}

/// the next world there is, forwards by 1 or backwards by 2, around the end
pub fn next(worlds: &[bool; 3], here: usize, step: usize) -> usize {
    (1..=3).map(|n| (here + n * step) % 3).find(|&at| worlds[at]).unwrap_or(here)
}

pub const PLACES: [Place; 14] = [
    place("Sundial Oasis", "Where a shadow tells the sand what to do", Some(crate::newworld::STAGE), [[92, 184, 168], [255, 219, 158], [250, 178, 107]]),
    place("Lantern Marsh", "Light the lamps and the light will carry you", Some(crate::marsh::STAGE), [[28, 22, 66], [98, 62, 128], [60, 82, 88]]),
    place("Clockwork Orchard", "Every switch gives the orchard a quarter turn", Some(crate::orchard::STAGE), [[238, 178, 96], [250, 226, 170], [178, 72, 52]]),
    place("Upside Reef", "One sea to splash in, and one to look up to", Some(crate::reef::STAGE), [[30, 120, 170], [150, 226, 220], [240, 132, 120]]),
    place("Kiln Town", "Light an oven and see what comes out", Some(crate::kiln::STAGE), [[120, 60, 58], [242, 160, 100], [172, 92, 66]]),
    place("Glass Glacier", "What runs can stand, and what stands can run", Some(crate::glacier::STAGE), [[60, 96, 150], [178, 240, 220], [214, 246, 244]]),
    place("Origami Heights", "Flat today, a staircase tomorrow", Some(crate::folds::STAGE), [[246, 170, 178], [255, 236, 214], [150, 190, 120]]),
    place("The Drawing Board", "Where you walk, the lines hold", Some(crate::board::STAGE), [[232, 232, 226], [252, 250, 244], [110, 150, 220]]),
    place("Cap Kingdom", "Hats as houses, hats as ships, and mist as far as you can see", Some(crate::kingdom::CAP), [[26, 28, 46], [122, 129, 152], [138, 145, 166]]),
    place("Umbrella Harbor", "Red for the rain, yellow for the sun", Some(crate::harbor::STAGE), [[130, 158, 196], [246, 220, 204], [70, 146, 166]]),
    place("Button Canyon", "Pound a button and see what comes undone", Some(crate::canyon::STAGE), [[112, 72, 104], [250, 206, 156], [214, 150, 112]]),
    place("Library of Loose Pages", "Quiet, please. The shelves are easily moved", Some(crate::library::STAGE), [[44, 40, 76], [206, 148, 104], [92, 66, 92]]),
    place("Marble Works", "Somebody has lost all of their marbles", Some(crate::marble::STAGE), [[70, 128, 134], [250, 234, 190], [92, 158, 152]]),
    place("The Night Train", "Always on its way, never on time", Some(crate::train::STAGE), [[20, 22, 54], [112, 84, 126], [48, 54, 92]]),
];

/// from the game's own things to its save as it is in memory: all three files
const GAME: u32 = 0x0042_F264;
const SAVE: ([u32; 2], u32, usize) = ([0xC, 0x30], 0x1EC, 0x4800);
/// how long it's watched on the map afterwards: the game writes its save there
const AFTER: u32 = 900;
/// frames the way in stays covered once the level's things are there: the game shows its own card then
const COVERED: u32 = 110;
/// the picture's side
pub const SIDE: usize = 224;

/// what the page shows
#[derive(Debug, Clone, PartialEq)]
pub enum Page {
    /// only the worlds' tabs
    Tab { worlds: [bool; 3] },
    /// the level picked, where that is between the places right now, frames it's been open, moons found there and all of them
    Open { picked: usize, slide: f32, age: u32, moons: (u32, usize), medals: u8, coins: u32, picture: Option<Arc<Vec<u8>>>, worlds: [bool; 3] },
    /// the Toad House: the outfit picked, where that is between them right now, frames it's been open, the ones he has (a bit
    /// each), the one he has on, what Toad says
    Shop { picked: usize, slide: f32, age: u32, coins: u32, has: u64, wearing: usize, says: &'static str, pictures: Vec<(usize, Arc<Vec<u8>>)> },
    /// on the way in: how much still covers the picture
    Going { picked: usize, seen: f32 },
}

#[derive(Default)]
pub struct Claude {
    /// Odyssey's files are there, and w/ them its outfits
    odyssey: bool,
    pictures: Pictures,
    pub enabled: bool,
    /// which of the worlds there are
    pub worlds: [bool; 3],
    /// the third one is wanted. It's only there with Odyssey's moves and Cappy: its levels need them
    pub lost: bool,
    on_map: bool,
    open: bool,
    /// the Toad House is, w/ the outfit picked there
    shop: Option<usize>,
    says: &'static str,
    picked: usize,
    slide: f32,
    age: u32,
    was: PadState,
    /// frames since a level was picked, and since Mario is in it
    going: Option<(u32, u32)>,
    /// the game's save as it was, and frames on the map since
    kept: Option<(Vec<u8>, bool, u32)>,
    book: Book,
    /// the coins he has in all are shown, and a try costs ten of them instead of a life
    pub purse: bool,
    /// Odyssey's songs in our levels instead of their own
    pub odyssey_music: bool,
    playing: crate::tunes::Playing,
    lives: Option<u32>,
    /// what was taken last, and frames since
    paid: Option<(u32, u32)>,
}

type Painted = Arc<std::sync::Mutex<Vec<(usize, Arc<Vec<u8>>)>>>;

/// what Odyssey's outfits look like on the rail, painted one by one while the shop is open for the first time
#[derive(Default)]
struct Pictures {
    all: Painted,
    begun: bool,
}

impl Pictures {
    fn begin(&mut self, folder: std::path::PathBuf, picked: usize) {
        if std::mem::replace(&mut self.begun, true) {
            return;
        }
        let all = self.all.clone();
        let mut order: Vec<usize> = (crate::outfit::OWN..OUTFITS.len()).collect();
        order.sort_by_key(|at| at.abs_diff(picked));
        let work = std::thread::Builder::new().name("outfits".into()).stack_size(1 << 20).spawn(move || {
            for at in order {
                if let Some(suit) = crate::dress::Suit::open(&folder, OUTFITS[at].file) {
                    let picture = Arc::new(suit.portrait(OUTFITS[at].file));
                    if let Ok(mut all) = all.lock() {
                        all.push((at, picture));
                    }
                }
            }
        });
        if let Err(error) = work {
            log::warn!("outfits: no pictures of them, {error}");
        }
    }

    fn near(&self, picked: usize) -> Vec<(usize, Arc<Vec<u8>>)> {
        self.all.lock().map(|all| all.iter().filter(|(at, _)| at.abs_diff(picked) < 5).cloned().collect()).unwrap_or_default()
    }
}

/// what a try costs
const COST: u32 = 10;

/// what's written down by the program itself: the coins Mario ever brought home and still has, and each drawn level's Star Medals
#[derive(Debug, Clone, Default, PartialEq)]
struct Book {
    read: bool,
    changed: bool,
    coins: u32,
    medals: [u8; PLACES.len()],
    /// the outfits he bought, a bit each, and the one he has on
    has: u64,
    wearing: usize,
    /// the game's own counter a frame ago
    was: Option<u32>,
}

impl Book {
    fn from_text(text: &str) -> Book {
        let mut book = Book { read: true, ..Default::default() };
        for (name, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let (name, value) = (name.trim(), value.trim());
            if name == "coins" {
                book.coins = value.parse().unwrap_or(0);
            } else if name == "outfits" {
                book.has = value.parse().unwrap_or(0);
            } else if name == "wearing" {
                book.wearing = value.parse::<usize>().unwrap_or(0).min(OUTFITS.len() - 1);
            } else if let Some(at) = PLACES.iter().position(|place| place.name == name) {
                book.medals[at] = value.parse::<u8>().unwrap_or(0) & 7;
            }
        }
        book
    }

    fn text(&self) -> String {
        let medals = PLACES.iter().zip(self.medals).filter(|(_, bits)| *bits > 0).map(|(place, bits)| format!("{} = {bits}\n", place.name));
        format!("coins = {}\noutfits = {}\nwearing = {}\n{}", self.coins, self.has, self.wearing, medals.collect::<String>())
    }

    /// puts an outfit on, and buys it first if it isn't his. What Toad says to it
    fn take(&mut self, at: usize) -> &'static str {
        if (self.has | 1) >> at & 1 == 1 {
            self.changed |= self.wearing != at;
            self.wearing = at;
            return "Looking sharp!";
        }
        if self.coins < OUTFITS[at].price {
            return "Oh! Not enough coins for that one yet.";
        }
        self.coins -= OUTFITS[at].price;
        (self.has, self.wearing, self.changed) = (self.has | 1u64 << at, at, true);
        "Thank you! It's all yours. Wear it well!"
    }

    /// the counter goes back to 0 at a hundred, and to nothing between levels
    fn count(&mut self, now: Option<u32>) {
        if let (Some(was), Some(now)) = (self.was, now) {
            let more = if now >= was { now - was } else if was > 80 && now < 20 { now + 100 - was } else { 0 };
            if more > 0 {
                self.coins = (self.coins + more).min(9999);
                self.changed = true;
            }
        }
        self.was = now;
    }
}

fn save(system: &mut System) -> Option<u32> {
    let object = SAVE.0.iter().try_fold(GAME, |at, next| pointer(system, at).map(|at| at + next)).and_then(|at| pointer(system, at))?;
    let at = object + SAVE.1;
    (system.memory.mapping_at(at).is_some() && system.memory.mapping_at(at + SAVE.2 as u32).is_some()).then_some(at)
}

impl Claude {
    pub(crate) fn loaded(&mut self) {
        let book = Book { was: None, ..std::mem::take(&mut self.book) };
        let playing = std::mem::take(&mut self.playing);
        *self = Claude { playing, enabled: self.enabled, worlds: self.worlds, lost: self.lost, purse: self.purse, odyssey_music: self.odyssey_music, picked: self.picked, book, ..Default::default() };
    }

    /// the coins he has in all, what a try just cost, and frames since
    pub fn coins(&self) -> Option<(u32, Option<(u32, u32)>)> {
        self.purse.then_some((self.book.coins, self.paid))
    }

    /// a life gone comes back, and the coins pay for it
    fn pay(&mut self, system: &mut System) {
        self.paid = self.paid.map(|(cost, age)| (cost, age + 1)).filter(|(_, age)| *age < 240);
        if !self.purse || !crate::odyssey::fits(system) {
            self.lives = None;
            return;
        }
        let Some(at) = crate::backstage::lives(system) else { return };
        let word = system.memory.read32(at & !3);
        let shift = 8 * (at & 2);
        let now = word >> shift & 0xFFFF;
        match self.lives {
            Some(was) if now + 1 == was => {
                system.memory.write32(at & !3, word & !(0xFFFF << shift) | was << shift);
                let cost = COST.min(self.book.coins);
                self.book.coins -= cost;
                self.book.changed = true;
                self.paid = Some((cost, 0));
                log::info!("claude: a try cost {cost} coins, {} left", self.book.coins);
            }
            _ => self.lives = Some(now),
        }
    }

    /// nothing of the level can be seen yet
    pub(crate) fn covers(&self) -> bool {
        self.going.is_some_and(|(_, inside)| inside < COVERED)
    }

    pub fn page(&self, system: &System) -> Option<Page> {
        if let Some((_, inside)) = self.going {
            return Some(Page::Going { picked: self.picked, seen: 1.0 - (inside as f32 - COVERED as f32).clamp(0.0, 24.0) / 24.0 });
        }
        if !self.enabled || !self.on_map || system.odyssey.real.is_none() {
            return None;
        }
        if !self.open {
            return Some(Page::Tab { worlds: self.worlds });
        }
        if let Some(picked) = self.shop {
            return Some(Page::Shop { picked, slide: self.slide, age: self.age, coins: self.book.coins, has: self.book.has | 1, wearing: self.book.wearing, says: self.says, pictures: self.pictures.near(picked) });
        }
        let place = &PLACES[self.picked];
        let moons = place.stage.map_or((0, 0), |stage| system.moons.of(stage));
        let picture = place.stage.map(|_| Arc::new(picture(model(system, self.picked), self.age as f32 * 0.012)));
        Some(Page::Open { picked: self.picked, slide: self.slide, age: self.age, moons, medals: self.book.medals[self.picked], coins: self.book.coins, picture, worlds: self.worlds })
    }

    /// buttons and touches are the page's while it's open
    pub(crate) fn input(&mut self, input: &mut InputState) {
        let pressed = input.buttons - self.was;
        self.was = input.buttons;
        if let Some((age, inside)) = self.going {
            // it goes in by itself: on the course he stands on, or else the next one
            *input = Default::default();
            if self.on_map && inside == 0 && age > 12 {
                let (round, step) = (age / 100, age % 100);
                if round % 2 == 1 && step < 24 {
                    input.buttons = PadState::RIGHT | PadState::CIRCLE_RIGHT;
                    input.circle_x = 1.0;
                }
                if (60..66).contains(&step) {
                    input.buttons = PadState::A;
                }
            }
            return;
        }
        if !self.enabled || !self.on_map {
            self.open = false;
            return;
        }
        if !self.open {
            if pressed.contains(PadState::X) {
                if !self.worlds[world(self.picked)] {
                    self.picked = WORLDS[next(&self.worlds, world(self.picked), 1)].start;
                }
                (self.open, self.shop, self.age, self.slide) = (true, None, 0, self.picked as f32);
                *input = Default::default();
            }
            return;
        }
        *input = Default::default();
        let step = i32::from(pressed.intersects(PadState::RIGHT | PadState::CIRCLE_RIGHT)) - i32::from(pressed.intersects(PadState::LEFT | PadState::CIRCLE_LEFT));
        if let Some(at) = self.shop {
            // L and R go along five at a time
            let far = i32::from(pressed.intersects(PadState::R | PadState::ZR)) - i32::from(pressed.intersects(PadState::L | PadState::ZL));
            let step = step + far * 5;
            let at = (at as i32 + step).clamp(0, if self.odyssey { OUTFITS.len() } else { crate::outfit::OWN } as i32 - 1) as usize;
            self.shop = Some(at);
            if step != 0 {
                self.says = "";
            }
            if pressed.intersects(PadState::B | PadState::Y) {
                (self.shop, self.slide) = (None, self.picked as f32);
            } else if pressed.contains(PadState::A) {
                self.says = self.book.take(at);
            }
            return;
        }
        if pressed.contains(PadState::Y) {
            (self.shop, self.slide, self.says) = (Some(self.book.wearing), self.book.wearing as f32, "Welcome! Everything here fits Mario.");
            return;
        }
        let here = world(self.picked);
        let other = next(&self.worlds, here, if pressed.intersects(PadState::L | PadState::ZL) { 2 } else { 1 });
        if pressed.intersects(PadState::L | PadState::R | PadState::ZL | PadState::ZR) && other != here {
            self.picked = WORLDS[other].start;
            self.slide = self.picked as f32;
            return;
        }
        let own = &WORLDS[here];
        self.picked = (self.picked as i32 + step).clamp(own.start as i32, own.end as i32 - 1) as usize;
        if pressed.contains(PadState::B) || pressed.contains(PadState::X) && self.age > 10 {
            self.open = false;
        } else if pressed.contains(PadState::A) && self.age > 10 && PLACES[self.picked].stage.is_some() {
            self.going = Some((0, 0));
        }
    }

    fn write_down(&mut self, system: &mut System, inside: bool) {
        let file = system.config.data_dir.as_ref().map(|dir| dir.join("claude-world.txt"));
        if !self.book.read {
            self.book = Book::from_text(&file.as_ref().and_then(|file| std::fs::read_to_string(file).ok()).unwrap_or_default());
        }
        let coins = [0xC, 0x34].iter().try_fold(GAME, |at, next| pointer(system, at).map(|at| at + next)).and_then(|at| pointer(system, at)).filter(|_| inside && (self.enabled || self.purse));
        let now = coins.map(|at| system.memory.read32(at)).filter(|&coins| coins < 100);
        self.book.count(now);
        self.odyssey = system.odyssey.folder().is_some();
        if let (Some(picked), Some(folder)) = (self.shop, system.odyssey.folder()) {
            self.pictures.begin(folder, picked);
        }
        system.wardrobe.wearing = if self.enabled && (self.odyssey || self.book.wearing < crate::outfit::OWN) { self.book.wearing } else { 0 };
        let place = system.moons.stage().and_then(|stage| PLACES.iter().position(|place| place.stage == Some(stage)));
        if let (Some(place), Some(count), true) = (place, system.medals.count(), inside) {
            let bits = count.found.iter().enumerate().map(|(i, &found)| u8::from(found) << i).sum::<u8>();
            if bits & !self.book.medals[place] != 0 {
                self.book.medals[place] |= bits;
                self.book.changed = true;
            }
        }
        // not at every coin: when he leaves, or now and then
        if self.book.changed && (!inside || self.age % 600 == 0) {
            self.book.changed = false;
            if let Some(Err(error)) = file.map(|file| std::fs::write(file, self.book.text())) {
                log::warn!("claude: {error}");
            }
        }
    }

    /// once a frame
    pub(crate) fn frame(&mut self, system: &mut System, on_map: bool) {
        self.worlds[2] = self.lost && system.odyssey.enabled && system.odyssey.extras.cappy;
        self.on_map = on_map;
        self.age += 1;
        self.slide += (self.shop.unwrap_or(self.picked) as f32 - self.slide) * 0.22;
        let inside = !on_map && crate::odyssey::player(system).is_some();
        if let Some((age, in_it)) = &mut self.going {
            *age += 1;
            // the game's own card is there till the level's things are
            let there = inside && system.moons.stage().is_some_and(|stage| PLACES[self.picked].stage == Some(stage));
            *in_it += u32::from(there);
            if *age == 1 {
                let Some(stage) = PLACES[self.picked].stage else { return };
                self.playing.enter(system, stage, self.odyssey_music);
                self.kept = save(system).map(|at| {
                    let mut bytes = vec![0; SAVE.2];
                    system.memory.read_bytes(at, &mut bytes);
                    (bytes, false, 0)
                });
                // a saved state from before the kingdoms were on has the game in less memory than one takes
                let small = world(self.picked) == 1 && system.memory.phys.region_size(crate::memory::MemoryRegion::Application) < crate::kingdom::MEMORY;
                let led = if small {
                    Err("this game was started without the kingdoms".to_owned())
                } else if self.kept.is_none() { Err("the save wasn't found".to_owned()) } else { rooms::lead(system, stage, 1) };
                if let Err(error) = led {
                    log::warn!("claude: {stage}: {error}");
                    (self.going, self.kept) = (None, None);
                    return;
                }
                log::info!("claude: to {}", PLACES[self.picked].name);
            } else if *in_it > COVERED + 24 {
                (self.going, self.open) = (None, false);
            } else if *age > 1200 && *in_it == 0 && on_map {
                // nothing on this map can be entered
                log::warn!("claude: no course to go through");
                rooms::give_back(system);
                (self.going, self.kept) = (None, None);
            }
        }
        let want = if system.board.fights() {
            Some(crate::tunes::More::Boss)
        } else {
            (self.open && on_map && self.going.is_none()).then_some(crate::tunes::More::Map)
        };
        self.playing.frame(system, want, self.odyssey_music);
        self.write_down(system, inside);
        self.pay(system);
        if let Some((bytes, been, after)) = &mut self.kept {
            *been |= inside;
            *after = if *been && on_map { *after + 1 } else { *after };
            if let Some(at) = save(system) {
                system.memory.write_bytes(at, bytes);
            }
            if *after > AFTER {
                log::info!("claude: the game's own save is its own again");
                self.kept = None;
            }
        }
    }
}

/// a world's place as a model: the kingdom's was written down when it was made
fn model(system: &System, picked: usize) -> &'static [([V; 3], V)] {
    static KINGDOM: OnceLock<Vec<([V; 3], V)>> = OnceLock::new();
    if PLACES[picked].stage == Some(crate::marsh::STAGE) {
        return marsh();
    }
    if PLACES[picked].stage == Some(crate::marble::STAGE) {
        return marble();
    }
    if PLACES[picked].stage == Some(crate::harbor::STAGE) {
        return harbor();
    }
    if PLACES[picked].stage == Some(crate::train::STAGE) {
        return train();
    }
    if PLACES[picked].stage == Some(crate::library::STAGE) {
        return library();
    }
    if PLACES[picked].stage == Some(crate::canyon::STAGE) {
        return canyon();
    }
    if PLACES[picked].stage == Some(crate::board::STAGE) {
        return board();
    }
    if PLACES[picked].stage == Some(crate::folds::STAGE) {
        return folds();
    }
    if PLACES[picked].stage == Some(crate::glacier::STAGE) {
        return glacier();
    }
    if PLACES[picked].stage == Some(crate::kiln::STAGE) {
        return kiln();
    }
    if PLACES[picked].stage == Some(crate::reef::STAGE) {
        return reef();
    }
    if PLACES[picked].stage == Some(crate::orchard::STAGE) {
        return orchard();
    }
    if world(picked) == 0 {
        return oasis();
    }
    KINGDOM.get_or_init(|| system.config.data_dir.as_ref().map(|dir| crate::kingdom::model(dir)).unwrap_or_default())
}

/// the oasis as a model on a plate: corners in halves of its width, and a color
fn oasis() -> &'static Vec<([V; 3], V)> {
    static MODEL: OnceLock<Vec<([V; 3], V)>> = OnceLock::new();
    MODEL.get_or_init(|| plated(crate::newworld::shapes(), 5400.0, &["ClaudeSky", "ClaudeShadeB", "ClaudeShadeC", "ClaudeHall"], [[0.52, 0.30, 0.36], [0.90, 0.58, 0.42], [0.93, 0.62, 0.42]]))
}

/// and the marsh, with all its lamps lit
fn marsh() -> &'static Vec<([V; 3], V)> {
    static MODEL: OnceLock<Vec<([V; 3], V)>> = OnceLock::new();
    MODEL.get_or_init(|| plated(crate::marsh::own().into_iter().map(|one| (one.name, one.piece)).collect(), 5400.0, &["MarshSky", "MarshFloats"], [[0.20, 0.14, 0.34], [0.36, 0.28, 0.60], [0.30, 0.24, 0.56]]))
}

/// the sheets, the squares of the last fight and an eraser on them
fn board() -> &'static Vec<([V; 3], V)> {
    static MODEL: OnceLock<Vec<([V; 3], V)>> = OnceLock::new();
    MODEL.get_or_init(|| {
        let own: Vec<_> = crate::board::own().into_iter().map(|one| (one.name, one.piece)).collect();
        let mut pieces: Vec<(&'static str, Piece)> = Vec::new();
        for put in crate::board::level().things {
            if let Some((name, piece)) = own.iter().find(|(name, _)| *name == put.name) {
                let mut there = Piece::default();
                there.join(piece, 0.0, put.at);
                pieces.push((name, there));
            }
        }
        plated(pieces, 5000.0, &["BoardSky", "BoardLines", "BoardDots", "BoardThanks", "BoardEraserB", "BoardEraserC"], [[0.42, 0.56, 0.88], [0.62, 0.74, 0.97], [0.80, 0.87, 1.0]])
    })
}

/// the paper islands above a pink cloud, all of their stairs unfolded
fn folds() -> &'static Vec<([V; 3], V)> {
    static MODEL: OnceLock<Vec<([V; 3], V)>> = OnceLock::new();
    MODEL.get_or_init(|| plated(crate::folds::own().into_iter().map(|one| (one.name, one.piece)).collect(), 5000.0, &["FoldsSky", "FoldsBirds"], [[0.80, 0.52, 0.62], [0.98, 0.76, 0.78], [1.0, 0.88, 0.86]]))
}

/// the glacier, its fall frozen
fn glacier() -> &'static Vec<([V; 3], V)> {
    static MODEL: OnceLock<Vec<([V; 3], V)>> = OnceLock::new();
    MODEL.get_or_init(|| plated(crate::glacier::own().into_iter().map(|one| (one.name, one.piece)).collect(), 5800.0, &["GlacierSky", "GlacierDiscs", "GlacierRuns", "GlacierPane"], [[0.10, 0.18, 0.34], [0.20, 0.40, 0.52], [0.18, 0.36, 0.50]]))
}

/// the works, w/ its marbles
fn marble() -> &'static Vec<([V; 3], V)> {
    static MODEL: OnceLock<Vec<([V; 3], V)>> = OnceLock::new();
    MODEL.get_or_init(|| {
        let own: Vec<_> = crate::marble::own().into_iter().map(|one| (one.name, one.piece)).collect();
        let mut pieces = Vec::new();
        for put in crate::marble::level().things {
            let Some((name, piece)) = own.iter().find(|one| one.0 == put.name && one.0 != "MarbleGiant") else { continue };
            let mut there = crate::solid::Piece::default();
            there.join(piece, 0.0, put.at);
            there.seen.iter_mut().flatten().for_each(|corner| corner.at = [corner.at[0], corner.at[1].max(-500.0), corner.at[2] + 2200.0]);
            pieces.push((*name, there));
        }
        plated(pieces, 7400.0, &["MarbleSky", "MarbleThanks"], [[0.20, 0.34, 0.38], [0.30, 0.54, 0.54], [0.44, 0.68, 0.64]])
    })
}

/// the harbor, in the rain and in the sun
fn harbor() -> &'static Vec<([V; 3], V)> {
    static MODEL: OnceLock<Vec<([V; 3], V)>> = OnceLock::new();
    MODEL.get_or_init(|| {
        let own: Vec<_> = crate::harbor::own().into_iter().map(|one| (one.name, one.piece)).collect();
        let mut pieces = Vec::new();
        for put in crate::harbor::level().things {
            let Some((name, piece)) = own.iter().find(|one| one.0 == put.name && !["HarborRainShut", "HarborSunShut", "HarborRain", "HarborWater"].contains(&one.0)) else { continue };
            let mut there = crate::solid::Piece::default();
            there.join(piece, 0.0, put.at);
            there.seen.iter_mut().flatten().for_each(|corner| corner.at = [corner.at[0], corner.at[1].max(-130.0), corner.at[2] + 600.0]);
            pieces.push((*name, there));
        }
        plated(pieces, 6400.0, &["HarborSky", "HarborThanks"], [[0.12, 0.34, 0.44], [0.20, 0.52, 0.62], [0.30, 0.62, 0.70]])
    })
}

/// the train, without the night around it
fn train() -> &'static Vec<([V; 3], V)> {
    static MODEL: OnceLock<Vec<([V; 3], V)>> = OnceLock::new();
    MODEL.get_or_init(|| {
        let own: Vec<_> = crate::train::own().into_iter().map(|one| (one.name, one.piece)).collect();
        let mut pieces = Vec::new();
        for put in crate::train::level().things {
            let Some((name, piece)) = own.iter().find(|one| one.0 == put.name && one.0 == "TrainWagons") else { continue };
            let mut there = crate::solid::Piece::default();
            there.join(piece, 0.0, put.at);
            // the rails and the ground go on far past the plate
            there.seen.retain(|three| three.iter().all(|corner| corner.at[2].abs() < 6000.0 && corner.at[0].abs() < 2000.0));
            there.seen.iter_mut().flatten().for_each(|corner| corner.at = [corner.at[0], corner.at[1].max(-500.0), corner.at[2] + 700.0]);
            pieces.push((*name, there));
        }
        plated(pieces, 6200.0, &["TrainSky", "TrainThanks"], [[0.10, 0.11, 0.22], [0.18, 0.20, 0.36], [0.24, 0.27, 0.46]])
    })
}

/// the library, every page in its place
fn library() -> &'static Vec<([V; 3], V)> {
    static MODEL: OnceLock<Vec<([V; 3], V)>> = OnceLock::new();
    MODEL.get_or_init(|| {
        let own: Vec<_> = crate::library::own().into_iter().map(|one| (one.name, one.piece)).collect();
        let mut pieces = Vec::new();
        for put in crate::library::level().things {
            let Some((name, piece)) = own.iter().find(|one| one.0 == put.name && one.0 != "LibraryStands") else { continue };
            let mut there = crate::solid::Piece::default();
            there.join(piece, 0.0, put.at);
            there.seen.iter_mut().flatten().for_each(|corner| corner.at = [corner.at[0], corner.at[1].max(-500.0), corner.at[2] + 1500.0]);
            pieces.push((*name, there));
        }
        plated(pieces, 6400.0, &["LibrarySky", "LibraryThanks"], [[0.16, 0.14, 0.28], [0.40, 0.28, 0.36], [0.52, 0.36, 0.40]])
    })
}

/// the canyon, with all of its colors
fn canyon() -> &'static Vec<([V; 3], V)> {
    static MODEL: OnceLock<Vec<([V; 3], V)>> = OnceLock::new();
    MODEL.get_or_init(|| {
        let mut pieces: Vec<_> = crate::canyon::own().into_iter().map(|one| (one.name, one.piece)).collect();
        for (_, piece) in &mut pieces {
            // its bottom isn't on the plate, and its middle is
            piece.seen.retain(|three| three.iter().any(|corner| corner.at[1] > -2299.0));
            piece.seen.iter_mut().flatten().for_each(|corner| corner.at = [corner.at[0], corner.at[1].max(-500.0), corner.at[2] + 1600.0]);
        }
        plated(pieces, 6400.0, &["CanyonSky", "CanyonThanks"], [[0.44, 0.28, 0.40], [0.84, 0.58, 0.44], [0.90, 0.68, 0.52]])
    })
}

/// the town, with everything baked
fn kiln() -> &'static Vec<([V; 3], V)> {
    static MODEL: OnceLock<Vec<([V; 3], V)>> = OnceLock::new();
    MODEL.get_or_init(|| plated(crate::kiln::own().into_iter().map(|one| (one.name, one.piece)).collect(), 5100.0, &["KilnSky", "KilnBowls"], [[0.34, 0.18, 0.20], [0.62, 0.30, 0.26], [0.70, 0.40, 0.32]]))
}

/// the reef, both of its seas
fn reef() -> &'static Vec<([V; 3], V)> {
    static MODEL: OnceLock<Vec<([V; 3], V)>> = OnceLock::new();
    MODEL.get_or_init(|| plated(crate::reef::own().into_iter().map(|one| (one.name, one.piece)).collect(), 5000.0, &["ReefSky", "ReefShells"], [[0.62, 0.44, 0.50], [1.0, 0.82, 0.72], [0.24, 0.64, 0.70]]))
}

/// the orchard hangs in the air: its plate is a small one, far below
fn orchard() -> &'static Vec<([V; 3], V)> {
    static MODEL: OnceLock<Vec<([V; 3], V)>> = OnceLock::new();
    MODEL.get_or_init(|| {
        let mut model = plated(crate::orchard::own().into_iter().map(|one| (one.name, one.piece)).collect(), 4700.0, &["OrchardSky", "OrchardLeaves", "OrchardRowB", "OrchardRowC"], [[0.0; 3]; 3]);
        // without the plate: it's what was added last
        model.truncate(model.len() - 40 * 3);
        model
    })
}

/// a level's pieces, but for some, on a round plate: its color at the bottom, at the rim and on top
fn plated(pieces: Vec<(&'static str, Piece)>, wide: f32, without: &[&str], [low, rim, top]: [V; 3]) -> Vec<([V; 3], V)> {
    let mut model = Vec::new();
    let mut add = |piece: &Piece, all: bool| {
        for three in &piece.seen {
            if !all && three.iter().any(|corner| corner.at[0].hypot(corner.at[2]) > wide) {
                continue;
            }
            let tint = [0, 1, 2].map(|k| three.iter().map(|corner| corner.tint[k]).sum::<f32>() / 3.0);
            let up = [0, 1, 2].map(|k| three.iter().map(|corner| corner.up[k]).sum::<f32>() / 3.0);
            let light = 0.74 + 0.30 * (up[0] * 0.45 + up[1] * 0.75 + up[2] * 0.48).max(0.0);
            model.push((three.map(|corner| corner.at.map(|v| v / wide)), tint.map(|v| v * light)));
        }
    };
    for (_, piece) in pieces.iter().filter(|(name, _)| !without.contains(name)) {
        add(piece, false);
    }
    let mut plate = Piece::default();
    plate.ring([0.0, -900.0, 0.0], wide * 0.86, [0.0, -60.0, 0.0], wide, 40, 900.0, [low, rim], false);
    plate.lid([0.0, -61.0, 0.0], wide, 40, 900.0, top, false);
    add(&plate, true);
    model
}

/// that model, turned so far, as RGBA
fn picture(model: &[([V; 3], V)], turn: f32) -> Vec<u8> {
    let mut picture = vec![0u8; SIDE * SIDE * 4];
    let mut near = vec![f32::MIN; SIDE * SIDE];
    let ((s, c), (tilt, flat)) = (turn.sin_cos(), 0.46f32.sin_cos());
    for (three, color) in model {
        let at = three.map(|[x, y, z]| {
            let (x, z) = (x * c + z * s, z * c - x * s);
            let (y, z) = ((y * 1.35 - 0.08) * flat - z * tilt, z * flat + y * tilt);
            let far = 3.6 / (3.6 - z);
            [SIDE as f32 * (0.5 + x * far * 0.42), SIDE as f32 * (0.5 - y * far * 0.42), z]
        });
        let [a, b, d] = at;
        let area = (b[0] - a[0]) * (d[1] - a[1]) - (d[0] - a[0]) * (b[1] - a[1]);
        if area >= 0.0 {
            continue;
        }
        let ends = |k: usize| (at.iter().map(|p| p[k]).fold(f32::MAX, f32::min).max(0.0) as usize, (at.iter().map(|p| p[k]).fold(f32::MIN, f32::max).max(0.0) as usize + 1).min(SIDE));
        let ((left, right), (top, bottom)) = (ends(0), ends(1));
        for y in top..bottom {
            for x in left..right {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let v = ((px - a[0]) * (d[1] - a[1]) - (d[0] - a[0]) * (py - a[1])) / area;
                let w = ((b[0] - a[0]) * (py - a[1]) - (px - a[0]) * (b[1] - a[1])) / area;
                if v < 0.0 || w < 0.0 || v + w > 1.0 {
                    continue;
                }
                let deep = a[2] + (b[2] - a[2]) * v + (d[2] - a[2]) * w;
                let i = y * SIDE + x;
                if deep > near[i] {
                    near[i] = deep;
                    for k in 0..3 {
                        picture[i * 4 + k] = (color[k].clamp(0.0, 1.0) * 255.0) as u8;
                    }
                    picture[i * 4 + 3] = 255;
                }
            }
        }
    }
    picture
}

#[cfg(test)]
mod tests {
    #[test]
    fn coins_are_counted_past_a_hundred() {
        let mut book = super::Book::from_text("coins = 5\nSundial Oasis = 3\n");
        for now in [Some(98), Some(99), Some(1), None, Some(40), Some(41)] {
            book.count(now);
        }
        assert_eq!((book.coins, book.medals[0]), (9, 3));
        assert_eq!(super::Book::from_text(&book.text()).coins, 9);
    }

    #[test]
    fn an_outfit_is_paid_for_once() {
        let mut book = super::Book::from_text("coins = 60\n");
        book.take(1);
        assert_eq!((book.coins, book.wearing), (10, 1));
        book.take(2);
        book.take(0);
        book.take(1);
        assert_eq!((book.coins, book.wearing, super::Book::from_text(&book.text()).has), (10, 1, 2));
    }

    #[test]
    fn the_model_fills_its_picture() {
        let picture = [super::oasis(), super::marsh(), super::orchard(), super::reef(), super::kiln(), super::glacier(), super::folds(), super::board(), super::canyon(), super::library(), super::marble(), super::harbor(), super::train()].map(|model| super::picture(model, 0.4));
        for picture in &picture {
            let there = picture.chunks(4).filter(|p| p[3] > 0).count();
            // the orchard is islands in the air, with sky between them
            assert!(there > super::SIDE * super::SIDE / 9, "{there}");
        }
        let picture = picture.concat();
        if let Some(to) = std::env::var_os("ZAKURO_MODEL_PPM") {
            let mut out = format!("P6 {0} {1} 255\n", super::SIDE, super::SIDE * 8).into_bytes();
            out.extend(picture.chunks(4).flat_map(|p| [p[0], p[1], p[2]]));
            std::fs::write(to, out).unwrap();
        }
    }
}
