# particle-cull on f1bb66f

M1 plays with `particleCulling:off` (config/game/horizon-graphics.txt). On fdc87ae that drew every live
particle; the fdc87ae patch added a view test for that case.

f1bb66f already has the view test (`ParticleEngine::render_in_view`, particles/view_cull.rs: vanilla's point
test against the camera frustum pulled back 3 blocks) and uses it when Particle Culling is on. With it off, the
game still calls `render`, which passes no frustum. This port calls `render_in_view` with the same
`view_frustum` the culled path uses, so off-screen particles are skipped with culling off too. The fdc87ae
patch's own `cull_reach` box test and the native-shader-pack exception are not carried: f1bb66f's frustum is
already joined with the frame's world views (`JoinedFrusta`), which is what that exception was for.

Status: applies to f1bb66f + the stack before it; compile-checked in the cloud with the rest of the stack.
Not yet measured.
