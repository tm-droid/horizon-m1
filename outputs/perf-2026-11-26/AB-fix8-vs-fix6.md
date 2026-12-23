# A/B: fix8 vs fix6 (2026-12-23)

fix8 = fix6 stack + pack-primitives (corrected: draws into the pack's scene buffer) + screen-effects-fold, profile m1.
Protocol as AB-fix6-vs-fix5.md (RD 8, 1080p, cooled 240 s, order ABBA), n=2 per arm: stopped at four games because each arm's
two averages agreed within 3%. On mains power. n=2 cannot show a difference of 1 to 2%.

| arm | n | forest avg | forest 1% low | village avg | village 1% low |
|---|---|---|---|---|---|
| fix6 | 2 | 86.4 | 41.6 | 134.6 | 56.7 |
| fix8 | 2 | 85.4 (-1.2%) | 40.2 (-3.5%) | 133.7 (-0.7%) | 56.3 (-0.7%) |

Verdict: no slowdown over the 2% limit on averages; the 1% lows vary by more than their difference (37.5 to 42.8 within fix8).
In game with MakeUp: beams show by day and night, resource packs look right. fix7 (99f8d2efca6f) showed no beam: do not use it.
fix8 selected.
