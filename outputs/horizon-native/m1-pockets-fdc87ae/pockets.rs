// M1 Pockets: its names, its settings page, the locked slots and what is said and drawn. No
// engine types.

pub const ID: &str = "m1_pockets";
pub const TITLE: &str = "M1 Pockets 0.1.0";
pub const DESCRIPTION: &str = "Remembers what is in the chests you closed, points at the ones that hold an item, and locks inventory slots against drops.";

/// The features, as indexes into `FEATURES`.
pub const MEMORY: usize = 0;
pub const FIND: usize = 1;
pub const GLOW: usize = 2;
pub const LOCK: usize = 3;
/// Each feature's setting and its label on the settings page, in the page's order.
pub const FEATURES: [(&str, &str); 4] = [
    ("chest_memory", "Chest Memory"),
    ("find_item", "Find Item Key"),
    ("found_slots", "Glow in Found Chests"),
    ("locked_slots", "Locked Slots"),
];

/// The keys' names, labels and defaults.
pub const FIND_KEY: [&str; 3] = ["find_item", "Find Item in Chests", "key.keyboard.h"];
pub const LOCK_KEY: [&str; 3] = ["lock_slot", "Lock Slot (in Inventory)", "key.keyboard.j"];
pub const UNBOUND: &str = "key.keyboard.unknown";

/// A feature is on until the player turns it off.
pub fn is_on(setting: Option<&str>) -> bool {
    setting != Some("off")
}

pub fn setting(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

/// The settings page's buttons.
pub fn buttons(on: [bool; FEATURES.len()]) -> impl Iterator<Item = String> {
    FEATURES
        .into_iter()
        .zip(on)
        .map(|((_, label), on)| format!("{label}: {}", if on { "ON" } else { "OFF" }))
}

// Locked slots. The game numbers the player's slots 0 to 8 (hotbar), 9 to 35 (the rows above),
// 500 to 503 (armour) and 504 (off hand).

/// The bit of `slot` in the set of locked ones; none for a slot that is not the player's own.
pub fn lock_bit(slot: usize) -> Option<u64> {
    match slot {
        0..36 => Some(1 << slot),
        500..505 => Some(1 << (slot - 500 + 36)),
        _ => None,
    }
}

pub fn locked(locks: u64, slot: usize) -> bool {
    lock_bit(slot).is_some_and(|bit| locks & bit != 0)
}

// What is said.

/// The line for a search: `chests` when every place found is some kind of chest.
pub fn found_line(name: &str, places: usize, total: u64, chests: bool) -> String {
    if places == 0 {
        return format!("No remembered chest nearby has {name}");
    }
    let noun = if chests { "chest" } else { "container" };
    let plural = if places == 1 { "" } else { "s" };
    format!("{name}: {places} {noun}{plural} nearby, {total} in all")
}

// What is drawn.

/// Ticks the outlines show, counted while no screen is open.
pub const MARK_TICKS: u32 = 200;
/// Ticks the slots that hold the item glow in chests opened after a search.
pub const GLOW_TICKS: u32 = 1200;
/// Ticks a padlock stays red after it refused something.
pub const REFUSED_TICKS: u32 = 8;
/// The outlines' and the glow's gold.
pub const GOLD: u32 = 0xFF_D479;

/// The outlines' strength, 0 to 1, `age` ticks into a search: a slow pulse that fades in and out.
pub fn pulse(age: f32) -> f32 {
    let left = MARK_TICKS as f32 - age;
    let fade = (age / 6.0).min(left / 20.0).clamp(0.0, 1.0);
    let wave = (age * std::f32::consts::TAU / 32.0).sin();
    fade * (0.88 + 0.12 * wave)
}

/// `rgb` as ARGB with `alpha`, 0 to 1.
pub fn argb(rgb: u32, alpha: f32) -> u32 {
    ((alpha.clamp(0.0, 1.0) * 255.0) as u32) << 24 | rgb & 0xFF_FFFF
}

/// A padlock 5 pixels wide and 6 high for a slot's top left corner: rectangles from the slot's
/// item box, back to front, and whether each is the dark edge.
pub const PADLOCK: [([f32; 4], bool); 6] = [
    ([-1.0, 1.0, 7.0, 5.0], true),
    ([0.0, -1.0, 5.0, 2.0], true),
    ([1.0, 0.0, 3.0, 1.0], false),
    ([1.0, 1.0, 1.0, 1.0], false),
    ([3.0, 1.0, 1.0, 1.0], false),
    ([0.0, 2.0, 5.0, 3.0], false),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn features_are_on_until_turned_off() {
        assert!(is_on(None) && is_on(Some("on")) && !is_on(Some("off")));
        assert!(is_on(Some(setting(true))) && !is_on(Some(setting(false))));
        let page: Vec<_> = buttons([true, false, true, true]).collect();
        assert_eq!(page.len(), FEATURES.len());
        assert_eq!((page[MEMORY].as_str(), page[FIND].as_str()), ("Chest Memory: ON", "Find Item Key: OFF"));
        let key = |i: usize| FEATURES[i].0;
        assert_eq!(
            [key(MEMORY), key(FIND), key(GLOW), key(LOCK)],
            ["chest_memory", "find_item", "found_slots", "locked_slots"]
        );
    }

    #[test]
    fn only_the_players_own_slots_lock_and_each_has_its_own_bit() {
        let own: Vec<usize> = (0..36).chain(500..505).collect();
        let all = own.iter().fold(0, |set, &slot| {
            let bit = lock_bit(slot).unwrap();
            assert_eq!(set & bit, 0, "{slot}");
            set | bit
        });
        assert_eq!(all.count_ones(), 41);
        // The crafting grid and result, a container's slots, a mount's, a creative tab's.
        for slot in [36, 100, 200, 300, 353, 400, 505, 700, 900] {
            assert!(lock_bit(slot).is_none() && !locked(u64::MAX, slot), "{slot}");
        }
        assert!(locked(1 << 8, 8) && !locked(1 << 8, 7) && locked(1 << 40, 504));
    }

    #[test]
    fn lines_count_in_words() {
        assert_eq!(
            found_line("Iron Ingot", 3, 142, true),
            "Iron Ingot: 3 chests nearby, 142 in all"
        );
        assert_eq!(found_line("Coal", 1, 7, true), "Coal: 1 chest nearby, 7 in all");
        assert_eq!(found_line("Coal", 2, 9, false), "Coal: 2 containers nearby, 9 in all");
        assert_eq!(
            found_line("Iron Ingot", 0, 0, true),
            "No remembered chest nearby has Iron Ingot"
        );
    }

    #[test]
    fn the_pulse_fades_in_and_out_and_never_blinks_off() {
        assert_eq!((pulse(0.0), pulse(MARK_TICKS as f32)), (0.0, 0.0));
        assert_eq!(pulse(MARK_TICKS as f32 + 5.0), 0.0);
        for tenth in 60..1800 {
            let strength = pulse(tenth as f32 / 10.0);
            assert!((0.39..=1.0).contains(&strength), "{tenth}: {strength}");
        }
    }

    #[test]
    fn colours_keep_their_rgb() {
        assert_eq!(argb(GOLD, 1.0), 0xFFFF_D479);
        assert_eq!(argb(0xAB12_3456, 0.0), 0x0012_3456);
        assert_eq!(argb(GOLD, 9.0) >> 24, 255);
    }

    #[test]
    fn the_padlock_stays_in_its_corner() {
        for ([x, y, w, h], _) in PADLOCK {
            assert!(x >= -1.0 && y >= -1.0 && x + w <= 6.0 && y + h <= 6.0);
        }
    }
}
