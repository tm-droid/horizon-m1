#!/usr/bin/env python3
"""Real-profile bench: the player's own settings (options.txt, horizon-graphics.txt, shader sidecar,
every enabled resource pack) at the real window size (fullscreen 2880x1800), on the bench template world.
Measures FPS like bench.py plus the true memory cost on Apple silicon: phys_footprint (RSS hides
compressed and GPU memory), its peak, swap growth, and the game's memory census.

  real.py --order F7,F7@rd10,F7 --tag r1 [--variant rd10:opt.renderDistance=10] [--windowed]
"""
import argparse, hashlib, json, re, statistics, subprocess, sys, threading, time
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))  # `import bench` also works under python3 -I
import bench as B

GAME = B.HOME / "Library/Application Support/horizon"
DROP = {}
SUB = {}


def footprint_mb(pid):
    out = B.sh(["footprint", "-p", str(pid)], t=30).stdout
    m = re.search(r"phys_footprint:\s+([\d.]+)\s*(KB|MB|GB)", out)
    pk = re.search(r"phys_footprint_peak:\s+([\d.]+)\s*(KB|MB|GB)", out)
    f = lambda x: None if not x else float(x.group(1)) * {"KB": 1 / 1024, "MB": 1, "GB": 1024}[x.group(2)]
    return f(m), f(pk)


def real_stage(profile, build, scenario, world_from, variant=None):
    subprocess.run(["rm", "-rf", str(profile)])  # a stale profile from a killed run must not abort the block
    profile.mkdir(parents=True)
    (profile / "saves").mkdir()
    subprocess.run(["/bin/cp", "-cR", str(world_from), str(profile / "saves/Horizon-Test")], check=True)
    opts = dict(l.split(":", 1) for l in (GAME / "options.txt").read_text().splitlines() if ":" in l)
    sel = json.loads(opts["resourcePacks"])
    (profile / "resourcepacks").mkdir()
    for s in sel:
        if s != "vanilla":
            subprocess.run(["/bin/cp", "-cR", str(GAME / "resourcepacks" / s.removeprefix("file/")), str(profile / "resourcepacks")], check=True)
    opts.update(maxFps=opts.get("maxFps", "60"), pauseOnLostFocus="false", inactivityFpsLimit="minimized", tutorialStep="none")
    if ARGS.uncapped:
        opts["maxFps"] = "260"
    if ARGS.windowed:
        opts["fullscreen"] = "false"
    (profile / "options.txt").write_text("".join(f"{k}:{v}\n" for k, v in opts.items()))
    # Mod settings, key binds, jade config, player file: copied read-only from the live game (the minimap
    # size/zoom etc. live there). Before 2026-11-25 these were skipped, so older runs lacked mod settings.
    for rel in ("horizon-mods", "config"):
        if (GAME / rel).exists():
            subprocess.run(["/bin/cp", "-cR", str(GAME / rel), str(profile / rel)], check=True)
    for rel in ("horizon-mods.txt", "horizon-player.txt"):
        if (GAME / rel).exists():
            subprocess.run(["/bin/cp", "-c", str(GAME / rel), str(profile / rel)], check=True)
    subprocess.run(["find", str(profile), "-name", ".DS_Store", "-delete"])
    # dynamic-fps-for-rust (in the daily7 mods) caps a focused window to 20 fps after 60 s with no
    # input; benches send no input, so the scripted flight hit that cap. Turn the mod off here.
    (profile / "config").mkdir(exist_ok=True)
    (profile / "config/dynamic-fps-for-rust.json").write_text('{"enabled": false}\n')
    gfx = (GAME / "horizon-graphics.txt").read_text()
    (profile / "horizon-graphics.txt").write_text(gfx)
    shader = re.search(r"^pickedShaderPack:(.*)$", gfx, re.M).group(1).strip()
    if scenario == "packs":
        B.override(profile / "horizon-graphics.txt", {"pickedShaderPack": ""})
        shader = ""
    if shader:
        (profile / "shaderpacks").mkdir()
        for f in (shader, shader + ".txt"):
            if (GAME / "shaderpacks" / f).exists():
                subprocess.run(["/bin/cp", "-c", str(GAME / "shaderpacks" / f), str(profile / "shaderpacks")], check=True)
    picked = ((B.VARIANTS.get(variant) or {}).get("gfx") or {}).get("pickedShaderPack") if variant else None
    if picked and picked != shader:  # a variant with another shader pack: stage that one and its settings
        (profile / "shaderpacks").mkdir(exist_ok=True)
        assert (GAME / "shaderpacks" / picked).exists(), f"no shader pack {picked}"
        for f in (picked, picked + ".txt"):
            if (GAME / "shaderpacks" / f).exists():
                subprocess.run(["/bin/cp", "-c", str(GAME / "shaderpacks" / f), str(profile / "shaderpacks")], check=True)
        shader = picked
    if variant in SUB:  # replace a pack (name contains old) with a local pack file
        old, new = SUB[variant]
        new = Path(new)
        sel2 = []
        for p in sel:
            if old.lower() in p.lower():
                subprocess.run(["rm", "-rf", str(profile / "resourcepacks" / p.removeprefix("file/"))])
                subprocess.run(["/bin/cp", "-cR", str(new), str(profile / "resourcepacks")], check=True)
                p = "file/" + new.name
            sel2.append(p)
        B.override(profile / "options.txt", {"resourcePacks": json.dumps(sel2)})
        sel = sel2
    if variant in DROP:  # drop every pack whose name contains one of the substrings
        keep = [p for p in sel if not any(d.lower() in p.lower() for d in DROP[variant])]
        print(f"  {variant}: dropped {len(sel) - len(keep)} packs", flush=True)
        B.override(profile / "options.txt", {"resourcePacks": json.dumps(keep)})
    v = B.VARIANTS.get(variant) if variant else None
    if v:
        if v["gfx"]: B.override(profile / "horizon-graphics.txt", v["gfx"])
        if v["opt"]: B.override(profile / "options.txt", v["opt"])
        if v["pack"]:
            assert shader, "pack.* needs a shader"
            B.override(profile / "shaderpacks" / (shader + ".txt"), v["pack"])
    verify_staged(profile, scenario, variant, report=ARGS.check_stage)
    return sel


