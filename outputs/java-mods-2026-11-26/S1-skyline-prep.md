# S1: Antsahw/Skyline `multiversion` before a spike (2026-11-26, gh api only, nothing cloned)

Head dc51806 (2026-11-23 18:20Z), 924 ahead / 0 behind f1bb66f; bursty single-author fork, 0 stars, issues off, quiet 3 days.
11-23 java-mods commits: 1b7c8c6 (client builds with/without Java mods), 552d225 (upstream merge, 151), 404958b (no channel size cap), b345a45 (Java OpenGL off discrete GPU).

## Gate (crates/horizon-jvm/src/gate.rs, 26.3 Fabric route)
- Real ownership check, not telemetry: launcher writes a 600 s owner record (UUID in accounts.json); game calls only
  api.minecraftservices.com (`/minecraft/profile`, `/entitlements/mcstore`) with the player's bearer token.
- No owner + jars in mods-java/ -> exit 78 (lib.rs:53; java_mods_bridge.rs ~509-518). HORIZON_JAVA_OPTIONAL=1 continues without mods.
- Dev bypass: `#[cfg(feature="dev")]`, HORIZON_JAVA_MODS=1 checked first (gate.rs ~280-290). Feature `horizon-client/java-mods-dev`.
- 1.20.1 route (`java-mods-120`, horizon-jvm-remote) shows no gate references (medium confidence).
- No telemetry/analytics/auto-update found in horizon-jvm, horizon-jvm-remote, launcher java_variant.rs. Not checked: upstream opt-in benchmark uploads (e3dcde5).

## macOS
- Untested: docs/java-bridge-beta.md:18 "macOS | No Fabric mods build yet"; no macOS java job in CI.
- libjvm: lib.rs:283-300 `<home>/lib/server/libjvm.dylib` via libloading; home from HORIZON_JAVA_HOME, JAVA_HOME/PATH,
  /Library/Java/JavaVirtualMachines/*/Contents/Home, /usr/libexec/java_home (horizon-prepare/src/java.rs:173-177, ~284) -> Temurin 25 should be found.

## Build
`cargo build --profile fast -p horizon-game --bin horizon-client --features horizon-client/java-mods-dev`; needs JDK 25 (build.rs runs javac), rust >= 1.90.
Fabric libs from maven.fabricmc.net, SHA-256 pinned (fabric-loader 0.20.1, sponge-mixin 0.17.5, fabric-api 0.165.0+26.3; libs.rs:58-80).
Docs: ~10 GB disk / 8 GB RAM for the 26.3 build (java-bridge-beta.md); ~30 GB / 16 GB for everything (skyline-dev.md).

## Perf / JVM flags
Only Linux 2-core no-GPU numbers (java-bridge-perf.md): 81-jar pack RSS 3.9-4.4 GB, tick 114-129 ms (vanilla 11.5); no mods = no cost.
Default flags (lib.rs:600-640): G1, MinHeapFreeRatio 10 / Max 30, periodic GC 30 s, string dedup, AutoCreateSharedArchive (CDS ~228 MB),
no -Xmx (25% of RAM = 2 GB); HORIZON_JVM_OPTIONS appended last (use it for the R4 flags).

## Licence
Tree LGPL-3.0-or-later; NOTICE.md stale (says MIT). Bridge upstream (iaxivers) MIT. Keep LGPL, credit iaxivers + martipops.

## Risks
macOS/Metal/JNI path never run; dev build is "developers' harness only"; disk + 8 GB RAM tight (one JVM, cap heap);
fresh 151-commit upstream merge may still need compile fixes; G1 default + CDS archive cost RAM -> override with R4 flags.
