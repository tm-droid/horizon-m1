# J2: can Fabric/Forge mod bytecode be translated to wasm/Rust for Horizon? (2026-11-26)

Verdict: not as a general pipeline. Generic JVM-to-wasm tools exist and one (TeaVM) is mature, but the hard part is not the
bytecode. It is that every mod depends on net.minecraft.* and Fabric API, which Horizon does not have as Java classes, and
on Mixins, which patch vanilla bytecode that does not exist in Horizon. A translated mod needs a hand-written Java shim of
the used Minecraft API forwarding to Horizon hooks: that shim is the real port work. Per-mod LLM porting from permissive
source against Horizon's oracle/harness is the better route. Both routes conflict with the clean-room policy (see below).

## 1. Tools (dates verified where marked [v]; "inference" marked)
| Tool | Latest / maturity | Reflection | Dyn. class loading | invokedynamic/lambda | Threads | Notes |
|---|---|---|---|---|---|---|
| TeaVM | 0.17.0 2026-11-22 [v: GitHub releases API]; 0.16 2026-10-02, 0.15 2026-06-14, 0.14 2026-05-02 | Yes, whitelist-style (refactored 0.14; Proxy, generics, annotations; full in C backend 0.16). Only reflectable members you declare | No (AOT closed world; no real ClassLoader) | Yes (LambdaMetafactory handled in classlib JCLPlugin.java [v: source]) | Green threads via CPS "async"; DISABLED by default since 0.17 (cost for whole app) | Backends: JS, Wasm GC, C (macOS supported since 0.16). Old non-GC wasm + WASI backend REMOVED in 0.14. 0.17 new Wasm GC codegen "smaller and faster". Output needs JS-style host imports (inference: wasmtime would need a custom host shim for TeaVM's runtime imports). Docs say it "is not for taking your large existing codebase" |
| CheerpJ | 4.0 (2026-04), 4.1, 4.3 (Java 8/11/17); site banner says 5.0 out, Java 21 (low confidence, banner only) | Yes (full, per 3.0 post) | Yes | Yes (it is a JVM) | Yes | Browser-only wasm JVM, proprietary runtime loaded from CDN; cannot be embedded in wasmtime/Rust (inference). Licence: free for individuals / non-commercial OSS with credit, paid for companies; native-desktop terms unclear |
| GraalVM Web Image (native-image --tool:svm-wasm) | Experimental; needs Oracle GraalVM >= 25.1 (CE 25.1.3 2026-06-30; 25.2 2026-07-28) | Needs reachability metadata (Native Image rules) | No (closed world) | Yes (standard native-image) | Docs/community: main limitation is multithreading | Emits Wasm GC + exceptions + a JS wrapper; docs say it will not run under plain wasmtime. GraalWasm is the opposite direction (wasm inside a JVM) |
| JWebAssembly | v0.4 2022-03-20; repo still pushed 2026-11-21 [v] | Little/none | No | Partial | No | Research-grade, tiny class library |
| Bytecoder | last release 2024-05-10; pushed 2026-10-05 [v], ~965 stars | Very limited | No | Partial | No | One-maintainer; JS/WASM/OpenCL backends |
| J2CL | pushed 2026-11-25 [v] | Not supported (source-level tool, Java source not jars) | No | n/a (source) | No | Needs Java source + Bazel; Google Sheets WasmGC ~2x JS |
| JVM-bytecode-to-Rust / to-C | none mature | n/a | n/a | n/a | n/a | Only hobby/abandoned: jtcpp (bytecode->C++, abandoned), a ~2015 class->C JVM, mokapot (Rust bytecode IR library, analysis only), java2rs (source->Rust WIP). jvmrs is a JVM in Rust (interpreter/JIT), not a translator. TeaVM's C backend is the only practical bytecode->C path |

Real attempts on Minecraft:
- Eaglercraft (lax1dude): decompiled MC 1.5.2 and 1.8 source compiled with a modified TeaVM fork to JS and an experimental
  WASM-GC runtime ("MakeWASMClientBundle", classes.wasm) [README]. It needed the game source decompiled and heavily patched
  (LWJGL/OpenGL replaced by WebGL layer). Mojang DMCA'd the repos (Nov 2022, mass notices Apr 2023, torrentfreak).
  WASM-GC speedup claims ("up to 50% / 2x") are unsourced. Bundle size not found.
- Browsercraft (CheerpJ, Leaning Technologies): unmodified Minecraft 1.2.5 client.jar in the browser; LWJGL/gl4es as JNI
  wasm modules (CheerpJ 4.0 blog). CheerpJ 3 hand-wrote JS LWJGL natives and gave up. Capped at 3 minutes; Java 8 limit
  meant at best 1.16.5 at the time.
- No evidence found of any Fabric/Forge mod loading under TeaVM, CheerpJ or Web Image (searched).

## 2. The Mixin / API-mapping problem
- A mod jar references net.minecraft.* (obfuscated or intermediary names, remapped at load by Fabric Loader/KnotClassLoader),
  Fabric API, and often other mods. A translator needs closed-world input, so every referenced class must exist as Java:
  either the real MC jar (hundreds of MB of code, defeats the point) or a shim reimplementing the used API subset.
- Shim = Java classes (ItemStack, GuiGraphics, Minecraft.getInstance(), Player, Font...) whose methods call wasm imports into
  Horizon's 752 hooks / client modules (J0). Every class and method the mod touches needs a hand-built mapping, plus mapping
  names (Mojmap/Yarn/intermediary) at bytecode level. Cost scales with API surface, not with mod size.
- Mixins (SpongePowered Mixin, ASM at class-load time in Knot) edit vanilla method bodies: @Inject head/return/tail, @Redirect,
  @ModifyVariable, @Accessor/@Invoker, @Overwrite. Horizon has no vanilla Java bodies. Only expressible if a Horizon hook or
  `[[native.mixin]]` patch point (Rust) already covers that vanilla behaviour: map @Inject to the matching hook by name
  (inference; the pack-port `events` command already does this for NeoForge events). Arbitrary @Redirect/@ModifyVariable cannot
  be translated mechanically.
- Reflection, Class.forName, service loaders, Fabric entrypoints, access wideners, mixin configs: all need explicit handling
  or reflection whitelists in TeaVM-style closed-world compilers.
- Measured, crude: AppleSkin (squeek502/AppleSkin, Unlicense, branch 1.16-forge, 1,241 non-blank code lines in 18 files).
  About 17% of lines mention an imported net.minecraft/forge/mojang type (HUDOverlayHandler 62/370, TooltipOverlayHandler
  51/300, FoodHelper 16/102). This is a lower bound (chained calls like mc.player.x() are missed). The logic is small, but the
  MC-touching lines are the rendering and event code, which is exactly what must be shimmed. A HUD mod is mostly "glue".

## 3. LLM-assisted porting evidence
- RustRepoTrans (arXiv 2411.13990, v1 Nov 2024, v6 Oct 2025): 375 repo-level tasks C/Java/Python -> Rust; best Pass@1 43.5% (Claude 3.5) in
  one version; repo-level compilation errors reach 94.8%; DeepSeek-R1 drops 73.7% -> 51.5% with repo context. Hard cases are cross-file dependencies.
- AlphaTrans (arXiv 2412.08035, Dec 2024): Java repos -> Python via fragment-wise translation with semantic validation; shows decomposition + tests make project scale workable.
- Towards Translating Real-World Code with LLMs, to Rust (arXiv 2405.11514, 2024): 47.3% (GPT-4o) success (compiles + fuzz equivalent).
- MinsC2Rust (Empirical SE, 2026): C->safe Rust, 98.4% compile but 42.6% execution-correct. Execution correctness, not compile, is the gap.
- Bun Zig->Rust (Bun blog 2026-07-08; InfoQ Sep 2026): 535,496 Zig lines ported by many parallel Claude agents guided by an existing
  TypeScript test suite; reported 11 days / ~$165k (InfoQ says 4 months, conflict); 19 subtle semantic regressions; criticised as
  unreviewed. Takeaway: works at large scale only with a strong behavioural oracle.
- DARPA TRACTOR (C->Rust, MIT LL benchmarks every 6 months): no published final results as of Nov 2026 (NDSS 2026 keynote: too early to rank).
- No Java-to-Rust-at-mod-scale study found; no public example of an agent porting a Minecraft mod to another runtime found.
- Fit: AppleSkin-size mods (~1-2k lines) are small; Horizon's design (modpacks.md:839-856, one agent per mod vs the NeoForge oracle
  harness) matches the Bun pattern: the oracle replaces the test suite. Inference: success depends on oracle coverage of rendering output.

