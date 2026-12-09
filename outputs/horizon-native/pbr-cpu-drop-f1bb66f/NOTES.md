# pbr-cpu-drop (f1bb66f)

Changes vs fdc87ae:
- assets.rs: the `sprites.pixels.shrink_to_fit()` hunk failed, re-added as shrink_to_fit of `sprites.normals` and `sprites.specular` after the pixels one.
- loading_window.rs moved to crates/horizon-client/src/game/runtime/loading_window.rs; `.get()` hand-applied there.
- mesher/source_tests.rs (new upstream test fixture) updated: `pbr_normals`/`pbr_specular` use `SpritePixels::new(vec![])`. It also gets `emissive_table: vec![]`, which belongs to emissive-bsearch (that patch adds the field; the fixture is only broken under `cargo check --tests`).
