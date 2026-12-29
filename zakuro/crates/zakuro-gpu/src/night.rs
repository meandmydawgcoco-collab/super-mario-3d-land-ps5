//! night over a game's 3D: what's drawn w/ a perspective to the top screen goes darker and towards blue, the more the further
//! away it is, and what glows stays bright. It's the console's own fog that does it, set for each such draw and put back after,
//! so every way of drawing has it. Flat things like the counters and texts stay as they are.
use std::sync::atomic::{AtomicBool, Ordering};

use crate::fog;
use crate::registers::REG_BLEND_FUNC;

static ON: AtomicBool = AtomicBool::new(false);

/// how much of a colour is left up close, and what takes the place of the rest (red up)
const LEFT: f32 = 0.38;
const DARK: u32 = 0x002C_1006;

pub fn set(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// the tables for the night, made from the game's own fog and for draws w/o any
#[derive(Default)]
pub struct Night {
    foggy: fog::Table,
    from: Option<u64>,
    clear: fog::Table,
    ready: bool,
    /// the game's own registers during a draw
    before: Option<([u32; 2], bool)>,
}

impl Night {
    /// before a draw: the registers and the table for it at night, true when it's changed
    pub fn begin(&mut self, registers: &mut [u32], table: &mut fog::Table) -> bool {
        let mode = registers[fog::REG_MODE];
        // the counters are drawn w/ a perspective too, but over everything
        if registers[crate::registers::REG_DEPTH_COLOR_MASK] & 1 == 0 {
            return false;
        }
        if registers[0x100] & 0x100 != 0 {
            // light added on top glows on, and what multiplies (a shadow) is no colour of its own
            let to = registers[REG_BLEND_FUNC] >> 20 & 0xF;
            let from = registers[REG_BLEND_FUNC] >> 16 & 0xF;
            if matches!(to, 1..=3) || from == 0 || from == 4 {
                return false;
            }
        }
        let foggy = match mode & 7 {
            fog::MODE_FOG => true,
            // gas
            7 => return false,
            _ => false,
        };
        if foggy {
            if self.from != Some(table.generation()) {
                self.foggy.darken(table, LEFT);
                self.from = Some(table.generation());
            }
        } else if !self.ready {
            self.clear.flat(LEFT);
            self.ready = true;
        }
        self.before = Some(([mode, registers[fog::REG_COLOR]], foggy));
        std::mem::swap(table, if foggy { &mut self.foggy } else { &mut self.clear });
        registers[fog::REG_MODE] = mode & !7 | fog::MODE_FOG;
        // a little of the game's own colour far away
        let own = if foggy { registers[fog::REG_COLOR].to_le_bytes() } else { [0; 4] };
        let dark = DARK.to_le_bytes();
        registers[fog::REG_COLOR] = u32::from_le_bytes(std::array::from_fn(|i| if i < 3 { dark[i] + own[i] / 9 } else { 0 }));
        true
    }

    /// after it
    pub fn end(&mut self, registers: &mut [u32], table: &mut fog::Table) {
        let Some(([mode, color], foggy)) = self.before.take() else { return };
        std::mem::swap(table, if foggy { &mut self.foggy } else { &mut self.clear });
        (registers[fog::REG_MODE], registers[fog::REG_COLOR]) = (mode, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a draw w/o fog gets the night's, and everything's the game's again after
    #[test]
    fn a_draw_is_darker_and_put_back() {
        let mut registers = vec![0u32; 0x300];
        registers[crate::registers::REG_DEPTH_COLOR_MASK] = 1;
        let mut table = fog::Table::default();
        let (own, mut night) = (table.generation(), Night::default());
        assert!(night.begin(&mut registers, &mut table));
        let fog = fog::Fog::read(&registers, &table).expect("fog");
        let mut near = [255, 255, 255, 9];
        fog.apply(&mut near, 0.3);
        assert!(near[0] < 130 && near[2] > near[0] && near[3] == 9, "{near:?}");
        assert_ne!(table.generation(), own, "a copy of the table elsewhere has to know");
        night.end(&mut registers, &mut table);
        assert_eq!((table.generation(), registers[fog::REG_MODE], registers[fog::REG_COLOR]), (own, 0, 0));
    }

    /// what's added on top keeps its light
    #[test]
    fn glows_stay() {
        let mut registers = vec![0u32; 0x300];
        registers[0x100] = 0x100;
        registers[REG_BLEND_FUNC] = 1 << 20 | 6 << 16;
        assert!(!Night::default().begin(&mut registers, &mut fog::Table::default()));
    }
}
