# gamedir-cache (fdc87ae stack, 2026-11-26)
Why: forest-flight Time Profiler (outputs/perf-2026-11-26/P1-forest-profile.md): `Game::game_dir()` =
`std::env::current_dir()` runs every frame via native_data_dir (native_setting <- native_hud, reworked_maps
frame/draw) and shader_packs_dir (shader_pack_inputs <- render_frame). getcwd = 13.7% of render-thread samples.
Change: cache the folder in a static Mutex<Option<PathBuf>>; `forget_game_dir()` right after the only non-test
`set_current_dir` (game.rs, `--game-dir`). `cfg!(test)` keeps asking the OS (tests change cwd).
Expected: ~0.19 ms/frame less main-thread CPU; no fps change while GPU-bound. Status: not built, not benched.
Applies after the daily7fix stack (made on top of its game.rs/options.rs hunks).
