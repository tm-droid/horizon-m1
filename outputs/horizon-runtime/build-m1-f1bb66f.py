#!/usr/bin/env python3
"""Horizon M1 on nightly f1bb66f: M1's speed and look patches + native mods linked into the game.

This is the merged build: Horizon M1's patch stack carried onto f1bb66f (the base the mod SDK and jport
target), with every mod (jport-converted Java mods and native Rust mods) compiled into the one executable
as an ordinary crate. Nothing is loaded at run time: no dylib, no wasm, no JVM. The release profile is the
one upstream ships (thin LTO, codegen-units 1), so the mods inline into the game like its own code.

How the mods get in: upstream's horizon-hot-paths-game links a native mod by passing
`ModEntry::new(id, hooks)` and a `BuiltMod` record to `horizon_mod_host::main_with`; this script generates
`crates/horizon-m1-game` the same way for every mod in --mods, and writes each mod's package
(horizon-mod.toml + assets) to `horizon-native-mods/<id>/` beside the executable, which
`horizon_mod_package::runtime::Runtime::load` reads to check the linked mods match their manifests.

Usage (Mac):
  python3 build-m1-f1bb66f.py --stack m1-f1bb66f-stack.txt --tag merge1 --base <installed f1bb66f version>
  ... --check            patch + stage mods + `cargo check` only (what the cloud runs; no install)
  ... --dry-run          patch + stage mods, print the work tree, no cargo
  ... --mods FILE        mods to link (default m1-mods-f1bb66f.tsv); rows with no package dir are skipped
"""
import argparse, hashlib, json, os, re, shutil, subprocess, sys, time, tomllib
from pathlib import Path

RUNTIME = Path(__file__).resolve().parent
ROOT = RUNTIME.parents[1]
DATA = Path.home() / "Library/Application Support/horizon-launcher"
NATIVE = ROOT / "outputs/horizon-native"
SOURCE = ROOT / "outputs/horizon-src-nightly/nightly-2026-11-22-f1bb66f"
LAB = RUNTIME / "builds.noindex"
SHORT = "f1bb66f"
REVISION = "f1bb66f353cf67f2aa4665293fc75c8d91186fc7"  # the pin jport writes into [native] horizon
TOOLCHAIN = DATA / "rust/1.99.1-aarch64-apple-darwin"
CARGO_TARGET = DATA / "native/target-m1-f1bb66f.noindex"
GAME_CRATE = "crates/horizon-m1-game"
MODS_DIR = "m1-mods"
BIN = "horizon-m1"


def run(cmd, **kw):
    return subprocess.run(cmd, check=True, text=True, **kw)


