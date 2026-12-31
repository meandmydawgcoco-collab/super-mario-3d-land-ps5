//! the riddle keeper on the Cap Kingdom's bridge in Super Mario 3D Land (European build): Odyssey's own Sphynx, made from the
//! player's files. Nobody gets over before three of his riddles are solved. They're ours, and all about this place.
use crate::services::hid::PadState;
use crate::solid::V;
use crate::talk::Words;
use crate::System;
use zakuro_cpu::Bus;

pub(crate) const NAME: &str = "RiddleKeeper";
/// where he sits, his back to the bridge, and the way Mario goes
pub(crate) const PLACE: V = [1830.0, -488.0, 16690.0];
const WAY: [f32; 2] = [-std::f32::consts::FRAC_1_SQRT_2, -std::f32::consts::FRAC_1_SQRT_2];
/// how far before him it ends, from where on he speaks, and how far to the sides
const ENDS: f32 = -1160.0;
const SEES: f32 = -1420.0;
const WIDE: f32 = 1500.0;
/// how many, and frames each thing he says is there
const ASKS: usize = 3;
const SAID: u32 = 170;
/// frames he takes to float off
const LEAVES: u32 = 200;

struct Riddle {
    asks: &'static str,
    /// the first one is right: they're shown in another order
    answers: [&'static str; 3],
}

const RIDDLES: [Riddle; 7] = [
    Riddle { asks: "It goes everywhere Mario goes,\nyet Mario keeps throwing it away. What is it?", answers: ["His cap", "His lunch", "Good advice"] },
    Riddle { asks: "It covers the whole kingdom,\nand nobody has ever swept it up.", answers: ["The mist", "The laundry", "The mustache"] },
    Riddle { asks: "It climbs the tower without any legs,\nand it's up there before you can say \"hat\".", answers: ["A spark", "A frog", "The morning mail"] },
    Riddle { asks: "Everybody here lives under one,\nand most of them wear one, too.", answers: ["A hat", "A rock", "A curse"] },
    Riddle { asks: "It jumps first and thinks later.\nIt may just be wearing your mustache.", answers: ["A frog", "A bridge", "A tax collector"] },
    Riddle { asks: "The more you find of them,\nthe more of them turn blue.", answers: ["Power Moons", "Toes", "Goombas"] },
    Riddle { asks: "One hits it, two hit it, three hit it,\nand it's coins all the way.", answers: ["A question block", "A question", "A Sphynx. Please don't"] },
];

#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Does {
    /// nobody has come yet
    #[default]
    Sits,
    Greets,
    Asks,
    /// what he says to an answer: whether it was right
    Judges(bool),
    Leaves,
    Gone,
}

#[derive(Default)]
pub struct Keeper {
    pub enabled: bool,
    who: Option<u32>,
    look: u32,
    does: Does,
    age: u32,
    /// riddles solved, which one is asked, and which answer is picked
    solved: usize,
    which: usize,
    picked: usize,
    down: PadState,
    pressed: PadState,
    pushed: bool,
    off: Vec<(u32, u32)>,
}

impl Keeper {
    pub(crate) fn loaded(&mut self) {
        *self = Keeper { enabled: self.enabled, which: self.which, ..Default::default() };
    }

    /// Mario waits and listens
    pub(crate) fn holds(&self) -> bool {
        matches!(self.does, Does::Greets | Does::Asks | Does::Judges(_))
    }

    fn goes(&mut self, does: Does) {
        log::debug!("riddles: {does:?}, {} solved", self.solved);
        (self.does, self.age) = (does, 0);
    }

    /// the answers in the order they're shown
    fn order(&self) -> [usize; 3] {
        let by = (self.which * 5 + self.solved * 2 + 1) % 3;
        [0, 1, 2].map(|i| (i + by) % 3)
    }

    pub fn words(&self) -> Option<Words> {
        let (text, answers) = match self.does {
            Does::Greets => ("Halt! This bridge is closed to anyone\nwho can't answer three riddles.", None),
            Does::Asks => (RIDDLES[self.which].asks, Some((self.order().map(|i| RIDDLES[self.which].answers[i]), self.picked))),
            Does::Judges(true) if self.solved >= ASKS => ("Splendid! Three out of three.\nDo go on, I needed to stretch anyway.", None),
            Does::Judges(true) => (["Hmm. Correct!", "Correct again! Did a hat tell you?"][self.solved.saturating_sub(1) % 2], None),
            Does::Judges(false) => ("No! A lovely answer, but no.\nLet's try a different one.", None),
            _ => return None,
        };
        Some(Words { who: Some("Riddle keeper"), text: text.to_owned(), seen: (self.age as f32 / 8.0).min(1.0), dark: 0.0, answers })
    }

    /// what's pressed is for him while he asks
    pub(crate) fn input(&mut self, input: &mut crate::InputState) {
        let mut now = input.buttons;
        now.set(PadState::LEFT, now.contains(PadState::LEFT) || input.circle_x < -0.5);
        now.set(PadState::RIGHT, now.contains(PadState::RIGHT) || input.circle_x > 0.5);
        self.pressed |= now - self.down;
        self.down = now;
        if self.holds() {
            *input = Default::default();
        }
    }

