# J3 prior art: what other projects did about Java mods (2026-11-26, researcher agent report)

**J3 prior art: what other projects did about Java mods and plugins**

Bottom line: no project reimplemented the Java mod interface without a JVM. Translation layers (Connector, Kilt) run only inside a real JVM on real Minecraft classes, and both are still beta or alpha. Scratch-built servers use their own plugin APIs. The only Rust host that ran Java mod or plugin code used an embedded JVM, at about 1 GB. Plan mode barred file writes, so `~/Developer/Tanush Coding/Horizon/outputs/java-mods-2026-11-26/J3-prior-art.md` was not written. Sources were read 2026-11-25/26 unless a date is given.

**Per project: what it does | runs foreign mods? | measured perf/RAM | lesson**

1. **Sinytra Connector** (Java).
   - What it does: remaps Fabric's intermediary names to Mojang's at load time, patches Mixins, fakes Fabric Loader, and needs Forgified Fabric API (FFAPI, a Fabric API port) on NeoForge.
   - Runs foreign mods: yes, Fabric mods on NeoForge. It is beta, with 27.6M Modrinth downloads, 767 stars and 161 open issues. 1.20.1 is end-of-life; it builds only for 1.21.1, 26.1.2 and 26.2.
   - Perf/RAM: no numbers found.
   - Lesson: third-party APIs need hand-written bridges (Connector Extras covers REI, JEI, TR Energy, TerraBlender). Every MC version means more work. It has no published coverage percentage.
   - My Probe sample: I ran the public Probe service on the top 100 Fabric-only Modrinth mods for 1.21.1.
     - 32 already have NeoForge builds, 17 were tested, and 51 returned HTTP 400 (meaning unclear, not used).
     - Of the 16 tested mods other than Fabric API, 12 loaded; modmenu, c2me-fabric, malilib and litematica failed.
     - "Loaded" is not "works". This is one sample on beta 17, results dated 2026-10, so low confidence.

2. **Kilt** (Java).
   - What it does: re-creates Forge's mod loader (FML) on Fabric Loader, remaps Forge names to Fabric's, and delivers the Forge API as Mixin patches built on Porting Lib.
   - Runs foreign mods: yes, Forge mods on Fabric. It is alpha on Modrinth and beta on CurseForge, with 271k downloads, 714 stars and 2 developers. It supports 1.20.1 and 1.21.1 only.
   - Perf/RAM: none.
   - Lesson: there is no coverage list anywhere. Create works only through the Fabric port, and the maintainers call Combatify and CookeyMod poor fits.
   - Predecessor: Patchwork is archived (2024-06), stuck at MC 1.16, 280 stars.

3. **Geyser + Floodgate** (Java).
   - What it does: translates Java protocol to Bedrock. Its custom item API v2 and custom block API convert definitions (components and block states) into Bedrock data.
   - Runs foreign mods: no. The Java server keeps all behaviour.
   - Perf/RAM: none found. It has 5,984 stars and 1.57M downloads.
   - Lesson: translate definitions and assets, not code. Item and component behaviour must match on both sides or they desync.

4. **Hydraulic and Rainbow** (Java).
   - What it does: Hydraulic is a Fabric/NeoForge server mod that converts a mod's block, item, armor and bow assets into a Bedrock resource pack. Rainbow is a client mod that generates Geyser mappings and packs.
   - Runs foreign mods: no.
   - Perf/RAM: none.
   - Lesson: both are "very early, not for production" or experimental (323 and 82 stars). No general entity or GUI conversion is shown, and block collision is still TODO.

5. **ViaVersion, ViaBackwards, ViaFabric, ViaProxy** (Java).
   - What it does: protocol translation only.
   - Runs foreign mods: no.
   - Perf/RAM: none. ViaVersion has 3.6M downloads and ViaFabric 2.2M.
   - Lesson: this is the mature kind of translation, and it never touches mod code. Valence and Azalea use it for multi-version support.

6. **Minestom** (Java).
   - What it does: a server library with no vanilla gameplay and no vanilla code.
   - Runs foreign mods: no. Its README says replacing Bukkit or Forge with it "will not work".
   - Perf/RAM: none.
   - Lesson: 3.3k stars with no ecosystem compatibility.

