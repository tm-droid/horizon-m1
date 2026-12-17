//! The table entry point: attach a GeckoLib model, its animations and its texture to an entity
//! type with one row, no code.
//!
//! ```ignore
//! const TABLE: &[geckolib::SimpleGeoEntity] = &[
//!     geckolib::SimpleGeoEntity::new("sift:glimmer", "sift:glimmer").glowmask(),
//!     geckolib::SimpleGeoEntity::new("sift:mossback", "sift:mossback").death(None),
//! ];
//!
//! fn register_entity_renderers(&self, _: &RegistrationContext, e: &mut RegisterEntityRenderersEvent<'_>) {
//!     geckolib::register_simple(e.renderers, TABLE);
//! }
//! ```

use crate::renderer::{GeoEntityRenderer, controllers};
use geckolib_core::{DefaultedGeoModel, GeoModel};
use mod_api::EntityRenderers;
use std::sync::Arc;

/// One row: which entity type draws with which GeckoLib assets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SimpleGeoEntity {
    /// The entity type (`ns:x`).
    pub entity_type: &'static str,
    /// The model's asset id (`ns:x`), defaulted as GeckoLib's `DefaultedEntityGeoModel`:
    /// geometry `assets/ns/geckolib/models/entity/x.geo.json`.
    pub model: &'static str,
    /// Texture sprite (`ns:entity/x`, `assets/ns/textures/entity/x.png`); `None` for
    /// `ns:entity/<model path>`.
    pub texture: Option<&'static str>,
    /// Animation file id (`ns:entity/x`); `None` for `ns:entity/<model path>`.
    pub animations: Option<&'static str>,
    /// Looped while standing; `None` to hold the rest pose.
    pub idle: Option<&'static str>,
    /// Looped while moving.
    pub walk: Option<&'static str>,
    /// Played and held while dead or dying.
    pub death: Option<&'static str>,
    /// Bone turned by the look angles.
    pub head_bone: Option<&'static str>,
    /// Draw `<texture>_glowmask` full bright too.
    pub glowmask: bool,
    /// Ticks to blend between idle, walk and death.
    pub transition_ticks: i32,
    /// Model scale.
    pub scale: f32,
}

impl SimpleGeoEntity {
    /// A row with GeckoLib's defaults: `misc.idle`, `move.walk`, `misc.die`, head bone `head`,
    /// no glowmask, no blending, scale 1.
    pub const fn new(entity_type: &'static str, model: &'static str) -> Self {
        Self {
            entity_type,
            model,
            texture: None,
            animations: None,
            idle: Some("misc.idle"),
            walk: Some("move.walk"),
            death: Some("misc.die"),
            head_bone: Some("head"),
            glowmask: false,
            transition_ticks: 0,
            scale: 1.0,
        }
    }

    /// Use texture sprite `sprite` (`ns:entity/x`).
    pub const fn texture(mut self, sprite: &'static str) -> Self {
        self.texture = Some(sprite);
        self
    }

    /// Use animation file `id` (`ns:entity/x`).
    pub const fn animations(mut self, id: &'static str) -> Self {
        self.animations = Some(id);
        self
    }

    /// Idle animation name.
    pub const fn idle(mut self, name: Option<&'static str>) -> Self {
        self.idle = name;
        self
    }

    /// Walk animation name.
    pub const fn walk(mut self, name: Option<&'static str>) -> Self {
        self.walk = name;
        self
    }

    /// Death animation name.
    pub const fn death(mut self, name: Option<&'static str>) -> Self {
        self.death = name;
        self
    }

    /// Head bone name.
    pub const fn head_bone(mut self, bone: Option<&'static str>) -> Self {
        self.head_bone = bone;
        self
    }

    /// Draw the glowmask layer.
    pub const fn glowmask(mut self) -> Self {
        self.glowmask = true;
        self
    }

    /// Blend between states over `ticks`.
    pub const fn transition_ticks(mut self, ticks: i32) -> Self {
        self.transition_ticks = ticks;
        self
    }

    /// Scale the model.
    pub const fn scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    /// The renderer this row describes.
    pub fn renderer(&self) -> GeoEntityRenderer {
        let model = DefaultedGeoModel::entity(self.model);
        let default_animations = model.animation_resource();
        let default_texture = model.texture_resource();
        let (idle, walk, death, ticks) = (
            self.idle.map(str::to_owned),
            self.walk.map(str::to_owned),
            self.death.map(str::to_owned),
            self.transition_ticks,
        );
        GeoEntityRenderer::with_model(Arc::new(model))
            .texture(self.texture.unwrap_or(&default_texture))
            .animations(self.animations.unwrap_or(&default_animations))
            .head_bone(self.head_bone)
            .glowmask(self.glowmask)
            .scale(self.scale)
            .controllers(move || {
                vec![controllers::base(
                    idle.clone(),
                    walk.clone(),
                    death.clone(),
                    ticks,
                )]
            })
    }
}

/// Register a renderer for every row of `table` (call from `register_entity_renderers`).
pub fn register_simple(renderers: &mut dyn EntityRenderers, table: &[SimpleGeoEntity]) {
    for row in table {
        renderers.register(row.entity_type.to_owned(), Arc::new(row.renderer()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::EntityRenderer;
    use std::collections::BTreeMap;

    #[derive(Default)]
    struct Collect(BTreeMap<String, Arc<dyn EntityRenderer>>);
    impl EntityRenderers for Collect {
        fn register(&mut self, entity_type: String, renderer: Arc<dyn EntityRenderer>) {
            self.0.insert(entity_type, renderer);
        }
    }

    const TABLE: &[SimpleGeoEntity] = &[
        SimpleGeoEntity::new("sift:glimmer", "sift:glimmer").glowmask(),
        SimpleGeoEntity::new("sift:mossback", "sift:mossback")
            .texture("sift:entity/mossback_old")
            .death(None),
    ];

    #[test]
    fn table_registers_one_renderer_per_row() {
        let mut c = Collect::default();
        register_simple(&mut c, TABLE);
        assert_eq!(
            c.0.keys().collect::<Vec<_>>(),
            ["sift:glimmer", "sift:mossback"]
        );
        assert_eq!(TABLE[1].death, None);
        assert_eq!(TABLE[0].idle, Some("misc.idle"));
    }
}
