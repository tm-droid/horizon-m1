"""The package writer of `jport convert`: Fabric jar -> flat Horizon native-mod package.

Reads fabric.mod.json, resolves the jar's references against the coverage tables, copies assets/data,
the runtime (`rust/jrt`, `rust/compat`), writes manifest, Cargo.toml, lib.rs (hook forwards), PROVENANCE.md,
and calls the emitter for `src/gen/`. The package passes `jport.py verify` like a port does.
"""
from __future__ import annotations

import glob
import hashlib
import json
import re
import shutil
import zipfile
from pathlib import Path

import jport_analyze
import jport_convert as cv
import jport_port
import jport_verify

HERE = Path(__file__).resolve().parent
JRT_SRC = HERE / "rust" / "jrt" / "src"
COMPAT_SRC = HERE / "rust" / "compat" / "src"
SIGNATURES = HERE / "data" / "trait-signatures.json"
SKIP_FILES = ("fabric.mod.json", "icon.png")
LANG_FIELD = re.compile(r"%(\d+\$)?[\d.]*[df]")  # Language.UNSUPPORTED_FORMAT_PATTERN


class PackageError(cv.ConvertError):
    def __init__(self, msg):
        Exception.__init__(self, msg)
        self.msg = msg


class MissingError(PackageError):
    def __init__(self, missing):
        self.missing = missing
        PackageError.__init__(self, "%d unresolved references:\n%s" % (len(missing), "\n".join("  " + m for m in missing)))


def read_metadata(jar: Path) -> dict:
    with zipfile.ZipFile(jar) as z:
        names = set(z.namelist())
        if "fabric.mod.json" not in names:
            if "quilt.mod.json" in names or "META-INF/neoforge.mods.toml" in names or "META-INF/mods.toml" in names:
                raise PackageError("only Fabric mods are supported yet (quilt/neoforge/forge: not supported yet)")
            raise PackageError("%s has no fabric.mod.json" % Path(jar).name)
        meta = jport_analyze._lenient_json(z.read("fabric.mod.json"))
    env = meta.get("environment", "*")
    side = env if env in ("client", "server") else "both"
    eps = {}
    for kind in ("main", "client"):
        out = []
        for it in jport_analyze._as_list((meta.get("entrypoints") or {}).get(kind)):
            v = it.get("value") if isinstance(it, dict) else str(it)
            if "::" in v:
                raise PackageError("entrypoint %r is a Class::member reference: unsupported" % v)
            out.append(v.replace(".", "/"))
        eps[kind] = out
    return {"id": meta.get("id"), "version": str(meta.get("version") or "0.1.0"),
            "name": meta.get("name") or meta.get("id"), "description": meta.get("description") or "",
            "license": [str(x) for x in jport_analyze._as_list(meta.get("license"))],
            "side": side, "entrypoints": eps}


def load_hooks(coverage_root: Path | str) -> tuple[list[dict], list[str]]:
    hooks, files = [], []
    for p in sorted(glob.glob(str(Path(coverage_root) / "**" / "coverage.json"), recursive=True)):
        data = json.loads(Path(p).read_text())
        files.append(str(Path(p).relative_to(coverage_root)))
        hooks.extend(data.get("hooks") or [])
    return hooks, files


def hook_side(h: dict) -> str:
    if h.get("side") in ("client", "server"):
        return h["side"]
    sig = h["signature"]
    return "client" if "ClientHost" in sig else "server" if "ServerHost" in sig else "both"


def select_hooks(hooks, resolution, side, sigs) -> list[dict]:
    used = {cv.key_str(k) for k, r in resolution.results.items() if not isinstance(r, cv.Missing)}
    out, seen = [], set()
    for h in hooks:
        if h["trigger"] not in used or h["method"] in seen:
            continue
        hs = hook_side(h)
        if hs != "both" and side != "both" and hs != side:
            continue
        want = (sigs.get(h["method"]) or {}).get("signature")
        if want != h["signature"]:
            raise PackageError("hook %s: signature %r does not match trait-signatures.json (%r)"
                                  % (h["method"], h["signature"], want))
        seen.add(h["method"])
        out.append(h)
    return out


def lib_rs(jar_name, meta, hooks, register_sig) -> str:
    body = "\n".join("    %s {\n        %s\n    }" % (h["signature"], h["body"]) for h in hooks)
    reg = ('    %s {\n        compat::runtime::register(r, cx, "%s", r#gen::entrypoints)\n    }'
           % (register_sig, meta["id"]))
    return (f"//! Converted by jport from {jar_name} ({meta['id']} {meta['version']}). Generated: do not edit.\n"
            "use mod_api::*;\n#[allow(dead_code)] // copied whole; a mod uses part of them\nmod jrt;\n#[allow(dead_code)]\nmod compat;\n#[path = \"gen/mod.rs\"]\nmod r#gen;\n\n#[derive(Default)]\nstruct Mod;\n\n"
            "#[mod_api::horizon_mod]\nimpl Hooks for Mod {\n" + reg + ("\n\n" + body if body else "") + "\n}\n")


