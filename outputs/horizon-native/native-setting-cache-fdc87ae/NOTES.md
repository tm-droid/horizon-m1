# native-setting-cache (fdc87ae stack, 2026-11-26)
Why: forest-flight Time Profiler (outputs/perf-2026-11-26/P1-forest-profile.md): `Game::native_setting` does
`fs::read_to_string` of `horizon-mods/.horizon-mod-data/<id>/<key>` on every HUD/frame call (native_hud,
reworked_maps frame/draw, zoom). After the getcwd removal (gamedir-cache) it is 0.6% of main-thread samples
(6.1% before; most of that was the path building and getcwd). File opens on the render thread are the point.
Change: `static NATIVE_SETTINGS` (Mutex<BTreeMap<mod, BTreeMap<key, Option<String>>>>) filled on first ask,
missing file cached as None, so values and defaults are the same. `native_set_setting` drops the key after
writing. `cfg!(test)` always reads the file, as gamedir-cache does.
Risk: a file changed behind the game's back (hand edit, a mod writing into `native_data_dir` itself) is not seen
until restart. Nothing in the tree or the launcher writes these files while the game runs (modpack import only
runs with the game closed; Mod Menu's `write_data` writes icon.png/modmenu.json, which no setting reads).
Applies after the daily7fix stack and gamedir-cache. Status: not compiled, not benched.
Not added to daily7fix-stack.txt.
