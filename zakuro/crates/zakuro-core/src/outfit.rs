//! Mario's outfits in Super Mario 3D Land (European build), from the Toad House on the Claude world's page: his own pictures
//! w/ other colors for the reds and the blues. His face, hair and gloves stay, and so do the power-ups' suits.
use std::collections::BTreeMap;

use zakuro_common::memory_map::{FCRAM_PADDR, VRAM_PADDR, VRAM_VADDR};
use zakuro_cpu::Bus;

use crate::System;

type Color = [f32; 3];

pub struct Outfit {
    pub name: &'static str,
    pub about: &'static str,
    pub price: u32,
    /// cap and shirt, and the overalls
    pub colors: [Color; 2],
    /// Odyssey's file for it, empty for the ones made of his own pictures
    pub file: &'static str,
}

/// how many of them are made of Mario's own pictures
pub const OWN: usize = 8;

pub const OUTFITS: [Outfit; 59] = [
    Outfit { name: "Mario's Own", about: "Never out of style.", price: 0, colors: [[0.90, 0.10, 0.10], [0.16, 0.27, 0.80]], file: "" },
    Outfit { name: "Brotherly Green", about: "Taller by association.", price: 50, colors: [[0.16, 0.66, 0.20], [0.14, 0.20, 0.52]], file: "" },
    Outfit { name: "Garlic Gold", about: "For those who like coins a bit too much.", price: 100, colors: [[0.98, 0.82, 0.10], [0.46, 0.20, 0.62]], file: "" },
    Outfit { name: "Midnight Plum", about: "Best worn with a sneer.", price: 100, colors: [[0.44, 0.20, 0.64], [0.17, 0.16, 0.26]], file: "" },
    Outfit { name: "Oasis Teal", about: "Cool, even at noon.", price: 150, colors: [[0.10, 0.62, 0.60], [0.96, 0.90, 0.76]], file: "" },
    Outfit { name: "Coral Weaver", about: "Every thread of it was thought about.", price: 200, colors: [[0.85, 0.47, 0.34], [0.32, 0.24, 0.23]], file: "" },
    Outfit { name: "Ink and Paper", about: "Drawn in one go, never rubbed out.", price: 300, colors: [[0.22, 0.22, 0.25], [0.90, 0.89, 0.86]], file: "" },
    Outfit { name: "Solid Gold", about: "Heavy. Worth it.", price: 1000, colors: [[1.00, 0.80, 0.18], [0.86, 0.58, 0.08]], file: "" },
    Outfit { name: "Vintage Red", about: "Red overalls, blue shirt. Before it was cool, and again after.", price: 100, colors: [[0.78, 0.13, 0.11], [0.16, 0.28, 0.69]], file: "MarioColorClassic" },
    Outfit { name: "Little Brother", about: "Comes with a slight urge to jump higher.", price: 100, colors: [[0.16, 0.63, 0.20], [0.16, 0.24, 0.55]], file: "MarioColorLuigi" },
    Outfit { name: "Rival Yellow", about: "Smells faintly of garlic and ambition.", price: 150, colors: [[0.94, 0.78, 0.09], [0.47, 0.17, 0.63]], file: "MarioColorWario" },
    Outfit { name: "Rival Purple", about: "For long legs. Try anyway.", price: 150, colors: [[0.36, 0.17, 0.56], [0.13, 0.11, 0.19]], file: "MarioColorWaluigi" },
    Outfit { name: "Pure Gold", about: "Polish twice a day.", price: 999, colors: [[0.97, 0.78, 0.19], [0.88, 0.60, 0.09]], file: "MarioColorGold" },
    Outfit { name: "Beach Day", about: "Water optional, float included.", price: 100, colors: [[0.91, 0.25, 0.19], [0.97, 0.94, 0.88]], file: "MarioSwimwear" },
    Outfit { name: "Island Hopper", about: "The pockets still have sand in them.", price: 150, colors: [[0.91, 0.38, 0.25], [0.94, 0.88, 0.63]], file: "MarioAloha" },
    Outfit { name: "Deckhand", about: "Knows every knot except shoelaces.", price: 150, colors: [[0.97, 0.97, 0.97], [0.16, 0.31, 0.63]], file: "MarioSailor" },
    Outfit { name: "Holiday Sleeves", about: "Warning: may lead to cleaning whole islands.", price: 150, colors: [[0.94, 0.94, 0.94], [0.19, 0.38, 0.75]], file: "MarioSunshine" },
    Outfit { name: "Laundry Day", about: "Everything else is in the wash.", price: 50, colors: [[0.97, 0.97, 0.97], [0.88, 0.19, 0.19]], file: "MarioUnderwear" },
    Outfit { name: "Head Chef", about: "The secret ingredient is always a mushroom.", price: 150, colors: [[0.97, 0.97, 0.96], [0.85, 0.85, 0.82]], file: "MarioCook" },
    Outfit { name: "Splash Artist", about: "Some of it even landed on the canvas.", price: 150, colors: [[0.94, 0.91, 0.85], [0.22, 0.41, 0.72]], file: "MarioPainter" },
    Outfit { name: "Pit Crew", about: "Four tires, two seconds, one mustache.", price: 150, colors: [[0.22, 0.35, 0.50], [0.19, 0.22, 0.28]], file: "MarioMechanic" },
    Outfit { name: "Site Foreman", about: "Builds a course before breakfast.", price: 150, colors: [[0.94, 0.75, 0.13], [0.88, 0.44, 0.13]], file: "MarioMaker" },
    Outfit { name: "House Call", about: "Two mushrooms, and rest until morning.", price: 200, colors: [[0.97, 0.97, 0.97], [0.53, 0.75, 0.88]], file: "MarioDoctor" },
    Outfit { name: "Lab Partner", about: "The goggles do most of the thinking.", price: 200, colors: [[0.97, 0.97, 0.97], [0.38, 0.44, 0.50]], file: "MarioScientist" },
    Outfit { name: "Maestro", about: "Even the Piranha Plants keep time.", price: 200, colors: [[0.13, 0.13, 0.16], [0.94, 0.94, 0.94]], file: "MarioConductor" },
    Outfit { name: "Fairway Friend", about: "Shouts first, looks later.", price: 150, colors: [[0.91, 0.25, 0.22], [0.94, 0.91, 0.82]], file: "MarioGolf" },
    Outfit { name: "Slugger", about: "Three strikes, still smiling.", price: 150, colors: [[0.96, 0.96, 0.94], [0.78, 0.16, 0.16]], file: "MarioBatter" },
    Outfit { name: "Touchdown", about: "Helmet hair included.", price: 200, colors: [[0.78, 0.16, 0.16], [0.94, 0.94, 0.94]], file: "MarioFootball" },
    Outfit { name: "Pole Position", about: "Goes faster standing still.", price: 200, colors: [[0.88, 0.13, 0.13], [0.97, 0.97, 0.97]], file: "MarioRacer" },
    Outfit { name: "Loop the Loop", about: "Window seat guaranteed.", price: 200, colors: [[0.55, 0.36, 0.19], [0.78, 0.66, 0.47]], file: "MarioPilot" },
    Outfit { name: "Snowed In", about: "Walks like a pillow. Warm like one, too.", price: 200, colors: [[0.88, 0.31, 0.19], [0.28, 0.47, 0.75]], file: "MarioSnowSuit" },
    Outfit { name: "Trailblazer", about: "The map is upside down. Nobody tells him.", price: 200, colors: [[0.78, 0.66, 0.44], [0.44, 0.31, 0.19]], file: "MarioExplorer" },
    Outfit { name: "High Noon", about: "This kingdom is big enough for everyone, really.", price: 200, colors: [[0.56, 0.35, 0.19], [0.28, 0.41, 0.63]], file: "MarioGunman" },
    Outfit { name: "Six Strings", about: "Knows three chords and the truth.", price: 200, colors: [[0.91, 0.88, 0.82], [0.78, 0.25, 0.19]], file: "MarioPoncho" },
    Outfit { name: "Captain's Coat", about: "X marks the pocket.", price: 250, colors: [[0.63, 0.13, 0.16], [0.91, 0.85, 0.69]], file: "MarioPirate" },
    Outfit { name: "Early Riser", about: "Really early. Before breakfast was invented.", price: 200, colors: [[0.72, 0.47, 0.22], [0.91, 0.78, 0.60]], file: "MarioPrimitiveMan" },
    Outfit { name: "Festival Night", about: "Best worn near a drum.", price: 200, colors: [[0.16, 0.35, 0.69], [0.97, 0.97, 0.97]], file: "MarioHappi" },
    Outfit { name: "Quiet Blade", about: "Bows first.", price: 250, colors: [[0.19, 0.22, 0.31], [0.53, 0.53, 0.56]], file: "MarioHakama" },
    Outfit { name: "Castle Collector", about: "Clanks when he laughs.", price: 300, colors: [[0.56, 0.16, 0.16], [0.78, 0.63, 0.25]], file: "MarioArmor" },
    Outfit { name: "Sir Jumps-a-Lot", about: "Squeaky at the knees.", price: 300, colors: [[0.66, 0.69, 0.72], [0.38, 0.44, 0.50]], file: "MarioArmorWestern" },
    Outfit { name: "Garden Trouble", about: "Borrowed. Don't ask.", price: 250, colors: [[0.88, 0.63, 0.75], [0.44, 0.63, 0.31]], file: "MarioSpewart" },
    Outfit { name: "Wide Brim", about: "Throws his hat, too. Great minds.", price: 250, colors: [[0.82, 0.69, 0.25], [0.38, 0.25, 0.13]], file: "MarioRango" },
    Outfit { name: "Bombs Away", about: "Pigtails not included.", price: 250, colors: [[0.88, 0.41, 0.56], [0.94, 0.88, 0.82]], file: "MarioHariet" },
    Outfit { name: "Tall Order", about: "Hats on hats on hats.", price: 250, colors: [[0.19, 0.63, 0.25], [0.94, 0.88, 0.63]], file: "MarioTopper" },
    Outfit { name: "Three-Ring", about: "Honk if you like coins.", price: 200, colors: [[0.94, 0.82, 0.25], [0.85, 0.25, 0.38]], file: "MarioClown" },
    Outfit { name: "Marching Order", about: "Left, right, left, wahoo.", price: 200, colors: [[0.75, 0.16, 0.19], [0.94, 0.94, 0.94]], file: "MarioBandman" },
    Outfit { name: "Two Screens", about: "Folds neatly. Please don't try.", price: 200, colors: [[0.82, 0.16, 0.16], [0.19, 0.19, 0.19]], file: "MarioNew3DS" },
    Outfit { name: "City Hall", about: "Serious business, silly nose.", price: 250, colors: [[0.16, 0.16, 0.19], [0.94, 0.94, 0.94]], file: "MarioSuit" },
    Outfit { name: "Night Shift", about: "Also accepts coins.", price: 200, colors: [[0.91, 0.78, 0.19], [0.35, 0.22, 0.47]], file: "MarioShopman" },
    Outfit { name: "Plus One", about: "Says yes to every invitation.", price: 400, colors: [[0.09, 0.09, 0.13], [0.94, 0.94, 0.94]], file: "MarioTuxedo" },
    Outfit { name: "Best Man", about: "Rice comes out in the wash.", price: 500, colors: [[0.96, 0.96, 0.96], [0.85, 0.85, 0.88]], file: "MarioTailCoat" },
    Outfit { name: "Gown Again", about: "Looks good in everything. Proof.", price: 500, colors: [[0.94, 0.63, 0.72], [0.97, 0.85, 0.88]], file: "MarioPeach" },
    Outfit { name: "Royal Pardon", about: "Heavy is the head. Lighter is the purse.", price: 600, colors: [[0.75, 0.13, 0.19], [0.94, 0.78, 0.31]], file: "MarioKing" },
    Outfit { name: "Bad Influence", about: "Roaring lessons sold separately.", price: 600, colors: [[0.94, 0.94, 0.94], [0.19, 0.47, 0.22]], file: "MarioKoopa" },
    Outfit { name: "Banana Break", about: "Tail works. Mostly for show.", price: 300, colors: [[0.82, 0.16, 0.16], [0.63, 0.41, 0.19]], file: "MarioDiddyKong" },
    Outfit { name: "Monday Morning", about: "Slow start, strong finish.", price: 300, colors: [[0.47, 0.53, 0.38], [0.31, 0.28, 0.22]], file: "MarioZombie" },
    Outfit { name: "Chimney Sweeper", about: "He knows who has been collecting.", price: 300, colors: [[0.82, 0.13, 0.16], [0.97, 0.97, 0.97]], file: "MarioSanta" },
    Outfit { name: "Moonwalker", about: "One small step, one triple jump.", price: 400, colors: [[0.94, 0.94, 0.96], [0.82, 0.31, 0.16]], file: "MarioSpaceSuit" },
    Outfit { name: "Signal Lost", about: "Good reception on every roof.", price: 400, colors: [[0.78, 0.82, 0.85], [0.25, 0.50, 0.75]], file: "MarioSatellite" },
];

