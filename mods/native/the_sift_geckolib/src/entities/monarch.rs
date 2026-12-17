//! Monarch and its echo: `MonarchRenderer(echo)` / `MonarchModel` / `MonarchEntity` (a
//! `Monster`).

use super::{DEG, SiftRenderer, attach, base, facts_of, hold, looped, play, with_bone};
use crate::facts::{FrameFacts, index};
use geckolib::{
    AnimationController, BakedGeoModel, BoneSnapshots, DataTickets, FULL_BRIGHT, Frame,
    GeoEntityHooks, GeoLayer, GeoRenderState, PlayState,
};
use std::sync::Arc;

/// `ACTION` (INT, index 16).
pub fn action(f: &FrameFacts) -> i32 {
    f.int(index::MONARCH_ACTION)
}

/// `isFlying`: not perching (action 4) and not landed during action 10.
pub fn is_flying(f: &FrameFacts) -> bool {
    let a = action(f);
    !(a == 4 || (a == 10 && f.on_ground))
}

/// `MonarchEntity.registerControllers`: `movement` (3 ticks), `combat` and `guard` (0,
/// triggered only).
pub fn controllers() -> Vec<AnimationController> {
    let (split, emerge) = (play("split"), play("emerge"));
    let (dive_windup, dive) = (hold("dive_windup"), hold("dive"));
    let (fly, dash, run, idle) = (looped("fly"), looped("dash"), looped("run"), looped("idle"));
    let movement = AnimationController::new("movement", 3, move |t| {
        let f = facts_of(t);
        let anim = match action(&f) {
            12 => &split,
            13 => &emerge,
            2 => &dive_windup,
            3 => &dive,
            _ if is_flying(&f) => &fly,
            _ if f.bool(index::MONARCH_DASHING) => &dash,
            _ if f.h_dist_sqr > 0.002 => &run,
            _ => &idle,
        };
        t.set_and_continue(anim.clone())
    });
    let combat = AnimationController::new("combat", 0, |_| PlayState::Stop)
        .triggerable_anim("claw", play("claw"))
        .triggerable_anim("shoot", play("shoot"))
        .triggerable_anim("split", play("split"));
    let guard = AnimationController::new("guard", 0, |_| PlayState::Stop)
        .triggerable_anim("wing_guard", play("wing_guard"));
    vec![movement, combat, guard]
}

struct Hooks {
    echo: bool,
}

impl GeoEntityHooks for Hooks {
    fn extract(&self, frame: &Frame, state: &mut GeoRenderState) {
        attach(frame, state);
    }

    /// `MonarchRenderer.adjustModelBonesForRender`: the head follows the look, pitch clamped to
    /// 35 and yaw to 50 degrees (GeckoLib's `ENTITY_PITCH` / `ENTITY_YAW` tickets).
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
            b.rotation.x -= pitch.clamp(-35.0, 35.0) * DEG;
            b.rotation.y += yaw.clamp(-50.0, 50.0) * DEG;
        });
    }

    /// The echo's `AutoGlowingGeoLayer` with `monarch_echo_emissive.png`.
    fn layers(&self, _: &Frame, _: &GeoRenderState, out: &mut Vec<GeoLayer>) {
        if self.echo {
            out.push(GeoLayer::Texture {
                texture: super::sprite("textures/entity/monarch/monarch_echo_emissive.png"),
                tint: 0xFF_FFFF,
                light: Some(FULL_BRIGHT),
            });
        }
    }
}

/// `the_sift:monarch`.
pub fn renderer() -> SiftRenderer {
    SiftRenderer {
        entity_type: "the_sift:monarch",
        shadow: "0.85",
        build: || {
            base(
                "entity/monarch",
                "textures/entity/monarch/monarch.png",
                Arc::new(Hooks { echo: false }),
            )
            .scale(2.0)
            .controllers(controllers)
        },
    }
}

/// `the_sift:monarch_echo`: the same model, translucent in Java (`entityTranslucent`), with
/// the echo texture and its emissive layer.
pub fn echo_renderer() -> SiftRenderer {
    SiftRenderer {
        entity_type: "the_sift:monarch_echo",
        shadow: "0.85",
        build: || {
            base(
                "entity/monarch",
                "textures/entity/monarch/monarch_echo.png",
                Arc::new(Hooks { echo: true }),
            )
            .scale(2.0)
            .controllers(controllers)
        },
    }
}
