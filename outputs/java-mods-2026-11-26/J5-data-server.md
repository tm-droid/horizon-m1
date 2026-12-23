# J5 data-only and server-side routes (2026-11-26, researcher agent report)

J5 report. The file `~/Developer/Tanush Coding/Horizon/outputs/java-mods-2026-11-26/J5-data-server.md` was not written, because the session was read-only. Please save this text there.

## Verdict

Data-only routes already cover most "mod-like" resource packs, structure datapacks and shader packs. Server-side mods are the fastest way to get Carpet-style and Polymer-style content. They need a separate real Java Fabric server, because `horizon-launcher servers create` makes a Rust horizon-server that does not run Fabric jars.

## Ranked verdict (value to a Horizon player on an M1 Air with 8 GB)

1. **Plain resource packs, CTM/CIT, custom skies:** works today. Source: `docs/resource-packs.md` (42 of 50 rows work, 7 partly). Better Leaves has 22.0M downloads and Fast Better Grass 14.4M (Modrinth API, 2026-11-26).
2. **Structure and noise datapacks** (Tectonic, Dungeons and Taverns, Towns and Towers, Trek): they apply through the 26.3 upgrader. Sources: `docs/datapack-upgrade.md`, `docs/world-generation.md`. I scanned these packs: none of the top 20 use fabric/neoforge load conditions, and Tectonic adds 0 new biomes.
3. **Fabric server with server-only mods:** protocol-compatible but untested in Horizon.
   - Vanilla clients can join Fabric servers running server-only mods (https://wiki.fabricmc.net/community:serverside_mods, 2025-09-12).
   - 26.3 builds exist for Polymer 0.18.7 (2026-11-03), Polydex, Carpet (2026-09-18), Chunky, Lithium, Ledger and Fabric API 0.167.0 beta (Modrinth API). Fabric loader 0.20.1 supports 26.3 (https://meta.fabricmc.net/v2/versions/loader/26.3).
4. **Shader packs:** MakeUp UltraFast and BSL are confirmed running. Complementary, Photon, Bliss and Solas are not confirmed. Sources: `docs/research/makeup-packs-gpu-audit-2026-11-10.md`, `docs/cleanroom/provenance-log.md`.
5. **Worldgen datapacks that add biomes** (Terralith, Incendium, Nullscape): degraded locally, because Horizon drops a pack's new biomes (`docs/world-generation.md`). A Fabric server may avoid this (inference).
6. **Forge/NeoForge servers:** only if every server payload is optional. Source below.
7. **Code mods** (Create and similar): no route.

## Data-only routes: what loads today

- **Resource packs and server packs:**
  - Resource packs, CTM, CIT, ETF, EMF `.jem`/`.jpm` with animations, Fusion and Continuity formats all load (`docs/resource-packs.md`).
  - OptiFine `sky` and `color.properties` load (`crates/horizon-optifine/src/sky.rs`, `color.rs`).
  - Server resource packs are handled: prompt, 250 MiB limit, SHA-1, tested against a vanilla server with `tools/server_pack_e2e.py` (`docs/resource-packs.md`).
- **Polytone:** the clean-room crate reads colours, particles, overlay/sprite modifiers, creative tabs, and biome/dimension modifiers (`crates/horizon-polytone/src`). Coverage of the rest is unchecked.
- **Datapacks:**
  - The upgrader rewrites 26.2 packs to 26.3 (`docs/datapack-upgrade.md`).
  - Worldgen applies except a pack's new biomes (`docs/world-generation.md`).
  - Docs conflict: `docs/mod-browser.md` says the browser install runs functions, predicates and item modifiers, not yet recipes, loot, advancements or worldgen, and refuses worldgen-only packs such as Tectonic. Drop those into `<world>/datapacks` by hand.
- **Shader packs:**
  - A clean-room Iris/OptiFine loader supports 10 of 13 `iris.features` flags, including COMPUTE_SHADERS, SSBO and CUSTOM_IMAGES (`crates/horizon-shaders/src/macros.rs`). The 3 missing flags are CAN_DISABLE_WEATHER, TESSELLATION_SHADERS and TEXTURE_FILTERING.
  - It defines no `IS_IRIS` or `IRIS_FEATURE_*` macros (OQ-2, `docs/cleanroom/shader-packs-spec.md`).
  - My scan of the 26.3 files: Complementary, BSL, Photon, Solas, Bliss and Mellow ship compute shaders; Complementary also uses SSBO; MakeUp, Sildur's Vibrant and Miniature have none; no pack ships geometry or tessellation shaders.
  - The mod browser does not offer `shaders/`-format packs. Download them by hand into `shaderpacks/`.

## Download counts (Modrinth API, 2026-11-26)

- **Resource packs:** Fresh Animations 53.0M, Better Leaves 22.0M, Fast Better Grass 14.4M, Fullbright UB 12.7M, FA Extensions 12.2M, Dramatic Skys 11.7M, Default Dark Mode 8.5M.
- **Shaders:** Complementary Reimagined 74.0M (Unbound 48.2M), BSL 32.3M, Photon 29.7M, Solas 19.1M, Bliss 16.0M, MakeUp UltraFast 14.6M.
- **Datapacks:** VeinMiner 107.2M, Terralith 25.2M, Dungeons and Taverns 22.4M, Towns and Towers 19.1M, Tectonic 18.0M, Trek 12.9M, Incendium 10.7M, Nullscape 6.0M.
- **Format mods:** ETF 113.2M, EMF 107.3M, Continuity 81.2M, CIT Resewn 26.3M, Animatica 21.9M, Polytone 20.0M, Fusion 16.5M.
- **Catalogue sizes:** 38,715 resource packs (7,856 for 26.3), 1,193 shaders (447), 16,013 datapacks (3,406).

## Server-side counts (Modrinth facets, author-declared)

- 80,144 mods in total, 11,589 for 26.3.
- server=required with client=unsupported: 13,774 (3,320 for 26.3).
- server=required with client=optional: 1,901. Together 15,444, about 19% of all mods (3,648 for 26.3, about 31%).
- Plugins (project_type plugin, overlaps mods): 20,502 (4,269 for 26.3).
- Top server-side mods: VeinMiner 107M, CCME 42.5M, Lithostitched 26.2M, YUNG's Better series 17-24M each, ServerCore 19.4M. YUNG's API has no 26.3 build.
- Simple Voice Chat needs a client mod, so it is not usable. Server Translations and Vanilla Tweaks were not found on Modrinth under the slugs I tried, and I did not check LuckPerms on Fabric.

## Server-side routes (Polymer-style and Fabric with a vanilla client)

- **Polymer:** it is a library for server-side content that works for players without mods (https://modrinth.com/mod/polymer). Its "packed/all" build includes an AutoHost module that builds and sends the resource pack to clients. Horizon's server-resource-pack support (above) should handle that (inference, untested).
- **Risk with Fabric servers:** mods that add registry content (blocks, items, block entities, recipe serializers) can block vanilla clients (https://github.com/FabricMC/fabric/issues/3766, a 1.20.6 report). Polymer and PolyMc avoid this by mapping to vanilla.
- **Horizon's own docs** say "joins vanilla servers" (`docs/status.md`). They never mention Fabric servers, Polymer or ViaVersion.

## Protocol-compat options

- **NeoForge:** `NetworkRegistry.initializeOtherConnection` admits a vanilla-protocol client only if every registered payload is optional. Otherwise it disconnects with "You are trying to connect to a server that is running NeoForge" (https://github.com/neoforged/NeoForge/blob/main/src/main/java/net/neoforged/neoforge/network/registration/NetworkRegistry.java, read via `gh api` on 2026-11-26). Confidence: high.
- **Extended enums:** a server with extended enums in clientbound networking also disconnects vanilla clients (DeepWiki: https://deepwiki.com/search/08f0fab1-f303-40a4-9957-b74d9d69c5cc). Confidence: medium.
- **Legacy Forge:** not checked.
- **ViaVersion:** 5.12.0 (2026-09-18) added 26.3 client support, and 5.12.1 to 5.12.3 fix the 26.2 to 26.3 path (https://github.com/ViaVersion/ViaVersion/releases). ViaVersion alone lets a newer client join an older server (its README). ViaFabric 0.4.22 is alpha (Modrinth API), and I could not confirm 26.3-client support for it. Via cannot translate modded content (inference).
- **Online mode:** `play` needs a signed-in Microsoft account. Offline servers work with `~/Developer/Tanush Coding/Horizon/tools/play-offline.sh`, and LAN discovery is offline only (`docs/status.md`).

## Launcher server route (question 6)

- `servers create` takes `--name`, `--seed`, `--copy-world`, `--mode`, `--difficulty`, `--max-players`, `--open`, `--offline`, `--player`, `--version` and `--accept-eula` (`--help`, read-only).
- It makes a horizon-server. A vanilla server folder is imported as is (`docs/hosting.md`), but Fabric jars are not run.
- `servers list` shows none yet. The launcher's `instance create --loader fabric` is for client instances, not servers.
- **Route to try** (not run):
  1. Use the installed Temurin 25 (`/Library/Java/JavaVirtualMachines/temurin-25.jdk`).
  2. Run the Fabric 26.3 server launcher (installer 1.1.2) with Fabric API and Carpet, with `online-mode=false`.
  3. Join with `play-offline.sh`.
  4. A `-Xmx2G` server plus the ~1.3 GB client footprint on 8 GB is tight, so run one at a time.

## Top 5 data-format gaps (effort is my estimate)

1. **EMF/ETF random and variant models**, `nbt.*` rules, per-bone textures and block-entity animations. This covers the Fresh Animations family, about 70M. `docs/resource-packs.md` lists these as missing, and FA ships 28 `cem/*.properties` (my scan). Medium effort, since a rule parser exists in `random.rs`.
2. **Core shaders** beyond text, lines, sky and stars (#13218, "large" in `docs/resource-packs.md`). 7 of the top 40 26.3 resource packs ship `shaders/core`, including Fullbright UB 12.7M and Glowing Glints 8.0M. Large effort.
3. **Datapack new biomes:** Terralith has 95, Incendium 8, Nullscape 4 (my scan). Medium to large effort. Lifting the browser's worldgen-only refusal is small.
4. **OptiFine extras:** `optifine/anim` (Animatica), `lightmap` and `gui/container` are absent from `horizon-optifine` and the resource-packs table. Small effort for anim and lightmap, medium for GUI.
5. **Shader verification and polish:** Photon, Bliss, Solas, Complementary, the 3 missing flags and `IS_IRIS`. Medium effort, needs one-at-a-time GPU testing.

## Unverified

- Complementary, Photon, Bliss, Solas and Sildur's running in-game.
- The Fresh Animations breakage, inferred from docs and pack files, not from a run.
- Polymer's resource pack in Horizon, ViaFabric with a 26.3 client, and the legacy Forge handshake.
- Stay True (slug not found).
- A Fabric server alongside the client on 8 GB.

Searched: 6 web searches, 1 DeepWiki query, about 20 Modrinth/GitHub/Fabric-meta API batches, about 25 local source reads; about 14 sources read.

## Sources

- Modrinth API (search, project and version endpoints), queried 2026-11-26: https://api.modrinth.com/v2
- Fabric wiki, 2025-09-12: https://wiki.fabricmc.net/community:serverside_mods
- Fabric issue: https://github.com/FabricMC/fabric/issues/3766
- NeoForge source: https://github.com/neoforged/NeoForge/blob/main/src/main/java/net/neoforged/neoforge/network/registration/NetworkRegistry.java
- DeepWiki: https://deepwiki.com/search/08f0fab1-f303-40a4-9957-b74d9d69c5cc
- ViaVersion releases (5.12.0 on 2026-09-18, 5.12.3 on 2026-11-24): https://github.com/ViaVersion/ViaVersion/releases
- Polymer: https://modrinth.com/mod/polymer
- Fresh Animations: https://modrinth.com/resourcepack/fresh-animations
- Fabric meta: https://meta.fabricmc.net/v2/versions/loader/26.3
- Local research docs: `~/Developer/Tanush Coding/Horizon/docs/research/java-mods-j0-upstream-2026-11-26.md` and `makeup-packs-gpu-audit-2026-11-10.md`
- Local upstream docs and crates (`horizon-optifine`, `horizon-shaders`, `horizon-polytone`) under `~/Developer/Tanush Coding/Horizon/outputs/horizon-src-nightly/nightly-2026-11-22-f1bb66f`
- Scratch scans: `<scratchpad>`
