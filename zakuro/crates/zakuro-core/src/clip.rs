//! What Super Mario 3D Land (European build) hides: everything out of the camera's sight, and everything more than 2000 away
//! from it, about thirteen Marios. Its own cameras never show that, a free one does: things popped in while walking up to them.
//! Every actor has a small record for this, with a mark for "hide it far away too". While the free camera's on that mark is
//! taken from what's within `FAR`, and given back once it's off. Being in sight is still the game's to judge.
use crate::System;
use crate::odyssey::pointer;
use zakuro_cpu::Bus;

const APPLICATION: u32 = 0x003E_23C4;
/// in a record: where the actor is, the mark, and two bytes nobody uses, which here say the mark was taken
const PLACE: u32 = 4;
const MARK: u32 = 0x14;
const TAKEN: u32 = 0x16;
/// how big the game takes the actor for, when it asks if it's in sight. For large parts of a level that's often less than they are:
/// from its own cameras it never shows, but from a free one the floor in 5-2 was gone under Mario. They count as twice as big then
const SIZE: u32 = 8;
const LARGE: std::ops::Range<f32> = 1500.0..20000.0;
/// the camera's place among the judge's numbers
const EYE: u32 = 36;

/// `far`: how far things stay there, nothing for the game's own way
pub(crate) fn run(system: &mut System, far: Option<f32>) {
    let director = pointer(system, APPLICATION).and_then(|a| pointer(system, a + 0x54)).and_then(|s| pointer(system, s + 0x24));
    let Some(director) = director else { return };
    let Some(judge) = pointer(system, director + 4).and_then(|j| pointer(system, j)) else { return };
    let Some(lists) = pointer(system, director + 8) else { return };
    let place = |system: &mut System, at: u32| [0, 4, 8].map(|o| f32::from_bits(system.memory.read32(at + o)));
    let eye = place(system, judge + EYE);
    // actors in play, those the game keeps, the gone, the ones judged in groups
    for which in [0x8, 0xC, 0x10, 0x14] {
        let Some(list) = pointer(system, lists + which) else { continue };
        let count = system.memory.read32(list + 4).min(0x800);
        let Some(records) = pointer(system, list + 8) else { continue };
        for i in 0..count {
            let Some(record) = pointer(system, records + 4 * i) else { continue };
            let size = system.memory.read32(record + SIZE);
            let grown = system.freecam.grown.get(&record).copied().filter(|&(_, now)| now == size);
            if far.is_some() && grown.is_none() && LARGE.contains(&f32::from_bits(size)) {
                let now = (f32::from_bits(size) * 2.0).to_bits();
                system.freecam.grown.insert(record, (size, now));
                system.memory.write32(record + SIZE, now);
            } else if let (None, Some((was, _))) = (far, grown) {
                system.memory.write32(record + SIZE, was);
            }
            let (mark, taken) = (system.memory.read16(record + MARK), system.memory.read16(record + TAKEN) == 1);
            if mark == 0 && !taken {
                continue;
            }
            let near = far.is_some_and(|far| {
                pointer(system, record + PLACE).is_some_and(|at| {
                    let at = place(system, at);
                    (0..3).map(|i| (at[i] - eye[i]).powi(2)).sum::<f32>() < far * far
                })
            });
            if near != (taken && mark == 0) {
                system.memory.write16(record + MARK, !near as u16);
                system.memory.write16(record + TAKEN, near as u16);
            }
        }
    }
    if far.is_none() {
        system.freecam.grown.clear();
    }
}
