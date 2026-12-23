# M1 Pockets 0.1.0

Remembers what is in the containers you closed, points at the ones that hold an item, and locks inventory slots. All code here is original. Licence: MIT.

It has not been built with Horizon or run in the game. What was checked: the unit tests of `pockets.rs` and `memory.rs` pass; `glue.rs`, `remote.rs` and every `h_*.rs` type-check with plain `rustc` against a hand-written stub that copies the engine signatures below; a scenario on that stub (open, close, search, locks, a broken chest, leaving and joining again) passes; each injection's bindings were compared with its target by script. Signatures were read in `outputs/tmp/fix9-src`. The stub is not part of the bundle.

No feature existed already: `docs/extras.md`, the bundled mods and the other M1 bundles have sorting and Mouse Tweaks controls, but no chest memory, search or slot locks.

## Settings

Options > Mods > M1 Pockets. One file per key in `horizon-mods/.horizon-mod-data/m1_pockets/`, `on` or `off`, all on by default. Those files are written only by a click.

| Key | Feature | When off |
|---|---|---|
| `chest_memory` | Remembers containers as they close | Nothing is noted or looked up; the search key says that it is off |
| `find_item` | The search key and its outlines | The key does nothing |
| `found_slots` | After a search, the slots that hold the item glow in any container opened for a minute | No glow |
| `locked_slots` | The lock key, the padlocks and the refusals | Every click goes on; the locks are kept for later |

Two keys, both on the mod's page: `find_item`, H, and `lock_slot`, J. No vanilla mapping, bundled mod in the builder's list or M1 bundle has H or J as its default. Vanilla's F3+H is left alone. A key typed into a focused text box does nothing here, so neither works on the creative search tab or while an anvil has an item to rename.

With the mod turned off in Options > Mods, everything is off from the next client tick. The mod sends no packet and makes no click. It only stops some clicks before they are sent, and leaves slots out of a sort.

## How each works

**Chest memory.** When the server opens a menu, the block last clicked is its owner, if it is a chest, trapped, copper or ender chest, barrel, shulker box, hopper, dispenser or dropper within 10 blocks, and if the slots that the server sends fit that block. That leaves out most menus a server's plugins open, and chests in carts and boats. As the menu closes, by the player, the server or a dimension change, its slots are read before the game clears them. A double chest is one entry. Contents of shulker boxes and bundles count too, two levels deep, unless the server hides them. An empty container is only forgotten. All ender chests share their contents, so they change together and count once.

Furnaces, brewing stands and crafters are left out, as their contents change by themselves. Hoppers and droppers can too, but only what was seen last is known of any container.

Four remembered blocks are looked at each tick. One whose chunk is loaded and whose block is another kind for 40 ticks is forgotten; the wait is for breaks that a server refuses. A copper chest that weathers stays. A double chest is forgotten when either half goes.

**The file.** `worlds/world_<folder>_<number>.txt` or `worlds/server_<address>_<number>.txt` in the mod's folder above: plain text, item ids and counts only. It is written 5 seconds after a change, and at once on leaving or quitting. At most 512 containers are kept for a world, the one closed longest ago making way. A file that can't be read is left as it is, and that visit isn't kept. A friend's world has a new address each time it is shared, so it is remembered only while it is played. Two worlds behind one server address share a file.

**Finding.** The item is the one under the cursor in any inventory, or the one in hand with no screen open, with the off hand as the second choice. It goes by item id: all potions are one item, and so are all enchanted books. It looks 64 blocks around the eyes in this dimension, and never at a container that is seen to be gone. The outline is faint through walls and clear in sight, with the count above it, for 10 seconds that start once the screens are closed. The action bar line is said again then, as a screen can cover it. A container open during the search counts as it is at that moment.

**Locked slots.** The hotbar, the three rows, armour and off hand. The drop key, with Control too, and a shift-click are refused in `menu_click` and `remote_menu_ops`, before anything is predicted or sent, and the padlock turns red for a moment. With no screen open, `remote_drop` is stopped and the action bar says so. A Shift double click that would take a locked stack along moves only the clicked one. Horizon's sorting goes around locked slots. Locks belong to the slot, not the item, and are kept for each world.

Not refused, as they are deliberate: picking the stack up and throwing it, a double click that gathers the same item from everywhere, a Shift double click in the creative screen, number keys, F, the scroll wheel of Mouse Tweaks, M1 Handy's row swap, the creative screen's Destroy Item slot, and dying.

**Cost.** Without a search, a frame costs a few checks. With locks, an open inventory builds its slot list once more a frame. A search adds four shapes for each container.

Splitscreen's guest has none of the features.

## Hooks and targets

All `HEAD`. Paths are under `crates/horizon-client/src/`.

