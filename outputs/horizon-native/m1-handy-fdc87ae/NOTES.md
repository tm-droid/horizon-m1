# M1 Handy 0.1.0

Five small client features for Horizon. All code here is original. Licence: MIT.

Not compiled in the engine and not run in the game. Signatures were read in `outputs/tmp/fix9-src`; `docs/extras.md` and `docs/pvp.md` there list none of these features. The unit tests pass, and the glue and helpers type-check against a stub with the engine's signatures copied by hand. That stub is not part of the bundle.

## Settings

Options > Mods > M1 Handy. One file per key in `horizon-mods/.horizon-mod-data/m1_handy/`, `on` or `off`, written only by a click on the page.

| Key | Default | Feature | When off |
|---|---|---|---|
| `locator_heads` | off, because vanilla shows only a coloured dot and a server may count names as an advantage | Player heads over the locator bar's dots | The bar is only read by the game; vanilla's dots |
| `full_bundles` | on | Every stack of a bundle, and `37/64` on its bar | Vanilla's tooltip |
| `guard_strip` | on | An axe does not strip logs or wood | The click goes on |
| `guard_budding` | on | Budding amethyst is not broken | The click goes on |
| `guard_ender_chest` | on | Ender chests are not broken without Silk Touch | The click goes on |
| `quick_craft` | off | Ctrl or Cmd and a click on a recipe crafts one | An ordinary recipe click |
| `row_swap` | off | A key swaps the hotbar and the row above it | The key does nothing |

With the mod turned off in Options > Mods, all are off from the next client tick. The key is `swap_hotbar_row`, unbound; bind it on the mod's page.

## How each works

**Heads.** `ClientWaypoints::draw` is watched, not changed. For each dot it is about to draw that is a player's, in the default style, the player's id and the dot's place are noted, and after the bar's layer the head goes over the dot. No waypoint is added, and names never come up. The skin must already be downloaded; without one, or for a player with no skin of their own, the dot stays. A head is 7 pixels, 5 past 332 blocks or when the server gives only a direction. It hides the dot's colour, team colours included. Arrows stay visible.

**Bundles.** The game's layout is taken and its cells replaced: 4 columns up to 28 stacks, 9 up to 72, 12 up to 96, so that the tooltip fits a 240 pixel high GUI. Only odd bundles beyond that show `+N`. A wide grid needs a wider tooltip, which an empty component one pixel high gives through `tooltip_component`. It is only offered when no other mod answered and the stack has no container contents, which is where `m1_comforts` answers, so the two never meet. Hidden contents stay hidden; empty bundles keep vanilla's text. The number is weight, not items: an ender pearl counts 4. The scroll wheel still picks only among the stacks that vanilla shows.

**Guards.** `interaction_key` fires before the game sends or predicts anything. Cancelling there also stops the arm swing. A dig already running ends through `stop_remote_mining`, exactly as letting go of the button does. Sneaking is the state the server knows, so a sneak pressed in the same tick as the click counts from the next one, and it has to be held until the block breaks. An attack on an entity, a spear's jab and a sword in creative are left alone. Budding amethyst is guarded with Silk Touch and in creative too, as it never drops; ender chests are not guarded in creative. Blocking a strip also stops the off hand's turn for that click. Raising an off-hand shield with an axe in hand is not blocked.

**Quick craft.** The click sends its ordinary `PlaceRecipe`. Once the server has filled the grid with one item per slot and set the result, and both held for a tick, one shift-click takes the result. It starts only with an empty grid, an empty result slot, nothing on the cursor and a recipe the book shows as craftable; otherwise the click is an ordinary one. It gives up when the menu closes, a stack is picked up, a slot holds more than one item, the result does not fit whole, or 40 ticks pass; the ingredients then stay in the grid as after any recipe click. Other recipe clicks are ignored while it runs. Buckets left by a recipe stay in the grid, so the next Ctrl+click only places it. On macOS, Control and a click is a right click unless "Ctrl-Click Emulates Right-Click" is off, so use Cmd.

