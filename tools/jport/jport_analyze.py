#!/usr/bin/env python3
"""jport analyzer: metadata-only analysis of a Minecraft mod jar.

Clean-room: reads only jar metadata files, constant pools, class/member names
and annotations. Method bodies (Code attributes) are never read.
"""
import argparse
import glob
import hashlib
import json
import os
import re
import sys
import zipfile
from collections import Counter

try:
    import tomllib
except ImportError:  # pragma: no cover
    tomllib = None

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from jport_classfile import (parse_class, ClassFormatError, ACC_INTERFACE,  # noqa: E402
                             descriptor_to_class)

INJECTOR_NAMES = {
    "Inject", "Redirect", "ModifyVariable", "ModifyArg", "ModifyArgs",
    "ModifyConstant", "Overwrite", "WrapOperation", "WrapWithCondition",
    "ModifyExpressionValue", "ModifyReturnValue", "ModifyReceiver", "WrapMethod",
}
INJECTOR_PKGS = ("org.spongepowered.asm.mixin.injection.", "org.spongepowered.asm.mixin.",
                 "com.llamalad7.mixinextras.injector.")
ACCESSOR_PKG = "org.spongepowered.asm.mixin.gen."
MIXIN_ANN = "org.spongepowered.asm.mixin.Mixin"
SHADOW_ANN = "org.spongepowered.asm.mixin.Shadow"
UNIQUE_ANN = "org.spongepowered.asm.mixin.Unique"

LIBRARIES = [
    ("cloth-config", "me.shedaniel.clothconfig2"),
    ("yacl", "dev.isxander.yacl3"),
    ("midnightlib", "eu.midnightdust.lib"),
    ("malilib", "fi.dy.masa.malilib"),
    ("modmenu", "com.terraformersmc.modmenu"),
    ("owo", "io.wispforest.owo"),
    ("architectury", "dev.architectury"),
    ("fabric-language-kotlin", "kotlin."),
    ("forgeconfigapiport", "fuzs.forgeconfigapiport"),
    ("puzzleslib", "fuzs.puzzleslib"),
    ("sodium", "net.caffeinemc"),
    ("sodium", "me.jellysquid.mods.sodium"),
    ("iris", "net.irisshaders"),
    ("mixinextras", "com.llamalad7.mixinextras"),
    ("fabric-api", "net.fabricmc.fabric."),
    ("fabric-loader", "net.fabricmc.loader."),
    ("geckolib", "software.bernie.geckolib"),
    ("emi", "dev.emi.emi"),
    ("rei", "me.shedaniel.rei"),
    ("jei", "mezz.jei"),
    ("trinkets", "dev.emi.trinkets"),
    ("libgui", "io.github.cottonmc"),
    ("spruceui", "dev.lambdaurora.spruceui"),
    ("lambdynlights", "dev.lambdaurora.lambdynlights"),
    ("satin", "org.ladysnake.satin"),
    ("moonlight", "net.mehvahdjukaar.moonlight"),
    ("jankson", "blue.endless.jankson"),
    ("night-config", "com.electronwill.nightconfig"),
]
CONFIG_LIBS = {"cloth-config", "yacl", "midnightlib", "malilib", "modmenu", "owo",
               "forgeconfigapiport", "spruceui", "libgui"}

DESC_RE = re.compile(r"L([\w$]+(?:/[\w$]+)+);")
INTER_CLASS_RE = re.compile(r"^net/minecraft/class_\d+")
SRG_MEMBER_RE = re.compile(r"^[mf]_\d+_$")
EVENT_RE = re.compile(r"^net/(neoforged|minecraftforge)/.*[A-Za-z0-9_]*Event(\$[\w$]+)?$")
KEY_RE = re.compile(r"^key\.[a-z0-9_.\-]+$")

SCREEN_SUPERS_INTERMEDIARY = {"net/minecraft/class_437", "net/minecraft/class_465"}


def dotted(n):
    return n.replace("/", ".") if n else n


