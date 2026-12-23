// M1 Handy's side of the game: reads `Game`, keeps the mod's state and acts through the game's
// own clicks. The state is the window thread's; servers run on threads of their own, where every
// feature stays off.

use super::m1_handy::{
    self as handy, ALL_OFF, BUNDLES, Bench, CRAFT, Craft, FEATURES, Grid, Guard, HEADS, ID,
    ROW, ROW_ABOVE, ROW_KEY, RowSwap, Switches,
};
use super::native_hooks::NativeMod;
use super::remote::m1_handy_remote;
use super::{Game, Screen};
use horizon_client::first_person::Hand;
use horizon_client::hud::HudBatch;
use horizon_client::item_tooltip::{TooltipDisplay, m1_handy_bundles as bundles};
use horizon_client::items::ItemStack;
use horizon_client::locator_bar::m1_handy_dots as dots;
use horizon_client::menu::Input;
use horizon_client::spear::Kinetic;
use horizon_client::text::Text;
use std::cell::Cell;
use std::ops::ControlFlow;

thread_local! {
    /// The features that run: all off until the first client tick, and with the mod turned off.
    static ON: Cell<Switches> = const { Cell::new(ALL_OFF) };
    /// The settings page's switches, once read.
    static CHOSEN: Cell<Option<Switches>> = const { Cell::new(None) };
    /// Client ticks, wrapping.
    static NOW: Cell<u32> = const { Cell::new(0) };
    /// The guard last heard from, and when.
    static SAID: Cell<Option<(Guard, u32)>> = const { Cell::new(None) };
    /// The click being handled asks for a quick craft.
    static ARMED: Cell<bool> = const { Cell::new(false) };
    static CRAFTING: Cell<Craft> = const { Cell::new(Craft::IDLE) };
    /// The menu the craft started in: its window and its grid's side.
    static BENCH: Cell<(i32, usize)> = const { Cell::new((0, 0)) };
    static SWAPPING: Cell<RowSwap> = const { Cell::new(RowSwap::IDLE) };
}

fn on(feature: usize) -> bool {
    ON.get()[feature]
}

fn chosen(game: &Game<'_>) -> Switches {
    CHOSEN.get().unwrap_or_else(|| {
        let read =
            FEATURES.map(|f| handy::is_on(game.native_setting(ID, f.key).as_deref(), f.default));
        CHOSEN.set(Some(read));
        read
    })
}

/// The end of a client tick. Splitscreen's guest shares this thread, so it has none of the
/// features that act.
pub(super) fn tick(game: &mut Game<'_>) {
    if game.options.split_guest || !game.native_window() {
        return;
    }
    let switches = if game.native_on(ID) { chosen(game) } else { ALL_OFF };
    ON.set(switches);
    dots::set(switches[HEADS]);
    bundles::set(switches[BUNDLES]);
    NOW.set(NOW.get().wrapping_add(1));
    ARMED.set(false);
    if CRAFTING.get().busy() {
        craft_tick(game);
    }
    if SWAPPING.get().busy() {
        swap_tick(game);
    }
}

// Options > Mods.

pub(super) fn list(mods: &mut Vec<NativeMod>) {
    mods.push(NativeMod {
        id: ID.to_owned(),
        title: handy::TITLE.to_owned(),
        description: handy::DESCRIPTION.to_owned(),
        keys: vec![ROW_KEY.map(str::to_owned)],
    });
}

pub(super) fn settings(game: &Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    if mod_id == ID {
        buttons.extend(handy::buttons(chosen(game)));
    }
}

pub(super) fn settings_click(game: &Game<'_>, mod_id: &str, button: usize) {
    if mod_id != ID {
        return;
    }
    let mut switches = chosen(game);
    if let (Some(switch), Some(feature)) = (switches.get_mut(button), FEATURES.get(button)) {
        *switch = !*switch;
        game.native_set_setting(ID, feature.key, handy::setting(*switch));
        CHOSEN.set(Some(switches));
    }
}

// Locator bar heads.

/// The bar's layer is drawn: heads go over the dots of the players whose skins are here.
pub(super) fn layer_drawn(game: &Game<'_>, layer: &str, batch: &mut HudBatch) {
    if layer == "minecraft:contextual_info_bar" && on(HEADS) {
        dots::drain(|dot| m1_handy_remote::draw_head(game, batch, dot.player, dot.head()));
    }
}

