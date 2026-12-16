//! Shapes and colours, kept apart from the game so they can be tested.
//! From CayMac97's crosshair-indicator `runtime.rs` and `glue.rs` (MIT); see NOTICE.md.

pub const STYLES: [&str; 4] = ["Brackets", "Centre dot", "Diamond", "Chevron"];
pub const THEMES: [&str; 6] = [
    "White",
    "Green when ready, orange while charging",
    "Red",
    "Pink",
    "Cyan",
    "Gold",
];

const WHITE: u32 = 0xFFFF_FFFF;
const GREEN: u32 = 0xFF00_FF7F;
const ORANGE: u32 = 0xFFFF_8C00;
const RED: u32 = 0xFFFF_3333;
const PINK: u32 = 0xFFFF_69B4;
const CYAN: u32 = 0xFF00_FFFF;
const GOLD: u32 = 0xFFFF_D700;
pub const BAR_BACK: u32 = 0x8020_2020;
pub const BAR_FILL: u32 = 0xFFFF_FFFF;

/// An attack counts as charged from this share of the cooldown.
pub const CHARGED: f32 = 0.98;

pub fn theme_color(theme: usize, charged: bool) -> u32 {
    match theme {
        1 if charged => GREEN,
        1 => ORANGE,
        2 => RED,
        3 => PINK,
        4 => CYAN,
        5 => GOLD,
        _ => WHITE,
    }
}

/// The centre pixel of vanilla's 15 x 15 crosshair on a `size` GUI.
pub fn centre(size: [f32; 2]) -> (f32, f32) {
    (((size[0] - 15.0) / 2.0).floor() + 7.0, ((size[1] - 15.0) / 2.0).floor() + 7.0)
}

/// The rectangles of a style around the centre (`[x, y, w, h]`).
pub fn shape(style: usize, (cx, cy): (f32, f32)) -> Vec<[f32; 4]> {
    let r = |dx: f32, dy: f32, w: f32, h: f32| [cx + dx, cy + dy, w, h];
    match style {
        1 => vec![r(0.0, 0.0, 1.0, 1.0)],
        2 => vec![
            r(0.0, -5.0, 1.0, 1.0),
            r(0.0, 5.0, 1.0, 1.0),
            r(-5.0, 0.0, 1.0, 1.0),
            r(5.0, 0.0, 1.0, 1.0),
        ],
        3 => vec![r(-2.0, -6.0, 5.0, 1.0), r(-1.0, -5.0, 3.0, 1.0), r(0.0, -4.0, 1.0, 1.0)],
        _ => vec![
            r(-3.0, -3.0, 2.0, 1.0),
            r(-3.0, -2.0, 1.0, 1.0),
            r(2.0, -3.0, 2.0, 1.0),
            r(3.0, -2.0, 1.0, 1.0),
            r(-3.0, 2.0, 1.0, 1.0),
            r(-3.0, 3.0, 2.0, 1.0),
            r(3.0, 2.0, 1.0, 1.0),
            r(2.0, 3.0, 2.0, 1.0),
        ],
    }
}

/// The cooldown bar's track and fill under the crosshair.
pub fn cooldown_bar((cx, cy): (f32, f32), strength: f32) -> ([f32; 4], Option<[f32; 4]>) {
    let (x, y, w) = ((cx - 8.0).floor(), cy + 10.0, 16.0);
    let fill = (w * strength.clamp(0.0, 1.0)).round();
    ([x, y, w, 2.0], (fill > 0.0).then_some([x, y, fill, 2.0]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours() {
        assert_eq!(theme_color(0, false), WHITE);
        assert_eq!(theme_color(1, true), GREEN);
        assert_eq!(theme_color(1, false), ORANGE);
        assert_eq!(theme_color(5, true), GOLD);
    }

    #[test]
    fn centred_on_the_vanilla_crosshair() {
        assert_eq!(centre([427.0, 240.0]), (213.0, 119.0));
        assert_eq!(shape(1, (213.0, 119.0)), [[213.0, 119.0, 1.0, 1.0]]);
        assert_eq!(shape(0, (0.0, 0.0)).len(), 8);
    }

    #[test]
    fn bar_fills_with_strength() {
        let (track, fill) = cooldown_bar((213.0, 119.0), 0.5);
        assert_eq!(track, [205.0, 129.0, 16.0, 2.0]);
        assert_eq!(fill, Some([205.0, 129.0, 8.0, 2.0]));
        assert_eq!(cooldown_bar((213.0, 119.0), 0.0).1, None);
    }
}
