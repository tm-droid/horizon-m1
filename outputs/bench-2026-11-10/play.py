#!/usr/bin/env python3
"""Play-test of our own mods: uses each feature as a player would, in a disposable copy of the real setup.

  play.py VERSION_DIR_NAME OUT_NAME [--only guards,items,...] [--env K=V ...] [--shader PACK.zip]

Each check either asserts on the game's own state (PASS/FAIL) or leaves a picture to look at (LOOK).
Output: play-<OUT_NAME>/*.png, console.log, play.json. Sound cannot be heard here; subtitles stand in for it.
"""
import argparse, json, re, sys, time
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
import bench, verify3  # noqa: E402

ap = argparse.ArgumentParser()
ap.add_argument("version"); ap.add_argument("out"); ap.add_argument("--only"); ap.add_argument("--env", action="append", default=[])
ap.add_argument("--shader", help="a pack in the real shaderpacks folder, in place of the player's own")
ap.add_argument("--all-mods", action="store_true", help="the mods the player turned off are on, as in the release")
A = ap.parse_args()
X, Y, Z = -527, 200, 57
only = set(A.only.split(",")) if A.only else None
out = Path(__file__).resolve().parent / f"play-{A.out}"; out.mkdir(exist_ok=True)
rec = {"version": A.version, "checks": []}
G = None


def ctl(*a, **k): return G.ctl(*a, **k)
def cmd(c): return ctl("command", c)
def shot(name, wait=0.0):
    time.sleep(wait); G.screenshot(out / f"{name}.png")
def note(name, result, detail=""):
    rec["checks"].append([name, result, str(detail)[:500]]); print(f"{result:5} {name}  {str(detail)[:200]}", flush=True)
def expect(name, ok, detail=""): note(name, "PASS" if ok else "FAIL", detail)
def block(x, y, z): return json.dumps(ctl("block", x, y, z))
def tap(key): ctl("key", key, "tap")
def hover(slot):
    """Moves the mouse onto a slot of the open screen, the way a wheel turn does."""
    w = next(w for w in ctl("ui")["widgets"] if w["id"] == f"slot-{slot}")
    b = w["bounds"]; b = b if isinstance(b, list) else [b.get(k) for k in ("x", "y", "width", "height")]
    ctl("scroll-at", b[0] + b[2] / 2, b[1] + b[3] / 2, 0)
def stand(x, y, z, yaw=0, pitch=0):
    cmd(f"tp @s {x} {y} {z} {yaw} {pitch}"); time.sleep(0.6)


def floor():
    """The platform, whole again: the blast in storm() breaks it, earlier checks leave blocks on it."""
    cmd(f"fill {X-14} {Y} {Z-6} {X+14} {Y+12} {Z+20} air")
    cmd(f"fill {X-14} {Y-1} {Z-6} {X+14} {Y-1} {Z+16} smooth_stone"); cmd("kill @e[type=item]")


def guards():
    cmd("gamemode survival"); cmd("effect give @s resistance infinite 4 true"); cmd("clear @s")
    cmd(f"setblock {X} {Y+1} {Z+3} oak_log"); cmd(f"setblock {X+1} {Y+1} {Z+3} budding_amethyst"); cmd(f"setblock {X+2} {Y+1} {Z+3} ender_chest")
    cmd("item replace entity @s hotbar.0 with diamond_axe"); cmd("item replace entity @s hotbar.1 with diamond_pickaxe")
    cmd('item replace entity @s hotbar.2 with diamond_pickaxe[enchantments={"minecraft:silk_touch":1}]')
    stand(f"{X}.5", Y, f"{Z}.5"); ctl("select", 1)
    ctl("look-at-block", X, Y + 1, Z + 3); ctl("use-item"); shot("guard-strip", 0.3)
    expect("axe does not strip a log", '"minecraft:oak_log' in block(X, Y + 1, Z + 3), block(X, Y + 1, Z + 3))
    ctl("key", "shift", "down"); time.sleep(0.3); ctl("use-item"); time.sleep(0.4); ctl("key", "shift", "up")
    expect("sneaking strips it", "stripped_oak_log" in block(X, Y + 1, Z + 3), block(X, Y + 1, Z + 3))
    ctl("select", 2)
    for name, bx in (("budding amethyst", X + 1), ("ender chest without Silk Touch", X + 2)):
        try: ctl("break", bx, Y + 1, Z + 3, "--timeout", 5, timeout=20)
        except Exception as e: note(f"break {name}", "INFO", e)
        b = block(bx, Y + 1, Z + 3); expect(f"{name} is not broken", "air" not in b, b)
        shot("guard-" + name.split()[0], 0.1); ctl("stop")
    ctl("select", 3)
    try: ctl("break", X + 2, Y + 1, Z + 3, "--timeout", 12, timeout=30)
    except Exception as e: note("break with Silk Touch", "INFO", e)
    b = block(X + 2, Y + 1, Z + 3); expect("Silk Touch breaks the ender chest", "air" in b, b)
    cmd("gamemode creative")