def _lenient_json(data):
    text = data.decode("utf-8-sig", "replace")
    try:
        return json.loads(text)
    except ValueError:
        t = re.sub(r"(?m)^\s*//.*$", "", text)
        t = re.sub(r"/\*.*?\*/", "", t, flags=re.S)
        t = re.sub(r",(\s*[}\]])", r"\1", t)
        return json.loads(t)


def _as_list(v):
    if v is None:
        return []
    return v if isinstance(v, list) else [v]


def _ver(v):
    if isinstance(v, list):
        return " || ".join(str(x) for x in v)
    return str(v)


# ---------------------------------------------------------------- metadata
def _empty_mod():
    return {"id": None, "name": None, "version": None, "description": None,
            "license": [], "authors": [], "sources": None, "homepage": None,
            "issues": None, "environment": "*", "depends": {}, "recommends": {},
            "entrypoints": {}, "access_widener": None}


def _parse_fabric(meta, mod, extra):
    mod["id"] = meta.get("id")
    mod["name"] = meta.get("name") or meta.get("id")
    mod["version"] = meta.get("version")
    mod["description"] = meta.get("description")
    mod["license"] = [str(x) for x in _as_list(meta.get("license"))]
    mod["authors"] = [a.get("name") if isinstance(a, dict) else str(a)
                      for a in _as_list(meta.get("authors"))]
    c = meta.get("contact") or {}
    mod["sources"], mod["homepage"], mod["issues"] = c.get("sources"), c.get("homepage"), c.get("issues")
    mod["environment"] = meta.get("environment", "*")
    mod["depends"] = {k: _ver(v) for k, v in (meta.get("depends") or {}).items()}
    mod["recommends"] = {k: _ver(v) for k, v in (meta.get("recommends") or {}).items()}
    for kind, items in (meta.get("entrypoints") or {}).items():
        out = []
        for it in _as_list(items):
            out.append(it.get("value") if isinstance(it, dict) else str(it))
        mod["entrypoints"][kind] = out
    aw = meta.get("accessWidener")
    mod["access_widener"] = aw if isinstance(aw, str) else None
    for m in _as_list(meta.get("mixins")):
        if isinstance(m, dict):
            extra["mixin_cfgs"].append((m.get("config"), m.get("environment", "*")))
        else:
            extra["mixin_cfgs"].append((str(m), "*"))
    for j in _as_list(meta.get("jars")):
        f = j.get("file") if isinstance(j, dict) else j
        if f:
            extra["nested"].add(f)
    mc = (mod["depends"].get("minecraft"))
    extra["mc"] = mc


def _parse_quilt(meta, mod, extra):
    ql = meta.get("quilt_loader") or {}
    md = ql.get("metadata") or {}
    mod["id"] = ql.get("id")
    mod["name"] = md.get("name") or ql.get("id")
    mod["version"] = ql.get("version")
    mod["description"] = md.get("description")
    lic = md.get("license")
    if isinstance(lic, dict):
        lic = lic.get("id") or lic.get("name")
    elif isinstance(lic, list):
        lic = [(x.get("id") if isinstance(x, dict) else x) for x in lic]
    mod["license"] = [str(x) for x in _as_list(lic)]
    contrib = md.get("contributors") or {}
    mod["authors"] = list(contrib.keys()) if isinstance(contrib, dict) else [str(x) for x in _as_list(contrib)]
    c = md.get("contact") or {}
    mod["sources"], mod["homepage"], mod["issues"] = c.get("sources"), c.get("homepage"), c.get("issues")
    mod["environment"] = (meta.get("minecraft") or {}).get("environment", "*")
    for key, tgt in (("depends", "depends"), ("optional", "recommends")):
        for d in _as_list(ql.get(key) if key == "depends" else ql.get("depends")):
            if isinstance(d, str):
                if key == "depends":
                    mod["depends"][d] = "*"
                continue
            opt = bool(d.get("optional"))
            if (key == "depends") == (not opt):
                mod[tgt][d.get("id")] = _ver(d.get("versions", "*"))
    for kind, items in (ql.get("entrypoints") or {}).items():
        mod["entrypoints"][kind] = [it.get("value") if isinstance(it, dict) else str(it)
                                    for it in _as_list(items)]
    for m in _as_list(meta.get("mixin")):
        extra["mixin_cfgs"].append((m, "*"))
    for j in _as_list(ql.get("jars")):
        extra["nested"].add(j)
    extra["mc"] = mod["depends"].get("minecraft")


