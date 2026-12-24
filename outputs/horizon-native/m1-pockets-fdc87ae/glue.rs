// M1 Pockets' side of the game: reads `Game`, keeps the mod's state and draws. The state is the
// window thread's; servers run on threads of their own, where every feature stays off.
// Splitscreen's guest shares the window's thread, so it has none of the features.

use super::m1_pockets::{
    self as pockets, FEATURES, FIND, FIND_KEY, GLOW, GLOW_TICKS, GOLD, ID, LOCK, LOCK_KEY,
    MARK_TICKS, MEMORY, PADLOCK, REFUSED_TICKS, UNBOUND,
};
use super::m1_pockets_memory::{self as memory, Found, Kind, Memory, Place, Pos};
use super::native_client_services::NativeWorldId;
use super::native_hooks::NativeMod;
use super::remote::m1_pockets_remote;
use super::{Creative, Game, Screen};
use horizon_client::hud::HudBatch;
use horizon_client::item_tooltip::TooltipDisplay;
use horizon_client::items::ItemStack;
use horizon_client::menu::Input;
use horizon_client::mod_api::ClientboundPlayPacket;
use horizon_client::text::Text;
use horizon_client::world_primitives::WorldPrimitives;
use std::cell::{Cell, RefCell};
use std::ops::ControlFlow;
use std::path::PathBuf;
use winit::keyboard::KeyCode;

type Switches = [bool; FEATURES.len()];

const ALL_OFF: Switches = [false; FEATURES.len()];
/// Ticks a clicked block has to open its menu.
const ANSWER: u32 = 40;
/// How far a search looks, in blocks.
const REACH: f64 = 64.0;
/// A menu whose clicked block is farther from the eyes is some other menu.
const ARM: f64 = 10.0;
/// The player's own slots, which come after a container's in what a server sends.
const OWN_SLOTS: usize = 36;
/// Remembered blocks looked at each tick.
const CHECKS: usize = 4;
/// Ticks from a change to the write, so that a row of chests is written once.
const WRITE_AFTER: u32 = 100;

thread_local! {
    /// The features that run: all off until the first client tick, and with the mod turned off.
    static ON: Cell<Switches> = const { Cell::new(ALL_OFF) };
    /// The settings page's switches, once read.
    static CHOSEN: Cell<Option<Switches>> = const { Cell::new(None) };
    /// The block last clicked, and the tick it was first seen in.
    static CLICKED: Cell<Option<(Pos, u32)>> = const { Cell::new(None) };
    /// Client ticks, wrapping.
    static NOW: Cell<u32> = const { Cell::new(0) };
    /// The locked slots of the world being played: `Memory::locks`, for a quick look.
    static LOCKS: Cell<u64> = const { Cell::new(0) };
    /// The slot that last refused something, and when.
    static REFUSED: Cell<Option<(usize, u32)>> = const { Cell::new(None) };
    static STATE: RefCell<State> = const { RefCell::new(State::new()) };
}

struct State {
    world: Option<World>,
    /// The level the player is in, as the server names it.
    dimension: String,
    /// A level was loaded: it may be of another world.
    entered: bool,
    open: Option<Open>,
    search: Option<Search>,
}

/// What is known of the world being played.
struct World {
    id: NativeWorldId,
    /// Where it is kept; none for a world that has no name to find it by again.
    file: Option<PathBuf>,
    memory: Memory,
    /// When the first change that isn't written was made.
    changed: Option<u32>,
    /// A write failed, which was said once.
    failed: bool,
}

/// The menu of a block whose contents are remembered.
struct Open {
    window: i32,
    kind: Kind,
    dimension: String,
    at: Pos,
    other: Option<Pos>,
    /// The server sent its contents.
    filled: bool,
}

struct Search {
    item: String,
    /// The places found, each with its count's text.
    marks: Vec<(Found, String)>,
    /// Ticks the outlines have shown.
    age: u32,
    /// Ticks the slots still glow.
    glow: u32,
    /// Said again once the screen it was asked from closes.
    again: Option<String>,
}

impl State {
    const fn new() -> Self {
        Self { world: None, dimension: String::new(), entered: false, open: None, search: None }
    }
}