**Row swap.** Works in the player's own inventory screen only, in survival, with an empty cursor: a vanilla client cannot click slots without a screen. Each of up to nine swaps is the ordinary number-key click on the slot above, one every two ticks, skipping equal pairs. The server does each swap whole or not at all, so stopping half way leaves every item in one of the two rows.

Splitscreen's guest gets none of the guards, quick craft or the key. The heads and bundles follow the first player's switches.

## Left out

F3: this engine draws the hotbar, health, food, effects, boss bars and chat with F3 open. Only mods' boxes in the top corners give way to its text, so there is nothing to restore.

## Hooks and targets

All `HEAD`. Paths in the tables are under `crates/`; those without a crate are in `horizon-client/src/`.

| Injection | Hook v1 or target | Defined at |
|---|---|---|
| `tick` | target `native_hooks::Game<'_>::native_client_tick_post` (no catalog entry) | game/native_hooks.rs:2616 |
| `mods` | `mods` | game/native_hooks.rs:3246 |
| `settings` | `settings` | game/native_hooks.rs:3252 |
| `settings_click` | `settings_click` | game/native_hooks.rs:3256 |
| `key` | `key` | game/native_hooks.rs:2813 |
| `dots_seen` | target `horizon_client_lib::locator_bar::ClientWaypoints::draw` | locator_bar.rs:462 |
| `layer` | `gui_layer_post` | game/native_hooks.rs:2669 |
| `bundle` (cancellable) | target `horizon_client_lib::item_tooltip::bundle_tooltip` | item_tooltip.rs:323 |
| `bundle_width` | `tooltip_component` | game/native_hooks.rs:7906 |
| `interaction` | `interaction_key` | game/native_hooks.rs:2882 |
| `book_click` | target `recipe_book::Game<'_>::recipe_book_click` | game/recipe_book.rs:616 |
| `place` (cancellable) | target `recipe_book::Game<'_>::place_recipe` | game/recipe_book.rs:1179 |

## Engine names used

