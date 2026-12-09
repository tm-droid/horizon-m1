#!/usr/bin/env python3
"""Builds compat/coverage.json from `/// @java` and `/// @javaclass` tags in compat/src."""
import json, re, sys
from pathlib import Path
HERE = Path(__file__).resolve().parent
SRC = HERE / "src"
OUT = HERE / "coverage.json"
HOOKS = [{"trigger": "net/fabricmc/fabric/api/client/item/v1/ItemTooltipCallback.EVENT:Lnet/fabricmc/fabric/api/event/Event;", "method": "item_tooltip",
          "signature": "fn item_tooltip(&self, host: &dyn ClientHost, event: &mut ItemTooltipEvent<'_>)", "body": "compat::fabric::item_tooltip::dispatch(host, event)"}]
def mod_of(p):
    rel = p.relative_to(SRC).with_suffix("")
    parts = [x for x in rel.parts if x != "mod"]
    return "::".join(["compat"] + parts)
def build():
    classes, members = {}, {}
    for p in sorted(SRC.rglob("*.rs")):
        mod, tags, t = mod_of(p), [], p.read_text()
        for ln in t.splitlines():
            s = ln.strip()
            if s.startswith("/// @javaclass "):
                name, sup, ifs, kind = s.split()[2:6]
                nxt = None
                tags.append(("c", name, sup, ifs, kind)); continue
            if s.startswith("/// @java "):
                tags.append(("m", s.split()[2:])); continue
            if tags and s.startswith("///"): continue
            if tags:
                m = re.match(r"pub\s+(?:const\s+)?(?:fn|static)\s+(\w+)", s)
                if not m: sys.exit(f"{p.name}: tag not followed by pub item: {s!r}")
                for tg in tags:
                    if tg[0] == "c":
                        _, name, sup, ifs, kind = tg
                        classes[name] = {"super": None if sup == "-" else sup, "interfaces": [] if ifs == "-" else ifs.split(","),
                                         "rust": f"{mod}::{m.group(1)}", "abstract": kind == "interface", "interface": kind == "interface"}
                    else:
                        k, *keys = tg[1]
                        for key in keys:
                            members[key] = {"rust": f"{mod}::{m.group(1)}", "kind": k, "receiver": k == "virtual"}
                tags = []
    return {"classes": dict(sorted(classes.items())), "members": dict(sorted(members.items())), "hooks": HOOKS}
def render(d): return json.dumps(d, indent=1) + "\n"
if __name__ == "__main__":
    text = render(build())
    if "--check" in sys.argv: sys.exit(0 if OUT.exists() and OUT.read_text() == text else 1)
    OUT.write_text(text); d = json.loads(text); print(len(d["classes"]), "classes", len(d["members"]), "members")