def _kv(path):
    return dict(l.split(":", 1) for l in path.read_text().splitlines() if ":" in l)


def _tree_hashes(root, rel):
    """{relative path: sha256} of a file or directory under root (no .DS_Store)."""
    base = root / rel
    files = [base] if base.is_file() else [p for p in sorted(base.rglob("*")) if p.is_file() and p.name != ".DS_Store"] if base.exists() else []
    return {str(p.relative_to(root)): hashlib.sha256(p.read_bytes()).hexdigest() for p in files}


def verify_staged(profile, scenario, variant, report=False):
    """Fail unless the staged profile equals the live game's for everything that affects rendering or mods:
    options.txt / horizon-graphics.txt (key by key), horizon-mods (incl. .horizon-mod-data), config,
    horizon-mods.txt, horizon-player.txt, the selected resource packs and the shader pack, compared by
    file list + sha256. Allowed differences: the bench overrides (maxFps, pauseOnLostFocus,
    inactivityFpsLimit, tutorialStep, fullscreen, resourcePacks, pickedShaderPack, the variant's own keys),
    config/dynamic-fps-for-rust.json (forced off), and a variant's pack drop/substitution."""
    v = B.VARIANTS.get(variant) or {"opt": {}, "gfx": {}, "pack": {}}
    ok = {"options.txt": {"maxFps", "pauseOnLostFocus", "inactivityFpsLimit", "tutorialStep", "fullscreen", "resourcePacks"} | set(v["opt"]),
          "horizon-graphics.txt": {"pickedShaderPack"} | set(v["gfx"])}
    bad, n_files = [], 0
    for f, allowed in ok.items():
        live, prof = _kv(GAME / f), _kv(profile / f)
        bad += [f"{f}:{k}" for k in live.keys() | prof.keys() if live.get(k) != prof.get(k) and k not in allowed]
    trees = ["horizon-mods", "config", "horizon-mods.txt", "horizon-player.txt"]
    pack_ok = variant not in DROP and variant not in SUB
    if pack_ok:
        live_opts = _kv(GAME / "options.txt")
        trees += ["resourcepacks/" + p.removeprefix("file/") for p in json.loads(live_opts["resourcePacks"]) if p != "vanilla"]
        shader = _kv(GAME / "horizon-graphics.txt").get("pickedShaderPack", "").strip()
        if shader and scenario != "packs" and "pickedShaderPack" not in v["gfx"]:
            trees += ["shaderpacks/" + shader, "shaderpacks/" + shader + ".txt"]
    for rel in trees:
        live, prof = _tree_hashes(GAME, rel), _tree_hashes(profile, rel)
        live_n, prof_n = len(live), len(prof)
        n_files += live_n
        if rel.startswith("shaderpacks/") and v["pack"] and rel.endswith(".txt"):
            continue  # the variant edits the shader sidecar on purpose
        for p in sorted(live.keys() | prof.keys()):
            if p == "config/dynamic-fps-for-rust.json":
                continue
            if p not in prof:
                bad.append(f"missing {p}")
            elif p not in live:
                bad.append(f"extra {p}")
            elif live[p] != prof[p]:
                bad.append(f"differs {p}")
    if not B.dynfps_off(profile):
        bad.append("dynamic-fps not disabled")
    if report:
        print(f"staging check: {n_files} live files hashed (sha256) across {len(trees)} roots + options/graphics key diff; "
              f"allowed overrides: {sorted(set().union(*ok.values()))} + config/dynamic-fps-for-rust.json", flush=True)
        print("staging check: " + ("FAIL " + "; ".join(bad) if bad else "OK, staged == live except the overrides"), flush=True)
    if bad:
        raise RuntimeError("staged profile differs from the live setup: " + "; ".join(bad[:12]))


