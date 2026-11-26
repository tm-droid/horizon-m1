# A3: fdc87ae hot-path audit for the forest gap (2026-11-26, read-only; nothing built or run)
Paths relative to outputs/horizon-src-nightly/nightly-2026-11-08-fdc87ae/crates. Live: workers:0 (auto), lodDistance:0, leafCulling:off.

1. **3 pool workers on M1 (verified).** `horizon-threads/src/lib.rs:38-48` sets workers = min(cores, P-cores) - 1, which is 3 on 4P+4E.
   - Those 3 workers run gen, decoration, light and meshing.
   - Upstream's reason (#11294, base M4): p99 frame time fell 20 -> 7 ms going from 9 workers to 3.
   - Override: `HORIZON_JOB_THREADS` (`jobs.rs:185`) or Graphics `workers:`.
   - Try: forest A/B at 4 and 5 workers, watching both load time and 1% lows.
2. **leafCulling Off.** At `mesher.rs:1708-1735`, every leaf-leaf face is emitted as cutout.
   - The default is Off (`graphics.rs:791`).
   - The mask code is cheap: scratch buffers are reused and sections with no leaves are skipped (`mesher/leaf_culling.rs:70-129`).
   - Try: hollow, solid, solidAggressive (see S4).
3. **Far-terrain threads** (`lod.rs:59-72,1455-1473`, 5 sampling + 2 meshing, raw threads). Not relevant while lodDistance is 0.
4. **Tree placement allocs.** Leaf distance update `worldgen/tree.rs:773-775` does `to_string()` plus two string-keyed property lookups per leaf.
   - Each tree also builds ~11 `PosSet`s and ~6 `to_vec()` (`tree.rs:560-600`), and `Shape.bits` is `Vec<bool>` (`tree.rs:705`).
   - Fix: a distance->state table per leaf block, and reuse the sets. Keep the insertion order (Java parity).
5. **Decoration in-flight cap** of workers*2 = 6 (`streaming.rs:1842,1886`), generation lookahead workers*3 = 9 (`streaming.rs:2117`).
   - Each scheduling pass collects and sorts all protos twice (`streaming.rs:1863-1878`).
   - Fix: a persistent ordered set.
6. **Chunk clone** for final neighbours (`streaming.rs:1909-1913`). Unverified whether it clones an Arc or the data.
Checked, fine: mesher scratch reuse, `FaceVisibility` early return, grid feature index, nearest-first pool queue, translucency sort only on block crossing, no rayon on hot paths.
