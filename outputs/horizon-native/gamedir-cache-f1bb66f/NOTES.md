# gamedir-cache on f1bb66f

M1's gamedir-cache (fdc87ae) ported by hand. `Game::game_dir()` keeps the working directory after
the first ask instead of calling getcwd every frame (HUD mods and the shader-pack list ask each
frame; 13.7% of the render thread in a forest flight on the M1). On f1bb66f the folder is set in
`game/runtime/launch_options.rs`, so `forget_game_dir` is `pub(crate)` and called there.
The first export of this port applied with fuzz into the wrong file and broke the build; this
version is written against f1bb66f directly and compile-checked with the rest of the stack.
