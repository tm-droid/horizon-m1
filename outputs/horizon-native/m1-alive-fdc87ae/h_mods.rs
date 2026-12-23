fn m1_alive_mods(mods: &mut Vec<crate::game::native_hooks::NativeMod>) {
    crate::game::m1_alive_glue::list(mods);
}
