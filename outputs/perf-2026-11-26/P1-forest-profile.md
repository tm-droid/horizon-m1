# P1: fix5 forest flight profile (2026-11-26 12:29, RD 8, 1080p, after a cool-down; xctrace Time Profiler + footprint)
Script: horizon-engine `.local/perf-bench/profile_forest.sh`, run from a GUI terminal.
Result: forest 82.6 avg / 48.9 1% low, load 8.6 s. The gate's hot slots gave 58-83 fps and 21.6 s load.
22,196 CPU samples (1 ms each) over ~25 s, so the process averaged ~1 busy core. The flight is GPU-bound, not CPU-bound.

| Thread | CPU share | Cores | What |
|---|---|---|---|
| Ring search | 30.8% | E (idle QoS) | stronghold ring precompute at world open (vanillagen.rs:656); one-off; vanilla does the same; the bench's fresh world triggers it every run |
| map-terrain | 17.6% | P | our minimap_worldmap_waypoints_reworked `maps::Cache::render`, steady through the flight; the Java arms have no map |
| Main (render) | 12.8% | P | draw_frame, file opens (11.5% of its self time in __open_nocancel), memmove |
| 3 pool workers | 6.5% each | P | meshing (mesh_reusing, pack_quad, sort_solid), light, gen noise |
| Server | 6.4% | P | tick |
| horizon-client (wq) | 10.8% | P | zlib deflate (region save), palette ids |

Footprint at 30 s: 1113 MB. About 1 GB of it is graphics (IOAccelerator 580 + 78, unmapped graphics 283, IOSurface 55); malloc is under 110 MB.
=> The forest fps gap is GPU-side (leaf faces), not CPU.
=> The map mod is the largest steady CPU cost the game itself creates (heat on a fanless Air).
Next A/Bs (cooled, n >= 3): map mod off; leafCulling solid / hidden; Metal System Trace for the GPU split.
Not verified: whether the main-thread __open_nocancel calls happen every frame (file opens on the render thread are suspicious).

## Render-thread `__open_nocancel` (traced 2026-11-26 from the same trace)
Every frame, `game_dir()` = `std::env::current_dir()` (macOS getcwd opens "." each call): via `native_data_dir`
(`native_setting` <- `native_hud`, `reworked_maps::frame/draw`) and `shader_packs_dir` (`shader_pack_inputs` <- `render_frame`).
`native_setting` also `read_to_string`s a settings file per HUD call. Share of main-thread samples: current_dir 13.7%,
native_setting 6.1%. Absolute: main busy ~11% of wall time, so ~0.19 ms/frame (~1.5% of one core): no fps change while
GPU-bound. Fork f1bb66f still has `game_dir() = current_dir()` (interface/options.rs:106). Backlog: cache the game dir
(launch_options.rs:145 sets cwd once at startup; tests change cwd, so cache per process start or keep a test path) and
cache mod settings in memory.
