//! Nester: `NesterRenderer` / `NesterModel` / `NesterEntity` (a `Monster`).

use super::{DEG, SiftRenderer, attach, base, facts_of, hold, looped, state_facts, with_bone};
use crate::facts::{FrameFacts, index};
use geckolib::{
    AnimationController, BakedGeoModel, BoneSnapshots, DataTickets, Frame, GeoEntityHooks,
    GeoRenderState, PlayState,
};
use std::sync::Arc;

/// `DATA_ACTION` (INT, index 16).
pub fn action(f: &FrameFacts) -> i32 {
    f.int(index::NESTER_ACTION)
}

/// `NesterEntity.registerControllers`: `body` (3 ticks) and `ram` (0).
pub fn controllers() -> Vec<AnimationController> {
    let (warning, walk, idle) = (hold("warning"), looped("walk"), looped("idle"));
    let body = AnimationController::new("body", 3, move |t| {
        let f = facts_of(t);
        t.set_animation_speed(1.0);
        if action(&f) == 1 {
            return t.set_and_continue(warning.clone());
        }
        if f.h_dist_sqr > 0.001 {
            t.set_animation_speed((1.0 + 3.0 * f.h_dist()).clamp(1.0, 1.8));
            return t.set_and_continue(walk.clone());
        }
        t.set_and_continue(idle.clone())
    });
    let ram_anim = hold("ram");
    let ram = AnimationController::new("ram", 0, move |t| {
        let f = facts_of(t);
        if action(&f) == 2 {
            t.set_animation_speed(1.0);
            return t.set_and_continue(ram_anim.clone());
        }
        t.reset_controller();
        PlayState::Stop
    });
    vec![body, ram]
}

struct Hooks;

impl GeoEntityHooks for Hooks {
    fn extract(&self, frame: &Frame, state: &mut GeoRenderState) {
        attach(frame, state);
    }

    /// `NesterRenderer.adjustModelBonesForRender`: `LowerHead` follows the look; during an
    /// action (`isPerformingAction`: action != 0) the pitch is dropped and the yaw clamped to 15.
    /// `HEAD_YAW` is `-wrapDegrees(headYaw - bodyYaw)`.
    fn adjust_bones(
        &self,
        frame: &Frame,
        state: &GeoRenderState,
        _: &BakedGeoModel,
        bones: &mut BoneSnapshots,
    ) {
        let acting = action(&state_facts(state)) != 0;
        let head_yaw = -super::wrap_degrees(frame.living.unwrap_or_default().y_rot);
        let pitch = if acting {
            0.0
        } else {
            state
                .get_data(DataTickets::ENTITY_PITCH)
                .copied()
                .unwrap_or(0.0)
        };
        let yaw = if acting {
            head_yaw.clamp(-15.0, 15.0)
        } else {
            head_yaw
        };
        with_bone(bones, "LowerHead", |b| {
            b.rotation.x -= pitch * DEG;
            b.rotation.y += yaw * DEG;
        });
    }
}

/// The registration row.
pub fn renderer() -> SiftRenderer {
    SiftRenderer {
        entity_type: "the_sift:nester",
        shadow: "0.475",
        build: || {
            base(
                "entity/nester",
                "textures/entity/nester/nester.png",
                Arc::new(Hooks),
            )
            .scale(2.0)
            .controllers(controllers)
        },
    }
}
