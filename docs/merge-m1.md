# Horizon M1 + Java client mods: the merge

Goal: one game that has Horizon M1's speed and look (its patch stack, its resource packs, MakeUp) and also
runs Java client mods converted by jport, with no JVM in the game and no loss of speed.

## The base: f1bb66f, not fdc87ae

M1 today is nightly fdc87ae plus 41 patches, with 16 mods spliced in by horizon-mixins. jport's output is a
"trait mod" written against `horizon-mod-api`, the mod SDK that exists only from f1bb66f on (fdc87ae has the
older hooks API 411, and launcher 0.2.102+ refuses mixin bundles). So the merge moves M1 to f1bb66f and carries
M1's patches across, instead of bending jport back to fdc87ae.

f1bb66f also brings upstream's own speed work since fdc87ae: branchless frustum cull, compact terrain layout
under packs, GPU entity posing under shader packs, cloud mesh 2x faster, and the 8 `up-*` patches M1 had
backported (see outputs/horizon-native research notes `upstream-2026-11-25.md`).

## M1's patches on f1bb66f

`outputs/horizon-native/m1-f1bb66f-stack.txt`, applied in order by `build-m1-f1bb66f.py`: 28 patches (27 from M1, plus keybind-qol). All
apply cleanly to the exact f1bb66f source, and the game with them and the sample jport mod compiles
(`cargo check --release`, no warnings; cloud, 2026-12-16).

| fix7 patch | on f1bb66f |
|---|---|
| jobpool-qos, emissive-bsearch, arena-thresholds, audio-cache, composite-overwrite, cem-binding, is-gliding, charged-creeper, fullbright-shaderpack, fullbright-inputs, fix-cem-ravager-ghast, pbr-cpu-drop, fix-cem-part-texture, fix-pack-entity-id, fix-mooshroom-mushrooms, test-fixes | in the stack (ported earlier, `*-f1bb66f/`) |
| gamedir-cache | in the stack: re-ported by hand to `game/runtime/launch_options.rs` (the fuzzy apply had put a line in the wrong place) |
| particle-cull | in the stack: with culling Off the game now draws particles through f1bb66f's own `render_in_view` with the view frustum |
| hud-depth-batch (new, never built on f42) | in the stack: GUI item models with disjoint scissors share one HUD pass instead of one pass each; keeps f1bb66f's glint runs with their item; `HORIZON_HUD_DEPTH_BATCH=0` turns it off |
| fix-cem-part-texture | its f1bb66f export missed one new `CemLayer` initializer (old-layout textures); fixed |
| cloud-prep, shadow-scratch, shadow-dedup, terrain-single-draw, up-dimension-swap, up-lod-locks, up-tick-shrink, up-rain-depth, up-terrain-wire5, up-varying-prune, up-varying-struct, up-padded-bounds | already in f1bb66f: dropped |
| player-lean | already in f1bb66f (rot_x/rot_y in radians, lerped body yaw): dropped |
| native-setting-cache | targets the old hooks API (`Game::native_setting`), gone in f1bb66f: dropped; re-check mod settings reads in `native_hooks/mod_settings.rs` if a HUD mod shows up in a profile |
| pass-merge, screen-effects-fold, fix-pack-swirl, fix-slime-translucent, leaf-cull-pack-aware, anim-frame-compact | ported by hand onto f1bb66f and in the stack (each folder has NOTES.md with its tests) |
| fix-charged-aura, pack-primitives | ported by hand (Dec 16): the code they touch changed upstream. pack-primitives was rebuilt for f1bb66f's staged primitives; upstream fixed the same thing in nightly 7ec3f5b, so drop it on the next rebase |
| fabric-sift (new, last) | joins a Fabric 26.3 server running The Sift + GeckoLib: Fabric handshake and registry sync, modded entities and raw payloads to linked mods. Fabric mode turns on by itself when the linked mods' `mod-content/` manifests cover every mod the server requires. Mods: `mods/native/geckolib`, `mods/native/the_sift_geckolib`. See its NOTES.md and `docs/sift-friends.md` |
| adaptive-upload | dropped: f1bb66f paces uploads itself (`UploadPace`); see its NOTES.md |
| keybind-qol (new) | J toggles fullbright again (`key.fullbright`), the key search finds keys by the key they're on, `!` lists only clashes, F3 combos no longer clash with plain keys. Layout: `docs/keybinds.md` |

Speed: five of the nine still-to-port patches are speed patches (pass-merge, adaptive-upload,
anim-frame-compact, leaf-cull-pack-aware, screen-effects-fold). f1bb66f already paces uploads by frame time
(`UploadPace`, so adaptive-upload may be moot) and has LZ4 animation frames with no caller yet
(anim-frame-compact may reduce to a call site). Until they are in, merge builds are not
expected to match M1's frame rate under MakeUp, though f1bb66f's own speed work closes part of the gap.
One A/B of the finished base against M1 (not per mod) is the check before it replaces M1.

## How mods get in: linked into the game, not loaded