## 4. Feasibility verdict
- Smaller? Probably not by much (inference): TeaVM drags in a JCL subset plus the shim; Horizon's own Rust wasm mod is ~2.9 MB. No hard TeaVM Wasm GC size number found for Minecraft-like code.
- Faster? Logic runs fine either way; per-frame cost is the hook boundary and allocation, not the language. Wasm GC output
  needs wasmtime GC enabled (gc + function-references "production quality" in wasmtime 44; exceptions tier lower) plus a TeaVM host shim (inference).
- vs JVM side-car: a side-car runs unmodified jars but needs the whole MC API as Java anyway (same shim), an IPC/FFI boundary for
  HUD/render calls, and a JVM heap. Upstream measured 40 mods on NeoForge at footprint 3,304 MB (-Xmx2G) vs Horizon 2,445 MB (J0). A minimal
  side-car JVM is likely 100-300 MB extra (inference, not measured), a meaningful share of 8 GB shared with the game, and breaks "no JVM in game".
- Effort (inference): TeaVM/wasm pipeline + Java shim of the common client API (HUD, screens, tooltips, keybinds, config, ~200-400 classes) = several engineer-months, then
  per-mod shim gaps and Mixin cases forever; mods using @Redirect/@Overwrite remain unportable. LLM port per small permissive mod = hours to days
  each with the oracle harness (inference), with the harness itself the main investment (design only today).
