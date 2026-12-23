// M1 Comforts' side of the game: reads `Game`, keeps the mod's state and draws. The state is the
// window thread's; servers run on threads of their own, where every feature stays off.

use super::m1_comforts::{
    self as comforts, BOX_SLOTS, FEATURES, Grid, ID, LAST_SHADER, PREVIEW, SHADER, SHADER_KEY,
    SLIDES, SLOT, STEPS, Toggle,
};
use super::m1_comforts_slides::{Slides, Stack};
use super::m1_comforts_steps::{Steps, Tick};
use super::native_hooks::NativeMod;
use super::{DragView, Game, Screen, storage};
use horizon_client::hud::HudBatch;
use horizon_client::item_tooltip::{TooltipDisplay, container_lines};
use horizon_client::items::ItemStack;
use horizon_client::pose::Pose;
use horizon_client::shader_pack_list;
use horizon_client::text::Text;
use std::cell::{Cell, RefCell};
use std::ops::ControlFlow;
use std::sync::LazyLock;
use std::time::Instant;

type Switches = [bool; FEATURES.len()];

thread_local! {
    /// The features that run: all off until the first client tick, and with the mod turned off.
    static ON: Cell<Switches> = const { Cell::new([false; FEATURES.len()]) };
    /// The settings page's switches, once read.
    static CHOSEN: Cell<Option<Switches>> = const { Cell::new(None) };
    static OPEN: RefCell<OpenMenu> = RefCell::new(OpenMenu::default());
    static STEPPING: RefCell<Steps> = const { RefCell::new(Steps::new()) };
    /// The `LAST_SHADER` setting, once read.
    static LAST: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn on(feature: usize) -> bool {
    ON.get()[feature]
}

fn chosen(game: &Game<'_>) -> Switches {
    CHOSEN.get().unwrap_or_else(|| {
        let read = FEATURES.map(|(key, _)| comforts::is_on(game.native_setting(ID, key).as_deref()));
        CHOSEN.set(Some(read));
        read
    })
}

/// The end of a client tick. Splitscreen's guest shares this thread, so it has none of the
/// features that keep state.
pub(super) fn tick(game: &Game<'_>) {
    if game.options.split_guest {
        return;
    }
    let switches = if game.native_on(ID) { chosen(game) } else { [false; FEATURES.len()] };
    ON.set(switches);
    let moved = if switches[STEPS] { player_tick(game) } else { None };
    STEPPING.with_borrow_mut(|steps| steps.tick(moved));
    if !switches[SLIDES] {
        OPEN.with_borrow_mut(|open| {
            if !open.slides.is_empty() {
                open.slides.clear();
            }
        });
    }
    if switches[SHADER] {
        remember(game, &game.settings.horizon.shader_pack);
    }
}

// Options > Mods.

pub(super) fn list(mods: &mut Vec<NativeMod>) {
    mods.push(NativeMod {
        id: ID.to_owned(),
        title: comforts::TITLE.to_owned(),
        description: comforts::DESCRIPTION.to_owned(),
        keys: vec![SHADER_KEY.map(str::to_owned)],
    });
}

pub(super) fn settings(game: &Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    if mod_id == ID {
        buttons.extend(comforts::buttons(chosen(game)));
    }
}

pub(super) fn settings_click(game: &Game<'_>, mod_id: &str, button: usize) {
    if mod_id != ID {
        return;
    }
    let mut switches = chosen(game);
    if let (Some(switch), Some((key, _))) = (switches.get_mut(button), FEATURES.get(button)) {
        *switch = !*switch;
        game.native_set_setting(ID, key, comforts::setting(*switch));
        CHOSEN.set(Some(switches));
    }
}

// Shulker box preview.

/// What the preview of `stack` shows; `None` for anything but a container with items in it.
fn preview<'a>(game: &Game<'_>, stack: &'a ItemStack) -> Option<(&'a [(u8, ItemStack)], Grid)> {
    if !on(PREVIEW) {
        return None;
    }
    let contents = stack.data()?.container.as_slice();
    let last = contents.iter().map(|(slot, _)| usize::from(*slot)).max()?;
    if !TooltipDisplay::for_stack(stack).shows("minecraft:container") {
        return None;
    }
    let slots = if storage::is_shulker_box(&stack.item) && stack.item.starts_with("minecraft:") {
        BOX_SLOTS
    } else if let Some(name) = stack.item.strip_prefix("minecraft:") {
        // A chest, barrel, hopper... picked with what is in it.
        comforts::vanilla_slots(name)
    } else {
        // A mod's box says how many slots its block has.
        let mut container = None;
        game.native_block_entity_container(&stack.item, &mut container);
        container.map_or(BOX_SLOTS, |c| c.slots)
    };
    Some((contents, Grid::of(slots, last)))
}

