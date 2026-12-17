//! Scavenger: `ScavengerRenderer` / `ScavengerModel` / `ScavengerEntity` (a `Monster`).

use super::{Plain, SiftRenderer, base, facts_of, looped, play};
use geckolib::{AnimationController, PlayState};
use std::sync::Arc;

/// `ScavengerEntity.registerControllers`: `movement` (4 ticks) and `combat` (0, triggered only).
pub fn controllers() -> Vec<AnimationController> {
    let (mv, idle) = (looped("move"), looped("idle"));
    let movement = AnimationController::new("movement", 4, move |t| {
        let f = facts_of(t);
        t.set_and_continue(if f.h_dist_sqr > 0.001 {
            mv.clone()
        } else {
            idle.clone()
        })
    });
    let combat = AnimationController::new("combat", 0, |_| PlayState::Stop)
        .triggerable_anim("shoot", play("shoot"));
    vec![movement, combat]
}

/// The registration row.
pub fn renderer() -> SiftRenderer {
    SiftRenderer {
        entity_type: "the_sift:scavenger",
        shadow: "0.8",
        build: || {
            base(
                "entity/scavenger",
                "textures/entity/scavenger/scavenger.png",
                Arc::new(Plain),
            )
            .scale(2.0)
            .controllers(controllers)
        },
    }
}
