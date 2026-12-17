//! Pollinator: `PollinatorRenderer` / `PollinatorModel` / `PollinatorEntity` (a `Monster`).

use super::{DEG, Plain, SiftRenderer, base, facts_of, hold, looped, with_bone};
use crate::facts::index;
use geckolib::{
    AnimationController, BakedGeoModel, BoneSnapshots, DataTickets, Frame, GeoEntityHooks,
    GeoRenderState,
};
use std::sync::Arc;

/// `PollinatorEntity.registerControllers`: `body` and `mouth` (3 ticks each).
pub fn controllers() -> Vec<AnimationController> {
    let (walk, idle) = (looped("walk"), looped("idle"));
    let body = AnimationController::new("body", 3, move |t| {
        let f = facts_of(t);
        if f.h_dist_sqr > 0.001 {
            t.set_animation_speed((1.0 + 3.0 * f.h_dist()).clamp(1.0, 1.6));
            t.set_and_continue(walk.clone())
        } else {
            t.set_animation_speed(1.0);
            t.set_and_continue(idle.clone())
        }
    });
    let (spit, comb_walk, comb_idle) = (hold("spit"), looped("comb_walk"), looped("comb_idle"));
    let mouth = AnimationController::new("mouth", 3, move |t| {
        let f = facts_of(t);
        if f.bool(index::POLLINATOR_SPITTING) {
            t.set_transition_ticks(0);
            t.set_animation_speed(1.0);
            return t.set_and_continue(spit.clone());
        }
        t.set_transition_ticks(3);
        let moving = f.h_dist_sqr > 0.001;
        t.set_animation_speed(if moving { 1.0 + 3.0 * f.h_dist() } else { 1.0 });
        t.set_and_continue(if moving {
            comb_walk.clone()
        } else {
            comb_idle.clone()
        })
    });
    vec![body, mouth]
}

struct Hooks;

impl GeoEntityHooks for Hooks {
    fn extract(&self, frame: &Frame, state: &mut GeoRenderState) {
        Plain.extract(frame, state);
    }

    /// `PollinatorRenderer.adjustModelBonesForRender`: `Body` pitches with the look, clamped to
    /// 10 degrees.
    fn adjust_bones(
        &self,
        _: &Frame,
        state: &GeoRenderState,
        _: &BakedGeoModel,
        bones: &mut BoneSnapshots,
    ) {
        let pitch = state
            .get_data(DataTickets::ENTITY_PITCH)
            .copied()
            .unwrap_or(0.0);
        with_bone(bones, "Body", |b| {
            b.rotation.x -= pitch.clamp(-10.0, 10.0) * DEG
        });
    }
}

/// The registration row.
pub fn renderer() -> SiftRenderer {
    SiftRenderer {
        entity_type: "the_sift:pollinator",
        shadow: "0.3375",
        build: || {
            base(
                "entity/pollinator",
                "textures/entity/pollinator/pollinator.png",
                Arc::new(Hooks),
            )
            .controllers(controllers)
        },
    }
}