def _parse_forge_toml(meta, mod, extra):
    mods = meta.get("mods") or [{}]
    m0 = mods[0]
    mod["id"] = m0.get("modId")
    mod["name"] = m0.get("displayName") or m0.get("modId")
    mod["version"] = m0.get("version")
    mod["description"] = (m0.get("description") or "").strip() or None
    lic = meta.get("license")
    mod["license"] = [str(lic)] if lic else []
    au = m0.get("authors") or meta.get("authors")
    mod["authors"] = [a.strip() for a in str(au).split(",") if a.strip()] if au else []
    mod["homepage"] = m0.get("displayURL") or meta.get("displayURL")
    mod["issues"] = meta.get("issueTrackerURL") or m0.get("issueTrackerURL")
    deps = (meta.get("dependencies") or {}).get(mod["id"], [])
    if isinstance(deps, dict):
        deps = [deps]
    sides = set()
    for d in deps:
        did = d.get("modId")
        vr = str(d.get("versionRange", "*"))
        typ = d.get("type")
        req = (typ == "required") if typ else bool(d.get("mandatory", True))
        if typ in ("incompatible", "discouraged"):
            continue
        (mod["depends"] if req else mod["recommends"])[did] = vr
        if did == "minecraft":
            extra["mc"] = vr
        if d.get("side") in ("CLIENT", "SERVER"):
            sides.add(d["side"])
    for m in _as_list(meta.get("mixins")):
        if isinstance(m, dict) and m.get("config"):
            extra["mixin_cfgs"].append((m["config"], "*"))


def _mc_version(v):
    if not v:
        return None
    s = str(v)
    m = re.findall(r"\d+\.\d+(?:\.\d+)?", s)
    return m[0] if m and len(m) == 1 and not re.search(r"[<>|,\[\(\^~]", s.strip("[]() ")) \
        else s


# ---------------------------------------------------------------- mixins
def _norm_at(ev):
    out = []
    for a in _as_list(ev):
        if hasattr(a, "elements"):
            tgt = a.value("target")
            out.append({"value": a.value("value"),
                        "target": tgt if isinstance(tgt, str) else None,
                        "ordinal": a.value("ordinal")})
    return out


def _constants(ev):
    out = []
    for c in _as_list(ev):
        if hasattr(c, "elements"):
            for k, v in c.elements.items():
                from jport_classfile import plain
                pv = plain(v)
                if k != "expandZeroConditions" and not (isinstance(pv, list) and not pv):
                    out.append({"value": "CONSTANT", "target": "%s=%s" % (k, pv), "ordinal": None})
    return out


def _analyze_mixin_class(cf, cfg, pkg, side, refmap):
    mann = next((a for a in cf.annotations if a.name == MIXIN_ANN), None)
    targets = []
    if mann:
        for d in _as_list(mann.value("value")):
            targets.append(descriptor_to_class(d))
        for t in _as_list(mann.value("targets")):
            targets.append(dotted(t[1:-1]) if t.startswith("L") and t.endswith(";") else dotted(t))
    inj, acc = [], []
    for m in cf.methods:
        for a in m["annotations"]:
            n = a.name
            simple = n.rsplit(".", 1)[-1]
            if simple in INJECTOR_NAMES and n.startswith(INJECTOR_PKGS):
                at = _norm_at(a.value("at")) if a.has("at") else []
                if simple == "ModifyConstant":
                    at = _constants(a.value("constant"))
                inj.append({"kind": simple, "handler": m["name"],
                            "method": [str(x) for x in _as_list(a.value("method"))],
                            "at": at, "cancellable": bool(a.value("cancellable", False))})
            elif n.startswith(ACCESSOR_PKG) and simple in ("Accessor", "Invoker"):
                tv = a.value("value")
                acc.append({"kind": simple, "name": m["name"],
                            "target": tv if isinstance(tv, str) else None})
    for f in cf.fields:
        for a in f["annotations"]:
            if a.name.startswith(ACCESSOR_PKG) and a.name.rsplit(".", 1)[-1] in ("Accessor", "Invoker"):
                tv = a.value("value")
                acc.append({"kind": a.name.rsplit(".", 1)[-1], "name": f["name"],
                            "target": tv if isinstance(tv, str) else None})
    members = cf.fields + cf.methods
    shadows = sum(1 for x in members if any(a.name == SHADOW_ANN for a in x["annotations"]))
    uniques = sum(1 for x in members if any(a.name == UNIQUE_ANN for a in x["annotations"]))
    return {"config": cfg, "package": pkg, "class": dotted(cf.name), "side": side,
            "targets": targets, "interfaces": [dotted(i) for i in cf.interfaces],
            "injectors": inj, "accessors": acc, "shadows": shadows, "uniques": uniques,
            "refmap": refmap}


