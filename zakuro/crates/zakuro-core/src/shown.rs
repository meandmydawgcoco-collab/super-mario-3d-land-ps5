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
        let camera = crate::odyssey::actor(system).and_then(|actor| crate::freecam::current(system, actor))?;
        let angle = system.memory.read32(camera + crate::freecam::ANGLE);
        let angle = if system.memory.mapping_at(angle).is_some() { f32::from_bits(system.memory.read32(angle)) } else { 0.0 };
        let angle = if (5.0..=90.0).contains(&angle) { angle } else { crate::freecam::USUAL };
        let [x, y, one] = crate::snapshot::place(crate::snapshot::camera(system)?, angle, bubble.at)?;
        Some(Bubble { at: [x, y], size: bubble.size * one, seen: bubble.seen })
    }
}

#[derive(Debug, Clone, Default)]
pub struct Shown {
    pub health: Option<crate::hearts::Health>,
    pub medals: Option<crate::medals::Medals>,
    pub moons: Option<crate::moons::Count>,
    pub map: Option<crate::minimap::View>,
    pub clock: Option<crate::timer::Clock>,
    pub bubble: Option<Bubble>,
    /// snapshot mode, and how long it's been on
    pub snapshot: Option<u32>,
}

impl Shown {
    pub fn any(&self) -> bool {
        self.health.is_some() || self.medals.is_some() || self.moons.is_some() || self.map.is_some() || self.clock.is_some() || self.bubble.is_some() || self.snapshot.is_some()
    }
}

impl System {
    /// what to show in a level now
    pub fn shown(&self) -> Shown {
        if let Some(age) = self.snapshot.age() {
            return Shown { snapshot: Some(age), ..Default::default() };
        }
        Shown {
            health: self.odyssey.health(),
            medals: self.medals.count(),
            moons: self.moons.count(),
            map: self.minimap.view().cloned(),
            clock: self.timer.clock(),
            bubble: self.bubble,
            snapshot: None,
        }
    }
}
