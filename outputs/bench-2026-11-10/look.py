#!/usr/bin/env python3
"""Scene tour: the same shots with any build and shader pack, in a disposable copy of the real setup.

  look.py VERSION_DIR_NAME OUT_NAME [--shader PACK.zip] [--env K=V ...] [--only a,b]

Builds a small set at y=200 (glass, leaves, lava, a lava cauldron, ores, water, a named mob) and shoots it by day, night and
rain, then forest and water views, the Nether and the End. Output: OUT/look-<OUT_NAME>/*.png, console.log, look.json.
Not a speed test. Holds the heavy lock for the whole tour.
"""
import argparse, json, re, subprocess, sys, time
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
import bench, verify3  # noqa: E402

ap = argparse.ArgumentParser()
ap.add_argument("version"); ap.add_argument("out")
ap.add_argument("--shader"); ap.add_argument("--env", action="append", default=[]); ap.add_argument("--only")
ap.add_argument("--packs", default="", help="comma list of pack zips to add on top (last wins)")
ap.add_argument("--under", default="", help="PACK.zip=NAME;...: add the pack just below the enabled pack whose name holds NAME")
A = ap.parse_args()
X, Y, Z = -527, 200, 57
SET = [f"fill {X-12} {Y-1} {Z-4} {X+12} {Y-1} {Z+16} smooth_stone",
       f"fill {X-12} {Y} {Z+14} {X+12} {Y+6} {Z+14} oak_planks",
       f"fill {X-10} {Y} {Z+10} {X-8} {Y+3} {Z+10} glass",
       f"fill {X-7} {Y} {Z+10} {X-5} {Y+3} {Z+10} red_stained_glass",
       f"fill {X-4} {Y} {Z+10} {X-2} {Y+3} {Z+12} oak_leaves[persistent=true]",
       f"fill {X-1} {Y} {Z+10} {X+1} {Y} {Z+12} oak_planks", f"fill {X-1} {Y} {Z+11} {X+1} {Y} {Z+11} lava",
       f"setblock {X+2} {Y} {Z+8} lava_cauldron", f"setblock {X-2} {Y} {Z+8} chest",
       f"setblock {X+4} {Y} {Z+10} diamond_ore", f"setblock {X+5} {Y} {Z+10} redstone_ore", f"setblock {X+6} {Y} {Z+10} emerald_ore",
       f"setblock {X+4} {Y+1} {Z+10} gold_ore", f"setblock {X+5} {Y+1} {Z+10} deepslate_diamond_ore", f"setblock {X+6} {Y+1} {Z+10} glowstone",
       f"fill {X+8} {Y} {Z+9} {X+11} {Y} {Z+12} glass", f"fill {X+9} {Y} {Z+10} {X+10} {Y} {Z+11} water",
       f"setblock {X-9} {Y} {Z+7} torch", f"setblock {X+7} {Y} {Z+7} short_grass", f"setblock {X+8} {Y} {Z+7} poppy",
       f'summon cow {X} {Y} {Z+7} {{NoAI:1b,CustomName:"Name tag",CustomNameVisible:1b,Rotation:[180f,0f]}}']


def main():
    out = bench.OUT / f"look-{A.out}"; out.mkdir(parents=True, exist_ok=True)
    rec = {"version": A.version, "shader": A.shader, "env": A.env, "shots": [], "errors": []}
    bench.BUILDS["T"] = A.version; bench.NAMES["T"] = "TEST"
    only = set(A.only.split(",")) if A.only else None
    with bench.heavy_lock():
        rec["gate"] = str(bench.gate())
        profile = bench.PROFILES / f"look-{A.out}-{int(time.time())}"
        rec["picked"] = verify3.stage_user(profile)
        if A.shader:
            for f in (A.shader, A.shader + ".txt"):
                src = verify3.GAME / "shaderpacks" / f
                if src.exists() and not (profile / "shaderpacks" / f).exists():
                    subprocess.run(["/bin/cp", "-c", str(src), str(profile / "shaderpacks")], check=True)
            assert (profile / "shaderpacks" / A.shader).exists(), "no such shader pack"
            bench.override(profile / "horizon-graphics.txt", {"pickedShaderPack": A.shader})
        sel = json.loads(next(l for l in (profile / "options.txt").read_text().splitlines() if l.startswith("resourcePacks:")).split(":", 1)[1])
        plan = [(p, None) for p in A.packs.split(",") if p] + [tuple(u.split("=", 1)) for u in A.under.split(";") if u]
        for src, below in plan:
            src = Path(src).resolve()
            subprocess.run(["/bin/cp", "-c", str(src), str(profile / "resourcepacks")], check=True)
            at = len(sel) if below is None else next(i for i, x in enumerate(sel) if below.lower() in x.lower())
            sel.insert(at, "file/" + src.name)
        if plan:
            bench.override(profile / "options.txt", {"resourcePacks": json.dumps(sel, ensure_ascii=False)})
        rec["packs"] = plan
        bench.CUR_ENV.clear(); bench.CUR_ENV.update(dict(e.split("=", 1) for e in A.env))
        was = bench.get_mute(); bench.mute(True)
        g = bench.Game("T", profile, "look")

        def cmd(c):
            try: g.ctl("command", c)
            except Exception as e: rec["errors"].append(f"{c[:60]}: {str(e)[:160]}")

        def shot(name, wait=3):
            if only and name not in only: return
            time.sleep(wait)
            try:
                g.screenshot(out / f"{name}.png"); rec["shots"].append(name)
            except Exception as e: rec["errors"].append(f"shot {name}: {str(e)[:160]}")

        def go(pos, yaw, pitch, dim="overworld"):
            cmd(f"execute in minecraft:{dim} run tp @s {pos}")
            g.ctl("wait-ready", "240", timeout=245); g.ctl("look", yaw, pitch)
        try:
            g.wait_socket(); g.ctl("wait-ready", "240", timeout=245); g.settle(); g.front()
            for c in ("gamerule advance_time false", "gamerule advance_weather false", "weather clear", "time set 3000"): cmd(c)
            g.ctl("look", 0, 15); shot("day-wide", 4)
            cmd("weather rain"); shot("rain-wide", 9); cmd("weather clear")
            cmd("time set 18000"); g.ctl("look", 0, -35); shot("stars", 9); cmd("time set 12500"); g.ctl("look", 90, 0); shot("sunset", 4)
            cmd("time set 3000"); go(f"{X}.5 {Y} {Z}.5", 0, 8)
            for c in SET: cmd(c)
            shot("set-day", 5)
            cmd("time set 18000"); shot("set-night", 5); cmd("time set 3000")
            cmd("weather rain"); shot("set-rain", 9); cmd("weather clear")
            go("0 80 0", 0, 10, "the_nether"); shot("nether", 6)
            go("100 60 0", 90, 5, "the_end"); shot("end", 6)
            rec["ok"] = not rec["errors"]
        except Exception as e:
            rec["errors"].append(str(e)[:400]); rec["ok"] = False
        finally:
            g.quit(); bench.mute(was)
        for f in ("console.log", "logs/latest.log"):
            if (profile / f).exists(): (out / Path(f).name).write_bytes((profile / f).read_bytes())
        bench.trash(profile)
    log = (out / "console.log").read_text(errors="replace")
    rec["log"] = sorted({l[:220] for l in log.splitlines() if re.search(r"panick|error|warn|skipped|reads 0", l, re.I)})[:40]
    (out / "look.json").write_text(json.dumps(rec, indent=1)); print(json.dumps(rec, indent=1))


main()
