//! Super Mario 3D Land's screens on a TV: in a level the bottom screen only holds the spare item, so that shows small in
//! the lower right corner while there is one; the world map's bottom screen shows small in the lower left; menus and
//! messages, which are on the bottom screen, show both side by side; films show the top screen alone

use zakuro_gpu::{BottomPiece, ScreenLayout};

use crate::settings::Orientation;
use crate::smart_layout::View;

/// where the spare item is on the bottom screen: its middle, touched to use it, and the square around it
pub const ITEM: (u16, u16) = (160, 128);
const ITEM_BOX: [f32; 4] = [88.0 / 320.0, 56.0 / 240.0, 144.0 / 320.0, 144.0 / 240.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// in a level, w/ a spare item or not
    Level { item: bool },
    Map,
    /// a film, or black between two things
    Dark,
    /// one plain colour: a wipe or a fade, best left how it shows
    Fade,
    Menu,
}

/// the game's green, as bright as it is or dimmed on the way to black
fn green([r, g, b]: [u8; 3]) -> bool {
    g >= 24 && u32::from(r.max(b)) * 10 < u32::from(g) * 6
}

/// what the game's doing, told by the bottom screen (320 by 240 RGBA)
pub fn place(bottom: &[u8]) -> Place {
    if bottom.len() < 320 * 240 * 4 {
        return Place::Menu;
    }
    let at = |x: usize, y: usize| {
        let i = (y * 320 + x) * 4;
        [bottom[i], bottom[i + 1], bottom[i + 2]]
    };
    // white, or grey when it's dimmed
    let white = |x, y| {
        let c = at(x, y);
        let (low, high) = (*c.iter().min().unwrap(), *c.iter().max().unwrap());
        high >= 24 && high - low <= 12
    };
    if green(at(100, 8)) && green(at(105, 33)) && white(20, 80) && white(20, 200) {
        // empty it's pale grey, an item has colours
        let (mut coloured, mut all) = (0, 0);
        for y in (92..164).step_by(3) {
            for x in (124..196).step_by(3) {
                let c = at(x, y);
                all += 1;
                if c.iter().max().unwrap() - c.iter().min().unwrap() > at(20, 80)[1] / 4 {
                    coloured += 1;
                }
            }
        }
        return Place::Level { item: coloured * 100 > all * 8 };
    }
    if !green(at(100, 8)) && green(at(20, 80)) && green(at(20, 200)) && green(at(310, 120)) {
        return Place::Map;
    }
    let first = at(4, 4);
    let (mut same, mut dark, mut all) = (0, 0, 0);
    for y in (4..240).step_by(8) {
        for x in (4..320).step_by(8) {
            let c = at(x, y);
            all += 1;
            same += u32::from(c.iter().zip(first).all(|(&a, b)| a.abs_diff(b) < 10));
            dark += u32::from(c.iter().all(|&v| v < 24));
        }
    }
    if dark * 100 >= all * 97 {
        Place::Dark
    } else if same * 100 >= all * 97 {
        Place::Fade
    } else {
        Place::Menu
    }
}

/// the view for a place, none to leave it as it is
pub fn decide(place: Place, top_width: f32, both: bool, hidden: bool) -> Option<View> {
    let view = |layout, piece, name| Some(View { layout, orientation: Orientation::North, piece, wide: true, backdrop: false, name });
    let alone = view(ScreenLayout::TopOnly, None, "top screen alone");
    match place {
        Place::Fade => None,
        Place::Dark => alone,
        _ if both => view(ScreenLayout::SideBySide, None, "both screens"),
        Place::Menu => view(ScreenLayout::SideBySide, None, "both screens"),
        _ if hidden => alone,
        Place::Level { item: false } => alone,
        Place::Level { item: true } => {
            let size = 46.0;
            let to = [(top_width - size - 8.0) / top_width, (240.0 - size - 8.0) / 240.0, size / top_width, size / 240.0];
            view(ScreenLayout::TopWithPiece, Some(BottomPiece { from: ITEM_BOX, to }), "the spare item in the corner")
        }
        Place::Map => {
            let height = 0.28;
            let to = [8.0 / top_width, 1.0 - height - 34.0 / 240.0, 320.0 * height / top_width, height];
            view(ScreenLayout::TopWithPiece, Some(BottomPiece { from: [0.0, 0.0, 1.0, 1.0], to }), "the map in the corner")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(paint: impl Fn(usize, usize) -> [u8; 3]) -> Vec<u8> {
        (0..240).flat_map(|y| (0..320).map(move |x| (x, y))).flat_map(|(x, y)| {
            let [r, g, b] = paint(x, y);
            [r, g, b, 255]
        }).collect()
    }

    #[test]
    fn tells_the_places_apart() {
        let level = |item: bool| screen(move |x, y| if y < 40 { [82, 255, 82] } else if item && (120..200).contains(&x) && (90..166).contains(&y) { [230, 40, 30] } else { [255, 251, 255] });
        assert_eq!(place(&level(false)), Place::Level { item: false });
        assert_eq!(place(&level(true)), Place::Level { item: true });
        assert_eq!(place(&screen(|_, y| if y < 40 { [231, 227, 231] } else { [74, 235, 66] })), Place::Map);
        let dimmed: Vec<u8> = level(false).iter().map(|&c| c / 4).collect();
        assert_eq!(place(&dimmed), Place::Level { item: false });
        assert_eq!(place(&screen(|_, _| [0; 3])), Place::Dark);
        assert_eq!(place(&screen(|_, _| [255; 3])), Place::Fade);
        assert_eq!(place(&screen(|x, _| [255, 211, if x < 100 { 0 } else { 90 }])), Place::Menu);
    }
}
