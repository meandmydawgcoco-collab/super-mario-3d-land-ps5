//! the action guide of Super Mario 3D Land's Odyssey moves: every move and how it's done, a page at a time, over the game's
//! own pause menu. It only draws and takes the buttons while it's open: nothing in the game changes.
use crate::services::hid::{InputState, PadState};
use crate::System;

pub struct Page {
    pub name: &'static str,
    pub about: &'static str,
    /// a move, and how it's done
    pub moves: &'static [(&'static str, &'static str)],
}

pub const PAGES: [Page; 5] = [
    Page { name: "Jumping", about: "What goes up can go up higher.", moves: &[
        ("Triple jump", "Keep running and jump each time you land"),
        ("Long jump", "On the run: crouch, then jump"),
        ("Backflip", "Stand still, crouch, then jump"),
        ("Side flip", "Run, turn right around and jump"),
        ("Ground-pound jump", "Crouch in the air, jump right after landing"),
        ("Spin jump", "Stick round and round, then jump"),
        ("Wall jump", "Slide down a wall, then jump"),
    ] },
    Page { name: "Cappy", about: "Always come back, that's his motto.", moves: &[
        ("Throw", "X or Y"),
        ("Hold him out", "Keep the throw button down"),
        ("Cap bounce", "Hold him out and jump on him"),
        ("Up, or along the ground", "D-pad up or down, and throw"),
        ("All around", "Stick round and round, then throw"),
        ("One more jump", "In the air: jump just as he comes back"),
    ] },
    Page { name: "Rolling and diving", about: "Walking is fine, too. Just slower.", moves: &[
        ("Roll", "On the run: crouch, then throw"),
        ("Faster!", "Throw again while rolling"),
        ("Fastest!", "Ground pound, throw as you land"),
        ("Dive", "In the air: crouch, then throw"),
        ("Dive bounce", "Throw Cappy, then dive onto him"),
        ("Dive into a roll", "Hold crouch as you land"),
    ] },
    Page { name: "Getting around", about: "For places that don't have stairs.", moves: &[
        ("Hang on", "Fall past an edge and Mario grabs it"),
        ("Climb up", "Stick up, or jump"),
        ("Move along", "Stick to the side"),
        ("Let go", "Stick away from the edge"),
        ("Swim", "Jump, again and again"),
        ("Down to the bottom", "In the water: crouch"),
    ] },
    Page { name: "Show-off moves", about: "Nobody needs these. Everybody wants them.", moves: &[
        ("Trick jump", "Hold Cappy out, jump, ground pound, roll into him"),
        ("The long way over", "Long jump, throw, dive, bounce, throw, dive"),
        ("Straight to the top", "Backflip, throw, dive, bounce"),
        ("Into the pipe", "Roll or ground pound in, with quicker pipes on"),
    ] },
];

/// steps the game stands still after START until it counts as its pause menu, and frames START counts
const STILL: u32 = 10;
const ASKED: u32 = 40;

/// what to show: the page, frames since it's there, and how far the one before is still to be seen
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum View {
    /// the game is paused: the button that opens it
    Offer,
    Open { page: usize, age: u32 },
}

#[derive(Debug, Clone, Default)]
pub struct Guide {
    pub enabled: bool,
    down: PadState,
    count: u32,
    still: u32,
    asked: u32,
    paused: bool,
    open: Option<(usize, u32)>,
    /// buttons that closed it, unseen by the game until they're let go
    holds: PadState,
    /// where it was closed
    last: usize,
}

impl Guide {
    pub fn view(&self) -> Option<View> {
        match self.open {
            Some((page, age)) => Some(View::Open { page, age }),
            None => self.paused.then_some(View::Offer),
        }
    }

    /// it has the picture to itself
    pub fn covers(&self) -> bool {
        self.open.is_some()
    }

    pub(crate) fn loaded(&mut self) {
        *self = Guide { enabled: self.enabled, last: self.last, ..Default::default() };
    }

    /// once a frame before the game gets its buttons. Its pause menu is no level to the program, so that's asked as START is pressed
    pub(crate) fn frame(&mut self, system: &mut System) {
        let buttons = system.services.hid.input.buttons;
        let new = buttons - self.down;
        self.down = buttons;
        let busy = system.snapshot.busy() || system.claude.covers() || system.talk.holds() || system.riddle.holds();
        let there = if self.enabled && system.odyssey.enabled && !busy { crate::odyssey::doing(system).filter(|_| crate::odyssey::fits(system)) } else { None };
        let Some((_, count)) = there else {
            if self.paused || self.open.is_some() {
                self.loaded();
            }
            return;
        };
        self.still = if count == self.count { self.still + 1 } else { 0 };
        self.count = count;
        self.asked = if new.contains(PadState::START) && system.snapshot.level { ASKED } else { self.asked.saturating_sub(1) };
        if self.still < 4 {
            // the game goes on
            (self.paused, self.open) = (false, None);
        } else if self.still == STILL && self.asked > 0 {
            self.paused = true;
            log::info!("guide: paused");
        }
        self.turn(new);
        self.holds &= buttons;
        if self.open.is_some() {
            system.services.hid.input = InputState::default();
        } else if !self.holds.is_empty() {
            system.services.hid.input.buttons -= self.holds;
        }
    }

    fn turn(&mut self, new: PadState) {
        let Some((page, age)) = &mut self.open else {
            if self.paused && new.contains(PadState::Y) {
                self.open = Some((self.last, 0));
                self.holds = PadState::Y;
                log::info!("guide: open");
            }
            return;
        };
        *age += 1;
        let step = i32::from(new.intersects(PadState::RIGHT | PadState::CIRCLE_RIGHT | PadState::R | PadState::ZR | PadState::A)) - i32::from(new.intersects(PadState::LEFT | PadState::CIRCLE_LEFT | PadState::L | PadState::ZL));
        if step != 0 {
            (*page, *age) = ((*page as i32 + step).rem_euclid(PAGES.len() as i32) as usize, 0);
        }
        if new.intersects(PadState::B | PadState::Y | PadState::START) {
            self.last = *page;
            self.open = None;
            self.holds = PadState::B | PadState::Y | PadState::START;
            log::info!("guide: closed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_turn_around_and_it_opens_where_it_was_closed() {
        let mut guide = Guide { enabled: true, ..Default::default() };
        guide.turn(PadState::Y);
        assert_eq!(guide.view(), None);
        guide.paused = true;
        assert_eq!(guide.view(), Some(View::Offer));
        guide.turn(PadState::Y);
        guide.turn(PadState::LEFT);
        assert_eq!(guide.view(), Some(View::Open { page: PAGES.len() - 1, age: 0 }));
        guide.turn(PadState::B);
        assert_eq!(guide.view(), Some(View::Offer));
        guide.turn(PadState::Y);
        guide.turn(PadState::R);
        assert_eq!(guide.view(), Some(View::Open { page: 0, age: 0 }));
        // the shoulders swapped w/ the triggers
        guide.turn(PadState::ZR);
        assert_eq!(guide.view(), Some(View::Open { page: 1, age: 0 }));
        guide.turn(PadState::ZL);
        assert_eq!(guide.view(), Some(View::Open { page: 0, age: 0 }));
    }
}