/// the colors a picture's reds and blues get, as light or dark as they were
pub(crate) fn dyed([r, g, b]: Color, colors: &[Color; 2]) -> Color {
    let most = r.max(g).max(b);
    if most <= 0.02 {
        return [r, g, b];
    }
    // skin and hair have about two thirds of their red as green: no red cloth
    let red = ((0.46 - g.max(b) / most) / 0.12).clamp(0.0, 1.0) * f32::from(r >= most);
    let blue = ((0.80 - r.max(g * 0.9) / most) / 0.15).clamp(0.0, 1.0) * f32::from(b >= most);
    let (part, cloth, own) = if red > 0.0 { (red, colors[0], 0.90) } else { (blue, colors[1], 0.80) };
    let light = most / own;
    let k = |i: usize, was: f32| (was + (cloth[i] * light - was) * part).clamp(0.0, 1.0);
    [k(0, r), k(1, g), k(2, b)]
}

/// a block of 4x4 pixels: its two base colors change, what's lighter and darker around them stays
fn block(v: u64, colors: &[Color; 2]) -> u64 {
    let at = |shift: u32, bits: u32| (v >> shift) as u32 & ((1 << bits) - 1);
    if v >> 33 & 1 == 0 {
        let base = |second: u32| dyed([60, 52, 44].map(|shift| at(shift - 4 * second, 4) as f32 / 15.0), colors).map(|v| (v * 15.0).round() as u64);
        let ([r, g, b], [r2, g2, b2]) = (base(0), base(1));
        return v & 0xFF_FFFF_FFFF | r << 60 | r2 << 56 | g << 52 | g2 << 48 | b << 44 | b2 << 40;
    }
    let first = [59, 51, 43].map(|shift| at(shift, 5) as i32);
    let more = [56, 48, 40].map(|shift| (at(shift, 3) as i32) << 29 >> 29);
    let whole = |color: [i32; 3]| dyed(color.map(|v| v as f32 / 31.0), colors).map(|v| (v * 31.0).round() as i32);
    let (one, two) = (whole(first), whole(std::array::from_fn(|k| (first[k] + more[k]).clamp(0, 31))));
    (0..3).fold(v & 0xFF_FFFF_FFFF, |out, k| out | (one[k] as u64) << (59 - 8 * k) | ((two[k] - one[k]).clamp(-4, 3) as u64 & 7) << (56 - 8 * k))
}

