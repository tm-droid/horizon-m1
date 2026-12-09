# anim-frame-compact (f1bb66f)

M1 patch re-ported: animated sprites' colour frames are shared by every clone and, once a renderer
has built its animator, LZ4-compressed on a thread of their own (`pack_animations`), so the raw
copy is freed for all. A renderer made again uncompresses them while it reads them. Files:
sprites.rs, gfx/animate.rs (tests), game.rs (calls `pack_animations`).
Tests: render `sprite` (138) and `animate` (22) pass.