/// The grid shows what the box's lines would list.
pub(super) fn preview_lines(game: &Game<'_>, stack: &ItemStack, lines: &mut Vec<(Text, u32)>) {
    if preview(game, stack).is_none() {
        return;
    }
    // The same lines as the game's own tooltip writes, in any language.
    let names = &game.pack.names;
    let name = |s: &ItemStack| {
        s.custom_name().or_else(|| s.item_name()).unwrap_or_else(|| names.display_item(&s.item))
    };
    let list: Vec<String> = container_lines(stack, &name, &|key| names.display_get(key))
        .iter()
        .map(|line| Text::legacy(line).plain())
        .collect();
    let texts: Vec<String> = lines.iter().map(|(text, _)| text.plain()).collect();
    if let Some(range) = comforts::listed(&texts, &list) {
        lines.drain(range);
    }
}

pub(super) fn preview_size(game: &Game<'_>, stack: &ItemStack, size: &mut Option<[f32; 2]>) {
    // One component per tooltip: another mod's stays.
    if size.is_none()
        && let Some((_, grid)) = preview(game, stack)
    {
        *size = Some(grid.size());
    }
}

pub(super) fn preview_draw(
    game: &Game<'_>,
    stack: &ItemStack,
    batch: &mut HudBatch,
    origin: [f32; 2],
    size: [f32; 2],
) {
    let Some((contents, grid)) = preview(game, stack) else {
        return;
    };
    if size != grid.size() {
        return;
    }
    let [x, y] = origin;
    let width = grid.columns as f32 * SLOT;
    for row in 0..grid.rows {
        let dst = [x, y + row as f32 * SLOT, width, SLOT];
        // The shulker box screen's own slots, which start at (7, 17) in its texture.
        let src = [7.0, 17.0 + (row % 3) as f32 * SLOT, width, SLOT];
        if game.native_sprite(batch, "gui/container/shulker_box", src, dst) {
            continue;
        }
        for column in 0..grid.columns {
            let dst = [x + column as f32 * SLOT, dst[1], SLOT, SLOT];
            game.native_sprite(batch, "gui/sprites/container/slot", [0.0, 0.0, SLOT, SLOT], dst);
        }
    }
    for (slot, item) in contents {
        if usize::from(*slot) >= grid.columns * grid.rows {
            continue;
        }
        let [dx, dy] = grid.at(usize::from(*slot));
        game.native_gui_draw_item(batch, item, [x + dx + 1.0, y + dy + 1.0]);
    }
}

// Smooth item movement.

impl Stack for ItemStack {
    fn count(&self) -> u32 {
        self.count
    }
    fn same(&self, other: &Self) -> bool {
        self.same_item_same_components(other)
    }
    fn with_count(&self, count: u32) -> Self {
        Self { count, ..self.clone() }
    }
}

/// Which menu is open. Slots of different menus share numbers, so a change starts over.
#[derive(Clone, Copy, PartialEq)]
struct Menu {
    screen: Screen,
    window: Option<i32>,
    container: Option<(i32, i32, i32)>,
    craft_size: usize,
}

#[derive(Default)]
struct OpenMenu {
    menu: Option<Menu>,
    slides: Slides<ItemStack>,
    /// Its slots were drawn this frame.
    drawn: bool,
}

static START: LazyLock<Instant> = LazyLock::new(Instant::now);

