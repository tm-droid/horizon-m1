# M1 Moments 0.1.0

Small client features that make moments feel like something. All code here is original. Licence: MIT.

It has not been built with Horizon or run in the game. What was checked: the unit tests of the five logic files pass, and `glue.rs` with every `h_*.rs` type-checks with plain `rustc` against hand-written stubs that copy the engine signatures below. Signatures were read in `outputs/tmp/fix9-src` at HEAD `2b64e1f`. Commit `fdc87ae` is not in that tree's git, so the two were not compared.

## Settings

Options > Mods > M1 Moments. One file per key in `horizon-mods/.horizon-mod-data/m1_moments/`, `on` or `off`, all on by default. Files are written only by a click.

| Key | Feature | When off |
|---|---|---|
| `distant_thunder` | Thunder arrives at 340 m/s (8 s at most), quieter and lower from far away | Every clap passes the sound hook untouched. A clap already on its way still plays, once |
| `blast_hearing` | World sounds are dulled for up to 2.5 s after a close blast | Volume and pitch are not touched |
| `blast_kick` | A camera jolt of up to 3 degrees after a close blast | Nothing is added to the camera shake |
| `elytra_banking` | The first-person view rolls up to 20 degrees into turns while gliding | The view's pose is returned as it came |
| `body_effects` | Cold breath, dripping after water, minecart sparks | No particles are added |
| `pet_animals` | Y pets the friendly animal you look at | The key does nothing |
| `place_titles` | The biome's name on entering it | Nothing is drawn and no biome is asked for, unless `body_effects` needs it |
| `chat_mention` | A soft chime when someone says your name | Chat is not read |

With the mod turned off in Options > Mods, all are off from the next client tick. Nothing is sent to a server by any of them.

The key is `pet`, default `key.keyboard.y`, free in the engine's defaults. It is changed on the mod's own page (`options_ui.rs:2598`).

## How each works

**Thunder.** The sound hook sees `entity.lightning_bolt.thunder` start, cancels it and keeps its place and pitch. The client tick hands it back through `native_play_local_sound` with the delay. When it starts for the second time it is recognised by its exact place and pitch and let through, so it plays once. Within about 8 blocks the delay rounds to nothing and vanilla's clap plays. Loudness follows distance down to 30 percent, pitch down to 70 percent of the original (never under the engine's 0.5). At most eight claps wait at once; more play as vanilla's. The bolt's `impact` sound is left alone. Claps wait in the engine's own queue, which stands still while the game is paused. A clap from a world or dimension that was left is not heard.

**Blasts.** Read from the explosion packet; strength falls from 1 at the centre to 0 at twice the radius plus 4 blocks (12 blocks for TNT). It starts at the end of the tick, so the blast's own sound is whole. Wind charges are skipped. The engine has no filter a mod can reach, so "muffled" is quieter (to 25 percent) and slightly lower. It applies to sounds that start or update in that time; a one-off sound already playing is not changed. Music, records, voice and interface sounds stay clear. The kick goes through the engine's own camera shake, which scales it with Distortion Effects.

**Banking.** Yaw change per tick, eased in two steps, read between ticks. It is multiplied into the picture's pose only, where vanilla's hurt tilt goes; `yaw`, `pitch`, aim and packets are not touched. Distortion Effects scales it. Third person and a spectated entity keep vanilla's view.

**Body effects.** A budget of 6 particles, refilled by 2 a tick, covers everything. Breath shows about every 3.5 s in biomes whose id says snow, frozen or ice spikes, and in the grove and jagged peaks. In first person it is a faint wisp half a block under the eyes, and none when looking down. Drips last 4 s and start below the chest in first person. Sparks come from up to 3 carts within 24 blocks that move at 6 m/s or more on rails, your own first. Dead, invisible and spectating players have no breath or drips. The Particles option applies.

**Petting.** The nearest mob within 3 blocks and in front of any block. Hearts, and the animal's own voice (cats purr, wolves pant), 15 ticks apart. Hostile mobs, villagers, players and angry wolves are left out. Silent animals give hearts only. Holding or using an item is not affected.

**Places.** The biome is read every 5 ticks. After 40 ticks inside, a biome not seen for 5 minutes is named with the game's translation, or with a tidied id when a data pack gives none. It sits a fifth of the way down, below any boss bars and above vanilla's title. It waits while a vanilla title, an earlier name or F3 shows, and gives way to a vanilla title. With too many boss bars for the space it is not drawn. It is part of the HUD's title layer, so F1 hides it. Finding the bars copies their list once a tick while a name shows; frames only draw the text.

