// M1 Moments' place titles: which biome to name, when, and where the name goes.

/// Ticks inside a biome before its name shows.
const SETTLE: u64 = 40;
/// Ticks a biome is remembered for: five minutes.
const MEMORY: u64 = 6000;
/// The most biomes remembered.
const MOST: usize = 64;
/// The ticks a name fades in, stays and fades out.
const IN: f32 = 12.0;
const STAY: f32 = 45.0;
const OUT: f32 = 20.0;
/// The height of a line of text, in GUI pixels.
const LINE: f32 = 9.0;

/// The player's way through biomes.
#[derive(Debug, Default)]
pub struct Places {
    here: String,
    since: u64,
    /// `here` wasn't seen lately and is still to be named.
    fresh: bool,
    seen: Vec<(String, u64)>,
}

impl Places {
    pub const fn new() -> Self {
        Self { here: String::new(), since: 0, fresh: false, seen: Vec::new() }
    }

    /// Another dimension: what was seen stays known, and the next biome is a new visit.
    pub fn depart(&mut self) {
        self.here.clear();
        self.fresh = false;
    }

    /// The player is in `biome` at tick `now`: true when its name should show. `busy` keeps
    /// it for later.
    pub fn visit(&mut self, now: u64, biome: &str, busy: bool) -> bool {
        if self.here != biome {
            biome.clone_into(&mut self.here);
            self.since = now;
            self.fresh = !self.seen.iter().any(|(b, at)| b == biome && now - at < MEMORY);
        }
        if now - self.since < SETTLE {
            return false;
        }
        if self.fresh && busy {
            return false;
        }
        match self.seen.iter_mut().find(|(b, _)| b == biome) {
            Some(seen) => seen.1 = now,
            None => {
                if self.seen.len() >= MOST
                    && let Some(oldest) = (0..self.seen.len()).min_by_key(|i| self.seen[*i].1)
                {
                    self.seen.swap_remove(oldest);
                }
                self.seen.push((biome.to_owned(), now));
            }
        }
        std::mem::take(&mut self.fresh)
    }
}

/// Whether breath shows in `biome`.
pub fn is_snowy(biome: &str) -> bool {
    let path = biome.split_once(':').map_or(biome, |(_, path)| path);
    ["snow", "frozen", "ice_spikes"].iter().any(|cold| path.contains(cold))
        || matches!(path, "grove" | "jagged_peaks")
}

/// The game's translation key of `biome`, as `Util.makeDescriptionId` builds it.
pub fn key(biome: &str) -> String {
    let (namespace, path) = biome.split_once(':').unwrap_or(("minecraft", biome));
    format!("biome.{namespace}.{}", path.replace('/', "."))
}

/// A name for a biome its data pack gives no translation for: `mypack:deep/mossy_vale` is
/// "Mossy Vale".
pub fn plain_name(biome: &str) -> String {
    let path = biome.rsplit([':', '/']).next().unwrap_or(biome);
    let mut name = String::with_capacity(path.len());
    for word in path.split('_').filter(|w| !w.is_empty()) {
        if !name.is_empty() {
            name.push(' ');
        }
        let mut letters = word.chars();
        name.extend(letters.next().into_iter().flat_map(char::to_uppercase));
        name.push_str(letters.as_str());
    }
    name
}

/// A name's opacity `age` ticks after it began to show; `None` once it's over.
pub fn alpha(age: f32) -> Option<u8> {
    if !(0.0..IN + STAY + OUT).contains(&age) {
        return None;
    }
    let shown = (age / IN).min((IN + STAY + OUT - age) / OUT).clamp(0.0, 1.0);
    Some((shown * shown * (3.0 - 2.0 * shown) * 255.0) as u8)
}

/// How much larger than chat the name is drawn: about half as large again, in whole screen
/// pixels for a font pixel, so that it stays sharp at GUI scale `gui`.
pub fn scale(gui: f32) -> f32 {
    if gui >= 1.0 { (gui * 1.5).floor().max(1.0) / gui } else { 1.0 }
}

