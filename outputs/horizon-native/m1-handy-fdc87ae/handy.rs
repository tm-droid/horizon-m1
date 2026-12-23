// M1 Handy: its names, its settings page and the decisions that need no engine types.

pub const ID: &str = "m1_handy";
pub const TITLE: &str = "M1 Handy 0.1.0";
pub const DESCRIPTION: &str = "Player heads on the locator bar, whole bundles in tooltips, guards against costly misclicks, and optional quick crafting and hotbar row swapping.";

/// The features, as indexes into `FEATURES`.
pub const HEADS: usize = 0;
pub const BUNDLES: usize = 1;
pub const STRIP: usize = 2;
pub const BUDDING: usize = 3;
pub const ENDER_CHEST: usize = 4;
pub const CRAFT: usize = 5;
pub const ROW: usize = 6;

pub struct Feature {
    pub key: &'static str,
    pub label: &'static str,
    /// Whether it runs until the player says otherwise.
    pub default: bool,
}

const fn feature(key: &'static str, label: &'static str, default: bool) -> Feature {
    Feature { key, label, default }
}

/// In the settings page's order.
pub const FEATURES: [Feature; 7] = [
    feature("locator_heads", "Locator Bar Heads", false),
    feature("full_bundles", "Full Bundle View", true),
    feature("guard_strip", "Guard: Stripping Logs", true),
    feature("guard_budding", "Guard: Budding Amethyst", true),
    feature("guard_ender_chest", "Guard: Ender Chests", true),
    feature("quick_craft", "Quick Craft (Ctrl/Cmd+Click)", false),
    feature("row_swap", "Hotbar Row Swap Key", false),
];

pub type Switches = [bool; FEATURES.len()];
pub const ALL_OFF: Switches = [false; FEATURES.len()];

/// A key that is bound to nothing.
pub const UNBOUND: &str = "key.keyboard.unknown";
/// The row swap key's name, label and default.
pub const ROW_KEY: [&str; 3] = ["swap_hotbar_row", "Swap Hotbar Row (in Inventory)", UNBOUND];

pub fn is_on(setting: Option<&str>, default: bool) -> bool {
    match setting {
        Some("on") => true,
        Some("off") => false,
        _ => default,
    }
}

pub fn setting(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

/// The settings page's buttons.
pub fn buttons(on: Switches) -> impl Iterator<Item = String> {
    FEATURES
        .iter()
        .zip(on)
        .map(|(feature, on)| format!("{}: {}", feature.label, if on { "ON" } else { "OFF" }))
}

// Guards.

/// A click that a guard stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guard {
    Strip,
    Budding,
    EnderChest,
}

impl Guard {
    pub fn feature(self) -> usize {
        match self {
            Self::Strip => STRIP,
            Self::Budding => BUDDING,
            Self::EnderChest => ENDER_CHEST,
        }
    }
    /// The action bar's line.
    pub fn message(self) -> &'static str {
        match self {
            Self::Strip => "Stripping blocked. Sneak to strip it anyway.",
            Self::Budding => "Breaking budding amethyst blocked. Sneak to break it anyway.",
            Self::EnderChest => "No Silk Touch: ender chest kept. Sneak to break it anyway.",
        }
    }
}

/// The guard on breaking `block`. In creative an ender chest drops nothing with any tool, so
/// Silk Touch does not matter there.
pub fn dig_guard(block: &str, silk_touch: bool, creative: bool) -> Option<Guard> {
    match block {
        "minecraft:budding_amethyst" => Some(Guard::Budding),
        "minecraft:ender_chest" if !silk_touch && !creative => Some(Guard::EnderChest),
        _ => None,
    }
}

/// Whether an axe's use on `block` would be stripping rather than scraping or unwaxing copper.
pub fn is_log(block: &str) -> bool {
    let name = block.split_once(':').map_or(block, |(_, name)| name);
    !name.starts_with("stripped_")
        && (["_log", "_wood", "_stem", "_hyphae"].iter().any(|end| name.ends_with(end))
            || name == "bamboo_block")
}