impl World {
    fn change(&mut self) {
        self.changed.get_or_insert(NOW.get());
    }

    fn write(&mut self) {
        if self.changed.take().is_none() {
            return;
        }
        let Some(file) = &self.file else {
            return;
        };
        match self.memory.save(file) {
            Ok(()) => self.failed = false,
            Err(e) => {
                if !std::mem::replace(&mut self.failed, true) {
                    log::warn!("M1 Pockets: could not save the chest memory: {e}");
                }
                self.change();
            }
        }
    }
}

fn on(feature: usize) -> bool {
    ON.get()[feature]
}

fn chosen(game: &Game<'_>) -> Switches {
    CHOSEN.get().unwrap_or_else(|| {
        let read = FEATURES.map(|(key, _)| pockets::is_on(game.native_setting(ID, key).as_deref()));
        CHOSEN.set(Some(read));
        read
    })
}

/// The end of a client tick, which also comes at the title and while the game is paused.
pub(super) fn tick(game: &mut Game<'_>) {
    if game.options.split_guest || !game.native_window() {
        return;
    }
    let switches = if game.native_on(ID) { chosen(game) } else { ALL_OFF };
    ON.set(switches);
    let now = NOW.get().wrapping_add(1);
    NOW.set(now);
    let clicked = m1_pockets_remote::use_target(game).filter(|_| switches[MEMORY]).map(|at| {
        CLICKED.get().filter(|(old, _)| *old == at).unwrap_or((at, now))
    });
    CLICKED.set(clicked);
    if clicked.is_some_and(|(_, since)| now.wrapping_sub(since) >= ANSWER) {
        m1_pockets_remote::forget_target(game);
        CLICKED.set(None);
    }
    let keeps = game.remote.is_some() && (switches[MEMORY] || switches[LOCK]);
    let say = STATE.with_borrow_mut(|state| {
        if !keeps {
            leave(game, state);
            return None;
        }
        settle(game, state);
        if !switches[MEMORY] {
            state.open = None;
        }
        if !(switches[MEMORY] && switches[FIND]) {
            state.search = None;
        }
        if let Some(world) = &mut state.world {
            if switches[MEMORY]
                && world.memory.checkup(now, &state.dimension, CHECKS, |at| look(game, at))
            {
                world.change();
            }
            if world.changed.is_some_and(|since| now.wrapping_sub(since) >= WRITE_AFTER) {
                world.write();
            }
        }
        search_tick(game, &mut state.search)
    });
    if let Some(line) = say {
        game.native_client_action_bar(Text::from(line), false);
    }
}

/// A new search's outlines wait for the screens to close. Gives what is to be said then.
fn search_tick(game: &Game<'_>, slot: &mut Option<Search>) -> Option<String> {
    let search = slot.as_mut()?;
    let mut say = None;
    if game.screen == Screen::Playing {
        search.age = (search.age + 1).min(MARK_TICKS);
        say = search.again.take();
    }
    if search.age >= MARK_TICKS {
        search.marks = Vec::new();
    }
    search.glow = search.glow.saturating_sub(1);
    if search.marks.is_empty() && search.glow == 0 && search.again.is_none() {
        *slot = None;
    }
    say
}

// The world and its file.

/// Opens the memory of the world being played, once it is known which one that is.
fn settle(game: &Game<'_>, state: &mut State) {
    if state.world.is_some() && !state.entered {
        return;
    }
    let Some(id) = game.native_client_state().and_then(|client| client.world) else {
        return;
    };
    state.entered = false;
    if state.world.as_ref().is_some_and(|world| world.id == id) {
        return;
    }
    leave(game, state);
    let name = match &id {
        NativeWorldId::Singleplayer(folder) => Some(memory::file_name(false, folder)),
        // A friend's world is another one each time it is shared.
        NativeWorldId::Server(address) if address.starts_with("friend:") => None,
        NativeWorldId::Server(address) => Some(memory::file_name(true, address)),
    };
    let mut file = name.map(|name| game.native_data_dir(ID).join("worlds").join(name));
    let read = file.as_ref().map_or_else(|| Ok(Memory::default()), |file| Memory::load(file));
    let mut memory = read.unwrap_or_else(|e| {
        // What can't be read is not written over either.
        log::warn!("M1 Pockets: could not read the chest memory, so this visit is not kept: {e}");
        file = None;
        Memory::default()
    });
    if matches!(id, NativeWorldId::Singleplayer(_)) {
        memory.settle(m1_pockets_remote::seed(game));
    }
    LOCKS.set(memory.locks);
    state.world = Some(World { id, file, memory, changed: None, failed: false });
}

