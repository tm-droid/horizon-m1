# screen-effects-fold on f1bb66f

Commit b365d7e in /tmp/portA (on 4b9e6ce, pass-merge). Touches `src/gfx.rs`, `src/hud.rs`,
`src/hud/coverage_tests.rs` (crate horizon-client-render).

## What
The "Screen effects" pass (vignette, pumpkin, portal, powder snow, etc.) draws at the start of
the HUD's first pass instead of a full-screen pass of its own, when nothing differs: same target,
no depth buffer, nothing drawn between. `HudRenderer::first_pass_has_no_depth` checks the first
pass; `draw_range` takes `first: Option<&dyn Fn(&mut RenderPass)>`.

## Changed versus the old version
gfx.rs was restructured upstream (layered HDR frame: separate HUD target, HUD backdrop, coverage
attachment; menu-blur readiness check). The fold now also needs:
- no layered HUD target (`hdr.hud()` None, so the HUD draws on the frame and `hud_backdrop` is a
  no-op) and no coverage attachment (the screen pipelines have one colour target);
- no 3d crosshair (as before).
The HUD target, coverage and menu-blur readiness are now computed before the screen effects
(CPU/device work only, no encoder commands, so order of GPU work is unchanged).
Extension: the old patch folded only into the pre-blur HUD range (`0..blur_at`), which is empty
without a menu blur, so in normal play it never folded. Now, with no menu blur, it folds into the
single HUD call (`0..len`); with a blur, still only into the pre-blur range. The depth check now
uses `depth_batches::depth_clip` (covers `Depth` and `DepthGlint`).
New: `HORIZON_SCREEN_FOLD=0` keeps the separate pass (A/B switch; the original had none).

## Checked
- `cargo check -p horizon-client-render -p horizon-client`: clean.
- New unit test `hud::tests::screen_effects_fold_only_into_a_first_pass_without_depth`: pass.
- `-- hud pack_post screen`: 416 pass (incl. hud coverage GPU tests), 14 ignored (pre-existing).

## Needs a Mac test (MakeUp and vanilla)
- Pumpkin overlay, vignette, nether portal, powder snow, low-health tint still under the HUD,
  unchanged, with and without an open menu (blurred and unblurred), and with F3 crosshair.
- Fold only happens when HDR layered output is off; with HDR on the old path runs.
- Compare GPU frame time with `HORIZON_SCREEN_FOLD=0`; `pack_timing` should drop "Screen effects".