def items():
    cmd("clear @s"); kinds = ["stone", "diamond", "apple", "oak_log", "torch", "bread", "arrow", "bone", "coal", "stick", "string", "egg", "brick", "paper", "sugar", "wheat"]
    box = ",".join(f'{{slot:{i},item:{{id:"minecraft:{k}",count:{i+1}}}}}' for i, k in enumerate(kinds))
    cmd(f"item replace entity @s hotbar.0 with blue_shulker_box[container=[{box}]]")
    many = ",".join(f'{{id:"minecraft:{k}",count:2}}' for k in kinds)
    cmd(f"item replace entity @s hotbar.1 with bundle[bundle_contents=[{many}]]")
    cmd("item replace entity @s hotbar.2 with bundle"); cmd("item replace entity @s hotbar.3 with golden_apple 12")
    ctl("open-inventory"); time.sleep(0.4)
    for slot, name in ((0, "shulker"), (1, "bundle"), (2, "bundle-empty")):
        hover(slot); shot(f"tooltip-{name}", 0.5)
    ctl("close")
    cmd(f"setblock {X-3} {Y} {Z+2} chest"); stand(f"{X-3}.5", Y, f"{Z}.5"); ctl("interact", X - 3, Y, Z + 2); time.sleep(0.5)
    before = ctl("inventory"); ctl("click-slot", 3, "shift"); shot("chest-after-shift", 0.0); time.sleep(0.5); shot("chest-settled")
    s = json.dumps(ctl("screen")); expect("shift-click moved 12 golden apples to the chest", "golden_apple" in s, "")
    ctl("click-slot", 300, "shift"); time.sleep(0.4)
    count = lambda v: json.dumps(v.get("counts", v)).count("golden_apple")
    expect("and back, none lost", count(ctl("inventory")) == count(before), "")
    ctl("close")


def pockets():
    cmd("clear @s"); cmd("gamemode survival")
    for x, n in ((X - 3, 40), (X + 3, 12)):
        cmd(f"setblock {x} {Y} {Z+4} barrel[facing=up]"); cmd(f"item replace block {x} {Y} {Z+4} container.4 with iron_ingot {n}")
        stand(f"{x}.5", Y, f"{Z+2}.5"); ctl("interact", x, Y, Z + 4); time.sleep(0.6); ctl("close"); time.sleep(0.3)
    cmd("item replace entity @s hotbar.0 with iron_ingot 1"); cmd("item replace entity @s hotbar.1 with diamond 5"); ctl("select", 1)
    stand(f"{X}.5", Y, f"{Z-4}.5", 0, 12); tap("h"); shot("find-marks", 0.6); shot("find-pulse", 0.5)
    cmd(f"fill {X-5} {Y} {Z+1} {X+5} {Y+2} {Z+1} stone"); shot("find-through-wall", 0.8); cmd(f"fill {X-5} {Y} {Z+1} {X+5} {Y+2} {Z+1} air")
    has = lambda: json.dumps(ctl("inventory")).count("minecraft:diamond")
    stand(f"{X-3}.5", Y, f"{Z+2}.5"); ctl("interact", X - 3, Y, Z + 4); time.sleep(0.5); shot("find-glow")
    n = has(); hover(1); tap("j"); time.sleep(0.2); ctl("click-slot", 1, "shift"); shot("lock-refused", 0.1); time.sleep(0.4)
    expect("a locked slot refuses shift-click", has() == n and "diamond" not in json.dumps([w for w in ctl("ui")["widgets"] if str(w["id"]).startswith("slot-3")]), "")
    hover(1); tap("q"); time.sleep(0.4); expect("a locked slot refuses the drop key", has() == n, "")
    hover(1); tap("j"); time.sleep(0.2); ctl("click-slot", 1, "shift"); time.sleep(0.5); shot("unlocked-moved"); expect("unlocked, it moves", has() < n, f"{n} -> {has()}"); ctl("close")
    cmd("gamemode creative"); note("found chests are marked", "LOOK", "find-*.png, lock-refused.png")


