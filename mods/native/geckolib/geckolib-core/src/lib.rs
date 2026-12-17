//! Engine-independent core of GeckoLib 5 (port of GeckoLib 26.3, MIT).
//!
//! Loading of `.geo.json` / `.animation.json`, Molang, keyframe sampling with every GeckoLib
//! easing, animation controllers, the per-frame animation processor and the model/animation
//! caches. Depends only on `serde`, `serde_json`, `glam` and `log`; the Horizon adapter lives in
//! the `geckolib-horizon` crate.

pub mod animatable;
pub mod animation;
pub mod cache;
pub mod jmath;
pub mod loading;
pub mod math;
pub mod model;
pub mod net;

pub use animatable::{
    AnimatableInstanceCache, AnimatableManager, DataTicket, DataTickets, DefaultAnimations,
    GeoAnimatable, GeoRenderState, STACK_ANIMATABLE_ID, next_stack_animatable_id,
};
pub use animation::{
    AnimationController, AnimationPoint, AnimationProcessor, AnimationTest, AnimationTimeline,
    BoneSnapshot, BoneSnapshots, ControllerOp, ControllerState, EasingType, LoopType, PlayState,
    RawAnimation, Stage, TIMELINE_FINISHED,
};
pub use cache::GeckoLibCache;
pub use cache::animation::{
    Animation, BakedAnimations, BoneAnimation, CustomInstructionKeyframeData, Keyframe,
    KeyframeMarkers, KeyframeStack, ParticleKeyframeData, SoundKeyframeData,
};
pub use cache::model::{
    BakedGeoModel, FaceDirection, GeoBone, GeoCube, GeoLocator, GeoQuad, GeoVertex, ModelProperties,
};
pub use loading::{
    AnimationLoadError, GeometryLoadError, parse_animations_json, parse_geometry_json,
};
pub use math::{MathParser, MathValue, MolangContext, MolangError};
pub use model::{DefaultedGeoModel, GeoModel};

use std::collections::HashMap;
use std::sync::Arc;

/// Prepare baked models from `(id, bytes)` pack entries, logging and skipping invalid files
/// (matching vanilla `SimpleJsonResourceReloadListener`).
pub fn prepare_models<'a>(
    entries: impl Iterator<Item = (&'a str, &'a [u8])>,
) -> HashMap<String, Arc<BakedGeoModel>> {
    let mut loaded = HashMap::new();
    for (id, bytes) in entries {
        let Ok(text) = std::str::from_utf8(bytes) else {
            log::warn!("geckolib: skipping non-UTF-8 geometry file '{id}'");
            continue;
        };
        match parse_geometry_json(text) {
            Ok(model) => {
                loaded.insert(id.to_owned(), Arc::new(model));
            }
            Err(err) => log::warn!("geckolib: skipping invalid geometry '{id}': {err}"),
        }
    }
    loaded
}

/// Prepare baked animations from `(id, bytes)` pack entries, logging and skipping invalid files.
pub fn prepare_animations<'a>(
    entries: impl Iterator<Item = (&'a str, &'a [u8])>,
) -> HashMap<String, Arc<BakedAnimations>> {
    let mut loaded = HashMap::new();
    for (id, bytes) in entries {
        let Ok(text) = std::str::from_utf8(bytes) else {
            log::warn!("geckolib: skipping non-UTF-8 animation file '{id}'");
            continue;
        };
        match parse_animations_json(text) {
            Ok(anims) => {
                loaded.insert(id.to_owned(), Arc::new(anims));
            }
            Err(err) => log::warn!("geckolib: skipping invalid animation '{id}': {err}"),
        }
    }
    loaded
}
