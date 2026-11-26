# screen-effects-fold

Applies after pack-primitives.patch. Touches `crates/horizon-client-render/src/gfx.rs` (frame encode, "Screen effects" block) and `hud.rs` (`draw_range`).

## What
The "Screen effects" render pass (vignette, overlays, underwater, fire, pumpkin, powder snow, portal) loaded and stored the whole colour target just to draw a few full-screen quads. Those quads are now recorded as the first draws of the HUD's first pass (`draw_range(0..blur_at)`), which already loads the same target.

## Why it is identical
- Draw order stays: world/hand/outline/post-effects, screen quads, HUD. Nothing else drew between them.
- Same target view, format and sample count; the screen pipelines have no depth state, so the fold is only used when the HUD's first run is not `Blend::Depth` (that pass would get a depth attachment).
- The HUD sets its own bind group, vertex buffer and pipeline per run, so the screen state does not leak.
- The "Screen tints over the kept world" pass targets the hand-light view, not this target; it stays a separate pass.

## Fallback (old separate pass kept)
`overlay.crosshair > 0` (the 3d crosshair pass sits between them), the HUD's first range is empty (F1 hidden HUD, menu blur at vertex 0), size is 0, or the first HUD run needs depth.

## Expected saving
One full-target load/store pass less per frame while any screen effect is active (normally the vignette): about 0.7 ms GPU on 2880x1676 on M1. The "Screen effects" pass-timing entry disappears when folded; its cost shows inside "HUD".

## Verify
- `git apply --check -p1` after pack-primitives.patch; `cargo check -p horizon-client-render`.
- Visual diff screenshots with vignette on, a carved pumpkin on the head, underwater, in fire, powder snow, nether portal: identical to the base build. Also F1 and F3 (fallbacks) and an open menu with blur.
- Bench: median of >= 3 runs, expect >= 2% on GPU-bound runs; check pass timings with HORIZON_SHADER_PACK_TIMING=1.