| Name | File:line |
|---|---|
| `Hit` (`pos`, `face`) | game.rs:993 |
| `enum Screen` | game.rs:913 |
| `Options.split_guest` | game.rs:574 |
| `Game.options`, `.inventory`, `.selected`, `.carried`, `.craft_grid`, `.craft_size` | game.rs:2629, 2642, 2643, 2644, 2645, 2646 |
| `Game.container`, `.station`, `.mining`, `.creative`, `.modifiers`, `.screen`, `.offhand` | game.rs:2663, 2665, 2669, 2675, 2719, 2740, 2922 |
| `Game.gui`, `.skin_downloads`, `.skin_slots`, `.recipe_ui`, `.remote` | game.rs:2598, 3118, 3122, 3158, 3276 |
| `Game::items` | game/world_entry.rs:162 |
| `pick`, `held`, `block_transform` | game.rs:3811, 3963, 13274 |
| `stop_remote_mining`, `remote_shift_down`, `remote_menu_id` | game/remote.rs:7873, 1613, 2114 |
| `Remote.menu`, `.craft_result`, `.tab_players`, `.skins` | game/remote.rs:604, 607, 680, 686 |
| `again_skin`, which `draw_head` follows | game/remote.rs:6075 |
| `RecipeUi.view`, `View.buttons`, `Button.entries` | game/recipe_book.rs:77, 61, 44 |
| `try_place`, `recipe_search_focused` | game/recipe_book.rs:1028, 157 |
| `tweak_click` | game/tweaks.rs:90 |
| `max_stack` | game/stations.rs:808 |
| `draw_stack_tooltip_with` | game/stations.rs:2757 |
| `mount_active` | game/mount_menu.rs:92 |
| `block_name` | game/end.rs:391 |
| `entity_targeted` | game/hand.rs:452 |
| `remote_use_targets_entity` | game/remote_vehicles.rs:57 |
| `spectator`, `may_build` | game/game_mode.rs:32, 36 |
| `native_on`, `native_window`, `native_sprite` | game/native_hooks.rs:10405, 10726, 10818 |
| `native_mod_key`, `native_setting`, `native_set_setting`, `native_screen_height` | game/native_hooks.rs:11189, 11236, 11256, 11888 |
| `native_client_action_bar` | game/native_client_services.rs:515 |
| `NativeMod` | mod_api.rs:413 |
| `Hand` | first_person.rs:466 |
| `Input` | menu.rs:111 |
| `BookType` | recipe_book.rs:76 |
| `Kinetic::of` | spear.rs:72 |
| `ClientWaypoints.waypoints`, `View`, `yaw_angle`, `distance_sq` | locator_bar.rs:207, 248, 377, 428 |
| `TooltipDisplay::for_stack`, `shows` | item_tooltip.rs:19, 42 |
| `Contents`, `of`, `selected`, `items`, `weight_fraction`, `is_full` | horizon-items/src/bundle.rs:118, 137, 208, 213, 235, 240 |
| `TooltipLayout`, `tooltip_layout` | horizon-items/src/bundle.rs:302, 326 |
| `StackData.container`, `.bundle_contents`, `other` | horizon-items/src/item_data.rs:30, 58, 136 |
| `ItemStack::data`, `enchantment_level`, `same_item_same_components` | horizon-items/src/item_data.rs:288, 317, 441 |
| `Items::can_destroy_block` | horizon-items/src/items.rs:1115 |
| `Downloader::again`, `drawn`, `SkinSlots::contains` | horizon-client-render/src/skins.rs:1073, 1116, 1157 |
| `TabPlayer.show_hat` | horizon-client-render/src/tab_list.rs:40 |
| `HudAtlas.sprites`, `HudBatch` | horizon-client-render/src/hud.rs:76, 1567 |
| `Text: From<&str>` | horizon-client-core/src/text.rs:177 |
| `WaypointId`, `TrackedWaypoint` | horizon-protocol/src/packets/play.rs:2116, 2136 |

## Unsure to compile

1. Modules in `locator_bar.rs` and `item_tooltip.rs` are `pub` so that the game crate can set their switches. The `chatheads` bundle does the same in `horizon-client-render/src/chat.rs`.
2. `dots_seen` and `bundle` target library functions and `place` a private one, not hooks: a later Horizon can rename them.
3. `dots_seen` names `View<'_>` where the engine writes `View`; the helper reads the private `yaw_angle` and `distance_sq`, which works because it is placed inside `draw`.
4. `place` reads the private `recipe_ui.view`, and `remote.rs` the private `Remote.skins`, both from inside their own files.

## Check in the game

- Heads: a server with two players, near, past 332 blocks, above and below; one without a skin; F1; a skin that loads while the bar shows.
- Bundles: empty, 1, 12, 13, 28, 29 and 64 stacks at GUI scales 2 and 4 near the screen's edges; scroll through one; a full shulker box beside `m1_comforts`.
- Guards: axe on a log, wood and copper, with and without sneak; the off hand; holding attack from stone onto budding amethyst; an ender chest with a plain and a Silk Touch pickaxe; an item frame on a log; the action bar line under a held button. After each block, nothing should flicker or come back.
- Quick craft: Cmd+click planks in the inventory and a pickaxe at a table; spam clicks; a full inventory; cake for its buckets; Esc straight after the click; Shift and Cmd together.
- Row swap: full, empty and mixed rows; Esc half way; with the recipe search focused; in a chest and in creative it should do nothing.
- Every switch off, then the whole mod off: all of the above is vanilla.

Unit tests are inline in `handy.rs`, `dots.rs` and `bundles.rs`.