**Mentions.** Whole word, any case, formatting codes ignored, at most once every 5 s. Your own messages don't count. Servers whose plugins send chat as system messages don't trigger it, because those can't be told from server notices.

State resets on `client_level_load` and when there is no player; the list of recently seen biomes lasts over a dimension change. Splitscreen's guest has none of the features, and while one plays, thunder and hearing are vanilla for both.

## Hooks and targets

`HEAD` unless said. Paths in the tables are under `crates/`; `game.rs` and `game/` are in `horizon-client/src/`.

| Injection | Hook v1 or target | Defined at |
|---|---|---|
| `tick` | target `native_hooks::Game<'_>::native_client_tick_post` (no catalog entry) | game/native_hooks.rs:2616 |
| `level_load` | `client_level_load` | game/native_hooks.rs:2347 |
| `mods` | `mods` | game/native_hooks.rs:3246 |
| `settings` | `settings` | game/native_hooks.rs:3252 |
| `settings_click` | `settings_click` | game/native_hooks.rs:3256 |
| `key` | `key` | game/native_hooks.rs:2813 |
| `packet` | `client_packet` | game/native_hooks.rs:8380 |
| `shake` | `camera_shake` | game/native_hooks.rs:2973 |
| `bank` (`RETURN`) | target `native_hooks::Game<'_>::native_shake_matrix` | game/native_hooks.rs:12236 |
| `layer` | `gui_layer_post` | game/native_hooks.rs:2669 |
| `chat` | target `remote::Game<'_>::chat_received` | game/remote.rs:1980 |
| `sound` | target `horizon_client_lib::sound_playback::native_sound_play` | horizon-client/src/sound_playback.rs:14 |

The catalog's `client_chat_received` is not used: `chat_received` returns before it when no trait mods are installed (game/remote.rs:1988).

## Engine names used

