# mapmod-throttle (mod patch, fdc87ae)

Target: mod bundle `minimap_worldmap_waypoints_reworked`, pinned
daniliammo/Minimap-Worldmap-and-waypoints-reworked@20f1d56 (GPL-3.0). Patch paths are relative to the bundle dir
(`mixins/minimap_worldmap_waypoints_reworked`). Applied by `build-fast-fdc87ae.py --mod-patch
minimap_worldmap_waypoints_reworked=mapmod-throttle` (default builds unchanged).

Why: forest profile (outputs/perf-2026-11-26/P1, G2) showed `maps::Cache::render` = 17.6% of samples. The minimap
was re-rasterised on the CPU about once per game frame while moving, and again for every arriving chunk.

Changes (G2 ranked fixes 1, 2, 4, 6; fix 3 "size * viewport.scale" skipped: visual change):
1. runtime.rs worker loop: minimap (not world map) renders at most every 33 ms (~30 Hz). A held-back render is
   remembered and done when the interval ends (`recv_timeout`), so the last view/chunk change is never lost.
   `deferred` is taken at the loop top so an early `continue` cannot spin on a zero timeout.
2. client.rs `frame`: no render request when the minimap is disabled and the world map is not open (`hud()` only
   draws when `settings.enabled`). Chunk sampling for the map cache is unchanged.
3. runtime.rs `Cache::render`: LOD fallback uses `lod_column`, the per-chunk list of LOD tiles, instead of
   `lod_pixel`'s up to 23 BTreeMap lookups per pixel. Same result (all levels are chunk-aligned and >= 16 blocks);
   `lod_pixel` stays for its tests.
4. runtime.rs: `map-terrain` thread sets QoS utility (macOS `pthread_set_qos_class_self_np`).

Checked: `git apply` clean on a fresh copy of the pinned bundle; both files parse (`rustc -Z unpretty=normal`).
NOT compiled, NOT run. Gate: fix6 candidate build, forest/village bench vs fix5 (median >= 3, >= 2%), minimap and
world map visually OK (moving, rotating, chunk arrival, toggle off/on), mod's own tests.
