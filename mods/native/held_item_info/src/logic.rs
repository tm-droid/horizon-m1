//! The line's text, kept apart from the game so it can be tested.
use mod_api::Tag;

pub const MAX_ENCHANTMENTS: usize = 6;
pub const COLOR: u32 = 0xFFE0_E0E0;

/// Enchantment ids and levels from a `minecraft:enchantments` component, in its order:
/// `{"minecraft:sharpness": 5}`, or the older `{levels: {...}}`.
pub fn enchantments(tag: &Tag) -> Vec<(String, i32)> {
    let map = match tag.get("levels") {
        Some(Tag::Compound(levels)) => levels,
        _ => match tag {
            Tag::Compound(map) => map,
            _ => return Vec::new(),
        },
    };
    map.iter()
        .filter_map(|(id, level)| {
            let level = match level {
                Tag::Int(v) => *v,
                Tag::Short(v) => i32::from(*v),
                Tag::Byte(v) => i32::from(*v),
                _ => return None,
            };
            Some((id.to_string_lossy(), level))
        })
        .take(MAX_ENCHANTMENTS)
        .collect()
}

/// The parts of the line: durability, count, then each enchantment's name and level.
pub fn details(
    count: u32,
    damage: u32,
    max_damage: u32,
    enchantments: impl IntoIterator<Item = String>,
) -> Vec<String> {
    let mut parts = Vec::new();
    if max_damage > 0 {
        parts.push(format!("{} / {}", max_damage.saturating_sub(damage), max_damage));
    }
    if count > 1 {
        parts.push(format!("×{count}"));
    }
    parts.extend(enchantments);
    parts
}

/// The lang key of an enchantment's name: `enchantment.minecraft.sharpness`.
pub fn name_key(id: &str) -> String {
    format!("enchantment.{}", id.replace(':', "."))
}

/// Cuts `text` to fit `available` GUI pixels, ending in `…`; none when not even that fits.
pub fn fit(text: String, available: f32, width: impl Fn(&str) -> f32) -> Option<String> {
    if width(&text) <= available {
        return Some(text);
    }
    if width("…") > available {
        return None;
    }
    let mut cut = text;
    while !cut.is_empty() && width(&format!("{cut}…")) > available {
        cut.pop();
    }
    cut.push('…');
    Some(cut)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn details_in_order() {
        let e = vec!["Sharpness V".to_owned()];
        assert_eq!(details(1, 61, 1561, e), ["1500 / 1561", "Sharpness V"]);
        assert_eq!(details(64, 0, 0, Vec::new()), ["×64"]);
        assert!(details(1, 0, 0, Vec::new()).is_empty());
    }

    #[test]
    fn reads_both_component_shapes() {
        let flat = Tag::compound([("minecraft:sharpness", Tag::Int(5))]);
        assert_eq!(enchantments(&flat), [("minecraft:sharpness".to_owned(), 5)]);
        let old = Tag::compound([("levels", flat.clone())]);
        assert_eq!(enchantments(&old), [("minecraft:sharpness".to_owned(), 5)]);
        assert!(enchantments(&Tag::Int(1)).is_empty());
        assert_eq!(name_key("minecraft:sharpness"), "enchantment.minecraft.sharpness");
    }

    #[test]
    fn fits_the_width() {
        let w = |s: &str| s.chars().count() as f32 * 6.0;
        assert_eq!(fit("abc".into(), 18.0, w), Some("abc".into()));
        assert_eq!(fit("abcdef".into(), 18.0, w), Some("ab…".into()));
        assert_eq!(fit("abc".into(), 5.0, w), None);
    }
}
