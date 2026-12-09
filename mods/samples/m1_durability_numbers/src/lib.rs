//! Converted by jport from demo.jar (m1_durability_numbers 1.0.0). Generated: do not edit.
use mod_api::*;
#[allow(dead_code)] // copied whole; a mod uses part of them
mod jrt;
#[allow(dead_code)]
mod compat;
#[path = "gen/mod.rs"]
mod r#gen;

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, cx: &RegistrationContext) {
        compat::runtime::register(r, cx, "m1_durability_numbers", r#gen::entrypoints)
    }

    fn item_tooltip(&self, host: &dyn ClientHost, event: &mut ItemTooltipEvent<'_>) {
        compat::fabric::item_tooltip::dispatch(host, event)
    }
}