/// The world is left, or the mod turned off.
fn leave(game: &Game<'_>, state: &mut State) {
    if state.world.is_none() {
        return;
    }
    store(game, state);
    if let Some(mut world) = state.world.take() {
        world.write();
    }
    state.open = None;
    state.search = None;
    LOCKS.set(0);
}

pub(super) fn level_load(game: &Game<'_>, dimension: &str) {
    if game.options.split_guest || !game.native_window() {
        return;
    }
    STATE.with_borrow_mut(|state| {
        state.dimension = memory::level_key(dimension, m1_pockets_remote::seed(game));
        state.entered = true;
        state.open = None;
        state.search = None;
    });
}

/// A level goes, or the game closes: nothing may wait for a later tick.
pub(super) fn write_now(game: &Game<'_>) {
    if game.options.split_guest || !game.native_window() {
        return;
    }
    STATE.with_borrow_mut(|state| {
        store(game, state);
        if let Some(world) = &mut state.world {
            world.write();
        }
    });
}

// Options > Mods.

pub(super) fn list(mods: &mut Vec<NativeMod>) {
    mods.push(NativeMod {
        id: ID.to_owned(),
        title: pockets::TITLE.to_owned(),
        description: pockets::DESCRIPTION.to_owned(),
        keys: vec![FIND_KEY.map(str::to_owned), LOCK_KEY.map(str::to_owned)],
    });
}

pub(super) fn settings(game: &Game<'_>, mod_id: &str, buttons: &mut Vec<String>) {
    if mod_id == ID {
        buttons.extend(pockets::buttons(chosen(game)));
    }
}

pub(super) fn settings_click(game: &Game<'_>, mod_id: &str, button: usize) {
    if mod_id != ID {
        return;
    }
    let mut switches = chosen(game);
    if let (Some(switch), Some((key, _))) = (switches.get_mut(button), FEATURES.get(button)) {
        *switch = !*switch;
        game.native_set_setting(ID, key, pockets::setting(*switch));
        CHOSEN.set(Some(switches));
    }
}

// Chest memory.

/// The kind of the block at `at`; none where no chunk is loaded.
fn look(game: &Game<'_>, at: Pos) -> Option<Option<Kind>> {
    let [x, y, z] = at;
    game.world.chunks.get(&(x >> 4, z >> 4))?;
    Some(Kind::of_block(&game.res.facts().get(game.world.block(x, y, z)).name))
}

/// Before the game handles a packet: a menu opens, or its contents come.
pub(super) fn packet(game: &Game<'_>, packet: &ClientboundPlayPacket) {
    match packet {
        ClientboundPlayPacket::OpenScreen(p) if on(MEMORY) && !game.options.split_guest => {
            STATE.with_borrow_mut(|state| {
                // A server may open a menu over another without closing it.
                store(game, state);
                state.open = opened(game, &state.dimension, p.container);
            });
        }
        ClientboundPlayPacket::ContainerSetContent(p)
            if on(MEMORY) && !game.options.split_guest =>
        {
            STATE.with_borrow_mut(|state| {
                if let Some(open) = state.open.as_mut().filter(|open| open.window == p.container) {
                    let slots = open.kind.slots(open.other.is_some());
                    open.filled = p.items.len() == slots + OWN_SLOTS;
                }
            });
        }
        _ => {}
    }
}

/// The container a new menu belongs to: the block that was just clicked, if it is one.
fn opened(game: &Game<'_>, dimension: &str, window: i32) -> Option<Open> {
    let at = m1_pockets_remote::use_target(game)?;
    let eye = game.eye_position()?;
    let away: f64 = (0..3).map(|i| (f64::from(at[i]) + 0.5 - eye[i]).powi(2)).sum();
    if away > ARM * ARM {
        return None;
    }
    let kind = look(game, at)??;
    let other = game.chest_partner((at[0], at[1], at[2])).map(|((x, y, z), _)| [x, y, z]);
    Some(Open { window, kind, dimension: dimension.to_owned(), at, other, filled: false })
}

