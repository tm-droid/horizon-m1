# J0: what upstream Horizon (f1bb66f) already does about Java mods (2026-11-26)

Source: upstream nightly f1bb66f (paths relative to the source root). Launcher installed here: 0.2.97.

## Bottom line
- The game runs no Java code and embeds no JVM. "Fabric and NeoForge jars do not run in Horizon: they target Minecraft's
  Java runtime, which Horizon does not have." (docs/modding/src/start/installing.md:20; docs/mod-browser.md:9). No deeper
  rationale exists. The only trace of a JVM host idea: docs/design/mod-api/block-entity-batching.md:136-137
  ("outside-engine JVM/language-host workstream", upstream issue #2794). No JNI anywhere.
- JVMs are used only outside the game: `prepare` (vanilla exporters/data generators on the player's own Minecraft),
  the dev-only NeoForge oracle (tools/neoforge_oracle.py), benches, and the launcher's real Java instances
  (Fabric/Quilt/Forge/NeoForge on Mojang's runtime: launcher/src/loaders.rs, java_launch.rs).

## Pack-port pipeline (docs/modpacks.md, crates/horizon-port-pack + -cli)
| Stage | Status |
|---|---|
| import (.mrpack, CurseForge zip, Prism/MultiMC, packwiz, modlist.json) | implemented (src/import.rs) |
| inventory + classify (jar metadata, class constant pools; never decompiles) | implemented; `events` lists NeoForge events a jar listens to + matching Horizon hooks |
| dependency order | design only |
| fetch jars (player's copies or Modrinth, hash checked) | implemented |
| carry-over: assets + data upgraded 1.21.1 -> 26.3, registrations -> content .hmod | implemented (carry.rs 4,099 lines + upgrader) |
| check (Works / Partly / Doesn't run; used by mod browser) | implemented |
| oracle (headless NeoForge 21.1.259 + exporter mod) + harness | data tier only |
| code port: one AI agent per mod writes a Rust native mod vs the oracle harness | DESIGN ONLY (modpacks.md:839-856); no agent code |
| coverage report | implemented |
`modpack port` = import + fetch + carry + report, no agent. `modpack play` runs the game with `--dev-mod <carried .hmod>`.

## Mod API surface (what a Fabric-style API maps to)
- 752 hook files in crates/horizon-mod-vocab/src/hooks/, named after NeoForge events; Fabric events matched via `fabric` keys.
  Families: HUD/GUI layers, tooltips, toasts, boss bar; screens/menus; render (level stage, frame, hand, fog, living/player,
  name tags, entity renderers, pipelines, models, particles, atlases, camera, shader params); keys/input; world/gameplay
  (block, entity, player, level tick, loot, brewing, ...); networking (typed payloads only, no raw packets); config (mod settings);
  registries (blocks, items, fluids, effects, entity types, block entities, dimensions, particles, menus, ...); capabilities.
- Client modules: hud_layout, key_mapping, widgets, entity_renderers, particles, fog, camera, keyframe_animation.
- Mod kinds: content .hmod (data), native .hmod (Rust vs prebuilt game, full rights), wasm .hmod (sandboxed, same API).
  "Mixins" = Rust `[[native.mixin]]` patch points (launcher/src/native_mods/mixins_patch.rs).
- docs/fabric-ledger.md (1,603 lines): Fabric API coverage per module, "not a promise of binary or source compatibility".
  Gaps: synced registries/remap callbacks, arbitrary model plugins, Fabric resource-conditions schema, API lookup composition,
  programmatic biome modifications, datagen, serialization extensions, dimension attribute events, raw packets.

## Data formats loaded directly
Resource packs (models, blockstates, item defs, fonts, sounds, lang, particles, sky, colours, trims, GUI sprites, atlases;
core shaders partial), OptiFine CTM/CIT/random+emissive entity textures, ETF, EMF .jem CEM, Fusion, Continuity
(crates/horizon-optifine), Polytone (clean-room), shader packs (clean-room spec, crates/horizon-shaders), .hshader WGSL,
datapacks with upgrader (neoforge:conditions yes, Fabric conditions no).

## Licence stance (modpacks.md:126-154)
Pipeline runs locally on jars the player owns; ports stay local. Publishing only with a licence allowing derivatives or
written permission; ND/NC never. Clean room: no decompiling/reading/quoting mod code; ports from observed behaviour,
the mod's data and public docs. "Engineering policy, not legal advice."

## Measured (upstream, Mac mini M4 Pro, loaded machine)
- 6 data-tier mods, RD 8: Horizon 122 fps vs NeoForge 72; world 16.2 s vs 50.0 s. RD 16: 90 vs 25 fps. Footprint vanilla
  ~1.29 GB, +6 mods ~1.8 GB. 40 mods vs NeoForge -Xmx2G: footprint 2,445 vs 3,304 MB, 93-233 vs 27-62 fps.
- End to end 2026-10-22: ATM10 42 mods carried, all "Partly" (their Java code, block entities, entities and Mixins don't
  come along); 333 not yet, 121 not needed.

## What a player on launcher 0.2.97 can use today
`modpack import|port|play`, `mods search|install` (Modrinth, verdict per mod; carry-over only for MC >= 1.21),
resource/shader/data packs incl. OptiFine formats, native/wasm .hmod mods. A separate real Java instance (Fabric etc.) via
`instance create --minecraft <ver>` + `java install`.
