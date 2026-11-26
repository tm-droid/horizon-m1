# S4: forest-scene cost upstream + PGO recipe (2026-11-26, gh api + web only, nothing built)

## A) Forest
- No upstream forest fps or forest load-time numbers, and no issue about either (benchmark result pages removed in cbfa06d, 2026-11-09). Our forest scene is upstream's own scene (tools/graphics_bench.py, sunrise docs/benchmark.md).
- Leaf culling is already in fdc87ae, but off by default.
  - Commits: 095b522 (2026-10-31, front-to-back cutout order), 6009612 (2026-11-01), 3778026 (2026-11-03, Hidden Faces).
  - Upstream measurement for 3778026: leaf quads 7.6M -> 4.6M, about -1 ms GPU frame, on an RD 48 forest capture.
- fdc87ae modes (source graphics_ui.rs:715-726): Off, Hidden, Solid, SolidAggressive, Hollow. Hollow drops faces between leaves, so gaps show through.
  - Live horizon-graphics.txt has `leafCulling:off`.
  - The setting is ignored when a non-vanilla or leaf-model resource pack is on.
- Sodium has no documented internal leaf culling (that comes from separate addons), so the Sodium baseline probably draws every leaf face as well.
- Post-base worldgen changes (fdc87ae..f1bb66f) that might shorten forest load:
  - 9ee7b16 (2026-11-10, branchless range choice, about 4.5% of proto generation at one thread).
  - e8578c2 (2026-11-10, noodle/spaghetti caves sample only the branches they read).
  - Nothing post-base targets leaves, cutout or tree placement.
- Open issue sunrise #627: GPU culling draws in id order and loses to CPU culling. Keep gpuCulling:false.
- Open issue sunrise #836: leaf culling had no effect on AMD/Vulkan. Verify it takes effect here.

## B) PGO on macOS aarch64
- Recipe (doc.rust-lang.org/rustc/profile-guided-optimization.html):
  1. Build with `-Cprofile-generate=DIR`.
  2. Run the bench flights.
  3. `llvm-profdata merge -o merged.profdata DIR`, using the llvm-profdata that matches the rustc LLVM.
  4. Rebuild with `-Cprofile-use=merged.profdata` and the same flags.
  - cargo-pgo (Kobzol) wraps these steps.
- Pitfalls:
  - .profraw is written only at a clean exit (no kill).
  - Counters are non-atomic, so multithreaded runs undercount.
  - The profile goes stale on any code change, including a rebase.
  - It can overfit the profiled scenario (Bevy #4586).
  - It speeds up CPU-side code only, not GPU or driver time.
- Gains elsewhere: rustc about 5%, clang/LLVM up to 20%; Bevy microbenchmarks mixed (+2-5% / -27%); Unreal about +10% CPU-heavy.
  - No renderer-specific figure. Expect low single digits on GPU-bound frames.
- BOLT: ELF only (llvm bolt/README.md), so it does not apply to macOS Mach-O.

## Top 3 for forest (ranked by evidence)
1. Bench leafCulling Solid, then Hidden/Hollow, on the forest scene (n >= 3). Check visuals and that the mode actually takes effect.
2. Rebase to f1bb66f for the 2026-11-10 worldgen changes. Measure load time and fps separately.
3. PGO trained on the forest and village flights. This has the weakest evidence.
