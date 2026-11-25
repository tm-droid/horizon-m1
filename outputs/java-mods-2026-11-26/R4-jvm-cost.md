# R4 minimising in-process JVM cost (2026-11-26, researcher agent report)

**Answer.** Sunrise's host is already close to the right shape: JNI, in-process, a Java-owned direct-buffer arena, and a worker thread so the window thread never waits on Java. Its JVM config is the weak part. It sets only `-Xmx640m` and compact headers, on default G1 with full tiered JIT and no CDS or AOT. Most of the footprint saving is in heap headroom, GC choice and JIT choice, not in class-loading tricks. Leyden AOT and CRaC give little or nothing here, and native-image or Espresso is not viable.

**0. What sunrise's `horizon-java-host` does** (read via `gh api`, branch java-mods, 2026-11)
- Crate files: `lib.rs`, `bridge.rs`, `entity_facts.rs`, `profile.rs`, `routes.rs`, `shapes.rs`, `wire.rs`, `values_bench.rs`, `main.rs`, and `examples/crossing_bench.rs`.
- Dependencies are `jni 0.21.1` with the `invocation` feature, `serde_json`, `horizon-core` and `horizon-world`.
- `MEMORY = ["-Xmx640m","-XX:+UseCompactObjectHeaders"]` is set in `create_vm`. Further flags come from `horizon-java.args`, which `tools/java_mods.py` writes. `HORIZON_JAVA_OPTS` is appended last and wins. [high]
- Measured (`docs/java-mods.md`): NeoForge with Mekanism and AE2 gives about 270 MB live heap, 140 MB metaspace and 1.0 GB for the whole JVM. Uncapped, G1 grew the heap to 2.4 GB. [high]
- The doc credits vanilla `FilePackResources.listResources` with about 27 GB of garbage in 5 s. It walks every jar entry on each call.
- Crossing cost (`docs/java-mods-map.md`): about 100 ns for an empty request, down from 1,100 ns when ops were looked up by name. The bench fails above 1,000 ns. Op indices plus a Java-owned direct `ByteBuffer` arena per thread and nesting level make this possible. [high]
- Threads:
  - A `Java mods` thread with a 16 MB stack boots the JVM behind the title screen.
  - A `Java client` worker takes one tick `Job` at a time. HUD and world recordings go to it as a `FrameJob`: one in flight, dropped if older than an applied tick.
  - Java's `Recorder` extends `GuiRenderState`. It records 49 HUD segments plus cancelled/drawn masks, and Rust replays them.
  - A single global `LOCK` serialises server calls and window `client_*` calls.
- Gap against your hard rule: "frames of an open screen, clicks and input" are synchronous window-thread calls into Java. They can stall behind a GC pause or the lock.
- Issues:
  - #491: no benchmark numbers. It only requires MSPT and RAM benchmarks against Java before promotion (2026-11-14).
  - #326: no JVM performance data. It is about a bounded interpreter that avoids the JVM.
  - #1058: argues the JVM must stay in-process because the layer needs synchronous, in-order calls (2026-11-15).
- I found no CDS, AOT or `TieredStopAtLevel` flags anywhere in the crate or launcher. [med: grep only]

**1. Footprint**
- Heap headroom dominates. The 1.0 GB total in sunrise's run is about 270 MB live heap and 140 MB metaspace plus roughly 590 MB of headroom, code cache and GC structures. Cap `-Xmx` near 1.5x the measured live set and bound the young generation. Eden is fully touched between GCs, so young size is roughly the steady dirty footprint. [med: reasoning, not measured]
- I found no published numbers for 1-10 small client mods. Metaspace and live heap for that case are unverified. My guess is metaspace 60-140 MB and heap 100-200 MB. Measure with `-XX:NativeMemoryTracking=summary` and `jcmd VM.native_memory`. [low]
- Compact object headers (JEP 519, final in JDK 25):
  - It gave 22% less heap and 8% less CPU on SPECjbb2015, and 15% fewer GCs (openjdk.org/jeps/519, updated 2026-04).
  - Sunrise claims about 8% less live heap for its own load.
  - JDK 27 (GA 2026-09-16) makes it the default (JEP 534). That default is reported by secondary sources only. [med]
  - Your local Temurin 25.0.2 ships `classes_coh.jsa`, so the default CDS archive matches. [high, checked on disk]
