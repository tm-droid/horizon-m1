#!/usr/bin/env python3
"""jport: port Java (Fabric / Quilt / NeoForge / Forge) mods to Horizon trait mods.

  jport.py plan   <jar|folder> [--out DIR]     analyse jars, write <id>.plan.json + report.md
  jport.py port   <jar> [--out DIR] [--agent] [--source DIR] [--model sonnet] [--max-turns N]
                                             scaffold a trait mod + agent brief; --agent runs Claude Code
  jport.py verify <port folder> [--cargo-check | --test] [--json]
                                             static checks of a port (and optionally `cargo check`)

Nothing here decompiles a mod. The analyser reads names, metadata and annotations only, and a
port follows the mod's source only when its licence allows that (docs/jport.md).
"""
from __future__ import annotations

import argparse
import json
import os
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import jport_analyze  # noqa: E402
import jport_plan  # noqa: E402

DEFAULT_OUT = Path.cwd() / "jport-out.nosync"  # .nosync: iCloud leaves it alone
# Intermediary names are stable across versions; the newest table found serves older jars too.
MAPPINGS_MC = os.environ.get("JPORT_MAPPINGS_MC", "1.21.11")


def load_catalog() -> dict:
    """Hook name -> its entry in data/hooks.json (catalog and fragment hooks), with the exact
    trait method from data/trait-signatures.json (jport_api.py) as `trait_signature`."""
    import jport_api
    p = HERE / "data" / "hooks.json"
    if not p.exists():
        return {}
    data = json.loads(p.read_text())
    hooks = data.get("hooks", []) + data.get("fragment_hooks", []) if isinstance(data, dict) else data
    sigs = jport_api.load()
    out = {}
    for h in hooks:
        api = h.get("api") or {}
        s = sigs.get(api.get("method") or h["name"])
        if s:
            h = dict(h, trait_signature=s["signature"], trait=s["trait"])
        out.setdefault(h["name"], h)
    return out


def analyze(jar: Path) -> dict:
    """A jar's analysis, with the mod jars nested in it merged in (multi-loader containers such as
    LambDynamicLights keep their code there) and intermediary names remapped to Mojang's."""
    import tempfile
    import zipfile
    import jport_mappings
    a = jport_analyze.analyze_jar(str(jar))
    nested = []
    with zipfile.ZipFile(jar) as z, tempfile.TemporaryDirectory() as tmp:
        for n in a.get("nested_jars", []):
            name = n if isinstance(n, str) else n.get("path", "")
            if not name.endswith(".jar"):
                continue
            p = Path(tmp) / Path(name).name
            p.write_bytes(z.read(name))
            try:
                sub = jport_analyze.analyze_jar(str(p))
            except Exception:
                continue
            if sub.get("mixins") or sub.get("fabric_api") or sub.get("neoforge_events"):
                nested.append(sub)
    if nested:
        # One loader's jar: the outer jar's loader, else Fabric, else the first.
        pick = [s for s in nested if s.get("loader") == a.get("loader")] or \
               [s for s in nested if s.get("loader") == "fabric"] or nested[:1]
        for s in pick[:1]:
            for k in ("mixins", "fabric_api", "fabric_api_members", "neoforge_events", "libraries", "minecraft_refs"):
                a[k] = list(a.get(k) or []) + [x for x in s.get(k) or [] if x not in (a.get(k) or [])]
            for k, v in (s.get("features") or {}).items():
                if v and not a["features"].get(k):
                    a["features"][k] = v
            a["names"] = s.get("names") or a.get("names")
            a["loader"] = s.get("loader") or a.get("loader")
            a.setdefault("warnings", []).append(f"merged nested mod jar ({s.get('jar')})")
    if a.get("names") == "intermediary":
        table = jport_mappings.load(MAPPINGS_MC)
        if table:
            jport_mappings.remap_analysis(a, table)
        else:
            a.setdefault("warnings", []).append(f"no intermediary {MAPPINGS_MC} + Mojang client.txt found: names stay intermediary")
    return a


def jars_in(path: Path) -> list[Path]:
    return sorted(path.glob("*.jar")) if path.is_dir() else [path]


def cmd_plan(args) -> int:
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    maps, catalog = jport_plan.load_maps(), load_catalog()
    plans = []
    for jar in jars_in(Path(args.path)):
        try:
            a = analyze(jar)
        except Exception as e:  # a broken jar must not stop a folder
            print(f"skip {jar.name}: {e}", file=sys.stderr)
            continue
        p = jport_plan.plan(a, maps, catalog)
        p["jar"] = str(jar)
        plans.append(p)
        (out / f"{p['id']}.analysis.json").write_text(json.dumps(a, indent=1))
        (out / f"{p['id']}.plan.json").write_text(json.dumps(p, indent=1))
        print(f"{p['status']:<12} {p['score']:.2f}  {p['id']}")
    (out / "report.md").write_text(jport_plan.report_md(plans))
    print(f"report: {out / 'report.md'}")
    return 0


def cmd_port(args) -> int:
    import jport_port
    return jport_port.run(args, load_catalog())


def cmd_verify(args) -> int:
    import jport_verify
    res = jport_verify.verify(Path(args.port), load_catalog(), cargo_check=args.cargo_check,
                                 cargo_test=args.test)
    print(json.dumps(res, indent=1) if args.json else jport_verify.format_result(res))
    return 0 if res["ok"] else 1


def cmd_convert(args) -> int:
    import jport_convert
    import jport_package
    jar = Path(args.jar)
    try:
        if args.check:
            jport_package.check_jar(jar, args.mc)
            print(f"{jar.name}: OK")
            return 0
        meta = jport_package.read_metadata(jar)
        out = Path(args.out) if args.out else DEFAULT_OUT / "converted" / meta["id"]
        print(jport_package.write_package(jar, out, mc=args.mc))
        return 0
    except jport_convert.ConvertError as e:
        print(f"{jar.name}: {e}", file=sys.stderr)
        return 1


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(prog="jport", description=__doc__.split("\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("plan")
    p.add_argument("path")
    p.add_argument("--out", default=str(DEFAULT_OUT / "plans"))
    p.set_defaults(fn=cmd_plan)
    p = sub.add_parser("port")
    p.add_argument("jar")
    p.add_argument("--out", default=str(DEFAULT_OUT / "ports"))
    p.add_argument("--agent", action="store_true", help="run Claude Code headless on the brief")
    p.add_argument("--source", help="the mod's source checkout (used only when its licence allows)")
    p.add_argument("--model", default="sonnet")
    p.add_argument("--max-turns", type=int, default=60)
    p.add_argument("--force", action="store_true", help="overwrite an existing port folder")
    p.set_defaults(fn=cmd_port)
    p = sub.add_parser("verify")
    p.add_argument("port")
    p.add_argument("--test", action="store_true", help="cargo test the port (needs its behaviour tests)")
    p.add_argument("--cargo-check", action="store_true")
    p.add_argument("--json", action="store_true")
    p.set_defaults(fn=cmd_verify)
    p = sub.add_parser("convert")
    p.add_argument("jar")
    p.add_argument("--out")
    p.add_argument("--mc", default="1.21.11")
    p.add_argument("--check", action="store_true", help="only resolve and list missing references")
    p.set_defaults(fn=cmd_convert)
    args = ap.parse_args(argv)
    return args.fn(args)


if __name__ == "__main__":
    sys.exit(main())
