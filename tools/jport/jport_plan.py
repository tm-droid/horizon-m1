"""jport plan: turn a jar's analysis (jport_analyze) and the Horizon maps into a port plan.

A plan lists every feature the Java mod has (Fabric API events it listens to, Mixin injectors,
content, keys, config) and where each lands in Horizon: a trait-mod hook, a `Host` helper, a
`[[injection]]` on a Rust function, the content carry-over, or nowhere yet. The verdict says how
much of the mod a port can cover, and the licence says how the port may use the mod's own source.
"""
from __future__ import annotations

import json
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent

# Licences whose source a local port may follow (the port keeps the licence). Anything else is
# ported from behaviour only: names, data files, docs, never the code.
SOURCE_OK = re.compile(
    r"\b(MIT|Apache|BSD|ISC|Zlib|Unlicense|CC0|MPL|LGPL|GPL|AGPL|EUPL|WTFPL|0BSD|Artistic)\b", re.I)
# Licences that forbid derivatives or commercial use: port for yourself, never publish.
NO_PUBLISH = re.compile(r"\b(ND|NoDerivatives|All Rights Reserved|ARR|Protective|NC|NonCommercial)\b", re.I)

# Fabric API classes that are plain types, not events: they never decide a verdict.
TYPE_ONLY = re.compile(
    r"\.(v\d+\.)?(Fabric[A-Z]\w*|.*Helper|.*Context|.*Builder|.*Settings|.*Codec\w*|.*Ids?|.*Type)$"
    r"|^net\.fabricmc\.fabric\.api\.event\.(Event|EventFactory)$")

INJECTOR_KIND = {  # Java Mixin injector -> Horizon trait injection kind
    "Inject": "HEAD",  # refined by `at` below
    "ModifyReturnValue": "RETURN",
    "ModifyArg": "MODIFY_ARG",
    "ModifyArgs": "MODIFY_ARG",
    "ModifyExpressionValue": "MODIFY_EXPRESSION_VALUE",
    "ModifyVariable": "MODIFY_EXPRESSION_VALUE",
    "ModifyConstant": "MODIFY_EXPRESSION_VALUE",
    "WrapOperation": "MODIFY_EXPRESSION_VALUE",
    "WrapWithCondition": "HEAD",  # a cancellable gate, only when the hook sits at that call
    "Redirect": "REPLACE",       # replaces a call outright: no Horizon injection kind does that
    "Overwrite": "REPLACE",      # replaces the whole method
}
# What a Horizon injection can't reproduce of each injector (MixinExtras wiki, Mixin javadoc).
INJECTOR_NOTE = {
    "Redirect": "@Redirect replaces the call: needs a replace hook, no injection kind does it.",
    "Overwrite": "@Overwrite replaces the method: needs a replace hook.",
    "WrapOperation": "@WrapOperation maps only when it just edits the call's arguments or result.",
    "ModifyConstant": "@ModifyConstant maps only where Horizon exposes that value.",
    "ModifyVariable": "@ModifyVariable maps to MODIFY_ARG for a parameter; locals are not exposed.",
}


def load_maps(maps_dir: Path = HERE / "maps") -> dict:
    def j(name):
        p = maps_dir / name
        d = json.loads(p.read_text()) if p.exists() else {}
        if name == "builtin.json":
            return d.get("mods", d) if isinstance(d, dict) else {}
        return d.get("entries", []) if isinstance(d, dict) else d

    fabric = {}
    for e in j("fabric-events.json"):
        fabric.setdefault(e["fabric"].split("#")[0], []).append(e)
    targets = {}
    for e in j("mixin-targets.json"):
        targets.setdefault(e["class"], []).append(e)
        if e.get("intermediary"):
            targets.setdefault(e["intermediary"], []).append(e)
    return {"fabric": fabric, "targets": targets, "builtin": j("builtin.json")}


def licence_policy(licences: list[str]) -> dict:
    text = " ".join(licences or [])
    source = bool(SOURCE_OK.search(text)) and not NO_PUBLISH.search(text)
    return {
        "licence": text or "unknown",
        "source_assisted": source,  # the agent may read the mod's published source
        "publishable": source,      # the port may be shared (under the same licence)
        "rule": ("port may follow the mod's source and keeps its licence" if source else
                 "behaviour-only port (no source, no decompiling); keep it local, never publish"),
    }


def _hook_feature(kind, name, entries, catalog, worst=False):
    """`worst`: the entries are the ones the mod uses, so the weakest decides; otherwise usage is
    unknown and the best mapping of the class stands for it."""
    hooks = sorted({h for e in entries for h in e.get("hooks", [])})
    known = [h for h in hooks if not catalog or h in catalog]
    conf = (max if worst else min)((e.get("confidence", "partial") for e in entries),
                                   key=["exact", "close", "partial", "missing"].index, default="missing")
    status = "mapped" if known and conf in ("exact", "close") else "partial" if known or any(
        e.get("registrar") or e.get("host") or e.get("helper") for e in entries) else "missing"
    return {"kind": kind, "name": name, "status": status, "hooks": known,
            "registrar": sorted({e["registrar"] for e in entries if e.get("registrar")}),
            "host": sorted({e.get("host") or e["helper"] for e in entries if e.get("host") or e.get("helper")}),
            "note": "; ".join(e["note"] for e in entries if e.get("note"))[:300]}


