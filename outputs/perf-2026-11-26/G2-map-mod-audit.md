# G2: minimap_worldmap_waypoints_reworked 0.5.0 CPU audit (read-only, 2026-11-26)

Source (pin 20f1d56, used by build-fast/daily4-fdc87ae):
`~/Developer/Tanush Coding/Horizon/outputs/horizon-runtime/m1-performance-r12/mod-src/daniliammo__Minimap-Worldmap-and-waypoints-reworked/mixins/minimap_worldmap_waypoints_reworked/{runtime.rs,client.rs}`
(paths below are relative to that dir). Nothing was built or run; gains are estimates.

## Why map-terrain is 17.6%

1. `maps::Cache::render` (runtime.rs:3282-3407) is a full software re-rasterisation of the whole minimap image, not a dirty-chunk update.
   Per pixel: 2 f64 mul-adds for rotation, `floor`, `div_euclid` x2, `rem_euclid` x2, relief shading from north/west neighbour heights (3374-3392), 3 f32 multiplies. A `Vec<u8>` of w*h*4 is allocated and zeroed every call (3288).
2. Minimap image size: `texture = (fitted_size * 4).clamp(64,1024)` (client.rs:2618). With `size=64` in settings.ini that is 256x256 = 65,536 px per render (262 KB). span = blocks_per_pixel*128 = 128 blocks, so 2 px per block.
3. Trigger rate is effectively every frame while moving. `client.rs:2630-2646` builds a `View` each frame with `center: state.camera.center` (f64, follows the player continuously, `camera.follow` at 2178, eased by `advance` at 2182). `Service::request` (runtime.rs:3677) only skips when the View is bit-identical. Any movement changes `center`, so it sends a Wake. The worker (3463-3576) has no rate limit: `same && !changed` (3547) is the only skip. In flight every render-thread frame yields a full render, so cost scales with fps (100+ fps = 100+ x 65k px/s).
4. Chunk arrivals add more: any accepted Chunk or LOD job sets `changed = true` (3515, 3482) and forces a re-render even if the view did not move. Chunk submissions come from a 20 Hz scan (client.rs:2347), max 4 per scan (2592), plus LOD tiles every 0.25 s (2185).
5. Pixels with no fine tile call `lod_pixel` (runtime.rs:3159-3179): up to 23 BTreeMap lookups (levels 0..=22) per pixel, no memoisation. In a forest flight at the edge of the loaded area (and over unloaded ground) this is the likely hot spot. The tile cache lookup in `render` is memoised per 16-block cell (3297-3322) but the LOD path is not.
6. Hidden or closed: the worker is NOT paused. `client::frame` (2065) only returns early on `!native_window` / mod not on. I found `settings.enabled` used only at client.rs:2694 (draw gate); the View/request at 2598-2646 has no `enabled` check, so a hidden minimap probably still renders (I did not trace every caller, treat as likely). When the world map is open (`large`), render goes via GPU atlas (`gpu_atlas_fits`, runtime.rs:3551-3562) and `Cache::render` is the fallback only; so the 17.6% is the minimap path.
7. Upload: each new Frame Arc is uploaded in full via `present_frame` -> `game.native_mod_image` (runtime.rs:3028-3052, client.rs:2679). That is up to 262 KB per rendered frame, so upload rate equals render rate.
8. Threads / QoS: one worker thread "map-terrain" (runtime.rs:3456-3458), `thread::Builder` with only a name; no QoS or priority is set, so it runs at default QoS and competes with render/chunk threads on P-cores. Job queue is `sync_channel(8)` (3445), try_send, so overload drops wakes (not a runaway queue).
9. `reworked_maps::frame` (10% of render thread): per-frame work in client.rs:2065-2683 includes `native_data_dir` (current_dir syscall every frame, see outputs/horizon-native/gamedir-cache-fdc87ae/NOTES.md), `controller.settings()` clone, `HudBatch::new`, `View` clone (twice: request + current_view), `leaves` palette version check, `native_light`, and the Arc<Frame> clone/compare. The chunk scan is throttled to 20 Hz so it is not the per-frame cost.