Upstream's launcher builds each native mod as a dylib loaded next to an unchanged executable. That costs a
dynamic call per hook and keeps the mod out of LTO. M1 instead links every mod into the one executable,
the way upstream's own `horizon-hot-paths-game` links its benchmark mod:

1. `build-m1-f1bb66f.py` copies each mod package listed in `outputs/horizon-runtime/m1-mods-f1bb66f.tsv` into
   the work tree as `m1-mods/<id>/` and points its `horizon-mod-api` dependency at the workspace's own crate.
2. It generates `crates/horizon-m1-game`: `horizon-official`'s `main` with
   `horizon_mod_host::main_with(vec![ModEntry::new(id, hooks())...], &[], BUILT, startup)`.
3. `cargo build --release` (upstream's release profile: thin LTO, codegen-units 1, target-cpu=native as
   upstream's `tools/build-runtime.sh`), so the mods are compiled and inlined with the game.
4. Each mod's `horizon-mod.toml` and assets go to `horizon-native-mods/<id>/` beside the executable, which the
   game checks against the linked list at start.

A mod with source mixins (the minimap) goes through upstream's own tool first: the script runs
`horizon-mixins apply` (GitLab horizon-rust/horizon-mixins e59da909, with `tools/mixins/narrow-reference-rule.patch`)
on a copy of the patched game, after writing the generated module lists the launcher would, and brings the
changed files back. The tool refuses `#[path = "../.."]` modules and needs `Game<'_>` spelled out, so the
script prepares the copy for it. Upstream's own route compiles such a mod against a prebuilt game whose
internals are all made public; M1 compiles from source instead and makes public only the few private items
the mod's code names (the check lists them, 15 fields and types in `lod.rs` and `pictures.rs` for the minimap).
That leaves the rest of the game as upstream ships it.

No JVM, no wasm sandbox, no dylib. A jport mod's Java runtime (`jrt`) is a few small Rust modules compiled
into the mod; it runs only inside the hooks the mod uses (for the tooltip mods: when a tooltip is drawn).

## jport in this repo

`tools/jport/` (from the fork's `jport` branch) and `docs/jport.md`, `docs/jport-convert.md`. Converting a Java
mod is a script, no AI and no hand edits:

```sh
python3 tools/jport/jport.py convert <mod.jar> --mc 26.3 --out mods/jport/<id>
```

then add a row for it to `m1-mods-f1bb66f.tsv`. `mods/jport/` is not in git (mods keep their own licences);
`mods/samples/m1_durability_numbers` is a small MIT sample (source in `mods/samples/m1_durability_numbers-src`)
converted this way, so the pipeline can be built and checked anywhere.

## The 16 mods

| M1 mod | on the merge |
|---|---|
| toggle_sprint, fullbright_horizon, dynamiclights, fps_overlay | f1bb66f does these itself |
| appleskin, dynamic_fps | Jorungandr's native rewrites (appleskin_hzn 0.2.1, dynamicfps 0.2.2, MIT), linked in |
| minimap(+worldmap/waypoints) | minimap_worldmap_waypoints_reworked 0.7.18 (GPL-3.0), linked in with its 12 source mixins and 4 modules. GPL: a shared M1 build carries its source |
| armor_status, status_effect_hud | CayMac97's own mods (MIT), moved from M1's source patches onto the SDK's HUD hook (`mods/native/armor_status`, `mods/native/status_effect_hud`). The registry picks (ukus_armor_hud, statuseffectbars) draw nothing on f1bb66f |
| zoom, jade | registry versions are wasm only: port natively (or convert a Java zoom mod with jport) rather than run the sandbox |
| held_item_info | AltMugen's mod (MIT), ported onto the SDK's selected-item-name layer (`mods/native/held_item_info`) |
| crosshair_indicator | CayMac97's mod (MIT), ported onto the SDK's crosshair layer (`mods/native/crosshair_indicator`) |
| light_overlay, chatheads | no equivalent: native ports still to do |
| cem_alias | M1's own CEM alias bundle: becomes a source patch |

Added 2026-12-09 (picks from the mod research), rows in the tsv waiting for their packages:
Sunset (MIT; built for the old pre-SDK API, needs a port, and overlaps jobpool-qos and Dynamic FPS), Sky Lyrics
(Mac port in progress), and two jport conversions in progress: Better Ping Display, Better Mount HUD (GPL-3:
ship its source with a shared build). Mouse Tweaks and Chat Animation turned out to be built into f1bb66f, so
M1 turns those on in `config/game/horizon-extras.txt` instead of converting them. Durability Tooltip is All Rights Reserved:
its conversion stays private and local (`mods/jport/` is not in git).

Jade and dynamic lights: their sources are no longer on GitHub. M1's copies are full git clones on the Mac
only, in the Horizon work folder (now `~/Developer/Horizon`), under
`outputs/horizon-runtime/m1-performance-r12/mod-src/`: `Joeypc6__Jade-Horizon` (1.3 MB, HEAD 4ee2228; the lock
pins d0016940) and `DeportedToHell__MCRE-Mods` (555 MB, HEAD 768da70d; dynamic lights is `dynamiclights/`,
the lock pins 93079e68). `mod-src/` is gitignored, so nothing else holds them. On f1bb66f dynamic lights is
built in, and Jade needs a native port, so these are references for that port.

## Packs and MakeUp

`config/` and the packs are copied the same way, with these changes (2026-12-09):

| change | licence | bundled? | 26.3 |
|---|---|---|---|
| Fresh Buckets -> Refined Buckets (patovskiz) | All Rights Reserved | no: the player downloads it | not listed: needs a look |
| Dramatic Skys M1 -> Cubic Sun & Moon | All Rights Reserved | no: the player downloads it | not listed: needs a look |
| + Fast Better Grass (Fabulously Optimized) | MIT | yes | listed |
| + Enchanted Books: Re-covered (carl-classic) | CC BY-NC-ND 4.0 | yes, unmodified, credited | listed |
| + Clean Connected Glass (aka_Jammy) | CC BY-NC-SA 4.0 | yes, credited | 1.21.11 at most; uses connected textures, which Horizon does only partly: needs a look |
| MakeUp rain radius `weatherRadius` 10 -> 5 | | | |

`dist/package.sh` keeps the two All Rights Reserved packs in the pack order but doesn't copy them, and
writes them into `LICENSES/PACKS.md`; READ ME FIRST says where to put them. The pack zips themselves live in
the Mac game folder: downloading the five and changing the live `options.txt` is a Mac step, with the
first merge build. Zip names in `config/game/options.txt` must match the downloaded files.

The rest is untouched. f1bb66f still translates OptiFine/Iris GLSL
packs (what it retired is the native WGSL pack API 0.1). Its 11-21 change "disable packed quad layout for
non-native packs" changes MakeUp's terrain path, so MakeUp needs one visual check on the first merge build.
`horizon-graphics.txt` loses three keys f1bb66f no longer has: blueMapRadius, blueMapAutoDetect,
hdrSmoothGradients.

## Checks run

- All 28 stack patches apply to f1bb66f in order, and `build-m1-f1bb66f.py --check` compiles the patched game with the
  sample jport mod linked in (cloud, Linux, `-C target-cpu=native`, 0 warnings).
- hud-depth-batch's unit tests (cloud).
- jport's 88 tests pass (11 skipped: they need the Mac's JDK, launcher Rust or the Durability Tooltip jar).
- The sample Java mod converts with no missing references.
- `--check` with the minimap mixins, appleskin_hzn, dynamicfps and the jport mod linked in compiles the game (cloud,
  2026-12-16; 7 warnings, all in the minimap's own code).
- armor_status, status_effect_hud, held_item_info and crosshair_indicator compile against the SDK with 0 warnings,
  and their 14 unit tests pass (cloud, 2026-12-16). A full `--check` with all 8 mods linked was stopped before it
  finished.
- Not run anywhere yet: a Mac build, a game run, frame-rate numbers.

## GitLab (asked 2026-12-09)

Horizon moved to gitlab.com/horizon-rust/horizon. Its main is 1556 commits past f1bb66f (Dec 9), but
**f1bb66f is still the newest nightly and the newest signed mod SDK**: the `nightly` and `sdk-f1bb66f` tags
both point at it, and nothing newer has been released. So the merge is already on the new mod system
(API 0.2 started Nov 18), and every registry mod M1 needs targets f1bb66f or older.

What moving to main later would bring: about 15 client speed changes (Hi-Z occlusion culling, GPU culling
tuned for integrated GPUs, chunk-map cache +6-10%, HUD buffer reuse +8-9%, mesher and terrain shader work,
block-entity and item caches), most measured by upstream on Linux/Windows, many on the vanilla path that
MakeUp bypasses. The mod linking surface (`main_with`, `ModEntry`, `BuiltMod`, `Runtime::load`,
`#[horizon_mod]`, `horizon-official`) is unchanged and the mod API only grew, so jport output carries over.
15 of the 19 patches apply to main as they are; emissive-bsearch, charged-creeper and fix-cem-part-texture
each need a small re-port.

What it would cost: an untested tip (no nightly), every native mod rebuilt from source (the merge does that
anyway), and new manifest fields (`ported_from`, `[native] http`) that f1bb66f refuses, so a mod package
made for main can't go back.

Plan: stay on f1bb66f now; move to the first nightly after it (pinned commit, same scripts, re-port those
three patches), then do the one A/B against M1 there.

## Newer upstream (checked 2026-12-16)

GitLab main had 1,708 commits since Dec 9; the newest nightly and SDK is 7ec3f5b (Dec 13). The
mod registry still pins f1bb66f (25 mods, unchanged since Dec 9), so the build stays on f1bb66f
until the registry moves. On 7ec3f5b, 13 of the 26 patches then in the stack applied cleanly.
Upstream main (after that nightly) adds a shader-pack toggle extra key on K, which clashes with
Sky Lyrics' K: move one of them on the next rebase.