def plan(analysis: dict, maps: dict | None = None, catalog: dict | None = None) -> dict:
    maps = maps or load_maps()
    mod = analysis.get("mod", {})
    mid = mod.get("id") or Path(analysis.get("jar", "?")).stem
    features: list[dict] = []

    built = maps["builtin"].get(mid)
    if built:
        return _finish(analysis, mid, [], built["status"], built)

    used = set(analysis.get("fabric_api_members", []))
    for cls in analysis.get("fabric_api", []):
        entries = maps["fabric"].get(cls)
        hit = [e for e in entries or [] if e["fabric"] in used]
        if hit:  # judge the members the mod references, when the map knows them
            known = {e["fabric"] for e in entries}
            # Event fields (`AFTER_INIT`) and per-screen event methods (`afterRender`), not helpers like `get`.
            unmapped = sorted(m for m in used if m.startswith(cls + "#") and m not in known
                              and re.match(r"[A-Z][A-Z0-9_]+$|(before|after|allow|modify)[A-Z]", m.split("#")[1]))
            entries = hit + [{"fabric": m, "hooks": [], "confidence": "missing",
                              "note": f"{m.split('#')[1]} is not in maps/fabric-events.json"} for m in unmapped]
        if entries:
            features.append(_hook_feature("fabric_event", cls, entries, catalog, worst=bool(hit)))
        elif not TYPE_ONLY.search(cls) and re.search(r"(Callback|Events?|Registry|Registrar)$", cls):
            features.append({"kind": "fabric_event", "name": cls, "status": "unknown", "hooks": [],
                             "note": "not in maps/fabric-events.json yet"})

    for ev in analysis.get("neoforge_events", []):
        short = ev.rsplit(".", 1)[-1].replace("$", ".")
        hooks = [h for h, v in (catalog or {}).items() if short in (v.get("neoforge") or "")]
        features.append({"kind": "neoforge_event", "name": ev, "status": "mapped" if hooks else "missing",
                         "hooks": hooks[:4], "note": ""})

    for mx in analysis.get("mixins", []):
        for tgt in mx.get("targets", []):
            entries = maps["targets"].get(tgt, [])
            for inj in mx.get("injectors", []):
                meth = [m.split("(")[0].split(";")[-1].lstrip("L") for m in inj.get("method", [])]
                hit = [e for e in entries if not e.get("methods") or set(meth) & set(e["methods"])]
                at = (inj.get("at") or [{}])[0].get("value", "")
                kind = INJECTOR_KIND.get(inj["kind"], "?")
                note = INJECTOR_NOTE.get(inj["kind"], "")
                if inj["kind"] == "Inject":
                    kind = "RETURN" if at in ("RETURN", "TAIL") else "HEAD" if at in ("HEAD", "") else "AT_" + at
                    if at == "RETURN":
                        note = "@At(RETURN) fires at every return; a RETURN injection at the function's end only."
                    elif kind.startswith("AT_"):
                        note = f"@At({at}) is inside the method: needs a hook at that call site."
                if not hit and entries:
                    # The class is mapped, this method is not: its hooks are candidates only.
                    f = _hook_feature("mixin", f"{tgt}#{','.join(meth) or '?'} @{inj['kind']}({at})",
                                      entries, catalog)
                    f["status"] = "partial" if f["hooks"] or f.get("host") else "missing"
                    f["note"] = ("class mapped, method not: candidate hooks. " + f["note"])[:300]
                    hit = entries
                else:
                    f = None
                f = f or _hook_feature("mixin", f"{tgt}#{','.join(meth) or '?'} @{inj['kind']}({at})",
                                  hit, catalog) if hit else {
                    "kind": "mixin", "name": f"{tgt}#{','.join(meth) or '?'} @{inj['kind']}({at})",
                    "status": "missing", "hooks": [], "note": "no Horizon hook or Rust target mapped"}
                f["injection_kind"] = kind
                if note:
                    f["note"] = (note + " " + f.get("note", "")).strip()[:300]
                f["rust_targets"] = sorted({t for e in hit for t in e.get("rust_targets", [])})
                if f["status"] == "missing" and f["rust_targets"]:
                    f["status"] = "partial"
                features.append(f)
            for acc in mx.get("accessors", []):
                features.append({"kind": "accessor", "name": f"{tgt}.{acc.get('name')}",
                                 "status": "partial", "hooks": [],
                                 "note": "Java reaches a private member; the port reads the Rust field or a host helper"})

    fx = analysis.get("features", {})
    if fx.get("keybinds"):
        features.append({"kind": "keys", "name": ", ".join(fx["keybinds"][:8]), "status": "mapped",
                         "hooks": ["key"], "host": ["mod_key"],
                         "note": "the `key` hook, with `host.mod_key(mod_id, name, default)` for a rebindable key"})
    if fx.get("config_screen") or analysis.get("libraries"):
        cfg = [lib for lib in analysis.get("libraries", []) if lib in
               ("cloth-config", "yacl", "midnightlib", "modmenu", "owo", "forgeconfigapiport", "malilib")]
        if cfg or fx.get("config_screen"):
            features.append({"kind": "config", "name": ", ".join(cfg) or "config screen", "status": "mapped",
                             "hooks": ["settings", "register_configs"], "host": ["setting", "set_setting"],
                             "note": "Options > Mods page from the `settings` hook; values via host.setting/set_setting; "
                                     "config files via `register_configs`"})
    assets, data = analysis.get("assets", {}).get("counts", {}), analysis.get("data", {}).get("counts", {})
    if sum(assets.values() or [0]) + sum(data.values() or [0]):
        features.append({"kind": "content", "name": "assets/ + data/", "status": "mapped", "hooks": [],
                         "note": "carried over by horizon-port-pack (content .hmod); lang files ship with the port"})
    if fx.get("networking"):
        features.append({"kind": "networking", "name": "custom payloads", "status": "partial", "hooks": [],
                         "note": "typed payload hooks only; raw packets are not exposed"})
    return _finish(analysis, mid, features, None, None)


