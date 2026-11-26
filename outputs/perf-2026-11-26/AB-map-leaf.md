# A/B: map mod off, leafCulling solid/hidden (fix5, 2026-11-26)

Protocol: fix5, RD 8, 1920x1080, scenes forest + village, cooled 240 s, order ABCD DCBA ABCD, n=3 per arm, 12/12 exit 0.
Medians [min-max]; % vs base.

| arm | forest avg | forest 1% low | village avg | village 1% low | footprint steady MB |
|---|---|---|---|---|---|
| base | 85.9 [86-87] | 43.3 [37-51] | 133.1 [133-133] | 50.8 [50-53] | 1117.6 |
| mapoff | 87.8 (+2.2%) | 49.1 (+13.5%) | 136.5 (+2.5%) | 49.8 (-1.9%) | 1117.2 (0.0%) |
| solid | 96.0 (+11.7%) | 34.8 (-19.7%) | 135.0 (+1.4%) | 38.5 (-24.3%) | 1104.3 (-1.2%) |
| hidden | 101.7 (+18.3%) | 36.1 (-16.6%) | 131.2 (-1.5%) | 49.0 (-3.5%) | 1086.7 (-2.8%) |

Map-render samples (`sample` at 75 s, frames in the map mod's render): 2-3 with the mod on, 0 with it off.

Verdict (rule: median of >= 3, >= 2% gain, nothing > 2% worse):
- mapoff: ADOPT. +2.2/+2.5% avg, forest 1% low +13.5%, village 1% low -1.9% (inside the 2% limit). The map mod is replaced by horizon-waypoints anyway.
- solid: REJECT as is. Forest avg +11.7%, but 1% lows -20% / -24% in both scenes: more stutter. Suspect: leaf face culling makes chunk meshing slower, so mesh rebuilds hitch during flight. Investigate before retrying.
- hidden: REJECT. Same 1% low loss (-17% / -3.5%), and it changes the look (needs a visual OK).
- forest load_ms is noisy (base 5.9-26.4 s); no claim from it.
