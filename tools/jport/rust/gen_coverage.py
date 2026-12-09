#!/usr/bin/env python3
"""Builds coverage.json from the `/// @java <kind> <key>...` doc tags in jrt/src and the class!/exc! macros.

    python3 gen_coverage.py          # rewrite coverage.json
    python3 gen_coverage.py --check  # exit 1 if coverage.json is stale

Keys: `owner.name(desc)` for methods, `owner.name:desc` for fields. `{A,B}` in an owner expands to one key each.
"""
import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
SRC = HERE / "jrt" / "src"
OUT = HERE / "coverage.json"
KINDS = {"virtual", "static", "ctor", "field"}
CLASS_RE = re.compile(r'class!\(\s*(\w+)\s*,\s*"([^"]+)"\s*,\s*(None|Some\(&(\w+)\))\s*,\s*&\[([^\]]*)\]\s*\)')
EXC_RE = re.compile(r'^exc!\(\s*(\w+)\s*,\s*"([^"]+)"\s*,\s*(\w+)\s*,\s*(\w+)\s*,\s*(\w+)\s*,\s*(\w+)\s*\);', re.M)
ITEM_RE = re.compile(r"pub\s+(?:const\s+)?(?:fn|const|static)\s+(\w+)")


def expand(key):
    m = re.search(r"\{([^}]*)\}", key)
    if not m:
        return [key]
    return [k for alt in m.group(1).split(",") for k in expand(key[: m.start()] + alt + key[m.end():])]


def module_of(path):
    return "jrt" if path.stem == "mod" else f"jrt::{path.stem}"


def build():
    classes, members, ids = {}, {}, {}
    files = sorted(p for p in SRC.glob("*.rs") if p.stem != "mod")
    texts = {p: p.read_text() for p in files}
    for p, t in texts.items():
        for m in CLASS_RE.finditer(t):
            ids[m.group(1)] = m.group(2)
        for m in EXC_RE.finditer(t):
            ids[m.group(1)] = m.group(2)
    for p, t in texts.items():
        mod = module_of(p)
        for m in CLASS_RE.finditer(t):
            ident, name, sup, supid, ifaces = m.groups()
            classes[name] = {
                "super": ids[supid] if supid else None,
                "interfaces": [ids[i.strip().lstrip("&")] for i in ifaces.split(",") if i.strip()],
                "rust": f"{mod}::{ident}",
                "abstract": sup == "None",
                "interface": sup == "None" and name != "java/lang/Object",
            }
        for m in EXC_RE.finditer(t):
            ident, name, supid, new, newm, newc = m.groups()
            classes[name] = {"super": ids[supid], "interfaces": [], "rust": f"{mod}::{ident}", "abstract": False, "interface": False}
            for fn, desc in ((new, "()V"), (newm, "(Ljava/lang/String;)V"), (newc, "(Ljava/lang/String;Ljava/lang/Throwable;)V")):
                members[f"{name}.<init>{desc}"] = {"rust": f"{mod}::{fn}", "kind": "ctor", "receiver": False}
        lines = t.splitlines()
        tags = []
        for ln in lines:
            s = ln.strip()
            if s.startswith("/// @java "):
                tags.append(s[len("/// @java "):].split())
                continue
            if tags and s.startswith("///"):
                continue
            if tags:
                im = ITEM_RE.match(s)
                if not im:
                    sys.exit(f"{p.name}: @java tag not followed by a pub item: {s!r}")
                for parts in tags:
                    kind = parts[0]
                    if kind not in KINDS:
                        sys.exit(f"{p.name}: unknown kind {kind!r}")
                    for raw in parts[1:]:
                        for key in expand(raw):
                            if key in members:
                                sys.exit(f"{p.name}: duplicate key {key}")
                            members[key] = {"rust": f"{mod}::{im.group(1)}", "kind": kind, "receiver": kind == "virtual"}
                tags = []
    return {"classes": dict(sorted(classes.items())), "members": dict(sorted(members.items()))}


def render(data):
    return json.dumps(data, indent=1, sort_keys=False) + "\n"


if __name__ == "__main__":
    text = render(build())
    if "--check" in sys.argv:
        sys.exit(0 if OUT.exists() and OUT.read_text() == text else 1)
    OUT.write_text(text)
    d = json.loads(text)
    print(f"{len(d['classes'])} classes, {len(d['members'])} members")