## Existing config knobs (settings.ini under ~/Library/Application Support/horizon/horizon-mods/.horizon-mod-data/minimap_worldmap_waypoints_reworked/)
Current: enabled=true corner=top_right size=64 shape=square zoom=1 rotate=false mini_dimension=player.
- `size` (SIZES 64..256, runtime.rs:24): pixel count grows with size^2; 64 is already the minimum.
- `zoom` (blocks_per_pixel): changes span only, not pixel count; no gain.
- `shape=round`: skips ~21% of pixels (render 3304-3310) but not worth it.
- `rotate=true` would make it worse (angle changes every frame). Keep false.
- No update-rate, render-on-move or tick knob exists. `enabled=false` removes the draw and likely the work only if a gate is added (see fix 1).

## Ranked fixes
Config only
- C1. Nothing meaningful. Turning the minimap off (`enabled=false` or the mod's toggle) may not stop the worker (item 6). Expected gain: 0 verified.

Small patches (all in the mod source above)
1. Throttle minimap re-render to the texel grid and a rate cap. Location: client.rs:2634 (snap `center` to the texel size `span/width` = 0.5 block for the minimap, `!large` only; draw the fractional offset with the existing GPU quad/UV) and/or runtime.rs:3677 `request` (drop Wake if last render < 50 ms ago and View.large is false). Cap 20 Hz gives -80% at 100 fps. Estimated: map-terrain 17.6% -> ~3-4% of samples, no feature loss (map moves 20 Hz; hidden by sub-texel offset if used).
2. Gate on visibility. client.rs:2598: `if large || settings.enabled { ... request ... }` plus skip when the HUD is hidden (F1). Gain: 100% of map-terrain when the minimap is off; 0 when on.
3. Cut the minimap texture: client.rs:2618 `size * 4.0` -> `size * viewport.scale` (physical pixels; 2x on retina = 128x128 for size 64). 4x fewer pixels, also 4x less upload. Estimated -75% of render and upload cost; slightly softer than today only if the current 4x oversample is visible. Stacks with 1.
4. Memoise `lod_pixel` (runtime.rs:3159, called at 3327): cache last (level, key) per run like the tile lookup, or start at the lowest populated level (track `min_level`/`max_level` of `lod_tiles` in `insert_lod` and loop only that range). Removes up to 23 BTreeMap lookups per unknown pixel. Estimated 20-50% of render self time in edge/unloaded areas.
5. Hot loop: when `angle == 0` and `!round` (default), compute `bx/bz` per column/row incrementally (they are affine, no sin/cos) and read the whole 16-wide run per tile lookup; reuse a scratch `Vec<u8>` instead of `vec![0; w*h*4]` (3288, 262 KB alloc+zero per call). Estimated 2x on render self time.
6. QoS: at the top of the "map-terrain" closure (runtime.rs:3458) call `pthread_set_qos_class_self_np(QOS_CLASS_UTILITY, 0)` so work lands on M1 E-cores and stops competing with the render thread. No CPU saving, but lowers frame-time interference.
7. reworked_maps::frame: cache `native_data_dir(MOD_ID)` result in the controller (initialize at client.rs:2069 is called every frame), and build the View only when inputs changed. Estimated 3-6 points of the 10% render-thread cost (the data-dir part is already measured in gamedir-cache-fdc87ae).

Combined estimate (1+3+4): map-terrain ~17.6% -> ~1% of samples. 1 alone gets most of it.

## Not found / not verified
- No profile of how often `render` is called per second; the rate is inferred from the View equality check. Measure with a counter around runtime.rs:3571.
- Did not read `native_minimap_now` or the draw code at client.rs:2694+ to confirm whether F1/hidden HUD skips the request (it does not at 2598-2646).
- Source is the 0.5.0 pin 20f1d56; the newer fork 0.7.9 (native pin 0a875da, mentioned in docs/research/upstream-2026-11-25.md) was not inspected and may already differ.
- No mods.lock.tsv exists under outputs (maxdepth 4); the pin comes from outputs/horizon-runtime/build-fast-fdc87ae.py:36.