- Policy/licence: mechanical translation reads and transforms mod code (bytecode), so it is a derivative of the mod: ARR forbids, GPL
  requires the output (and the public Horizon repo's copy) be GPL-licensed, MIT/Unlicense allow with notice (Unlicense none). It also contradicts the
  clean-room rule (no decompiling/reading/quoting mod code). LLM porting from public source violates the same rule as written;
  it would need an explicit policy carve-out limited to MIT/Apache/Unlicense mods with attribution kept (AppleSkin is Unlicense).
  Eaglercraft shows the Mojang-side risk of redistributing translated vanilla code; shipping a net.minecraft shim built from decompiled
  signatures has the same risk, so any shim must be written from Horizon's own hook vocabulary.

## Not verified
TeaVM Wasm GC output size/speed for large code; whether TeaVM Wasm GC output runs in wasmtime without JS (assumed no); CheerpJ 5.0 contents and
desktop-embed terms; Eaglercraft WASM-GC bundle size; exact TeaVM per-class JCL coverage; J2CL reflection limits (source-level, not read).

## Sources
- TeaVM releases API https://api.github.com/repos/konsoletyper/teavm/releases (0.17.0 2026-11-22)
- TeaVM notes 0.14-0.17 https://www.teavm.org/docs/release-notes/0.17.0.html (and 0.16.0, 0.15.0, 0.14.0), overview https://www.teavm.org/docs/intro/overview.html
- TeaVM JCLPlugin https://github.com/konsoletyper/teavm/blob/master/classlib/src/main/java/org/teavm/classlib/impl/JCLPlugin.java
- CheerpJ 4.0 https://labs.leaningtech.com/blog/cheerpj-4.0 ; 3.0 https://labs.leaningtech.com/blog/cheerpj-3.0 ; 4.1 https://i-programmer.info/news/80-java/18104-cheerpj-webassembly-based-jvm-version-41-is-here.html ; 4.3 https://labs.leaningtech.com/blog/cheerpj-4.3 ; licensing https://cheerpj.com/licensing/
- Browsercraft https://labs.leaningtech.com/showcase/browsercraft , https://github.com/leaningtech/browsercraft
- Web Image https://www.graalvm.org/dev/reference-manual/web-image/ ; Phoronix 25.1.3 https://phoronix.com/news/GraalVM-Community-25.1.3 (2026-06-30)
- Eaglercraft DMCA https://torrentfreak.com/mojang-targets-repositories-of-browser-based-minecraft-copy-eaglercraft-230224/ (2023-04); EaglercraftX README https://purnhab68-gitea.hf.space/eymenwsmc/Eaglercraft-1.7.10/raw/branch/main/EAGLERCRAFTX_README.md (mirror)
- Wasmtime tiers https://docs.wasmtime.dev/stability-tiers.html ; GC https://bytecodealliance.org/articles/wasmtime-27.0
- Bytecoder/JWebAssembly/J2CL repos (GitHub API pushed_at): https://github.com/mirkosertic/Bytecoder , https://github.com/i-net-software/JWebAssembly , https://github.com/google/j2cl ; J2CL WasmGC Sheets https://web.dev/case-studies/google-sheets-wasmgc
- Java->Rust-adjacent: https://arxiv.org/abs/2411.13990 , https://arxiv.org/abs/2412.08035 , https://arxiv.org/pdf/2405.11514 , https://link.springer.com/article/10.1007/s10664-026-10905-4
- Bun https://bun.com/blog/bun-in-rust (2026-07-08) ; https://www.infoq.com/news/2026/09/bun-ai-rewrite-zig-rust-4-months/
- DARPA TRACTOR https://www.darpa.mil/research/programs/translating-all-c-to-rust ; NDSS 2026 keynote https://www.ndss-symposium.org/wp-content/uploads/NDSS-2026-Keynote-DWallach.pdf
- Mixin https://github.com/SpongePowered/Mixin/wiki/Flippin'-Mixins,-how-do-they-work%3F ; Fabric wiki https://wiki.fabricmc.net/tutorial:mixin_introduction
- AppleSkin https://github.com/squeek502/AppleSkin (Unlicense; measured locally, scratch clone only, not read for porting)
- Horizon J0: ~/Developer/Tanush Coding/Horizon/docs/research/java-mods-j0-upstream-2026-11-26.md
