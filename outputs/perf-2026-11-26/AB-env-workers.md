# A/B: env arms and mesh worker count (fix5, 2026-11-26)

Same protocol as AB-map-leaf.md (RD 8, 1080p, forest + village, cooled 240 s, interleaved). Medians; % vs first arm.

## Env (abg, 17:30-18:19, n=3)
| arm | forest avg | forest 1% low | village avg | village 1% low | footprint MB |
|---|---|---|---|---|---|
| g0 (default) | 87.5 | 51.8 | 134.0 | 48.6 | 1104 |
| HORIZON_GPU_CULL=0 | 87.8 (+0.3%) | 51.9 (+0.2%) | 134.3 (+0.2%) | 52.8 (+8.4%) | 1135 (+2.8%) |
| HORIZON_VISBUFFER=1 | 87.0 (-0.5%) | 45.4 (-12.4%) | 131.5 (-1.9%) | 48.1 (-1.2%) | 1101 |

- nocull: REJECT. No avg gain, +2.8% RAM; village low +8.4% is inside the noise range of g0 (46-54).
- vis: REJECT. Forest 1% low -12.4%, no avg gain. The game log did not confirm the visibility buffer was active.

## Mesh workers (abw, 18:19-19:10, w3 n=3, w4/w5 n=2 at time of writing)
| arm | forest avg | forest 1% low | village avg | village 1% low | footprint MB |
|---|---|---|---|---|---|
| w3 | 88.0 | 51.4 | 134.1 | 51.1 | 1142 |
| w4 | 88.0 (0.0%) | 52.9 (+3.0%) | 134.3 (+0.1%) | 50.2 (-1.8%) | 1144 |
| w5 | 87.5 (-0.5%) | 47.0 (-8.5%) | 132.0 (-1.6%) | 48.2 (-5.8%) | 1187 (+3.9%) |

- No worker count beats w3 by the 2% rule. Keep the current setting.
- forest.load_ms is slow (~19 s) in the first game of every A/B session regardless of arm; not attributed to any arm.
