//! Echo golem: `EchoGolemRenderer` / `EchoGolemModel` / `EchoGolemEntity` (an `AbstractGolem`),
//! with `EchoGolemSoulGlowLayer`.

use super::{
    DEG, SiftRenderer, attach, base, facts_of, is_invisible, looped, play, state_facts, with_bone,
};
use crate::facts::{FrameFacts, index};
use geckolib::{
    AnimationController, BakedGeoModel, BoneSnapshots, FULL_BRIGHT, Frame, GeoEntityHooks,
    GeoLayer, GeoRenderState, PlayState,
};
use std::sync::Arc;

/// `EchoGolemEntity.MissionState`, by ordinal (`DATA_MISSION_STATE`, INT, index 16).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mission {
    /// `SEARCH` (0).
    Search,
    /// `PICKUP` (1).
    Pickup,
    /// `CARRY` (2).
    Carry,
    /// `BOW` (3).
    Bow,
    /// `SIT` (4).
    Sit,
}

impl Mission {
    /// By ordinal; unknown values read as `SEARCH`.
    pub fn from_ordinal(i: i32) -> Self {
        match i {
            1 => Self::Pickup,
            2 => Self::Carry,
            3 => Self::Bow,
            4 => Self::Sit,
            _ => Self::Search,
        }
    }
}

/// `DATA_HAS_SOUL` (BOOLEAN, index 17).
pub fn has_soul(f: &FrameFacts) -> bool {
    f.bool(index::ECHO_GOLEM_HAS_SOUL)
}

/// `EchoGolemEntity.registerControllers`: `mission` (4 ticks) and `soul_visibility` (0).
pub fn controllers() -> Vec<AnimationController> {
    let (idle, walk, pickup) = (looped("idle"), looped("walk"), play("pickup"));
    let (carry_idle, carry_walk) = (looped("carry_idle"), looped("carry_walk"));
    let (bow, sit) = (play("bow"), looped("sit"));
    let mission = AnimationController::new("mission", 4, move |t| {
        let f = facts_of(t);
        let walking = f.h_dist_sqr > 0.0012;
        let anim = match Mission::from_ordinal(f.int(index::ECHO_GOLEM_MISSION_STATE)) {
            Mission::Search if walking => &walk,
            Mission::Search => &idle,
            Mission::Pickup => &pickup,
            Mission::Carry if walking => &carry_walk,
            Mission::Carry => &carry_idle,
            Mission::Bow => &bow,
            Mission::Sit => &sit,
        };
        t.set_and_continue(anim.clone())
    });
    let (visible, hidden) = (looped("soul_visible"), looped("soul_hidden"));
    let soul = AnimationController::new("soul_visibility", 0, move |t| {
        let f = facts_of(t);
        let anim = if has_soul(&f) { &visible } else { &hidden };
        t.set_and_continue(anim.clone());
        PlayState::Continue
    });
    vec![mission, soul]
}

struct Hooks;

impl GeoEntityHooks for Hooks {
    fn extract(&self, frame: &Frame, state: &mut GeoRenderState) {
        attach(frame, state);
    }

    /// `EchoGolemRenderer.adjustModelBonesForRender`: the head's pitch is dropped and its turn
    /// from the body, clamped to 55 degrees, added.
    fn adjust_bones(
        &self,
        frame: &Frame,
        _: &GeoRenderState,
        _: &BakedGeoModel,
        bones: &mut BoneSnapshots,
    ) {
        let yaw = super::wrap_degrees(frame.living.unwrap_or_default().y_rot).clamp(-55.0, 55.0);
        with_bone(bones, "head", |b| {
            b.rotation.x = 0.0;
            b.rotation.y += yaw * DEG;
        });
    }

    /// `EchoGolemSoulGlowLayer` (a `CustomBoneTextureGeoLayer` on `soul_block` with the golem's
    /// own texture) at light 15728880 while it has a soul and is visible.
    fn layers(&self, _: &Frame, state: &GeoRenderState, out: &mut Vec<GeoLayer>) {
        let f = state_facts(state);
        if has_soul(&f) && !is_invisible(&f) {
            out.push(GeoLayer::BoneTexture {
                bone: "soul_block".into(),
                texture: super::sprite("textures/entity/echo_golem/echo_golem.png"),
                light: Some(FULL_BRIGHT),
            });
        }
    }
}

/// The registration row.
pub fn renderer() -> SiftRenderer {
    SiftRenderer {
        entity_type: "the_sift:echo_golem",
        shadow: "0.72",
        build: || {
            base(
                "entity/echo_golem",
                "textures/entity/echo_golem/echo_golem.png",
                Arc::new(Hooks),
            )
            .controllers(controllers)
        },
    }
}
