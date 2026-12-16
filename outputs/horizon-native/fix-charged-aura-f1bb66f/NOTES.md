# fix-charged-aura (f1bb66f)

M1 patch re-ported: under a shader pack, a charged creeper's or powered wither's energy swirl
goes to the pack's blended (translucent) entity program, so the pack's world no longer covers
it. Without that program it keeps Horizon's own additive draw. The swirl casts no pack shadow.

Files: gfx/pack_entities.rs (routing, `as_swirl_texture`, test), mobs/render.rs (swirl
vertices keep their direction for the pack's program).

Ported by hand: 3 of the 6 original hunks no longer applied after upstream reworked the
part routing. Applies on top of fix-pack-swirl. Tests: `swirl` (2 pass), `portal` (11 pass).