/// Ticks until the same line is said again under a held button. The action bar keeps one for 60.
const REPEAT: u32 = 40;

/// Whether a guard that was last said as `last` (what, and at which tick) speaks up at `now`.
pub fn speaks(last: Option<(Guard, u32)>, guard: Guard, now: u32) -> bool {
    last.is_none_or(|(said, at)| said != guard || now.wrapping_sub(at) >= REPEAT)
}

// Quick craft.

/// The crafting grid, by the counts of its stacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grid {
    Empty,
    /// One item in each used slot: the recipe can be crafted exactly once.
    Single,
    More,
}

impl Grid {
    pub fn of(counts: impl Iterator<Item = u32>) -> Self {
        counts.filter(|count| *count > 0).fold(Self::Empty, |grid, count| {
            if count > 1 || grid == Self::More { Self::More } else { Self::Single }
        })
    }
}

/// What a tick shows of the crafting screen.
#[derive(Clone, Copy, Debug)]
pub struct Bench {
    /// The menu the recipe was clicked in is still open.
    pub open: bool,
    /// A stack is on the cursor.
    pub carrying: bool,
    /// The result slot, as the server set it, has something in it.
    pub result: bool,
    /// The inventory takes the whole result.
    pub room: bool,
    pub grid: Grid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Idle,
    /// The recipe was asked for. The answer, once whole, has to hold for a tick more.
    Placed { answered: bool },
    /// The result was asked for.
    Taken,
}

/// Ticks the server has to answer, and to clear the grid.
const ANSWER: u8 = 40;
const CLEAR: u8 = 10;
/// Ticks between taking a result and the next recipe.
const REST: u8 = 4;

/// One craft: ask for the recipe, wait for the server to lay it out, take the result. It starts
/// on an empty grid, so the result it sees is the answer to its own request, and each use of the
/// grid makes one craft.
#[derive(Clone, Copy, Debug)]
pub struct Craft {
    stage: Stage,
    ticks: u8,
}

impl Craft {
    pub const IDLE: Self = Self { stage: Stage::Idle, ticks: 0 };

    pub fn placed() -> Self {
        Self { stage: Stage::Placed { answered: false }, ticks: 0 }
    }
    pub fn busy(self) -> bool {
        self.stage != Stage::Idle
    }
    /// Another recipe is clicked. False once the result was asked for; before that the craft ends.
    pub fn give_up(&mut self) -> bool {
        if self.stage == Stage::Taken {
            return false;
        }
        *self = Self::IDLE;
        true
    }
    /// A client tick. True when the result is to be taken now, once.
    pub fn tick(&mut self, bench: Bench) -> bool {
        self.ticks = self.ticks.saturating_add(1);
        match self.stage {
            Stage::Idle => {}
            // The player closed the menu or took over: what is laid out stays theirs.
            _ if !bench.open || bench.carrying => *self = Self::IDLE,
            Stage::Placed { answered } => {
                if bench.grid == Grid::More || self.ticks > ANSWER {
                    *self = Self::IDLE;
                } else if !bench.result || bench.grid != Grid::Single {
                    self.stage = Stage::Placed { answered: false };
                } else if !answered {
                    self.stage = Stage::Placed { answered: true };
                } else if bench.room {
                    *self = Self { stage: Stage::Taken, ticks: 0 };
                    return true;
                } else {
                    *self = Self::IDLE;
                }
            }
            Stage::Taken => {
                let clear = bench.grid == Grid::Empty && !bench.result;
                if (clear && self.ticks >= REST) || self.ticks > CLEAR {
                    *self = Self::IDLE;
                }
            }
        }
        false
    }
}

// Hotbar row swap.

pub const HOTBAR: usize = 9;
/// The inventory row above the hotbar.
pub const ROW_ABOVE: usize = 27;

