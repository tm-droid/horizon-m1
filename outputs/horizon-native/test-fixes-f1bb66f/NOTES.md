# test-fixes (f1bb66f)

Reduced. Kept only the crates/horizon-shaders/src/translate/mod.rs hunk (hz_fullbright also added to the uniform block when a geometry stage's combined vertex source uses it): a functional fix that belongs with fullbright-shaderpack.
Dropped the terrain_parts_tests.rs hunks: they rewrote test expectations for our terrain-single-draw patch, which is not ported (upstream landed its own single-draw; its tests keep the old expectations and `a_packs_terrain_alpha_test_applies_to_both_parts` describes the upstream behaviour). Not run (GPU tests).
