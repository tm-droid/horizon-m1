"""jport port: scaffold a Horizon trait mod from a Java mod's plan, and brief an agent to finish it.

The scaffold is what `cargo horizon-mod new --template native` writes (the bundle's
`horizon-mod.toml` with the `[native]` pins, a flat Cargo package whose `src/lib.rs` is one `#[mod_api::horizon_mod] impl Hooks`), plus
one commented stub per Horizon hook the plan maps a Java feature to. It compiles as written
(stubs are `todo!`) and fails `jport verify` until its JPORT-TODO markers
are gone, so an unfinished port never passes for a finished one.

BRIEF.md tells the agent (or a person) what the Java mod does, where each feature lands in
Horizon, which hook signatures to implement, how the licence lets it use the mod's source, and
how to check the work. `--agent` runs Claude Code headless on it, limited to editing the port
and running `jport verify`.
"""
from __future__ import annotations

import json
import re
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

import jport_plan
import jport_verify

HERE = Path(__file__).resolve().parent
HORIZON_COMMIT = "f1bb66f353cf67f2aa4665293fc75c8d91186fc7"
MIXINS_COMMIT = "e59da9094f0c2fdda6c627fe9eff22dec6a906f0"


def rust_id(mod_id: str) -> str:
    rid = re.sub(r"[^a-z0-9_]", "_", mod_id.lower()).strip("_") or "mod"
    return ("m_" + rid) if rid[0].isdigit() else rid[:64]


def _hook_info(name: str, catalog: dict) -> dict:
    h = catalog.get(name, {})
    api = h.get("api") or {}
    return {"name": name, "method": api.get("method") or name, "event": api.get("event") or "",
            "trait": h.get("trait") or api.get("trait") or "Hooks",
            "signature": h.get("trait_signature") or "",
            "doc": (h.get("doc") or "").strip(), "neoforge": h.get("neoforge") or "",
            "side": h.get("side") or "", "cancellable": h.get("cancellable"), "contract": h.get("contract"),
            "fields": [f"{f['name']}: {f['type']}" + (" (written back)" if f.get("written_back") else "")
                       for f in api.get("fields", [])]}


def mapped_hooks(plan: dict, catalog: dict) -> list[dict]:
    seen, out = set(), []
    for f in plan["features"]:
        for h in f.get("hooks", []):
            if h not in seen:
                seen.add(h)
                info = _hook_info(h, catalog)
                info["for"] = f["name"]
                out.append(info)
    return out


def lib_rs(plan: dict, hooks: list[dict]) -> str:
    stubs, other = [], []
    for h in hooks:
        doc = h["doc"].split(". ")[0].splitlines()[0] if h["doc"] else ""
        if h["trait"] == "Hooks" and h["signature"]:
            stubs.append(f"    // JPORT-TODO {h['name']}: for `{h['for'][:80]}`. {doc}\n"
                         f"    {h['signature']} {{\n        todo!(\"JPORT-TODO {h['name']}\")\n    }}")
        else:  # scoped parts (BlockPart, ItemPart…) are attached through the registrar: see BRIEF.md
            other.append(f"// JPORT-TODO {h['name']} ({h['trait']}): {h['signature'] or h['method']}")
    body = "\n\n".join(stubs) or "    // JPORT-TODO: no Horizon hook is mapped yet; see BRIEF.md."
    return f'''//! {plan["name"]} for Horizon: a native mod ported from the Java mod `{plan["id"]}` {plan.get("version") or ""}.
//! Ported with tools/jport (BRIEF.md). Licence of the original: {plan["licence"]["licence"]}.
#[allow(unused_imports)]
use mod_api::*;

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {{
{body}
}}
''' + ("\n" + "\n".join(other) + "\n" if other else "")


def sides(hooks: list[dict]) -> str:
    found = {(h["side"] or "").lower() for h in hooks} - {""}
    return found.pop() if len(found) == 1 and next(iter(found)) in ("client", "server") else "both"


