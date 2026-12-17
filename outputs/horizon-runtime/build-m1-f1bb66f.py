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
    native = m["native"]
    return {"id": m["id"], "version": m["version"], "side": side,
            "mixin": native.get("mixin", []), "module": native.get("module", [])}


def stage_mod(work, package, index):
    """Copy a native mod package into the workspace as `m1-mods/<id>` and point it at the workspace SDK."""
    man = manifest_of(package)
    dst = work / MODS_DIR / man["id"]
    shutil.copytree(package, dst, ignore=shutil.ignore_patterns("target", ".horizon", ".git", ".DS_Store"))
    cargo = dst / "Cargo.toml"
    text = cargo.read_text()
    man["source_package"] = tomllib.loads(text)["package"]["name"]
    man["lib"] = man["source_package"].replace("-", "_")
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


def link_mod_deps(work, mods):
    """A linked mod may depend on another linked mod by path (`../<id>`, as the packages sit side by side in
    mods/native/ and in m1-mods/); its package was renamed by stage_mod, so rename it in the dependents too."""
    renamed = {m["source_package"]: m["package"] for m in mods}
    for m in mods:
        cargo = work / MODS_DIR / m["id"] / "Cargo.toml"
        text = cargo.read_text()
        new = re.sub(r'package\s*=\s*"([^"]+)"', lambda g: f'package = "{renamed.get(g.group(1), g.group(1))}"', text)
        if new != text:
            cargo.write_text(new)


# Registry mods name `Game::method`; f1bb66f declares `impl Game<'_>`, which horizon-mixins indexes as
# `Game<'_>` and matches exactly.
LIFETIME_TYPES = ("Game",)
CLIMBING_PATH = re.compile(r'^#\[path = "([^"]*\.\./[^"]*)"\]\s*\n((?:pub(?:\([^)]*\))? )?mod (\w+);)', re.M)


def relocate_climbing_paths(root):
    """horizon-mixins refuses `#[path]` with `..`; f1bb66f has a few on unconditional modules
    (mobs/creatures -> ../../creatures/*.rs). In the tool's input copy only, give each such module its
    file under its own name. Returns {relocated copy: original} and the files whose `#[path]` was dropped."""
    moved, edited = {}, set()
    src = root / "crates/horizon-client/src"
    for path in sorted(src.rglob("*.rs")):
        text = path.read_text()
        if "#[path" not in text or ".." not in text:
            continue

        def repl(m):
            prev = text[:m.start()].rstrip("\n").rsplit("\n", 1)[-1].strip()
            if prev.startswith("#[cfg"):
                return m.group(0)
            base = path.parent if path.name in ("mod.rs", "lib.rs", "main.rs") else path.with_suffix("")
            target = Path(os.path.normpath(base / m.group(1)))
            if not target.is_file():
                return m.group(0)
            dest = base / f"{m.group(3)}.rs"
            if dest.exists() or (base / m.group(3) / "mod.rs").exists():
                sys.exit(f"mixins: cannot relocate {target}: {dest} exists")
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(target, dest)
            moved[dest.relative_to(root).as_posix()] = target.relative_to(root).as_posix()
            return m.group(2)

        new = CLIMBING_PATH.sub(repl, text)
        if new != text:
            path.write_text(new)
            edited.add(path.relative_to(root).as_posix())
    return moved, edited