7. **Valence** (Rust).
   - What it does: a Bevy ECS framework for custom servers, with extensions written as Bevy plugins.
   - Runs foreign mods: no. It targets one MC version, and its last push was 2026-06.
   - Perf/RAM: none.
   - Lesson: a clean Rust ECS architecture did not buy mod compatibility.

8. **Feather** (Rust).
   - What it does: a Rust server with Quill plugins compiled to WASM, targeting 1.16.5.
   - Runs foreign mods: no.
   - Perf/RAM: its README claims 1M plugin-spawned entities, and about 40 MiB RAM at 500 players.
   - Lesson: stalled (last push 2024-04). Project claims, not independent benchmarks.

9. **Pumpkin** (Rust).
   - What it does: native Rust servers with a WASM plugin API (host v0.1 active, v0.2 unfinished) and a native dynamic-library API. Its AGENTS.md rules out Bukkit and Fabric loading in core.
   - Runs foreign mods: not in core. PatchBukkit adds Bukkit/Paper plugins.
   - Perf/RAM: none measured by me. It has 13.1k stars.
   - Lesson: compatibility arrived later as a separate plugin that embeds a JVM.

10. **PatchBukkit** (Rust and Java).
    - What it does: an embedded JVM boots a headless real Paper server, with CraftBukkit and NMS (Mojang server code) patched in. ByteBuddy hooks it, and Rust and Java talk over JNI and protobuf via the Java FFM API. It needs Java 25.
    - Runs foreign mods: yes, Bukkit/Paper plugins. It has 232 stars.
    - Perf/RAM: none published.
    - Lesson: its stated rule is "zero plugin-specific shims". It warns plugins touching internals may fail.
    - Related: FerrumMC (0 stars) is a prototype adding NeoForge mods to Pumpkin plus PatchBukkit. Its README says it is "not a claim of complete Bukkit or mod compatibility".

11. **Sunrise and UMCEKO `java-mods` branch** (Rust and Java; Sunrise is a fork of Horizon).
    - What it does: an optional embedded JVM hosts real NeoForge 26.3 jars on real NeoForge and Minecraft classes. Rust ports serve vanilla methods through bridges. Mod registries are exported into Rust tables at boot.
    - Runs foreign mods: yes. Mekanism 10.8, AE2, Refined Storage, Jade and about 140 libraries boot. Machines, energy, storage networks and mod GUIs work.
    - Perf/RAM: about 1.0 GB for the whole JVM (270 MB live heap, 140 MB metaspace, 640 MB heap cap) with Mekanism and AE2. Without a cap, G1 grew to 2.4 GB.
    - Lesson: gaps remain.
      - Mixins into Rust-owned code never fire (60 library mods aim at 306 vanilla classes).
      - Mod entities don't tick.
      - Mod worldgen and mod effects are missing.
      - Screens need a JVM on the client.
    - Upstream stance: the maintainer declined to merge it in `arismoko/horizon` #1465 (2026-11-06). In #2794 he and reservedbytes agreed any Java layer should be a native mod outside the engine, with generic, loader-neutral API points. #2794 moved to `sunrise-org/sunrise#1058` (2026-11-15), which I could not read.
    - Repo note: `arismoko/horizon` is the live repo. `not-exist/horizon` is a stub with 0 stars, and `horizon-rust/horizon` returns 404.
    - Sunrise: its README says Java mods "don't run: Sunrise has no Java".

12. **Azalea** (Rust).
    - What it does: a bot and client library with Bevy plugins, for MC 26.1 only.
    - Runs foreign mods: no. It does not follow semantic versioning and says many parts are unfinished.
    - Perf/RAM: none. It has 833 stars.
    - Lesson: it has no mod story and does not aim for one.

13. **Stevenarella and Leafish** (Rust).
    - What it does: clients with no mod system.
    - Runs foreign mods: no. Stevenarella has 1.5k stars. I did not find a Leafish repo.
    - Lesson: none beyond the above.

14. **Glowstone** (Java).
    - What it does: reimplements the Bukkit API.
    - Runs foreign mods: yes for Bukkit plugins, with caveats. Plugins relying on CraftBukkit or NMS internals fail.
    - Perf/RAM: none.
    - Lesson: even a deliberate API reimplementation stops at server internals.