fn recolored(picture: &[u8], colors: &[Color; 2]) -> Vec<u8> {
    picture.chunks_exact(8).flat_map(|eight| block(u64::from_le_bytes(eight.try_into().unwrap_or_default()), colors).to_le_bytes()).collect()
}

#[derive(Default)]
pub struct Wardrobe {
    pub wearing: usize,
    /// for tests: he wears that one
    pub tries: Option<usize>,
    wait: u32,
    /// each of his pictures: as it was, as it is now, and in which outfit
    pictures: BTreeMap<u32, (Vec<u8>, Vec<u8>, usize)>,
}

impl Wardrobe {
    /// Odyssey's file of what he wears, if it's one of those
    pub(crate) fn of_odyssey(&self) -> Option<&'static str> {
        OUTFITS.get(self.wearing).map(|outfit| outfit.file).filter(|file| !file.is_empty())
    }

    /// he wears one w/ its own cap
    pub(crate) fn dressed(&self) -> bool {
        self.of_odyssey().is_some()
    }

    pub(crate) fn frame(&mut self, system: &mut System) {
        self.wait += 1;
        self.wearing = self.tries.unwrap_or(self.wearing);
        // Odyssey's go over his own colours
        let wearing = if self.dressed() { 0 } else { self.wearing };
        if self.wait % 4 != 0 || wearing == 0 && self.pictures.is_empty() {
            return;
        }
        let Some(actor) = crate::odyssey::body(system) else { return };
        for (at, size) in crate::cappy::pictures(system, actor) {
            let mut now = vec![0; size];
            system.memory.read_bytes(at, &mut now);
            let kept = self.pictures.get(&at).filter(|(_, dyed, _)| *dyed == now);
            if kept.is_some_and(|(_, _, outfit)| *outfit == wearing) || kept.is_none() && wearing == 0 {
                continue;
            }
            let was = kept.map_or(now, |(was, ..)| was.clone());
            let new = if wearing == 0 { was.clone() } else { recolored(&was, &OUTFITS[wearing].colors) };
            system.memory.write_bytes(at, &new);
            log::info!("outfit: {} on the picture at {at:08X}", OUTFITS[wearing].name);
            self.pictures.insert(at, (was, new, wearing));
        }
    }
}

