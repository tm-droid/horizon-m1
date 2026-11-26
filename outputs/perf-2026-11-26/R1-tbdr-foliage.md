# R1: TBDR best practice for cutout foliage, Sodium comparison, wgpu/Metal knobs, thermals (web research, 2026-11-26)

Scope: web research only, nothing built or measured. Confidence: H/M/L. Gains are estimates for the M1 Air forest case, not measurements.
Context taken from the repo's own audits (G1-gpu-audit.md, P1-forest-profile.md): Horizon already does opaque pass (fs_opaque, no discard)
before cutout (fs_solid, discard), near-to-far section order, depth StoreOp::Discard, no MSAA, no depth prepass, opt-in visbuffer, leafCulling modes.

## Answer
The forest cost is architectural, not a missing knob: on Apple GPUs a shader that discards is a "punch-through" draw, so hidden-surface
removal cannot resolve leaf-over-leaf pixels before shading and every leaf layer is fully shaded. Sodium uses the same structure
(SOLID pass without discard, then CUTOUT pass with `discard` at 0.5, front-to-back), so draw order is not the gap. The only
large lever is fewer discard-shaded fragments (route enclosed/inner leaf faces to the no-discard opaque pass). Everything in wgpu/Metal
(transient depth, drawable count, validation, Game Mode) is worth <= ~2% for a GPU-bound forest. Thermal throttling matters more for
sustained play than for a 25 s bench.

## Ranked findings (by expected gain in the forest)

