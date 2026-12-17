//! Blub: `BlubRenderer` / `BlubModel` / `BlubEntity` (a `TamableAnimal`) in three visual
//! variants, each with its own geometry, animations and textures.

use super::{
    DEG, SiftRenderer, attach, base, facts_of, hold, looped, play, state_facts, with_bone,
};
use crate::facts::{FrameFacts, index};
use geckolib::{
    AnimationController, AnimationTest, BakedGeoModel, BoneSnapshots, Frame, GeoEntityHooks,
    GeoRenderState, PlayState, TIMELINE_FINISHED,
};
use std::sync::Arc;

/// `BlubVariant`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    /// `DEFAULT` (id 0).
    Default,
    /// `CARAPACE` (id 1).
    Carapace,
    /// `MEADOWS` (id 2).
    Meadows,
}

impl Variant {
    /// `BlubVariant.byId`: 1 and 2 are the two others, anything else the default.
    pub fn from_id(id: i32) -> Self {
        match id {
            1 => Self::Carapace,
            2 => Self::Meadows,
            _ => Self::Default,
        }
    }

    /// The suffix on the geometry and animation ids.
    pub fn suffix(self) -> &'static str {
        match self {
            Self::Default => "",
            Self::Carapace => "_carapace",
            Self::Meadows => "_meadows",
        }
    }
}

/// The blub named "mielon" (`getCustomName().getString().strip()`, any case).
pub fn is_mielon(f: &FrameFacts) -> bool {
    f.custom_name()
        .is_some_and(|n| n.trim().eq_ignore_ascii_case("mielon"))
}

/// `getVisualVariant`: the default for "mielon", else `DATA_VARIANT` (INT, index 22).
pub fn visual_variant(f: &FrameFacts) -> Variant {
    if is_mielon(f) {
        Variant::Default
    } else {
        Variant::from_id(f.int(index::BLUB_VARIANT))
    }
}

/// `isTame` (`TamableAnimal.DATA_FLAGS_ID` bit 0x04, index 18).
pub fn is_tame(f: &FrameFacts) -> bool {
    f.byte(index::TAMABLE_FLAGS) & 0x04 != 0
}

/// `BlubModel.getTextureResource`.
pub fn texture_path(f: &FrameFacts) -> &'static str {
    let tame = is_tame(f);
    if is_mielon(f) {
        return if tame {
            "textures/entity/blub/blub_mielon_tamed.png"
        } else {
            "textures/entity/blub/blub_mielon.png"
        };
    }
    match (visual_variant(f), tame) {
        (Variant::Carapace, true) => "textures/entity/blub/blub_carapace_tamed.png",
        (Variant::Carapace, false) => "textures/entity/blub/blub_carapace.png",
        (Variant::Meadows, true) => "textures/entity/blub/blub_meadows_tamed.png",
        (Variant::Meadows, false) => "textures/entity/blub/blub_meadows.png",
        (Variant::Default, true) => "textures/entity/blub/tamed_blub.png",
        (Variant::Default, false) => "textures/entity/blub/blub.png",
    }
}

/// `isInBlubTower`: riding a blub or carrying one.
pub fn in_blub_tower(f: &FrameFacts) -> bool {
    f.facts
        .as_ref()
        .is_some_and(|x| x.vehicle_is_blub || x.first_passenger_is_blub)
}

/// `isMovingForAnimation`: out of a tower and jumping, or on the ground with
/// `horizontalDistanceSqr > 0.001`.
pub fn moving_for_animation(f: &FrameFacts) -> bool {
    !in_blub_tower(f) && (f.jumping || (f.on_ground && f.h_dist_sqr > 0.001))
}

/// `hoppingAnimationSpeed`: `clamp(1 + sqrt(hDistSqr) * 0.5, 1, 1.2)`.
pub fn hopping_speed(f: &FrameFacts) -> f64 {
    (1.0 + f.h_dist() * 0.5).clamp(1.0, 1.2)
}

/// The shared opening of the `body` and `ears` predicates: while the triggered `happy`
/// animation runs, at speed 1, keep it; once it has finished, stop it and fall through.
fn happy_check(t: &mut AnimationTest<'_>) -> Option<PlayState> {
    if t.is_triggered_animation("happy") {
        t.set_animation_speed(1.0);
        if t.current_timeline_time() != TIMELINE_FINISHED {
            return Some(PlayState::Continue);
        }
        t.stop_triggered_animation();
    }
    None
}

