// M1 Moments: its names, its settings page, chat mentions and which animals like a pat.

pub const ID: &str = "m1_moments";
pub const TITLE: &str = "M1 Moments 0.1.0";
pub const DESCRIPTION: &str = "Thunder that arrives late, blasts you feel, banking elytra flight, cold breath, petting animals, place names and a sound when chat says your name.";

/// The features, as indexes into `FEATURES`.
pub const THUNDER: usize = 0;
pub const EARS: usize = 1;
pub const KICK: usize = 2;
pub const BANK: usize = 3;
pub const BODY: usize = 4;
pub const PETS: usize = 5;
pub const PLACES: usize = 6;
pub const MENTION: usize = 7;
/// Each feature's setting and its label on the settings page, in the page's order.
pub const FEATURES: [(&str, &str); 8] = [
    ("distant_thunder", "Distant Thunder"),
    ("blast_hearing", "Muffled Hearing After Blasts"),
    ("blast_kick", "Camera Kick From Blasts"),
    ("elytra_banking", "Elytra Banking"),
    ("body_effects", "Breath, Drips and Sparks"),
    ("pet_animals", "Pet Animals"),
    ("place_titles", "Place Titles"),
    ("chat_mention", "Chat Mention Sound"),
];

/// The petting key's name, label and default.
pub const PET_KEY: [&str; 3] = ["pet", "Pet Animal", "key.keyboard.y"];
/// How far a hand reaches, in blocks.
pub const PET_REACH: f64 = 3.0;
/// Ticks between two pats.
pub const PET_WAIT: u64 = 15;
/// Ticks between two mention sounds.
pub const MENTION_WAIT: u64 = 100;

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

/// `line` without legacy formatting codes (`§a`), in lower case.
fn bare(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '§' {
            chars.next();
        } else {
            out.extend(c.to_lowercase());
        }
    }
    out
}

/// Whether someone else's `line` has `name` in it as a whole word. A line that starts with
/// `<name>` is the player's own. Where the server doesn't say who wrote it (`unsigned`), so is
/// one with the name before its first `:`, `>` or `»`, as in `[VIP] name: hi`.
pub fn mentions(line: &str, name: &str, unsigned: bool) -> bool {
    let (line, name) = (bare(line), bare(name));
    if name.is_empty() || line.strip_prefix('<').is_some_and(|l| own(l, &name)) {
        return false;
    }
    if unsigned
        && let Some((writer, _)) = line.split_once([':', '>', '»'])
        && has_word(writer, &name)
    {
        return false;
    }
    has_word(&line, &name)
}

fn has_word(line: &str, name: &str) -> bool {
    let part = |c: char| c.is_alphanumeric() || c == '_';
    line.match_indices(name).any(|(at, _)| {
        !line[..at].chars().next_back().is_some_and(part)
            && !line[at + name.len()..].chars().next().is_some_and(part)
    })
}

fn own(line: &str, name: &str) -> bool {
    line.strip_prefix(name).is_some_and(|rest| rest.starts_with('>'))
}

/// The happy sound of an animal that can be petted: its key in the species' sound set, and the
/// event itself for a species without one. `None` for everything that isn't a friendly animal.
pub fn happy_sound(kind: &str) -> Option<(&'static str, &'static str)> {
    let sound = |event| Some(("ambient", event));
    match kind.strip_prefix("minecraft:")? {
        "cat" => Some(("purr", "entity.cat.purr")),
        "wolf" => Some(("pant", "entity.wolf.pant")),
        "ocelot" => sound("entity.ocelot.ambient"),
        "fox" => sound("entity.fox.ambient"),
        "rabbit" => sound("entity.rabbit.ambient"),
        "cow" | "mooshroom" => sound("entity.cow.ambient"),
        "sheep" => sound("entity.sheep.ambient"),
        "pig" => sound("entity.pig.ambient"),
        "chicken" => sound("entity.chicken.ambient"),
        "goat" => sound("entity.goat.ambient"),
        "horse" => sound("entity.horse.ambient"),
        "donkey" => sound("entity.donkey.ambient"),
        "mule" => sound("entity.mule.ambient"),
        "llama" | "trader_llama" => sound("entity.llama.ambient"),
        "camel" => sound("entity.camel.ambient"),
        "parrot" => sound("entity.parrot.ambient"),
        "panda" => sound("entity.panda.ambient"),
        "turtle" => sound("entity.turtle.ambient_land"),
        "axolotl" => sound("entity.axolotl.idle_air"),
        "bee" => sound("entity.bee.pollinate"),
        "allay" => sound("entity.allay.ambient_without_item"),
        "sniffer" => sound("entity.sniffer.happy"),
        "happy_ghast" => sound("entity.happy_ghast.ambient"),
        "strider" => sound("entity.strider.happy"),
        "armadillo" => sound("entity.armadillo.ambient"),
        "frog" => sound("entity.frog.ambient"),
        "dolphin" => sound("entity.dolphin.play"),
        _ => None,
    }
}

