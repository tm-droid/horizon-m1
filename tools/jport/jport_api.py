"""The exact trait-mod API: every hook method of `Hooks` and the Part traits (`BlockPart`, `ItemPart`...), read from
the `mod_api_generated.rs` that horizon-mod-api-gen writes into the OUT_DIR of horizon-mod-vocab when it builds.

  python3 tools/jport/jport_api.py [--generated <mod_api_generated.rs>] [--out data/trait-signatures.json]

Without `--generated` it takes the newest one under the launcher's native build folders.
"""
from __future__ import annotations

import argparse
import glob
import json
import os
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT = HERE / "data" / "trait-signatures.json"
NATIVE = Path.home() / "Library/Application Support/horizon-launcher/native"

HOOK_TRAITS = ("Hooks", "BlockPart", "BlockEntityPart", "ItemPart", "MenuPart", "FluidPart", "EntityPart")
TRAIT = re.compile(r"^pub trait (\w+)\b")
METHOD = re.compile(r"^\s*fn (\w+)\((&self[^)]*)\)\s*(?:->\s*(.+?))?\s*\{")
EVENT = re.compile(r"&mut (\w+Event)\b")


def find_generated(name: str = "mod_api_generated.rs") -> Path | None:
    hits = []
    for pat in ("*/*/*/build/horizon-mod-vocab-*/out/", "*/*/build/horizon-mod-vocab-*/out/"):
        hits += glob.glob(str(NATIVE / pat / name))
    return Path(max(hits, key=os.path.getmtime)) if hits else None


def norm_ty(s: str) -> str:
    """rustc-token spacing (`Option < mod_api :: Zoom >`) back to source style (`Option<mod_api::Zoom>`)."""
    s = " ".join(s.split())
    s = re.sub(r"\s*(::|<|>)\s*", r"\1", s)
    s = re.sub(r"\s+([,;)\]])", r"\1", s)
    s = re.sub(r"&\s+'", "&'", s)
    return re.sub(r"&\s+", "&", s).replace("->", " -> ").replace("  ", " ").strip()


def parse(text: str) -> dict:
    out, trait = {}, None
    for line in text.splitlines():
        t = TRAIT.match(line)
        if t:
            trait = t.group(1) if t.group(1) in HOOK_TRAITS else None
            continue
        if line.startswith("}"):
            trait = None
            continue
        m = trait and METHOD.match(line)
        if m and not m.group(1).startswith("inject_"):
            name, params, ret = m.group(1), m.group(2), norm_ty(m.group(3) or "")
            ev = EVENT.search(params)
            out[name] = {"trait": trait, "event": ev.group(1) if ev else "",
                         "signature": f"fn {name}({params})" + (f" -> {ret}" if ret else "")}
    return out


def load() -> dict:
    return json.loads(OUT.read_text()) if OUT.exists() else {}


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--generated")
    ap.add_argument("--out", default=str(OUT))
    a = ap.parse_args()
    gen = Path(a.generated) if a.generated else find_generated()
    if not gen or not gen.exists():
        print("no mod_api_generated.rs found: build horizon-mod-api once, or pass --generated")
        return 1
    sigs = parse(gen.read_text())
    Path(a.out).write_text(json.dumps(sigs, indent=1, sort_keys=True))
    print(f"{len(sigs)} trait methods from {gen} -> {a.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