def _finish(analysis, mid, features, status, built):
    mod = analysis.get("mod", {})
    weights = {"mapped": 1.0, "partial": 0.5, "unknown": 0.25, "missing": 0.0}
    core = [f for f in features if f["kind"] != "content"]
    score = round(sum(weights[f["status"]] for f in core) / len(core), 2) if core else (1.0 if features else 0.0)
    if status is None:
        if not features:
            status = "not-needed" if not analysis.get("mixins") else "hard"
        elif not core:
            status = "content-only"
        else:
            status = "auto" if score >= 0.8 else "partial" if score >= 0.45 else "hard"
    return {
        "id": mid, "name": mod.get("name", mid), "version": mod.get("version"),
        "loader": analysis.get("loader"), "names": analysis.get("names"), "mc_version": analysis.get("mc_version"),
        "environment": mod.get("environment"), "status": status, "score": score,
        "builtin": built, "licence": licence_policy(mod.get("license", [])),
        "sources": mod.get("sources") or mod.get("homepage"),
        "counts": {s: sum(f["status"] == s for f in features) for s in weights},
        "features": features,
        "blockers": [f for f in features if f["status"] == "missing"][:20],
    }


STATUS_ORDER = ["auto", "content-only", "partial", "hard", "native-mod", "builtin", "library", "not-needed"]


def report_md(plans: list[dict]) -> str:
    plans = sorted(plans, key=lambda p: (STATUS_ORDER.index(p["status"]) if p["status"] in STATUS_ORDER else 99,
                                         -p["score"], p["id"]))
    tally = {}
    for p in plans:
        tally[p["status"]] = tally.get(p["status"], 0) + 1
    out = ["# jport coverage", "",
           "Status: **auto** = every feature maps to Horizon hooks (agent port expected to work); "
           "**content-only** = data carry-over is the whole mod; **partial** = a port covers part; "
           "**hard** = most features need hooks Horizon lacks; **builtin / native-mod** = Horizon already has it; "
           "**library / not-needed** = nothing to port.", "",
           " · ".join(f"{k}: {v}" for k, v in sorted(tally.items(), key=lambda kv: STATUS_ORDER.index(kv[0])
                                                     if kv[0] in STATUS_ORDER else 99)), "",
           "| Mod | Status | Score | Mapped/partial/missing | Licence → port mode | Top blocker |",
           "|---|---|---|---|---|---|"]
    for p in plans:
        c = p["counts"]
        blk = p["blockers"][0]["name"][:70] if p["blockers"] else (p["builtin"] or {}).get("by", "")[:70]
        mode = "source" if p["licence"]["source_assisted"] else "behaviour"
        out.append(f"| {p['name']} (`{p['id']}`) | {p['status']} | {p['score']:.2f} | "
                   f"{c['mapped']}/{c['partial']}/{c['missing']} | {p['licence']['licence'][:28]} → {mode} | {blk} |")
    missing = {}
    for p in plans:
        for f in p["blockers"]:
            key = f["name"].split("#")[0] if f["kind"] == "mixin" else f["name"]
            missing[key] = missing.get(key, 0) + 1
    if missing:
        out += ["", "## Most-needed missing Horizon hooks", "", "| Java target | Mods blocked |", "|---|---|"]
        out += [f"| `{k}` | {v} |" for k, v in sorted(missing.items(), key=lambda kv: -kv[1])[:25]]
    return "\n".join(out) + "\n"