def _copy_tree(src: Path, dst: Path):
    shutil.copytree(src, dst, ignore=shutil.ignore_patterns("target", "Cargo.*", "__pycache__"))


def check_jar(jar, mc="1.21.11", coverage_root=None, table="auto"):
    """(program, coverage, resolution); raises MissingError."""
    prog = cv.load_program(str(jar), mc, table)
    cov = cv.load_coverage(coverage_root)
    res = cv.resolve(prog, cov)
    miss = sorted({cv.key_str(k) for k, _ in res.missing()})
    if miss:
        raise MissingError(miss)
    return prog, cov, res


def write_package(jar, out_dir, *, mc="1.21.11", emit=None, coverage_root=None, table="auto",
                  jrt_src=None, compat_src=None, signatures=None) -> Path:
    jar, out_dir = Path(jar), Path(out_dir)
    meta = read_metadata(jar)
    side = meta["side"]
    compat_src = Path(compat_src or COMPAT_SRC)
    if not compat_src.is_dir():
        raise PackageError("compat layer missing: %s" % compat_src)
    prog, cov, res = check_jar(jar, mc, coverage_root, table)
    for c in meta["entrypoints"]["main"] + meta["entrypoints"]["client"]:
        if c not in prog.classes:
            raise PackageError("entrypoint class %s is not in the jar" % c.replace("/", "."))
    sigs = json.loads(Path(signatures or SIGNATURES).read_text())
    hooks_all, cov_files = load_hooks(coverage_root or HERE / "rust")
    hooks = select_hooks(hooks_all, res, side, sigs)
    entrypoints = [(c, "onInitialize") for c in meta["entrypoints"]["main"]]
    if side != "server":
        entrypoints += [(c, "onInitializeClient") for c in meta["entrypoints"]["client"]]
    if emit is None:
        import jport_emit
        emit = jport_emit.emit_program

    mid = jport_port.rust_id(meta["id"])
    if out_dir.exists():
        if not (out_dir / "horizon-mod.toml").exists() and any(out_dir.iterdir()):
            raise PackageError("%s exists and is not a converted package" % out_dir)
        shutil.rmtree(out_dir)
    (out_dir / "src").mkdir(parents=True)
    plan = {"id": meta["id"], "name": meta["name"], "version": meta["version"], "description": meta["description"]}
    (out_dir / "horizon-mod.toml").write_text(
        jport_port.manifest(plan, mid, [{"side": side}] if side != "both" else []))
    (out_dir / "Cargo.toml").write_text(
        f'[package]\nname = "mod-{mid.replace("_", "-")}"\nversion = "{meta["version"]}"\nedition = "2024"\n\n'
        f"[dependencies]\n# Fetched into .horizon/sdk/ by `cargo horizon-mod`; the launcher builds against its own copy.\n"
        f"{jport_verify.API_DEP}\n")
    (out_dir / ".gitignore").write_text("/target\n/.horizon\n")
    (out_dir / "data").mkdir()
    with zipfile.ZipFile(jar) as z:
        for n in z.namelist():
            if n.endswith("/") or not (n.startswith("assets/") or n.startswith("data/")) or n in SKIP_FILES:
                continue
            if n.endswith((".class", ".mixins.json", ".accesswidener")):
                continue
            to = out_dir / n
            to.parent.mkdir(parents=True, exist_ok=True)
            data = z.read(n)
            if re.fullmatch(r"assets/[^/]+/lang/[^/]+\.json", n):
                # Vanilla's Language.loadFromJson rewrites %d/%f fields to %s as it loads; Horizon's loader
                # does not yet, so do it here (keys never hold such fields).
                data = LANG_FIELD.sub(r"%\1s", data.decode("utf-8")).encode("utf-8")
            to.write_bytes(data)
    _copy_tree(Path(jrt_src or JRT_SRC), out_dir / "src" / "jrt")
    _copy_tree(compat_src, out_dir / "src" / "compat")
    (out_dir / "src" / "lib.rs").write_text(lib_rs(jar.name, meta, hooks, sigs["register"]["signature"]))
    emit(prog, cov, out_dir / "src" / "gen", entrypoints)
    sha = hashlib.sha256(jar.read_bytes()).hexdigest()
    lic = ", ".join(meta["license"]) or "not stated"
    (out_dir / "PROVENANCE.md").write_text(
        f"# Provenance\n\n- Source jar: `{jar.name}`\n- sha256: `{sha}`\n- Mod: {meta['id']} {meta['version']}\n"
        f"- Licence of the original: {lic}\n- Converted by jport (deterministic, no AI). Local only unless the "
        f"licence allows redistribution.\n- Coverage tables used: "
        + (", ".join(f"`{f}`" for f in cov_files) or "none") + "\n")
    return out_dir
