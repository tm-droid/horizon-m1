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