| Name | File:line |
|---|---|
| `Options.split_guest`, `struct Game` | game.rs:574, 2559 |
| `Game.res`, `.gui`, `.world`, `.options`, `.player`, `.clock` | game.rs:2561, 2598, 2606, 2629, 2630, 2632 |
| `Game.yaw`, `.pitch`, `.potions`, `.pause`, `.debug` | game.rs:2640, 2641, 2667, 2736, 2737 |
| `Game.audio`, `.mobs`, `.titles`, `.carts`, `.riding` | game.rs:2814, 2870, 2937, 3087, 3135 |
| `Game.remote`, `.boss_overlay`, `.camera_type` | game.rs:3276, 3503, 3523 |
| `eye_position`, `mob_hit_within`, `before_block` | game.rs:3723, 11727, game/frames.rs:256 |
| `screen_effect_scale` | game/fov.rs:40 |
| `spectator` | game/game_mode.rs:32 |
| `own_uuid` | game/locator_bar.rs:61 |
| `camera_mob` | game/remote_camera.rs:101 |
| `CameraType::first_person` | game/perspective.rs:119 |
| `screen_over_playing` | game/pointer_capture.rs:67 |
| `Remote.session`, `Session.name` | game/remote.rs:511, horizon-client/src/net.rs:111 |
| `Minecart.id`, `.position`, `.previous` | game/minecarts.rs:99, 101, 102 |
| `PotionState.effects`, `PlayerEffects::get` | game/potions.rs:437, horizon-client-render/src/effects.rs:250 |
| `native_on`, `native_playing`, `native_window` | game/native_hooks.rs:10405, 10719, 10726 |
| `native_play_local_sound`, `native_text_width`, `native_biome` | game/native_hooks.rs:10738, 10775, 11069 |
| `native_mod_key`, `native_setting`, `native_set_setting` | game/native_hooks.rs:11189, 11236, 11256 |
| `NativeMod` (import, struct), `NativeShake` | game/native_hooks.rs:1009, horizon-client/src/mod_api.rs:413, game/native_hooks.rs:1894 |
| `native_add_particle` | game/native_client_particles.rs:33 |
| `ClientboundPlayPacket`, `Clientbound::Explode`, `struct Explode` | horizon-client/src/mod_api.rs:81, horizon-protocol/src/packets/play.rs:2094, 1129 |
| `PlayerMotion.position`, `.fall_flying`, `.sprinting` | horizon-client/src/motion.rs:291, 336, 361 |
| `PlayerMotion.dimensions`, `.health`, `.fluids` | horizon-client/src/motion.rs:366, 403, 407 |
| `PlayerFluids.was_touching_water`, `.was_eye_in_water` | horizon-client/src/motion/fluids.rs:87, 89 |
| `Dimensions.height`, `.eye_height` | horizon-client/src/pose.rs:75, 76 |
| `PlayerHealth::dead_or_dying` | horizon-client/src/health.rs:394 |
| `Mob.kind`, `.position`, `.invisible`, `.extra`, `.silent` | horizon-client/src/mobs.rs:1439, 1440, 1489, 1492, 1509 |
| `MobType.id`, `Extra.anger`, `Mob::bounds`, `Mob::alive` | horizon-client/src/mobs.rs:378, 1136, 3346, 3376 |
| `Mob::height`, `Mob::is_baby` | horizon-client/src/mobs/living.rs:573, 581 |
| `variant_sound` | horizon-client/src/mobs/finalize.rs:2299 |
| `JoinList: Deref<Target = Vec<T>>` | horizon-client/src/join_seq.rs:94 |
| `Aabb::min_position`, `max_position` | horizon-core/src/geometry/mod.rs:353, 357 |
| `World::block` | horizon-client-render/src/world.rs:402 |
| `BlockFacts::get`, `StateFacts.name` | horizon-items/src/blocks.rs:513, 36 |
| `FixedStep::camera_fraction` | horizon-client/src/clock.rs:428 |
| `BossOverlay::bars`, `now_millis` | horizon-client/src/boss_overlay.rs:150, 14 |
| `Titles.time` | horizon-client-render/src/hud_overlays.rs:247 |
| `Audio.listener`, `Audio::play_after` | horizon-client-render/src/audio.rs:232, 1445 |
| `SoundPlayback` | horizon-client-render/src/sound_engine.rs:890 |
| `SOUND_SOURCES` (the order the muffle relies on) | horizon-client-core/src/sound_source.rs:4 |
| `ParticleOptions::simple`, `dust` | horizon-client-render/src/particles.rs:63, 168 |
| `HudBatch` (`vertices`, `scale`, `width`, `height`), `rgba` | horizon-client-render/src/hud.rs:1567, 1618 |
| `HudBatch::scale_since`, `text_styled` | horizon-client-render/src/hud.rs:1820, 1983 |
| `lang::get`, `lang::has` | horizon-client-core/src/lang.rs:581, 598 |
| `Text::literal`, `Text::plain` | horizon-client-core/src/text.rs:191, 396 |

## Unsure to compile

1. `sound.rs` is a public module of `client_lib.rs`. `glue.rs` reaches it as `horizon_client::m1_moments_sound`, through the `pub use horizon_client_lib::*` in `lib.rs`.
2. `bank` is a `RETURN` with two early returns in the target. Only its return type and bindings were compared; the mixin tool was not run, as planning calls cargo.
3. `chat`, `sound`, `tick` and `bank` target functions that are not in the hook catalog, so a later Horizon can rename them.
4. `Game`'s fields are private to `game.rs`; `glue.rs` reads them as a child module, as M1 Comforts does.

## Check in the game

- `/summon lightning_bolt` at 5, 170 and 400 blocks: at once, 0.5 s and 1.2 s after the flash, once each. Pause during the wait. Leave the world during the wait. Turn the switch off during the wait.
- TNT at 3, 8 and 15 blocks with a mob nearby; each blast switch alone; Distortion Effects at 0; a wind charge does nothing.
- Glide and turn both ways: the horizon tilts as if leaning into the turn. Land, open chat and pause mid-turn. Arrows shot in a bank still land on the crosshair.
- Stand, sprint and look down in a snowy biome, first and third person. Leave water. Ride a powered rail, then watch a cart go by.
- Y on a cat, wolf, cow, baby and fox; through a wall; on a zombie; on an angry wolf; with chat open.
- Walk plains to desert and back; run along a border; `/title` and a boss bar at the same time; F1, F3, GUI scales 1 to 4; Nether and back; another language.
- A second account: your name, your name inside a longer word, twice in 5 s, and your own message.
- Every switch off, then the whole mod off: the same as vanilla.

Unit tests are inline in `moments.rs`, `sound.rs`, `motion.rs`, `body.rs` and `places.rs`.
