#!/usr/bin/env python3
"""Noise floor of a control-vs-control block: split runs-real/<tag>-*.json into ABAB (odd index = A,
even = B), print median avg fps and 1% low per side and |A-B|/A.   noise.py TAG [static|flight]"""
import json, statistics, sys
from pathlib import Path

tag, part = sys.argv[1], (sys.argv[2] if len(sys.argv) > 2 else "static")
runs = sorted((json.loads(f.read_text()) for f in (Path(__file__).parent / "runs-real").glob(f"{tag}-*.json") if ".invalid" not in f.name),
              key=lambda r: r["index"])
runs = [r for r in runs if r["valid"]]
for k in ("avg_fps", "low_1pct_fps"):
    a = [r[part][k] for i, r in enumerate(runs) if i % 2 == 0]
    b = [r[part][k] for i, r in enumerate(runs) if i % 2 == 1]
    ma, mb = statistics.median(a), statistics.median(b)
    print(f"{part} {k}: A {ma:.2f} {a}  B {mb:.2f} {b}  noise |A-B|/A = {100 * abs(ma - mb) / ma:.2f}%")
print("wall_s per run:", [r.get("wall_s") for r in runs])
