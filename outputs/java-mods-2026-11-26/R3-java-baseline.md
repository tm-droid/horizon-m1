# R3 Java baseline to beat on M1 (2026-11-26, researcher agent report)

**Answer:** The Java baseline on an M1 Air is Fabric loader 0.19.5 with Sodium, Lithium, FerriteCore, ImmediatelyFast and Entity Culling, run on MC 26.3 with the OpenGL backend. Horizon must beat that stack, not vanilla. No M1 Air number for it exists publicly, so you have to measure it yourself.

## 1. Fastest Java setup on Apple Silicon, MC 26.x
I checked these 26.3 Fabric builds against the Modrinth API on 2026-11-26 (high confidence).
- **Sodium:** `mc26.3-0.9.3-fabric` is the stable release (2026-11-21). `0.9.4-beta.2` is out (2026-11-24).
- **Lithium:** `0.26.4` (2026-11-19).
- **FerriteCore:** `9.0.0` (2026-03-24).
- **ImmediatelyFast:** `1.17.1+26.3` (2026-09-17).
- **Entity Culling:** `1.12.2` (2026-11-22).
- **MoreCulling:** `1.9.2`.
- **Iris:** `1.11.7+26.3` (2026-09-30). It is for shaders only and needs Sodium.
- **C2ME:** alpha only (`0.4.2-alpha.0.124+26.3`). It helps chunk generation, not fps.
- **ModernFix:** no 26.x build. The newest Fabric build I found is for 1.21.1.
- **VulkanMod:** last build is for 26.1.2 (0.6.8, 2026-06-14).
- **Nvidium:** a 26.3 beta exists, but it is NVIDIA-only and irrelevant on a Mac.
- **Vulkan backend (med confidence):** Vulkan has been opt-in since 26.2 and runs on macOS through MoltenVK. 26.3 still defaults to OpenGL. 26.4 snapshots default to Vulkan, and Snapshot 7 picked a backend at random on each start. Pin 26.3 and set `preferredGraphicsBackend:"opengl"` in `options.txt`. Sources: endgametools (2026-11-17) and the minecraft.wiki 26.2-snapshot-1 page. The Vulkan default claim comes from one secondary source.
- **JVM (low confidence):**
  - The launcher bundles Java 25, reportedly the Microsoft OpenJDK build. This is from a single news write-up.
  - JEP 519 makes `-XX:+UseCompactObjectHeaders` a product flag in JDK 25 and not the default (openjdk.org/jeps/519).
  - I found no Apple-Silicon-specific JVM benchmark. The brucethemoose flag benchmarks are Java 17-era and recommend G1 for low-RAM machines. One 2026 guide found ZGC cost client fps on a laptop.
  - GraalVM does not support ZGC or Shenandoah, per the same repo.
  - For 8 GB, use G1 with a 3-4 GB heap. That is my inference, not a sourced figure.
- **Apple-Silicon vanilla vs Sodium numbers:**
  - mcopt README (a Metal-renderer mod, last pushed 2026-10-08), 1080p, RD16, vsync off, "spinning / flying" fps. This is the best data found, but it is a single self-reported alpha-mod source.

    | Machine | Vanilla | Sodium 0.9.3 |
    |---|---|---|
    | Mac mini M4 | 156 / 146 | 275-281 / 253-267 |
    | MacBook Neo (A18 Pro, 5-core GPU, 8 GB) | 79-81 / 69-72 | 133-146 / 85-91 |
    | Mac mini M6 | 297-328 / 283-291 | 454-460 / 406-413 |

  - Pure Metal listing (also a Metal mod), M2 Air, fullscreen 3420x2148, RD16. OpenGL fps: vanilla 57, Sodium 83. Its Metal renderer reaches 153 with Sodium. Self-reported and inconsistent across the CurseForge, Moddex and ModpackIndex listings.
  - darke.me (1.21.5, single tester): M1 with Sodium averaged 90 fps, with 1% lows of 70. It has no vanilla baseline.
- **Takeaway:** Sodium gives roughly 1.5-1.8x over vanilla on Apple Silicon.