class RealGame(B.Game):
    def __init__(self, build, profile, label):
        self.rel = B.VERS / B.BUILDS[build]
        self.profile = profile
        self.sock = f"/private/tmp/horizon-{label}.sock"
        Path(self.sock).unlink(missing_ok=True)  # a stale socket from a crashed run must not pass as ready
        self.paused = False  # sampler off during bench/fly windows (it perturbed the numbers it reported)
        self.rss_peak = 0
        self.fp = []  # (t, phys_footprint MB)
        self._stop = False
        rd = dict(l.split(":", 1) for l in (profile / "options.txt").read_text().splitlines() if ":" in l).get("renderDistance", "12")
        cmd = [str(self.rel / "horizon-client"), "--resources", str(self.rel / ".local/horizon-client/26.3"),
               "--game-dir", str(profile), "--home", str(profile), "--world", "Horizon-Test", "--creative",
               "--render-distance", rd, "--name", "HorizonTest",
               "--control", "--control-socket", self.sock, "--smoke-report", str(profile / "smoke.json")]
        if ARGS.windowed:
            cmd += ["--width", "1280", "--height", "720"]
        env = B.os.environ.copy()
        env["HORIZON_HOME"] = str(profile)
        env.pop("HORIZON_SHADER_PACK", None)
        env.update(B.CUR_ENV)
        self.console = (profile / "console.log").open("w")
        self.p = subprocess.Popen(cmd, env=env, stdout=self.console, stderr=subprocess.STDOUT, cwd=profile)
        self.env = env
        self.t0 = time.time()
        self.th = threading.Thread(target=self._rss, daemon=True)
        self.th.start()

    def _rss(self):
        n = 0
        while not self._stop and self.p.poll() is None:
            if self.paused:
                time.sleep(0.25)
                continue
            r = B.sh(["ps", "-p", str(self.p.pid), "-o", "rss="]).stdout.strip()
            if r.isdigit():
                self.rss_peak = max(self.rss_peak, int(r))
            if n % 5 == 0:
                cur, _ = footprint_mb(self.p.pid)
                if cur:
                    self.fp.append((round(time.time() - self.t0, 1), cur))
            n += 1
            time.sleep(1)


    def ctl(self, *a, timeout=30):
        self.paused = a[0] in ("bench", "fly")
        try:
            return super().ctl(*a, timeout=timeout)
        finally:
            self.paused = False