/// The open menu as it is now, if it is a remembered kind's and has its contents.
fn snapshot(game: &Game<'_>, open: &Open) -> Option<Place> {
    if !open.filled {
        return None;
    }
    let slots = game.container.and_then(|key| game.world.block_entities.get(&key))?.slots();
    if slots.len() != open.kind.slots(open.other.is_some()) {
        return None;
    }
    let mut place = Place::new(open.kind, &open.dimension, open.at, open.other);
    for stack in slots.iter().flatten() {
        visit(stack, 2, &mut |item, count| place.add(item, count));
    }
    Some(place)
}

/// `see` gets the item and count of `stack`, and of what is in it if that is a shulker box or a
/// bundle, `deep` times over. Contents a server hides stay hidden.
fn visit(stack: &ItemStack, deep: u8, see: &mut dyn FnMut(&str, u32)) {
    see(&stack.item, stack.count);
    let Some(data) = stack.data().filter(|_| deep > 0) else {
        return;
    };
    if !data.container.is_empty() && TooltipDisplay::for_stack(stack).shows("minecraft:container") {
        for (_, inner) in &data.container {
            visit(inner, deep - 1, see);
        }
    }
    if !data.bundle_contents.is_empty()
        && TooltipDisplay::for_stack(stack).shows("minecraft:bundle_contents")
    {
        for inner in &data.bundle_contents {
            visit(inner, deep - 1, see);
        }
    }
}

/// Remembers the open menu and lets go of it.
fn store(game: &Game<'_>, state: &mut State) {
    if let Some(open) = state.open.take()
        && let Some(world) = &mut state.world
        && let Some(place) = snapshot(game, &open)
    {
        world.memory.remember(place);
        world.change();
    }
}

/// The server's menu is about to go, its slots still filled.
pub(super) fn closing(game: &Game<'_>) {
    if on(MEMORY) && !game.options.split_guest {
        STATE.with_borrow_mut(|state| store(game, state));
    }
}

// The keys.

pub(super) fn key(game: &mut Game<'_>, key: &str, pressed: bool) {
    if !pressed
        || key == UNBOUND
        || !(on(FIND) || on(LOCK))
        || game.options.split_guest
        || game.remote.is_none()
    {
        return;
    }
    let is = |feature: usize, bound: [&str; 3]| {
        on(feature) && key == game.native_mod_key(ID, bound[0], bound[2])
    };
    let (find, lock) = (is(FIND, FIND_KEY), is(LOCK, LOCK_KEY));
    let free = match game.screen {
        Screen::Playing => game.native_playing() && !game.screen_over_playing(),
        Screen::Inventory | Screen::Creative => !game.prompt_open(),
        _ => false,
    };
    // F3 and a letter is a debug key.
    if !(find || lock)
        || !free
        || game.physical_keys.contains(&KeyCode::F3)
        || game.text_field_focused()
    {
        return;
    }
    if lock && game.screen != Screen::Playing {
        toggle_lock(game);
    }
    if find {
        match pointed_at(game) {
            Some(stack) => search(game, &stack),
            None if game.screen == Screen::Playing => {
                game.native_client_action_bar(Text::from("Hold an item to find more of it"), false);
            }
            None => {}
        }
    }
}

/// The stack under the cursor, or the one in hand with no screen open.
fn pointed_at(game: &mut Game<'_>) -> Option<ItemStack> {
    if game.screen == Screen::Playing {
        return game.held().or(game.offhand.as_ref()).cloned();
    }
    let slot = game.inventory_target().0?;
    if slot < Creative::DISPLAY {
        return game.slot_view(slot);
    }
    if !game.creative_tab_open() {
        return None;
    }
    let names = &game.pack.names;
    let first = game.creative_screen.first_row(names);
    game.creative_screen.shown(names, first * 9 + slot - Creative::DISPLAY)
}

// Finding an item.

