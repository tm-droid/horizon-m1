# J1: running real Fabric/Forge mods through an embedded or side-car JVM (2026-11-26)

Verdict: PARTLY feasible. It has already been done in-process with the jni crate by a community "java-mods" layer for NeoForge 26.3
(sunrise-org/sunrise, branch java-mods), so the mechanism is proven; what is not proven is breadth, Fabric specifically, and macOS.
HUD/tooltip/keybind/event mods: feasible. Data mods: already handled without a JVM. Render hooks and Mixin-heavy mods: not (or only as recorded draw calls).
Tags: [P] primary source, [I] my inference, [M] measured by me on this Mac.

## 0. Upstream facts found (not in J0)
- arismoko/horizon#2794 exists, CLOSED, title "Java-mods layer: lands as a native mod outside the engine" [P]
  https://github.com/arismoko/horizon/issues/2794 (2026-11-10). Moved to sunrise-org/sunrise#1058 on 2026-11-15 (the project is now called Sunrise; repo sunrise-org/sunrise, public).
  Content: the layer needs synchronous, in-order calls inside the game process, so the JVM stays IN-PROCESS. Engine must never depend on mod crates (#2534), so the JVM host
  is a native mod (Rust built on the player's machine) that embeds the JVM itself; #2789 lets native mods bring their own crates.io deps "needed for the JVM binding".
  Maintainer reservedbytes: keep fork additions generic (points, reads, capabilities), loader-neutral.
- Policy: sunrise-org/sunrise#326 and #491 (closed 2026-11-22): AGENTS.md "rules out the in-engine Fabric/Forge/NeoForge runtime and JVM fallback; any language host belongs in a separate native mod";
  also rules out shipping a separate "-java" build. [P] https://github.com/sunrise-org/sunrise/issues/326 , /491
- #491 mentions a design note horizon-rust/horizon#10216 ("running unchanged Fabric 26.3 jars", crate `horizon-jvm`, owner check, opt-in download). I could not fetch it (404 via API). Open.
- Working prior art: branch `java-mods` of sunrise-org/sunrise (UMCEKO's agents; tracker #36, port onto main #37, status "experimental"). docs/java-mods.md + docs/java-mods-map.md read in full. [P]
  https://github.com/sunrise-org/sunrise/blob/java-mods/docs/java-mods.md
  - crate `horizon-java-host`: `jni = { version = "0.21.1", features = ["invocation"] }`, `JavaVM::new(InitArgsBuilder...)`, JVM created on a Rust thread with a 16 MB stack, one process, no IPC.
  - Runs REAL NeoForge 26.3 + real Minecraft classes (FML, Mixin, registries) in the JVM; Rust keeps world, ticks, entities, rendering, saves. Java gets "views" (real ServerLevel/ServerPlayer objects built without a world, filled from Rust per call).
  - Client side: NeoForge client boot on a `Minecraft` built without a window; GPU work left out; results (baked models, atlases) exported to Rust once. HUD and world draws are RECORDED in Java per frame (`client_hud_frame`, `client_world_frame`) and replayed by Rust.
  - Block entity renderers: run in Java, recorded as pose ops, sampled over 8 ticks and fit as constant/linear/sine; Rust redraws. Mods' own render pipelines/shaders: "draw nothing".
  - Bridge: a Rust fn per vanilla method (`java_bridges!` macro); a class processor jumps the Java method to the native. ~100 ns per empty crossing (1,100 ns by name) [P map.md].
  - Memory [P]: heap cap `-Xmx640m -XX:+UseCompactObjectHeaders`; with Mekanism + AE2 on a fresh world "about 270 MB live heap, 140 MB metaspace, 1.0 GB for the whole JVM". Uncapped G1 grew to 2.4 GB during datapack load.
  - Startup [P #274]: "the JVM boots ~33 s later" (NeoForge + big mods, machine not stated; title screen does not wait, a world does).
  - Not yet [P]: mods' Mixins into vanilla code that Rust runs never fire (60 library mods aim Mixins at 306 vanilla classes); mod entities tick nowhere; client Java level has no entities; screens need a JVM on that client; Windows/macOS "untested".
  - NeoForge only. I found no Fabric support in that tree (grep of java-mods.md/map.md and the file tree for "fabric": only a logo, a bench fixture, a lock file).

## 1. Mechanisms, rated
| Route | Rating | Evidence |
|---|---|---|
| JNI invocation (jni crate, in-process) | BEST, proven | above; ~100 ns/crossing. Needs libjvm from a JDK 25 (Temurin) on the player's machine; the layer downloads it, sha256-checked against Adoptium. |
| Separate JVM over IPC | works, wrong for per-tick sync | #2794 says in-order synchronous calls require in-process [P]. IPC would suit only batched HUD/event mods [I]. Simpler crash isolation and no macOS thread problems [I]. |
| GraalVM native-image | NO | closed-world: no runtime class loading; Mixin/Fabric Loader load and rewrite classes at runtime (Oracle docs, OOPSLA 2019 paper https://cstancu.github.io/3360610.pdf) |
| GraalVM Espresso | NO for this use | needs a GraalVM; no independent memory/startup benchmark found; adds Truffle heap on top. [I] |
| Rust JVMs (Ristretto, theseus-rs/ristretto v0.35.0, 2026-11-05, 78 stars; interpreter + aarch64 JIT, "native method not implemented" throws) | NO today | would need to run Minecraft's classes, Mixin (ASM, reflection, invokedynamic, MethodHandles) and lwjgl-free parts; no evidence anyone ran Fabric on it. [I] https://github.com/theseus-rs/ristretto |
| Rust "reimplementation of the bytecode ABI" (#326 "bounded interpreter" of Fabric jars, by Solenopsisbot/Codex) | speculative, rejected by policy | closed 2026-11-22 [P] |

macOS-specific risk: JNI_CreateJavaVM from a non-main thread is how the java launcher itself works (it runs Java main on a secondary thread), and AWT/AppKit
needs the main thread (JDK-8265755); one report of SIGBUS from JNI_CreateJavaVM on an M3 with JDK 21.0.3 (JDK-8332434). Fabric client mods that touch AWT/Swing are rare; Minecraft's GLFW is not used if Rust owns the window. Not tested by the Sunrise layer on macOS. [P/I]
 https://bugs.openjdk.org/browse/JDK-8265755 , https://bugs.openjdk.org/browse/JDK-8332434

## 2. Fabric Loader + Mixin: what they need
- 26.1+ is NOT obfuscated: no intermediary, no Yarn; Loom plugin `net.fabricmc.fabric-loom` does not remap; Fabric stopped maintaining third-party mappings; no 1.21.11-or-older mod works on 26.x. [P] https://fabricmc.net/2026/03/14/261.html , https://docs.fabricmc.net/26.1/develop/porting
  => for Minecraft 26.3 mods, vanilla jar names == mod names. No mapping licence problem (Yarn CC0 / Mojang mappings irrelevant), Mixin targets resolve straight against the player's jar.
- Mixin needs the REAL target class bytes (it rewrites them with ASM) and fails hard on missing targets: e.g. Jade's jade.mixins.json has `"injectors": {"defaultRequire": 1}` [P]. A stub/shim Minecraft therefore fails any mod whose Mixin targets a member the stub lacks. Shim = reimplementing all of Minecraft's class shapes; no evidence anyone does this. [I]
- Fabric's own test harness (fabric-loader-junit) still loads real Minecraft classes and needs registry bootstrap, else ExceptionInInitializerError in ItemStack.<clinit>. [P] https://docs.fabricmc.net/develop/automatic-testing
- Headless Fabric exists but with real MC: HeadlessMC patches LWJGL to no-ops (`launch fabric:1.21.4 -lwjgl`), hmc-optimizations skips rendering code. Their benchmark (1.21.4, Fabric, dummy assets, headless singleplayer): heap 683 -> 458 MB, RSS 1,609 -> 1,158 MB. Author's own numbers. [P] https://codeberg.org/headlesshq/hmc-optimizations , https://github.com/headlesshq/headlessmc
  => "real MC classes, no GPU" is the viable pattern; Sunrise does the same, but with views instead of a running game.
- Fabric Loader supports custom GameProviders (docs: used for other Java games, e.g. Hytale/Slay the Spire; community list https://pseudodistant.github.io/Game_Providers_List). So the loader can be pointed at "Minecraft classes + Horizon host" without the vanilla main. [P/I]
- Fabric API itself is Mixin-based on vanilla (HUD/render/tick events fired from patched vanilla methods) [I]; Rust must fire those events or the Java client must run the vanilla method. Sunrise runs a real Java client tick for this.
- Mods whose Mixins hit client rendering internals: they only apply if that vanilla class loads in the JVM, but the code never runs (no GPU, Rust renders) unless captured by recording. Sodium: 94 mixin files of 649 Java files; Lithium: 454 mixin files (counted from GitHub trees, 2026-11-26) — replaces vanilla internals that Rust already replaced, so nothing to hook. [P count/I]

## 3. Bridge: what is needed (from the java-mods layer's own design)
Per call: fill Java views of level/entity/player/inventory from Rust (lazy field reads ~14 ns, per-field writes), chunk views, block entity generation numbers, dimension keys, event subscriber tables so unlistened events do not cross, in-order tick walk for mod entities, sound/particle/packet sinks, a resource reload with mods' packs, a recorder for HUD/world/BER draws, a lock so server and client calls serialise (`GameBridge.LOCK`; removal is tracker item #38). [P] sunrise-org/sunrise #36, #269-#275.
Cost signals: entity write via full NBT round trip 2-6 ms/tick with exact-order entity events (#269); event bus ~0.45 ms/tick on ATM10 (#272).
Other bridging prior art (tangential, details low confidence): PojavLauncher (real JVM + GL translation, Android/iOS), Eaglercraft (TeaVM compile of decompiled Minecraft to JS/WebGL, no loader), Geyser (protocol translation, no Java mods on Bedrock). No Fabric-on-Bedrock project found.

## 4. Mod categories
| Category | Verdict | Can | Can't |
|---|---|---|---|
| HUD/tooltip info | PARTLY yes (best target) | AppleSkin-style (events + own draw; low Mixin use, I did not verify its current Fabric branch), Jade overlay needs 5 server-side + 8 client Mixins into LivingEntity, FogRenderer, BossHealthOverlay, KeyMapping (jade.mixins.json): needs those vanilla methods routed | anything drawing 3D/entity-in-GUI pictures (Sunrise: "pictures in a screen draw nothing") |
| Mod Menu / config screens | PARTLY | MixinTitleScreen, MixinPauseScreen only (2 mixins); needs real Screen classes drawn via recorded GUI + input fed to the Java client | needs a JVM on that client; screens are recorded, not live |
| Keybind/tool mods | YES | KeyMapping registration, click events (Sunrise runs real startAttack/startUseItem with window's hit result) | mods reading real input state every frame |
| Data-driven mods | already covered | Horizon carry-over (no JVM); JVM adds only code-built content | - |
| World logic (server tick, blocks, block entities, items) | PARTLY | block/item use, mod block entities (real objects in Java, saved in Rust chunk) | mod entities tick nowhere in Sunrise today; custom spawners; Mixins into vanilla server loop/ServerLevel.tick/entity AI never fire |
| Render hooks (shaders, pipelines, Sodium/Iris-class) | NO | block entity renderers via recording | mods' own render pipelines, anything per-frame GPU; Sodium/Iris/Lithium replace internals Rust has already replaced |
| Mixin-heavy mods | NO in general | Mixins on vanilla classes Rust does not run replaced by bridge | Mixins into code Rust executes (306 vanilla classes targeted by 60 library mods) |

## 5. Costs on an 8 GB M1 Air
- Empty HotSpot (Temurin 25.0.2, arm64) on this Mac [M]: start to main ~0.2 s, phys_footprint 20 MB, RSS 21 MB (-Xmx2g, 4 s sleep); `java -version` 0.07 s. The cost is class loading, not the VM.
- Measured with real mods [P]: NeoForge + Mekanism + AE2: 1.0 GB whole JVM at -Xmx640m (270 MB live heap, 140 MB metaspace). Uncapped: heap to 2.4 GB.
- Vanilla Java client for scale [P]: Sunrise README bench (Windows, Ryzen 9800X3D) working set 1.9-2.9 GB vs Sunrise 1.1-1.7 GB; title screen 7.5-7.7 s vanilla, 10.8-11.1 s with Sodium+Lithium+FerriteCore+ImmediatelyFast. Upstream Mac mini: Horizon 6 data mods 1.8 GB vs NeoForge 40 mods -Xmx2G 3.3 GB (J0).
- No published Fabric-loader + few small client mods number on Apple Silicon found. Recommendations of 2-4 GB heap for Fabric+Sodium on 8 GB Macs are guide-level only.
- Estimate [I]: Fabric Loader + Mixin + vanilla classes in views + 3-5 small client mods = 350-600 MB RSS added (heap 128-200 MB with -Xmx256m..384m, metaspace 60-100 MB, code cache/CDS/GC 60-120 MB); startup 5-15 s in background on M1 (cold class load of vanilla + Fabric API), 20-40 s for big NeoForge packs (the 33 s above). Total 3.3 GB game + 0.35-0.6 GB = ~3.7-3.9 GB: tolerable on 8 GB but leaves little for macOS (~2.5-3 GB baseline) so swap risk; one big pack (1 GB JVM) -> 4.3 GB, not advisable. Must use -Xmx cap, compact object headers, -XX:+UseSerialGC or small G1, -Xshare (CDS archive of Minecraft+Fabric classes via AppCDS) [I].

## 6. Licensing [P unless marked]
- Fabric Loader Apache-2.0, Fabric API Apache-2.0, SpongePowered Mixin MIT, Yarn CC0-1.0 (GitHub API, 2026-11-26). Yarn/Mojang mappings: moot on 26.x (unobfuscated).
- Mojang's classes: loaded from the player's own jar at runtime, not redistributed (same as Horizon `prepare`); Sunrise README: "contains no Minecraft code or assets". A JVM host also needs a JDK: Temurin (GPLv2 + Classpath Exception) downloaded on the player's machine as the java-mods layer does.
- Mod jars run unchanged, so no derivative is made (better than the port pipeline's licence stance) [I, not legal advice]. Sunrise's own gate: "owner check", opt-in, no Mojang/Fabric files in repo or releases (#491).

## 7. Effort (person-weeks, my inference)
Smallest useful version = native mod crate (jni 0.21 invocation) that boots a JDK 25 off-thread, runs Fabric Loader with a custom GameProvider on the player's jar, loads client-only mods, fires Fabric API client events (tick, HUD render-recorded, key mapping, screen open/close), records 2D HUD/GUI draws to a Rust draw list, no entities/world writes:
- JVM host + boot + launcher JDK install + macOS thread/signal check: 2-3
- Fabric Loader/Knot + GameProvider + Mixin on real vanilla jar, views for Minecraft/Player/Level (read-only): 4-6
- HUD/GUI recorder + input/keybind path + screen host: 4-6
- Crash isolation, memory caps, CDS, tests against 5-10 real mods: 2-3
Total ~12-18 person-weeks for HUD/keybind mods only; world logic adds ~30+ (the NeoForge layer is a 31-stage port plus a 40+ item tracker run by several agent teams) [I].

## 8. Top risks
1. Policy/ownership: upstream rules the JVM host must be a separate native mod, built via native-build, with a generic API surface; needs #2789 (crates.io deps) and extra injection points. 
2. Mixin targets code Rust owns: silent no-ops (60 mods / 306 classes in Sunrise's census). 
3. RAM on 8 GB (+0.35-1.0 GB) and uncapped G1 blowing to 2.4 GB.
4. macOS: JNI_CreateJavaVM/AppKit main-thread rules, wgpu/Metal + JVM in one process, untested by the existing layer.
5. Fabric API client events assume the real Java render loop; recording replay loses per-frame fidelity (8-tick sampling).
6. Moving target: Minecraft 26.x mods need JDK 25, no old mods; Sunrise layer is NeoForge-only and experimental; design note horizon-rust/horizon#10216 for Fabric not retrievable.

Searched: ~12 web searches, ~25 gh/API calls, 1 local measurement; ~14 sources read.
