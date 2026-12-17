//! GeckoLib 5 for Horizon: a library native mod owning the `geckolib` namespace.
//!
//! - Reloads `assets/<ns>/geckolib/models/**.geo.json` and
//!   `assets/<ns>/geckolib/animations/**.animation.json` on every client resource reload, baking
//!   each model into a Horizon [`ModelPart`] tree off the render thread ([`bake`]).
//! - [`GeoEntityRenderer`] draws an entity type from a GeckoLib model, its controllers and its
//!   texture (plus an optional `_glowmask` layer), turning the head bone by the look angles.
//! - Receives GeckoLib's 12 clientbound payloads, with their exact Java wire bodies, as raw play
//!   channels from any server, a Fabric one running Java GeckoLib included ([`network`]), and
//!   declares the `geckolib:stack_animatable_id` component type.
//! - [`simple`] is the table entry point: "this entity type draws with this model, these
//!   animations and this texture".
//!
//! A mod that uses it depends on it by path, aliased by mod id (`geckolib = { package =
//! "mod-geckolib", path = ... }`), declares `geckolib = "^5"` under `[dependencies]` in its
//! `horizon-mod.toml`, and registers renderers from its own `register_entity_renderers`.

pub mod bake;
pub mod network;
pub mod renderer;
pub mod simple;

pub use geckolib_core as core;
pub use geckolib_core::{
    AnimatableManager, AnimationController, AnimationTest, BakedGeoModel, BoneSnapshots,
    ControllerOp, DataTicket, DataTickets, DefaultAnimations, DefaultedGeoModel, GeoModel,
    GeoRenderState, LoopType, PlayState, RawAnimation, TIMELINE_FINISHED,
};
pub use renderer::{
    FULL_BRIGHT, Frame, GeoEntityHooks, GeoEntityRenderer, GeoLayer, LivingFrame, SKY_ONLY_BRIGHT,
};
pub use simple::{SimpleGeoEntity, register_simple};

use geckolib_core::GeckoLibCache;
use mod_api::{
    AddClientReloadListenersEvent, ClientHost, ClientLevelUnloadEvent, ClientReloadContext,
    ClientReloadListener, ClientTickPostEvent, ComponentTypesEvent, FileToIdConverter, Hooks,
    Identifier, ModelPart, Registrar, RegistrationContext, ReloadApply, ReloadResourceError,
};
use network::CommandQueue;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, PoisonError, RwLock};

/// This library's mod id and namespace.
pub const MOD_ID: &str = "geckolib";
/// The data component a `GeoItem` stack carries its animatable instance id in (a VarLong).
pub const STACK_ANIMATABLE_ID: &str = "geckolib:stack_animatable_id";
/// Asset directory of geometry files under `assets/<ns>/`.
pub const MODELS_DIR: &str = "geckolib/models";
/// Asset directory of animation files under `assets/<ns>/`.
pub const ANIMATIONS_DIR: &str = "geckolib/animations";

/// One loaded model: GeckoLib's baked geometry and the Horizon part tree baked from it.
pub struct GeoParts {
    /// The geometry, as the animation processor reads it.
    pub geo: Arc<BakedGeoModel>,
    /// The part tree, unposed ([`bake::bake_model_part`]).
    pub part: ModelPart,
}

/// GeckoLib's client state: what the reload listeners loaded, payloads waiting for their
/// animatable, and the client's tick and level counters.
#[derive(Default)]
pub struct Runtime {
    cache: GeckoLibCache,
    parts: RwLock<HashMap<String, Arc<GeoParts>>>,
    commands: CommandQueue,
    tick: AtomicU64,
    level: AtomicU64,
}

impl Runtime {
    /// Models and animations by resource id (`ns:entity/x`).
    pub fn cache(&self) -> &GeckoLibCache {
        &self.cache
    }

    /// The baked part tree of model `id` (`ns:entity/x`), if it loaded.
    pub fn parts(&self, id: &str) -> Option<Arc<GeoParts>> {
        self.parts
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(id)
            .cloned()
    }

    /// Payloads received and not yet applied.
    pub fn commands(&self) -> &CommandQueue {
        &self.commands
    }

    /// Client ticks counted since start (`client_tick_post`).
    pub fn tick(&self) -> u64 {
        self.tick.load(Ordering::Relaxed)
    }

    /// Bumped whenever the client leaves a level: per-entity animation state from before it is
    /// stale (entity ids are reused across levels).
    pub fn level_generation(&self) -> u64 {
        self.level.load(Ordering::Relaxed)
    }

    /// Load geometry and animation files outside a resource reload, as the two reload listeners
    /// do: `models` and `animations` are `(resource id, JSON)` pairs with the ids GeckoLib uses
    /// (`ns:entity/x`). Replaces every loaded model and animation file. For tests and tools.
    pub fn load<'a>(
        &self,
        models: impl IntoIterator<Item = (&'a str, &'a [u8])>,
        animations: impl IntoIterator<Item = (&'a str, &'a [u8])>,
    ) {
        let geo = geckolib_core::prepare_models(models.into_iter());
        self.publish_models(
            geo.into_iter()
                .map(|(id, geo)| {
                    let part = bake::bake_model_part(&geo);
                    (id, Arc::new(GeoParts { geo, part }))
                })
                .collect(),
        );
        self.cache
            .replace_animations(geckolib_core::prepare_animations(animations.into_iter()));
    }

    fn publish_models(&self, models: HashMap<String, Arc<GeoParts>>) {
        self.cache.replace_models(
            models
                .iter()
                .map(|(k, v)| (k.clone(), v.geo.clone()))
                .collect(),
        );
        *self.parts.write().unwrap_or_else(PoisonError::into_inner) = models;
    }
}

