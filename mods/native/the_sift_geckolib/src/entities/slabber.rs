//! Slabber: `SlabberRenderer` / `SlabberModel` / `SlabberEntity` (an `Animal`).

use super::{
    SiftRenderer, attach, base, facts_of, is_baby, leg_stride, looped, state_facts, swing_legs,
    with_bone,
};
use crate::facts::index;
use geckolib::{
    AnimationController, BakedGeoModel, BoneSnapshots, Frame, GeoEntityHooks, GeoRenderState,
};
use glam::Vec3;
use std::sync::Arc;

/// `DATA_LICKING` (BOOLEAN, index 18).
pub fn licking(f: &crate::facts::FrameFacts) -> bool {
    f.bool(index::SLABBER_LICKING)
}

struct Hooks;

impl GeoEntityHooks for Hooks {
    fn extract(&self, frame: &Frame, state: &mut GeoRenderState) {
        attach(frame, state);
    }

    /// `SlabberRenderer.adjustModelBonesForRender`: unless licking, the vanilla quadruped leg
    /// swing replaces the legs' x rotation; a baby's `bb_main` is scaled by half.
    fn adjust_bones(
        &self,
        frame: &Frame,
        state: &GeoRenderState,
        _: &BakedGeoModel,
        bones: &mut BoneSnapshots,
    ) {
        let f = state_facts(state);
        if !licking(&f) {
            swing_legs(bones, leg_stride(frame));
        }
        if is_baby(&f) {
            with_bone(bones, "bb_main", |b| b.scale = Vec3::splat(0.5));
        }
    }
}

/// `SlabberEntity.registerControllers`: `movement`, 5 ticks.
pub fn controllers() -> Vec<AnimationController> {
    let lick = looped("lick");
    let walk = looped("walk");
    let idle = looped("idle");
    vec![AnimationController::new("movement", 5, move |t| {
        let f = facts_of(t);
        t.set_animation_speed(1.0);
        if licking(&f) {
            t.set_and_continue(lick.clone())
        } else if t.is_moving() {
            t.set_and_continue(walk.clone())
        } else {
            t.set_and_continue(idle.clone())
        }
    })]
}

/// The registration row.
pub fn renderer() -> SiftRenderer {
    SiftRenderer {
        entity_type: "the_sift:slabber",
        shadow: "0.95 * bbWidth / 1.5",
        build: || {
            base(
                "entity/slabber",
                "textures/entity/slabber/slabber.png",
                Arc::new(Hooks),
            )
            .controllers(controllers)
        },
    }
}
