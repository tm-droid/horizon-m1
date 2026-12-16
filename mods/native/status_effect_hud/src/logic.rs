//! Timer text and colours, levels, bar progress and layout, kept apart from the game so they
//! can be tested. From CayMac97's status-effect-hud `runtime.rs` (MIT); see NOTICE.md.
use std::collections::HashMap;

pub const BACKGROUND: u32 = 0x7800_0000;
pub const BAR_TRACK: u32 = 0x9022_2222;
pub const COLOR_NAME: u32 = 0xFF_FFFF;
pub const COLOR_TIMER_NORMAL: u32 = 0xEE_EEEE;
pub const COLOR_TIMER_WARN: u32 = 0xFF_AA00;
pub const COLOR_TIMER_URGENT: u32 = 0xFF_5555;
pub const COLOR_TIMER_FLASH: u32 = 0xFF_BBBB;
pub const COLOR_INFINITE: u32 = 0x55_FFFF;

pub const POSITIONS: [&str; 4] = ["Top right", "Top left", "Bottom left", "Bottom right"];
pub const STYLES: [&str; 2] = ["Full (name and timer)", "Compact (icon and timer)"];

/// Vanilla's effect colours (`MobEffects`), for the duration bars.
const VANILLA_COLORS: [(&str, u32); 40] = [
    ("speed", 3402751),
    ("slowness", 9154528),
    ("haste", 14270531),
    ("mining_fatigue", 4866583),
    ("strength", 16762624),
    ("instant_health", 16262179),
    ("instant_damage", 11101546),
    ("jump_boost", 16646020),
    ("nausea", 5578058),
    ("regeneration", 13458603),
    ("resistance", 9520880),
    ("fire_resistance", 16750848),
    ("water_breathing", 10017472),
    ("invisibility", 16185078),
    ("blindness", 2039587),
    ("night_vision", 12779366),
    ("hunger", 5797459),
    ("weakness", 4738376),
    ("poison", 8889187),
    ("wither", 7561558),
    ("health_boost", 16284963),
    ("absorption", 2445989),
    ("saturation", 16262179),
    ("glowing", 9740385),
    ("levitation", 13565951),
    ("luck", 5882118),
    ("unluck", 12624973),
    ("slow_falling", 15978425),
    ("conduit_power", 1950417),
    ("dolphins_grace", 8954814),
    ("bad_omen", 745784),
    ("hero_of_the_village", 4521796),
    ("darkness", 2696993),
    ("trial_omen", 1484454),
    ("raid_omen", 14565464),
    ("wind_charged", 12438015),
    ("weaving", 7891290),
    ("oozing", 10092451),
    ("infested", 9214860),
    ("breath_of_the_nautilus", 65518),
];

/// Bar colours for a mod's effect, by category: beneficial, harmful, neutral.
pub const CATEGORY_COLORS: [u32; 3] = [0x55_FF55, 0xFF_5555, 0x55_55FF];

/// A vanilla effect's colour, from its id with or without `minecraft:`.
pub fn vanilla_color(id: &str) -> Option<u32> {
    let short = id.strip_prefix("minecraft:").unwrap_or(id);
    VANILLA_COLORS.iter().find(|(name, _)| *name == short).map(|(_, rgb)| *rgb)
}

/// The GUI sprite of an effect's icon: `mob_effect/speed`, `mymod:mob_effect/glow`.
pub fn icon_sprite(id: &str) -> String {
    match id.split_once(':') {
        Some(("minecraft", path)) => format!("mob_effect/{path}"),
        Some((ns, path)) => format!("{ns}:mob_effect/{path}"),
        None => format!("mob_effect/{id}"),
    }
}

/// The amplifier as vanilla's level suffix: none for 0, `II` for 1, up to `X`.
pub fn roman_amplifier(amplifier: i32) -> &'static str {
    const ROMAN: [&str; 10] = ["", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"];
    usize::try_from(amplifier).ok().and_then(|i| ROMAN.get(i)).copied().unwrap_or("")
}