/// A swap of the hotbar and the row above it: one number-key swap every other tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowSwap {
    /// The hotbar slot next in line, `HOTBAR` when there is none.
    next: usize,
    wait: bool,
}

impl RowSwap {
    pub const IDLE: Self = Self { next: HOTBAR, wait: false };

    pub fn start() -> Self {
        Self { next: 0, wait: false }
    }
    pub fn busy(self) -> bool {
        self.next < HOTBAR
    }
    /// A client tick: the hotbar slot to swap now. `differs` says whether a hotbar slot and the
    /// one above it hold different stacks.
    pub fn tick(&mut self, ready: bool, differs: impl Fn(usize) -> bool) -> Option<usize> {
        if !ready {
            *self = Self::IDLE;
            return None;
        }
        if std::mem::take(&mut self.wait) {
            return None;
        }
        let slot = (self.next..HOTBAR).find(|slot| differs(*slot));
        self.next = slot.map_or(HOTBAR, |slot| slot + 1);
        self.wait = self.busy();
        slot
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_fall_back_to_each_default() {
        assert!(is_on(None, true));
        assert!(!is_on(None, false));
        assert!(!is_on(Some("off"), true));
        assert!(is_on(Some(setting(true)), false));
        assert!(!is_on(Some("garbage"), false));
        let defaults = FEATURES.map(|f| f.default);
        assert_eq!(defaults, [false, true, true, true, true, false, false]);
    }

    #[test]
    fn the_page_has_a_button_for_each_feature() {
        let mut on = ALL_OFF;
        on[HEADS] = true;
        let labels: Vec<String> = buttons(on).collect();
        assert_eq!(labels.len(), FEATURES.len());
        assert_eq!(labels[HEADS], "Locator Bar Heads: ON");
        assert_eq!(labels[ROW], "Hotbar Row Swap Key: OFF");
        assert_eq!(FEATURES[CRAFT].key, "quick_craft");
        assert_eq!(FEATURES[Guard::EnderChest.feature()].key, "guard_ender_chest");
        assert_eq!(FEATURES[Guard::Budding.feature()].key, "guard_budding");
        assert_eq!(FEATURES[Guard::Strip.feature()].key, "guard_strip");
    }

    #[test]
    fn only_costly_blocks_are_guarded() {
        assert_eq!(dig_guard("minecraft:budding_amethyst", true, true), Some(Guard::Budding));
        assert_eq!(dig_guard("minecraft:ender_chest", false, false), Some(Guard::EnderChest));
        assert_eq!(dig_guard("minecraft:ender_chest", true, false), None);
        assert_eq!(dig_guard("minecraft:ender_chest", false, true), None);
        assert_eq!(dig_guard("minecraft:amethyst_block", false, false), None);
        assert_eq!(dig_guard("minecraft:chest", false, false), None);
    }

    #[test]
    fn logs_are_told_from_copper() {
        for log in ["minecraft:oak_log", "minecraft:oak_wood", "minecraft:crimson_stem"] {
            assert!(is_log(log), "{log}");
        }
        for log in ["minecraft:warped_hyphae", "minecraft:bamboo_block", "mymod:fig_log"] {
            assert!(is_log(log), "{log}");
        }
        for other in ["minecraft:stripped_oak_log", "minecraft:waxed_copper_block", "", ":"] {
            assert!(!is_log(other), "{other}");
        }
    }

    #[test]
    fn a_held_button_does_not_repeat_the_line() {
        assert!(speaks(None, Guard::Strip, 5));
        assert!(!speaks(Some((Guard::Strip, 5)), Guard::Strip, 6));
        assert!(speaks(Some((Guard::Strip, 5)), Guard::Budding, 6));
        assert!(speaks(Some((Guard::Strip, 5)), Guard::Strip, 45));
        // The tick count wraps.
        assert!(!speaks(Some((Guard::Strip, u32::MAX)), Guard::Strip, 3));
    }

    #[test]
    fn the_grid_counts_its_stacks() {
        assert_eq!(Grid::of([0, 0].into_iter()), Grid::Empty);
        assert_eq!(Grid::of([1, 0, 1].into_iter()), Grid::Single);
        assert_eq!(Grid::of([2, 1].into_iter()), Grid::More);
        assert_eq!(Grid::of([1, 2, 1].into_iter()), Grid::More);
    }

    const WAITING: Bench =
        Bench { open: true, carrying: false, result: false, room: true, grid: Grid::Empty };
    const READY: Bench = Bench { result: true, grid: Grid::Single, ..WAITING };

    #[test]
    fn a_craft_waits_for_the_answer_and_takes_once() {
        let mut craft = Craft::placed();
        for _ in 0..5 {
            assert!(!craft.tick(WAITING));
        }
        // Half an answer is none.
        assert!(!craft.tick(Bench { grid: Grid::Single, ..WAITING }));
        assert!(!craft.tick(Bench { result: true, ..WAITING }));
        assert!(!craft.tick(READY));
        assert!(craft.tick(READY));
        // A correction that shows the recipe again takes nothing more.
        for _ in 0..30 {
            assert!(!craft.tick(READY));
        }
        assert!(!craft.busy());
    }

    #[test]
    fn a_craft_rests_before_the_next() {
        let mut craft = Craft::placed();
        craft.tick(READY);
        assert!(craft.tick(READY));
        for _ in 0..REST - 1 {
            craft.tick(WAITING);
            assert!(craft.busy());
        }
        craft.tick(WAITING);
        assert!(!craft.busy());
    }

    #[test]
    fn a_craft_gives_up_without_taking() {
        let stops = [
            Bench { open: false, ..READY },
            Bench { carrying: true, ..READY },
            // Two crafts' worth: a quick move would make both.
            Bench { grid: Grid::More, ..READY },
        ];
        for stop in stops {
            let mut craft = Craft::placed();
            craft.tick(READY);
            assert!(!craft.tick(stop));
            assert!(!craft.busy());
        }
        // No room: the result waits in its slot.
        let mut craft = Craft::placed();
        let full = Bench { room: false, ..READY };
        assert!(!craft.tick(full) && !craft.tick(full) && !craft.busy());
        // No answer.
        let mut craft = Craft::placed();
        for _ in 0..=ANSWER {
            assert!(craft.busy());
            assert!(!craft.tick(WAITING));
        }
        assert!(!craft.busy());
        let mut idle = Craft::IDLE;
        assert!(!idle.tick(READY));
    }

    #[test]
    fn a_row_swap_clicks_each_slot_once_at_a_pace() {
        let mut swap = RowSwap::start();
        let clicks: Vec<Option<usize>> = (0..20).map(|_| swap.tick(true, |_| true)).collect();
        assert!(clicks.windows(2).all(|two| two[0].is_none() || two[1].is_none()));
        let slots: Vec<usize> = clicks.into_iter().flatten().collect();
        assert_eq!(slots, (0..HOTBAR).collect::<Vec<_>>());
        assert!(!swap.busy());
    }

    #[test]
    fn a_row_swap_skips_equal_slots_and_stops() {
        let mut swap = RowSwap::start();
        assert_eq!(swap.tick(true, |slot| slot == 4), Some(4));
        assert_eq!(swap.tick(true, |slot| slot == 4), None);
        assert!(swap.busy());
        assert_eq!(swap.tick(true, |_| false), None);
        assert!(!swap.busy());
        let mut swap = RowSwap::start();
        swap.tick(true, |_| true);
        assert_eq!(swap.tick(false, |_| true), None);
        assert_eq!(swap, RowSwap::IDLE);
        assert_eq!(swap.tick(true, |_| true), None);
    }

    #[test]
    fn another_recipe_ends_a_craft_until_its_result_is_asked_for() {
        let mut craft = Craft::placed();
        assert!(craft.give_up() && !craft.busy());
        let mut craft = Craft { stage: Stage::Taken, ticks: 0 };
        assert!(!craft.give_up() && craft.busy());
    }
}