/// `Break` for a slot whose icon is moving: `draw_moving` draws it, once the others are down.
pub(super) fn slot(
    game: &Game<'_>,
    drag: Option<&DragView>,
    slot: usize,
    stack: &Option<ItemStack>,
    at: [f32; 2],
) -> ControlFlow<()> {
    // A creative item tab replaces the hotbar's stacks as it likes and has no other slots.
    if !on(SLIDES) || game.options.split_guest || game.creative_tab_open() {
        return ControlFlow::Continue(());
    }
    let held = OPEN.with_borrow_mut(|open| {
        if open.slides.starting() {
            let window = game.remote.as_ref().and_then(|r| r.menu.as_ref()).map(|menu| menu.0);
            let menu = Some(Menu {
                screen: game.screen,
                window,
                container: game.container,
                craft_size: game.craft_size,
            });
            if open.menu != menu {
                open.slides.clear();
                open.menu = menu;
            }
        }
        let dragged = drag.is_some_and(|drag| drag.slots.contains_key(&slot));
        open.slides.visit(slot, stack.as_ref(), at, dragged)
    });
    if held { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
}

/// Every slot is drawn: the held ones and the moving icons go over them, under the highlight,
/// the carried stack and the tooltip.
pub(super) fn draw_moving(game: &Game<'_>, batch: &mut HudBatch) {
    if game.options.split_guest || OPEN.with_borrow(|open| open.slides.starting()) {
        return;
    }
    // Taken out while the game draws, which could ask for it again.
    let mut open = OPEN.take();
    let now = START.elapsed().as_secs_f64() * 1000.0;
    open.slides.finish(now, |stack, at| game.native_gui_draw_item(batch, stack, at));
    open.drawn = true;
    OPEN.set(open);
}

/// The frame's GUI is drawn. A frame without slots closed the menu: the next one starts afresh.
pub(super) fn gui_drawn(game: &Game<'_>, batch: &mut HudBatch) {
    if game.options.split_guest {
        return;
    }
    draw_moving(game, batch);
    OPEN.with_borrow_mut(|open| {
        if !std::mem::take(&mut open.drawn) && !open.slides.is_empty() {
            open.slides.clear();
        }
    });
}

// Smooth step.

fn player_tick(game: &Game<'_>) -> Option<Tick> {
    let player = game.player.as_ref()?;
    // Pistons and teleports move `previous_position` too, so this is only the player's own move.
    let (from, to) = (game.previous_position, player.position);
    let walking = !player.flying
        && !player.fall_flying
        && !player.swimming
        && !player.spectator
        && !player.on_climbable
        && player.pose != Pose::Swimming
        && game.riding.is_none()
        && game.sleeping.is_none();
    Some(Tick {
        from: [from.x, from.y, from.z],
        to: [to.x, to.y, to.z],
        on_ground: player.ground.on_ground,
        walking,
    })
}

pub(super) fn camera(game: &Game<'_>, partial: f32, position: &mut [f64; 3]) {
    if !on(STEPS) || game.options.split_guest {
        return;
    }
    STEPPING.with_borrow(|steps| {
        // Third person keeps vanilla's camera: it stands clear of the player by a distance
        // measured from the real one.
        if steps.is_empty() || !game.camera_type.first_person() || game.camera_mob().is_some() {
            return;
        }
        if let Some(player) = &game.player {
            let at = [player.position.x, player.position.y, player.position.z];
            let eye = f64::from(player.dimensions.eye_height);
            position[1] += steps.offset(f64::from(partial), at, eye);
        }
    });
}

// Shader key.

/// The last pack picked, kept over a restart so that the key can bring it back.
fn remember(game: &Game<'_>, picked: &str) {
    if picked.is_empty() {
        return;
    }
    LAST.with_borrow_mut(|last| {
        let last = last.get_or_insert_with(|| read_last(game));
        if *last != *picked {
            game.native_set_setting(ID, LAST_SHADER, picked);
            picked.clone_into(last);
        }
    });
}

fn read_last(game: &Game<'_>) -> String {
    game.native_setting(ID, LAST_SHADER).unwrap_or_default()
}

pub(super) fn key(game: &mut Game<'_>, key: &str, pressed: bool) {
    if !pressed
        || !on(SHADER)
        || game.options.split_guest
        || game.player.is_none()
        || !game.native_playing()
        || game.screen_over_playing()
        || key != game.native_mod_key(ID, SHADER_KEY[0], SHADER_KEY[2])
    {
        return;
    }
    let picked = game.settings.horizon.shader_pack.clone();
    remember(game, &picked);
    let last = LAST.with_borrow_mut(|last| last.get_or_insert_with(|| read_last(game)).clone());
    let message = match comforts::toggle(&picked, &last) {
        Toggle::Off => {
            // A pick whose file is gone draws nothing already: say that, not that it went off.
            let there = shader_pack_list::resolve(&Game::shader_packs_dir(), &picked).1.exists();
            pick(game, String::new());
            if there {
                "Shader off".to_owned()
            } else {
                format!("Shader pack not found: {}", comforts::pack_name(&picked))
            }
        }
        Toggle::Nothing => "No shader pack picked yet".to_owned(),
        Toggle::On(pack) => {
            let dir = Game::shader_packs_dir();
            let (key, file) = shader_pack_list::resolve(&dir, pack);
            if file.exists() {
                let listed = shader_pack_list::scan(&dir).into_iter().find(|e| e.key == key);
                let title = listed.map_or_else(|| key.clone(), |e| e.title);
                pick(game, key);
                format!("Shader on: {}", comforts::pack_name(&title))
            } else {
                format!("Shader pack not found: {}", comforts::pack_name(pack))
            }
        }
    };
    game.native_client_action_bar(Text::from(message), false);
}

/// As the Shader Packs screen picks: saved here, and the next frame loads it.
fn pick(game: &mut Game<'_>, pack: String) {
    game.settings.horizon.shader_pack = pack;
    game.settings.save(&Game::options_path());
}
