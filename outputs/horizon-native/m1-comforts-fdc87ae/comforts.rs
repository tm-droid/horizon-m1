// M1 Comforts: its names, its settings page and the decisions that need no engine types.

pub const ID: &str = "m1_comforts";
pub const TITLE: &str = "M1 Comforts 0.1.0";
pub const DESCRIPTION: &str = "Shulker box previews, items that slide between slots, smooth steps and a key that turns the shader pack off and on.";

/// The features, as indexes into `FEATURES`.
pub const PREVIEW: usize = 0;
pub const SLIDES: usize = 1;
pub const STEPS: usize = 2;
pub const SHADER: usize = 3;
/// Each feature's setting and its label on the settings page, in the page's order.
pub const FEATURES: [(&str, &str); 4] = [
    ("container_preview", "Shulker Box Preview"),
    ("smooth_items", "Smooth Item Movement"),
    ("smooth_step", "Smooth Step"),
    ("shader_key", "Shader On/Off Key"),
];

/// The shader key's name, label and default.
pub const SHADER_KEY: [&str; 3] = ["toggle_shader", "Shader On/Off", "key.keyboard.k"];
/// The setting that holds the last shader pack picked.
pub const LAST_SHADER: &str = "last_shader";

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

/// A slot's side in GUI pixels.
pub const SLOT: f32 = 18.0;
/// The slots of a vanilla shulker box.
pub const BOX_SLOTS: usize = 27;
/// The most rows a preview shows.
pub const MAX_ROWS: usize = 9;

/// The slots of the other vanilla blocks that keep items.
pub fn vanilla_slots(name: &str) -> usize {
    match name {
        "hopper" => 5,
        "dispenser" | "dropper" | "crafter" => 9,
        "barrel" | "chest" | "trapped_chest" => BOX_SLOTS,
        name if name.ends_with("copper_chest") => BOX_SLOTS,
        // The grid grows to its last item.
        _ => 1,
    }
}

/// A box's slots as its own screen shows them: rows of nine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    pub columns: usize,
    pub rows: usize,
}

impl Grid {
    /// The grid of a box with `slots` slots, whose last item is in slot `last`.
    pub fn of(slots: usize, last: usize) -> Self {
        // A box of a mod or a custom item can hold more than fits on the screen.
        let slots = slots.max(last + 1).min(9 * MAX_ROWS);
        Self { columns: slots.min(9), rows: slots.div_ceil(9) }
    }
    pub fn size(self) -> [f32; 2] {
        [self.columns as f32 * SLOT, self.rows as f32 * SLOT]
    }
    /// Slot `slot`'s corner in the grid.
    pub fn at(self, slot: usize) -> [f32; 2] {
        [(slot % self.columns) as f32 * SLOT, (slot / self.columns) as f32 * SLOT]
    }
}

/// What the shader key does.
#[derive(Debug, PartialEq, Eq)]
pub enum Toggle<'a> {
    Off,
    /// Back on, with this pack.
    On(&'a str),
    /// No pack was ever picked.
    Nothing,
}

pub fn toggle<'a>(picked: &str, last: &'a str) -> Toggle<'a> {
    if !picked.is_empty() {
        Toggle::Off
    } else if last.is_empty() {
        Toggle::Nothing
    } else {
        Toggle::On(last)
    }
}

/// A pack's name as the action bar shows it: no `.zip`, and no `horizon:` of an identity.
pub fn pack_name(name: &str) -> &str {
    let name = name.strip_prefix("horizon:").unwrap_or(name);
    match name.len().checked_sub(4).and_then(|end| name.split_at_checked(end)) {
        Some((stem, end)) if !stem.is_empty() && end.eq_ignore_ascii_case(".zip") => stem,
        _ => name,
    }
}

/// Which of a tooltip's lines list a box's contents, given how many items its first stacks hold
/// (vanilla names five, then says how many more there are): the grid shows them all. The name on
/// the first line is never one of them.
pub fn listed(lines: &[String], counts: &[String]) -> Option<std::ops::Range<usize>> {
    let shown = counts.len().min(5);
    if shown == 0 {
        return None;
    }
    let names = |at: usize| {
        lines[at..at + shown]
            .iter()
            .zip(counts)
            .all(|(line, count)| line.split(' ').next() == Some(count))
    };
    let start = (1..(lines.len() + 1).saturating_sub(shown)).find(|&at| names(at))?;
    let more = usize::from(counts.len() > 5 && start + shown < lines.len());
    Some(start..start + shown + more)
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
        let labels: Vec<String> = buttons([true, false, true, true]).collect();
        assert_eq!(labels.len(), FEATURES.len());
        assert_eq!(labels[PREVIEW], "Shulker Box Preview: ON");
        assert_eq!(labels[SLIDES], "Smooth Item Movement: OFF");
    }

    #[test]
    fn a_vanilla_box_is_nine_by_three() {
        let grid = Grid::of(BOX_SLOTS, 0);
        assert_eq!(grid, Grid { columns: 9, rows: 3 });
        assert_eq!(grid.size(), [162.0, 54.0]);
        assert_eq!(grid.at(0), [0.0, 0.0]);
        assert_eq!(grid.at(26), [144.0, 36.0]);
    }

    #[test]
    fn other_boxes_have_their_own_size() {
        assert_eq!(Grid::of(5, 2), Grid { columns: 5, rows: 1 });
        assert_eq!(Grid::of(54, 2), Grid { columns: 9, rows: 6 });
        assert_eq!(Grid::of(BOX_SLOTS, 40), Grid { columns: 9, rows: 5 });
    }

    #[test]
    fn the_key_turns_the_last_pack_off_and_on() {
        assert_eq!(toggle("a.zip", "b.zip"), Toggle::Off);
        assert_eq!(toggle("", "a.zip"), Toggle::On("a.zip"));
        assert_eq!(toggle("", ""), Toggle::Nothing);
    }

    #[test]
    fn a_boxs_list_is_found_after_its_name() {
        let own = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let counts = own(&["1", "2", "3", "4", "5", "6"]);
        let lines = own(&["3 Boxes", "1 x A", "2 x B", "3 x C", "4 x D", "5 x E", "and 1 more...", "Minecraft"]);
        assert_eq!(listed(&lines, &counts), Some(1..7));
        assert_eq!(listed(&own(&["1 x A", "Lore", "1 x A"]), &counts[..1]), Some(2..3));
        assert_eq!(listed(&own(&["Box", "Lore"]), &counts), None);
        assert_eq!(listed(&own(&["Box"]), &counts[..1]), None);
        assert_eq!(listed(&own(&["Box", "1 x A"]), &[]), None);
        // 12 is not 1.
        assert_eq!(listed(&own(&["Box", "12 x A"]), &counts[..1]), None);
    }

    #[test]
    fn pack_names_read_as_names() {
        assert_eq!(pack_name("Complementary_r5.ZIP"), "Complementary_r5");
        assert_eq!(pack_name("horizon:warm"), "warm");
        assert_eq!(pack_name("folder"), "folder");
        assert_eq!(pack_name(".zip"), ".zip");
        assert_eq!(pack_name("é.z"), "é.z");
    }
}