def clean_env():
    env = {k: v for k, v in os.environ.items()
           if k not in ("RUSTFLAGS", "RUSTDOCFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_ENCODED_RUSTDOCFLAGS",
                        "CARGO_INCREMENTAL", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER", "RUSTUP_TOOLCHAIN")}
    return env


def tree_digest(root):
    h = hashlib.sha256()
    for p in sorted(root.rglob("*")):
        rel = p.relative_to(root).as_posix()
        if p.is_dir() or rel.startswith(("target/", ".git/")) or p.name == ".DS_Store":
            continue
        h.update(rel.encode() + b"\0" + hashlib.sha256(p.read_bytes()).digest())
    return h.hexdigest()


def stack_names(stack):
    names = [l.split("#", 1)[0].strip() for l in stack.read_text().splitlines()]
    return [n for n in names if n]


def read_mods(path):
    """Rows of the mods table: id, kind, package (dir relative to the repo, or empty), note."""
    rows = []
    for line in path.read_text().splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        cols = (line.split("\t") + ["", "", "", ""])[:4]
        rows.append({"id": cols[0].strip(), "kind": cols[1].strip(), "package": cols[2].strip(),
                     "note": cols[3].strip()})
    return rows


def manifest_of(package):
    m = tomllib.loads((package / "horizon-mod.toml").read_text())
    if "native" not in m:
        raise SystemExit(f"{package}: horizon-mod.toml has no [native] table; only native/trait mods link in")
    side = {"client": "Client", "server": "Server", "both": "Both"}[m.get("side", "both")]
    return {"id": m["id"], "version": m["version"], "side": side}


def stage_mod(work, package, index):
    """Copy a native mod package into the workspace as `m1-mods/<id>` and point it at the workspace SDK."""
    man = manifest_of(package)
    dst = work / MODS_DIR / man["id"]
    shutil.copytree(package, dst, ignore=shutil.ignore_patterns("target", ".horizon", ".git", ".DS_Store"))
    cargo = dst / "Cargo.toml"
    text = cargo.read_text()
    # The package depends on `.horizon/sdk/api/crates/horizon-mod-api` (the SDK the launcher stages);
    # here the SDK is this workspace, so the same crate is two levels up.
    text, n = re.subn(r'(?m)^horizon-mod-api\s*=\s*\{[^}]*\}', 'horizon-mod-api = { path = "../../crates/horizon-mod-api" }',
                      text)
    if n != 1:
        raise SystemExit(f"{package}: Cargo.toml must depend on horizon-mod-api once (found {n})")
    if re.search(r"(?m)^\[workspace\]", text):
        raise SystemExit(f"{package}: a linked mod cannot declare its own [workspace]")
    text = re.sub(r'(?m)^name\s*=\s*"[^"]*"', f'name = "m1-mod-{man["id"].replace("_", "-")}"', text, count=1)
    cargo.write_text(text)
    man["crate"] = f"m1_mod_{index}"
    man["package"] = f'm1-mod-{man["id"].replace("_", "-")}'
    return man


def game_crate(mods):
    """Cargo.toml and main.rs of the executable: horizon-official's entry, with `mods` linked in."""
    deps = "".join(f'{m["crate"]} = {{ package = "{m["package"]}", path = "../../{MODS_DIR}/{m["id"]}" }}\n'
                   for m in mods)
    cargo = f"""[package]
name = "horizon-m1-game"
version = "0.1.0"
edition.workspace = true
license.workspace = true
rust-version.workspace = true
publish = false
description = "Horizon M1: the official game with its native and jport-converted mods linked in (generated by build-m1-f1bb66f.py)"

[[bin]]
name = "{BIN}"
path = "src/main.rs"
test = false

[dependencies]
horizon-official = {{ path = "../horizon-official" }}
horizon-game = {{ path = "../horizon-game" }}
horizon-client = {{ path = "../horizon-client", default-features = false }}
horizon-guest-stack = {{ path = "../horizon-guest-stack" }}
horizon-mod-api = {{ path = "../horizon-mod-api" }}
horizon-mod-host = {{ path = "../horizon-mod-host", default-features = false }}
horizon-mod-package = {{ path = "../horizon-mod-package", default-features = false, features = ["index"] }}
{deps}
[lints]
workspace = true
"""
    entries = "".join(f'                mod_api::ModEntry::new({json.dumps(m["id"])}, {m["crate"]}::hooks()),\n'
                      for m in mods)
    built = "".join(f'    BuiltMod {{ id: {json.dumps(m["id"])}, version: {json.dumps(m["version"])}, '
                    f'side: mod_api::Side::{m["side"]} }},\n' for m in mods)
    main = f"""//! Generated by outputs/horizon-runtime/build-m1-f1bb66f.py; do not edit.
//!
//! `horizon-official`'s main with M1's mods linked in the way `horizon-hot-paths-game` links its one mod:
//! each mod is a crate of this build, so thin LTO sees it like the game's own code.
#![forbid(unsafe_code)]
use mod_api::__private::native::BuiltMod;

/// The game identity marker for launcher imports, retained by `main`.
static GAME_IDENTITY: [u8; horizon_game::GAME_IDENTITY.len()] = horizon_game::GAME_IDENTITY;

/// One record per linked mod; `horizon-native-mods/<id>/horizon-mod.toml` beside the executable must match.
const BUILT: &[BuiltMod] = &[
{built}];

fn main() {{
    horizon_game::run_main(|| {{
        std::hint::black_box(&GAME_IDENTITY);
        horizon_official::register();
        // horizon_game::main, with the mods passed in.
        horizon_game::prepare_main_stack();
        horizon_mod_host::exit_if_compile_child();
        let startup = horizon_client::entry::prepare();
        std::hint::black_box(&horizon_mod_package::holder::CAPABILITY);
        horizon_mod_host::main_with(
            vec![
{entries}            ],
            &[],
            BUILT,
            startup,
        );
    }});
}}
"""
    return cargo, main


def add_member(work):
    cargo = work / "Cargo.toml"
    text = cargo.read_text()
    if f'"{GAME_CRATE}"' in text:
        return
    text, n = re.subn(r"(?m)^members = \[\n", f'members = [\n    "{GAME_CRATE}",\n', text, count=1)
    if n != 1:
        raise SystemExit("workspace Cargo.toml has no `members = [` line")
    cargo.write_text(text)


def lay_out_packages(work, mods, dest):
    """`horizon-native-mods/<id>/`: each linked mod's manifest, assets and icon, as Runtime::load reads them."""
    root = dest / "horizon-native-mods"
    shutil.rmtree(root, ignore_errors=True)
    for m in mods:
        src = work / MODS_DIR / m["id"]
        out = root / m["id"]
        out.mkdir(parents=True)
        for name in ("horizon-mod.toml", "icon.png"):
            if (src / name).exists():
                shutil.copy2(src / name, out / name)
        for sub in ("assets", "data"):
            if (src / sub).is_dir():
                shutil.copytree(src / sub, out / sub)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--stack", default="m1-f1bb66f-stack.txt")
    ap.add_argument("--mods", default=str(RUNTIME / "m1-mods-f1bb66f.tsv"))
    ap.add_argument("--tag", default="dev")
    ap.add_argument("--source", default=str(SOURCE), help="pristine f1bb66f source tree")
    ap.add_argument("--work", help="work dir (default builds.noindex/<stamp>/source)")
    ap.add_argument("--base", help="installed launcher version to copy game files from (install only)")
    ap.add_argument("--cargo", default=str(TOOLCHAIN / "bin/cargo"))
    ap.add_argument("--target-dir", default=str(CARGO_TARGET))
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--check", action="store_true", help="cargo check the game crate; no build, no install")
    ap.add_argument("--rustflags", default="-C target-cpu=native",
                    help="RUSTFLAGS; upstream's tools/build-runtime.sh uses target-cpu=native")
    a = ap.parse_args()

    source = Path(a.source)
    if not (source / "crates/horizon-mod-api").is_dir():
        sys.exit(f"{source} is not an f1bb66f source tree (no crates/horizon-mod-api)")
    stamp = time.strftime("%Y%m%d-%H%M%S")
    lab = LAB / stamp
    work = Path(a.work) if a.work else lab / "source"
    lab.mkdir(parents=True, exist_ok=True)
    if work.exists():
        shutil.rmtree(work)
    shutil.copytree(source, work, symlinks=True,
                    ignore=shutil.ignore_patterns(".git", "target", ".DS_Store"))
    source_digest = tree_digest(work)

    hashes = {}
    genv = dict(os.environ, GIT_CEILING_DIRECTORIES=str(work.parent))
    for n in stack_names(NATIVE / a.stack):
        p = NATIVE / f"{n}-{SHORT}" / f"{n}.patch"
        for extra in (["--check"], ["--whitespace=nowarn"]):
            r = subprocess.run(["git", "apply", *extra, str(p)], cwd=work, env=genv, text=True, capture_output=True)
            if r.returncode or "Skipped" in r.stderr:
                sys.exit(f"patch {n} did not apply cleanly: {r.stderr[-400:]}")
        hashes[n] = hashlib.sha256(p.read_bytes()).hexdigest()
        print(f"patch {n}: ok", flush=True)
    patched_digest = tree_digest(work)

    linked, skipped = [], []
    for row in read_mods(Path(a.mods)):
        if not row["package"]:
            skipped.append({"id": row["id"], "kind": row["kind"], "why": row["note"]})
            continue
        package = (ROOT / row["package"]).resolve() if not os.path.isabs(row["package"]) else Path(row["package"])
        if not (package / "horizon-mod.toml").exists():
            skipped.append({"id": row["id"], "kind": row["kind"], "why": f"no package at {row['package']}"})
            continue
        linked.append(stage_mod(work, package, len(linked)))
        print(f"mod {row['id']}: linked ({row['kind']})", flush=True)
    ids = [m["id"] for m in linked]
    if len(ids) != len(set(ids)):
        sys.exit(f"duplicate mod ids: {ids}")
    cargo_toml, main_rs = game_crate(linked)
    (work / GAME_CRATE / "src").mkdir(parents=True, exist_ok=True)
    (work / GAME_CRATE / "Cargo.toml").write_text(cargo_toml)
    (work / GAME_CRATE / "src/main.rs").write_text(main_rs)
    add_member(work)
    identity = tree_digest(work)
    version = f"native-{SHORT}-m1-{a.tag}-{identity[:12]}"
    summary = {"version": version, "work": str(work), "linked": ids, "skipped": skipped, "patches": list(hashes)}
    (lab / "mods.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(json.dumps(summary), flush=True)
    if a.dry_run:
        return

    env = clean_env()
    env["CARGO_TARGET_DIR"] = a.target_dir
    # horizon-mod-host reads the build id from git; the work tree is a copy, so name it: the base and this tree.
    env["HORIZON_GAME_BUILD_ID"] = f"{REVISION}-m1-{identity[:12]}"
    if a.rustflags:
        env["RUSTFLAGS"] = a.rustflags
    verb = "check" if a.check else "build"
    # Cargo.lock: the new crates are path crates with no new registry dependencies, so `--locked` holds once
    # cargo records them; `--offline` keeps the build from fetching anything.
    cmd = [a.cargo, verb, "--release", "--manifest-path", str(work / "Cargo.toml"), "-p", "horizon-m1-game",
           "--bin", BIN]
    t0 = time.time()
    with open(lab / f"cargo-{verb}.log", "w") as log:
        rc = subprocess.run(cmd, env=env, stdout=log, stderr=subprocess.STDOUT, start_new_session=True).returncode
    print(json.dumps({f"{verb}_rc": rc, "seconds": round(time.time() - t0), "log": str(lab / f"cargo-{verb}.log")}),
          flush=True)
    if rc:
        sys.exit("cargo failed")
    if a.check:
        return
    if not a.base:
        sys.exit("--base is required to install (the launcher version holding f1bb66f's game files)")
    base = DATA / "versions" / a.base
    dest = DATA / "versions" / version
    if dest.exists():
        sys.exit(f"exists: {version}")
    new = dest.with_name(dest.name + ".new")
    shutil.rmtree(new, ignore_errors=True)
    run(["/bin/cp", "-cR", str(base), str(new)])
    shutil.copy2(Path(a.target_dir) / "release" / BIN, new / "horizon-client")
    lay_out_packages(work, linked, new)
    binary = hashlib.sha256((new / "horizon-client").read_bytes()).hexdigest()
    (new / "native-mods.json").write_text(json.dumps({
        "base": a.base, "horizon": SHORT, "profile": "release", "target": "client",
        "build_method": "m1-static-link", "mods": [{k: m[k] for k in ("id", "version", "side")} for m in linked]},
        indent=2) + "\n")
    (new / "source-patches.json").write_text(json.dumps({
        "complete": True, "runtime_verified": False, "version": version, "source_revision": REVISION,
        "source_digest": source_digest, "base_version": a.base, "patches": hashes, "patched_tree_digest": patched_digest,
        "mods": ids, "mods_skipped": skipped, "rustflags": a.rustflags, "binary_sha256": binary,
        "build_seconds": round(time.time() - t0)}, indent=2) + "\n")
    (new / ".installed").touch()
    os.rename(new, dest)
    print(json.dumps({"installed": str(dest), "selected": False}))


if __name__ == "__main__":
    main()