- GC choice:
  - Serial has no marking bitmap and no concurrent threads. This is the standard small-heap argument (hotspot-gc-dev, 2025). In a JDK 25 build, Serial and G1 scored about the same at a 288 MB heap.
  - JEP 523 makes G1 the default everywhere and says it is "competitive" with Serial. It is a goal statement, not data.
  - A DZone claim of G1 overhead at about 43 MB versus 1.7 MB for Serial is unverified. I found no solid per-GC native overhead number. [low]
  - Generational ZGC (the only ZGC in JDK 25) targets pauses under 1 ms. Its memory overhead is unquantified, and its concurrent threads would compete with Rust for cores. I do not recommend it. [med]
- `-XX:TieredStopAtLevel=1` saves C2 compiler threads and arena memory. Liberica and Google Cloud Run docs recommend it for footprint. I found no MB figure. It costs peak speed. [med]
- Thread stack and compressed class space:
  - `-Xss` only matters for touched pages, so the saving is small. [low]
  - `CompressedClassSpaceSize` is a virtual reservation, so it acts as a leak guard, not a saving. [med]
- Lazy loading: HotSpot already loads classes on first use. The wins are not preloading and not letting FML scan assets. I found no data on how many MC classes load. [low]

**2. Startup, AOT and CRaC**
- Default CDS (`-Xshare:auto`) is on and file-backed. Archived classes do not count as dirty footprint.
- Leyden AOT cache (JEP 483, JDK 24; JEP 514, 24; JEP 515, 24; JEP 516 any-GC, JDK 26; JEP 544 AOT code, targeted JDK 28 per the Leyden page, not delivered) has these limits:
  - Custom class loaders are not cached. A design for opt-in (`setAOTCompatible`) was only a draft and prototype in leyden-dev, January 2026. I found no confirmation it shipped in 26 or 27. [med]
  - NeoForge loads MC and mod classes through `ModuleClassLoader`/`TransformingClassLoader` (confirmed in the FancyModLoader source). So AOT would cover only JDK and app-classpath classes, not the MC or mod classes you care about. [med-high]
  - The classpath must match in order and jar timestamps must be kept. Dump and run flags must match, including compact headers (leyden-dev, 2025-10).
  - JEP 514's one-step `-XX:AOTCacheOutput` is a `java` launcher feature that splits the invocation. Use the two-step `AOTMode=record` then `create` run from a normal `java`, then pass `-XX:AOTCache=` in the `JavaVMOption` array.
  - No source documents `JNI_CreateJavaVM` with AOT. Treat it as plausible, because it is an ordinary `-XX` flag, but unverified. [low]
- Expected gain is small and probably under about 0.3 s. The boot already runs in the background behind the title screen. I found no FML-specific number. [low]
- CRaC is Linux only (Azul docs). There is no macOS or Apple Silicon support, and it could not checkpoint a process holding Metal and Rust state anyway. [high]

**3. JNI versus FFM and batching**
- Typical numbers:
  - JNI about 35 ns versus Panama `invokeExact` about 30 ns on a tiny call (SoftwareMill microbench).
  - Panama upcalls attach and detach non-Java threads around each call, which is costly (panama-dev, 2021).
  - jni-rs's own bench notes that attach/detach is about 100x one method call. Keep threads attached. Sunrise does this, and its `Attached` guard detaches the server thread on drop.
- FFM `critical` downcalls exist since JDK 22, for trivial calls that never call back into Java. The "JNI critical natives removed in JDK 18" claim I could not confirm. [low]
- Verdict: no case for moving to FFM. Sunrise's 100 ns per request is already below a frame-level concern. Batch per tick, not per call. [high]

