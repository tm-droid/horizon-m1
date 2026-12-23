# Port feasibility: Horizon M1 fdc87ae -> upstream nightly f1bb66f (2026-11-22)

Date: 2026-11-25. Read-only spike: no cargo, no build, no game run.
Prior research: `docs/research/upstream-2026-11-25.md` (patch table: 12 UPSTREAMED, 11 NEEDED, 13 CONFLICT).

## Verdict

**Conditional GO for a parity port.** Every current feature can be reached with registry mods, built-ins
or small in-tree ports, and MakeUp-UltraFast-9.6 passes the f1bb66f translator rules by code reading.
**NO-GO for "the same 14 mods, unchanged".** Our `horizon-mixin.toml` `[[injection]]` mods target
`native_hooks::Game::native_*` functions that no longer exist in f1bb66f, and the launcher refuses the old format since 0.2.102.

The GO has three conditions:
1. the registry native mods we need are rebuilt against our own build (route A or B below);
2. the dylib game route A is benched against the monolithic thin-LTO build (median of 3, the gain or loss must be at least 2% to count);
3. MakeUp is checked visually in a real run.

Estimated rework: about 2-3 weeks of agent work in total (see "Rework estimate").

## Source

- Tree: `~/Developer/Tanush Coding/Horizon/outputs/horizon-src-nightly/nightly-2026-11-22-f1bb66f/` (200M, 73 crates).
  The tarball comes from `codeload.github.com/not-exist/horizon/tar.gz/f1bb66f353...`, because `github.com/horizon-rust` returns 404.
- `git get-tar-commit-id` returns `f1bb66f353cf67f2aa4665293fc75c8d91186fc7`. That hash is also in `.source-commit`.
- The tree is git-ignored by `.gitignore:28` (`/outputs/horizon-src-nightly/`). The tarball is kept at `outputs/horizon-src-nightly/dl-f1bb66f/f1bb66f.tar.gz` (60,692,351 B).
- The tree is not a git checkout. `developer-install` needs a committed checkout, so step 1 below runs `git init` on a copy.

## Mod loading on a self-built binary

The loader is `crates/horizon-mod-host/src/native_libraries.rs`. It runs these checks:
- It reads `native-mods.json` beside the executable. Each row holds `file`, `sha256`, `mod` and `identity`.
- `verify()` (lines 24-70) checks the identity:
  - the first token must equal `GAME_BUILD_ID = env!("HORIZON_GAME_BUILD_ID")`, which is compile-time: the build's commit, from the environment or `git rev-parse HEAD`;
  - the last token must equal `RUSTC_VERSION`, which is `1.99.1` (`tools/ci/rust-version`).
- The file must be a single path component and not a symlink, and its sha256 must match.
- `load()` (lines 72-136) does the following:
  - dlopens each library;
  - checks that `horizon_native_build()` returns exactly the row identity;
  - only after every library passes, calls `horizon_native_mod_v1`.
- If any check fails, the game prints `Horizon: refusing native startup: ...` and exits with code 1.
- **The game has no crypto signature or notarization gate.** The gates are in the launcher:
  - `developer-install --trust-unsigned`;
  - `native-build --trust-native-code`;
  - a release SDK needs a signed `SHA256SUMS`, while a developer SDK is checked only by identity (`launcher/src/native_mods/prebuilt.rs`, `check_identity`, about lines 377-398: commit, host target, side, `release: 1.99.1`).

Mods compiled against the official f1bb66f SDK cannot load in our patched binary:
- The build id differs: it is our commit, not f1bb66f.
- Spoofing the id would still leave the mod dylibs linked against the official `libhorizon_client.dylib` (built with `-C prefer-dynamic`, see `tools/prebuilt_game.py`). Any layout or ABI drift from our patches would then be undefined behaviour.

What must match: game commit, rustc 1.99.1, `aarch64-apple-darwin`, side (client), SDK `package_format`, the SDK's fixed feature set (`E_NATIVE_FEATURES`), and the opt-level=3 SDK profile.

Can we build the mods ourselves? **Yes.** The launcher's toolchain is at `~/Library/Application Support/horizon-launcher/rust/1.99.1-aarch64-apple-darwin/bin/` (rustc 1.99.1 58cf8f9c3 2026-10-13).

