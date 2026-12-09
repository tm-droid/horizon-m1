"""Intermediary -> Mojang names, so a Fabric jar for an obfuscated Minecraft (1.21.11 and older)
reads like a 26.x one: `net.minecraft.class_10124#method_1234` -> `net.minecraft.world.item.X#finishSound`.

Built from two files a Fabric install already has: Fabric's `intermediary-<mc>.jar`
(`mappings/mappings.tiny`, official -> intermediary) and Mojang's `client.txt` mappings for that
version (ProGuard format, Mojang -> official). Both are found under the given roots. The joined
table is cached in ~/Library/Caches/jport (never in the repo: it is derived from Mojang's file).
"""
from __future__ import annotations

import glob
import json
import os
import re
import zipfile
from pathlib import Path

CACHE = Path.home() / "Library/Caches/jport"
ROOTS = [os.path.expanduser(p) for p in (*filter(None, os.environ.get("JPORT_MC_ROOTS", "").split(os.pathsep)),
    "~/Library/Application Support/minecraft", "~/.minecraft",
    "~/Library/Application Support/horizon-launcher/linked-minecraft")]


def _find(mc: str, roots=None) -> tuple[Path | None, Path | None]:
    inter = client = None
    for root in roots or ROOTS:
        for r in glob.glob(root):
            inter = inter or next(iter(glob.glob(f"{r}/libraries/net/fabricmc/intermediary/{mc}/intermediary-{mc}*.jar")), None)
            client = client or next(iter(glob.glob(f"{r}/versions/*{mc}*/client.txt")
                                         + glob.glob(f"{r}/versions/{mc}/{mc}-client.txt")), None)
    return (Path(inter) if inter else None, Path(client) if client else None)


def _tiny(jar: Path) -> tuple[dict, list, list]:
    """official class -> intermediary class (slash form), field rows, method rows.
    Rows are (official owner, official name, official desc, intermediary name). Reads tiny v1 and v2."""
    cls, fields, meths = {}, [], []
    with zipfile.ZipFile(jar) as z:
        lines = z.read("mappings/mappings.tiny").decode().splitlines()
    v2 = lines[0].split("\t")[0] == "tiny"
    owner = None
    for ln in lines[1:]:
        p = ln.split("\t")
        if v2:
            if p[0] == "c":
                owner = p[1]
                cls[p[1]] = p[2]
            elif len(p) > 4 and p[1] in ("f", "m"):
                (fields if p[1] == "f" else meths).append((owner, p[3], p[2], p[4]))
        elif p[0] == "CLASS":
            cls[p[1]] = p[2]
        elif p[0] in ("FIELD", "METHOD") and len(p) > 4:
            (fields if p[0] == "FIELD" else meths).append((p[1], p[3], p[2], p[4]))
    return cls, fields, meths


_PRIMS = {"byte": "B", "char": "C", "double": "D", "float": "F", "int": "I", "long": "J",
          "short": "S", "boolean": "Z", "void": "V"}
_FLINE = re.compile(r"^\s+([\w.$\[\]]+) ([\w$<>]+) -> ([\w$<>]+)$")
_MLINE = re.compile(r"^\s+(?:\d+:\d+:)?([\w.$\[\]]+) ([\w$<>]+)\((.*)\)(?::\d+:\d+)? -> ([\w$<>]+)$")


def _proguard(txt: Path) -> tuple[dict, list, list]:
    """Mojang class -> official class (slash form); field rows and method rows as
    (official owner, official name, official desc, Mojang name). Descriptors use official class names."""
    m2o = {}
    raw_f, raw_m = [], []
    cur = None
    for ln in txt.read_text().splitlines():
        if ln.startswith("#"):
            continue
        if not ln.startswith(" "):
            m = re.match(r"^([\w.$]+) -> ([\w.$]+):$", ln)
            if m:
                cur = m.group(2).replace(".", "/")
                m2o[m.group(1)] = cur
            continue
        if not cur:
            continue
        m = _MLINE.match(ln)
        if m:
            raw_m.append((cur, m.group(4), m.group(1), m.group(3), m.group(2)))
            continue
        m = _FLINE.match(ln)
        if m:
            raw_f.append((cur, m.group(3), m.group(1), None, m.group(2)))

    def desc(t):
        dims = 0
        while t.endswith("[]"):
            t, dims = t[:-2], dims + 1
        base = _PRIMS.get(t) or "L" + m2o.get(t, t).replace(".", "/") + ";"
        return "[" * dims + base

    fields = [(o, obf, desc(t), moj) for o, obf, t, _p, moj in raw_f]
    meths = [(o, obf, "(" + "".join(desc(a) for a in p.split(",") if a) + ")" + desc(t), moj)
             for o, obf, t, p, moj in raw_m]
    return m2o, fields, meths


CACHE_VERSION = 2


