# leaf-cull-pack-aware (fdc87ae) - UNCOMPILED

Patch: `leaf-cull-pack-aware.patch` (git apply format, repo-relative a/ b/ paths, base: nightly-2026-11-08-fdc87ae).

## Why
`Graphics::leaf_culling_effective*` returned `Off` whenever any pack id other than `vanilla` was active.
63 texture/CTM/colour packs, none with leaf models or blockstates, therefore silently disabled leaf culling.

## What changed
- `crates/horizon-client-render/src/packs.rs` (top, ~L12-60): `LEAF_MODELS_REPLACED` static (default `true` = unknown,
  conservative), `leaf_models_replaced()`, `set_leaf_models_replaced()`, `is_leaf_model_file()`,
  `replaces_leaf_models(&[Pack])`. It lists each active pack's files via the existing `pack_files` (names only, no
  contents) and returns true if any is `assets/*/blockstates/*leaves*.json`, `assets/*/models/block/*leaves*.json`, or a
  parent every leaf model inherits (`models/block/{cube_all,cube,block}.json`), or a pack filter hides vanilla's
  `oak_leaves` model/blockstate, or a pack cannot be read.
- `crates/horizon-client-render/src/graphics.rs` (~L635-670): `leaf_culling_effective` and `..._with_server_packs` call new
  `leaf_culling_given(vanilla_models, leaf_models_replaced)`: culling stays on if packs are vanilla OR do not replace
  leaf models. `vanilla_models*` is unchanged.
- `crates/horizon-client/src/game/packs.rs`: `startup_root` returns `(PathBuf, bool)` (bool = `replaces_leaf_models` over
  selected + server packs, computed once per load); `stage_pack` -> `StagedPack.leaf_models_replaced`;
  `apply_staged_pack` calls `set_leaf_models_replaced` right before the existing
  `streaming.leaf_culling = effective_leaf_culling()` + `reload_resources` (full remesh).
- `crates/horizon-client/src/game.rs` (~L21133) and `game/startup_menu.rs` (~L369): the two startup paths set the flag.
- Tests (graphics.rs tests module): `packs_that_keep_leaf_models_keep_leaf_culling`, `leaf_model_files_are_told_from_texture_files`.

## Still gated by `vanilla_models` (not loosened)
Particle culling (`game/particle_culling.rs:519`) and occlusion culling (`game/occlusion_culling.rs:2042`) via `model_packs_are_vanilla()`.

## Remesh on pack change
Yes: a pack reload (selection or server pack) ends in `apply_staged_pack`, which sets the flag, recomputes
`streaming.leaf_culling`, then `reload_resources` marks every section dirty. A settings change that flips the effective mode
goes through `all_sections_changed` (`game.rs` ~L14743).

## Not verified
Nothing compiled, no cargo, no tests run, game not run. Only `rustc -Z unpretty=normal` parse and `git apply --check`.
Unmeasured: extra file-name scan of every active pack per reload and at startup (63 packs, zips opened a second time
beyond `build_overlay`; the overlay cache may skip its own scan). Mod content roots (`mods::content_root`) are not
checked for leaf models. The flag is a process-wide static (one game per process assumed).

## Gate before adopting
1. cargo test -p horizon-client-render (graphics + leaf_culling tests) on a free machine.
2. Bench forest with `leafCulling:solid` and the 63 packs vs fix5: median of >= 3 runs, >= 2% gain, face count lower.
3. Visual check of the canopy (inside and edge views) with Os' Colorful Leaves: no holes, no missing inner faces.

## Other trees
Fork `horizon-engine` branch m1 (f1bb66f line) is restructured: `graphics.rs` and `packs.rs` hunks apply (offsets only);
the `horizon-client` hunks do not (files moved to `game/world/packs/mod.rs`, `game/interface/startup_menu.rs`, and
`startup_root` takes `mod_sources`). A port is needed there.
