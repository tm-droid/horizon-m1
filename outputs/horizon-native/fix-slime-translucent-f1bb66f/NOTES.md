# fix-slime-translucent (f1bb66f)

M1 patch re-ported by hand: under a shader pack, an entity's translucent layer (a slime's outer
cube, `entityTranslucent`) is batched as its own late run and drawn with the translucent entity
program, instead of with the opaque body. Files: gfx/entity_batch.rs, gfx/pack_entities.rs.
Test: `material_route` (2 pass, 1 ignored as before).