def tool_bundle(work, man, dest):
    """horizon-mixins' input for one staged mod: its source files and `horizon-mixin.toml`, made from its
    `[[native.mixin]]` / `[[native.module]]` rows the way the launcher's `tool_manifest` makes it."""
    src = work / MODS_DIR / man["id"]
    shutil.copytree(src / "src", dest / "src")
    rows = []
    for row in man["mixin"]:
        row = dict(row)
        for t in LIFETIME_TYPES:
            row["target"] = row["target"].replace(f"::{t}::", f"::{t}<'_>::")
        rows.append(row)

    def value(v):
        if isinstance(v, bool):
            return "true" if v else "false"
        if isinstance(v, (int, float)):
            return str(v)
        if isinstance(v, list):
            return "[" + ", ".join(value(x) for x in v) + "]"
        if isinstance(v, dict):
            return "{" + ", ".join(f"{k} = {value(x)}" for k, x in v.items()) + "}"
        return json.dumps(v)

    out = [f'[mod]\nid = {json.dumps(man["id"])}\nversion = {json.dumps(man["version"])}\n',
           f'[compatibility]\nhorizon_revision = "{REVISION}"\n']
    for name, table in (("module", man["module"]), ("injection", rows)):
        for row in table:
            out.append(f"[[{name}]]\n" + "".join(f"{k} = {value(v)}\n" for k, v in row.items()))
    (dest / "horizon-mixin.toml").write_text("\n".join(out))


# The launcher's source step before horizon-mixins reads a game copy: write the generated module
# lists into it. Compiled against the work tree's own horizon-mod-api-gen. Never run on a pristine tree.
MATERIALIZE_MAIN = """\
fn main() {
    let root = std::env::args_os().nth(1).expect("usage: m1-materialize DIR");
    if let Err(why) = horizon_mod_api_gen::materialize_game_modules(std::path::Path::new(&root)) {
        eprintln!("{why}");
        std::process::exit(1);
    }
}
"""


def apply_mixins(work, lab, mods, tool, cargo, env):
    """Apply the mods' source mixins and support modules to the patched game, as the launcher's
    compile route does: materialize the generated module lists in a copy, run `horizon-mixins apply`,
    then bring each changed file back. The mod crate becomes a dependency of horizon-client, where its
    modules now live."""
    if not tool or not Path(tool).is_file():
        sys.exit(f"mods {[m['id'] for m in mods]} have source mixins; pass --mixins-tool (horizon-mixins "
                 "e59da909 with tools/mixins/narrow-reference-rule.patch)")
    inp, bundles, out = lab / "mixins-in", lab / "mixins-mods", lab / "mixins-out"
    for d in (inp, bundles, out):
        shutil.rmtree(d, ignore_errors=True)
    # The tool refuses symlinks: copy their targets instead.
    shutil.copytree(work, inp, symlinks=False, ignore=shutil.ignore_patterns(".git", "target", ".DS_Store"))
    (inp / ".horizon-revision").write_text(REVISION)
    helper = lab / "m1-materialize"
    (helper / "src").mkdir(parents=True, exist_ok=True)
    (helper / "src/main.rs").write_text(MATERIALIZE_MAIN)
    (helper / "Cargo.toml").write_text(
        '[package]\nname = "m1-materialize"\nversion = "0.0.0"\nedition = "2024"\npublish = false\n'
        f'[dependencies]\nhorizon-mod-api-gen = {{ path = {json.dumps(str(work / "crates/horizon-mod-api-gen"))} }}\n'
        "[workspace]\n")
    shutil.copy2(work / "Cargo.lock", helper / "Cargo.lock")
    for name in ("rust-toolchain.toml", "rust-toolchain"):
        if (work / name).exists():
            shutil.copy2(work / name, helper / name)
    with open(lab / "materialize.log", "w") as log:
        rc = subprocess.run([cargo, "run", "--quiet", "--release", "--offline", "--manifest-path",
                             str(helper / "Cargo.toml"), "--", str(inp)], env=env, stdout=log,
                            stderr=subprocess.STDOUT).returncode
    if rc:
        sys.exit(f"materializing the game's module lists failed: {(lab / 'materialize.log').read_text()[-1500:]}")
    moved, edited = relocate_climbing_paths(inp)
    for man in mods:
        tool_bundle(work, man, bundles / man["id"])
    with open(lab / "mixins.log", "w") as log:
        rc = subprocess.run([tool, "apply", "--workspace", str(inp), "--mods", str(bundles), "--out", str(out)],
                            env=env, stdout=log, stderr=subprocess.STDOUT).returncode
    if rc:
        sys.exit(f"horizon-mixins apply failed: {(lab / 'mixins.log').read_text()[-1500:]}")
    changed = []
    for p in sorted(out.rglob("*")):
        if not p.is_file():
            continue
        rel = p.relative_to(out).as_posix()
        if "/" not in rel or rel.startswith(("target/", ".horizon-mixins")):
            continue  # the stage's own records (.horizon-mixins-stage.json, native-post-build.json)
        before = inp / rel
        if before.is_file() and before.read_bytes() == p.read_bytes():
            continue
        if rel in edited:
            sys.exit(f"mixins changed {rel}, whose #[path] modules were relocated for the tool; not supported")
        dest = work / moved.get(rel, rel)
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(p, dest)
        changed.append(moved.get(rel, rel))
    client = work / "crates/horizon-client/Cargo.toml"
    text = client.read_text()
    for man in mods:
        if not man["module"]:
            continue
        line = (f'{man["lib"]} = {{ package = "{man["package"]}", path = "../../{MODS_DIR}/{man["id"]}" }}\n')
        text, n = re.subn(r"(?m)^\[dependencies\]\n", "[dependencies]\n" + line.replace("\\", "\\\\"), text, count=1)
        if n != 1:
            sys.exit("horizon-client/Cargo.toml has no [dependencies] table")
    client.write_text(text)
    print(json.dumps({"mixins": [m["id"] for m in mods], "changed": changed}), flush=True)
    return changed