| # | Finding | Source + date | Applies to wgpu/Horizon | Expected gain |
|---|---|---|---|---|
| 1 | Fewer discard-shaded leaf fragments: leaf-culling modes render fully enclosed leaves as solid (no transparency, so no discard) and keep fancy only on the shell. "Solid" = enclosed on 6 sides, "Solid Aggressive" = enclosed horizontally, "Hollow" = shell only. Mojang's 1.21.11 Pre-Release 2 also says See-Through Leaves off "gives a bigger performance boost than before". | modrinth.com/mod/se-leafculling (supports 26.3, fetched 2026-11-26); feedback.minecraft.net 1.21.11 Pre-Release 2 (2025-12); CurseForge Sodium Leaf Culling / Cull Fewer Leaves pages (author claims) | Horizon has leafCulling modes (P1). Check (a) default mode, (b) that "solid" inner faces use `fs_opaque` (no discard) rather than `fs_solid`, (c) distance-based: far leaves solid. | M-H gain, 5-30% in dense forest (all numbers are mod-author claims: "up to 30% worst case", "9%", ">=20% GPU usage drop with shaders"; no independent benchmark found). Confidence M-L on size, H on mechanism. |
| 2 | Apple GPUs resolve visibility in hardware (HSR) only for non-discarding fragments; a discarding/depth-writing shader forces depth test after shading. Apple: "A11+ improve fragment discard performance" (not quantified). Open-source AGX driver confirms a per-draw pass type: OPAQUE / PUNCH_THROUGH (shader writes sample mask or depth) / TRANSLUCENT (reads tilebuffer = blending). | Apple WWDC20 10631 (2020-06) and Metal doc "Tailor your apps for Apple GPUs and TBDR"; Apple doc "Calculating primitive visibility using depth testing"; Mesa asahi `agx_pass_type_for_shader` (src/asahi/lib/agx_helpers.h, discard lowering to sample_mask is M-confidence); IMG PowerVR "Do not use discard" + "Sorting geometry" (same lineage, other vendor) | Explains the cost; Horizon's opaque-first, near-to-far order is already the recommended order (opaque, alpha-tested, blended). No further sorting win: HSR makes opaque sorting pointless; sorting alpha-tested near-to-far "may be beneficial" (IMG), already done. | Baseline knowledge. 0 by itself. |
| 3 | Depth-only alpha prepass for cutout, then colour pass with depth Equal and no discard. Moves the heavy ALU/lighting out of the overdrawn discard shader; the prepass shader is texture-fetch + discard only. Same render pass, `ColorWrites::empty()` for the prepass. Risks: doubles leaf vertex/texture work; Apple warns Equal-depth multi-pass needs position invariance (otherwise slightly different depths fail the test); Arm notes prepasses lose when occlusion is low; no Apple data on this for cutout. | WWDC20 10631 (position invariance / depth-equal example); Arm Vulkan best-practice talk 2025 (prepass tradeoff); IMG docs | wgpu: needs `@invariant` on the position output (Naga emits MSL invariant), identical vertex path in both pipelines. wgpu 30 also has `SHADER_EARLY_DEPTH_TEST` on Metal (`@early_depth_test(force)` -> `[[early_fragment_tests]]`, wgpu CHANGELOG v30.0.0), but never use force on the discard shader (it would write depth before the alpha test). | -5% to +10%, L confidence. Cheap A/B only if fs_solid ALU (lighting, fog, RGSS) dominates; compare with the existing visbuffer (same idea, heavier). |
| 4 | Shader-side: put the alpha fetch + discard first and keep everything before it minimal; consider `discard; return` structure so discarded lanes skip lighting. WGSL `discard` is demote-to-helper (invocation keeps running, writes suppressed) so code after it may still execute on a lane that has discarded. Unverified how Metal/AGX retires such lanes. | Tint/Dawn demote-to-helper commits (2022-23); Metal by Example "Translucency and Transparency" (discard disables early-Z, use only on geometry that needs it) | Hypothesis; quick A/B on `fs_solid`. | 0-5%, L confidence. |
| 5 | Alpha-to-coverage: no gain expected. It needs MSAA and still writes a per-sample coverage mask, which the AGX pass-type logic classes as punch-through like discard. No Apple measurements found. Apple's MSAA is cheap (tile memory, memoryless samples) but 4x samples add shading-rate and tile cost. | Apple forum thread 85318 / 705569 (no Apple answer); WWDC19 606; Mesa pass types | Do not pursue. | 0 or negative. M confidence. |
| 6 | Programmable blending / tile shading / imageblocks (Apple's way to do deferred/OIT cheaply) are not exposed by wgpu. | WWDC20 10602 | Not available; visbuffer is the portable equivalent. | n/a |

### wgpu on Metal (verified in wgpu source, fetched 2026-11-26)
| Item | Fact | Gain for forest |
|---|---|---|
| `TextureUsages::TRANSIENT` | Added in wgpu v28.0.0 (2025-12-17, PR #8247). Renamed `TRANSIENT_ATTACHMENT` in v30.0.0 (2026-07-01, PR #9568); then only valid with `LoadOp::Clear`/`DontCare` + `StoreOp::Discard`, and only with RENDER_ATTACHMENT. Metal maps it to `MTLStorageMode::Memoryless` when `supports_memoryless_storage` (Apple1+ family or Metal4; M1 is yes). Metal can refuse some views of memoryless textures (error not panic since PR #10145). | Depth is already `Discard` in the default path, so bandwidth is already saved. Memoryless only saves ~8.3 MB (Depth32F 1080p) of footprint. Not usable on the cull/visbuffer/keep_depth paths that store depth. ~0% fps, small RAM gain. |
| StoreOp::Discard | wgpu-hal Metal maps absent STORE to `MTLStoreAction::DontCare` for colour and depth (command.rs). Depth `LOAD_DONT_CARE` also maps to `DontCare`. | Already done. |
| `framebufferOnly` | wgpu sets it true only if surface `usage == RENDER_ATTACHMENT` alone (no COPY_SRC/COPY_DST) and view formats equal the format. Apple: YES lets Core Animation optimise the texture for display; NO (sampling, read/write) is "at a cost to performance". | Matches G1 item 4: Horizon's swapchain COPY_SRC/COPY_DST turns it off. Add the usage only while taking a screenshot. 0-2%, L-M confidence. |
| Present / drawables | `Fifo` -> `displaySyncEnabled=true`, `Immediate` -> false; Mailbox is not supported on Metal (wgpu falls back). `maximumDrawableCount = desired_maximum_frame_latency + 1`; `allowsNextDrawableTimeout=false`. | Frame latency only affects queued frames/input lag, not GPU-bound fps. With a 60 Hz panel and ~49-83 fps forest, vsync caps the good frames at 60 fps; 1% lows are what throttling and leaf cost show up in. |
| Validation in release | `InstanceFlags::from_build_config()` is `debugging()` in debug, otherwise only `VALIDATION_INDIRECT_CALL` (wgpu-types instance.rs). Metal API validation / GPU-based validation are off in release. Indirect-call validation rewrites indirect draw args and can be disabled (undefined behaviour if args are invalid; env `WGPU_VALIDATION_INDIRECT_CALL`). wgpu 30 also lowers fixed-count multi-draws of >= 512 on Metal to GPU-generated ICBs (PR #9640). | Only matters if Horizon uses (multi_)draw_indirect. CPU-side, not GPU. <= 1%. No wgpu-on-Metal CPU overhead benchmark found. |

## Q2: Sodium and other engines
- Sodium (CaffeineMC/sodium, dev branch, pushed 2026-11-25), read from source: `DefaultTerrainRenderPasses` = SOLID (`allowFragmentDiscard=false`), CUTOUT (true), TRANSLUCENT (true, OIT-aware). `SodiumWorldRenderer.drawChunkLayer` draws SOLID then CUTOUT for the opaque group. `ShaderChunkRenderer` defines `ALPHA_CUTOUT` = 0.5 for CUTOUT, 0.01 for TRANSLUCENT. `block_layer_opaque.fsh`: sample (nearest-with-grad or RGSS), multiply vertex colour, `if (color.a < ALPHA_CUTOUT) discard;`, then fog. No depth prepass, no alpha-to-coverage, no macOS/Apple-specific terrain path found (by reading discard handling; not an exhaustive grep). Region/section traversal is "sorted front-to-back" (tree/TraversableTree.java). The old cutout vs cutout_mipped split is gone in this branch; Minecraft has a single CUTOUT layer (H for the source reading, M that nothing Apple-specific exists elsewhere).
- Consequence: Horizon's pass structure already equals Sodium's. The 5% forest deficit is therefore in per-fragment cost, vertex/draw cost, or the GL driver path, not in pass ordering. (Not measurable from the web.)
- Measured Sodium results on Apple Silicon: none independent found. Only self-reported mod pages (Pure Metal CurseForge: 153 fps vs 83 fps OpenGL with Sodium, unknown Mac and scene, M-L) suggesting macOS OpenGL has overhead, which contradicts a forest being GPU-bound at parity.
- Vanilla 26.3 snapshot 2 (2026-11) replaced "Improved Transparency" with an OIT algorithm that has "a higher performance impact"; a known bug is a pink screen with Vulkan on Mac. Relevant to the fs_translucent / OIT passes (G1 item 8), not to cutout.
- Distant Horizons: composites LODs before vanilla terrain, leaves drawn with alpha blending over LODs; DH 3.1.0 removed "fake transparency" as slower than real transparency (Modrinth changelog). Voxy, Nvidium, Bobby: no documented cutout/leaf technique found (L). Nothing to copy.

## Q4: Thermals and Game Mode
- M1 Air is passive; sustained numbers (MacRumors, 2020-11-18 and 2021-07-30, anecdotal): throttling begins after ~8-10 min of 100% load; Cinebench R23 ~7400 -> ~6300 (3.2 -> 2.4 GHz); one Unigine Valley loop 41.1 -> 27.9 fps after 90+ min (-32%, 900p High 4xMSAA); package power 10-11 W -> 4 W after ~10 min in a game on one dented unit; 30-min Cinebench 6700 at 21 C ambient vs 5400 at 29-30 C. Treat as order of magnitude (M-L).
- Implications: (1) CPU and GPU share one ~7-10 W budget, so CPU heat (P1: map-terrain thread 17.6%, deflate, ring search) lowers GPU clocks once throttled; cutting steady CPU work is a GPU-fps gain in long sessions (inference, M). (2) Bench the forest both cold (25 s) and heat-soaked (>= 15 min loop) and compare Java vs Horizon in the same state; Horizon's 12-13% wins elsewhere also mean less energy per frame. (3) A frame cap at the display rate (60) is already implied by Fifo; capping below 60 only helps if the GPU would otherwise stay saturated.
- Apple's guidance: test and tune under serious thermal state (WWDC19 606, 2019-06; Xcode Device Conditions is iOS-only); WWDC25 209 (2025-06) "Sustained Execution Mode": limits the app to steady-state performance from launch, needs an entitlement in a provisioning profile (not for an unsigned public repo; useful only as a benchmark-consistency tool, and I could not confirm it applies to macOS); Low Power Mode via `NSProcessInfoPowerStateDidChange`.
- Game Mode (Apple Support 105118; WWDC25 209): on macOS 14+ Apple silicon, turns on when a game is full screen and frontmost; reduces background activity (more CPU time), doubles Bluetooth sampling. It does not raise thermal limits. Key: `LSSupportsGameMode` = true (macOS 26+/iOS 26 per Apple DTS posts); `GCSupportsGameMode` is the older/deprecated key that still works on macOS 14+ (forum threads 782343, 787702, secondhand via search snippets; could not open Apple forum pages). `LSApplicationCategoryType = public.app-category.games` is what the OS uses to classify a game (forum, M). No documented App Store requirement: non-store apps (osu!, discussion 24557) are reported to work with the category key; Prism Launcher PR #5740 (2026-06-28) reports category alone was unreliable and adding both keys worked for Minecraft (anecdotal, L-M).
- Launcher risk (directly relevant: horizon-launcher spawns the client): Info.plist keys are not inherited by child processes; Prism issue 1644 comments (2023-10) found Game Mode follows the bundle/process group of the launcher (bundle id `com.mojang.minecraftlauncher` is marked a game inside Apple's private Categories framework); Apple thread 787702 and Hadron issue 54 (2026-10-14) ask the same, no Apple answer. So the keys must be on the bundle that owns the full-screen window, and the window must be a real full-screen Space (borderless-above-Dock may not count; unverified).
- How to verify: Metal HUD shows Game Mode state; `xcrun gamepolicyctl game-mode set on` forces it (Hadron measured no difference on a light scene); `gamepolicyd` lines in Console. Expected fps gain on a GPU-bound forest with a quiet system: ~0-3% (L). Value is mostly frame-time stability when background tasks (Spotlight, photos analysis) run.

## Not verified / open
- No Apple-published number for discard cost on M1; no independent leaf-culling benchmark; no Sodium-on-M1 forest benchmark.
- Whether AGX retires discarded lanes early (finding 4) and whether depth Equal keeps HSR benefits (finding 3).
- Game Mode behaviour for a launcher-spawned child and for borderless full screen; Sustained Execution Mode on macOS.
- wgpu CPU overhead on Metal was not found in any benchmark.
- Horizon's actual wgpu version (`TRANSIENT` vs `TRANSIENT_ATTACHMENT` name depends on it; >= 28.0.0 for any transient support, >= 30.0.0 for the rename).

## Suggested next A/Bs (median of >= 3, cooled, then heat-soaked)
1. leafCulling mode matrix (Solid / Solid Aggressive / Hollow) with interior faces confirmed routed to `fs_opaque`.
2. Alpha-prepass + Equal colour pass with `@invariant` (single render pass).
3. `fs_solid` early-out restructure.
4. Swapchain usage without COPY_SRC/COPY_DST outside screenshots.
5. Game Mode keys on the bundle owning the window, confirm with Metal HUD.

Searched: 23 web searches (plus 6 gh code reads of wgpu/Sodium/Mesa, 14 pages indexed), ~22 sources read.

Sources:
- https://developer.apple.com/videos/play/wwdc2020/10631/ (2020-06)
- https://developer.apple.com/videos/play/wwdc2020/10602/ (2020-06)
- https://developer.apple.com/videos/play/wwdc2019/606/ (2019-06)
- https://developer.apple.com/videos/play/wwdc2025/209/ (2025-06)
- https://developer.apple.com/documentation/metal/tailor-your-apps-for-apple-gpus-and-tile-based-deferred-rendering
- https://developer.apple.com/documentation/metal/calculating-primitive-visibility-using-depth-testing
- https://developer.apple.com/documentation/quartzcore/cametallayer/framebufferonly
- https://support.apple.com/en-us/105118 (Game Mode)
- https://docs.imgtec.com/starter-guides/powervr-architecture/html/topics/rules/do-not-use-discard.html
- https://docs.imgtec.com/performance-guides/graphics-recommendations/html/topics/sorting-geometry-effectively-on-powervr.html
- https://metalbyexample.com/translucency-and-transparency/
- https://github.com/CaffeineMC/sodium (dev, 2026-11-25): common/src/main/resources/assets/sodium/shaders/blocks/block_layer_opaque.fsh, .../render/chunk/terrain/DefaultTerrainRenderPasses.java, .../render/chunk/ShaderChunkRenderer.java, .../render/SodiumWorldRenderer.java
- https://github.com/gfx-rs/wgpu : CHANGELOG.md, wgpu-hal/src/metal/{device,command,surface,adapter}.rs, wgpu-types/src/instance.rs, PR 8247, PR 9568
- https://docs.rs/wgpu-types/29.0.1/wgpu_types/struct.TextureUsages.html
- Mesa AGX driver mirror: https://github.com/aerisarn/mesa-uwp (src/asahi/lib/agx_helpers.h, src/asahi/compiler/agx_compile.c)
- https://modrinth.com/mod/se-leafculling
- https://feedback.minecraft.net/hc/en-us/articles/41317802954381-Minecraft-Java-Edition-1-21-11-Pre-Release-2
- https://feedback.minecraft.net/hc/en-us/articles/47030118645389-Minecraft-Java-Edition-26-3-Snapshot-2
- https://forums.macrumors.com/threads/how-does-the-air-manage-throttling-and-performance-loss-in-games.2269457/ (2020-11-18)
- https://forums.macrumors.com/threads/m1-air-throttles-to-a-maximum-of-4w-during-a-game.2305984/ (2021-07-30)
- https://github.com/PrismLauncher/PrismLauncher/pull/5740 (2026-06-28) and /issues/1644 (2023-09/10)
- https://github.com/Broyojo/hadron/issues/54 (2026-10-14)
- https://developer.apple.com/forums/thread/782343, /787702, /830674, /764575 (could not open; content via search snippets only)