def _finish(table: dict) -> dict:
    """Derive in-memory lookups: legacy per-name maps ("methods", "fields": intermediary name -> Mojang
    name, most common choice) and the no-owner fallback index."""
    from collections import Counter
    byname: dict[str, Counter] = {}
    nodesc: dict[str, str] = {}
    for kind in ("methods", "fields"):
        c: dict[str, Counter] = {}
        for key, moj in table[kind + "_exact"].items():
            _owner, rest = key.split(".", 1)
            nm = re.match(r"[\w$<>]+", rest).group(0)
            c.setdefault(nm, Counter())[moj] += 1
            nodesc.setdefault(kind + ":" + rest, moj)
        table[kind] = {n: cnt.most_common(1)[0][0] for n, cnt in c.items()}
    table["_fallback"] = nodesc
    table["_cslash"] = {k.replace(".", "/"): v.replace(".", "/") for k, v in table["classes"].items()}
    return table


def load(mc: str, roots=None) -> dict | None:
    """{"mc", "classes": {intermediary dotted -> Mojang dotted}, "methods"/"fields": {intermediary name ->
    Mojang name (legacy, ambiguity resolved by majority)}, "methods_exact"/"fields_exact":
    {"owner/inter.name_inter<desc_inter>" -> Mojang name}}. Joined on (official owner, name, descriptor)."""
    cached = CACHE / f"intermediary-mojang-v{CACHE_VERSION}-{mc}.json"
    if cached.exists():
        return _finish(json.loads(cached.read_text()))
    inter, client = _find(mc, roots)
    if not (inter and client):
        return None
    o2i, ifields, imeths = _tiny(inter)
    m2o, mfields, mmeths = _proguard(client)
    o2m = {o: m for m, o in m2o.items()}
    ci = lambda o: o2i.get(o, o)  # noqa: E731  (official class -> intermediary, else unchanged)

    def inter_desc(d):
        return re.sub(r"L([^;]+);", lambda m: "L" + ci(m.group(1)) + ";", d)

    def join(irows, mrows):
        moj = {(o, n, d): name for o, n, d, name in mrows}
        out = {}
        for o, obf, d, iname in irows:
            name = moj.get((o, obf, d))
            if name and o in o2i:
                out[f"{o2i[o]}.{iname}{inter_desc(d)}"] = name
        return out

    table = {"mc": mc, "version": CACHE_VERSION,
             "classes": {i.replace("/", "."): o2m[o].replace("/", ".") for o, i in o2i.items() if o in o2m},
             "methods_exact": join(imeths, mmeths), "fields_exact": join(ifields, mfields)}
    CACHE.mkdir(parents=True, exist_ok=True)
    cached.write_text(json.dumps(table))
    return _finish(table)


def _desc(table: dict, d: str) -> str:
    cs = table["_cslash"]
    return re.sub(r"L([^;]+);", lambda m: "L" + cs.get(m.group(1), m.group(1)) + ";", d)


def remap_member(table: dict, kind: str, owner_inter: str, name_inter: str, desc_inter: str):
    """Intermediary (owner, name, desc) -> Mojang (owner, name, desc), internal slash names.
    kind: "field", or anything else for a method. Members that are not Minecraft's pass through
    unchanged (their descriptors still get Minecraft classes remapped). If the owner only inherits
    the member, the lookup falls back to name+descriptor, which intermediary keeps along a hierarchy."""
    owner_inter = owner_inter.replace(".", "/")
    cs = table["_cslash"]
    if owner_inter.startswith("["):
        owner = _desc(table, owner_inter)
    else:
        owner = cs.get(owner_inter, owner_inter)
    exact = table["fields_exact" if kind == "field" else "methods_exact"]
    key = f"{owner_inter}.{name_inter}{desc_inter}"
    name = exact.get(key) or table["_fallback"].get(
        ("fields:" if kind == "field" else "methods:") + f"{name_inter}{desc_inter}", name_inter)
    return owner, name, _desc(table, desc_inter)


INTER = re.compile(r"net\.minecraft\.class_\d+(?:\$class_\d+)*|class_\d+|method_\d+|field_\d+")


def remap_name(s: str, table: dict) -> str:
    def sub(m):
        t = m.group(0)
        if t.startswith("net.minecraft.") or t.startswith("class_"):
            key = t if t.startswith("net.") else None
            if key and key in table["classes"]:
                return table["classes"][key]
            return t
        return table["methods"].get(t, t)
    return INTER.sub(sub, s.replace("/", ".") if "class_" in s else s)


def remap_analysis(a: dict, table: dict) -> dict:
    """Rewrite intermediary names in an analysis's mixins and Minecraft references to Mojang's."""
    for mx in a.get("mixins", []):
        mx["targets"] = [remap_name(t, table) for t in mx.get("targets", [])]
        for inj in mx.get("injectors", []):
            inj["method"] = [remap_name(m, table) for m in inj.get("method", [])]
            for at in inj.get("at", []) or []:
                if at.get("target"):
                    at["target"] = remap_name(at["target"], table)
        for acc in mx.get("accessors", []):
            if acc.get("target"):
                acc["target"] = remap_name(acc["target"], table)
    if a.get("minecraft_refs"):
        a["minecraft_refs"] = sorted({remap_name(r, table) for r in a["minecraft_refs"]})
    a["names"] = "mojang (remapped from intermediary)"
    return a