## 2. Horizon vs Java, upstream publications
- **Repos:** `not-exist/horizon` has 2 open issues and no benchmarks. `sunrise-org/sunrise` (1,532 open issues) is where the data lives.
- **Sodium comparison exists.** The README has a "Vanilla + mods" column: Sodium, Lithium, FerriteCore and ImmediatelyFast, pinned in `tools/benchmark-deps/mods.lock.json`. Fabric loader is 0.19.5. Sodium is pinned at 0.9.2.
- **Windows data (9800X3D, RTX 5080, 2026-10-29/30, 720p).** Fps mean with 1% low in brackets:

  | RD | Sunrise | Vanilla | Vanilla + mods |
  |---|---|---|---|
  | 8 | 3,289 (1,327) | 2,437 (640) | 2,375 (709) |
  | 16 | 2,074 (598) | 1,661 (375) | 1,586 (432) |
  | 32 | 1,207 (333) | 1,031 (176) | 879 (264) |

  On Windows the Sodium stack was not faster than vanilla.
- **Mac data is thin.** The M4 Pro 1080p runs (2026-11-01) were taken at load averages of 37-114, so I treat them as noise. Vanilla at RD8 scored 51 fps and at RD32 scored 55. Vanilla + mods at RD32 scored 95 (1% low 20). Sunrise scored 223-445.
- **Cleaner Mac mini M4 Pro runs (2026-11-04, load about 17, 720p, RD12):** vanilla 131 fps (1% low 27), Sunrise 775 (294). There is no vanilla + mods run on the mini.
- **Memory (footprint):** vanilla 3,450 MB, vanilla + mods 3,212 MB, Sunrise 2,495 MB at RD16 on the M4 Pro. On the mini at RD12: vanilla 3,144 MB, Sunrise 1,889 MB.
- **The "122 vs 72" claim is NeoForge only.** It comes from `docs/modpacks.md` (2026-10-17), Mac mini M4 Pro, 720p, 2 games per row, load avg 32 vs 56. At RD16 the same table shows 90 vs 25 fps. No Sodium was installed on the NeoForge side. Low confidence: the sample is 2 games and it is vendor data.
- **Upstream vanilla ran at `-Xmx2G`** (the launcher default) with no tuning.
- **Local check:** I found no measured Java numbers for this machine in the local Horizon docs I grepped.

## 3. Other clients and mods
- **Metal renderer mods (all self-reported, alpha):**
  - mcopt: about 1,200 fps against Sodium's 275 on a Mac mini M4, and about 600 against 140 on the 8 GB Neo.
  - Pure Metal and MetalRender are also Metal renderers. MetalRender is not compatible with Sodium and has 7k downloads.
  - Both mcopt and Pure Metal replace Sodium, so Iris and mods that require Sodium break.
- **Typical gaps:**
  - Sodium over vanilla on Mac is 1.5-1.8x.
  - Native Metal mods over Sodium on Mac are 2-4x (single sources).
  - Sunrise over the Sodium stack: about 1.2-1.4x on Windows at RD8-16 and 1.4x at RD32 (README).
  - Sunrise over vanilla on a clean Mac mini M4 Pro run: about 5.9x.
- **VulkanMod vs Sodium:** only self-reported pages exist (744 vs 519 fps on a Ryzen 5600X with an RX 580 on Linux, RD12). I found no independent benchmark.
- **Bedrock on Mac:** I found no usable fps comparison, and the sources I saw say Bedrock isn't playable on Mac.

## 4. Methodology
- **No off-the-shelf tool matches Horizon's bench.** There is no camera-path mod with 1% lows for 26.3.
  - Performance Overlay gives avg, 1% and 0.1% lows and GC stats, but its newest builds are for 26.1.2/26.2.
  - Spark, Vitals (26.2) and Fps Inspector (26.3) are profilers or overlays.
  - FPS Benchmark has a scripted path but targets 1.21.1.
