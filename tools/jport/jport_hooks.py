#!/usr/bin/env python3
"""Horizon hook catalog loader for jport (stdlib only).

Reads the hook declarations of the trait-mod SDK, crates/horizon-mod-vocab/src/hooks/*.rs
(`#[hook(...)] fn name(params);` with `///` docs), and the exact generated trait methods and event
structs from mod_api_generated.rs (the OUT_DIR of horizon-mod-vocab, see jport_api.py). The
helpers are the methods of the Host / ServerHost / ClientHost area traits,
crates/horizon-mod-vocab/src/host/*.rs.

  python3 tools/jport/jport_hooks.py --src <root> --out tools/jport/data/hooks.json
  python3 tools/jport/jport_hooks.py --src <root> --show <hook>      (or --out file --show)

Without a generated file (not built here), hooks keep their declared signature and no `api`.
"""
import argparse, glob, json, os, re, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import jport_api  # noqa: E402

COMMIT = "f1bb66f353cf67f2aa4665293fc75c8d91186fc7"
DEFAULT_SRC = os.path.expanduser(
    "~/Developer/Horizon/outputs/horizon-src-nightly/nightly-2026-11-22-f1bb66f")
HOST_KINDS = (("ServerHost", "ServerHost"), ("ClientHost", "ClientHost"), ("Host", "Host"))


def balanced(s, i, open_c, close_c):
    """Index just past the group whose opener is s[i]; quotes and `//` comments are skipped."""
    depth, n = 0, len(s)
    while i < n:
        c = s[i]
        if c == '"':
            i += 1
            while i < n and s[i] != '"':
                i += 2 if s[i] == "\\" else 1
        elif c == "/" and s[i:i + 2] == "//":
            while i < n and s[i] != "\n":
                i += 1
            continue
        elif c == open_c:
            depth += 1
        elif c == close_c:
            depth -= 1
            if depth == 0:
                return i + 1
        i += 1
    return n


def split_top(s):
    """Split on top-level commas (quotes, <>, (), [], {} nest; `->` is not a closer)."""
    out, depth, cur, i = [], 0, "", 0
    while i < len(s):
        c = s[i]
        if c == '"':
            j = i + 1
            while j < len(s) and s[j] != '"':
                j += 2 if s[j] == "\\" else 1
            cur += s[i:j + 1]; i = j + 1; continue
        if c == "-" and s[i:i + 2] == "->":
            cur += "->"; i += 2; continue
        if c in "<([{":
            depth += 1
        elif c in ">)]}":
            depth -= 1
        if c == "," and depth == 0:
            out.append(cur.strip()); cur = ""
        else:
            cur += c
        i += 1
    if cur.strip():
        out.append(cur.strip())
    return out


def value(v):
    v = v.strip()
    if v.startswith('"') and v.endswith('"'):
        return json.loads(v) if "\\" in v else v[1:-1]
    if v.startswith("["):
        return [value(x) for x in split_top(v[1:-1])]
    if v in ("true", "false"):
        return v == "true"
    if re.fullmatch(r"-?\d+", v):
        return int(v)
    return v


def parse_attr(body):
    out = {}
    for part in split_top(body):
        k, eq, v = part.partition("=")
        out[k.strip()] = value(v) if eq else True
    return out


def doc_paragraph(lines):
    """First paragraph of a `///` block, and its `Side:` line if any."""
    text = [re.sub(r"^\s*///\s?", "", l).rstrip() for l in lines]
    side = next((m.group(1) for t in text if (m := re.match(r"Side:\s*(\w+)", t))), None)
    text = [t for t in text if not t.startswith("Side:")]
    while text and not text[0]:
        text.pop(0)
    para = []
    for t in text:
        if not t:
            break
        para.append(t)
    return " ".join(para), side


def docs_above(lines, idx):
    """The contiguous `///` lines ending just above lines[idx] (attributes in between are skipped)."""
    j, out = idx - 1, []
    while j >= 0 and (lines[j].strip().startswith("///") or lines[j].strip().startswith("#[")):
        if lines[j].strip().startswith("///"):
            out.append(lines[j])
        j -= 1
    return out[::-1]


def clean_ty(t):
    t = jport_api.norm_ty(t)
    t = re.sub(r"&'\w+\s*", "&", t).replace("&mut", "&mut ").replace("&mut  ", "&mut ")
    return re.sub(r"\s+", " ", t).strip()