# ---------------------------------------------------------------- main
def _classify_assets(names, root):
    ns, counts = set(), Counter()
    for n in names:
        if not n.startswith(root + "/") or n.endswith("/"):
            continue
        parts = n.split("/")
        if len(parts) < 3:
            continue
        ns.add(parts[1])
        yield_part = parts[2]
        counts[yield_part] += 1
    return ns, counts


def analyze_jar(path, mappings=None):
    warnings = []
    with open(path, "rb") as fh:
        raw = fh.read()
    sha1 = hashlib.sha1(raw).hexdigest()
    zf = zipfile.ZipFile(path)
    names = [i.filename for i in zf.infolist()]
    nameset = set(names)

    def read(n):
        return zf.read(n)

    mod = _empty_mod()
    extra = {"mixin_cfgs": [], "nested": set(), "mc": None}
    loader = "unknown"
    meta_ok = False
    try:
        if "fabric.mod.json" in nameset:
            loader = "fabric"
            _parse_fabric(_lenient_json(read("fabric.mod.json")), mod, extra)
            meta_ok = True
        elif "quilt.mod.json" in nameset:
            loader = "quilt"
            _parse_quilt(_lenient_json(read("quilt.mod.json")), mod, extra)
            meta_ok = True
        elif "META-INF/neoforge.mods.toml" in nameset or "META-INF/mods.toml" in nameset:
            loader = "neoforge" if "META-INF/neoforge.mods.toml" in nameset else "forge"
            tn = "META-INF/neoforge.mods.toml" if loader == "neoforge" else "META-INF/mods.toml"
            if tomllib is None:
                warnings.append("tomllib unavailable")
            else:
                _parse_forge_toml(tomllib.loads(read(tn).decode("utf-8", "replace")), mod, extra)
                meta_ok = True
        else:
            warnings.append("no mod metadata file found")
    except Exception as e:  # metadata problems must not kill the analysis
        warnings.append("metadata parse failed: %s: %s" % (type(e).__name__, e))
    if not mod["id"]:
        mod["id"] = re.sub(r"[^a-z0-9_]+", "_", os.path.splitext(os.path.basename(path))[0].lower()).strip("_")
        if meta_ok:
            warnings.append("mod id missing in metadata; derived from file name")
    if not mod["name"]:
        mod["name"] = mod["id"]

    for n in names:
        if re.match(r"META-INF/(jars|jarjar)/[^/]+\.jar$", n):
            extra["nested"].add(n)

    # mixin config discovery
    cfgs = list(extra["mixin_cfgs"])
    if "META-INF/MANIFEST.MF" in nameset:
        mf = read("META-INF/MANIFEST.MF").decode("utf-8", "replace").replace("\r\n ", "").replace("\n ", "")
        m = re.search(r"(?m)^MixinConfigs:\s*(.+)$", mf)
        if m:
            for c in m.group(1).split(","):
                if c.strip() and all(c.strip() != x[0] for x in cfgs):
                    cfgs.append((c.strip(), "*"))
    if not cfgs:
        for n in names:
            if "/" not in n and n.endswith(".json") and "mixin" in n.lower() and "refmap" not in n.lower():
                cfgs.append((n, "*"))

    # parse all classes
    classes = {}
    for n in names:
        if n.endswith(".class") and not n.endswith("module-info.class") and not n.startswith("META-INF/versions/"):
            try:
                classes[n] = parse_class(read(n))
            except (ClassFormatError, Exception) as e:
                warnings.append("class parse failed %s: %s" % (n, e))
    by_internal = {cf.name: cf for cf in classes.values()}
    own = set(by_internal)

    # mixins
    mixins = []
    for cfg, env in cfgs:
        if cfg not in nameset:
            warnings.append("mixin config %s not found in jar" % cfg)
            continue
        try:
            j = _lenient_json(read(cfg))
        except Exception as e:
            warnings.append("mixin config %s unreadable: %s" % (cfg, e))
            continue
        pkg = j.get("package", "")
        refmap = j.get("refmap")
        for key, side in (("mixins", "common"), ("client", "client"), ("server", "server")):
            for cname in j.get(key, []) or []:
                if side == "common" and env in ("client", "server"):
                    side = env
                internal = (pkg + "." + cname).replace(".", "/") if pkg else cname.replace(".", "/")
                cf = by_internal.get(internal)
                if cf is None:
                    warnings.append("mixin class %s listed in %s not in jar" % (internal, cfg))
                    continue
                mixins.append(_analyze_mixin_class(cf, cfg, pkg, side, refmap))
                if key == "mixins":
                    side = "common"

    # references
    ref_classes = Counter()          # internal name -> number of classes referencing it
    strings = set()
    inter = srg = False
    registers = False
    has_screen_class = False
    for cf in classes.values():
        refs = set()
        for cr in cf.class_refs():
            if cr and cr[0] != "[":
                refs.add(cr)
        utf = set(cf.utf8_entries())
        for u in utf:
            if ";" in u and "/" in u:
                refs.update(DESC_RE.findall(u))
            if u.startswith(("method_", "field_")) and u[7:].isdigit() or \
                    (u.startswith(("method_", "field_")) and u.split("_", 1)[1].isdigit()):
                inter = True
            elif SRG_MEMBER_RE.match(u) or re.match(r"^[mf]_\d+_", u):
                srg = True
        for s in cf.strings():
            strings.add(s)
        if "register" in utf and not registers:
            for kind, owner, nm, _d in cf.member_refs():
                if nm == "register" and owner and (owner.endswith(("/Registry", "/class_2378"))
                                                   or "DeferredRegister" in owner):
                    registers = True
                    break
        sup = cf.super_name or ""
        if sup in SCREEN_SUPERS_INTERMEDIARY or sup.rsplit("/", 1)[-1].endswith("Screen"):
            has_screen_class = True
        refs.discard(cf.name)
        for r in refs:
            ref_classes[r] += 1
    ext = {r: c for r, c in ref_classes.items() if r not in own}
    allrefs = set(ext)

    if any(INTER_CLASS_RE.match(r) for r in allrefs) or inter:
        names_kind = "intermediary"
    elif srg:
        names_kind = "srg"
    elif any(r.startswith("net/minecraft/") for r in allrefs):
        names_kind = "mojang"
    elif any(re.search(r"class_\d+", t) for m in mixins for t in m["targets"]):
        names_kind = "intermediary"
    elif any(t.startswith("net.minecraft.") for m in mixins for t in m["targets"]):
        names_kind = "mojang"
    else:
        names_kind = "unknown"

    fabric_api = sorted(dotted(r) for r in allrefs if r.startswith("net/fabricmc/fabric/api/"))
    # Which events/methods of those classes the mod touches (`ScreenEvents#AFTER_INIT`), so the plan
    # judges only what is used, not every event a class declares.
    fabric_members = sorted({f"{dotted(o)}#{n}" for cf in classes.values() for _, o, n, _ in cf.member_refs()
                             if o and o.startswith(("net/fabricmc/fabric/api/", "net/fabricmc/api/"))})
    modules = set()
    for f in fabric_api:
        parts = f[len("net.fabricmc.fabric.api."):].split(".")
        pk = []
        for p in parts:
            if p[:1].islower():
                pk.append(p)
            else:
                break
        if pk:
            modules.add(".".join(pk))
    neo_events = sorted(dotted(r) for r in allrefs if EVENT_RE.match(r))
    mc_refs = Counter({dotted(r): c for r, c in ext.items()
                       if r.startswith(("net/minecraft/", "com/mojang/"))})
    mc_top = dict(sorted(mc_refs.items(), key=lambda kv: (-kv[1], kv[0]))[:200])

    dotted_refs = [dotted(r) for r in allrefs]
    libs = []
    for lid, pre in LIBRARIES:
        if lid not in libs and any(d.startswith(pre) for d in dotted_refs):
            libs.append(lid)
    kotlin = ("fabric-language-kotlin" in libs or "fabric-language-kotlin" in mod["depends"]
              or "kotlin" in mod["entrypoints"] or any(n.startswith("kotlin/") for n in names))
    if kotlin and "fabric-language-kotlin" not in libs and "fabric-language-kotlin" in mod["depends"]:
        libs.append("fabric-language-kotlin")

    # resources
    a_ns, a_c = _classify_assets(names, "assets")
    d_ns, d_c = _classify_assets(names, "data")
    assets = {"namespaces": sorted(a_ns), "counts": {
        "lang": a_c["lang"], "textures": a_c["textures"], "models": a_c["models"],
        "blockstates": a_c["blockstates"], "sounds": a_c["sounds"], "shaders": a_c["shaders"],
        "other": 0}}
    known = {"lang", "textures", "models", "blockstates", "sounds", "shaders"}
    assets["counts"]["other"] = sum(v for k, v in a_c.items() if k not in known)
    groups = {"recipe": ("recipe", "recipes"), "loot_table": ("loot_table", "loot_tables"),
              "tags": ("tags", "tag"), "worldgen": ("worldgen",),
              "advancement": ("advancement", "advancements")}
    dcounts = {k: sum(d_c[x] for x in v) for k, v in groups.items()}
    used = {x for v in groups.values() for x in v}
    dcounts["other"] = sum(v for k, v in d_c.items() if k not in used)
    data = {"namespaces": sorted(d_ns), "counts": dcounts}

    # lang keys
    lang_keys = []
    lang_files = sorted(n for n in names if re.match(r"assets/[^/]+/lang/[^/]+\.json$", n))
    pick = [n for n in lang_files if n.endswith("/en_us.json")] or lang_files[:1]
    for n in pick:
        try:
            lang_keys.extend(_lenient_json(read(n)).keys())
        except Exception as e:
            warnings.append("lang %s unreadable: %s" % (n, e))
    kb, cats = set(), set()
    cand = list(lang_keys) + [s for s in strings if KEY_RE.match(s)]
    for k in cand:
        if k.startswith(("key.categories.", "key.category.")):
            cats.add(k)
        elif k.startswith("key.") and KEY_RE.match(k) and not k.startswith(
                ("key.keyboard.", "key.mouse.", "key.sneak", "key.hotbar", "key.sprint")) \
                and not k.endswith(".tooltip"):
            kb.add(k)
    if kb:
        cats |= {k for k in lang_keys if k.startswith("category.")}

    def simple(r):
        return r.rsplit("/", 1)[-1]

    def any_ref(subs=(), exact=()):
        for r in allrefs:
            s = simple(r)
            if r in exact or any(x in s for x in subs):
                return True
        for m in mixins:
            for t in m["targets"]:
                if any(x in t.rsplit(".", 1)[-1] for x in subs) or t.replace(".", "/") in exact:
                    return True
        return False

    dep_libs = set(libs)
    cfg_screen = bool(dep_libs & CONFIG_LIBS) or "modmenu" in mod["entrypoints"] or \
        any("ConfigScreen" in simple(n) for n in own)
    features = {
        "keybinds": sorted(kb),
        "key_categories": sorted(cats),
        "config_screen": cfg_screen,
        "commands": any(r.startswith("com/mojang/brigadier/") for r in allrefs)
                    or any_ref(("CommandRegistrationCallback",)),
        "networking": any_ref(("CustomPacketPayload", "ServerPlayNetworking", "ClientPlayNetworking",
                               "PayloadTypeRegistry", "PacketByteBuf", "FriendlyByteBuf"),
                              ("net/minecraft/class_8710",))
                      or any(r.startswith("net/neoforged/neoforge/network/") for r in allrefs),
        "registers_content": registers or any_ref(("DeferredRegister", "RegisterEvent", "RegistryEvent"))
                             or assets["counts"]["blockstates"] > 0,
        "hud": any_ref(("HudRenderCallback", "HudLayerRegistrationCallback", "HudElementRegistry",
                        "RenderGuiEvent", "RenderGuiLayerEvent", "InGameHud"),
                       ("net/minecraft/client/gui/Gui", "net/minecraft/class_329")),
        "tooltips": any_ref(("Tooltip",)),
        "screens": has_screen_class or any_ref((), ("net/minecraft/client/gui/screens/Screen",
                                                    "net/minecraft/class_437")),
        "world_render": any_ref(("WorldRenderEvents", "WorldRenderContext", "RenderLevelStageEvent",
                                 "LevelRenderer", "WorldRenderer"), ("net/minecraft/class_761",)),
        "entity_render": any_ref(("EntityRender", "EntityRenderer"),
                                 ("net/minecraft/class_897", "net/minecraft/class_898", "net/minecraft/class_922")),
        "sounds": any_ref(("SoundEvent", "SoundInstance"), ("net/minecraft/class_3414", "net/minecraft/class_3417"))
                  or assets["counts"]["sounds"] > 0,
        "particles": any_ref(("Particle",)) or any(n.startswith("assets/") and "/particles/" in n for n in names),
    }

    mappings_note = None
    if mappings:
        mappings_note = os.path.basename(mappings) + " (names kept as-is; no remapping done)"

    res = {
        "jar": os.path.basename(path), "sha1": sha1, "loader": loader,
        "mc_version": _mc_version(extra["mc"]),
        "names": names_kind,
        "mod": mod,
        "kotlin": bool(kotlin),
        "nested_jars": sorted(extra["nested"]),
        "mixins": mixins,
        "fabric_api": fabric_api, "fabric_api_members": fabric_members, "fabric_api_modules": sorted(modules),
        "neoforge_events": neo_events,
        "minecraft_refs": mc_top,
        "libraries": libs,
        "features": features,
        "assets": assets, "data": data,
        "class_count": len(classes), "warnings": warnings,
    }
    if mappings_note:
        res["mappings"] = mappings_note
    return res


