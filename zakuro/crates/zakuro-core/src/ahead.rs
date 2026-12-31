//! the picture without the wait: a title that thinks every other refresh sets off its drawing when the refresh after next begins and
//! shows it another refresh later, on the console the GPU needs that long. ours is done at once, so for a title known to take it:
//! the drawing of the refresh to come runs at the end of the one before, and the title's main thread stands still after it
//! (its next step still gets the newest buttons), and a finished picture goes up at once.
//! up to three refreshes less between a button and what it does, the title's own steps stay the same to the bit

use crate::{System, CYCLES_PER_FRAME};

/// a finished picture's place in memory, and how the screen reads it
#[derive(Clone, Copy)]
struct Shown {
    screen: u32,
    left: u32,
    right: u32,
    stride: u32,
    format: u32,
}

#[derive(Default)]
pub struct Ahead {
    pub on: bool,
    /// thinking and drawing in one refresh however long they take, for tests that must go the same way every time
    pub always: bool,
    /// how long the title's last thinking took, and the longest both took lately in ms
    pub thinks: std::time::Duration,
    most: Option<f32>,
    /// the coming refresh ran already
    pub rest: bool,
    /// running the refresh to come
    early: bool,
    /// the refresh the title last set off drawing in
    drew: u64,
    /// pictures finished in the last set and in this one
    copies: (u32, u32),
    /// this set began early
    begun: bool,
    /// the places the title shows pictures from, and which picture is in each
    places: Vec<(Shown, u64)>,
    pictures: u64,
    /// the picture each screen shows, and in which of its two slots
    up: [u64; 2],
    slot: [u32; 2],
    /// how often it worked and how often the title did something else
    pub count: (u64, u64),
}

/// a refresh is 16.7 ms, showing the picture and all else has to fit in as well
const ROOM: f32 = 11.0;

impl Ahead {
    /// do thinking and drawing fit into one refresh
    pub fn both(&self) -> bool {
        self.always || self.most.is_some_and(|most| most < ROOM)
    }

    pub fn took(&mut self, both: std::time::Duration) {
        let now = both.as_secs_f32() * 1000.0;
        // a hitch counts for a few seconds
        self.most = Some(now.min(40.0).max(self.most.unwrap_or(30.0) * 0.994));
    }
}

/// a list of draws got set off
pub fn draws(system: &mut System) {
    let ahead = &mut system.ahead;
    let now = system.frames + 1;
    if ahead.drew != now {
        ahead.drew = now;
        ahead.copies = (ahead.copies.1, 0);
        ahead.begun = ahead.early;
    }
    log::trace!(target: "zakuro_core::lag", "by thread {:?}", system.kernel.current_thread);
    // the main thread gives the first lists itself, the rest its helper sends off: then it's done w/ the set
    if ahead.early && system.kernel.current_thread != Some(0) {
        system.kernel.hold = true;
        system.kernel.reschedule_pending = true;
    }
}

/// a picture got copied to where a screen may read it
pub fn copied(system: &mut System, output: u32) {
    let ahead = &mut system.ahead;
    ahead.pictures += 1;
    if ahead.drew == system.frames + 1 {
        ahead.copies.1 += 1;
        if ahead.early && ahead.copies.1 >= ahead.copies.0 {
            system.kernel.hold = true;
            system.kernel.reschedule_pending = true;
        }
    }
    for (place, picture) in &mut ahead.places {
        if place.left == output {
            *picture = ahead.pictures;
        }
    }
}

/// the title shows a picture: is that one to go up (not when a newer one is up already)
pub fn shows(system: &mut System, screen: u32, slot: u32, left: u32, right: u32, stride: u32, format: u32) -> bool {
    let now = system.frames;
    let ahead = &mut system.ahead;
    let shown = Shown { screen, left, right, stride, format };
    let picture = match ahead.places.iter_mut().find(|(place, _)| place.screen == screen && place.left == left) {
        Some(place) => {
            place.0 = shown;
            place.1
        }
        None => {
            ahead.places.retain({
                let mut many = 0;
                move |(place, _)| {
                    many += u32::from(place.screen == screen);
                    place.screen != screen || many < 6
                }
            });
            ahead.places.push((shown, 0));
            0
        }
    };
    if ahead.on && picture < ahead.up[screen as usize & 1] && now.saturating_sub(ahead.drew) <= 4 {
        return false;
    }
    ahead.up[screen as usize & 1] = picture;
    ahead.slot[screen as usize & 1] = slot;
    true
}

/// did the title just do its thinking, done and waiting: the refresh to come only draws
pub fn thought(system: &System) -> bool {
    system.ahead.drew == system.frames && system.kernel.threads.first().is_some_and(|main| !main.is_runnable())
}

/// after a refresh: the drawing of the next one, and what's finished goes up. false when the title stopped
pub fn run(system: &mut System) -> bool {
    if !system.ahead.on {
        return true;
    }
    // it thinks one refresh and draws the next but one, and waits for the refresh now
    let waits = system.kernel.threads.first().is_some_and(|main| !main.is_runnable());
    let next = system.frames + 1;
    if waits && system.ahead.drew + 2 == next {
        system.ahead.early = true;
        system.ahead.begun = false;
        let start = system.cpu.cycles;
        let mut fine = true;
        while system.cpu.cycles < start + CYCLES_PER_FRAME / 6 {
            if system.kernel.hold && system.kernel.current_thread.is_none() && !system.kernel.reschedule_pending {
                // the last picture of the set: from here on it's the title's next step, which wants newer buttons
                if system.ahead.copies.1 >= system.ahead.copies.0 {
                    break;
                }
                // the main thread has some of the set to give yet
                log::trace!(target: "zakuro_core::lag", "main goes on at {:.3}", system.moment());
                system.kernel.hold = false;
                system.kernel.reschedule_pending = true;
            }
            if !system.ahead.begun && system.cpu.cycles > start + CYCLES_PER_FRAME / 25 {
                // something else this time: on with it as ever
                break;
            }
            if !matches!(system.step(Some(start + CYCLES_PER_FRAME / 6)), crate::StepOutcome::Ran) {
                fine = false;
                break;
            }
        }
        system.ahead.early = false;
        if system.kernel.hold { system.ahead.count.0 += 1 } else { system.ahead.count.1 += 1 }
        log::trace!(target: "zakuro_core::lag", "ahead: {} at {:.2}", system.kernel.hold, system.moment());
        system.kernel.hold = false;
        system.kernel.reschedule_pending = true;
        if !fine {
            return false;
        }
    }
    for screen in 0..2usize {
        let ahead = &mut system.ahead;
        let Some(&(shown, picture)) = ahead.places.iter().filter(|(place, _)| place.screen as usize == screen).max_by_key(|(_, picture)| *picture) else { continue };
        if picture > ahead.up[screen] {
            ahead.up[screen] = picture;
            ahead.slot[screen] ^= 1;
            let slot = ahead.slot[screen];
            log::trace!(target: "zakuro_core::lag", "screen {screen} shows {:08X} early", shown.left);
            system.set_framebuffer(shown.screen, slot, shown.left, shown.right, shown.stride, shown.format);
        }
    }
    true
}