def parse_params(s):
    out = []
    for p in split_top(s):
        name, _, ty = p.partition(":")
        out.append("%s: %s" % (name.strip(), ty.strip()) if ty else p)
    return out


def read_fn(text, pos):
    """`fn name(params) -> ret` starting at pos: (name, params text, ret or None, end index)."""
    m = re.compile(r"fn\s+(\w+)\s*(?:<[^>(]*>)?\s*\(").match(text, pos)
    if not m:
        return None
    end = balanced(text, m.end() - 1, "(", ")")
    params = text[m.end():end - 1]
    tail = re.compile(r"\s*(?:->\s*(.+?))?\s*(?:where\b[^;{]*)?[;{]", re.S).match(text, end)
    ret = jport_api.norm_ty(tail.group(1)) if tail and tail.group(1) else None
    return m.group(1), params, ret, tail.end() if tail else end


def parse_hook_files(src):
    hooks = []
    for path in sorted(glob.glob(os.path.join(src, "crates/horizon-mod-vocab/src/hooks/*.rs"))):
        text = open(path, encoding="utf-8").read()
        lines = text.splitlines()
        for m in re.finditer(r"#\[hook\(", text):
            end = balanced(text, m.end() - 1, "(", ")")
            attrs = parse_attr(text[m.end():end - 1])
            fm = re.compile(r"\s*\]\s*(?:#\[[^\n]*\]\s*)*").match(text, end)
            fn = read_fn(text, fm.end() if fm else end)
            if not fn:
                continue
            line = text.count("\n", 0, m.start())
            doc, side = doc_paragraph(docs_above(lines, line))
            hooks.append({"name": fn[0], "attrs": attrs, "params": fn[1], "ret": fn[2], "doc": doc,
                          "file": os.path.relpath(path, src), "doc_side": side})
    return hooks


def parse_generated(text):
    """Trait methods and event structs of mod_api_generated.rs."""
    methods, events = {}, {}
    lines = text.splitlines()
    trait, i = None, 0
    for i, line in enumerate(lines):
        t = re.match(r"^pub trait (\w+)\b", line)
        if t:
            trait = t.group(1)
            continue
        if line.startswith("}"):
            trait = None
            continue
        if trait and re.match(r"^\s*fn \w+\(&self", line) and "doc(hidden)" not in (lines[i - 1] if i else ""):
            # the one-line method is joined with the following lines only when it wraps
            chunk = line if "{" in line else "\n".join(lines[i:i + 6])
            fn = read_fn(chunk, chunk.index("fn "))
            if not fn:
                continue
            name, params, ret, _ = fn
            ps = split_top(params)[1:]  # drop &self
            ev = next((p for p in ps if "Event" in p), "")
            host = next((p for p in ps if p is not ev), "")
            doc, side = doc_paragraph(docs_above(lines, i))
            methods[name] = {"trait": trait, "event_param": ev, "host_param": host, "ret": ret,
                             "side": side, "signature": "fn %s(&self%s)%s" % (
                                 name, "".join(", " + p for p in ps), " -> " + ret if ret else "")}
    for m in re.finditer(r"pub struct (\w+Event)\b[^{;]*\{", text):
        end = balanced(text, m.end() - 1, "{", "}")
        fields = []
        for f in split_top(text[m.end():end - 1]):
            f = re.sub(r"^(?:#\[[^\]]*\]\s*)*pub\s+", "", f)
            n, _, ty = f.partition(":")
            if ty:
                ty = clean_ty(ty)
                fields.append({"name": n.strip(), "type": ty, "written_back": ty.startswith("&mut ")})
        events[m.group(1)] = fields
    return methods, events


def event_name(ev_param):
    m = re.search(r"(\w+Event)\b", ev_param)
    return m.group(1) if m else ""


def derive(h, gen, events):
    a = h["attrs"]
    params = parse_params(h["params"])
    sig = {"receiver": None, "params": params, "ret": h["ret"]}
    e = {"name": h["name"], "version": a.get("version", 1), "target": a.get("target"),
         "side": a.get("side"), "cancellable": a.get("cancellable", False),
         "neoforge": a.get("neoforge"), "contract": a.get("contract"), "out": a.get("out"),
         "source": "catalog", "file": h["file"], "signature": sig, "doc": h["doc"]}
    for k in ("context", "scope", "key", "host", "paper", "fabric", "collect_validator",
              "answered_by", "prepared", "stack_count", "isolate", "owner"):
        if k in a:
            e[k] = a[k]
    g = gen.get(h["name"])
    if g:
        ev = event_name(g["event_param"])
        e["api"] = {"trait": g["trait"], "method": h["name"], "event": ev,
                    "host": g["host_param"].partition(":")[2].strip() or None, "returns": g["ret"], "out": a.get("out"),
                    "fields": events.get(ev, [])}
    return e