def shader():
    stand(f"{X}.5", Y, f"{Z}.5", 0, 8); shot("shader-on", 1.5); tap("k"); shot("shader-off", 2.5); tap("k"); shot("shader-on-again", 4)
    note("K turns the shader off and on", "LOOK", "shader-*.png")


def pets():
    cmd("kill @e[type=!player,distance=..40]"); cmd(f"summon cat {X}.5 {Y} {Z+2}.5 {{NoAI:1b,Rotation:[180f,0f]}}"); stand(f"{X}.5", Y, f"{Z}.5")
    time.sleep(0.5); e = ctl("entities", 8, "cat"); i = re.search(r'"id": ?(\d+)', json.dumps(e))
    ctl("look-at-entity", i.group(1)); time.sleep(0.2); tap("y"); shot("pet", 0.35); cmd("kill @e[type=cat]")
    note("Y pets the cat", "LOOK", "pet.png")


def storm():
    ctl("options-set", "showSubtitles", "true"); stand(f"{X}.5", Y, f"{Z}.5", 0, 0)
    for d in (5, 170):
        time.sleep(4); cmd(f"summon lightning_bolt {X} {Y} {Z+d}"); shot(f"thunder-{d}-early", 0.05); shot(f"thunder-{d}-late", 0.7)
    note("thunder comes later from far away", "LOOK", "subtitle in thunder-170-late only")
    time.sleep(3); cmd("gamerule mob_griefing false"); cmd(f"summon tnt {X}.5 {Y} {Z+5}.5 {{fuse:0}}"); shot("blast", 0.12); time.sleep(3); shot("blast-after")
    ctl("options-set", "showSubtitles", "false")


def cart():
    """A cart held at full speed by powered rails: sparks at its wheels."""
    cmd(f"fill {X-14} {Y-1} {Z+5} {X+14} {Y-1} {Z+5} redstone_block"); cmd(f"fill {X-14} {Y} {Z+5} {X+14} {Y} {Z+5} powered_rail[shape=east_west,powered=true]")
    stand(f"{X}.5", Y, f"{Z}.5", 0, 25)
    for k in range(3):
        cmd(f"summon minecart {X-13}.5 {Y} {Z+5}.5 {{Motion:[1.0,0.0,0.0]}}")
        for i in range(4): shot(f"cart-{k}-{i}", 0.12)
        cmd("kill @e[type=minecart]")
    cmd(f"summon minecart {X-13}.5 {Y} {Z+5}.5 {{Motion:[1.0,0.0,0.0]}}"); seen = []
    for _ in range(25):
        found = re.search(r'"carts": ?(\[.*?\}\])', json.dumps(ctl("status")))
        # Only the cart on the platform: the world has its own in mineshafts.
        here = [c["position"][0] for c in json.loads(found.group(1)) if abs(c["position"][1] - Y) < 3] if found else []
        seen.append((round(time.time(), 3), here[0] if here else None)); time.sleep(0.04)
    moved = [(a, x) for a, x in seen if x is not None]
    speed = (moved[-1][1] - moved[0][1]) / (moved[-1][0] - moved[0][0]) / 20 if len(moved) > 1 else None
    note("cart speed in blocks a tick", "INFO", f"{speed} from {moved[:3]} to {moved[-2:]}"); cmd("kill @e[type=minecart]")
    # The same spark by command, beside others, so a missing one can be told from an invisible one.
    for name in ("electric_spark", "small_flame", "firework", "crit"):
        for i in range(3):
            for _ in range(3): cmd(f"particle {name} {X}.5 {Y+1} {Z+4}.5 0.5 0.3 0.1 0.2 12 force")
            shot(f"spark-{name}-{i}")
    note("minecart sparks", "LOOK", "cart-*.png, spark-*.png")


def breath():
    """Cold breath: the platform made snowy, seen from the front for longer than one breath's wait."""
    cmd(f"fillbiome {X-14} {Y-2} {Z-6} {X+14} {Y+8} {Z+14} minecraft:snowy_plains"); stand(f"{X}.5", Y, f"{Z}.5", 0, 0); time.sleep(1.5)
    tap("f5"); tap("f5")
    for i in range(24): shot(f"breath-{i:02}", 0.05)
    tap("f5"); note("cold breath", "LOOK", "breath-*.png")
    cmd(f"fillbiome {X-14} {Y-2} {Z-6} {X+14} {Y+8} {Z+14} minecraft:plains")


