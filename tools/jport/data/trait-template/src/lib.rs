use mod_api::*;

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    // JPORT-TODO: one method per mapped hook (see BRIEF.md).
}
