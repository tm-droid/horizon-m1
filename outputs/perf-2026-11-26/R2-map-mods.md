# R2: native map mods vs our minimap_worldmap_waypoints_reworked 0.5.0 (2026-11-26)

Method: gh api + registry reads only. No clone, no build, no runtime test. Nothing here is measured on the M1 Air.

## Verdict
Patch ours (or bump to the same mod's newer line when the base game moves). Switching to Frontier or the official minimap needs a new base game (not just a mod swap), because neither builds against our fdc87ae base.

## Key finding: why 0.5.0 is costly (code, high confidence)
Repo: daniliammo/Minimap-Worldmap-and-waypoints-reworked @ efa1cfa (2026-11-10, v0.5.0, GPL-3.0-only).
- `maps::Cache::render` (mixins/minimap_worldmap_waypoints_reworked/runtime.rs:3282) rasterises the whole view per pixel in f64 math (up to 1024x1024, loop at :3300-3391). Each pixel does a HashMap tile lookup (cached per chunk) plus north/west neighbour height reads for relief shading.
- It runs on the thread `map-terrain` (runtime.rs:3456-3458, plain `thread::Builder`, no priority or QoS call anywhere in the file).
- Worker loop (runtime.rs:3463-3549): after every batch of up to 8 jobs, if any chunk tile was inserted (`changed = true`) it re-renders the full frame again (skipped only when `same && !changed`, :3547). So during chunk load every chunk arrival triggers a full-view re-raster. This matches the 17.6% `Cache::render` and the slow forest chunk load.
- Mod's own doc admits it: PERFORMANCE.md (0.5.0): "The minimap still uses its previous CPU path"; the world map got GPU quads, the minimap did not. Remaining-work list item 3: chunk snapshot collection still costs client time.
- Sampling and raster share the one worker (runtime.rs:3471-3516 sample() inline, then render).

## Candidate table
| | Ours 0.5.0 | Gurov08ruS fork 0.7.18 (same mod, continued) | Frontier 1.0.3 (Zekrenlight) | sunrise-org/sunrise-minimap 0.1.1 |
|---|---|---|---|---|
| Repo | daniliammo/Minimap-Worldmap-and-waypoints-reworked | Gurov08ruS/Minimap-Worldmap-and-waypoints-reworked (not a GitHub fork; authors daniliammo + Gurov08ruS) | Zekrenlight/frontier | sunrise-org/sunrise-minimap |
| Licence | GPL-3.0-only (+LICENSE-MIT file) | GPL-3.0-only (horizon-mod.toml) | MIT | MIT |
| Last commit | 2026-11-10 | 2026-11-24 (0.7.18) | 2026-11-24 (README cites 1.0.1 2026-11-20; sunrise-mod.toml 1.0.3) | 2026-11-23 (0.1.1) |
| Features | minimap, world map, waypoints, 3D beams, LOD | + persistent cache container, cache manager, offline preview, death waypoints, coordinate sharing, resource-pack colours | minimap (round/square, rotate), world map, surface + 16-block cave layers, waypoints + beams, entity/item/storage radar with faces, death waypoint, teleport | minimap only, 128x128, off by default |
| Render | Full CPU raster on `map-terrain` worker on every chunk insert or view change (see above) | Normal path = GPU tile pages (immutable atlas); `Cache::render` kept only as legacy fallback (runtime.rs:9164; frames built via `prepared_atlas`, :9843-9852). Camera-only change reuses atlas without rescanning (:9828-9841) | Main thread. Minimap texture recomposed in `render_frame_pre` (src/lib.rs:2095-2223) whenever view moved >0.2 block-pixel (min 7 ms gap) or every 400 ms; `update_dynamic_texture` upload per redo. World map redrawn only while open | 128x128 tile, 300 us budget, 1 s rescan (src/terrain.rs:12-15), `update_dynamic_texture` (src/lib.rs:132) |
| Updates | Full re-render on any change | Incremental: derived 16x16 tiles, dirty tiles invalidate south/east neighbours, 4 snapshots per pass, ~800 us per-frame budget; PERFORMANCE.md | Chunk-load event marks chunk dirty (lib.rs:2831-2834, scan.rs `dirty` set :138); scanning is time-capped per tick: surface 3.0 ms (scan.rs:22), cave 2.5 ms (:24), world-map layer 4 ms/frame (lib.rs:2282) | Time-capped scan |
| Block lookups | per pixel from cached tile arrays | Sampled from immutable snapshots; tints 16 columns/batch ~800 us/frame | `client_surface_heights` once per column then `level.block_state` (scan.rs:72, :232, :342); colours cached per block from texture average | `client_surface_heights` (terrain.rs:181) + `block_state` (:321) |
| Threads | `map-terrain` (default prio) | `map-sampling`, `map-terrain`, `map-shading`, `map-catalog`, `map-texture-decode`; queues bounded to 8; idle wait 100 ms, busy 1 ms (runtime.rs:9522). No priority/QoS call found | None (no `thread::`/spawn in any file) | None |
| Disk cache | none persistent (ram) | Yes: `.mwwr` container, schema 2, stream + fsync per ~5 s commit; Map RAM slider (visual cache 32-64 MiB) | Yes: per-region `r.<x>.<z>.bin` RLE 256x256 columns, caves under `caves/y_<layer>/` | none |
| Targets | Horizon rev 2ebf00a, mixins d9c83d7 (compatibility.json) | Horizon f1bb66f (nightly 2026-11-22), mixins e59da90, SDK 1.99.1, api 0.2 (horizon-mod.toml, compatibility.json) | Sunrise SDK 3d34bbe (24 Nov 2026; README still says 9425651), mixins e59da90, api 0.2 (sunrise-mod.toml) | Sunrise 7cfdf81, mixins e59da90, api 0.2 |

## Compatibility with our base (fdc87ae, 2026-11-07, `native-mods.json` shows horizon fdc87ae..., 411 hooks)
- Native mods compile against the pinned game revision; Frontier README: "A mod with native hooks works only on the exact SDK build it was made for."
- fdc87ae is still crate `horizon-client` with a small `mod_api.rs` (tree at that commit). A grep of `mod_api.rs` and `game/mod_api_host.rs` at fdc87ae finds `block_state` only. No `client_surface_heights`, `block_tint_color`, `create_dynamic_texture` or `update_dynamic_texture`. Frontier and sunrise-minimap use all of those (scan.rs:48/232, lib.rs:2209-2213). So they will not build on fdc87ae. Crates were later renamed horizon-* to sunrise-* (3d34bbe has `crates/sunrise-client`). Confidence high that they fail; not compile-tested.
- Gurov 0.7.18 pins f1bb66f; it already moved through 2b77287 and other nightlies (0.7.14 changelog), i.e. it tracks each nightly. 0.7.x is not buildable on fdc87ae either (mixin targets and SDK differ).
- Our other mods also pin to the base, so switching base game = rebuilding the whole patched native build (daily7-fixN patches would need re-porting). I did not check how large that is.

## Options for the caller
1. Patch ours (smallest, stays on fdc87ae): in the `map-terrain` loop (runtime.rs:3519-3570) coalesce re-renders: skip `render` while `changed` came only from chunk inserts and last render < ~250-500 ms ago (keep latest view), and/or cap render resolution for the minimap (view size is small, so the cost is mostly the repeated calls, not size). Optionally lower the thread's QoS (macOS `pthread_set_qos_class_self_np(QOS_CLASS_UTILITY)`), as no priority is set. Run the existing forest bench (median of >= 3, >= 2% rule).
2. Port the 0.7.x GPU-page path: large diff (container, hierarchy, workers); effectively means upgrading to base f1bb66f or later.
3. Frontier: lightest design (no threads, bounded main-thread ms) and MIT, but needs the new SDK base and costs main-thread time (up to ~7 ms-spaced recomposes while moving, scan up to 3 + 2.5 + 4 ms per tick/frame worst case). On an 8 GB M1 main-thread cost may hurt FPS even if chunk-load improves. Untested.
4. Keep and tune: only if the minimap can be turned off during chunk load (config toggle) as the cheapest mitigation; the mod has no setting for update rate that I found (not exhaustively checked).

## Recommendation: patch ours (item 1), re-bench; consider moving base + Gurov 0.7.x or Frontier only if you plan to rebase on a newer nightly anyway.

## Unverified / open
- No runtime measurements of Gurov 0.7.18 or Frontier; claims about cost are from code and docs.
- Whether Gurov 0.7.18's minimap (not world map) is fully GPU-paged: normal frame path uses atlas (gu runtime.rs:9824-9852), PERFORMANCE.md says "normal display pipeline always builds GPU tile pages"; minimap-specific path not read.
- Frontier README pin (9425651) differs from sunrise-mod.toml (3d34bbe): the toml is the build truth.
- sunrise-org/sunrise-mods registry (124 projects) has only two map mods (frontier = mw5hjjtP, minimap = lutYnPB0). Our mod is not in the registry (code search found nothing). arismoko/horizon is the game repo (MIT, no minimap).
- Exact diff between fdc87ae mod API and 0.2 not enumerated beyond the missing methods listed.

Searched: ~30 gh/API calls; read: Frontier README/lib.rs/scan.rs/toml, sunrise-minimap lib/terrain, 0.5.0 runtime.rs, 0.7.18 runtime.rs/PERFORMANCE/CHANGELOG/toml.

Sources (all fetched 2026-11-26):
- https://github.com/Zekrenlight/frontier (README, src/lib.rs, src/scan.rs, sunrise-mod.toml, CHANGELOG.md; pushed 2026-11-24)
- https://github.com/sunrise-org/sunrise-minimap (src/terrain.rs, src/lib.rs, sunrise-mod.toml; 2026-11-23)
- https://github.com/sunrise-org/sunrise-mods (registry/projects/mw5hjjtP, lutYnPB0)
- https://github.com/daniliammo/Minimap-Worldmap-and-waypoints-reworked (runtime.rs, PERFORMANCE.md, compatibility.json; 2026-11-10)
- https://github.com/Gurov08ruS/Minimap-Worldmap-and-waypoints-reworked (runtime.rs, PERFORMANCE.md, CHANGELOG.md, horizon-mod.toml, compatibility.json; 2026-11-24)
- https://github.com/sunrise-org/sunrise at commits fdc87ae (2026-11-07) and 3d34bbe (mod_api files)