    fn file(system: &System) -> Option<std::path::PathBuf> {
        Some(system.config.data_dir.as_ref()?.join("cap-riddles.txt"))
    }

    pub(crate) fn frame(&mut self, system: &mut System) {
        let pressed = std::mem::replace(&mut self.pressed, PadState::empty());
        let Some((block, _, _)) = crate::odyssey::player(system) else {
            if self.look > 0 {
                self.loaded();
            }
            return;
        };
        self.look += 1;
        let Some(him) = self.who else {
            if self.look > 30 && self.look % 10 == 0 && self.look < 600 {
                if let Some(&him) = system.alive.who(NAME).first() {
                    self.who = Some(him);
                    let page = system.odyssey.at_page();
                    let solved = Self::file(system).is_some_and(|file| file.exists());
                    if !self.enabled || solved || page == 0 {
                        crate::odyssey::put_away(system, him);
                        self.does = Does::Gone;
                    } else {
                        crate::capture::still(system, page, him, &mut self.off);
                    }
                    log::info!("riddles: the keeper is there, {:?}", self.does);
                }
            }
            return;
        };
        if self.does == Does::Gone || system.memory.mapping_at(him).is_none() {
            return;
        }
        self.age += 1;
        let gone = if self.does == Does::Leaves { (self.age as f32 / LEAVES as f32).min(1.0).powi(2) } else { 0.0 };
        // off to the side, over the railing and into the mist
        crate::odyssey::move_to(system, him, [PLACE[0] - WAY[1] * 5200.0 * gone, PLACE[1] + 60.0 * (gone * 30.0).min(1.0) + 900.0 * gone, PLACE[2] + WAY[0] * 5200.0 * gone]);
        if let Some(pose) = crate::odyssey::pointer(system, him + 0x14) {
            crate::capture::face(system, pose, (-WAY[0]).atan2(-WAY[1]));
        }
        let me = [0, 4, 8].map(|k| f32::from_bits(system.memory.read32(block + k)));
        let (x, z) = (me[0] - PLACE[0], me[2] - PLACE[2]);
        let (along, aside) = (x * WAY[0] + z * WAY[1], x * WAY[1] - z * WAY[0]);
        let before = aside.abs() < WIDE && (me[1] - PLACE[1]).abs() < 2500.0;
        if before && self.does != Does::Leaves && (ENDS..-200.0).contains(&along) {
            // not a step further
            if self.look % 60 == 0 {
                log::debug!("riddles: Mario is held at {me:.0?}, {along:.0} along, {aside:.0} to the side");
            }
            for (o, way) in [(0, WAY[0]), (8, WAY[1])] {
                let now = f32::from_bits(system.memory.read32(block + o));
                system.memory.write32(block + o, (now - way * (along - ENDS)).to_bits());
            }
        }
        match self.does {
            Does::Sits => {
                let near = before && (SEES..-200.0).contains(&along) && aside.abs() < 900.0;
                // one who was turned away has to step back first
                if !near {
                    self.pushed = false;
                } else if !self.pushed && (me[1] - PLACE[1]).abs() < 220.0 {
                    self.goes(Does::Greets);
                }
            }
            Does::Greets => {
                if self.age > SAID || self.age > 20 && pressed.contains(PadState::A) {
                    self.picked = 0;
                    self.goes(Does::Asks);
                }
            }
            Does::Asks => {
                if pressed.contains(PadState::B) {
                    self.pushed = true;
                    self.goes(Does::Sits);
                } else if self.age > 12 && pressed.contains(PadState::A) {
                    let right = self.order()[self.picked] == 0;
                    self.solved += usize::from(right);
                    self.goes(Does::Judges(right));
                } else {
                    let step = usize::from(pressed.contains(PadState::RIGHT)) + 2 * usize::from(pressed.contains(PadState::LEFT));
                    self.picked = (self.picked + step) % 3;
                }
            }
            Does::Judges(_) => {
                if self.age > SAID || self.age > 20 && pressed.contains(PadState::A) {
                    if self.solved >= ASKS {
                        if let Some(Err(error)) = Self::file(system).map(|file| std::fs::write(file, "three riddles solved\n")) {
                            log::warn!("riddles: {error}");
                        }
                        self.goes(Does::Leaves);
                    } else {
                        self.which = (self.which + 1) % RIDDLES.len();
                        self.picked = 0;
                        self.goes(Does::Asks);
                    }
                }
            }
            Does::Leaves => {
                if self.age >= LEAVES {
                    crate::odyssey::put_away(system, him);
                    self.goes(Does::Gone);
                }
            }
            Does::Gone => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_right_answer_is_always_there_and_not_always_first() {
        let mut firsts = 0;
        for which in 0..RIDDLES.len() {
            for solved in 0..ASKS {
                let order = Keeper { which, solved, ..Default::default() }.order();
                assert_eq!(order.iter().filter(|&&i| i == 0).count(), 1);
                firsts += usize::from(order[0] == 0);
            }
        }
        // always taking the first one gets nobody over
        for start in 0..RIDDLES.len() {
            assert!((0..ASKS).any(|i| Keeper { which: (start + i) % RIDDLES.len(), solved: i, ..Default::default() }.order()[0] != 0));
        }
        assert!(firsts < RIDDLES.len() * ASKS / 2);
    }
}