def glide():
    cmd("item replace entity @s armor.chest with elytra"); cmd("gamemode survival"); stand(f"{X}.5", 300, f"{Z}.5", 0, 0)
    time.sleep(0.8); tap("space"); time.sleep(0.8); shot("glide-straight")
    for k in range(8): ctl("mouse-move", 60, 0); time.sleep(0.05)
    shot("glide-right")
    for k in range(16): ctl("mouse-move", -60, 0); time.sleep(0.05)
    shot("glide-left"); shot("glide-level", 1.5)
    cmd("gamemode creative"); cmd("item replace entity @s armor.chest with air"); note("the view banks into turns", "LOOK", "glide-*.png")


def places():
    cmd("gamerule send_command_feedback true")
    for biome in ("desert", "snowy_plains"):
        at = find(biome)
        if not at: continue
        cmd("gamerule send_command_feedback false"); x, z = at; cmd("gamemode spectator"); cmd(f"tp @s {x} 120 {z}"); ctl("wait-ready", "120", timeout=125)
        cmd("gamemode creative"); cmd(f"execute positioned {x} 0 {z} positioned over motion_blocking run tp @s ~ ~ ~ 0 10")
        for i in range(5): shot(f"place-{biome}-{i}", 0.5)  # the name shows once, two seconds after coming in
        if biome == "snowy_plains": tap("f5"); shot("cold-breath", 2.5); tap("f5"); tap("f5")
        cmd("gamerule send_command_feedback true")
    cmd("gamerule send_command_feedback false"); note("biome name on entering", "LOOK", "place-*.png, cold-breath.png")


def steps():
    cmd("gamemode survival")
    for i in range(6): cmd(f"fill {X-2} {Y+i} {Z+4+i} {X-2} {Y+i} {Z+4+i} stone_stairs[facing=south]")
    cmd(f"fill {X-3} {Y+5} {Z+10} {X-1} {Y+5} {Z+20} smooth_stone")  # a landing, so the walk ends at the top
    stand(f"{X-1}.5", Y, f"{Z+1}.5", 0, 0)  # x = -528.5 is block -529: below zero, block n starts at n
    ctl("hold", "w", 2.4, timeout=20); s = ctl("state"); expect("walks up six stairs", json.dumps(s).find(f"{Y+6}") > 0, json.dumps(s)[:260]); shot("stairs-top"); cmd("gamemode creative")


def find(biome):
    cmd(f"locate biome minecraft:{biome}")
    for _ in range(20):
        time.sleep(0.5); r = json.dumps(ctl("messages"))
        m = re.findall(rf"minecraft:{biome} is at.{{0,400}}?\[(-?\d+), (?:-?\d+|~), (-?\d+)\]", r)
        if m: return int(m[-1][0]), int(m[-1][1])
    note(f"find {biome}", "INFO", r[-300:]); return None


def alive():
    """Needs --env HORIZON_ALIVE_TEST=1 for birds and stars on demand."""
    stand(f"{X}.5", Y, f"{Z}.5", 0, -22)
    for i in range(5): shot(f"alive-birds-{i}", 1.3)
    cmd("time set 18000")
    time.sleep(1.5)
    for i in range(24): shot(f"alive-star-{i:02}")
    cmd("time set 3000"); cmd(f"fill {X-6} {Y} {Z} {X+6} {Y} {Z+14} leaf_litter[segment_amount=4]"); cmd("gamemode survival")
    stand(f"{X}.5", Y, f"{Z}.5", 0, 35); tap("f5"); ctl("key", "ctrl", "down"); ctl("key", "w", "down"); time.sleep(1.4); shot("alive-leaves"); ctl("release"); tap("f5"); tap("f5"); cmd("gamemode creative")
    x, z = X, Z; cmd("gamemode spectator"); cmd(f"tp @s {x} -20 {z}"); ctl("wait-ready", "120", timeout=125)
    cmd(f"fill {x-7} -26 {z-7} {x+7} -13 {z+13} stone"); cmd(f"fill {x-6} -21 {z-6} {x+6} -16 {z+12} air"); cmd(f"setblock {x+3} -21 {z+6} torch"); cmd("gamemode creative")
    stand(f"{x}.5", -21, f"{z}.5", 0, 0); shot("alive-dust", 7)
    cmd("gamerule send_command_feedback true"); at = find("beach"); cmd("gamerule send_command_feedback false")
    if not at: return
    x, z = at; cmd("gamemode spectator"); cmd(f"tp @s {x} 70 {z}"); ctl("wait-ready", "120", timeout=125)
    cmd(f"fill {x-14} 63 {z-14} {x+16} 76 {z+14} air"); cmd(f"fill {x-14} 58 {z-14} {x+16} 61 {z+14} sand"); cmd(f"fill {x-14} 62 {z-14} {x} 62 {z+14} sand")
    cmd(f"fill {x+1} 59 {z-14} {x+16} 62 {z+14} water"); cmd("gamemode creative"); stand(f"{x-3}.5", 63, z, -65, 28); time.sleep(3)
    for i in range(6): shot(f"alive-shore-{i}", 1.0)
    note("birds, stars, leaves, dust, foam", "LOOK", "alive-*.png")


