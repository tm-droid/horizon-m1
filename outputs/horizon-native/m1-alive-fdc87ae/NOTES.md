# M1 Alive 0.1.0

Small client effects that make the world feel lived in. All code here is original. Licence: MIT.

It has not been built with Horizon or run in the game. What was checked: the unit tests of the four logic files pass, and `glue.rs` with every `h_*.rs` type-checks with plain `rustc` against hand-written stubs that copy the engine signatures below (`world_primitives.rs` is the engine's own file). Each injection's bindings were compared with its target by script. Signatures were read in `outputs/tmp/fix9-src` at HEAD `0284ce8`. The foam and the birds were also drawn to a picture with a small projection of their real output, which shows their shapes, not the game's light, depth or shader packs.

## Settings

Options > Mods > M1 Alive. One file per key in `horizon-mods/.horizon-mod-data/m1_alive/`, `on` or `off`, all on by default. Files are written only by a click.

| Key | Feature | When off |
|---|---|---|
| `shore_waves` | Foam that washes up beaches every 6.5 s, a few splashes and a quiet wash | No blocks are looked at, nothing is drawn or played |
| `birds` | A flock of 4 to 9 crosses the sky by day, every 1 to 3 minutes | A flock in sight goes at once |
| `shooting_stars` | A short streak on clear nights, every 1 to 5 minutes | None appear |
| `cave_dust` | Sparse motes in dark caves | No particles are added |
| `leaf_litter` | Leaves fly up behind a sprint through leaf litter | No particles are added |

With the mod turned off in Options > Mods, all are off from the next client tick. Nothing is sent to a server. All of it is for the Overworld only.

## How each works

**Shore waves.** One row of 49 columns is looked at each tick, at y 62, so the 24 blocks around the player take 2.5 s. An edge is still source water beside sand, red sand or gravel, both with air above, in a biome whose id says beach or ocean, or the stony shore. At most 64 edges are kept, the nearest first. Each draws at most 8 flat boxes (4 beyond 14 blocks): an uneven foam line that runs on from edge to edge, and behind it a thin sheet on the sand or a fainter band on the water. Waves are nearly in step along a coast, and some reach further than others. Foam takes the block light and sky light over it, dims at night, fades between 18 and 24 blocks, and isn't drawn behind the viewer or with the eyes under water. The sound is `block.water.ambient` at volume 0.14 and pitch 0.5, from the nearest wave within 12 blocks, at least 3.5 s apart, under the Blocks volume. A splash comes at most every 3 ticks.

**Birds.** World time 0 to 11000, no rain, open sky over the player to start. The flock passes 45 to 90 blocks off and at least 32 above the eyes, never under y 108, and takes about 40 s. Each bird is 5 lines, beats for a while, then glides. It fades in and out about 150 blocks away, and thins with distance as haze would. When rain or evening comes it fades in 2.5 s. It is a picture, not an entity: it can't be hit, heard or found, and each player sees their own. Birds are drawn after the terrain, so hills hide them.

**Shooting stars.** World time 13500 to 22300, no rain, open sky. A streak of 6 lines, 13 to 24 degrees long in under a second, 35 to 67 degrees up at its start. It is placed near the far plane, so clouds pass in front of it.

**Cave dust.** Where the player's eyes get no sky light and block light 10 or less. One mote at most every 5 ticks, 1.6 to 7.6 blocks away, only in air without sky light. A mote is a tiny box of our own, as vanilla's motes are nearly black: it drifts, sinks a little and lives 80 to 140 ticks, and no more than 20 are alive. It is as bright as the block light where it began, so it shows near torches and hardly in the black, and tells nothing about the cave. A dark, closed room above ground counts as a cave.

**Leaves.** While sprinting with the feet in `leaf_litter`: one `tinted_leaves` particle at most every 3 ticks, in the biome's dry foliage colour.

**Cost.** When there is no foam and nothing in the sky, a frame costs a few checks and allocates nothing. The worst coast adds 512 flat boxes to a frame (a straight one about 300), 20 motes 20 small ones, a flock 45 lines, a star 6. A paused game or the title does no work each tick; a paused world still shows the frame it stopped at. An open inventory doesn't stop the world, so it doesn't stop these. The Particles option applies to the splashes and leaves, not to foam, dust, birds and stars.

State resets on `client_level_load`, when there is no player, and outside the Overworld. Splitscreen's guest has none of the features.

## Hooks and targets

All `HEAD`. Paths are under `crates/horizon-client/src/`.

| Injection | Hook v1 or target | Defined at |
|---|---|---|
| `alive_tick` | target `native_hooks::Game<'_>::native_client_tick_post` (no catalog entry) | game/native_hooks.rs:2616 |
| `alive_level_load` | `client_level_load` | game/native_hooks.rs:2347 |
| `alive_mods` | `mods` | game/native_hooks.rs:3246 |
| `alive_settings` | `settings` | game/native_hooks.rs:3252 |
| `alive_settings_click` | `settings_click` | game/native_hooks.rs:3256 |
| `alive_primitives` | target `native_hooks::Game<'_>::native_world_primitives` (no catalog entry) | game/native_hooks.rs:2982 |

The engine draws world primitives after the terrain, water, clouds and entities (`horizon-client-render/src/gfx.rs:10997`), without light or fog of their own. Under a shader pack they show only with our patch `pack-primitives` (in `fix9-stack.txt` and `fix10-stack.txt`), drawn into the pack's scene after its own water and before its final passes.

## Engine names used

| Name | File:line |
|---|---|
| `Options.split_guest` | game.rs:574 |
| `Game.res`, `.world`, `.options`, `.player`, `.yaw` | game.rs:2561, 2606, 2629, 2630, 2640 |
| `Game.pause`, `.renderer`, `.settings`, `.locator_camera` | game.rs:2736, 2743, 2976, 3065 |
| `eye_position`, `sky_darken`, `terrain_distance` | game.rs:3723, 11688, 16639 |
| `Resources::facts` | game.rs:2166 |
| `spectator` | game/game_mode.rs:32 |
| `native_dimension` | game/machines/native_items.rs:32 |
| `native_biome_tint` | game/native_chunk_snapshot.rs:138 |
| `native_add_particle` | game/native_client_particles.rs:33 |
| `native_on`, `native_light`, `native_weather`, `native_day_time` | game/native_hooks.rs:10405, 10465, 10476, 10482 |
| `native_window`, `native_play_local_sound`, `native_block`, `native_biome` | game/native_hooks.rs:10726, 10738, 11061, 11069 |
| `native_setting`, `native_set_setting` | game/native_hooks.rs:11236, 11256 |
| `WorldPrimitives::line`, `filled_box` | world_primitives.rs:84, 112 |
| `PlayerMotion.position`, `.sprinting`, `.fluids` | motion.rs:291, 361, 407 |
| `PlayerFluids.was_eye_in_water` | motion/fluids.rs:89 |
| `World.chunks`, `block`, `is_air` | horizon-client-render/src/world.rs:64, 402, 459 |
| `Chunk::biome`, `BiomeColors.dry_foliage` | horizon-client-render/src/chunk.rs:804, biome.rs:401 |
| `Renderer.config`, `Settings.cloud_range` | horizon-client-render/src/gfx.rs:1152, settings.rs:132 |
| `camera::depth_far` | horizon-client-render/src/camera.rs:857 |
| `ParticleOptions::simple`, `colored` | horizon-client-render/src/particles.rs:63, 175 |
| `StateFacts.name`, `.fluid_level`, `.fluid_falling` | horizon-items/src/blocks.rs:36, 56, 57 |

## Limits

1. Shores are looked for at y 62 only, the normal world's sea. A client isn't told a world's sea level, so worlds with another one have no foam.
2. Foam is a flat tint, not a texture. A pack whose water moves up and down may cover the foam on the water; the foam on the sand stays.
3. A shader pack tones foam, birds and stars with its own final passes, so their strength differs by pack. A pack that draws its own clouds may show a star in front of them.
4. Line widths use the last frame's field of view, so a fast zoom is one frame late.
5. `Game`'s fields are private to `game.rs`; `glue.rs` reads them as a child module, as the other M1 mods do. `alive_tick` and `alive_primitives` are not in the hook catalog, so a later Horizon can rename them.
6. The mixin tool was not run, as planning calls cargo.

## Check in the game

Start with `HORIZON_ALIVE_TEST=1 tools/play-offline.sh`. This makes a flock cross ahead of the player 2 s after joining and 2 s after the last one left, and a shooting star ahead every 2 to 3 s, at any time and in any weather. Look about 25 degrees up. Only the value `1` counts. The other effects don't need it. The commands need cheats.

- Birds: `/time set 6000`, `/weather clear`, with and without the shader pack. Small, dark, beating then gliding; hidden by hills; no stutter. Without the variable: a flock within 3 minutes, `/weather rain` fades it in 2.5 s, and `/time set 12000` does too.
- Stars: `/time set 18000`, `/weather clear`, with and without the pack. A quick thin streak behind the clouds. Without the variable: one within 5 minutes, none in rain.
- Shore: `/locate biome minecraft:beach`, go there, stand on the sand by the water at y 63, wait 3 s. Foam comes in and runs back every 6.5 s, with a quiet wash. No flicker against sand or water. Repeat at `/time set 18000` (grey, not glowing), with a torch on the edge, under the pack, with the head under water (no foam), and at `/locate biome minecraft:river` (none).
- Dust: `/tp @s ~ -20 ~` in a cave, or `/fill ~-6 ~ ~-6 ~6 ~4 ~6 air` deep down, then one torch 5 blocks away. A few motes near the light; none under open sky, next to several torches, or in the Nether.
- Leaves: `/fill ~-8 ~ ~-8 ~8 ~ ~8 minecraft:leaf_litter` on flat ground, then sprint. None when walking.
- Every switch off, then the whole mod off: the same as vanilla. Pause while foam moves: it stands still. Nether and back, and leave and join a world.
- Frame time on a long beach with `shore_waves` on and off.

Unit tests are inline in `alive.rs`, `shore.rs`, `sky.rs` and `dust.rs`.
