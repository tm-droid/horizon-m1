# R2a sunrise java-mods layer (forge/ari) and iaxivers bridge (2026-11-26, researcher agent report)

# R2a final report: Sunrise Java-mods layer (2026-11-26)

No file was written, because plan mode blocked edits. I ran no new searches for this message.

## 1. Where the layer lives
- **sunrise-org/sunrise, branch `java-mods`:** head c2a2acb5e (2026-11-06). Its merge base with Sunrise main is 41f822b65 (2026-11-06), and it has 135 commits of its own.
- **sunrise-org/sunrise, branch `forge/ari`:** head d56f2bb85 (2026-11-13, "Forge layer: batch fixes"). This is the newest NeoForge work, and it is the port onto arismoko's main (#37). There are 188 `forge/*` branches. The newest, `forge/ari-C-178` (9e0c1def), is also 2026-11-13.
- **Spec branch:** `docs/java-mods-specs`.
- **UMCEKO/horizon:** `gh api repos/UMCEKO/horizon` returns full_name sunrise-org/sunrise, so it redirects to the same repo. The tracker texts say "UMCEKO/horizon", which is the old name. The `java-mods` head is identical (c2a2acb5e).
- **sunrise-org/horizon:** not checked.
- **A separate Fabric bridge:** iaxivers/horizon-java-bridge, branch `java-bridge`, head 99e8ba80 (2026-11-09). It is a fork of horizon-rust, MIT, with a release tag `java-mods` (Linux and Windows binaries).
- **Status:** Sunrise closed #1058, #326, #491 and #747 on 2026-11-22. arismoko's reason was "no longer pursuing Forge or NeoForge", and #3587 had removed the injection points that the "land as a native mod" plan needed. There are no open JVM PRs. Sunrise main has none of this code.

