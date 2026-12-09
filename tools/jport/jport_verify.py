"""jport verify: check a ported native mod before anyone spends a game build on it.

The package is the flat native-mod package of Horizon f1bb66f: `horizon-mod.toml` (with `[native]`
pins), `Cargo.toml` (path dependency on `horizon-mod-api` under `.horizon/sdk/api/`), `src/lib.rs`
with a root `#[mod_api::horizon_mod] impl Hooks for Mod`. Static checks are instant; every Hooks
method and event type is checked against the hook catalog. `--cargo-check` / `--test` stage a copy
of the package under `<native target>/stage-sdk/<id>` the way the launcher does (`.horizon/sdk/api` is
the pinned SDK), then run `cargo check|test --offline` with the launcher's Rust, inside the heavy
lock, into the SDK's already-warm target folder (outside iCloud).
"""
from __future__ import annotations

import os
import re
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
LAUNCHER = Path.home() / "Library/Application Support/horizon-launcher"
DEFAULT_SRC = Path(os.environ.get(
    "JPORT_HORIZON_SRC",
    Path.home() / "Developer/Horizon/outputs/horizon-src-nightly/nightly-2026-11-22-f1bb66f"))
CARGO = os.environ.get("CARGO", str(LAUNCHER / "rust/1.99.1-aarch64-apple-darwin/bin/cargo"))
TARGET = LAUNCHER / "native/target-jport.noindex"
SDK = Path(os.environ.get("JPORT_SDK", TARGET / "sdk-f1bb66f"))
SDK_TARGET = TARGET / "target-sdk"
HEAVY_LOCK = LAUNCHER / "run-leases/heavy.lock"
HORIZON_COMMIT = "f1bb66f353cf67f2aa4665293fc75c8d91186fc7"
MIXINS_COMMIT = "e59da9094f0c2fdda6c627fe9eff22dec6a906f0"
NATIVE_KEYS = {"game", "horizon", "mixins"}
# Every key `Native` (horizon-mod-package manifest.rs) accepts; it is deny_unknown_fields.
NATIVE_ALLOWED = NATIVE_KEYS | {"mixin", "module", "bridge", "state", "loop", "world_control", "level_reset"}
API = "0.2"
API_DEP = 'horizon-mod-api = { path = ".horizon/sdk/api/crates/horizon-mod-api" }'
HEX40 = re.compile(r"^[0-9a-f]{40}$")
ROOT_IMPL = re.compile(r"(?m)^#\[mod_api::horizon_mod\]\s*\nimpl\s+(?:mod_api::)?Hooks\s+for\s+\w+\s*\{(.*?)\n\}", re.S)

# `fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>)`: name + event type.
METHOD = re.compile(r"fn\s+(\w+)\s*\(\s*&\s*self\b[^)]*?:\s*&\s*(?:mut\s+)?([\w:]+Event)\b")


def _catalog_methods(catalog: dict) -> dict:
    """trait method name -> event type, from data/hooks.json (keys written by jport_hooks.py)."""
    import jport_api
    out = {}
    for name, h in catalog.items():
        api = h.get("api") or {}
        out[api.get("method") or name] = api.get("event") or ""
    for m, s in jport_api.load().items():  # the generated traits: every method, exact events
        out.setdefault(m, s["event"])
    return out