Routes:

| Route | How | Keeps monolithic thin-LTO build? | Notes |
|---|---|---|---|
| A. Developer SDK | commit the patched tree, build the program, `python3 tools/prebuilt_game.py build SDK_FOLDER`, `horizon-launcher developer-install CHECKOUT --program <exe> --trust-unsigned`, then `HORIZON_LAUNCHER_DEVELOPER_SDK=SDK_FOLDER horizon-launcher native-build MODS --version DEVELOPER_TAG --trust-native-code` | No: the launcher installs the SDK's fixed `horizon_native_game` (dylib, `-rpath @executable_path`) | This is the documented route (`docs/modding/src/how-to/native-mods/07-local-developer-builds.md`). The string `HORIZON_LAUNCHER_DEVELOPER_SDK` is present in the installed launcher 0.2.97 binary. Performance cost is unknown and must be benched. |
| B. Static link | add mod crates to the workspace and replace `horizon_mod_host::main_with(Vec::new(), &[], &[], startup)` in `crates/horizon-game/src/lib.rs` with `ModEntry::new(id, hooks())` entries plus `BuiltMod` rows | Yes | This is not a launcher route: we lay out mod packages/data beside the exe ourselves (`Runtime::load` reads `exe.with_file_name(NATIVE_DIR)/<id>`). It is a small in-tree patch, but untested upstream. |
| C. Wasm mods | install as-is (api 0.2) into the game dir's `horizon-mods/` | Yes | No build pin. Needs `horizon-wasm-std.wasm` beside the game. |
| import-build + native mods | - | - | **Does not work.** `native_mods::base_for` resolves an imported build to its base version, so native-build uses the base's commit and SDK. |

## Mod strategy (feature parity for `mods.lock.tsv`, 14 rows)

