# R5 iaxivers Fabric bridge deep dive (2026-11-26, researcher agent report)

The bridge is the same architecture class as sunrise forge/ari, and it fails your "not slower, no more RAM" rule on its own numbers. Nobody has measured it against real Java MC with the same mods. A fork already carries the bridge on top of f1bb66f: Antsahw/Skyline, branch `multiversion`.

I read the docs and the 5 MB compare diff via `gh api`. I did not clone, build or run anything. The scratch downloads are in the session scratchpad.

## 1. Architecture
- **In-process JVM, JNI.** The `jni` 0.21.1 crate loads `libjvm` at runtime with `libloading` and calls `JNI_CreateJavaVM` (`crates/horizon-jvm/Cargo.toml`, `lib.rs` ~l.283-661). No FFM. Needs Java 25, taken from Mojang's runtime or `JAVA_HOME`. JVM flags include `-Xrs`, G1, `MaxHeapFreeRatio=30`, and an auto-created CDS archive (high).
- **Real Fabric Loader, Knot and Mixin run against the player's own 26.3 jar.** Fabric's jars are never shipped. They are fetched from maven.fabricmc.net (SHA-256 pinned) on first start, and the platform mod is compiled on the player's machine. `check_no_fabric.py` enforces this (high; `docs/java-bridge.md` "Ownership and licences").
- **Rust owns world, server, render and input.** Java holds a "mirror": a `MinecraftServer`, levels and a headless `Minecraft` allocated without constructors, with Mixins redirecting world calls to Horizon (high).
  - Mod GUI and HUD calls are recorded as JSON ops in `HorizonGraphics.java` and replayed by Rust.
  - Mod entities are sent as model-part trees plus per-tick poses (`HorizonEntityRender.java`).
  - GPU-drawing mods get a second wgpu device (`src/gpu/mod.rs`, `spirv.rs`).
  - Mod content is converted once into Horizon content mods (`horizon-port-pack`).
  - The mods' client ticks run inside Horizon's server tick (`HorizonServer.tick` calls `HorizonClient.clientTick`).
- **Engine patch plus new crate, behind a `java-mods` cargo feature, off by default.** The diff against the merge base is +88,516 / -851 lines in 748 files (my own count from the diff).
  - `crates/horizon-jvm`: 322 new files, +48,958 lines. That is 26 Rust files (~468 KB, `events.rs` 107 KB, `lib.rs` 77 KB, `gpu/mod.rs` 71 KB) and 223 Java files (~1.84 MB, `HorizonClient.java` 263 KB, `HorizonServer.java` 202 KB).
  - `crates/horizon-client` +15.1k lines in 143 files, `launcher/src` +3.4k, `tools/java_bridge` +5.9k, docs ~+9k.
  - Only 244 existing files are modified, with ~851 lines deleted. Hooks are `<file>/java.rs` child modules and `game/java_hooks/*` stubs (`docs/java-bridge-upstream.md`).
- **Input:** keys and clicks go from Horizon into the Java screen, as `screen_input` in `events.rs`. I did not read how raw mouse events are delivered.

## 2. Which mods work (`docs/java-bridge-survey.md`, 2026-11-04, headless llvmpipe, each mod run alone)
- **Works (39):**
  - Libraries: Fabric API, Cloth Config, FerriteCore, YACL, Fabric Language Kotlin, Architectury, Placeholder API, GeckoLib, Forge Config API Port, Collective, Puzzles Lib, Konkrete, Balm, Melody, Bookshelf, Fzzy Config, TerraBlender, Searchables, Krypton, Clumps, Controlling, AmbientSounds.
  - Client QoL: Mod Menu, Xaero's Minimap and World Map (HUD, M and Y screens), JEI (list beside the inventory, recipe page), Jade (tooltip), AppleSkin (HUD), Zoomify, Mouse Tweaks, Chat Heads, Presence Footsteps, Inventory Profiles Next, Entity Texture Features, Entity Culling, Not Enough Animations, MoreCulling, LambDynamicLights, Veinminer.
  - Not checked: zoom itself, drags, dynamic lights, sounds, vein breaking.