VIS = r"(?:pub(?:\([^)]*\))?\s+)?"


def open_private_items(work, lab, cargo_cmd, env):
    """Mod modules placed in the game read a few items the game keeps private: upstream's mod build reaches
    them through its widened prebuilt game. Widen only those, as the compiler names them (E0603 private
    item, E0616 private field), so the rest of the game's code is compiled as M1 always was."""
    opened = []
    for attempt in range(6):
        r = subprocess.run(cargo_cmd + ["--message-format=json"], env=env, capture_output=True, text=True)
        edits, other = {}, []
        for line in r.stdout.splitlines():
            try:
                m = json.loads(line)
            except ValueError:
                continue
            d = m.get("message") if m.get("reason") == "compiler-message" else None
            if not d or d["level"] != "error":
                continue
            code = (d.get("code") or {}).get("code")
            t = re.match(r"type `([\w:]+)` is private$", d["message"])
            if code is None and t:
                name = t.group(1).rsplit("::", 1)[-1]
                found = []
                for src in (work / "crates").glob("*/src/**/*.rs"):
                    text = src.read_text()
                    for im in re.finditer(rf"(?m)^[ \t]*{VIS}(?:struct|enum|type|union) {name}\b", text):
                        found.append((src, text.count("\n", 0, im.start() + 1) + 1))
                if len(found) != 1:
                    sys.exit(f"cannot open type {name}: {len(found)} definitions")
                edits.setdefault(found[0][0], set()).add(("item", found[0][1]))
            elif code == "E0603":
                spans = [sp for c in d["children"] if "is defined here" in c["message"] for sp in c["spans"]]
                if len(spans) != 1:
                    sys.exit(f"cannot open {d['message']}: no single definition")
                edits.setdefault(work / spans[0]["file_name"], set()).add(("item", spans[0]["line_start"]))
            elif code in ("E0616", "E0451"):
                f = re.match(r"fields? (.*) of struct `([\w:]+)` (?:is|are) private", d["message"])
                if not f:
                    sys.exit(f"cannot open {d['message']}")
                name = f.group(2).rsplit("::", 1)[-1]
                for field in re.findall(r"`(\w+)`", f.group(1)):
                    found = []
                    for src in (work / "crates").glob("*/src/**/*.rs"):
                        text = src.read_text()
                        for sm in re.finditer(rf"(?m)^[ \t]*{VIS}struct {name}\b[^{{;]*\{{", text):
                            depth, i = 1, sm.end()
                            while depth and i < len(text):
                                depth += {"{": 1, "}": -1}.get(text[i], 0)
                                i += 1
                            body = text[sm.end():i]
                            fm = re.search(rf"(?m)^[ \t]*{VIS}{field}\s*:", body)
                            if fm:
                                found.append((src, text.count("\n", 0, sm.end() + fm.start() + 1) + 1))
                    if len(found) != 1:
                        sys.exit(f"cannot open field {field} of {name}: {len(found)} definitions")
                    edits.setdefault(found[0][0], set()).add(("field", found[0][1]))
            else:
                other.append(d["rendered"])  # often a knock-on of a private item: judged once none is left
        if not edits and other:
            sys.exit(f"mod modules do not compile: {other[0][:1500]}")
        if not edits:
            if r.returncode:
                sys.exit(f"cargo check failed before the mod build: {r.stderr[-1500:]}")
            (lab / "opened-items.json").write_text(json.dumps(opened, indent=1) + "\n")
            return opened
        for path, lines in edits.items():
            text = path.read_text().split("\n")
            for _, n in sorted(lines):
                old = text[n - 1]
                new = re.sub(rf"^(\s*){VIS}", r"\1pub ", old, count=1)
                if new == old:
                    sys.exit(f"cannot open {path}:{n}: {old.strip()}")
                text[n - 1] = new
                opened.append(f"{path.relative_to(work).as_posix()}:{n}: {new.strip()}")
            path.write_text("\n".join(text))
    sys.exit(f"private items still unresolved after 6 passes: {opened}")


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
    """`horizon-native-mods/<id>/`: each linked mod's manifest, assets and icon, as Runtime::load reads them,
    and the content manifests of the server mods it stands for (`mod-content/`, read when joining a Fabric
    server: modded_servers::fabric_registry::installed_manifests)."""
    root = dest / "horizon-native-mods"
    shutil.rmtree(root, ignore_errors=True)
    for m in mods:
        src = work / MODS_DIR / m["id"]
        out = root / m["id"]
        out.mkdir(parents=True)
        for name in ("horizon-mod.toml", "icon.png"):
            if (src / name).exists():
                shutil.copy2(src / name, out / name)
        for sub in ("assets", "data", "mod-content"):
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
    ap.add_argument("--mixins-tool", default=os.environ.get("HORIZON_MIXINS"),
                    help="horizon-mixins binary (e59da909 + narrow-reference-rule.patch), for mods with source mixins")
    ap.add_argument("--ignore-rust-version", action="store_true",
                    help="pass --ignore-rust-version to cargo (a cloud check on an older rustc than the Mac's 1.99.1)")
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
    link_mod_deps(work, linked)
    ids = [m["id"] for m in linked]
    if len(ids) != len(set(ids)):
        sys.exit(f"duplicate mod ids: {ids}")
    mixed = [m for m in linked if m["mixin"] or m["module"]]
    mixin_files = []
    if mixed:
        menv = clean_env()
        menv["CARGO_TARGET_DIR"] = a.target_dir
        mixin_files = apply_mixins(work, lab, mixed, a.mixins_tool, a.cargo, menv)
    cargo_toml, main_rs = game_crate(linked)
    (work / GAME_CRATE / "src").mkdir(parents=True, exist_ok=True)
    (work / GAME_CRATE / "Cargo.toml").write_text(cargo_toml)
    (work / GAME_CRATE / "src/main.rs").write_text(main_rs)
    add_member(work)
    identity = tree_digest(work)
    version = f"native-{SHORT}-m1-{a.tag}-{identity[:12]}"
    summary = {"version": version, "work": str(work), "linked": ids, "skipped": skipped, "patches": list(hashes),
               "mixin_files": mixin_files}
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
           "--bin", BIN] + (["--ignore-rust-version"] if a.ignore_rust_version else [])
    opened = []
    if mixed:
        check = [a.cargo, "check", "--release", "--manifest-path", str(work / "Cargo.toml"), "-p", "horizon-client"]
        opened = open_private_items(work, lab, check + (["--ignore-rust-version"] if a.ignore_rust_version else []),
                                    env)
        print(json.dumps({"opened": opened}), flush=True)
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