fn search(game: &mut Game<'_>, stack: &ItemStack) {
    let line = if on(MEMORY) {
        let Some(from) = game.eye_position() else {
            return;
        };
        let game = &*game;
        STATE.with_borrow_mut(|state| {
            // The container this is asked in counts as it is now.
            if let Some(open) = &state.open
                && let Some(place) = snapshot(game, open)
                && let Some(world) = &mut state.world
            {
                world.memory.remember(place);
                world.change();
            }
            let memory = &state.world.as_ref()?.memory;
            let found =
                memory.find(&stack.item, &state.dimension, from, REACH, |at| look(game, at));
            let line = pockets::found_line(
                &game.pack.names.display_item(&stack.item),
                found.len(),
                found.iter().map(|f| u64::from(f.count)).sum(),
                found.iter().all(|f| f.chest),
            );
            state.search = (!found.is_empty()).then(|| Search {
                item: stack.item.to_string(),
                marks: found.into_iter().map(labelled).collect(),
                age: 0,
                glow: GLOW_TICKS,
                again: (game.screen != Screen::Playing).then(|| line.clone()),
            });
            Some(line)
        })
    } else {
        Some("Chest Memory is off in Options > Mods".to_owned())
    };
    if let Some(line) = line {
        game.native_client_action_bar(Text::from(line), false);
    }
}

fn labelled(found: Found) -> (Found, String) {
    let label = found.count.to_string();
    (found, label)
}

/// Once a frame while the world is drawn. Adds nothing, and so allocates nothing, unless a
/// search is under way.
pub(super) fn primitives(game: &Game<'_>, partial: f32, primitives: &mut WorldPrimitives) {
    if !on(FIND) || game.options.split_guest || !game.native_window() {
        return;
    }
    STATE.with_borrow(|state| {
        let Some(search) = state.search.as_ref().filter(|search| !search.marks.is_empty()) else {
            return;
        };
        let moving = if game.screen == Screen::Playing { partial } else { 0.0 };
        let strength = pockets::pulse(search.age as f32 + moving);
        for (found, count) in &search.marks {
            let [min, max] = found.bounds;
            // Faint through walls, clear where the box itself is in sight.
            primitives.filled_box(min, max, pockets::argb(GOLD, strength * 0.22)).through_walls();
            primitives
                .box_outline(min, max, pockets::argb(GOLD, strength), 4.0)
                .through_walls();
            primitives.box_outline(min, max, pockets::argb(GOLD, strength), 5.0);
            let at = [(min[0] + max[0]) / 2.0, max[1] + 0.5, (min[2] + max[2]) / 2.0];
            primitives
                .text(at, count.as_str(), pockets::argb(0xFF_FFFF, strength), 3.0)
                .through_walls()
                .scale_with_distance()
                .background();
        }
    });
}

// Locked slots.

fn own_stack<'a>(game: &'a Game<'_>, slot: usize) -> Option<&'a ItemStack> {
    match slot {
        500..504 => game.armor[slot - 500].as_ref(),
        504 => game.offhand.as_ref(),
        _ => game.inventory.get(slot)?.as_ref(),
    }
}

/// The locks that apply to this game.
fn locks(game: &Game<'_>) -> u64 {
    if on(LOCK) && !game.options.split_guest { LOCKS.get() } else { 0 }
}

fn toggle_lock(game: &Game<'_>) {
    let Some(bit) = game.inventory_target().0.and_then(pockets::lock_bit) else {
        return;
    };
    STATE.with_borrow_mut(|state| {
        if let Some(world) = &mut state.world {
            world.memory.locks ^= bit;
            world.change();
            LOCKS.set(world.memory.locks);
        }
    });
}

/// Whether `slot` is locked against `input`: throwing from it, or a shift-click out of it.
fn refuses(game: &Game<'_>, slot: usize, input: Input) -> bool {
    let refused = matches!(input, Input::Throw | Input::QuickMove)
        && pockets::locked(locks(game), slot)
        && own_stack(game, slot).is_some();
    if refused {
        REFUSED.set(Some((slot, NOW.get())));
    }
    refused
}