def manifest(plan: dict, mid: str, hooks: list[dict]) -> str:
    desc = (plan.get("description") or "").replace('"', "'").splitlines()[0] if plan.get("description") else ""
    return "\n".join([
        f"# {plan['name']}: ported from the Java mod `{plan['id']}` by tools/jport.",
        "# Build: horizon-launcher native-build <this folder> --instance <throwaway instance> --trust-native-code",
        f'id = "{mid}"', f"name = {json.dumps(plan['name'])}", f'version = "{plan.get("version") or "0.1.0"}"',
        f'description = "{desc}"', "authors = []", 'api = "0.2"', f'side = "{sides(hooks)}"',
        'capabilities = ["registries"]', "", "[native]", 'game = "26.3"',
        f'horizon = "{HORIZON_COMMIT}"', f'mixins = "{MIXINS_COMMIT}"', ""])


def copy_reference(jar: Path, dest: Path) -> list[str]:
    """Lang files and default configs: data the port reuses (translation keys, defaults)."""
    got = []
    with zipfile.ZipFile(jar) as z:
        for n in z.namelist():
            if re.match(r"assets/[^/]+/lang/(en_us|en_gb)\.json$", n) or re.match(r"(config|defaults?)/[^/]+\.(json5?|toml|properties)$", n):
                to = dest / n
                to.parent.mkdir(parents=True, exist_ok=True)
                to.write_bytes(z.read(n))
                got.append(n)
    return got