def run_once(idx, scen, b, tag, stage1=False):
    with B.heavy_lock():
        return _run_once(idx, scen, b, tag, stage1)


def _run_once(idx, scen, b, tag, stage1=False):
    tw = time.time()
    b, _, var = b.partition("@")
    label = f"{tag}-{idx:02d}-{scen}-{B.NAMES[b]}" + (f"-{var}" if var else "")
    rec = {"index": idx, "tag": tag, "scenario": scen, "build": B.NAMES[b] + (f"@{var}" if var else ""),
           "version": B.BUILDS[b], "label": label, "variant": B.VARIANTS.get(var), "valid": False,
           "windowed": ARGS.windowed, "stage1": stage1}
    profile = B.PROFILES / label
    real_stage(profile, b, scen, B.TEMPLATE, var)
    rec["gate"] = B.gate(profile=profile)
    B.CUR_ENV.clear(); B.CUR_ENV.update((B.VARIANTS.get(var) or {}).get("env", {}))
    swap0 = B.swap_used_m()
    t0 = time.time()
    g = RealGame(b, profile, label)
    try:
        g.wait_socket()
        g.ctl("wait-ready", "240", timeout=245)
        rec["startup_s"] = round(time.time() - t0, 1)
        g.ctl("time", "1000"); g.ctl("look", "0", "15")
        if ARGS.rain:
            g.ctl("command", "weather rain 1d")  # the warm-up is longer than the fade
        rec["rain"] = ARGS.rain
        rec["settle_s"] = g.settle()
        g.front()
        g.ctl("bench", 15, timeout=30)  # warmup
        g.ctl("wait-ready", "120", timeout=125)
        g.ctl("time", "1000")
        g.front()
        st = g.ctl("bench", 15, timeout=30)
        st.pop("frame_ms", None)
        rec["static"] = st
        if st.get("seconds", 0) < 14:
            raise RuntimeError(f"static window presented only {st.get('seconds')}s")
        if var:
            (B.OUT / "shots").mkdir(exist_ok=True)
            g.screenshot(B.OUT / "shots" / f"{label}.png")
        if not stage1:
            g.front()
            fl = g.ctl("fly", *B.FLY, "16", "10", timeout=45)
            fl.pop("frame_ms", None)
            rec["flight"] = fl
            if fl.get("seconds", 0) < 10:
                raise RuntimeError(f"flight presented only {fl.get('seconds')}s")
            g.settle()
            cur, peak = footprint_mb(g.p.pid)
            rec["footprint_end_MB"], rec["footprint_peak_MB"] = cur, peak
            try:
                m = g.ctl("memory", timeout=30)
                rec["memory"] = {k: m.get(k) for k in ("process", "renderer", "client_columns", "render_distance")}
            except Exception as e:
                rec["memory_err"] = str(e)
        if B.compiler_running():
            raise RuntimeError("cargo/rustc ran during the run")
        rec["swap_delta_end_M"] = round(B.swap_used_m() - swap0, 1)
        rec["valid"] = True
    except B.UserActive:
        raise
    except Exception as e:
        rec["error"] = str(e)
    finally:
        rec["peak_rss_MB"] = round(g.rss_peak / 1024, 1)
        rec["footprint_series"] = g.fp
        g.quit()
        rec["exit_code"] = g.p.returncode
    rec["wall_s"] = round(time.time() - tw, 1)
    rd = B.OUT / "runs-real"; rd.mkdir(parents=True, exist_ok=True)
    (rd / f"{label}.json").write_text(json.dumps(rec, indent=2) + "\n")
    lg = profile / "logs/latest.log"
    if lg.exists():
        errs = [l for l in lg.read_text(errors="replace").splitlines() if "/ERROR]" in l or "panic" in l]
        rec["log_errors"] = len(errs)
        rec["gpu_queue_log"] = [l for l in lg.read_text(errors="replace").splitlines() if "gpu queue:" in l][-40:]
        (rd / f"{label}.json").write_text(json.dumps(rec | {"log_error_lines": errs[:20]}, indent=2) + "\n")
    B.trash(profile)
    return rec