def verify(port: Path, catalog: dict, src: Path = DEFAULT_SRC, cargo_check: bool = False,
           cargo_test: bool = False) -> dict:
    pkg = port / "bundle" if (port / "bundle").is_dir() else port
    checks: list[dict] = []

    def check(name, ok, detail=""):
        checks.append({"check": name, "ok": bool(ok), "detail": detail})
        return ok

    manifest_path = pkg / "horizon-mod.toml"
    check("no horizon-mixin.toml (old format)", not (pkg / "horizon-mixin.toml").exists())
    if not check("horizon-mod.toml exists", manifest_path.exists(), str(manifest_path)):
        return {"ok": False, "checks": checks}
    try:
        manifest = tomllib.loads(manifest_path.read_text())
        check("horizon-mod.toml parses", True)
    except tomllib.TOMLDecodeError as e:
        check("horizon-mod.toml parses", False, str(e))
        return {"ok": False, "checks": checks}
    mid = manifest.get("id", "")
    check("id and version", mid and manifest.get("version"), f"{mid} {manifest.get('version')}")
    reserved = mid in ("con", "prn", "aux", "nul") or re.fullmatch(r"(com|lpt)[1-9]", mid)
    check("id is 1-64 of a-z0-9_ and not reserved",
          re.fullmatch(r"[a-z0-9_]{1,64}", mid) and not reserved, mid)
    check(f'api is "{API}"', manifest.get("api") == API, str(manifest.get("api")))
    check('capabilities = ["registries"]', manifest.get("capabilities") == ["registries"],
          str(manifest.get("capabilities")))
    native = manifest.get("native") or {}
    check("[native] has game, horizon and mixins", NATIVE_KEYS <= set(native), ", ".join(sorted(native)))
    unknown = sorted(set(native) - NATIVE_ALLOWED)
    check("[native] has no unknown keys", not unknown, ", ".join(unknown))
    check("[native] horizon is the catalog's 40-hex pin",
          HEX40.match(str(native.get("horizon"))) and native.get("horizon") == HORIZON_COMMIT, str(native.get("horizon")))
    check("[native] mixins is the 40-hex mixins pin",
          HEX40.match(str(native.get("mixins"))) and native.get("mixins") == MIXINS_COMMIT, str(native.get("mixins")))
    cargo_path = pkg / "Cargo.toml"
    lib = ""
    if check("Cargo.toml exists", cargo_path.exists(), str(cargo_path)):
        try:
            dep = (tomllib.loads(cargo_path.read_text()).get("dependencies") or {}).get("horizon-mod-api")
        except tomllib.TOMLDecodeError as e:
            dep = None
            check("Cargo.toml parses", False, str(e))
        check("Cargo.toml depends on horizon-mod-api by path",
              isinstance(dep, dict) and ".horizon/sdk/api/" in str(dep.get("path")), str(dep))
    sdir = pkg / "src"
    lib = "\n".join(p.read_text() for p in sorted(sdir.rglob("*.rs"))) if sdir.is_dir() else ""
    lib_rs = sdir / "lib.rs"
    root = ROOT_IMPL.findall(lib_rs.read_text()) if lib_rs.exists() else []
    check("src/lib.rs has a root `#[mod_api::horizon_mod] impl Hooks`", root)
    check("no unfinished stubs (todo!/unimplemented!/JPORT-TODO)",
          not re.search(r"todo!\(|unimplemented!\(|JPORT-TODO", lib),
          ", ".join(sorted(set(re.findall(r"todo!\(|unimplemented!\(|JPORT-TODO", lib)))))
    if catalog and root:
        known = _catalog_methods(catalog)
        bad = []
        for body in root:
            for meth, ev in METHOD.findall(body):
                ev = ev.split("::")[-1]
                if meth not in known:
                    bad.append(f"{meth}: not a Hooks method")
                elif known[meth] and ev != known[meth]:
                    bad.append(f"{meth}: event is {known[meth]}, not {ev}")
        check("Hooks methods match the catalog", not bad, "; ".join(bad[:10]))
    if cargo_test:
        n = sum(len(re.findall(r"(?m)^\s*#\[test\]", f.read_text())) for f in sdir.rglob("*.rs")) if sdir.is_dir() else 0
        check("behaviour tests written (#[test] through dispatch_<hook>)", n > 0, f"{n} tests")
    res = {"ok": all(c["ok"] for c in checks), "checks": checks}
    if (cargo_check or cargo_test) and res["ok"]:
        res["cargo_check"] = cargo_check_port(pkg, mid, "test" if cargo_test else "check")
        res["ok"] = res["cargo_check"]["ok"]
    return res