def brief(plan: dict, analysis: dict, hooks: list[dict], refs: list[str],
          mid: str, source: Path | None, src_root: Path) -> str:
    lic = plan["licence"]
    m = analysis.get("mod", {})
    feat_rows = "\n".join(
        f"| {f['kind']} | `{f['name'][:90]}` | {f['status']} | {', '.join(f.get('hooks') or f.get('registrar') or f.get('rust_targets') or []) or '-'} | {f.get('note', '')[:120]} |"
        for f in plan["features"]) or "| - | - | - | - | - |"
    hook_docs = "\n\n".join(
        f"### `{h['name']}` ({h['trait']}, {h['contract'] or 'listen'})\nFor: `{h['for']}`. Side: {h['side'] or '?'}. "
        f"NeoForge: {h['neoforge'] or '-'}.\n\n"
        + (f"```rust\n{h['signature']}\n```\n" if h["signature"] else "")
        + (f"Event fields: {', '.join(map(str, h['fields']))}\n\n" if h["fields"] else "")
        + (h["doc"][:800] + "\n" if h["doc"] else "")
        for h in hooks) or "None mapped: find the hooks in the catalog (below) or list the feature in PORT.md."
    if lic["source_assisted"] and source:
        lic_md = (f"The licence ({lic['licence']}) allows a port that follows the source. The mod's source is at "
                  f"`{source}`: read it to match behaviour exactly. Keep the original licence and credit in the port's "
                  f"lib.rs header.")
    elif lic["source_assisted"]:
        lic_md = (f"The licence ({lic['licence']}) allows following the published source ({plan.get('sources') or 'not listed'}), "
                  "but no checkout was given. Port from the mod's description, docs, lang and config files. "
                  "Do not decompile the jar.")
    else:
        lic_md = (f"The licence ({lic['licence']}) does not allow derivatives, or is unknown: write a clean-room port from "
                  "behaviour only (description, lang and config files, what players see). Never read or decompile the "
                  "mod's code. Keep the port local: never publish it.")
    vcmd = f"python3 {HERE / 'jport.py'} verify ."
    import jport_api
    gen = jport_api.find_generated()
    gen_hint = str(gen) if gen else "mod_api_generated.rs in the game build's OUT_DIR; grep it for `pub fn dispatch_`"
    return f"""# Port brief: {plan['name']} (`{plan['id']}` {plan.get('version') or ''})

You are porting a Java Minecraft mod to Horizon, a native Rust rewrite of Minecraft 26.3. The port is a
**trait mod**: a Rust package (`bundle/`: `horizon-mod.toml`, `Cargo.toml`, `src/lib.rs`) with one `#[mod_api::horizon_mod] impl Hooks for Mod`, built by
the launcher. Java code cannot run here; rewrite the mod's behaviour against Horizon's `mod_api` (the `horizon-mod-api` SDK crate).

## The Java mod
- Loader: {plan.get('loader')} · Minecraft {plan.get('mc_version') or '?'} · environment: {plan.get('environment') or '?'} · names: {plan.get('names') or '?'}
- Description: {(m.get('description') or '').strip()[:600] or '-'}
- Homepage / source: {plan.get('sources') or '-'}
- jport verdict: **{plan['status']}**, coverage score {plan['score']:.2f}

## Licence rule
{lic_md}

## Features and where they land
| Kind | Java | Status | Horizon | Note |
|---|---|---|---|---|
{feat_rows}

`missing` features have no Horizon hook. Do not fake them. Either use a nearby hook that gives the same
result for players, leave the feature out and list it
in PORT.md under "Not ported".

## Hooks to implement (the stubs in `bundle/src/lib.rs`)
{hook_docs}

## Raw targets
A raw target is not a stable hook point and the new package format has no `[[injection]]` table: list such features in PORT.md "Not ported".

## Reference data copied from the jar (`reference/`)
{chr(10).join('- ' + r for r in refs) or '- none'}

Reuse the lang keys for any text the port shows (`Text::tr` / translatable text), never hardcoded English.
Lang files go to `bundle/assets/{mid}/lang/en_us.json`. Config options become mod settings: read them with `host.setting("{mid}", key)` (`Host::set_setting` writes; the `setting_changed` hook fires when the player changes one) with the same defaults; key bindings use the `key` hook and `host.mod_key` so players can rebind them.

## Horizon source (read-only)
`{src_root}`: the API is the `horizon-mod-api` crate (`crates/horizon-mod-api`), the traits are generated
from `crates/horizon-mod-vocab`; docs in `docs/modding/src/how-to/native-mods/`. Hook catalog: `{HERE / 'data' / 'hooks.json'}`.
Host types: `ClientHost`, `ServerHost`, `DataLoadContext`; `&dyn ClientHost` etc. are the first hook argument.

## Behaviour tests (required)
Write `#[cfg(test)] mod tests` in `src/lib.rs`. `jport verify --test` enables the SDK's `testing` feature for you
(`mod_api::testing`: `with_mods`, `FakeHost`, see `docs/modding/src/concepts/testing.md`; signatures: `{gen_hint}`).
Run each hook the way the game does, through `mod_api::dispatch_<hook>(host, call…)` (hidden helpers; event
structs are `#[non_exhaustive]`: never build one). Install the mod with `mod_api::testing::with_mods(mods, |..| ..)`.
Text: `Text::plain()` gives the string to assert on. Pattern: `crates/horizon-mod-api/tests/*.rs`.
Colours "as `rgba` packs it" (tooltip lines) are `u32::from_le_bytes([r, g, b, a])`: red in the low byte, so
vanilla gray is `0xFFAA_AAAA`, not `0xAAAA_AAFF`; `u32::MAX` keeps the text's own. Assert such a colour by its bytes.
Expected values come from the Java mod's documented, observable behaviour (its description, lang strings,
config defaults, screenshots), written down BEFORE you run the test, never copied from what your code prints.
Cover the normal case, an edge case (full durability, unbreakable, empty stack, a config toggle off) and the
"does nothing" case. In PORT.md list each test and the Java behaviour it pins.

## Done means
1. Every JPORT-TODO is gone from `bundle/` (implemented, or the feature moved to PORT.md "Not ported").
2. `{vcmd}` prints OK, and `{vcmd} --test` passes (it stages the package and runs `cargo test` on it; at least one test must run).
3. PORT.md lists: each Java feature → what the port does, what is not ported and why, and how to test it in game.
4. Use only crates already in the SDK's Cargo.lock. Edit only files inside this port folder.
"""