15. **Cuberite** (C++).
    - What it does: Lua plugin API.
    - Runs foreign mods: no. Protocol support is 1.8 to 1.12.2 only.
    - Perf/RAM: its README claims compiled builds are 1.5-3x as fast.
    - Lesson: own plugin API, frozen version.

16. **Dragonfly** (Go, Bedrock).
    - 861 stars; I did not read how it handles plugins, so I have no finding on it.

17. **Eaglercraft and EaglerForge** (Java compiled to JS).
    - What it does: a JavaScript ModAPI patches TeaVM output.
    - Runs foreign mods: no. Forge jars are unsupported.
    - Perf/RAM: none.
    - Lesson: a hobby-scale, custom mod API.

18. **PojavLauncher, Zalith, MojoLauncher** (Java).
    - What it does: a real ARM JVM plus GL translation.
    - Runs foreign mods: yes, Forge and Fabric. Pojav is archived (2025-09); MojoLauncher is active.
    - Perf/RAM: Pojav's "unsupported" list includes Sodium-type mods, Iris and OptiFine. Modpack listings suggest 4 GB phones as a minimum and 6 GB or more as comfortable. Those are author claims, not benchmarks (low confidence).
    - Lesson: a real JVM gives mod compatibility, but the renderer is where it breaks.

19. **Quilt QSL, Architectury, Arclight/Mohist.**
    - QSL (Fabric API superset): last Modrinth update 2024-12.
    - Architectury (compile-time multi-loader layer): 110M downloads, active.
    - Arclight and Mohist (Bukkit API on mod loaders): reported unstable, with Overwrite-Mixin conflicts. These are hosting-blog sources only, so weak.

**What works in practice, ranked**
1. Authors ship native builds per loader. 32 of the top 100 Fabric-only mods already have NeoForge builds, and Sodium and Iris ship on NeoForge. Architectury (110M downloads) is the compile-time version of the same idea.
2. Data and asset translation with behaviour left to the host (Geyser, Hydraulic, Horizon's carry-over). It is shippable, but incomplete: no entities or GUIs.
3. An embedded real JVM with Rust owning the world (PatchBukkit, the UMCEKO fork). It runs real mods and plugins at about 1 GB. Mixin and entity-tick gaps remain.
4. Same-JVM translation layers (Connector). 12 of my 16 sampled mods loaded; it is beta, needs per-API bridges, and each MC version costs work.
5. A deliberate API reimplementation (Glowstone). It works for API-only plugins and fails on internals.
6. A host with its own plugin API (Minestom, Valence, Feather, Pumpkin, Cuberite). It works, but gives no foreign-mod compatibility.
7. Reverse loader layers (Kilt, Patchwork). Alpha at best, tiny teams, and one died at 1.16.

**Not verified:**
- `sunrise-org/sunrise#1058` and a Portizon repo (the Java/Fabric route the maintainer's reply says is on the roadmap).
- How Dragonfly handles plugins.
- Bedrock add-ons.
- The meaning of the 51 HTTP 400 results.
- Any Kilt coverage figure.

Searched: 13 web searches, about 25 sources read, in the earlier work.

Sources:
- https://github.com/Sinytra/Connector
- https://connector.sinytra.org/ (Probe results, 2026-10)
- https://github.com/KiltMC/Kilt
- https://github.com/PatchworkMC/patchwork-api (archived 2024-06)
- https://github.com/Pumpkin-MC/PatchBukkit/blob/master/ARCHITECTURE.md (2026-11-15)
- https://github.com/Solarspire/FerrumMC
- https://github.com/GeyserMC/Hydraulic
- https://github.com/GeyserMC/Rainbow
- https://github.com/arismoko/horizon/issues/1465 (2026-11-06)
- https://github.com/arismoko/horizon/issues/2794 (2026-11-10 to 2026-11-15)
- https://github.com/UMCEKO/horizon/blob/java-mods/docs/java-mods.md (2026-11)
- https://api.modrinth.com/v2/project/connector (also kilt, sodium, iris, architectury-api; 2026-11-25)
- https://pojavlauncherteam.github.io/MODS-UNSUPPORTED.html
- https://eaglerforge.github.io/EaglerForgeInjector/docs/architecture.html
