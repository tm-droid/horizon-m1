# pack-primitives

Mod world primitives (beacon beams, lines, boxes, world-primitive text from `horizon_client::world_primitives`) are visible under an OptiFine/Iris-style shader pack.

## Why they were invisible
They were drawn at the end of the vanilla world pass. With a pack, `pack_post` blits that pass's colour into colortex0 and then draws the pack's sky, terrain, entities and translucents over it. Primitives write no depth, so everything the pack drew covered them.

## What
- `gfx.rs`: when the active pack can take them (`PackPost::primitives_format`), the vanilla-pass draw is skipped and `WorldPrimitives::set_pack(true)` is set before `prepare`. After `post.set_weather`, `WorldPrimitives::pack_draw` hands the frame's uploads to the pack (`post.set_primitives`).
- `gfx/pack_post.rs`: `draw_primitives` draws them into the buffer the pack's terrain program writes first (`scene_buffer`; MakeUp's is colortex1, main side, `LoadOp::Load`) with the pack's depth (`LoadOp::Load`, no write). It runs after the pack's translucent terrain, entities and weather and before the first composite or final pass. If the pack has neither, it runs after the last pass, before the colortex0 copy to the screen. `primitives_format` requires the world blit to write depth (`blit_depth`), a float scene buffer, and a blendable format.
- `gfx/world_primitives.rs`: pipeline creation moved into `pipelines(..., gl_depth)`. The pack variant uses `LessEqual` depth (GL window depth) in colortex0's format, built lazily. New `PackDraw` and `draw_batches` are shared with the old `draw`.
- `gfx/world_primitives.wgsl`: `to_target` flips y (pack buffers keep GL rows) and maps depth to `1 - d` (same as `fs_blit`). It is active only when `Globals.viewport.z == 1`.

## Not covered
Mod world text from the entity buffer (`world_text_pipeline`, gfx.rs ~10793) still draws in the vanilla pass and is still covered under packs. It needs entity-buffer bind groups in the pack pass, so it is not cheap.

## Risk
- The first version always drew into colortex0. fix7 (99f8d2efca6f) was built with it and showed no beam in game under MakeUp, whose scene is colortex1.
- Primitives are drawn after the pack's lighting and before composite, so bloom, tonemap and fog from composite passes apply to them. They are not lit by the pack.
- Line widths use the window size, not the scaled world size (as before).
- Without a pack, or when `primitives_format` is `None` (no depth blit, integer or non-blendable colortex0), behaviour is unchanged. The no-pack shader path only adds a uniform-false branch.

## Verify in game
1. Without a pack: waypoint or mod beam looks as before.
2. With MakeUp on: stand away from a waypoint beam. It must show against sky and terrain, be hidden behind terrain (depth test), and "through walls" primitives must still show.
3. Check the log for wgpu validation errors, and that the beam is not vertically mirrored.
