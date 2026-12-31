//! everything the program draws over Super Mario 3D Land itself, gathered in one place for each way of showing it
use crate::System;
use zakuro_cpu::Bus;

/// the bubble around Mario in the picture: right and up of its middle and how big, in halves of its height, and how much of
/// it is left
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bubble {
    pub at: [f32; 2],
    pub size: f32,
    pub seen: f32,
}

impl Bubble {
    pub(crate) fn now(system: &mut System) -> Option<Bubble> {
        let bubble = system.odyssey.bubble()?;
        Bubble::at(system, bubble.at, bubble.size, bubble.seen)
    }

    /// the ghost of the best run: thinner the nearer it is to Mario
    pub(crate) fn ghost(system: &mut System) -> Option<Bubble> {
        let at = system.ghost.at()?;
        let (block, ..) = crate::odyssey::player(system)?;
        let far = [0u32, 1, 2].map(|i| (at[i as usize] - f32::from_bits(system.memory.read32(block + 4 * i))).powi(2)).iter().sum::<f32>().sqrt();
        Bubble::at(system, [at[0], at[1] + 62.0, at[2]], 72.0, ((far - 60.0) / 260.0).clamp(0.12, 0.62))
    }

    /// a place in the level as the picture has it
    pub(crate) fn at(system: &mut System, at: [f32; 3], size: f32, seen: f32) -> Option<Bubble> {
        let camera = crate::odyssey::actor(system).and_then(|actor| crate::freecam::current(system, actor))?;
        let angle = system.memory.read32(camera + crate::freecam::ANGLE);
        let angle = if system.memory.mapping_at(angle).is_some() { f32::from_bits(system.memory.read32(angle)) } else { 0.0 };
        let angle = if (5.0..=90.0).contains(&angle) { angle } else { crate::freecam::USUAL };
        let [x, y, one] = crate::snapshot::place(crate::snapshot::camera(system)?, angle, at)?;
        Some(Bubble { at: [if system.mirror { -x } else { x }, y], size: size * one, seen })
    }
}

#[derive(Debug, Clone, Default)]
pub struct Shown {
    pub health: Option<crate::hearts::Health>,
    pub medals: Option<crate::medals::Medals>,
    pub moons: Option<crate::moons::Count>,
    /// what's said in the Claude world
    pub words: Option<crate::talk::Words>,
    /// all his coins, what a try just cost, and frames since
    pub coins: Option<(u32, Option<(u32, u32)>)>,
    /// the Claude world's page on the level select
    pub claude: Option<crate::claude::Page>,
    pub map: Option<crate::minimap::View>,
    pub clock: Option<crate::timer::Clock>,
    pub bubble: Option<Bubble>,
    /// the fastest run so far, and where it is on the map
    pub ghost: Option<Bubble>,
    /// what's left to find, while he looks around
    pub hints: Vec<crate::spyglass::Hint>,
    pub hints_beside: [u32; 2],
    /// on the world map: what opens there, and for how many moons
    pub gates: Option<crate::gates::Here>,
    pub ghost_at: Option<[f32; 3]>,
    /// left is right: the map has to turn too
    pub mirror: bool,
    /// snapshot mode, and how long it's been on
    pub snapshot: Option<u32>,
    /// the action guide, or the button for it
    pub guide: Option<crate::guide::View>,
}

impl Shown {
    pub fn any(&self) -> bool {
        !self.hints.is_empty() || self.hints_beside != [0; 2] || self.gates.is_some() || self.claude.is_some() || self.coins.is_some() || self.words.is_some() || self.health.is_some() || self.medals.is_some() || self.moons.is_some() || self.map.is_some() || self.clock.is_some() || self.bubble.is_some() || self.ghost.is_some() || self.snapshot.is_some() || self.guide.is_some()
    }
}

impl System {
    /// what to show on the world map
    pub fn shown_on_map(&self) -> Shown {
        let claude = self.claude.page(self);
        // an open page has the picture to itself
        let gates = self.gates.here().filter(|_| matches!(claude, None | Some(crate::claude::Page::Tab { .. })));
        Shown { gates, claude, ..Default::default() }
    }

    /// what to show while the game goes from one to the other
    pub fn shown_between(&self) -> Shown {
        Shown { claude: self.claude.page(self), guide: self.guide.view(), ..Default::default() }
    }

    /// what to show in a level now
    pub fn shown(&self) -> Shown {
        if let Some(age) = self.snapshot.age() {
            return Shown { snapshot: Some(age), ..Default::default() };
        }
        Shown {
            gates: None,
            health: self.odyssey.health(),
            medals: self.medals.count(),
            moons: self.moons.count(),
            words: self.painting.words().or_else(|| self.riddle.words()).or_else(|| self.hatless.words()).or_else(|| self.talk.words()),
            coins: self.claude.coins(),
            claude: self.claude.page(self),
            map: self.minimap.view().cloned(),
            clock: self.timer.clock(),
            bubble: self.bubble,
            ghost: self.spook,
            hints: self.spyglass.list().to_vec(),
            hints_beside: self.spyglass.sides(),
            ghost_at: self.ghost.at(),
            mirror: self.mirror,
            snapshot: None,
            guide: self.guide.view(),
        }
    }
}