- **Best option: Sunrise's driver mod and script.** The mod is at `mods/sunrise/src/bench` and the script is `tools/perf_bench.py --game vanilla-mods`.
  - **Test world and path:** seed 1234 and a creative world. It flies 4 scenes (village, forest, ocean, mountain) at 16 blocks/s for 12 s each, after a 2 s settle.
  - **Settings:** the same `options.txt` for both games (RD, simulation distance 12, `maxFps:260`, vsync off, FOV 70).
  - **Warmup:** chunk load is excluded. JIT warmup is deliberately left in for vanilla.
  - **Statistics:** avg fps, 1% and 0.1% lows (mean of the slowest 1% of frames), p50/p95/p99 and a bucket histogram. There are 3 repeats with a 95% CI (Student's t).
  - **Memory:** sampled via `ps` RSS. On Apple Silicon you must also use `footprint -p`, as your repo rules say.
  - **Alternation:** `--compare` runs games in B A A B order.
- **Licence caveat:** the repo's SPDX is NOASSERTION, so treat it as a reference design and don't copy code into the public Horizon repo.
- **Rules for a fair Mac run:**
  - Mains power, no other apps, unlocked screen. Locked or offscreen runs are invalid.
  - Dynamic-fps off.
  - Run one game at a time, 1080p, RD 8/12/16.
  - At least 3 runs, plus a discarded warmup launch, because JIT.

## Baseline to beat (recommendation)
- **Setup:** MC 26.3, Fabric loader 0.19.5, Fabric API 0.166.2+26.3, backend forced to OpenGL.
- **Mods:** Sodium 0.9.3 (use the same version for every run), Lithium 0.26.4, FerriteCore 9.0.0, ImmediatelyFast 1.17.1+26.3, Entity Culling 1.12.2.
  - Optional extras: MoreCulling 1.9.2, and Sodium Extra `0.9.6+fabric`, which has a "Reduce resolution on macOS" option.
  - Leave out C2ME (alpha), ModernFix (no 26.x build), Nvidium and VulkanMod.
  - Iris only for the shader scenes.
- **JVM:** bundled Java 25, default G1, `-Xms3G -Xmx3G`. Run a second arm with `-XX:+UseCompactObjectHeaders`, and only keep it if the median gain is at least 2%.
  - Also run the launcher default of `-Xmx2G` as the "as players run it" arm.
  - Skip ZGC and GraalVM at 8 GB.
- **Metrics:** avg fps and 1% / 0.1% lows per scene at RD 8, 12 and 16. Add footprint peak and steady, title-screen time, world-open time and chunk load time.
- **Pass rule:** Horizon at least matches the Sodium stack on avg and 1% low at every RD, with footprint no higher. Use the median of at least 3 runs and a gain of at least 2%.
- **Expectation, not a measurement:** Sodium at 1.5-1.8x vanilla would be roughly 80-130 fps at RD16 on this Air.

**Not verified:**
- No published M1 Air figure for Sodium 0.9.x or for Entity Culling on Mac.
- Whether the Mojang-bundled JVM is the Microsoft OpenJDK build.
- Whether Performance Overlay works on 26.3.
- Sodium's official OpenGL 4.5 requirement versus macOS's 4.1 ceiling. It runs on Macs in the data above, but is unsupported there.
- All Metal-mod numbers are single-source.

Searched: about 13 web searches plus about 20 `gh api` and Modrinth API queries; about 14 sources read.

Sources:
- https://github.com/sunrise-org/sunrise (README, `docs/benchmark.md`, `docs/modpacks.md`, `benchmarks/perf/*.json`, `tools/benchmark-deps/mods.lock.json`; read 2026-11-26)
- https://api.modrinth.com/v2/project/sodium/version (and the lithium, ferrite-core, immediatelyfast, entityculling, c2me-fabric, iris, modernfix and vulkanmod equivalents; 2026-11-26)
- https://github.com/noahdunnagan/mcopt (README table; pushed 2026-10-08)
- https://endgametools.com/en/minecraft/news/minecraft-vulkan (updated 2026-11-17)
- https://minecraft.wiki/w/Java_Edition_26.2-snapshot-1 (2026-04-07)
- https://openjdk.org/jeps/519
- https://github.com/brucethemoose/Minecraft-Performance-Flags-Benchmarks (older, Java 17 era)
- https://www.switchbladegaming.com/minecraft/jvm-arguments/ (2026)
- https://darke.me/apple-m1-vs-m2-vs-m4-minecraft-1-21-5-performance-showdown-testing-fps-results (about 2025, single tester)
- https://www.curseforge.com/minecraft/mc-mods/pure-metal (via search snippets only; the page itself returned 403)
- https://modrinth.com/mod/metalrender
- https://modrinth.com/mod/performance-overlay