def line(r):
    s, f = r.get("static", {}), r.get("flight", {})
    return (f"{r['index']:02d} {r['scenario']:6s} {r['build']:14s} valid={r['valid']} "
            f"static {s.get('avg_fps', 0):.1f}/{s.get('low_1pct_fps', 0):.1f} p99 {s.get('p99_ms', 0):.0f} "
            f"flight {f.get('avg_fps', 0):.1f}/{f.get('low_1pct_fps', 0):.1f} p99 {f.get('p99_ms', 0):.0f} "
            f"fp={r.get('footprint_end_MB')}/{r.get('footprint_peak_MB')} rss={r.get('peak_rss_MB')} "
            f"swapd={r.get('swap_delta_end_M')} logerr={r.get('log_errors')} err={r.get('error')}")


def run_valid(idx, scen, ch, tag, stage1=False):
    """Run once; an invalid run is discarded (json kept as .invalidN) and rerun, max 2 retries."""
    for attempt in range(3):
        r = run_once(idx, scen, ch, tag, stage1)
        if r["valid"]:
            return r
        print(line(r), flush=True)
        print(f"  INVALID, discarded (attempt {attempt + 1}/3): {r.get('error')}", flush=True)
        f = B.OUT / "runs-real" / f"{r['label']}.json"
        f.rename(f.with_name(f"{r['label']}.invalid{attempt + 1}.json"))
        B.cooldown()
    return r


def med(v):
    return statistics.median(v) if v else float("nan")


def report_live(res):
    for k in ("avg_fps", "low_1pct_fps"):
        a = [r[k] for n, r in res if n == "A"]; b = [r[k] for n, r in res if n == "B"]
        print(f"  {k}: A median {med(a):.2f} {a}  B median {med(b):.2f} {b}  delta B vs A {100 * (med(b) / med(a) - 1):+.2f}%", flush=True)


