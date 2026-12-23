# M1 Comforts 0.1.0

Four small client features for Horizon. All code here is original. Licence: MIT.

Nothing here has been compiled or run. Signatures were read in `outputs/tmp/fix9-src` (HEAD `bcf898e`). Commit `fdc87ae` is not in that tree's git, so the two were not compared.

## Settings

Options > Mods > M1 Comforts. One file per key in `horizon-mods/.horizon-mod-data/m1_comforts/`, `on` or `off`, all on by default.

| Key | Feature | When off |
|---|---|---|
| `container_preview` | Shulker box contents as a slot grid under the tooltip text | Vanilla's tooltip |
| `smooth_items` | A stack that changes slot slides there in 120 ms | Every slot is drawn by the game; kept slot copies are dropped |
| `smooth_step` | The first-person camera eases up a step over 100 ms | The camera is not touched |
| `shader_key` | K turns the picked shader pack off and on | The key does nothing |
| `last_shader` | Not a switch: the last pack picked | Not updated while `shader_key` is off |

With the mod turned off in Options > Mods, all four are off from the next client tick.

The key is `toggle_shader`, default `key.keyboard.k`. It is listed on the mod's own page in Options > Mods (`options_ui.rs:2606`); this revision does not list mod keys on vanilla's Key Binds screen.

## How each works

**Preview.** Any container item with items in it (up to 9 rows). Slots come from the `gui/container/shulker_box` texture, so packs restyle them; `gui/sprites/container/slot` is the fallback. A box outside `minecraft:` uses the slot count its mod gives through `native_block_entity_container`, else 27. The grid grows if an item sits in a higher slot. Hidden contents (`tooltip_display`) stay hidden. If another mod already set a tooltip component, ours is left out.

**Slides.** Each frame `draw_slot_item` reports a slot, its stack and its position. A slot that gained an item in the same frame that another lost it gets a slide. While it runs, the slot draws only the items that have landed and the icon draws the rest, so the counts always add up to one stack. Held slots are drawn at the front `draw_hovered_slot_highlight` call, after all slots and before the highlight, carried stack and tooltip. Positions are read again each frame, so a resize or a moved panel is followed. A new menu, a closed screen or a slot seen for the first time starts without slides. Quick-craft drags are left to the game. Not covered: creative item tabs and the beacon, which draw their slots another way.

**Step.** Read at the end of each client tick from the player's own move (`previous_position` to `position`), which leaves out pistons and teleports. A step is a rise of 0.01 to 1 block, on the ground before and after. Flying, gliding, swimming, crawling, climbing, riding, sleeping and spectating never count and end a running ease. The offset only lowers the view, by at most 1 block or half the eye height. Third person and a spectated entity keep vanilla's camera.

**Shader key.** Same path as the Shader Packs screen: set `settings.horizon.shader_pack`, save, and the next frame loads it. Works only while playing with no screen, chat or prompt open; the hook leaves out key repeats. A missing file gives "Shader pack not found: <name>" and changes nothing. The environment variable `HORIZON_SHADER_PACK` wins over the pick, so with it set the key changes the setting but not the picture.

Splitscreen's guest shares the window's thread, so slides, steps and the key skip it.

## Hooks and targets

All `HEAD`. Paths in the tables are under `crates/`; `game.rs` and `game/` are in `horizon-client/src/`.

| Injection | Hook v1 or target | Defined at |
|---|---|---|
| `tick` | target `native_hooks::Game<'_>::native_client_tick_post` (no catalog entry) | game/native_hooks.rs:2616 |
| `mods` | `mods` | game/native_hooks.rs:3246 |
| `settings` | `settings` | game/native_hooks.rs:3252 |
| `settings_click` | `settings_click` | game/native_hooks.rs:3256 |
| `key` | `key` | game/native_hooks.rs:2813 |
| `preview_size` | `tooltip_component` | game/native_hooks.rs:7906 |
| `preview_draw` | `tooltip_component_draw` | game/native_hooks.rs:7912 |
| `slot` (cancellable) | target `Game<'_>::draw_slot_item` | game.rs:8269 |
| `slots_drawn` | target `Game<'_>::draw_hovered_slot_highlight` | game.rs:9088 |
| `gui_drawn` | `gui_render_post` | game/native_hooks.rs:2633 |
| `camera` | `camera_pose` | game/native_hooks.rs:3112 |

## Engine names used