static RUNTIME: LazyLock<Runtime> = LazyLock::new(Runtime::default);

/// GeckoLib's client state.
pub fn runtime() -> &'static Runtime {
    &RUNTIME
}

/// The resource id a file in `dir` loads as: the converter's id with the `.geo`,
/// `.animation` or `.animations` name suffix removed, as GeckoLib's `GeckoLibResources` does
/// (`ns:entity/x.geo` from `assets/ns/geckolib/models/entity/x.geo.json` is `ns:entity/x`).
pub fn asset_id(id: &Identifier, suffixes: &[&str]) -> String {
    let path = id.path();
    let path = suffixes
        .iter()
        .find_map(|s| path.strip_suffix(s))
        .unwrap_or(path);
    format!("{}:{path}", id.namespace())
}

fn entries<'a>(cx: &'a ClientReloadContext, suffixes: &[&str]) -> Vec<(String, &'a [u8])> {
    cx.list()
        .filter_map(|id| Some((asset_id(id, suffixes), cx.read(id)?)))
        .collect()
}

struct ModelsListener;

impl ClientReloadListener for ModelsListener {
    fn prepare(
        &self,
        cx: &ClientReloadContext,
    ) -> Result<Box<dyn ReloadApply>, ReloadResourceError> {
        let files = entries(cx, &[".geo"]);
        let geo = geckolib_core::prepare_models(files.iter().map(|(k, v)| (k.as_str(), *v)));
        let parts: HashMap<String, Arc<GeoParts>> = geo
            .into_iter()
            .map(|(id, geo)| {
                let part = bake::bake_model_part(&geo);
                (id, Arc::new(GeoParts { geo, part }))
            })
            .collect();
        log::info!("geckolib: loaded {} models", parts.len());
        Ok(<dyn ReloadApply>::new(move || {
            runtime().publish_models(parts)
        }))
    }
}

struct AnimationsListener;

impl ClientReloadListener for AnimationsListener {
    fn prepare(
        &self,
        cx: &ClientReloadContext,
    ) -> Result<Box<dyn ReloadApply>, ReloadResourceError> {
        let files = entries(cx, &[".animations", ".animation"]);
        let anims = geckolib_core::prepare_animations(files.iter().map(|(k, v)| (k.as_str(), *v)));
        log::info!("geckolib: loaded {} animation files", anims.len());
        Ok(<dyn ReloadApply>::new(move || {
            runtime().cache.replace_animations(anims)
        }))
    }
}

/// The library's own hooks.
#[derive(Default)]
pub struct GeckoLibMod;

#[mod_api::horizon_mod]
impl Hooks for GeckoLibMod {
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        network::register_payloads(r);
    }

    fn component_types(&self, _context: &RegistrationContext, event: &mut ComponentTypesEvent<'_>) {
        if !event.types.iter().any(|t| t == STACK_ANIMATABLE_ID) {
            event.types.push(STACK_ANIMATABLE_ID.to_owned());
        }
    }

    fn add_client_reload_listeners(
        &self,
        _host: &dyn ClientHost,
        event: &mut AddClientReloadListenersEvent<'_>,
    ) {
        let listeners: [(&str, &str, Arc<dyn ClientReloadListener>); 2] = [
            ("geckolib:models", MODELS_DIR, Arc::new(ModelsListener)),
            (
                "geckolib:animations",
                ANIMATIONS_DIR,
                Arc::new(AnimationsListener),
            ),
        ];
        for (id, dir, listener) in listeners {
            let (Ok(id), Ok(converter)) = (Identifier::parse(id), FileToIdConverter::json(dir))
            else {
                log::error!("geckolib: bad listener {id} for {dir}");
                continue;
            };
            if let Err(e) = event.listeners.add_listener(id, converter, listener) {
                log::error!("geckolib: could not add reload listener for {dir}: {e:?}");
            }
        }
    }

    fn client_tick_post(&self, _host: &mut dyn ClientHost, _event: &mut ClientTickPostEvent) {
        RUNTIME.tick.fetch_add(1, Ordering::Relaxed);
    }

    fn client_level_unload(
        &self,
        _host: &mut dyn ClientHost,
        _event: &mut ClientLevelUnloadEvent<'_>,
    ) {
        RUNTIME.commands.clear();
        RUNTIME.level.fetch_add(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_ids_drop_the_geckolib_name_suffix() {
        let id = Identifier::parse("sift:entity/glimmer.geo").unwrap();
        assert_eq!(asset_id(&id, &[".geo"]), "sift:entity/glimmer");
        let id = Identifier::parse("sift:entity/glimmer.animation").unwrap();
        assert_eq!(
            asset_id(&id, &[".animations", ".animation"]),
            "sift:entity/glimmer"
        );
        let id = Identifier::parse("sift:entity/odd").unwrap();
        assert_eq!(asset_id(&id, &[".geo"]), "sift:entity/odd");
    }
}