/// The top of the name on a screen `height` GUI pixels high with `bars` boss bars, for a name
/// `scale` times chat's size: under the bars and over vanilla's title. `None` without room.
pub fn top(height: f32, bars: usize, scale: f32) -> Option<f32> {
    // BossHealthOverlay: the first bar is at 12 and each takes 19, until a third of the screen.
    let mut under = 0.0;
    let mut y = 12.0;
    for _ in 0..bars {
        under = y + 5.0;
        y += 19.0;
        if y >= (height / 3.0).floor() {
            break;
        }
    }
    let top = (height * 0.2).round().max(under + 6.0);
    // Vanilla's title starts 40 above the middle.
    (top + LINE * scale <= height / 2.0 - 40.0).then_some(top)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Visits every fifth tick from `from` to `to`; the ticks at which a name shows.
    fn stay(places: &mut Places, biome: &str, from: u64, to: u64) -> Vec<u64> {
        (from..to).step_by(5).filter(|now| places.visit(*now, biome, false)).collect()
    }

    #[test]
    fn a_biome_is_named_once_after_two_seconds() {
        let mut places = Places::new();
        assert_eq!(stay(&mut places, "minecraft:plains", 100, 1000), [140]);
        assert_eq!(stay(&mut places, "minecraft:desert", 1000, 1200), [1040]);
        assert!(stay(&mut places, "minecraft:plains", 1200, 9000).is_empty());
    }

    #[test]
    fn a_biome_is_named_again_after_a_while() {
        let mut places = Places::new();
        stay(&mut places, "a", 0, 100);
        stay(&mut places, "b", 100, 6200);
        assert_eq!(stay(&mut places, "a", 6200, 6300), [6240]);
        // Seen to the last: only just left.
        assert!(stay(&mut places, "b", 6300, 6400).is_empty());
    }

    #[test]
    fn passing_through_names_nothing_and_counts_for_nothing() {
        let mut places = Places::new();
        assert!(stay(&mut places, "a", 0, 40).is_empty());
        assert_eq!(stay(&mut places, "b", 40, 100), [80]);
        assert_eq!(stay(&mut places, "a", 100, 200), [140]);
    }

    #[test]
    fn a_name_waits_for_a_free_screen() {
        let mut places = Places::new();
        for now in (0..200).step_by(5) {
            assert!(!places.visit(now, "a", true));
        }
        assert!(places.visit(200, "a", false));
        assert!(!places.visit(205, "a", false));
    }

    #[test]
    fn a_trip_to_another_dimension_is_remembered() {
        let mut places = Places::new();
        stay(&mut places, "a", 0, 100);
        places.depart();
        assert_eq!(stay(&mut places, "b", 100, 200), [140]);
        places.depart();
        assert!(stay(&mut places, "a", 200, 300).is_empty());
    }

    #[test]
    fn memory_is_bounded() {
        let mut places = Places::new();
        for i in 0..200 {
            stay(&mut places, &format!("b{i}"), i * 50, i * 50 + 50);
        }
        assert_eq!(places.seen.len(), MOST);
        assert!(places.seen.iter().any(|(b, _)| b == "b199"));
    }

    #[test]
    fn snowy_biomes_are_told_by_name() {
        for b in ["snowy_plains", "frozen_river", "ice_spikes", "grove", "jagged_peaks", "snowy_beach"] {
            assert!(is_snowy(&format!("minecraft:{b}")), "{b}");
        }
        for b in ["plains", "desert", "cold_ocean", "stony_peaks", "spicy_cove"] {
            assert!(!is_snowy(&format!("minecraft:{b}")), "{b}");
        }
        assert!(!is_snowy("snowpack:desert"));
    }

    #[test]
    fn names_come_from_the_id() {
        assert_eq!(key("minecraft:old_growth_pine_taiga"), "biome.minecraft.old_growth_pine_taiga");
        assert_eq!(key("pack:deep/vale"), "biome.pack.deep.vale");
        assert_eq!(plain_name("mypack:deep/mossy_vale"), "Mossy Vale");
        assert_eq!(plain_name("x:__"), "");
    }

    #[test]
    fn a_name_fades_in_and_out() {
        assert_eq!(alpha(0.0), Some(0));
        assert_eq!(alpha(30.0), Some(255));
        assert!(alpha(6.0) < alpha(9.0));
        assert!(alpha(70.0) < alpha(60.0));
        assert_eq!(alpha(77.0), None);
        assert_eq!(alpha(-1.0), None);
        assert_eq!(alpha(f32::NAN), None);
    }

    #[test]
    fn a_font_pixel_is_whole_screen_pixels() {
        for gui in 1..=8 {
            let gui = gui as f32;
            let pixels = scale(gui) * gui;
            assert!((pixels - pixels.round()).abs() < 1.0e-4);
            assert!((1.0..=1.5).contains(&scale(gui)));
        }
        assert_eq!(scale(2.0), 1.5);
        assert_eq!(scale(0.0), 1.0);
    }

    #[test]
    fn a_name_keeps_clear_of_bars_and_titles() {
        for height in [240.0, 270.0, 360.0, 540.0] {
            assert_eq!(top(height, 0, 1.5), Some(height * 0.2));
            for bars in 0..12 {
                if let Some(top) = top(height, bars, 1.5) {
                    let shown = (0..bars).take_while(|i| *i == 0 || 12 + 19 * i < height as usize / 3);
                    assert!(top >= shown.count() as f32 * 19.0 - 2.0);
                    assert!(top + 13.5 <= height / 2.0 - 40.0);
                }
            }
        }
        assert_eq!(top(240.0, 9, 1.5), None);
        assert_eq!(top(100.0, 0, 1.0), None);
    }
}
