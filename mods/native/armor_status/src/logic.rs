//! Durability colours, formats and layout, kept apart from the game so they can be tested.
//! From CayMac97's armor-status `runtime.rs` (MIT); see NOTICE.md.

/// Java ArmorStatusHUD's colours.
pub const COLOR_GREEN: u32 = 0x55_FF55; // above 50%
pub const COLOR_YELLOW: u32 = 0xFF_FF55; // 25% to 50%
pub const COLOR_ORANGE: u32 = 0xFF_AA00; // 10% to 25%
pub const COLOR_RED: u32 = 0xFF_5555; // below 10%
pub const COLOR_COUNT: u32 = 0xFF_FFFF; // a stack count
pub const BACKGROUND: u32 = 0x7800_0000;

pub const POSITIONS: [&str; 6] = [
    "Left of the hotbar",
    "Right of the hotbar",
    "Top left",
    "Bottom left",
    "Top right",
    "Bottom right",
];
pub const FORMATS: [&str; 3] = ["Remaining (1520)", "Percent (97%)", "Fraction (1520/1561)"];
pub const HANDS: [&str; 4] = [
    "Main and off hand",
    "Main hand only",
    "Off hand only",
    "Armour only",
];

pub const ROW: f32 = 18.0;
pub const HOTBAR_HALF: f32 = 95.0;
pub const HOTBAR_HALF_WITH_OFFHAND: f32 = 122.0;

/// The colour for a stack with `ratio` of its durability left.
pub fn durability_color(ratio: f32) -> u32 {
    if !ratio.is_finite() || ratio < 0.10 {
        COLOR_RED
    } else if ratio < 0.25 {
        COLOR_ORANGE
    } else if ratio <= 0.50 {
        COLOR_YELLOW
    } else {
        COLOR_GREEN
    }
}

pub fn format_durability(remaining: u32, max_damage: u32, format: usize) -> String {
    match format {
        1 => {
            let pct = if max_damage > 0 {
                ((remaining as f32 / max_damage as f32) * 100.0).round() as u32
            } else {
                100
            };
            format!("{pct}%")
        }
        2 => format!("{remaining}/{max_damage}"),
        _ => remaining.to_string(),
    }
}

/// The label beside a stack and its colour, or none for a single item without durability.
pub fn format_item(
    count: u32,
    damage: u32,
    max_damage: u32,
    format: usize,
    show_count: bool,
) -> Option<(String, u32)> {
    if max_damage > 0 {
        let remaining = max_damage.saturating_sub(damage);
        let ratio = remaining as f32 / max_damage as f32;
        Some((format_durability(remaining, max_damage, format), durability_color(ratio)))
    } else if show_count && count > 1 {
        Some((count.to_string(), COLOR_COUNT))
    } else {
        None
    }
}

/// Which hand slots to show for a `HANDS` index: (main, off).
pub fn hands(index: usize) -> (bool, bool) {
    (matches!(index, 0 | 1), matches!(index, 0 | 2))
}

/// The box's width and height for `rows` rows and the widest label.
pub fn box_size(rows: usize, widest_text: f32) -> (f32, f32) {
    let w = 16.0 + if widest_text > 0.0 { widest_text + 6.0 } else { 4.0 };
    (w, rows as f32 * ROW + 2.0)
}

/// Top left of the box beside the hotbar, for the two hotbar positions.
pub fn beside_hotbar(
    screen: [f32; 2],
    size: (f32, f32),
    right: bool,
    offhand_on_that_side: bool,
) -> (f32, f32) {
    let center = (screen[0] * 0.5).floor();
    let half = if offhand_on_that_side { HOTBAR_HALF_WITH_OFFHAND } else { HOTBAR_HALF };
    let y = (screen[1] - size.1 - 2.0).max(2.0);
    let x = if right {
        (center + half).min(screen[0] - size.0 - 2.0)
    } else {
        (center - half - size.0).max(2.0)
    };
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_colour_thresholds() {
        assert_eq!(durability_color(1.0), COLOR_GREEN);
        assert_eq!(durability_color(0.51), COLOR_GREEN);
        assert_eq!(durability_color(0.50), COLOR_YELLOW);
        assert_eq!(durability_color(0.25), COLOR_YELLOW);
        assert_eq!(durability_color(0.24), COLOR_ORANGE);
        assert_eq!(durability_color(0.10), COLOR_ORANGE);
        assert_eq!(durability_color(0.09), COLOR_RED);
        assert_eq!(durability_color(0.0), COLOR_RED);
        assert_eq!(durability_color(f32::NAN), COLOR_RED);
    }

    #[test]
    fn formats() {
        assert_eq!(format_durability(1500, 1561, 0), "1500");
        assert_eq!(format_durability(1500, 1561, 1), "96%");
        assert_eq!(format_durability(1500, 1561, 2), "1500/1561");
    }

    #[test]
    fn items_and_stacks() {
        assert_eq!(format_item(1, 61, 1561, 0, true), Some(("1500".into(), COLOR_GREEN)));
        assert_eq!(format_item(1, 1511, 1561, 0, true), Some(("50".into(), COLOR_RED)));
        assert_eq!(format_item(64, 0, 0, 0, true), Some(("64".into(), COLOR_COUNT)));
        assert_eq!(format_item(64, 0, 0, 0, false), None);
        assert_eq!(format_item(1, 0, 0, 0, true), None);
        assert_eq!(format_item(1, 9999, 100, 0, true), Some(("0".into(), COLOR_RED)));
    }

    #[test]
    fn hand_choices() {
        assert_eq!(hands(0), (true, true));
        assert_eq!(hands(1), (true, false));
        assert_eq!(hands(2), (false, true));
        assert_eq!(hands(3), (false, false));
    }

    #[test]
    fn hotbar_positions_stay_on_screen() {
        let size = box_size(6, 24.0);
        assert_eq!(size, (46.0, 110.0));
        let (x, y) = beside_hotbar([427.0, 240.0], size, false, false);
        assert_eq!((x, y), (213.0 - 95.0 - 46.0, 128.0));
        let (x, _) = beside_hotbar([427.0, 240.0], size, false, true);
        assert_eq!(x, 213.0 - 122.0 - 46.0);
        let (x, _) = beside_hotbar([200.0, 240.0], size, true, false);
        assert_eq!(x, 200.0 - 46.0 - 2.0);
        let (x, _) = beside_hotbar([120.0, 240.0], size, false, false);
        assert_eq!(x, 2.0);
    }
}
