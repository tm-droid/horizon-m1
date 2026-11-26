# A/B: fix6 vs fix5 (2026-11-26)

fix6 = daily7fix stack + gamedir-cache + native-setting-cache + leaf-cull-pack-aware, mods + horizon-waypoints with beams patch,
profile m1 (same as fix5). Same protocol (RD 8, 1080p, forest + village, cooled 240 s, interleaved), default settings.
fix6 games 2/3/6 timed out at the title (version never prepared; base install removed) and were re-run as 8/9/11 after cloning
fix5's prepared data (horizon-prepare is byte-identical). fix5 game 1 ran unplugged with the display asleep (33.9 fps) and was
replaced by game 7; game 10 added for interleave.

| arm | n | forest avg | forest 1% low | village avg | village 1% low | footprint MB |
|---|---|---|---|---|---|---|
| fix5 | 4 | 87.8 | 52.6 | 133.9 | 53.1 | 1148.5 |
| fix6 | 3 | 88.2 (+0.5%) | 54.2 (+3.0%) | 135.5 (+1.2%) | 52.6 (-0.9%) | 1111.4 (-3.2%) |

Verdict: parity on fps (no >2% gain, nothing >2% worse), footprint -3.2%. fix6 is not slower and adds the waypoint mod and the
cache fixes. Going live needs Tanush's OK (settings.json selected) and an in-game visual check of beams, arrows and settings.