- **Left out on purpose (4):** Sodium, Iris, Sodium Extra, Reese's Sodium Options ("Horizon has its own renderer").
- **Load but a feature fails (16):**
  - Simple Voice Chat: `getResourcePackRepository()` is null.
  - Continuity: atlas and texture errors.
  - 3D Skin Layers: player preview.
  - Entity Model Features: `modelManager` null.
  - ImmediatelyFast.
  - Lithium: no chunk source, missing field.
  - C2ME: light executor.
  - Dynamic FPS and CreativeCore: SDL window calls NPE.
  - No Chat Reports.
  - Sound Physics Remastered.
  - FancyMenu.
  - ShulkerBoxTooltip.
  - Language Reload.
  - BadOptimizations.
  - Veinminer Client.
- **Stops the game (1):** Essential, `ExecutorCoroutineDispatcherImpl.getExecutor()` null, exit 78. Any Java mod failing to start stops the whole game.
- **Survey limit:** none of the 60 adds a block or a mob. Content mods (Create, Farmer's Delight, Tom's Storage, REI, ReplayMod, Flashback, Litematica, VoxelMap, JourneyMap, Biomes O' Plenty) are covered only in the `java-bridge.md` sections and the 81-jar pack, not in a pass/fail list. Known problems in `java-bridge-beta.md`: VoxelMap fails beside Xaero's, mod blocks invisible after placing until restart, some missing textures.
- **Root cause of most failures:** `Minecraft` fields that are null in the headless client. The survey says one pass filling them would clear 6-7 mods.
- Claim "39 of 60" is accurate. Counting is 39 + 4 + 16 + 1 = 60, so "21 failing" includes the 4 deliberate exclusions.

## 3. Perf (`docs/java-bridge-perf.md`, 2026-11-05, 2 shared cores, 7.6 GB, llvmpipe)
- Table reproduced as given: vanilla 1.49 GB RSS / 10 s join / tick 11.5 ms. Fabric API alone 2.26 GB / 43-47 s / 16.6 ms. 81-jar pack 4.0-4.4 GB / 182-209 s / 108-155 ms (high).
- **Where the 110-155 ms tick goes:**
  - The headless client's tick is 110-115 ms. Its HUD is 50-78 ms (Xaero, JourneyMap, MiniHUD, Jade, `HorizonGraphics.shrink`, gson/Base64 frames, GPU readbacks), and its client tick is 19-26 ms.
  - Walking adds the mods' worldgen on the server thread, 75-118 ms a tick.
  - VoxelMap takes ~16% of server-thread Java time (whole-chunk copies refilled on every revision).
  - The HUD cost was measured on llvmpipe, i.e. CPU. The doc says it "needs measuring on a real GPU".
- **Where the 182-209 s start goes (warm):**
  - Horizon content and first frame 19 s.
  - JVM, Knot and mixins ~28 s.
  - Mod entrypoints ~26 s (166 mods).
  - Server data 10 s.
  - Spawn worldgen through Java ~85 s.
  - Client model bake ~22 s.
  - JFR on a 110-jar pack: ~29% of main-thread time in Knot (mixin transforms 18%, finding class bytes across jars 10%), ~27% in block-state shape caches.
- **RAM:**
  - Fabric API alone: JVM committed 0.71 GB, live heap ~0.28 GB.
  - Pack: JVM committed 2.1-2.6 GB (heap 1.2-1.5 GB, metaspace 212 MB, CDS 228 MB, code 86 MB); live heap 0.64-0.96 GB.
  - Rust side plus llvmpipe: ~1.5 GB vanilla, 1.7-1.8 GB with the pack.
  - Mixin and ASM class nodes are only ~36 MB live. Not remapping.
  - Heap churn fills the 1.5 GB cap, then G1 does a 1.9 s full GC (that is the P99).
  - The data fixer (36-220 MB), client models, structure templates and block states are the largest live-heap items.
- **Done:** a packet-tap fix cut native memory from 795 MB to 5 MB and ticks from 169/243/192 to 129/155/108 ms. Also sprite-lookup caching and a CDS archive (~10 s off an ~90 s Fabric start for 110 jars).
- **Planned, not done:** `-Xmx3g` (P99 2080 to 288 ms, but +0.5-0.8 GB RSS), data-fixer `MAX_RULES` 6 to 1-2, fewer VoxelMap chunk refills. Later: HUD at 10 Hz and binary image pixels instead of Base64 in JSON. Also generating spawn while the client bakes models.
- **Missing:** no fps or frame-time number with mods on, and no baseline of real Java MC with the same pack. The only frame data (3,700 avg FPS, p99 0.74 ms) is the switch-off bench on a Ryzen 9600X. Peak RSS there was 1.12 GB.

## 4. macOS / aarch64
- `java-bridge-beta.md` says "macOS: No Fabric mods build yet". Releases ship only Linux x86_64 and Windows x64.
- The code has some macOS handling: `libjvm.dylib` lookup, `~/Library/Application Support` launcher dir, and wgpu `metal` in `horizon-jvm/Cargo.toml`.
- No docs mention Cocoa main-thread or aarch64 issues. The JVM is created from Rust, and the mirror client has no SDL or GLFW window (SDL calls NPE on a stub), so a conflict is plausible but untested. The 8 GB RAM claim applies to Linux/Windows (unverified).

## 5. Merge distance and licence
- **Base:** `41d5649ed5b676065c2227a597e6e9ea9f370ebb` (2026-11-05, PR #9713). It is an ancestor of f1bb66f. `gh api repos/not-exist/horizon/compare/41d5649...f1bb66f` gives ahead_by 29,860, behind_by 0. The fork is 486 commits ahead of the base.
- **Stale branch:** java-bridge head 99e8ba80 never synced past ~2b74332fbe/a27b7f20f, so you inherit ~30k commits of drift. The diff is mostly additive (244 modified files), so conflicts should concentrate in `game.rs`, `carry.rs`, `mod_content.rs`, `hud.rs` and `keybinds.rs`. Not tested by merging.
- **Skyline has done this work:** `Antsahw/Skyline` branch `multiversion` has f1bb66f as merge base (ahead 924, behind 0). Its commit 552d2254 (2026-11-23) is "merge the newest upstream (151 commits)", followed by compile fixes. It also adds a 1.20.1 / Forge bridge and has pushed daily since 11-11.
- **Owner gate:** `crates/horizon-jvm/src/gate.rs` (13.6 KB, still in Skyline).
  - Mods run only if the launcher writes an owner record (profile UUID plus MC token). The game then checks `/minecraft/profile` and `/entitlements/mcstore` online. Otherwise it exits 78.
  - `--features dev` plus `HORIZON_JAVA_MODS=1` bypasses it, for developer builds only.
  - For a personal build, use the dev feature; do not ship it.
- **Telemetry:** none in the bridge docs. The upstream base already has `crates/horizon-telemetry`. Not audited in the bridge diff.
- **Licence:**
  - The bridge's `LICENSE` is MIT ("Ludovic Marie and the Horizon contributors"). Per-file headers not checked.
  - Upstream relicensed MIT to LGPL-3.0-or-later on 2026-11-15 (fb1135c6, #17111, present in not-exist and arismoko), so f1bb66f is LGPL. Skyline is LGPL and carries a `NOTICE.md` crediting iaxivers.
  - MIT code is compatible with that. The gate and "unofficial beta" wording are the bridge author's policy, not licence terms.
  - Fabric, Mixin and ASM are fetched on the player's machine, not vendored.

## 6. Activity
- iaxivers' last commit is 99e8ba80 on 2026-11-09 (release `java-mods`, d2af71b, 2026-11-09). The last push was 2026-11-10. 42 branches, 17 stars, 3 issues.
- #1 (martipops, Windows) is closed. #2 (lanepon224) and #3 (badmasti2, 2026-11-16 and 2026-11-17) are open with no replies. #2 is a 90-commit draft ("Fixes for running 100-300 Fabric mods plug-and-play"), whose body calls the work "unfinished and unowned".
- Upstream asked for the bridge on 2026-11-04. The ~70-PR plan (~66k lines) is written, but nothing is merged upstream. The author's own docs say the effort is paused.
- Maintenance is now de facto in forks: Skyline (active), lanepon224, badmasti2, PixelDroid19 and Creeperuuu.

## Verdict vs sunrise forge/ari for our goal
Technically it is the same architecture as sunrise forge/ari: in-process JNI, Rust owns world and render, GUI recorded and replayed. This one is Fabric-only, Linux/Windows-only, and carries an Apple-account/owner gate. So it gives no more headroom against the hard rule. The JVM sits on top of Horizon's own RSS (+0.7 GB with Fabric API alone). The mods' client tick and HUD run inside the server tick: 16.6 ms with Fabric API alone, 108-155 ms with the 81-jar pack, against 11.5 ms vanilla. Start-up is 43-47 s with Fabric API alone and ~200 s with the pack. None of this was compared against real Java MC on the same mods, and the only perf data is 2-core llvmpipe. So the rule is unproven and likely violated for big packs, and on an 8 GB M1 the extra ~1.7+ GB of Rust-side memory is the problem. It is more mature than the NeoForge layer on QoL client mods (39 of 60 clean, with real screens and HUD) and has useful perf lessons (CDS archive, `-Xmx`, data-fixer chains). Prefer Skyline `multiversion` as the integration base (already on f1bb66f, LGPL). Treat it as an opt-in Fabric-mod path rather than a drop-in replacement. First task: build it on aarch64, since macOS is untested.

Searched: 0 web searches, ~40 `gh api` queries, 9 docs and 5 source files read (survey, perf, beta, upstream, upstream-plan, java-bridge.md sections, `runtime.rs`, `lib.rs` greps, `Cargo.toml`, the compare diff).

Sources:
- https://github.com/iaxivers/horizon-java-bridge (branch `java-bridge`, head 99e8ba80, 2026-11-09)
- https://github.com/iaxivers/horizon-java-bridge/blob/java-bridge/docs/java-bridge-survey.md (2026-11-04)
- https://github.com/iaxivers/horizon-java-bridge/blob/java-bridge/docs/java-bridge-perf.md (2026-11-05)
- https://github.com/iaxivers/horizon-java-bridge/blob/java-bridge/docs/java-bridge.md
- https://github.com/iaxivers/horizon-java-bridge/blob/java-bridge/docs/java-bridge-beta.md
- https://github.com/iaxivers/horizon-java-bridge/blob/java-bridge/docs/java-bridge-upstream.md (2026-11-06)
- https://github.com/iaxivers/horizon-java-bridge/blob/java-bridge/docs/java-bridge-upstream-plan.md (2026-11-06)
- https://github.com/iaxivers/horizon-java-bridge/blob/java-bridge/crates/horizon-jvm/Cargo.toml
- https://github.com/iaxivers/horizon-java-bridge/blob/java-bridge/crates/horizon-jvm/src/lib.rs
- https://github.com/iaxivers/horizon-java-bridge/blob/java-bridge/crates/horizon-jvm/src/runtime.rs
- https://github.com/iaxivers/horizon-java-bridge/releases/tag/java-mods (2026-11-09)
- https://github.com/iaxivers/horizon-java-bridge/issues/2 and /3 (2026-11-16, 2026-11-17)
- https://github.com/not-exist/horizon (compare 41d5649...f1bb66f, 2026-11-26)
- https://github.com/Antsahw/Skyline (branch `multiversion`, 2026-11-23)