// Full bundle view.

/// Makes a big bundle's tooltip as wide as its grid, with an empty component one pixel high. A
/// container's tooltip is left to the mods that preview containers.
pub(super) fn bundle_width(stack: &ItemStack, size: &mut Option<[f32; 2]>) {
    if size.is_some() || !on(BUNDLES) {
        return;
    }
    let Some(data) = stack.data() else {
        return;
    };
    if data.bundle_contents.is_empty() || !data.container.is_empty() {
        return;
    }
    let width = bundles::Grid::of(data.bundle_contents.len(), true).width();
    if width > bundles::VANILLA_WIDTH
        && TooltipDisplay::for_stack(stack).shows("minecraft:bundle_contents")
    {
        *size = Some([width, 1.0]);
    }
}

// Guards.

/// Before an attack or a use acts, and on every tick of a held attack: nothing has been sent yet.
pub(super) fn interaction(
    game: &mut Game<'_>,
    button: i32,
    hand: Hand,
    swing: &mut bool,
    canceled: &mut bool,
) {
    if *canceled || game.options.split_guest || game.remote.is_none() {
        return;
    }
    let guard = match button {
        0 => attack_guard(game),
        1 => use_guard(game, hand),
        _ => None,
    };
    let Some(guard) = guard.filter(|guard| on(guard.feature())) else {
        return;
    };
    if m1_handy_remote::sneaking(game) {
        return;
    }
    *canceled = true;
    *swing = false;
    // A dig that was running, of this block or the last one, ends as if the button was let go.
    if button == 0 && game.stop_remote_mining() {
        game.mining = None;
    }
    let now = NOW.get();
    if handy::speaks(SAID.get(), guard, now) {
        SAID.set(Some((guard, now)));
        game.native_client_action_bar(Text::from(guard.message()), false);
    }
}

fn attack_guard(game: &Game<'_>) -> Option<Guard> {
    if !on(handy::BUDDING) && !on(handy::ENDER_CHEST) {
        return None;
    }
    let hit = game.pick()?;
    let held = game.held();
    let silk_touch = held.is_some_and(|s| s.enchantment_level("minecraft:silk_touch") > 0);
    let guard = handy::dig_guard(&game.block_name(hit.pos), silk_touch, game.creative)?;
    // Only an attack that would dig: not one on an entity, a spear's jab, a sword in creative,
    // or a click that adventure mode refuses anyway.
    let digs = game.may_build()
        && !held.is_some_and(|s| Kinetic::of(&s.item).is_some())
        && game.items().can_destroy_block(held, game.creative)
        && !game.entity_targeted();
    digs.then_some(guard)
}

fn use_guard(game: &Game<'_>, hand: Hand) -> Option<Guard> {
    if !on(handy::STRIP) {
        return None;
    }
    let hit = game.pick()?;
    if !handy::is_log(&game.block_name(hit.pos)) {
        return None;
    }
    let stack = match hand {
        Hand::Main => game.inventory.get(game.selected)?.as_ref()?,
        Hand::Off => game.offhand.as_ref()?,
    };
    // The game's own answer, which is also none when an off-hand shield goes up instead.
    game.block_transform(stack, hit.pos, hit.face)?;
    (game.may_build() && !game.remote_use_targets_entity()).then_some(Guard::Strip)
}

// Quick craft.

/// A click while a recipe book may be open. On macOS Control and a click is a right click unless
/// that option is off, so Command works too.
pub(super) fn book_click(game: &Game<'_>, right: bool) {
    let held = game.modifiers.control_key() || game.modifiers.super_key();
    ARMED.set(on(CRAFT) && !right && held && !game.options.split_guest);
}

/// Before a recipe is asked for. `Break` while a craft is under way: another recipe in the grid
/// would pass for its answer.
pub(super) fn place(
    game: &Game<'_>,
    crafting: bool,
    craftable: bool,
    use_max: bool,
) -> ControlFlow<()> {
    if game.options.split_guest {
        return ControlFlow::Continue(());
    }
    let mut craft = CRAFTING.get();
    if craft.busy() {
        // While the result is on its way another recipe has to wait. Before that the click
        // stands, as an ordinary one: a late answer could pass for a second craft's.
        ARMED.set(false);
        let goes = craft.give_up();
        CRAFTING.set(craft);
        return if goes { ControlFlow::Continue(()) } else { ControlFlow::Break(()) };
    }
    if ARMED.take()
        && crafting
        && craftable
        && !use_max
        && let Some(remote) = &game.remote
        && remote.craft_result.is_none()
        && game.carried.is_none()
        && grid(game) == Grid::Empty
    {
        BENCH.set((game.remote_menu_id(), game.craft_size));
        CRAFTING.set(Craft::placed());
    }
    ControlFlow::Continue(())
}

