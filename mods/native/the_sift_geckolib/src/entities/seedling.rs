//! Seedling: `SeedlingRenderer` / `SeedlingModel` / `SeedlingEntity` (a `Monster`).

use super::{Plain, SiftRenderer, base, facts_of, looped, play};
use geckolib::{AnimationController, PlayState, TIMELINE_FINISHED};
use std::sync::Arc;

/// `SeedlingEntity.registerControllers`: `attack_controller` (3 ticks), whose triggerable
/// `bite` plays `attack`.
pub fn controllers() -> Vec<AnimationController> {
    let running = looped("running");
    let c = AnimationController::new("attack_controller", 3, move |t| {
        if t.is_triggered_animation("bite") {
            t.set_animation_speed(1.0);
            if t.current_timeline_time() != TIMELINE_FINISHED {
                return PlayState::Continue;
            }
            t.stop_triggered_animation();
        }
        let f = facts_of(t);
        if f.h_dist_sqr > 0.001 {
            t.set_animation_speed(2.5);
            return t.set_and_continue(running.clone());
        }
        t.set_animation_speed(1.0);
        t.reset_controller();
        PlayState::Stop
    })
    .triggerable_anim("bite", play("attack"))
    .receive_triggered_animations();
    vec![c]
}

/// The registration row.
pub fn renderer() -> SiftRenderer {
    SiftRenderer {
        entity_type: "the_sift:seedling",
        shadow: "0.336",
        build: || {
            base(
                "entity/seedling",
                "textures/entity/seedling/seedling.png",
                Arc::new(Plain),
            )
            .scale(0.8)
            .controllers(controllers)
        },
    }
}