/// Before a click acts on the open menu. `Break` says it was dealt with, and nothing is sent.
pub(super) fn click(
    game: &mut Game<'_>,
    slot: Option<usize>,
    input: Input,
) -> ControlFlow<bool> {
    let locks = locks(game);
    let Some(slot) = slot.filter(|_| locks != 0) else {
        return ControlFlow::Continue(());
    };
    // A Shift double click goes on to move every stack of this item from the same side, locked
    // ones too. With no item noted it moves none.
    if input == Input::QuickMove
        && pockets::lock_bit(slot).is_some()
        && game.last_quick_moved.as_ref().is_some_and(|moved| locked_holds(game, moved))
    {
        game.last_quick_moved = None;
    }
    if refuses(game, slot, input) { ControlFlow::Break(true) } else { ControlFlow::Continue(()) }
}

/// Whether a locked slot has the same item as `stack`.
fn locked_holds(game: &Game<'_>, stack: &ItemStack) -> bool {
    let locks = locks(game);
    (0..36).chain(500..505).any(|own| {
        pockets::locked(locks, own)
            && own_stack(game, own).is_some_and(|s| s.same_item_same_components(stack))
    })
}

/// Before a Shift double click moves every stack like `moved`.
pub(super) fn move_all(game: &Game<'_>, moved: &ItemStack) -> ControlFlow<()> {
    if locked_holds(game, moved) { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
}

/// Before clicks are predicted and sent: the ones that don't come through `click`.
pub(super) fn clicks(
    game: &Game<'_>,
    ops: &[(Option<usize>, i32, Input)],
) -> ControlFlow<bool> {
    let refused =
        ops.iter().any(|(slot, _, input)| slot.is_some_and(|slot| refuses(game, slot, *input)));
    if refused { ControlFlow::Break(true) } else { ControlFlow::Continue(()) }
}

/// Before the drop key throws what is in hand.
pub(super) fn drop_held(game: &mut Game<'_>) -> ControlFlow<()> {
    if !refuses(game, game.selected, Input::Throw) {
        return ControlFlow::Continue(());
    }
    game.native_client_action_bar(Text::from("This slot is locked"), false);
    ControlFlow::Break(())
}

/// The slots a sort may touch, when some of `slots` are locked.
pub(super) fn unlocked(game: &Game<'_>, slots: &[usize]) -> Option<Vec<usize>> {
    let locks = locks(game);
    slots
        .iter()
        .any(|slot| pockets::locked(locks, *slot))
        .then(|| slots.iter().copied().filter(|slot| !pockets::locked(locks, *slot)).collect())
}

// Slot marks.

/// The slots' highlight is about to be drawn: first behind the items, then in `front` of them.
pub(super) fn slots(game: &Game<'_>, batch: &mut HudBatch, front: bool, origin: [f32; 2]) {
    if game.options.split_guest {
        return;
    }
    let place = |slot: usize, [x, y, w, h]: [f32; 4]| {
        let (sx, sy) = game.slot_position(slot);
        [origin[0] + sx + x, origin[1] + sy + y, w, h]
    };
    if front {
        let locks = locks(game);
        if locks == 0 {
            return;
        }
        let red = REFUSED
            .get()
            .filter(|(_, at)| NOW.get().wrapping_sub(*at) < REFUSED_TICKS)
            .map(|(slot, _)| slot);
        for slot in game.slots().into_iter().filter(|slot| pockets::locked(locks, *slot)) {
            let body = if red == Some(slot) { 0xFFFF_5C5C } else { 0xFF00_0000 | GOLD };
            for (rect, edge) in PADLOCK {
                let color = if edge { 0xB020_2020 } else { body };
                game.native_fill(batch, place(slot, rect), color);
            }
        }
    } else if on(GLOW) {
        STATE.with_borrow(|state| {
            let Some(search) = state.search.as_ref().filter(|search| search.glow > 0) else {
                return;
            };
            let Some(entity) = game.container_kind() else {
                return;
            };
            for (i, stack) in entity.slots().iter().enumerate() {
                let mut holds = false;
                if let Some(stack) = stack {
                    visit(stack, 2, &mut |item, _| holds |= item == search.item);
                }
                if holds {
                    let rect = place(300 + i, [0.0, 0.0, 16.0, 16.0]);
                    game.native_fill(batch, rect, pockets::argb(GOLD, 0.55));
                }
            }
        });
    }
}