/// `BlubEntity.registerControllers`: `body` (2 ticks), `ears` (1) and `antennae` (2).
pub fn controllers() -> Vec<AnimationController> {
    let sitting = hold("sitting");
    let hopping = looped("hopping");
    let body = AnimationController::new("body", 2, move |t| {
        if let Some(p) = happy_check(t) {
            return p;
        }
        let f = facts_of(t);
        if f.bool(index::BLUB_SITTING) {
            t.set_animation_speed(1.0);
            return t.set_and_continue(sitting.clone());
        }
        if moving_for_animation(&f) {
            t.set_animation_speed(hopping_speed(&f));
            return t.set_and_continue(hopping.clone());
        }
        t.set_animation_speed(1.0);
        t.reset_controller();
        PlayState::Stop
    })
    .triggerable_anim("happy", play("happy"))
    .receive_triggered_animations();

    let stack_support = looped("stack_support");
    let flapping = play("flapping");
    let hopping_ears = looped("hopping_ears");
    let variant_idle = looped("variant_idle");
    let ears = AnimationController::new("ears", 1, move |t| {
        if let Some(p) = happy_check(t) {
            return p;
        }
        let f = facts_of(t);
        let variant = visual_variant(&f);
        if f.facts.as_ref().is_some_and(|x| x.first_passenger_is_blub) {
            t.set_animation_speed(1.0);
            return t.set_and_continue(stack_support.clone());
        }
        if f.bool(index::BLUB_FLAPPING) && variant != Variant::Meadows {
            t.set_animation_speed(1.0);
            return t.set_and_continue(flapping.clone());
        }
        if !f.bool(index::BLUB_SITTING) && moving_for_animation(&f) {
            t.set_animation_speed(hopping_speed(&f));
            return t.set_and_continue(hopping_ears.clone());
        }
        if variant != Variant::Default {
            t.set_animation_speed(1.0);
            return t.set_and_continue(variant_idle.clone());
        }
        t.set_animation_speed(1.0);
        t.reset_controller();
        PlayState::Stop
    })
    .triggerable_anim("happy", play("happy_ears"))
    .receive_triggered_animations();

    let antennae_hopping = looped("antennae_hopping");
    let antennae_flapping = play("antennae_flapping");
    let antennae_idle = looped("antennae_idle");
    let antennae = AnimationController::new("antennae", 2, move |t| {
        let f = facts_of(t);
        if visual_variant(&f) == Variant::Default {
            t.reset_controller();
            return PlayState::Stop;
        }
        if !f.bool(index::BLUB_SITTING) && moving_for_animation(&f) {
            t.set_animation_speed(hopping_speed(&f));
            return t.set_and_continue(antennae_hopping.clone());
        }
        t.set_animation_speed(1.0);
        if f.bool(index::BLUB_FLAPPING) {
            t.set_and_continue(antennae_flapping.clone())
        } else {
            t.set_and_continue(antennae_idle.clone())
        }
    });
    vec![body, ears, antennae]
}

struct Hooks;

impl GeoEntityHooks for Hooks {
    fn extract(&self, frame: &Frame, state: &mut GeoRenderState) {
        attach(frame, state);
    }

    fn model(&self, _: &Frame, state: &GeoRenderState) -> Option<String> {
        let v = visual_variant(&state_facts(state));
        Some(format!("the_sift:entity/blub{}", v.suffix()))
    }

    fn animations(&self, frame: &Frame, state: &GeoRenderState) -> Option<String> {
        self.model(frame, state)
    }

    fn texture(&self, _: &Frame, state: &GeoRenderState) -> Option<String> {
        Some(super::sprite(texture_path(&state_facts(state))))
    }

    /// `BlubRenderer.adjustModelBonesForRender`: the ears (or the meadows tail) droop with lost
    /// health, except while carrying a blub.
    fn adjust_bones(
        &self,
        _: &Frame,
        state: &GeoRenderState,
        _: &BakedGeoModel,
        bones: &mut BoneSnapshots,
    ) {
        let f = state_facts(state);
        let hp = f.health_fraction();
        let carrying = f.facts.as_ref().is_some_and(|x| x.first_passenger_is_blub);
        match visual_variant(&f) {
            Variant::Carapace => {
                let factor = if carrying { 1.0 } else { 0.12 + 0.88 * hp };
                for ear in ["left_ear", "right_ear"] {
                    with_bone(bones, ear, |b| b.rotation *= factor);
                }
            }
            Variant::Meadows => {
                with_bone(bones, "tail", |b| {
                    b.rotation.x = b.rotation.x * (0.35 + 0.65 * hp) + (1.0 - hp) * 70.0 * DEG;
                    b.rotation.y *= 0.35 + 0.65 * hp;
                });
            }
            Variant::Default => {
                let droop = if carrying {
                    0.0
                } else {
                    (1.0 - hp) * 72.0 * DEG
                };
                for ear in ["left_ear", "right_ear"] {
                    with_bone(bones, ear, |b| b.rotation.x += droop);
                }
            }
        }
    }
}

/// The registration row.
pub fn renderer() -> SiftRenderer {
    SiftRenderer {
        entity_type: "the_sift:blub",
        shadow: "0.3325",
        build: || {
            base(
                "entity/blub",
                "textures/entity/blub/blub.png",
                Arc::new(Hooks),
            )
            .controllers(controllers)
        },
    }
}