/// `mm:ss` (or `hh:mm:ss`, or `∞` for -1) and its colour: orange in the last 30 seconds,
/// then flashing red in the last 10. `flash` picks the flash's lighter half.
pub fn format_timer(duration_ticks: i32, flash: bool) -> (String, u32) {
    if duration_ticks < 0 {
        return ("∞".to_owned(), COLOR_INFINITE);
    }
    let secs = duration_ticks / 20;
    let (h, m, s) = (secs / 3600, (secs / 60) % 60, secs % 60);
    let text = if h > 0 { format!("{h:02}:{m:02}:{s:02}") } else { format!("{m:02}:{s:02}") };
    let color = if secs <= 10 {
        if flash { COLOR_TIMER_FLASH } else { COLOR_TIMER_URGENT }
    } else if secs <= 30 {
        COLOR_TIMER_WARN
    } else {
        COLOR_TIMER_NORMAL
    };
    (text, color)
}

/// Each effect's longest duration seen while it lasts, for its bar.
#[derive(Default)]
pub struct Longest(HashMap<String, i32>);

impl Longest {
    /// The share of `id`'s longest duration left; an infinite effect is full.
    pub fn progress(&mut self, id: &str, duration: i32) -> f32 {
        if duration < 0 {
            return 1.0;
        }
        let longest = self.0.entry(id.to_owned()).or_insert(duration.max(1));
        *longest = (*longest).max(duration);
        (duration as f32 / *longest as f32).clamp(0.0, 1.0)
    }

    /// Forgets every effect not in `active`, so a new dose starts full.
    pub fn keep_only<'a>(&mut self, active: impl IntoIterator<Item = &'a str> + Clone) {
        self.0.retain(|id, _| active.clone().into_iter().any(|a| a == id));
    }
}

/// A row's height for a `STYLES` index.
pub fn row_height(style: usize) -> f32 {
    if style == 0 { 24.0 } else { 20.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timers_match_the_java_mod() {
        assert_eq!(format_timer(-1, false), ("∞".into(), COLOR_INFINITE));
        assert_eq!(format_timer(20 * 90, false), ("01:30".into(), COLOR_TIMER_NORMAL));
        assert_eq!(format_timer(20 * 20, false), ("00:20".into(), COLOR_TIMER_WARN));
        assert_eq!(format_timer(20 * 5, false), ("00:05".into(), COLOR_TIMER_URGENT));
        assert_eq!(format_timer(20 * 5, true).1, COLOR_TIMER_FLASH);
        assert_eq!(format_timer(20 * 3725, false).0, "01:02:05");
    }

    #[test]
    fn bars_scale_from_the_longest_duration() {
        let mut l = Longest::default();
        assert!((l.progress("minecraft:speed", 600) - 1.0).abs() < 1e-5);
        assert!((l.progress("minecraft:speed", 300) - 0.5).abs() < 1e-5);
        assert!((l.progress("minecraft:speed", 1200) - 1.0).abs() < 1e-5);
        l.keep_only(["minecraft:haste"]);
        assert!((l.progress("minecraft:speed", 100) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn names_and_colours() {
        assert_eq!(roman_amplifier(0), "");
        assert_eq!(roman_amplifier(1), "II");
        assert_eq!(roman_amplifier(9), "X");
        assert_eq!(roman_amplifier(10), "");
        assert_eq!(roman_amplifier(-1), "");
        assert_eq!(vanilla_color("minecraft:speed"), Some(3402751));
        assert_eq!(vanilla_color("poison"), Some(8889187));
        assert_eq!(vanilla_color("mymod:glow"), None);
        assert_eq!(icon_sprite("minecraft:speed"), "mob_effect/speed");
        assert_eq!(icon_sprite("speed"), "mob_effect/speed");
        assert_eq!(icon_sprite("mymod:glow"), "mymod:mob_effect/glow");
    }
}