def stage_port(pkg: Path, mod_id: str, testing: bool) -> Path:
    """Copy the package to `<target>/stage-sdk/<id>`, `.horizon/sdk/api` -> the pinned SDK, SDK's lockfile.
    No folder above the stage may hold a Cargo.toml, so the mod is its own workspace root as in its own
    checkout, and the SDK crates inherit their `workspace.package` fields from the SDK's root."""
    stage = TARGET / "stage-sdk" / mod_id
    if stage.exists():
        shutil.rmtree(stage)
    shutil.copytree(pkg, stage, ignore=shutil.ignore_patterns("target", ".horizon", "Cargo.lock"))
    (stage / ".horizon/sdk").mkdir(parents=True)
    (stage / ".horizon/sdk/api").symlink_to(SDK)
    shutil.copy(SDK / "Cargo.lock", stage / "Cargo.lock")
    text = (stage / "Cargo.toml").read_text()
    if testing:  # the testing helpers (`mod_api::testing`) only for `cargo test`, never in the shipped manifest
        dev = API_DEP[:-2] + ', features = ["testing"] }'
        if re.search(r"(?m)^\[dev-dependencies\]", text):
            text = re.sub(r"(?m)^\[dev-dependencies\]\s*$", "[dev-dependencies]\n" + dev, text, count=1)
        else:
            text += f"\n[dev-dependencies]\n{dev}\n"
    (stage / "Cargo.toml").write_text(text)
    return stage


def cargo_check_port(pkg: Path, mod_id: str, mode: str = "check") -> dict:
    """Stage the package, then `cargo check` (or `cargo test`) it offline under the heavy lock."""
    stage = stage_port(pkg, mod_id, mode == "test")
    env = dict(os.environ, CARGO_TARGET_DIR=str(SDK_TARGET), CARGO_HOME=str(LAUNCHER / "cargo"))
    for var, tool in (("RUSTC", "rustc"), ("RUSTDOC", "rustdoc")):  # the toolchain next to cargo
        path = Path(CARGO).with_name(tool)
        if var not in env and path.exists():
            env[var] = str(path)
    HEAVY_LOCK.parent.mkdir(parents=True, exist_ok=True)
    locked = [sys.executable, "-c",
              "import fcntl,subprocess,sys;f=open(sys.argv[1],'w');fcntl.flock(f,fcntl.LOCK_EX);sys.exit(subprocess.call(sys.argv[2:]))",
              str(HEAVY_LOCK)]
    cmd = [CARGO, mode, "--offline", "--message-format", "short"]
    p = subprocess.run(locked + cmd, cwd=stage, env=env, capture_output=True, text=True)
    out = p.stderr.splitlines() + p.stdout.splitlines()
    errors = [ln for ln in out if re.match(r"^(error|warning: unused)", ln) or ": error" in ln
              or re.match(r"^(test .* FAILED|---- .* stdout ----|thread '.*' panicked)", ln)]
    ok = p.returncode == 0
    if mode == "test":
        passed = sum(int(m) for m in re.findall(r"test result: ok\. (\d+) passed", p.stdout))
        ok = ok and passed > 0
        errors.append(f"{passed} tests passed")
    return {"ok": ok, "mode": mode, "command": " ".join(cmd), "errors": errors[:40], "tail": out[-15:]}


def format_result(res: dict) -> str:
    lines = [("PASS " if c["ok"] else "FAIL ") + c["check"] + (f"  ({c['detail']})" if c["detail"] else "")
             for c in res["checks"]]
    if "cargo_check" in res:
        cc = res["cargo_check"]
        lines.append(("PASS " if cc["ok"] else "FAIL ") + f"cargo {cc.get('mode', 'check')}: " + cc["command"])
        lines += ["    " + e for e in (cc["errors"] or cc["tail"])[:25]]
    lines.append("OK" if res["ok"] else "NOT OK")
    return "\n".join(lines)
