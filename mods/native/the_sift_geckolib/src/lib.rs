//! The Sift 2.0.6's GeckoLib creatures for Horizon: one [`geckolib::GeoEntityRenderer`] per
//! entity type The Sift's `TheSiftClient` registers a GeckoLib renderer for, converted from the
//! jar's renderer, model and entity classes (see the README for what each reads and what the
//! engine still has to supply).

pub mod entities;
pub mod facts;
pub mod intro;
pub mod mirror;

use mod_api::{
    ClientHost, ClientLevelLoadEvent, ClientLevelUnloadEvent, ClientTickPostEvent, EntityRenderers,
    Hooks, RegisterEntityRenderersEvent, Registrar, RegistrationContext,
};
use std::sync::Arc;

/// The soul block the Singer holds.
pub const SOUL_BLOCK: &str = "the_sift:soul_block";

/// Register every Sift renderer with `renderers`.
pub fn register_all(renderers: &mut dyn EntityRenderers) {
    for row in entities::all() {
        renderers.register(row.entity_type.to_owned(), Arc::new((row.build)()));
    }
}

/// The mod.
#[derive(Default)]
pub struct TheSift;

#[mod_api::horizon_mod]
impl Hooks for TheSift {
    fn register(&self, registrar: &mut dyn Registrar, _context: &RegistrationContext) {
        mirror::register(registrar);
        intro::register(registrar);
    }

    fn register_entity_renderers(
        &self,
        _context: &RegistrationContext,
        event: &mut RegisterEntityRenderersEvent<'_>,
    ) {
        register_all(event.renderers);
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        if entities::singer::soul_block().is_none() {
            entities::singer::set_soul_block(host.block_key(SOUL_BLOCK));
        }
        mirror::tick();
        intro::tick(host);
    }

    fn client_level_load(&self, _host: &mut dyn ClientHost, event: &mut ClientLevelLoadEvent<'_>) {
        intro::level_loaded(event.dimension);
    }

    fn client_level_unload(
        &self,
        _host: &mut dyn ClientHost,
        _event: &mut ClientLevelUnloadEvent<'_>,
    ) {
        facts::facts().clear();
        mirror::clear();
    }
}