| Feature (ours) | f1bb66f source | Kind | Work |
|---|---|---|---|
| Zoom (C) | official `zoom` | wasm 0.2 | none; configurable key and wheel zoom |
| Jade | `jade_horizon` 0.1.1 | wasm | none |
| FPS overlay | `fps_overlay` 3.0.2 | wasm | none |
| Toggle sprint | vanilla `toggle_sprint` setting | built-in | none |
| Fullbright | built-in Horizon Extras `fullbright` | built-in | the G key needs a small patch or the `gamma` registry mod (native, pin 0a875da). There is no gamma API in mod_api |
| Dynamic lights | built-in Extras `dynamic_lights` | built-in | none (alternative: `netfeez_aurora_lights`, native f037744) |
| dynamic-fps | `dynamicfps` 0.2.1 | native 5ef7734 | rebuild; background caps only. Idle cap off equals our setting |
| AppleSkin | `appleskin_hzn` 0.2.0 | native 5ef7734 | rebuild |
| Status effect HUD | `statuseffectbars` | native f00125f | rebuild |
| Armor HUD | `ukus_armor_hud` (native f00125f) or `fluxxy_pvp` (wasm) | native/wasm | rebuild, or none |
| Minimap / world map / waypoints | `minimap_worldmap_waypoints_reworked` 0.7.9 (fork of daniliammo's) | native 0a875da | rebuild. Wasm fallback: `eternity_world_map` / `world_atlas`. Keep our `settings.ini` and data dir |
| Held-item info | registry `durability`/`itemtooltip` are partial | port | S-M: `gui_layer_draw` + `item_stack` draw |
| Crosshair indicator | none equivalent (`centered_crosshair` is a different feature) | port | S: `gui_layer_draw` + `client_view.crosshair_target` |
| Light overlay (F7) | none | port | M: `submit_custom_geometry`/`world_drawn` + `brightness(LightLayer, pos)` + `input_key` |
| Chat heads | none | port | M: `customize_chat_overlay` / draw |

Hooks referenced come from `crates/horizon-mod-vocab/src/hooks` (752 hooks).

Recommended: wasm and built-ins as-is; native registry mods and our 4-5 ports built with **route A**. If the bench shows the dylib game is more than 2% slower, switch to **route B** and statically link the same crates. Our old in-tree mixin path (horizon-mixins `5a64af938ec8`, `outputs/horizon-runtime/build-fast-fdc87ae.py`) is dropped.

Risk: whether each native registry mod is API-only (that is, it fits another build through `uses.json`) is **unknown**, because their sources were not fetched. A mod with `[native.*]` or internals must be repinned or edited to build against our commit.

Note: `HORIZON_MOB_TURN` is a compile-time `option_env!` (`mob_islands.rs:126`). With native trait mods present, the mob loop stays serial. This may cost performance; include it in the bench.

## MakeUp status

- The pack is `MakeUp-UltraFast-9.6.zip` (`pickedShaderPack`): 359 files, only `.vsh`/`.fsh`/`.glsl`, with no gsh, tcs/tes, compute, buffer objects or image store.
- New horizon-shaders refusals since fdc87ae: buffer-object file missing or too big, tessellation skipped, workGroups limits, PNG size, division by zero in an expression. None apply.
- Commit 393c621465 refuses only native WGSL packs on OpenGL, which is irrelevant here.
- Packed layout:
  - 80a04efb53 disabled the packed layout for GLSL packs;
  - 917f45a488 (in f1bb66f) re-enabled it when `pack_terrain_flat`;
  - current code: `want_packed_layout(has_flat, has_pack, pack_terrain_flat, packed_on)` at `gfx.rs:12840`.
- **Verdict: accepted by code reading. Rendering correctness and performance are UNVERIFIED and need a run.**

## Runtime knobs (f1bb66f; paths under `crates/` unless noted)

New env vars:

| Var | Location |
|---|---|
| HORIZON_DAB, _START_DISTANCE, _MAX_TICK_FREQ, _ACTIVATION_DIST_MOD | mobs/dab.rs:50-62 |
| HORIZON_DECODER_PRIORITY | horizon-threads/src/lib.rs:329 |
| HORIZON_DEVICE_OPEN_TIMEOUT | gfx/device.rs:256 |
| HORIZON_FAR_PACK | lod/packed.rs:46 |
| HORIZON_GPU_PASS_DETAIL | client_perf.rs:30 |
| HORIZON_HDR_DISPLAY | gfx/hdr.rs:211 |
| HORIZON_HEAP_SAMPLE_KIB | heap_sample.rs:427 |
| HORIZON_HOT_PATHS / HORIZON_HOT_PATHS_ONLY | loading_window.rs:393 / hot_paths/mod.rs:84 |
| HORIZON_MAX_ENTITY_COLLISIONS | mobs/push.rs:27 |
| HORIZON_MEASURE_BLOCK_ENTITIES / _SECTION_MARKS / _SKINS | block_entities.rs:1722, gfx.rs:15451, skins.rs:1865 |
| HORIZON_MENU_STYLE | horizon_look.rs:14 |
| HORIZON_MESH_SHADER | gfx/mesh_shader.rs:47 |
| HORIZON_METAL_LEGACY_INTEL | wgpu-hal metal/device.rs:330 |
| HORIZON_MOB_TURN (build time) | mob_islands.rs:126 |
| HORIZON_PARALLEL_TICK | parallel.rs:19 |
| HORIZON_PROFILE | profile_capture.rs:38 |
| HORIZON_RAY_TRACING / HORIZON_RT_CHUNKS | rt/query.rs:150 / rt/scene.rs:576 |
| HORIZON_SAVE_THREADS | compression_pool.rs:51 |
| HORIZON_SERIAL_TICK | horizon-threads lib.rs:71 |
| HORIZON_STACK_REEXEC | guest-stack lib.rs:259 |
| HORIZON_STATE_DIGEST* | state_digest.rs:30,34; integrated.rs:837 |
| HORIZON_SUPERVISED | launch_api.rs:123 |
| HORIZON_TERRAIN_LOOKS | gfx/looks.rs:19 |
| HORIZON_WASM_STD | native_config_files.rs:871 |
| WGPU_DX12_COMPILER, HORIZON_ACQUIRE_FENCE | Windows / Vulkan only |

Kept env vars:

| Var | Location |
|---|---|
| HORIZON_WORKER_THREADS | threads lib.rs:52 |
| HORIZON_JOB_THREADS | jobs.rs:207 |
| HORIZON_SUBMIT_THREAD | gfx/submit.rs:19 |
| HORIZON_PACKED_QUADS | gfx.rs:485 |
| HORIZON_FLAT_DRAWS | gfx.rs:4356 |
| HORIZON_GPU_CULL | gfx.rs:4541 |
| HORIZON_GRAPHICS_API | gfx.rs:12947 |
| HORIZON_VISBUFFER | visbuffer.rs:32 |
| HORIZON_SPRITE_SPLIT | gfx.rs:2086 |
| HORIZON_SHADER_PACK* | shader_packs.rs:82, pack_post.rs:403/3014, pack_images.rs:550, client_perf.rs:29 |
| HORIZON_OCCLUSION_PROFILE | occlusion_culling.rs:854 |
| HORIZON_FRAMEGEN_DEBUG | frame_gen.rs:46 |
| MIMALLOC_PURGE_DELAY | threads lib.rs:1116 |
| WGPU_BACKEND | gfx.rs:14561 |
| WGPU_VALIDATION_INDIRECT_CALL | gfx.rs:14560 |
| WGPU_ALLOW_UNDERLYING_NONCOMPLIANT_ADAPTER | gfx.rs:13718 |
| HORIZON_STILL | clock.rs:9 |
| HORIZON_SPIKES | launch_options.rs:218 |
| HORIZON_PLAYER_NAME | launch_options.rs:222 |
| HORIZON_CONTROL | control.rs:158 |
| HORIZON_HOME, HORIZON_RESOURCES | - |

Gone env vars: HORIZON_HDR_FRAME, HORIZON_HDR_LIGHTING, HORIZON_MOD_API_INJECTIONS, HORIZON_DRAGON_RENDER_OUTPUT.

`horizon-graphics.txt` is parsed by `crates/horizon-client-render/src/graphics.rs`, lines 1124-1220 (49 keys):
- New keys: `opaqueIce`@1137, `parallelTick`@1138, `dynamicResolution`@1182, `targetFps`@1183, `upscalingSharpness`@1188, `hdrLook`@1198, `hdrUiNits`@1201, `hdrColorBoost`@1210, `hdrFailedStart`@1211, `safeStart`@1212, `watchdogApi`@1217, `watchdogDriver`@1218.
- Gone keys: `blueMapRadius`, `blueMapAutoDetect`, `hdrSmoothGradients`. Our file has these; they will be ignored. Drop them.
- Still present: `sky`:1167, `fog`:1168, `weather`:1169, `workers`:1180, `fxaa`:1184, `taa`:1185, `upscaling`:1187, `hdr`:1197, `overlay`:1220.
- `hdrKey` is parsed in neither version.

## CONFLICT patches (dry run of remapped patches against clean f1bb66f)

| Patch | Failed hunks | Upstream churn in target | Size |
|---|---|---|---|
| pbr-cpu-drop | 1/7 | small | S |
| player-lean | 1/3 | cem_anim.rs 54 lines (upstream now does `.to_radians()` at 586/631/634/647, so re-check whether our degrees fix is still needed) | S |
| fix-cem-part-texture | 1/29 | small | S |
| test-fixes | 2/4 | tests only | S (likely drop) |
| fix-pack-entity-id | 1/1 | game.rs split | S |
| fix-mooshroom-mushrooms | 1/3 | +117 patch, context moved | S |
| particle-cull | 4/9 | moderate | M |
| pass-merge | 2/3 | pack_post.rs 6335 -> 6703 lines, 956 changed | M |
| fix-pack-swirl | 4/6 | pack_entities.rs 1630 -> 1872, 276 changed; `fn plain`/`fn prepare` remain | M |
| fix-charged-aura | 4/7 | entity pipeline rework | M |
| adaptive-upload | 4/7 | `remote.rs` gone, needs re-homing | L |
| anim-frame-compact | 10/14 | sprites.rs 1430 -> 2791 lines, animate.rs 297 changed; fd70c6aa (in f1bb66f) touches the same path, so this may be partly upstreamed | L (or drop) |
| fix-slime-translucent | 9/13 | entity_batch.rs 551 -> 940, 517 changed (GPU entity posing) | L (may be fixed upstream; check visually first) |

Totals: 6 S, 4 M, 3 L. The 11 NEEDED patches apply cleanly (prior report). The 12 UPSTREAMED patches are dropped.

## Rework estimate

These are rough figures, not measured:

| Item | Estimate |
|---|---|
| S patches | about 1-2 h each, about 9 h |
| M patches | about 4 h each, about 16 h |
| L patches | about 1-1.5 days each, about 3-4 days; less if anim/slime turn out upstreamed |
| 4-5 mod ports (held-item, crosshair, light overlay, chat heads, G key) | about 3 days |
| Registry mod rebuilds/repins | about 1 day if they fit, more if any use internals |
| Builds (program + SDK, one at a time), developer-install, bench, visual checks | about 2 days |

**Total: about 2-3 weeks.**

## Port steps

1. Run `~/Developer/Tanush Coding/Horizon/tools/config-sync.sh snapshot` and commit `config/` in the repo.
2. Copy `outputs/horizon-src-nightly/nightly-2026-11-22-f1bb66f/` to a work dir outside `outputs/`. Run `git init`, commit it as `f1bb66f` (clean base), then make the commit that holds our patches. Our commit's hash becomes `HORIZON_GAME_BUILD_ID`.
3. Apply the 11 NEEDED patches. Rework the 13 CONFLICT patches in the order S, then M, then L. Before porting anim-frame-compact, fix-slime-translucent and fix-pack-swirl, check whether upstream already fixed them.
4. Edit `horizon-graphics.txt` with the game closed: drop `blueMapRadius`, `blueMapAutoDetect`, `hdrSmoothGradients`, and choose values for the new keys you want (`parallelTick`, `targetFps`, `dynamicResolution`).
5. Write the mod ports (held-item info, crosshair indicator, light overlay F7, chat heads, G-key fullbright) as `mod_api` crates, not mixins.
6. Build the program with the m1 profile (release + thin LTO + cgu=1), plus the companions `horizon-ctl`, `horizon-prepare`, `horizon-server` and `horizon-wasm-std.wasm`, and `exporters/manifest.json`. ONE build at a time, with at least 8 GiB of free disk.
7. Build the SDK: `python3 tools/prebuilt_game.py build SDK_FOLDER` (separate build).
8. Run `horizon-launcher developer-install CHECKOUT --program <exe> --trust-unsigned`. It returns a `developer-...` tag.
9. Run `HORIZON_LAUNCHER_DEVELOPER_SDK=SDK_FOLDER horizon-launcher native-build MODS --version DEVELOPER_TAG --trust-native-code` for the native registry mods and our ports. Install the wasm mods (zoom, jade_horizon, fps_overlay) in `horizon-mods/`.
10. Bench with `outputs/bench-*/real.py`, with dynamic-fps disabled and the screen unlocked:
    - the native-mod developer build (dylib) vs the monolithic build with the same patches;
    - require the median of 3 or more runs and a gap of at least 2% before calling either faster;
    - if the dylib build loses, switch to route B (static `main_with`).
11. Check:
    - MakeUp renders visually (terrain, water, sky, entities);
    - every mod feature works in game;
    - `grep -iE 'error|exception|panic' ~/Library/Application\ Support/horizon/logs/latest.log | tail` is clean;
    - `native/build.log` is clean, and every patch applied.

## Not verified

- No cargo check or build was run (a benchmark was running), so nothing here is compile-tested.
- The launcher 0.2.97 behaviour is assumed to match the f1bb66f launcher source. Only key strings (`HORIZON_LAUNCHER_DEVELOPER_SDK`) were confirmed in the binary.
- Whether each native registry mod fits another build (`uses.json`, no internals) is unknown, because their sources were not fetched.
- The performance cost of the dylib (prefer-dynamic) game route A is unknown.
- MakeUp rendering and performance on f1bb66f are not run-tested.
- The S/M/L sizes come from hunk counts and line churn, not from doing the rework.