## 2. Architecture
- **It is an engine patch, not a native mod.** `horizon-java-host` is an engine crate that depends only on `horizon-core` and `horizon-world`.
  - It is built behind a cargo feature, `--features java-mods`, and is off unless `HORIZON_JAVA_RUN` is set.
  - `horizon-client` depends on it only under that feature. The `horizon-client` to `horizon-port-pack` edge also exists only under the feature.
  - The shims `java_hooks*.rs` compile always and do nothing when the feature is off.
  - The "native mod" relocation (#1058) was planned but never built.
- **Rust side:** `crates/horizon-java-host` (`lib.rs`, `bridge.rs`, `wire.rs`, `shapes.rs`, `entity_facts.rs`, `routes.rs`). The `java_bridges!` macro serves vanilla methods from Rust. Game-side code is `crates/horizon-client/src/game/java_*.rs` (`game/java/` on `forge/ari`). The launcher has `launcher/src/java_mods*.rs`.
- **JVM:**
  - It is created in-process through jni 0.21.1 with the `invocation` feature, on a "Java mods" thread.
  - Heap is `-Xmx640m -XX:+UseCompactObjectHeaders`, and the JVM is JDK 25.
  - NeoForge 26.3.0.101 (FML) runs the real Minecraft classes from the player's own jar.
- **Java side:** `mods/horizon/src/java-mods-host/` holds `Boot`, `GameBridge`, `ServerView`, `ClientBridge`, `BootFacts`, `ItemCode`, `BlockEntities`, `Menus`, `Recorder` and a mixin set. `BridgeProcessor` is an FML class processor that makes the `java_bridges!` methods jump to Rust.
- **Threads:** the JVM, the server thread, the window thread, a "Java client" worker and a Java "Render thread". `GameBridge.LOCK` serializes calls. Rust-to-Java calls go through `Host.dispatch` (op index plus a direct buffer), about 100 ns.
- **Who owns what:** Rust owns the world, ticks and all rendering. Java gets per-call "views": a real `ServerLevel`, `ServerPlayer` and `MinecraftServer` built without a world and filled from Horizon for each call. There is also a real `Minecraft` without a window that is fed only by packets.
- **Rendering path:** HUD, screens, block-entity renderers and world draws run on a recording GPU in Java. Rust records the draw calls and replays them every frame. Rust never calls Java on the render path.
- **Content flow:** mod blocks and items are exported by the boot and carried into content mods under `.horizon-cache/java-mods/<fingerprint>/`.
- **Tooling:** `tools/java_mods.py` (`build`, `install`, `launch`, `bridges`, `libraries`, `fetch`, `surface`) and `horizon-launcher java-mods`.

## 3. What runs today, and the gaps
- **Done:**
  - mod loading and registries, data packs and recipes
  - item use and block break (NeoForge event order)
  - block entities with chunk load and unload
  - hoppers
  - menus and screens
  - HUD
  - block-entity renderers (sampled over 8 ticks and fitted as constant, linear or sine)
  - creative tabs, tooltips, mod item components on the wire, key mappings
  - LAN and dedicated server, with a Java client per player
- **Mods named in docs:** Mekanism and AE2 (on a fresh world; Mekanism's N radial menu works). Commits and specs also name Refined Storage, Jade, Building Gadgets 2, Lootr, Waystones, Traveler's Backpack, Carry On and Clumps, but I did not confirm all of them end to end.
- **Library mods:** `java_mods.py libraries --top 150` boots the top library mods together with a real server start and one tick. It is a boot check, not gameplay.
- **Mod versions** are not published.
- **Gaps (docs "Not yet" and #36, all W-lanes unchecked except W5 SPEC-1 to 5 and SPEC-9):**
  - mod entities do not tick
  - no mod particles or fluids
  - no mod worldgen features
  - no custom sky or weather
  - camera, FOV and fog events missing
  - commands, chat and toasts missing
  - JEI/EMI additions to vanilla screens partial
  - 3D pictures in screens, and mods' own shaders and pipelines, draw nothing
  - mixins into vanilla code that Rust runs never fire (60 library mods aim at 306 vanilla classes)
  - mods' redirects inside bridged methods are skipped
  - game rules, world border and scoreboard are vanilla defaults in Java
  - only the acting player has a view
  - mod blocks hear of changes after Horizon's update cascade

## 4. Measured perf and RAM
- **Sunrise docs:**
  - Mekanism and AE2 on a fresh world: about 270 MB live heap, 140 MB metaspace, about 1.0 GB for the whole JVM.
  - With no heap cap, G1 grew to 2.4 GB while data packs loaded, which is why the 640 MB cap exists.
  - Other numbers: 1024 cables mesh in 54 ms on the Java thread versus 0.1 ms on the window thread.
  - There are no fps, boot-time or screenshot numbers.
- **Fabric bridge perf doc (2026-11-05, 2-core Linux, llvmpipe):**

| Setup | RSS | Start to joined |
|---|---|---|
| Vanilla Horizon | 1.49 GB | 10 s |
| Fabric API alone | 2.26 GB | 43-47 s |
| 81-jar pack | 4.0-4.4 GB | 182-209 s |

  - The 81-jar pack had a server tick average of 114-155 ms. Vanilla was 11.5 ms.
  - The feature switched off costs nothing measurable.
- **Mac M4 Pro numbers** (from our earlier J0 note) are for upstream's data-tier mods, not this layer.

## 5. Licence
- **Sunrise main:** PolyForm Shield 1.0.0 plus "Sunrise Additional Terms 1.0" (noncompete; forks must be free, public source, same terms, unofficial). GitHub shows NOASSERTION because of this. Only code up to commit de8b4e2526 (2026-11-15 18:21) stays MIT, in `LICENSES/MIT-Horizon.txt`. It is not LGPL, and post-de8b4e2 code cannot go into our LGPL fork.
- **`java-mods` and `forge/ari`:** LICENSE is MIT, "Copyright (c) 2026 Ludovic Marie and the Horizon contributors". The iaxivers bridge is also MIT.
- **Upstream horizon-rust** moved from MIT to LGPL-3.0-or-later on 2026-11-15 (not-exist/horizon commit fb1135c6, #17111). Our fork is LGPL-3.0, so the MIT branches can be merged. Keep the MIT notices on those files.
- I did not check per-file licences on `forge/*`.
- Contributors' clean-room rule: never read NeoForge or FML source, only `javap` and traces. Running unchanged NeoForge jars is allowed by the LGPL.

## 6. Base commits and distance
- **Relation to f1bb66f:** it is a fork, not a squash. Sunrise main (5df517d41, 2026-11-25) does not contain f1bb66f.
  - The two lines share full history up to merge base 4dc6455d4 (2026-11-15 16:40, PR #4755).
  - Sunrise main is 13,679 commits past that base.
  - After it, horizon-rust (PR numbers around #16-19k) and Sunrise (#4-5.7k, "carry(...)" commits) diverged.
  - A Sunrise commit search for the bee/hive message and #19477 found nothing.
  - The closest Sunrise commits to f1bb66f (2026-11-22 14:54:23Z) are ae1c8fd03 (14:47:10Z, "debt p3-81: initialize Criterion::player in player_kill_credit_tests") before it and 99bb019a6 (14:56:26Z, "gpu culling: the Params layout test names the tree offset the padding became") after it.
- **`forge/ari`:** base 26dfc64b9 (2026-11-10), merge base with Sunrise main. It is an ancestor of f1bb66f. f1bb66f is 12,334 commits ahead and 0 behind. `forge/ari` has 373 commits of its own that f1bb66f lacks.
- **`java-mods`:** base 41f822b65 (2026-11-06), also an ancestor. f1bb66f is 28,684 commits ahead (merges included). It has 135 own commits.
- **Arismoko main:** `forge/ari` was ported onto it on 2026-11-10. horizon-rust merged arismoko's mod API on 2026-11-15 (#16941). Our tree already has that mod API, which is why `forge/ari` is the closest match.
- **iaxivers bridge:** merge base 41d5649ed (2026-11-05).

## 7. Effort on our M1 build, and blockers
- **Recommended path:**
  1. **Spike, 1-2 days.** Build `forge/ari` unchanged on the M1 with JDK 25 aarch64, then boot one small NeoForge 26.3 mod. This is the gate for everything else.
  2. **Port into the fork, about 1-3 weeks.** Bring in `crates/horizon-java-host`, `game/java/*`, `tools/java_mods.py`, `mods/horizon/src/java-mods-host` and `launcher/src/java_mods*`. Resolve conflicts against about 12k newer upstream commits. Keep it a cargo feature, off by default.
- **Blockers and risks:**
  - macOS and Apple Silicon are untested by upstream. The docs say "untested there" for the launcher paths.
  - An in-process JVM next to winit and Metal (Cocoa main thread, AWT headless, libjvm path, `DYLD_LIBRARY_PATH`) is unproven.
  - `jni` `invocation` links libjvm at build time and needs `JAVA_HOME`. The Fabric bridge avoids that with `libloading`.
  - Upstream's build environment is Linux, using `nix-shell` and the parity workflow.
  - The branch is frozen and Sunrise has dropped support. No maintainer will help, and 373 commits would be unmaintained.
  - Mod coverage is big-machine oriented (Mekanism, AE2). Gaps in section 3 stay unless we build them.
  - RAM is tight: the JVM is about 1.0 GB on top of about 1.3-1.5 GB for the game on an 8 GB machine.
  - Our fork's file layout may differ from `forge/ari`'s, so the hook shims need hand-merging.
  - The first launch waits on content generation.
- **Fabric alternative:** the iaxivers bridge has broader mod coverage (39 of the top 60 Fabric mods) and `libloading`. It is Linux and Windows only, has an older base (2026-11-05) and a huge doc (java-bridge.md, 316 KB), and has an owner gate that must be stripped. It is a similar effort, and Fabric API alone adds about 0.8 GB of RSS.
- **Not verified:** anything on Apple Silicon; whether `forge/ari` builds or passes its tests today (I did not build it); the content of horizon-rust#10216 (repo returns 404); the sunrise-org/horizon repo.

Sources, 2026-11-26 reads:
- https://github.com/sunrise-org/sunrise/blob/java-mods/docs/java-mods.md (c2a2acb, 2026-11-06)
- https://github.com/sunrise-org/sunrise/blob/java-mods/docs/java-mods-map.md
- https://github.com/sunrise-org/sunrise/tree/forge/ari (d56f2bb85, 2026-11-13)
- https://github.com/sunrise-org/sunrise/issues/36 (2026-11-07), /1058, /326, /491, /747 (closed 2026-11-22)
- https://github.com/sunrise-org/sunrise/blob/main/LICENSE and LICENSING.md (2026-11-25)
- https://github.com/sunrise-org/sunrise/blob/java-mods/LICENSE (MIT)
- https://github.com/iaxivers/horizon-java-bridge (README, docs/java-bridge-beta.md, -perf.md, -survey.md, -neoforge.md; 2026-11-09)
- https://github.com/not-exist/horizon/commit/f1bb66f353cf67f2aa4665293fc75c8d91186fc7 (2026-11-22) and commit fb1135c6 (2026-11-15)

Searched: 1 web search, about 45 `gh` API reads, 25 sources read.