/// Where a pat's three hearts rise from: over the upper half of a box from `low` to `high`.
pub fn hearts(low: [f64; 3], high: [f64; 3]) -> [[f64; 3]; 3] {
    let at = |x: f64, y: f64, z: f64| {
        let f = [x, y, z];
        std::array::from_fn(|i| low[i] + (high[i] - low[i]) * f[i])
    };
    [at(0.15, 0.85, 0.4), at(0.55, 1.1, 0.8), at(0.85, 0.7, 0.25)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn features_are_on_until_turned_off() {
        assert!(is_on(None));
        assert!(is_on(Some(setting(true))));
        assert!(!is_on(Some(setting(false))));
    }

    #[test]
    fn the_page_has_a_button_for_each_feature() {
        let mut on = [true; FEATURES.len()];
        on[KICK] = false;
        let labels: Vec<String> = buttons(on).collect();
        assert_eq!(labels.len(), FEATURES.len());
        assert_eq!(labels[THUNDER], "Distant Thunder: ON");
        assert_eq!(labels[KICK], "Camera Kick From Blasts: OFF");
        assert_eq!(labels[MENTION], "Chat Mention Sound: ON");
    }

    #[test]
    fn settings_have_their_own_names() {
        for (i, (key, _)) in FEATURES.iter().enumerate() {
            assert!(FEATURES[i + 1..].iter().all(|(other, _)| other != key));
        }
    }

    #[test]
    fn a_name_counts_as_a_whole_word() {
        assert!(mentions("<Bob> hey Steve!", "Steve", false));
        assert!(mentions("<Bob> STEVE, come", "Steve", false));
        assert!(mentions("<Bob> @steve", "Steve", false));
        assert!(mentions("Bob: §aSteve§r look", "Steve", false));
        assert!(mentions("<Bob> Steves? no, Steve", "Steve", false));
        assert!(!mentions("<Bob> Steven is here", "Steve", false));
        assert!(!mentions("<Bob> xX_Steve", "Steve", false));
        assert!(!mentions("<Bob> hello", "Steve", false));
        assert!(!mentions("<Bob> hello", "", false));
    }

    #[test]
    fn names_and_lines_in_any_script_are_safe() {
        assert!(mentions("<Боб> привет Ёж", "ёж", false));
        assert!(!mentions("ёжик", "Ёж", false));
        assert!(!mentions("§", "Steve", false));
        assert!(mentions("İ Steve", "Steve", false));
    }

    #[test]
    fn the_players_own_line_is_not_a_mention() {
        assert!(!mentions("<Steve> I am Steve", "Steve", false));
        assert!(mentions("<Steven> hi Steve", "Steve", false));
    }

    #[test]
    fn only_friendly_animals_are_petted() {
        assert_eq!(happy_sound("minecraft:cat"), Some(("purr", "entity.cat.purr")));
        assert!(happy_sound("minecraft:mooshroom").is_some());
        for kind in ["minecraft:zombie", "minecraft:player", "minecraft:villager", "cat", ""] {
            assert_eq!(happy_sound(kind), None, "{kind}");
        }
    }

    #[test]
    fn hearts_rise_around_the_animal() {
        let (low, high) = ([10.0, 64.0, -5.0], [11.0, 65.0, -4.0]);
        for [x, y, z] in hearts(low, high) {
            assert!((10.0..=11.0).contains(&x) && (-5.0..=-4.0).contains(&z));
            assert!((64.5..=65.2).contains(&y));
        }
    }

    #[test]
    fn an_unsigned_line_with_the_name_in_front_is_ones_own() {
        assert!(!mentions("[VIP] Steve: hi", "Steve", true));
        assert!(!mentions("§aSteve §7» hi Steve", "Steve", true));
        assert!(mentions("[VIP] Bob: Steve: come", "Steve", true));
        assert!(mentions("Bob » hi Steve", "Steve", true));
        assert!(mentions("Steve: look", "Steve", false));
    }
}