| Injection | Hook v1 or target | Defined at |
|---|---|---|
| `pockets_tick` | target `native_hooks::Game<'_>::native_client_tick_post` (no catalog entry) | game/native_hooks.rs:2616 |
| `pockets_mods` | `mods` | game/native_hooks.rs:3246 |
| `pockets_settings` | `settings` | game/native_hooks.rs:3252 |
| `pockets_settings_click` | `settings_click` | game/native_hooks.rs:3256 |
| `pockets_key` | `key` | game/native_hooks.rs:2813 |
| `pockets_packet` | `client_packet` | game/native_hooks.rs:8380 |
| `pockets_level_load` | `client_level_load` | game/native_hooks.rs:2347 |
| `pockets_level_unload` | `client_level_unload` | game/native_hooks.rs:2355 |
| `pockets_stopping` | `client_stopping` | game/native_hooks.rs:2264 |
| `pockets_primitives` | target `native_hooks::Game<'_>::native_world_primitives` (no catalog entry) | game/native_hooks.rs:2982 |
| `pockets_closing` | target `remote::Game<'_>::remote_close_local` | game/remote.rs:10247 |
| `pockets_click` (cancellable) | target `Game<'_>::menu_click` | game.rs:9417 |
| `pockets_clicks` (cancellable) | target `remote::Game<'_>::remote_menu_ops` | game/remote.rs:10068 |
| `pockets_drop` (cancellable) | target `remote::Game<'_>::remote_drop` | game/remote.rs:9962 |
| `pockets_sort` (cancellable) | target `tweaks::Game<'_>::sort_slots` | game/tweaks.rs:492 |
| `pockets_slots` | target `Game<'_>::draw_hovered_slot_highlight`, which `m1_comforts` targets too | game.rs:9088 |

Under a shader pack, world primitives show only with our patch `pack-primitives`, as for M1 Alive.

## Engine names used

| Name | File:line |
|---|---|
| `Options.split_guest` | game.rs:574 |
| `Game.pack`, `.world`, `.options`, `.inventory`, `.selected` | game.rs:2596, 2606, 2629, 2642, 2643 |
| `Game.last_quick_moved`, `.container`, `.physical_keys`, `.screen` | game.rs:2661, 2663, 2680, 2740 |
| `Game.armor`, `.offhand`, `.creative_screen`, `.remote` | game.rs:2920, 2922, 3188, 3276 |
| `eye_position`, `held` | game.rs:3723, 3963 |
| `container_kind`, `slots`, `slot_position`, `slot_view`, `inventory_target` | game.rs:8852, 8857, 8973, 9121, 10376 |
| `Remote.use_target` | game/remote.rs:616 |
| `text_field_focused` | game/ime.rs:13 |
| `screen_over_playing`, `prompt_open` | game/pointer_capture.rs:67, 72 |
| `chest_partner` | game/storage.rs:184 |
| `creative_tab_open` | game/creative_screen.rs:18 |
| `native_on`, `native_playing`, `native_window`, `native_fill` | game/native_hooks.rs:10405, 10719, 10726, 10779 |
| `native_mod_key`, `native_data_dir`, `native_setting`, `native_set_setting` | game/native_hooks.rs:11189, 11222, 11236, 11256 |
| `NativeWorldId`, `native_client_state`, `native_client_action_bar` | game/native_client_services.rs:90, 239, 515 |
| `Names::display_item`, `Creative::DISPLAY`, `shown`, `first_row` | creative.rs:138, 213, 678, 706 |
| `Input` | menu.rs:111 |
| `TooltipDisplay::for_stack`, `shows` | item_tooltip.rs:19, 42 |
| `ClientboundPlayPacket`, `NativeMod` | mod_api.rs:81, 413 |
| `WorldPrimitives::box_outline`, `filled_box`, `text` | world_primitives.rs |
| `BlockEntity::slots`, `World::block` | horizon-client-render/src/containers.rs:568, world.rs:402 |
| `ContainerSetContent`, `OpenScreen` | horizon-protocol/src/packets/play.rs:93, 581 |
| `StackData.container`, `.bundle_contents`, `same_item_same_components` | horizon-items/src/item_data.rs:30, 58, 441 |

## Unsure to compile

1. Eight targets are not hooks in the catalog, and four of them (`remote_close_local`, `menu_click`, `sort_slots`, `draw_hovered_slot_highlight`) are private: a later Horizon can rename them.
2. `h_sort.rs` calls `sort_slots` from inside its own injection. The second call has no locked slots left, so it goes no deeper.
3. The mixin tool was not run, as planning calls cargo.

## Check in the game

- Memory: put iron in a chest, a double chest, a barrel and a shulker box; close each with E and with Esc. Hold iron, press H: "Iron Ingot: 4 containers nearby, N in all". Outlines on all four, also through a wall, with and without the shader pack; they pulse for 10 seconds and fade.
- Take the iron out of one and search again: one fewer. Break one, wait 5 seconds, search: gone. Break half of the double chest: gone too.
- H over an item in a chest, in the creative tabs and in the inventory: the outlines wait until the screen closes. H while typing in the recipe book, an anvil and creative search types an h. F3+H only toggles tooltips. H with an empty hand gives a hint.
- After a search, open a found chest: the slots with the item, or with a box holding it, glow under the icons.
- Ender chests at two places count once. The Nether shows no Overworld chests at the same place.
- Leave the world and join again, quit with a chest open and start again: all still known. Another world knows nothing of it. Look at the file in `worlds/`.
- A minecart with chest, and a server's menu opened by a command: not remembered.
- Locks: J over a hotbar slot, a row slot, armour and off hand; a padlock in the corner at GUI scales 2 and 4, not over the count. Q, Ctrl+Q and shift-click: nothing moves, the padlock blinks red. The same with a chest open, in the creative inventory tab, and with Q while walking.
- A Shift double click on an unlocked stack with a locked one of the same item beside it: the locked one stays. The sort button and key with a lock in the middle: it stays. Shift-drag with Mouse Tweaks over a locked slot: it stays.
- Click, number keys and F on a locked slot still work. Shift-clicks from a chest still land in the inventory.
- With `m1_comforts` on, items still slide, and the padlock is over the icon.
- Every switch off, then the whole mod off: the same as vanilla.

Unit tests are inline in `pockets.rs` and `memory.rs`.