fn grid(game: &Game<'_>) -> Grid {
    let cells = game.craft_grid.iter().take(game.craft_size * game.craft_size);
    Grid::of(cells.flatten().map(|stack| stack.count))
}

fn craft_tick(game: &mut Game<'_>) {
    let open = on(CRAFT)
        && game.screen == Screen::Inventory
        && BENCH.get() == (game.remote_menu_id(), game.craft_size);
    let result = game.remote.as_ref().and_then(|r| r.craft_result.as_ref());
    let bench = Bench {
        open,
        carrying: game.carried.is_some(),
        result: result.is_some(),
        room: result.is_some_and(|result| room(game, result)),
        grid: grid(game),
    };
    let mut craft = CRAFTING.get();
    let take = craft.tick(bench);
    CRAFTING.set(craft);
    if take {
        // A shift-click on the result, which crafts until the grid runs out: once.
        game.tweak_click(200, 0, Input::QuickMove);
    }
}

/// Whether the whole of `result` fits: in an empty slot, or on one stack of the same.
fn room(game: &Game<'_>, result: &ItemStack) -> bool {
    // A stack size of its own is left to an empty slot.
    let own_size = result.data().is_some_and(|d| d.other("minecraft:max_stack_size").is_some());
    let max = game.max_stack(result);
    game.inventory.iter().take(36).any(|slot| match slot {
        None => true,
        Some(stack) => {
            !own_size
                && stack.count + result.count <= max
                && stack.same_item_same_components(result)
        }
    })
}

// Hotbar row swap.

/// The player's own inventory is open, with nothing on the cursor. A vanilla client can only
/// swap slots with a screen open, and other menus number them differently.
fn swap_ready(game: &Game<'_>) -> bool {
    on(ROW)
        && !game.options.split_guest
        && game.screen == Screen::Inventory
        && game.remote.as_ref().is_some_and(|r| r.menu.is_none())
        && game.container.is_none()
        && game.station.is_none()
        && !game.mount_active()
        && game.native_screen_height().is_none()
        && !game.creative
        && !game.spectator()
        && game.carried.is_none()
        && !CRAFTING.get().busy()
}

pub(super) fn key(game: &Game<'_>, key: &str, pressed: bool) {
    if !pressed
        || !swap_ready(game)
        || SWAPPING.get().busy()
        || game.recipe_search_focused()
        || key == handy::UNBOUND
        || key != game.native_mod_key(ID, ROW_KEY[0], ROW_KEY[2])
    {
        return;
    }
    SWAPPING.set(RowSwap::start());
}

fn swap_tick(game: &mut Game<'_>) {
    let ready = swap_ready(game);
    let mut swap = SWAPPING.get();
    let slot = swap.tick(ready, |slot| {
        let at = |i: usize| game.inventory.get(i).and_then(Option::as_ref);
        match (at(slot), at(ROW_ABOVE + slot)) {
            (None, None) => false,
            (Some(a), Some(b)) => a.count != b.count || !a.same_item_same_components(b),
            _ => true,
        }
    });
    // A server's stack over the item's own maximum would be split, and could be dropped.
    let oversized = slot.is_some_and(|slot| {
        [slot, ROW_ABOVE + slot].into_iter().any(|i| {
            let stack = game.inventory.get(i).and_then(Option::as_ref);
            stack.is_some_and(|stack| stack.count > game.max_stack(stack))
        })
    });
    if oversized {
        SWAPPING.set(RowSwap::IDLE);
        return;
    }
    // The number key's own click, on the slot above. The server swaps both at once or neither.
    let clicked = slot
        .is_none_or(|slot| game.tweak_click(ROW_ABOVE + slot, slot as i32, Input::Swap));
    SWAPPING.set(if clicked { swap } else { RowSwap::IDLE });
}