def run(args, catalog: dict) -> int:
    jar = Path(args.jar).resolve()
    import jport
    analysis = jport.analyze(jar)
    plan = jport_plan.plan(analysis, jport_plan.load_maps(), catalog)
    if plan["status"] in ("builtin", "native-mod", "library", "not-needed"):
        print(f"{plan['id']}: {plan['status']}: {(plan['builtin'] or {}).get('by') or (plan['builtin'] or {}).get('note') or 'nothing to port'}")
        return 0
    mid = rust_id(plan["id"])
    port = Path(args.out).resolve() / mid
    if port.exists():
        if not args.force:
            print(f"{port} exists (use --force to replace it)", file=sys.stderr)
            return 1
        shutil.rmtree(port)
    (port / "bundle/src").mkdir(parents=True)
    hooks = mapped_hooks(plan, catalog)
    (port / "bundle/horizon-mod.toml").write_text(manifest(plan, mid, hooks))
    (port / "bundle/Cargo.toml").write_text(
        f'[package]\nname = "mod-{mid.replace("_", "-")}"\nversion = "{plan.get("version") or "0.1.0"}"\nedition = "2024"\n\n'
        f"[dependencies]\n# Fetched into .horizon/sdk/ by `cargo horizon-mod`; the launcher builds against its own copy.\n{jport_verify.API_DEP}\n")
    (port / "bundle/src/lib.rs").write_text(lib_rs(plan, hooks))
    (port / "bundle/assets" / mid / "lang").mkdir(parents=True)
    (port / "bundle/data").mkdir()
    (port / "bundle/.gitignore").write_text("/target\n/.horizon\n")
    refs = copy_reference(jar, port / "reference")
    source = Path(args.source).resolve() if args.source else None
    if source and not plan["licence"]["source_assisted"]:
        print(f"note: {plan['licence']['licence']} does not allow following the source; --source ignored", file=sys.stderr)
        source = None
    (port / "plan.json").write_text(json.dumps(plan, indent=1))
    (port / "BRIEF.md").write_text(brief(plan, analysis, hooks, refs, mid, source, jport_verify.DEFAULT_SRC))
    print(f"scaffold: {port}  ({len(hooks)} hook stubs, {len(refs)} reference files)")
    if not args.agent:
        print(f"next: finish bundle/src/lib.rs per BRIEF.md, then: python3 {HERE / 'jport.py'} verify {port}")
        return 0
    return run_agent(port, source, args.model, args.max_turns)


def run_agent(port: Path, source: Path | None, model: str, max_turns: int) -> int:
    claude = shutil.which("claude")
    if not claude:
        print("claude CLI not on PATH; run the brief by hand", file=sys.stderr)
        return 1
    jport = HERE / "jport.py"
    tools = ["Read", "Write", "Edit", "Glob", "Grep", f"Bash(python3 {jport} verify:*)"]
    cmd = [claude, "-p", "Port this mod: follow BRIEF.md in the current folder exactly, then report what you did "
           "and what is not ported.", "--model", model, "--max-turns", str(max_turns),
           "--permission-mode", "acceptEdits", "--allowedTools", ",".join(tools),
           "--add-dir", str(jport_verify.DEFAULT_SRC), "--add-dir", str(HERE / "data")]
    if source:
        cmd += ["--add-dir", str(source)]
    import jport_api
    gen = jport_api.find_generated()
    if gen:
        cmd += ["--add-dir", str(gen.parent)]  # the generated dispatch_<hook> signatures
    print(f"agent: {model}, up to {max_turns} turns; log: {port / 'agent.log'}")
    with open(port / "agent.log", "w") as log:
        p = subprocess.run(cmd, cwd=port, stdout=log, stderr=subprocess.STDOUT)
    res = jport_verify.verify(port, _catalog())
    print(jport_verify.format_result(res))
    return 0 if res["ok"] else 1


def _catalog() -> dict:
    import jport
    return jport.load_catalog()
