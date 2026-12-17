//! The three projectile renderers on `entity/pollinator_projectile`: `PollinatorProjectile`,
//! `ScavengerProjectile` and `MonarchProjectile(summon)`.

use super::{Plain, SiftRenderer, base, looped};
use geckolib::AnimationController;
use std::sync::Arc;

/// Every projectile's `registerControllers`: `spin`, 0 ticks, looping `spin`.
pub fn controllers() -> Vec<AnimationController> {
    let spin = looped("spin");
    vec![AnimationController::new("spin", 0, move |t| {
        t.set_and_continue(spin.clone())
    })]
}

fn projectile(texture: &str, scale: f32) -> geckolib::GeoEntityRenderer {
    base("entity/pollinator_projectile", texture, Arc::new(Plain))
        .scale(scale)
        .controllers(controllers)
}

/// `the_sift:pollinator_projectile` (Java: `entityTranslucent`).
pub fn pollinator() -> SiftRenderer {
    SiftRenderer {
        entity_type: "the_sift:pollinator_projectile",
        shadow: "0",
        build: || projectile("textures/entity/pollinator/pollinator_projectile.png", 1.0),
    }
}

/// `the_sift:scavenger_projectile` (Java: `entityTranslucent`).
pub fn scavenger() -> SiftRenderer {
    SiftRenderer {
        entity_type: "the_sift:scavenger_projectile",
        shadow: "0",
        build: || projectile("textures/entity/scavenger/scavenger_projectile.png", 1.0),
    }
}

/// `the_sift:monarch_summon_projectile` (`MonarchProjectileRenderer(true)`, scale 1.5, Java:
/// `entityTranslucentEmissive`).
pub fn monarch_summon() -> SiftRenderer {
    SiftRenderer {
        entity_type: "the_sift:monarch_summon_projectile",
        shadow: "0",
        build: || projectile("textures/entity/monarch/monarch_summon_projectile.png", 1.5),
    }
}

/// `the_sift:monarch_explosion_projectile` (`MonarchProjectileRenderer(false)`).
pub fn monarch_explosion() -> SiftRenderer {
    SiftRenderer {
        entity_type: "the_sift:monarch_explosion_projectile",
        shadow: "0",
        build: || {
            projectile(
                "textures/entity/monarch/monarch_explosion_projectile.png",
                1.5,
            )
        },
    }
}