/// where the program sees a place of the GPU's
pub(crate) fn seen(system: &System, paddr: u32) -> u32 {
    if (VRAM_PADDR..VRAM_PADDR + 0x60_0000).contains(&paddr) { paddr - VRAM_PADDR + VRAM_VADDR } else { system.kernel.linear_base.wrapping_add(paddr.wrapping_sub(FCRAM_PADDR)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloth_changes_and_skin_stays() {
        let teal = &OUTFITS[4].colors;
        let red = dyed([0.8, 0.08, 0.08], teal);
        assert!(red[1] > red[0] * 2.0, "{red:?}");
        assert_eq!(dyed([0.98, 0.76, 0.58], teal), [0.98, 0.76, 0.58]);
        assert_eq!(dyed([0.40, 0.22, 0.10], teal), [0.40, 0.22, 0.10]);
        assert_eq!(dyed([1.0, 1.0, 1.0], teal), [1.0, 1.0, 1.0]);
    }

    #[test]
    fn a_block_keeps_its_shades() {
        // red in both halves, w/ shades
        let v = 25u64 << 59 | 2 << 51 | 2 << 43 | 1 << 33 | 0x1234_5678;
        let new = block(v, &OUTFITS[1].colors);
        assert_eq!((new as u32, new >> 32 & 0xFF), (v as u32, v >> 32 & 0xFF));
        assert!(new >> 51 & 31 > new >> 59 & 31);
    }
}
