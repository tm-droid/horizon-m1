// M1 Alive: its names, its settings page, its random numbers and where each feature belongs.

pub const ID: &str = "m1_alive";
pub const TITLE: &str = "M1 Alive 0.1.0";
pub const DESCRIPTION: &str = "A livelier world: foam washing up beaches, birds far overhead, shooting stars, dust in dark caves and leaves behind a sprint.";

/// The features, as indexes into `FEATURES`.
pub const SHORE: usize = 0;
pub const BIRDS: usize = 1;
pub const STARS: usize = 2;
pub const DUST: usize = 3;
pub const LEAVES: usize = 4;
/// Each feature's setting and its label on the settings page, in the page's order.
pub const FEATURES: [(&str, &str); 5] = [
    ("shore_waves", "Shore Waves"),
    ("birds", "Birds"),
    ("shooting_stars", "Shooting Stars"),
    ("cave_dust", "Cave Dust"),
    ("leaf_litter", "Kicked-Up Leaves"),
];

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

/// A small generator (xorshift): the effects only need to look unplanned.
#[derive(Clone, Copy, Debug)]
pub struct Random(u32);

impl Random {
    pub const fn new(seed: u32) -> Self {
        // It never leaves 0.
        Self(if seed == 0 { 0x9E37_79B9 } else { seed })
    }

    /// The next number, 0 to 1.
    pub fn roll(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        f64::from(self.0) / f64::from(u32::MAX)
    }
}

/// Birds fly from morning to late afternoon in dry weather. `day` is the world's time.
pub fn bird_weather(day: i64, rain: f32) -> bool {
    (0..11_000).contains(&day.rem_euclid(24_000)) && rain < 0.05
}

/// Shooting stars need a dark, clear sky.
pub fn star_weather(day: i64, rain: f32) -> bool {
    (13_500..22_300).contains(&day.rem_euclid(24_000)) && rain < 0.05
}

/// Whether waves wash up in `biome`.
pub fn has_waves(biome: &str) -> bool {
    let name = biome.rsplit([':', '/']).next().unwrap_or(biome);
    name.contains("beach") || name.contains("ocean") || name == "stony_shore"
}

/// Dust hangs where no sky light comes and torches are few. `light` is (block, sky).
pub fn dusty(light: (u8, u8)) -> bool {
    light.1 == 0 && light.0 <= 10
}

/// How bright a surface looks, 0 to 1, by its (block, sky) light and how far the sky is
/// darkened (0 by day, 11 at night). Never quite black, as the world isn't.
pub fn brightness(light: (u8, u8), darken: i32) -> f32 {
    let sky = i32::from(light.1) - darken;
    let level = i32::from(light.0).max(sky).clamp(0, 15) as f32 / 15.0;
    0.12 + 0.88 * level / (4.0 - 3.0 * level)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn features_are_on_until_turned_off() {
        assert!(is_on(None) && is_on(Some("on")) && !is_on(Some("off")));
        assert!(is_on(Some(setting(true))) && !is_on(Some(setting(false))));
        let page: Vec<_> = buttons([true, false, true, true, true]).collect();
        assert_eq!(page.len(), FEATURES.len());
        assert_eq!(page[SHORE], "Shore Waves: ON");
        assert_eq!(page[BIRDS], "Birds: OFF");
    }

    #[test]
    fn the_indexes_match_their_settings() {
        let key = |i: usize| FEATURES[i].0;
        assert_eq!(
            [key(SHORE), key(BIRDS), key(STARS), key(DUST), key(LEAVES)],
            ["shore_waves", "birds", "shooting_stars", "cave_dust", "leaf_litter"]
        );
    }

    #[test]
    fn random_numbers_spread_over_0_to_1() {
        for seed in [0, 1, u32::MAX] {
            let mut random = Random::new(seed);
            let rolls: Vec<f64> = (0..10_000).map(|_| random.roll()).collect();
            assert!(rolls.iter().all(|r| (0.0..=1.0).contains(r)));
            let mean = rolls.iter().sum::<f64>() / 10_000.0;
            assert!((mean - 0.5).abs() < 0.02, "{mean}");
        }
    }

    #[test]
    fn birds_by_day_and_stars_by_night() {
        assert!(bird_weather(1_000, 0.0) && bird_weather(24_000 * 7 + 6_000, 0.0));
        assert!(!bird_weather(12_000, 0.0) && !bird_weather(18_000, 0.0));
        assert!(!bird_weather(6_000, 1.0));
        assert!(star_weather(18_000, 0.0) && star_weather(24_000 * 3 + 14_000, 0.0));
        assert!(!star_weather(18_000, 1.0) && !star_weather(6_000, 0.0));
        assert!(!star_weather(23_000, 0.0));
        assert!((0..24_000).all(|t| !(bird_weather(t, 0.0) && star_weather(t, 0.0))));
    }

    #[test]
    fn waves_belong_to_the_sea() {
        for biome in ["beach", "snowy_beach", "stony_shore", "ocean", "deep_lukewarm_ocean"] {
            assert!(has_waves(&format!("minecraft:{biome}")), "{biome}");
        }
        for biome in ["minecraft:river", "minecraft:swamp", "minecraft:desert", "ocean:plains"] {
            assert!(!has_waves(biome), "{biome}");
        }
    }

    #[test]
    fn dust_keeps_to_dark_caves() {
        assert!(dusty((0, 0)) && dusty((7, 0)));
        assert!(!dusty((14, 0)) && !dusty((0, 1)) && !dusty((0, 15)));
    }

    #[test]
    fn foam_is_dim_at_night_and_lit_by_torches() {
        let (day, night, torch) =
            (brightness((0, 15), 0), brightness((0, 15), 11), brightness((14, 15), 11));
        assert!((day - 1.0).abs() < 1.0e-6);
        assert!((0.12..0.35).contains(&night) && torch > 0.7);
        assert!((brightness((0, 0), 11) - 0.12).abs() < 1.0e-6);
    }
}
