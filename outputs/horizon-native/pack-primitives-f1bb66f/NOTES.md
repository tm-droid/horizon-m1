# pack-primitives (f1bb66f)

M1 patch re-ported: under a shader pack, native mods' world primitives (lines, boxes, beams)
are drawn into the pack's colortex0 over its depth after its translucent geometry, so the
pack's own world no longer covers them. Only when the pack's colortex0 is a blendable float
format; otherwise they stay in the world pass as before.

Reworked for f1bb66f's staged primitives (5 `RenderLevelStage` stages, mods' own pipelines):
under a pack, the quads and lines of every stage go to the pack (`WorldPrimitives::pack_draw`,
drawn by `PackPost::draw_primitives`); mods' own pipeline quads stay in the world pass. The
pipeline building and the batch drawing are shared (`pipelines`, `draw_spans`).

Files: gfx/world_primitives.rs, gfx/world_primitives.wgsl (GL rows and depth for the pack),
gfx/pack_post.rs, gfx.rs. Tests: `world_primitives` (4 pass).

Upstream fixed the same thing on Dec 12 (bb5ee6bc98, in nightly 7ec3f5b): drop this patch when
the build moves to that nightly or later.