def parse_host_traits(src):
    helpers = []
    for path in sorted(glob.glob(os.path.join(src, "crates/horizon-mod-vocab/src/host/*.rs"))):
        text = open(path, encoding="utf-8").read()
        lines = text.splitlines()
        for tm in re.finditer(r"pub trait (\w+)\b[^{]*\{", text):
            kind = next((k for suf, k in HOST_KINDS if tm.group(1).endswith(suf)), None)
            if not kind or tm.group(1).endswith(("Backend", "BackendMut")):
                continue
            end = balanced(text, tm.end() - 1, "{", "}")
            for fm in re.finditer(r"(?m)^\s*fn\s", text[tm.end():end]):
                pos = tm.end() + fm.start() + fm.group(0).index("fn")
                fn = read_fn(text, pos)
                if not fn:
                    continue
                doc, side = doc_paragraph(docs_above(lines, text.count("\n", 0, pos)))
                params = split_top(fn[1])
                recv = params[0] if params and "self" in params[0].split(":")[0] else None
                helpers.append({
                    "name": fn[0], "target": "%s::%s" % (tm.group(1), fn[0]), "receiver_handle": None,
                    "source": "host", "host": kind, "side": side, "area": tm.group(1),
                    "file": os.path.relpath(path, src),
                    "signature": {"receiver": recv, "params": parse_params(", ".join(params[1:] if recv else params)),
                                  "ret": fn[2]},
                    "doc": doc})
    return helpers


def load_catalog(src, generated=None):
    gen_path = generated or jport_api.find_generated()
    gen, events = {}, {}
    if gen_path and os.path.isfile(gen_path):
        gen, events = parse_generated(open(gen_path, encoding="utf-8").read())
    hooks = [derive(h, gen, events) for h in parse_hook_files(src)]
    seen, uniq = set(), []
    for h in hooks:
        if h["name"] not in seen:
            seen.add(h["name"]); uniq.append(h)
    return {"horizon_commit": COMMIT, "hooks": uniq, "fragment_hooks": [],
            "helpers": parse_host_traits(src)}


def dump(cat, path):
    with open(path, "w", encoding="utf-8") as f:
        f.write('{"horizon_commit":%s,\n"hooks":[\n' % json.dumps(cat["horizon_commit"]))
        f.write(",\n".join(json.dumps(h, separators=(",", ":")) for h in cat["hooks"]))
        f.write('\n],\n"fragment_hooks":[\n')
        f.write(",\n".join(json.dumps(h, separators=(",", ":")) for h in cat["fragment_hooks"]))
        f.write('\n],\n"helpers":[\n')
        f.write(",\n".join(json.dumps(h, separators=(",", ":")) for h in cat["helpers"]))
        f.write("\n]}\n")


def show(cat, name):
    for h in cat["hooks"] + cat.get("fragment_hooks", []):
        if h["name"] == name:
            print(json.dumps(h, indent=2)); return 0
    for h in cat["helpers"]:
        if h["name"] == name:
            print(json.dumps(h, indent=2)); return 0
    print("no such hook: " + name, file=sys.stderr); return 1


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--src", default=os.environ.get("JPORT_HORIZON_SRC", DEFAULT_SRC))
    ap.add_argument("--out")
    ap.add_argument("--generated", help="mod_api_generated.rs (default: the newest in the launcher's native folder)")
    ap.add_argument("--show")
    a = ap.parse_args()
    here = os.path.dirname(os.path.abspath(__file__))
    if a.show and not a.out and os.path.isfile(os.path.join(here, "data/hooks.json")) and not os.path.isdir(a.src):
        cat = json.load(open(os.path.join(here, "data/hooks.json")))
    else:
        cat = load_catalog(a.src, a.generated)
    if a.out:
        dump(cat, a.out)
        n = len(cat["hooks"]); s = sum(1 for h in cat["hooks"] if h.get("api"))
        print("hooks %d, generated signatures %d (%.1f%%), helpers %d" % (
            n, s, 100.0 * s / max(n, 1), len(cat["helpers"])))
    if a.show:
        return show(cat, a.show)
    return 0


if __name__ == "__main__":
    sys.exit(main())