def run_live(tag, build, name, blocks):
    """One launch, A B A B ... blocks of static windows; B applies the variant's opt.* keys live through
    `options-set`, A restores the staged values. Only opt.* keys (options.txt) can change live: graphics
    (horizon-graphics.txt), shader-pack, env, drop and sub variants need a fresh launch."""
    v = B.VARIANTS[name]
    assert v["opt"] and not (v["gfx"] or v["pack"] or v["env"]) and name not in DROP and name not in SUB, \
        "--live-variant needs a variant with only opt.* keys"
    label = f"{tag}-live-{B.NAMES[build]}-{name}"
    profile = B.PROFILES / label
    real_stage(profile, build, "makeup", B.TEMPLATE, None)
    base = dict(l.split(":", 1) for l in (profile / "options.txt").read_text().splitlines() if ":" in l)
    A = {k: base[k] for k in v["opt"]}
    B.gate(profile=profile)
    g = RealGame(build, profile, label)
    lock = B.heavy_lock().__enter__()
    res = []
    try:
        g.wait_socket(); g.ctl("wait-ready", "240", timeout=245)
        g.ctl("time", "1000"); g.ctl("look", "0", "15"); g.settle(); g.front()
        for n in ("A", "B") * blocks:
            for k, val in (A if n == "A" else v["opt"]).items():
                g.ctl("options-set", k, val)
            g.ctl("wait-ready", "120", timeout=125); g.ctl("time", "1000"); g.settle(); g.front()
            g.ctl("bench", 5, timeout=20)  # warmup after the change
            st = g.ctl("bench", 15, timeout=30); st.pop("frame_ms", None)
            if st.get("seconds", 0) < 14:
                raise RuntimeError(f"window presented only {st.get('seconds')}s")
            res.append((n, st))
            print(f"  {n} avg {st['avg_fps']:.1f} 1% {st['low_1pct_fps']:.1f}", flush=True)
    finally:
        g.quit()
        lock.__exit__()
        (B.OUT / "runs-real").mkdir(exist_ok=True)
        (B.OUT / "runs-real" / f"{label}.json").write_text(json.dumps({"label": label, "A": A, "B": v["opt"], "windows": res}, indent=2) + "\n")
        B.trash(profile)
    report_live(res)


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--scenarios", nargs="+", default=["makeup"])
    ap.add_argument("--order", default="X5", help="comma list of BUILD[@variant]; BUILD = X5|N13|S, a full versions/ dir name or a unique prefix")
    ap.add_argument("--tag", default="r")
    ap.add_argument("--start", type=int, default=1)
    ap.add_argument("--variant", action="append", default=[])
    ap.add_argument("--windowed", action="store_true")
    ap.add_argument("--rain", action="store_true", help="measure in rain")
    ap.add_argument("--drop", action="append", default=[], help="NAME:sub1|sub2 drops packs containing a substring")
    ap.add_argument("--sub", action="append", default=[], help="NAME:oldsubstr=>/path/new.zip")
    ap.add_argument("--uncapped", action="store_true", help="maxFps 260 instead of the player's cap")
    ap.add_argument("--stage1", action="store_true", help="one static run per --order token vs one --control run; DROP if avg fps >= 3%% worse (1%% low is shown, not flagged: static 1%% low noise was ~12%%)")
    ap.add_argument("--control", default="X5", help="stage-1 control token")
    ap.add_argument("--check-stage", action="store_true", help="stage one profile (first --order token), print the staged-vs-live check, delete it, exit")
    ap.add_argument("--live-variant", metavar="NAME", help="ABAB static windows in ONE launch; NAME must be an opt.*-only --variant")
    ap.add_argument("--blocks", type=int, default=2, help="--live-variant: number of A,B pairs")
    ARGS = ap.parse_args()
    for s in ARGS.variant:
        B.parse_variant(s)
    for s in ARGS.sub:
        n, _, rest = s.partition(":")
        SUB[n] = tuple(rest.split("=>"))
    for s in ARGS.drop:
        n, _, subs = s.partition(":")
        DROP[n] = subs.split("|")
    B.PROFILES.mkdir(parents=True, exist_ok=True)
    was = B.get_mute(); B.mute(True)
    idx = ARGS.start
    try:
        if ARGS.check_stage:
            tok, _, var = ARGS.order.split(",")[0].partition("@")
            prof = B.PROFILES / f"{ARGS.tag}-checkstage"
            try:
                real_stage(prof, tok, ARGS.scenarios[0], B.TEMPLATE, var or None)
            finally:
                B.trash(prof)
            raise SystemExit(0)
        if ARGS.live_variant:
            run_live(ARGS.tag, ARGS.order.split(",")[0], ARGS.live_variant, ARGS.blocks)
            raise SystemExit(0)
        toks = ([ARGS.control] if ARGS.stage1 else []) + [t for t in ARGS.order.split(",") if t]
        done = []
        for scen in ARGS.scenarios:
            for ch in toks:
                if idx > ARGS.start:
                    print(f"  cooldown {B.cooldown()}s", flush=True)
                try:
                    r = run_valid(idx, scen, ch, ARGS.tag, ARGS.stage1)
                except B.UserActive as e:
                    print("USER ACTIVE, stopping:", e, flush=True); raise SystemExit(3)
                print(line(r), f"wall={r.get('wall_s')}s", flush=True)
                done.append((ch, r))
                idx += 1
        if ARGS.stage1:
            c = done[0][1].get("static", {})
            print(f"stage1 control {done[0][0]}: avg {c.get('avg_fps', 0):.1f} 1% {c.get('low_1pct_fps', 0):.1f}")
            for ch, r in done[1:]:
                s_ = r.get("static", {})
                da = 100 * (s_.get("avg_fps", 0) / c["avg_fps"] - 1); dl = 100 * (s_.get("low_1pct_fps", 0) / c["low_1pct_fps"] - 1)
                flag = "DROP" if r["valid"] and da <= -3 else ("INVALID" if not r["valid"] else "ok")
                print(f"stage1 {ch:24s} avg {s_.get('avg_fps', 0):.1f} ({da:+.1f}%)  1% {s_.get('low_1pct_fps', 0):.1f} ({dl:+.1f}%)  {flag}", flush=True)
    finally:
        B.mute(was)