def mapkeys():
    """M and N each open one screen. With --all-mods they are the world map's, else Waypoints'."""
    stand(f"{X}.5", Y, f"{Z}.5", 0, 10); shot("map-none", 0.5)
    for key in ("m", "n"):
        tap(key); shot(f"map-{key}", 1.5); tap("esc"); time.sleep(0.4); shot(f"map-{key}-closed")
    try: ctl("close")
    except Exception: pass
    note("M and N", "LOOK", "map-*.png")


def screens():
    for page in ("controls", "keybinds", "key binds"):
        try: ctl("options", page); break
        except Exception as e: note(f"options {page}", "INFO", e)
    b = next((w["id"] for w in ctl("ui")["widgets"] if "Key Binds" in str(w.get("label"))), None)
    if b: ctl("click", b)
    shot("keys", 0.6); ids = [(w["id"], w.get("kind"), w.get("label")) for w in ctl("ui")["widgets"]]; note("widgets on the key page", "INFO", ids[:14])
    fields = [i for i in ids if i[1] == "field"]
    if fields: ctl("click", fields[0][0]); ctl("type", "sneak"); shot("keys-search", 0.6)
    for _ in range(3):
        try: ctl("close")
        except Exception: tap("esc")
        time.sleep(0.2)


ALL = [guards, items, pockets, shader, pets, steps, storm, cart, breath, glide, mapkeys, screens, places, alive]
with bench.heavy_lock():
    rec["gate"] = str(bench.gate()); bench.BUILDS["T"] = A.version; bench.NAMES["T"] = "TEST"
    profile = bench.PROFILES / f"play-{A.out}-{int(time.time())}"; verify3.stage_user(profile)
    if A.shader:
        for f in (A.shader, A.shader + ".txt"):
            src = verify3.GAME / "shaderpacks" / f
            if src.exists(): (profile / "shaderpacks" / f).write_bytes(src.read_bytes())
        assert (profile / "shaderpacks" / A.shader).exists(), "no such shader pack"
        bench.override(profile / "horizon-graphics.txt", {"pickedShaderPack": A.shader})
    if A.all_mods:
        mods = profile / "horizon-mods.txt"; mods.write_text("".join(l for l in mods.read_text().splitlines(True) if not l.startswith("mod.")))
    idle = profile / "config/dynamic-fps-for-rust.json"
    if idle.exists(): idle.write_text(json.dumps({**json.loads(idle.read_text()), "enabled": False}, indent=2))
    bench.CUR_ENV.clear(); bench.CUR_ENV.update(dict(e.split("=", 1) for e in A.env))
    was = bench.get_mute(); bench.mute(True); G = bench.Game("T", profile, "play")
    try:
        G.wait_socket(); ctl("wait-ready", "240", timeout=245); G.settle(); G.front()
        for c in ("gamerule send_command_feedback false", "gamerule spawn_mobs false", "gamerule advance_time false", "gamerule advance_weather false", "weather clear", "time set 3000",
                  "gamemode spectator", f"tp @s {X}.5 {Y} {Z}.5"): cmd(c)
        ctl("wait-ready", "240", timeout=245); cmd(f"fill {X-14} {Y-1} {Z-6} {X+14} {Y-1} {Z+16} smooth_stone"); cmd("gamemode creative")
        for f in ALL:
            if only and f.__name__ not in only: continue
            t = time.time(); floor()
            try: f()
            except Exception as e:
                note(f.__name__, "ERROR", repr(e))
                if G.p.poll() is not None: note("game", "FAIL", "it stopped running"); break
                try: ctl("release"); ctl("close")
                except Exception: pass
            print(f"      {f.__name__} took {time.time()-t:.0f} s", flush=True)
    except Exception as e: note("start", "ERROR", repr(e))
    finally:
        G.quit(); bench.mute(was)
    for f in ("console.log", "logs/latest.log"):
        if (profile / f).exists(): (out / Path(f).name).write_bytes((profile / f).read_bytes())
    bench.trash(profile)
log = (out / "console.log").read_text(errors="replace")
rec["log"] = sorted({l[:220] for l in log.splitlines() if re.search(r"panick|error|warn", l, re.I)})[:30]
(out / "play.json").write_text(json.dumps(rec, indent=1)); print(json.dumps(rec["log"], indent=1))
