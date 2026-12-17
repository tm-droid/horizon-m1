//! One module per Sift GeckoLib renderer, converted from the 2.0.6 jar's client classes.

pub mod blub;
pub mod echo_golem;
pub mod monarch;
pub mod nester;
pub mod nuzzle;
pub mod pollinator;
pub mod projectiles;
pub mod scavenger;
pub mod seedling;
pub mod singer;
pub mod slabber;
pub mod stalker;

use crate::facts::{FrameFacts, index};
use geckolib::core::BoneSnapshot;
use geckolib::{
    AnimationTest, BoneSnapshots, Frame, GeoEntityHooks, GeoEntityRenderer, GeoRenderState,
    RawAnimation,
};
use std::sync::Arc;

/// The Sift's namespace.
pub const NS: &str = "the_sift";
/// `Mth.DEG_TO_RAD` as The Sift writes it (`0.017453292f`).
pub const DEG: f32 = 0.017_453_292;

/// What one entity type's renderer is: its type id and how to build it.
pub struct SiftRenderer {
    /// The entity type (`the_sift:x`).
    pub entity_type: &'static str,
    /// The Java renderer's `shadowRadius` (Horizon has no shadow API yet; kept for the engine).
    pub shadow: &'static str,
    /// Builds the renderer.
    pub build: fn() -> GeoEntityRenderer,
}

/// Every Sift entity type drawn by GeckoLib, in `TheSiftClient`'s registration order.
pub fn all() -> Vec<SiftRenderer> {
    vec![
        singer::renderer(),
        echo_golem::renderer(),
        blub::renderer(),
        seedling::renderer(),
        scavenger::renderer(),
        projectiles::scavenger(),
        monarch::renderer(),
        monarch::echo_renderer(),
        projectiles::monarch_summon(),
        projectiles::monarch_explosion(),
        stalker::renderer(),
        nuzzle::renderer(),
        slabber::renderer(),
        nester::renderer(),
        pollinator::renderer(),
        projectiles::pollinator(),
    ]
}

/// A sprite id from a Java texture path: `textures/entity/x/y.png` is `the_sift:entity/x/y`.
pub fn sprite(texture_path: &str) -> String {
    let path = texture_path
        .strip_prefix("textures/")
        .unwrap_or(texture_path)
        .strip_suffix(".png")
        .unwrap_or(texture_path);
    format!("{NS}:{path}")
}

/// A renderer with The Sift's resource ids: geometry and animations `the_sift:<asset>`
/// (`entity/x`), texture from a Java texture path, no head bone (no Sift model is a
/// `DefaultedEntityGeoModel`), the given hooks.
pub fn base(asset: &str, texture_path: &str, hooks: Arc<dyn GeoEntityHooks>) -> GeoEntityRenderer {
    let id = format!("{NS}:{asset}");
    GeoEntityRenderer::with_model(Arc::new(geckolib::DefaultedGeoModel::entity(&format!(
        "{NS}:{}",
        asset.strip_prefix("entity/").unwrap_or(asset)
    ))))
    .animations(&id)
    .texture(&sprite(texture_path))
    .head_bone(None)
    .hooks(hooks)
}

/// The frame's facts, attached by [`attach`].
pub fn facts_of(test: &AnimationTest<'_>) -> FrameFacts {
    test.animatable::<FrameFacts>().cloned().unwrap_or_default()
}

/// The frame's facts from a render state.
pub fn state_facts(state: &GeoRenderState) -> FrameFacts {
    state
        .animatable::<FrameFacts>()
        .cloned()
        .unwrap_or_default()
}

/// Read the store for `frame` and attach it to the render state.
pub fn attach(frame: &Frame, state: &mut GeoRenderState) {
    state.set_animatable(Arc::new(FrameFacts::read(frame)));
}

/// The extract every Sift hook shares.
pub struct Plain;

impl GeoEntityHooks for Plain {
    fn extract(&self, frame: &Frame, state: &mut GeoRenderState) {
        attach(frame, state);
    }
}

/// `RawAnimation.begin().thenLoop(name)`.
pub fn looped(name: &str) -> RawAnimation {
    RawAnimation::begin().then_loop(name)
}

/// `RawAnimation.begin().thenPlay(name)`.
pub fn play(name: &str) -> RawAnimation {
    RawAnimation::begin().then_play(name)
}

/// `RawAnimation.begin().thenPlayAndHold(name)`.
pub fn hold(name: &str) -> RawAnimation {
    RawAnimation::begin().then_play_and_hold(name)
}

/// `BoneSnapshots.ifPresent(name, f)`.
pub fn with_bone(bones: &mut BoneSnapshots, name: &str, f: impl FnOnce(&mut BoneSnapshot)) {
    if let Some(b) = bones.get_mut(name) {
        f(b);
    }
}

/// `Mth.wrapDegrees`.
pub fn wrap_degrees(d: f32) -> f32 {
    let mut f = d % 360.0;
    if f >= 180.0 {
        f -= 360.0;
    }
    if f < -180.0 {
        f += 360.0;
    }
    f
}

/// The vanilla quadruped leg swing the Slabber and Nuzzle copy:
/// `cos(walkPos * 0.6662) * 1.4 * min(walkSpeed, 1)`.
pub fn leg_stride(frame: &Frame) -> f32 {
    let l = frame.living.unwrap_or_default();
    (l.walk_animation_pos * 0.6662).cos() * 1.4 * l.walk_animation_speed.min(1.0)
}

/// Set the four quadruped legs (`FrontRight`, `BackLeft` forward; `FrontLeft`, `BackRight` back).
pub fn swing_legs(bones: &mut BoneSnapshots, stride: f32) {
    for (name, s) in [
        ("FrontRight", stride),
        ("BackLeft", stride),
        ("FrontLeft", -stride),
        ("BackRight", -stride),
    ] {
        with_bone(bones, name, |b| b.rotation.x = s);
    }
}

/// `AgeableMob.isBaby()`: synched `DATA_BABY_ID`, else the render state's flag.
pub fn is_baby(f: &FrameFacts) -> bool {
    f.facts.is_some() && f.bool(index::BABY) || f.living().is_baby
}

/// Invisible (`Entity.isInvisible`, shared flag 0x20).
pub fn is_invisible(f: &FrameFacts) -> bool {
    f.byte(index::SHARED_FLAGS) & 0x20 != 0
}

/// `Mob.isAggressive()` (mob flag 0x04).
pub fn is_aggressive(f: &FrameFacts) -> bool {
    f.byte(index::MOB_FLAGS) & 0x04 != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprites_from_java_paths() {
        assert_eq!(
            sprite("textures/entity/blub/tamed_blub.png"),
            "the_sift:entity/blub/tamed_blub"
        );
        assert_eq!(wrap_degrees(190.0), -170.0);
        assert_eq!(wrap_degrees(-190.0), 170.0);
    }
}