**4. Threads, GC pauses, process isolation**
- HotSpot does not pause threads that are running native code. A thread blocks only when it returns to Java or enters a JNI function (hotspot-gc-dev, 2009; JDK-8357684). So the render thread must never touch `JNIEnv`.
- Instead it should read raw pointers from `GetDirectBufferAddress`, once, into a double-buffer or seqlock that the worker publishes. [med-high]
- Fix the sunrise gap by serving open-screen frames from the last recording and refreshing asynchronously.
- With Serial and a small young gen, pauses stop Java threads only. They are short minor GCs, but a full GC on about 200 MB could take 100 ms or more (my estimate). Sizing the heap and avoiding allocation bursts matters more than ZGC. [low]
- A separate process:
  - It saves no memory. You pay a second base JVM (about 20 MB measured) plus ring-buffer wakeups.
  - It breaks the synchronous in-order call model (#1058).
  - Its benefits are crash and GC isolation, and the ability to kill the JVM. JNI cannot re-create a VM once destroyed.
  - Shared-memory ring latencies of 0.4-40 µs come from one talk. I found no XPC or Mach numbers. [low]

**5. native-image and Espresso**
- native-image is closed-world. Runtime class generation, `Class.forName` of unknown classes and invokedynamic tricks conflict with it, and Mixin and ASM need them (GraalVM docs). Mods that use Mixin therefore cannot run. [high]
- Espresso:
  - Its FAQ says it is "2-3x slower than HotSpot".
  - Production support is Linux x64 only, and other platforms are experimental. [high]
  - It would not use less memory. Not viable.
- Build-time Mixin application: I found no existing tool. A bake step is my hypothesis, not an existing option. [low]
  - Run FML/ModLauncher transforms once at install, write the transformed classes to a jar, and load that jar with the app loader.
  - That would let AOT apply and drop ASM and Mixin from runtime.
  - It is large work, because mod discovery, events and sunrise's `BridgeProcessor` all assume FML's loader.

**Recommended JVM config and architecture** (target: roughly 300-400 MB extra footprint for 1-10 small mods, 0 ms on-frame; the figure is my estimate and unmeasured)

```
-XX:+UseSerialGC -Xms48m -Xmx320m -Xmn40m -XX:MinHeapFreeRatio=10 -XX:MaxHeapFreeRatio=30
-XX:+UseCompactObjectHeaders
-XX:TieredStopAtLevel=1 -XX:CICompilerCount=1 -XX:ReservedCodeCacheSize=48m
-XX:MaxMetaspaceSize=192m -XX:CompressedClassSpaceSize=128m
-XX:-UsePerfData -Xshare:auto
-XX:NativeMemoryTracking=summary   (dev builds only)
```

- Raise `-Xmx` only if the measured live set after a full GC exceeds about 200 MB. Heavy tech mods (Mekanism, AE2) need C2 and more heap: use tiered with `CICompilerCount=2` and Xmx 640m.
- Architecture:
  1. Java never runs on the render thread. All frame data is Rust-owned.
  2. Java writes recordings into direct buffers that Rust replays. The recording is double-buffered, and a stale one is dropped or reused.
  3. Replace window-thread synchronous Java calls with async requests plus cached results.
  4. Keep world and chunk data in Rust as views. Fix whole-jar scans such as `listResources` so garbage stays low.
  5. Stay on Temurin 25 LTS. Revisit when JDK 28's AOT code and custom-loader support is confirmed.
- Verify with `footprint -p <pid>`, not RSS, and use ≥3 runs against Java MC with the same mods.

**Not verified:** AOT with `JNI_CreateJavaVM` on macOS, Serial and G1 native overhead at about 300 MB, the C1-only slowdown for real mods, MC class and metaspace counts for 1-10 client mods, XPC latency, JNI critical natives removal, and whether custom-loader AOT shipped in JDK 27.

Searched: 25 web searches plus 9 gh/ctx fetches, 14 sources read.

Sources:
- https://github.com/sunrise-org/sunrise (branch java-mods: crates/horizon-java-host/{Cargo.toml,src/lib.rs,examples/crossing_bench.rs}, docs/java-mods.md, docs/java-mods-map.md; issues #491, #1058, #326), 2026-11-09 to 2026-11-15
- https://openjdk.org/jeps/519 (updated 2026-04-14)
- https://openjdk.org/jeps/523
- https://openjdk.org/jeps/514
- https://openjdk.org/jeps/516
- https://openjdk.org/jeps/544
- https://mail.openjdk.org/pipermail/leyden-dev/2026-January/002900.html
- https://mail.openjdk.org/pipermail/leyden-dev/2025-October/002747.html
- https://www.graalvm.org/dev/reference-manual/espresso/faq/
- https://docs.azul.com/core/crac/crac-engines
- https://mail.openjdk.org/pipermail/hotspot-gc-dev/2025-April/051778.html
- https://mail.openjdk.org/pipermail/hotspot-gc-dev/2009-April/000914.html
- https://softwaremill.com/welcome-to-panama/
- https://android.googlesource.com/platform/external/rust/crates/jni/+/05c8085/benches/api_calls.rs
- https://www.developer-tech.com/news/oracle-jdk-27-post-quantum-tls-compact-headers/ (2026-09-16)
- https://github.com/neoforged/FancyModLoader (ModuleClassLoader.java)
- https://docs.bell-sw.com/liberica-jdk/10/how-to/jvm-memory-configuration/
- Local check: /Library/Java/JavaVirtualMachines/temurin-25.jdk/Contents/Home/lib/server/classes_coh.jsa (Temurin 25.0.2+10)