| Name | File:line |
|---|---|
| `mod native_hooks`, `mod storage` | game.rs:262, 396 |
| `Options.split_guest` | game.rs:574 |
| `enum Screen` | game.rs:913 |
| `struct DragView` (`slots`) | game.rs:2402 |
| `struct Game` | game.rs:2559 |
| `Game.options`, `.player`, `.previous_position` | game.rs:2629, 2630, 2633 |
| `Game.craft_size`, `.container`, `.screen` | game.rs:2646, 2663, 2740 |
| `Game.settings`, `.sleeping`, `.riding` | game.rs:2976, 2996, 3135 |
| `Game.remote`, `.camera_type` | game.rs:3276, 3523 |
| `Remote.menu` | game/remote.rs:604 |
| `native_block_entity_container` | game/native_hooks.rs:3322 |
| `native_on`, `native_playing`, `native_sprite` | game/native_hooks.rs:10405, 10719, 10818 |
| `native_mod_key`, `native_setting`, `native_set_setting` | game/native_hooks.rs:11189, 11236, 11256 |
| `native_hooks::NativeMod` (import, struct) | game/native_hooks.rs:1009, horizon-client/src/mod_api.rs:413 |
| `native_client_action_bar`, `native_gui_draw_item` | game/native_client_services.rs:515, 521 |
| `creative_tab_open` | game/creative_screen.rs:18 |
| `screen_over_playing` | game/pointer_capture.rs:67 |
| `camera_mob` | game/remote_camera.rs:101 |
| `CameraType::first_person` | game/perspective.rs:119 |
| `storage::is_shulker_box` | game/storage.rs:12 |
| `Game::options_path`, `Game::shader_packs_dir` | game/options.rs:93, 116 |
| Shader pick event this follows | game/options.rs:469 |
| `PlayerMotion.swimming`, `.position`, `.ground` | horizon-client/src/motion.rs:282, 291, 293 |
| `PlayerMotion.spectator`, `.flying`, `.fall_flying` | horizon-client/src/motion.rs:316, 317, 336 |
| `PlayerMotion.pose`, `.dimensions`, `.on_climbable` | horizon-client/src/motion.rs:365, 366, 383 |
| `GroundState.on_ground` | horizon-world/src/ground_support.rs:47 |
| `Pose::Swimming`, `Dimensions.eye_height` | horizon-client/src/pose.rs:15, 76 |
| `Vec3` | horizon-core/src/geometry/mod.rs:100 |
| `TooltipDisplay::for_stack`, `shows` | horizon-client/src/item_tooltip.rs:19, 42 |
| `ItemStack` (`item`, `count`) | horizon-items/src/items.rs:333 |
| `StackData.container`, `ItemStack::data`, `same_item_same_components` | horizon-items/src/item_data.rs:30, 288, 441 |
| `ModContainer.slots` | horizon-client-render/src/chunk/block_entity.rs:250 |
| `shader_pack_list::Entry` (`key`, `title`), `scan`, `resolve` | horizon-client-render/src/shader_pack_list.rs:20, 107, 176 |
| `Settings.horizon`, `Settings::save` | horizon-client-render/src/settings.rs:201, 678 |
| `Graphics.shader_pack` | horizon-client-render/src/graphics.rs:788 |
| `HudBatch` | horizon-client-render/src/hud.rs:1567 |
| `Text: From<String>` | horizon-client-core/src/text.rs:182 |
| Sprite `gui/container/shulker_box` | used at game/storage.rs:433 |
| Sprite `gui/sprites/container/slot` | used at game/stats_screen.rs:514 |

## Unsure to compile

1. `slot` binds `Option<&crate::game::DragView>`, a type private to `game.rs`. `Game` is private in the same way and other bundles bind it, so it should resolve.
2. `slot` and `slots_drawn` target private functions, not hooks: a later Horizon can rename them, and another mod may target them too.
3. `tick` uses a raw target because `native-hooks.json` has no `client_tick_post`.
4. `glue.rs` implements the bundle's `Stack` trait for `ItemStack`. Its `count()` method shares its name with the `count` field, which Rust allows.

## Check in the game

Shift-click, number-key swap and the sort button in a chest at two GUI scales; close or resize mid-slide; a crafting result taken with shift. Stairs, slabs, a piston lift, a jump onto a block, a horse and third person for the step. K with a pack picked, none ever picked, and the pack's file moved away. Unit tests are inline in `comforts.rs`, `slides.rs` and `steps.rs`.
