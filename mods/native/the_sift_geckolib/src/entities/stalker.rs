//! Stalker: `StalkerRenderer` / `StalkerModel` / `StalkerEntity` (a `Monster`).

use super::{DEG, Plain, SiftRenderer, base, facts_of, is_aggressive, looped, play, with_bone};
use crate::facts::index;
use geckolib::{
    AnimationController, BakedGeoModel, BoneSnapshots, DataTickets, Frame, GeoEntityHooks,
    GeoRenderState, PlayState,
};
use std::sync::Arc;

/// `StalkerEntity.registerControllers`: `movement` (3 ticks) and `combat` (0, triggered only).
pub fn controllers() -> Vec<AnimationController> {
    let (dash, run, walk, idle) = (
        looped("dash"),
        looped("run"),
        looped("walk"),
        looped("idle"),
    );
    let movement = AnimationController::new("movement", 3, move |t| {
        let f = facts_of(t);
        let anim = if f.bool(index::STALKER_DASHING) {
            &dash
        } else if t.is_moving() {
            if is_aggressive(&f) { &run } else { &walk }
        } else {
            &idle
        };
        t.set_and_continue(anim.clone())
    });
    let combat = AnimationController::new("combat", 0, |_| PlayState::Stop)
        .triggerable_anim("attack", play("attack"));
    vec![movement, combat]
}

struct Hooks;

impl GeoEntityHooks for Hooks {
    fn extract(&self, frame: &Frame, state: &mut GeoRenderState) {
        Plain.extract(frame, state);
    }

    /// `StalkerRenderer.adjustModelBonesForRender`: `Head` follows the look, pitch clamped to
    /// 25 and yaw to 40 degrees.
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
        let yaw = state
            .get_data(DataTickets::ENTITY_YAW)
            .copied()
            .unwrap_or(0.0);
        with_bone(bones, "Head", |b| {
            b.rotation.x -= pitch.clamp(-25.0, 25.0) * DEG;
            b.rotation.y += yaw.clamp(-40.0, 40.0) * DEG;
        });
    }
}

/// The registration row.
pub fn renderer() -> SiftRenderer {
    SiftRenderer {
        entity_type: "the_sift:stalker",
        shadow: "0.8",
        build: || {
            base(
                "entity/stalker",
                "textures/entity/stalker/stalker.png",
                Arc::new(Hooks),
            )
            .scale(2.0)
            .controllers(controllers)
        },
    }
}