def summary_line(a):
    inj = sum(len(m["injectors"]) for m in a["mixins"])
    feats = [k for k, v in a["features"].items() if v and k not in ("keybinds", "key_categories")]
    if a["features"]["keybinds"]:
        feats.insert(0, "keybinds")
    return "%s | %s | %s | mixins=%d inj=%d fapi=%d | %s" % (
        a["mod"]["id"], a["loader"], a["names"], len(a["mixins"]), inj,
        len(a["fabric_api"]), ",".join(feats))


def main(argv=None):
    ap = argparse.ArgumentParser(description="jport jar analyzer")
    ap.add_argument("target", help="jar file or folder of jars")
    ap.add_argument("--out", default=".", help="output directory")
    ap.add_argument("--mappings", default=None, help="intermediary.jar (recorded only)")
    args = ap.parse_args(argv)
    t = os.path.expanduser(args.target)
    jars = sorted(glob.glob(os.path.join(t, "*.jar"))) if os.path.isdir(t) else [t]
    os.makedirs(args.out, exist_ok=True)
    failures = 0
    written = set()
    for j in jars:
        try:
            a = analyze_jar(j, args.mappings)
            fn = re.sub(r"[^A-Za-z0-9_.\-]", "_", a["mod"]["id"] or os.path.basename(j))
            outp = os.path.join(args.out, fn + ".analysis.json")
            if outp in written:  # same mod id in several jars
                outp = os.path.join(args.out, "%s-%s.analysis.json" % (fn, a["sha1"][:8]))
            written.add(outp)
            with open(outp, "w") as fh:
                json.dump(a, fh, indent=1, sort_keys=False)
            print(summary_line(a) + (" | warnings=%d" % len(a["warnings"]) if a["warnings"] else ""))
        except Exception as e:
            failures += 1
            print("ERROR %s: %s: %s" % (os.path.basename(j), type(e).__name__, e))
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
