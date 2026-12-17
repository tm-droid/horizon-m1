//! `GeoEntityRenderer`: an entity type drawn from a GeckoLib model, as GeckoLib's own renderer
//! draws it.
//!
//! Each frame, for each entity: apply the payloads waiting for it, run its controllers at its
//! age, pose the model's part tree from the bone snapshots (plus the look angles on the head
//! bone), then turn the pose stack as `GeoEntityRenderer.applyRotations` does (Y by
//! `180 - bodyRot`, the death roll about Z, the entity's scale) and draw the tree with the
//! texture, and again full-bright with the `_glowmask` texture when that layer is on.

use crate::bake::{
    BoneTurn, PartTransform, bone_part_mut, for_each_bone_part, pose_model_part, transforms_to_bone,
};
use crate::network::apply_action;
use crate::{GeoParts, runtime};
use geckolib_core::{
    AnimatableManager, AnimationController, AnimationProcessor, BakedGeoModel, BoneSnapshots,
    DataTickets, DefaultAnimations, DefaultedGeoModel, GeoModel, GeoRenderState,
};
use mod_api::{BlockEntityDrawContext, BlockKey, EntityRenderState, EntityRenderer, ModelPart};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// Builds a fresh set of controllers for one animatable instance (GeckoLib's
/// `registerControllers`).
pub type ControllerFactory = Arc<dyn Fn() -> Vec<AnimationController> + Send + Sync>;

/// Light that draws full bright: sky and block light 15 (`LightTexture.FULL_BRIGHT`).
pub const FULL_BRIGHT: u32 = 0xF0F0;
/// Tint for a hurt or dying entity. GeckoLib uses vanilla's red overlay texture, which the draw
/// context does not offer; a red tint stands in for it.
pub const HURT_TINT: u32 = 0xFF8080;
/// `walkAnimationSpeed` from which the entity counts as moving (GeckoLib 5.5.7's
/// `walkAnimation.speed() >= 0.015`).
pub const MOVING_THRESHOLD: f32 = 0.015;
/// GeckoLib 5.5.7's `AutoGlowingGeoLayer` light (`15728640`: sky light 15, block light 0) in the
/// draw context's packing. The emissive pipeline it draws with ignores the light map, which the
/// draw context cannot do, so the glowmask pass keeps [`FULL_BRIGHT`]; this is for layers that
/// want GeckoLib's exact value.
pub const SKY_ONLY_BRIGHT: u32 = 0x00F0;

/// Per-entity behaviour a renderer can add to GeckoLib's defaults: what a Java `GeoModel` /
/// `GeoEntityRenderer` subclass overrides. Every method has a do-nothing default.
pub trait GeoEntityHooks: Send + Sync {
    /// `addRenderData` / `extractRenderState`: put this entity's data in the frame's state
    /// (data tickets, or [`GeoRenderState::set_animatable`]) before the controllers run.
    fn extract(&self, frame: &Frame, state: &mut GeoRenderState) {
        let _ = (frame, state);
    }
    /// `getModelResource`, per frame: a geometry id (`ns:entity/x`), or `None` for the default.
    fn model(&self, frame: &Frame, state: &GeoRenderState) -> Option<String> {
        let _ = (frame, state);
        None
    }
    /// `getAnimationResource`, per frame.
    fn animations(&self, frame: &Frame, state: &GeoRenderState) -> Option<String> {
        let _ = (frame, state);
        None
    }
    /// `getTextureResource`, per frame: a sprite id (`ns:entity/x`).
    fn texture(&self, frame: &Frame, state: &GeoRenderState) -> Option<String> {
        let _ = (frame, state);
        None
    }
    /// `adjustModelBonesForRender`: change the animated bone snapshots before the model is
    /// posed (rotations in radians, added to each bone's rest rotation).
    fn adjust_bones(
        &self,
        frame: &Frame,
        state: &GeoRenderState,
        model: &BakedGeoModel,
        bones: &mut BoneSnapshots,
    ) {
        let _ = (frame, state, model, bones);
    }
    /// The render layers to draw after the model this frame.
    fn layers(&self, frame: &Frame, state: &GeoRenderState, out: &mut Vec<GeoLayer>) {
        let _ = (frame, state, out);
    }
    /// Whether to draw the model itself (the layers still draw). False for an invisible entity.
    fn draw_model(&self, frame: &Frame, state: &GeoRenderState) -> bool {
        let _ = (frame, state);
        true
    }
}

/// One GeckoLib render layer, drawn after the model under the same pose.
#[derive(Clone, Debug, PartialEq)]
pub enum GeoLayer {
    /// The whole model again with another texture and tint (`TextureLayerGeoLayer`,
    /// `AutoGlowingGeoLayer` with an explicit texture). `light` replaces the entity's light.
    Texture {
        /// Sprite id.
        texture: String,
        /// 0xRRGGBB.
        tint: u32,
        /// Light for this pass, `None` for the entity's.
        light: Option<u32>,
    },
    /// `CustomBoneTextureGeoLayer`: bone `bone` is left out of the model pass and its own cubes
    /// (not its children's) are drawn with `texture`.
    BoneTexture {
        /// Bone name.
        bone: String,
        /// Sprite id.
        texture: String,
        /// Light for this pass, `None` for the entity's.
        light: Option<u32>,
    },
    /// `BlockAndItemGeoLayer` with a block: `block` drawn at bone `bone`'s pivot (in its turn
    /// and scale), under `pre_scale` and then GeckoLib's own `translate(-0.25) scale(0.5)`.
    BlockOnBone {
        /// Bone name.
        bone: String,
        /// The block.
        block: BlockKey,
        /// Scale applied before GeckoLib's `submitBlockRender` (1 for none).
        pre_scale: f32,
        /// Light for this pass, `None` for the entity's.
        light: Option<u32>,
    },
}
/// An entity not drawn for this many client ticks loses its animation state.
const FORGET_AFTER_TICKS: u64 = 600;
/// How often, in client ticks, forgotten entities are swept.
const SWEEP_EVERY_TICKS: u64 = 100;

/// Draws every entity of one type with a GeckoLib model.
pub struct GeoEntityRenderer {
    model: Arc<dyn GeoModel>,
    model_id: String,
    texture: String,
    glowmask_texture: String,
    animations_id: String,
    controllers: ControllerFactory,
    head_bone: Option<String>,
    glowmask: bool,
    scale: f32,
    hooks: Option<Arc<dyn GeoEntityHooks>>,
    scratch: Mutex<Scratch>,
    warned_glowmask: AtomicBool,
}

struct Instance {
    manager: AnimatableManager,
    last_seen: u64,
}

#[derive(Default)]
struct Scratch {
    /// One posing tree per model id this renderer draws (one, unless hooks pick variants).
    models: HashMap<String, ModelScratch>,
    level: u64,
    last_sweep: u64,
    entities: HashMap<u32, Instance>,
}

#[derive(Default)]
struct ModelScratch {
    /// The loaded model this scratch tree was cloned from (compared by pointer, so a resource
    /// reload rebuilds it).
    source: Option<Arc<GeoParts>>,
    tree: Option<ModelPart>,
    snapshots: BoneSnapshots,
    head: Option<usize>,
}

impl GeoEntityRenderer {
    /// A renderer for model `asset_id` (`ns:x`) with GeckoLib's defaulted entity paths:
    /// geometry `ns:entity/x` (`assets/ns/geckolib/models/entity/x.geo.json`), animations
    /// `ns:entity/x` (`assets/ns/geckolib/animations/entity/x.animation.json`) and texture sprite
    /// `ns:entity/x` (`assets/ns/textures/entity/x.png`); a walk/idle controller
    /// (`move.walk`/`misc.idle`); the look angles on bone `head`; no glowmask.
    pub fn new(asset_id: &str) -> Self {
        Self::with_model(Arc::new(DefaultedGeoModel::entity(asset_id)))
    }

    /// A renderer for any [`GeoModel`] (its resources are read once, here).
    pub fn with_model(model: Arc<dyn GeoModel>) -> Self {
        let texture = model.texture_resource();
        Self {
            model_id: model.model_resource(),
            glowmask_texture: format!("{texture}_glowmask"),
            texture,
            animations_id: model.animation_resource(),
            model,
            controllers: Arc::new(|| vec![DefaultAnimations::generic_walk_idle_controller()]),
            head_bone: Some("head".into()),
            glowmask: false,
            scale: 1.0,
            hooks: None,
            scratch: Mutex::new(Scratch::default()),
            warned_glowmask: AtomicBool::new(false),
        }
    }

    /// Draw with texture sprite `sprite` (`ns:entity/x`) instead (its glowmask follows it).
    pub fn texture(mut self, sprite: &str) -> Self {
        self.texture = sprite.to_owned();
        self.glowmask_texture = format!("{sprite}_glowmask");
        self
    }

    /// Animate from animation file `id` (`ns:entity/x`) instead.
    pub fn animations(mut self, id: &str) -> Self {
        self.animations_id = id.to_owned();
        self
    }

    /// The controllers each entity gets (GeckoLib's `registerControllers`).
    pub fn controllers(
        mut self,
        factory: impl Fn() -> Vec<AnimationController> + Send + Sync + 'static,
    ) -> Self {
        self.controllers = Arc::new(factory);
        self
    }

    /// The bone turned by the look angles, or `None` for no head turn.
    pub fn head_bone(mut self, bone: Option<&str>) -> Self {
        self.head_bone = bone.map(str::to_owned);
        self
    }

    /// Also draw `<texture>_glowmask` full bright (GeckoLib's `AutoGlowingGeoLayer`).
    pub fn glowmask(mut self, on: bool) -> Self {
        self.glowmask = on;
        self
    }

    /// Scale the whole model (GeckoLib's `withScale`).
    pub fn scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }

    /// Add per-entity behaviour (see [`GeoEntityHooks`]).
    pub fn hooks(mut self, hooks: Arc<dyn GeoEntityHooks>) -> Self {
        self.hooks = Some(hooks);
        self
    }

    /// The model this renderer draws.
    pub fn model(&self) -> &Arc<dyn GeoModel> {
        &self.model
    }

    /// The animation state entity `id` was last drawn with, seen by `f`; `None` before its first
    /// draw (or once it is forgotten).
    pub fn inspect_entity<R>(&self, id: u32, f: impl FnOnce(&AnimatableManager) -> R) -> Option<R> {
        let scratch = self.scratch.lock().unwrap_or_else(PoisonError::into_inner);
        scratch.entities.get(&id).map(|i| f(&i.manager))
    }
}

/// `LivingEntityRenderer.getFlipDegrees`-style death roll, GeckoLib's `getDeathMaxRotation`
/// of 90: degrees about Z at `death_time` (ticks, with the partial tick).
pub fn death_roll_degrees(death_time: f32) -> f32 {
    if death_time <= 0.0 {
        return 0.0;
    }
    let f = ((death_time - 1.0) / 20.0 * 1.6).max(0.0).sqrt();
    f.min(1.0) * 90.0
}

/// The head bone's extra turn in radians from a living frame: GeckoLib's `EntityModelData`
/// carries `-headPitch` and `-netHeadYaw`, which `DefaultedEntityGeoModel` puts on the head.
pub fn head_turn(bone: usize, x_rot_deg: f32, y_rot_deg: f32) -> BoneTurn {
    BoneTurn {
        bone,
        x: -x_rot_deg.to_radians(),
        y: -y_rot_deg.to_radians(),
    }
}

impl Scratch {
    fn refresh_level(&mut self, level: u64) {
        if self.level != level {
            self.entities.clear();
            self.level = level;
        }
    }
}

impl ModelScratch {
    fn refresh(&mut self, parts: &Arc<GeoParts>, head_bone: Option<&str>) {
        if !self.source.as_ref().is_some_and(|s| Arc::ptr_eq(s, parts)) {
            self.tree = Some(parts.part.clone());
            self.snapshots = BoneSnapshots::from_model(&parts.geo);
            self.head = head_bone.and_then(|b| parts.geo.get_bone_index(b));
            self.source = Some(parts.clone());
        }
    }
}

impl Scratch {
    fn sweep(&mut self, tick: u64) {
        if tick < self.last_sweep + SWEEP_EVERY_TICKS {
            return;
        }
        self.last_sweep = tick;
        self.entities
            .retain(|_, i| i.last_seen + FORGET_AFTER_TICKS >= tick);
    }
}

/// What one frame of one entity gives the renderer: [`EntityRenderState`] in plain fields this
/// crate can build (that type is `non_exhaustive`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    /// Network id.
    pub id: u32,
    /// Partial tick.
    pub partial: f32,
    /// Ticks lived plus the partial tick.
    pub age: f32,
    /// `getYRot`, degrees.
    pub yaw: f32,
    /// `getXRot`, degrees.
    pub pitch: f32,
    /// A living entity's frame.
    pub living: Option<LivingFrame>,
}

/// The parts of `LivingRenderState` the renderer reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LivingFrame {
    /// `bodyRot`, degrees.
    pub body_rot: f32,
    /// Head turn from the body, degrees.
    pub y_rot: f32,
    /// Head pitch, degrees.
    pub x_rot: f32,
    /// Ticks since death plus the partial tick, 0 alive.
    pub death_time: f32,
    /// `walkAnimationPos` (the limb swing phase).
    pub walk_animation_pos: f32,
    /// `walkAnimationSpeed`.
    pub walk_animation_speed: f32,
    /// `minecraft:scale`.
    pub scale: f32,
    /// `isBaby`.
    pub is_baby: bool,
    /// `isInWater`.
    pub is_in_water: bool,
    /// `hasRedOverlay`.
    pub has_red_overlay: bool,
}

impl From<&EntityRenderState> for Frame {
    fn from(e: &EntityRenderState) -> Self {
        Self {
            id: e.id,
            partial: e.partial,
            age: e.age,
            yaw: e.yaw,
            pitch: e.pitch,
            living: e.living.map(|l| LivingFrame {
                body_rot: l.body_rot,
                y_rot: l.y_rot,
                x_rot: l.x_rot,
                death_time: l.death_time,
                walk_animation_pos: l.walk_animation_pos,
                walk_animation_speed: l.walk_animation_speed,
                scale: l.scale,
                is_baby: l.is_baby,
                is_in_water: l.is_in_water,
                has_red_overlay: l.has_red_overlay,
            }),
        }
    }
}

impl EntityRenderer for GeoEntityRenderer {
    fn submit(
        &self,
        entity: &EntityRenderState,
        draw: &mut dyn BlockEntityDrawContext,
    ) -> Result<(), String> {
        self.draw_frame(&Frame::from(entity), draw)
    }
}

impl GeoEntityRenderer {
    /// Animate, pose and draw one entity's frame (what [`EntityRenderer::submit`] does).
    pub fn draw_frame(
        &self,
        entity: &Frame,
        draw: &mut dyn BlockEntityDrawContext,
    ) -> Result<(), String> {
        let rt = runtime();
        let tick = rt.tick();
        let hooks = self.hooks.as_deref();

        let age = f64::from(entity.age);
        let living = entity.living;
        let is_moving = living.is_some_and(|l| l.walk_animation_speed >= MOVING_THRESHOLD);
        let mut state = GeoRenderState::new(age, entity.partial, draw.light());
        state.add_data(DataTickets::TICK, age);
        // GeckoLib 5.5.7 (`GeoEntityRenderer.addRenderData`): for a living entity the yaw and
        // pitch tickets are `LivingEntityRenderState.yRot` (the head's turn from the body) and
        // `xRot`; otherwise the entity's own rotation.
        match living {
            Some(l) => {
                state.add_data(DataTickets::ENTITY_YAW, l.y_rot);
                state.add_data(DataTickets::ENTITY_PITCH, l.x_rot);
            }
            None => {
                state.add_data(DataTickets::ENTITY_YAW, entity.yaw);
                state.add_data(DataTickets::ENTITY_PITCH, entity.pitch);
            }
        }
        state.add_data(DataTickets::IS_MOVING, is_moving);
        if let Some(l) = living {
            state.add_data(DataTickets::IS_DEAD_OR_DYING, l.death_time > 0.0);
            state.add_data(DataTickets::IS_BABY, l.is_baby);
            state.add_data(DataTickets::IS_IN_WATER, l.is_in_water);
            state.add_data(DataTickets::ENTITY_BODY_YAW, l.body_rot);
        }
        if let Some(h) = hooks {
            h.extract(entity, &mut state);
        }

        let model_id = hooks
            .and_then(|h| h.model(entity, &state))
            .unwrap_or_else(|| self.model_id.clone());
        let animations_id = hooks
            .and_then(|h| h.animations(entity, &state))
            .unwrap_or_else(|| self.animations_id.clone());
        let (texture, glowmask_texture) = match hooks.and_then(|h| h.texture(entity, &state)) {
            Some(t) => {
                let glow = format!("{t}_glowmask");
                (t, glow)
            }
            None => (self.texture.clone(), self.glowmask_texture.clone()),
        };

        let parts = rt
            .parts(&model_id)
            .ok_or_else(|| format!("geckolib model {model_id} is not loaded"))?;
        let anims = rt.cache().get_animations(&animations_id);

        let mut scratch = self.scratch.lock().unwrap_or_else(PoisonError::into_inner);
        scratch.refresh_level(rt.level_generation());
        scratch.sweep(tick);
        let Scratch {
            models, entities, ..
        } = &mut *scratch;
        let ms = models.entry(model_id).or_default();
        ms.refresh(&parts, self.head_bone.as_deref());
        let ModelScratch {
            tree,
            snapshots,
            head,
            ..
        } = ms;
        let Some(tree) = tree.as_mut() else {
            return Ok(());
        };

        let instance = entities.entry(entity.id).or_insert_with(|| {
            let mut manager = AnimatableManager::new();
            for c in (self.controllers)() {
                manager.add_controller(c);
            }
            Instance {
                manager,
                last_seen: tick,
            }
        });
        instance.last_seen = tick;

        // Network ids are VarInts on the wire; Horizon hands them over as u32.
        rt.commands().drain_entity(entity.id as i32, |p| {
            apply_action(&mut instance.manager, &p.action, age);
        });

        snapshots.reset();
        let manager = &mut instance.manager;
        let first = manager.mark_rendered_at(age);
        let life_time = (age - first) / 20.0;
        for controller in manager.controllers_mut() {
            let extracted = controller.extract_state(
                age,
                first,
                entity.partial,
                is_moving,
                &state,
                HashMap::new(),
                |name| anims.as_ref().and_then(|a| a.get(name).cloned()),
            );
            if let Some(cs) = extracted {
                AnimationProcessor::apply_controller_state_with_life_time(
                    &cs,
                    snapshots,
                    Some(life_time),
                );
            }
        }
        if let Some(h) = hooks {
            h.adjust_bones(entity, &state, &parts.geo, snapshots);
        }

        let turn = match (living, *head) {
            (Some(l), Some(bone)) => Some(head_turn(bone, l.x_rot, l.y_rot)),
            _ => None,
        };
        pose_model_part(tree, &parts.geo, snapshots, turn);

        let mut layers = Vec::new();
        if let Some(h) = hooks {
            h.layers(entity, &state, &mut layers);
        }
        // `CustomBoneTextureGeoLayer`'s bone updater: the bone's own cubes leave the model pass.
        let mut bone_layers = Vec::new();
        for layer in &layers {
            if let GeoLayer::BoneTexture { bone, .. } = layer
                && let Some(index) = parts.geo.get_bone_index(bone)
                && let Some(part) = bone_part_mut(tree, &parts.geo, index)
            {
                bone_layers.push((index, part.skip_draw));
                part.skip_draw = true;
            }
        }
        let draw_model = hooks.is_none_or(|h| h.draw_model(entity, &state));

        draw.push();
        let yaw = living.map_or(entity.yaw, |l| l.body_rot);
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - yaw, [0.0; 3]);
        let mut tint = 0xFF_FFFF;
        if let Some(l) = living {
            let roll = death_roll_degrees(l.death_time);
            if roll != 0.0 {
                draw.rotate_about([0.0, 0.0, 1.0], roll, [0.0; 3]);
            }
            if l.has_red_overlay {
                tint = HURT_TINT;
            }
        }
        let scale = self.scale * living.map_or(1.0, |l| l.scale);
        if scale != 1.0 {
            draw.scale([scale; 3]);
        }
        let drawn = !draw_model || draw.model_part(tree, &texture, tint);
        if self.glowmask && draw_model {
            let light = draw.light();
            draw.set_light(FULL_BRIGHT);
            if !draw.model_part(tree, &glowmask_texture, 0xFF_FFFF)
                && !self.warned_glowmask.swap(true, Ordering::Relaxed)
            {
                log::warn!("geckolib: no glowmask sprite {glowmask_texture}");
            }
            draw.set_light(light);
        }
        for (index, skip) in &bone_layers {
            if let Some(part) = bone_part_mut(tree, &parts.geo, *index) {
                part.skip_draw = *skip;
            }
        }
        for layer in &layers {
            draw_layer(draw, tree, &parts.geo, layer, tint);
        }
        draw.pop();
        if drawn {
            Ok(())
        } else {
            Err(format!("geckolib: unknown sprite {texture}"))
        }
    }
}

fn with_light(
    draw: &mut dyn BlockEntityDrawContext,
    light: Option<u32>,
    f: impl FnOnce(&mut dyn BlockEntityDrawContext),
) {
    let old = draw.light();
    if let Some(l) = light {
        draw.set_light(l);
    }
    f(draw);
    if light.is_some() {
        draw.set_light(old);
    }
}

fn apply_part_transform(draw: &mut dyn BlockEntityDrawContext, t: &PartTransform) {
    if t.translate != [0.0; 3] {
        draw.translate(t.translate);
    }
    let [x, y, z] = t.rotate_deg;
    if z != 0.0 {
        draw.rotate_about([0.0, 0.0, 1.0], z, [0.0; 3]);
    }
    if y != 0.0 {
        draw.rotate_about([0.0, 1.0, 0.0], y, [0.0; 3]);
    }
    if x != 0.0 {
        draw.rotate_about([1.0, 0.0, 0.0], x, [0.0; 3]);
    }
    if t.scale != [1.0; 3] {
        draw.scale(t.scale);
    }
}

/// Draw one layer of a posed tree under the model's pose.
fn draw_layer(
    draw: &mut dyn BlockEntityDrawContext,
    tree: &mut ModelPart,
    model: &BakedGeoModel,
    layer: &GeoLayer,
    hurt_tint: u32,
) {
    match layer {
        GeoLayer::Texture {
            texture,
            tint,
            light,
        } => with_light(draw, *light, |d| {
            if !d.model_part(tree, texture, *tint) {
                log::debug!("geckolib: no layer sprite {texture}");
            }
        }),
        GeoLayer::BoneTexture {
            bone,
            texture,
            light,
        } => {
            let Some(index) = model.get_bone_index(bone) else {
                return;
            };
            let mut saved = Vec::new();
            for_each_bone_part(tree, model, |i, part| {
                saved.push(part.skip_draw);
                if i != index {
                    part.skip_draw = true;
                }
            });
            with_light(draw, *light, |d| {
                d.model_part(tree, texture, hurt_tint);
            });
            let mut it = saved.into_iter();
            for_each_bone_part(tree, model, |_, part| {
                if let Some(s) = it.next() {
                    part.skip_draw = s;
                }
            });
        }
        GeoLayer::BlockOnBone {
            bone,
            block,
            pre_scale,
            light,
        } => {
            let Some(index) = model.get_bone_index(bone) else {
                return;
            };
            let Some(chain) = transforms_to_bone(tree, model, index) else {
                return;
            };
            draw.push();
            for t in &chain {
                apply_part_transform(draw, t);
            }
            if *pre_scale != 1.0 {
                draw.scale([*pre_scale; 3]);
            }
            draw.translate([-0.25; 3]);
            draw.scale([0.5; 3]);
            with_light(draw, *light, |d| {
                d.block(*block, &[]);
            });
            draw.pop();
        }
    }
}

/// Plain animation controller helpers for tables and simple mobs.
pub mod controllers {
    use geckolib_core::{AnimationController, DataTickets, PlayState, RawAnimation};

    /// One controller, `"Base"`: `death` (played and held) while dead or dying, `walk` (looped)
    /// while moving, else `idle` (looped). A `None` animation is skipped: with nothing left to
    /// play the controller stops.
    pub fn base(
        idle: Option<String>,
        walk: Option<String>,
        death: Option<String>,
        transition_ticks: i32,
    ) -> AnimationController {
        let idle = idle.map(|a| RawAnimation::begin().then_loop(a));
        let walk = walk.map(|a| RawAnimation::begin().then_loop(a));
        let death = death.map(|a| RawAnimation::begin().then_play_and_hold(a));
        AnimationController::new("Base", transition_ticks, move |test| {
            let dying = test
                .get_data(DataTickets::IS_DEAD_OR_DYING)
                .copied()
                .unwrap_or(false);
            let pick = if dying && death.is_some() {
                death.as_ref()
            } else if test.is_moving() && walk.is_some() {
                walk.as_ref()
            } else {
                idle.as_ref()
            };
            match pick {
                Some(anim) => test.set_and_continue(anim.clone()),
                None => PlayState::Stop,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tests that publish models into the one process-wide runtime take turns: a publish
    /// replaces every model, so two at once would unload each other's.
    static RUNTIME_MODELS: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn death_roll_matches_vanilla_curve() {
        assert_eq!(death_roll_degrees(0.0), 0.0);
        assert_eq!(death_roll_degrees(1.0), 0.0);
        // (11 - 1) / 20 * 1.6 = 0.8, sqrt = 0.894..
        assert!((death_roll_degrees(11.0) - 0.8f32.sqrt() * 90.0).abs() < 1e-4);
        assert_eq!(death_roll_degrees(20.0), 90.0);
        assert_eq!(death_roll_degrees(0.5), 0.0);
    }

    #[test]
    fn head_turn_negates_the_look_angles() {
        let t = head_turn(3, 30.0, -45.0);
        assert_eq!(t.bone, 3);
        assert!((t.x + 30f32.to_radians()).abs() < 1e-6);
        assert!((t.y - 45f32.to_radians()).abs() < 1e-6);
    }

    #[derive(Debug, PartialEq)]
    enum Op {
        Push,
        Pop,
        Rotate([f32; 3], f32),
        Scale([f32; 3]),
        Light(u32),
        Part(String, u32, f32),
    }

    #[derive(Default)]
    struct Recorder(Vec<Op>);

    impl BlockEntityDrawContext for Recorder {
        fn push(&mut self) {
            self.0.push(Op::Push);
        }
        fn pop(&mut self) {
            self.0.push(Op::Pop);
        }
        fn rotate_about(&mut self, axis: [f32; 3], degrees: f32, _pivot: [f32; 3]) {
            self.0.push(Op::Rotate(axis, degrees));
        }
        fn scale(&mut self, by: [f32; 3]) {
            self.0.push(Op::Scale(by));
        }
        fn light(&self) -> u32 {
            0x00A0
        }
        fn set_light(&mut self, light: u32) {
            self.0.push(Op::Light(light));
        }
        fn model_part(&mut self, part: &ModelPart, sprite: &str, tint: u32) -> bool {
            let head_y = part
                .get_child("root")
                .and_then(|p| p.get_child("body"))
                .and_then(|p| p.get_child("head"))
                .map_or(f32::NAN, |h| h.y_rot);
            self.0.push(Op::Part(sprite.to_owned(), tint, head_y));
            true
        }
    }

    #[test]
    fn draws_a_loaded_model_animated_turned_and_glowing() {
        let _models = RUNTIME_MODELS
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        use crate::{GeoParts, bake::bake_model_part};
        use geckolib_core::net::{Action, Payload, Target};
        use geckolib_core::{RawAnimation, parse_animations_json, parse_geometry_json};

        let geo = Arc::new(
            parse_geometry_json(include_str!(
                "../geckolib-core/tests/fixtures/drake.geo.json"
            ))
            .unwrap(),
        );
        let anims = Arc::new(
            parse_animations_json(include_str!(
                "../geckolib-core/tests/fixtures/drake.animation.json"
            ))
            .unwrap(),
        );
        let part = bake_model_part(&geo);
        runtime().publish_models(HashMap::from([(
            "test:entity/drake".to_owned(),
            Arc::new(GeoParts {
                geo: geo.clone(),
                part,
            }),
        )]));
        runtime()
            .cache()
            .replace_animations(HashMap::from([("test:entity/drake".to_owned(), anims)]));

        let renderer = GeoEntityRenderer::new("test:drake")
            .glowmask(true)
            .controllers(|| {
                vec![
                    AnimationController::new("main", 0, |t| {
                        t.set_and_continue(RawAnimation::begin().then_loop("misc.idle"))
                    })
                    .triggerable_anim(
                        "bite",
                        RawAnimation::begin().then_play_and_hold("attack.bite"),
                    ),
                ]
            });

        // Queued for this entity and for another one.
        let trigger = |id| Payload {
            target: Target::Entity {
                entity_id: id,
                replaced: false,
            },
            action: Action::Trigger {
                controller: None,
                anim: "bite".into(),
            },
        };
        runtime().commands().push(trigger(7));
        runtime().commands().push(trigger(8));

        let head_rest = geo.get_bone("head").unwrap().base_rotation.y;
        let mut frame = Frame {
            id: 7,
            age: 0.0,
            living: Some(LivingFrame {
                body_rot: 30.0,
                scale: 1.0,
                ..LivingFrame::default()
            }),
            ..Frame::default()
        };
        let mut draw = Recorder::default();
        renderer.draw_frame(&frame, &mut draw).unwrap();
        assert_eq!(
            runtime().commands().len(),
            1,
            "entity 7's trigger was applied, 8's waits"
        );
        assert_eq!(draw.0[0], Op::Push);
        assert_eq!(draw.0[1], Op::Rotate([0.0, 1.0, 0.0], 150.0));
        let Op::Part(sprite, tint, _) = &draw.0[2] else {
            panic!("{:?}", draw.0)
        };
        assert_eq!((sprite.as_str(), *tint), ("test:entity/drake", 0xFF_FFFF));
        assert_eq!(draw.0[3], Op::Light(FULL_BRIGHT));
        assert!(matches!(&draw.0[4], Op::Part(s, _, _) if s == "test:entity/drake_glowmask"));
        assert_eq!(draw.0[5], Op::Light(0x00A0));
        assert_eq!(draw.0[6], Op::Pop);
        assert_eq!(draw.0.len(), 7);

        // A plain idle entity one second in: the head has turned by the keyframe's 90 degrees,
        // then by the look angle on top (head 30 degrees left of the body: -30 degrees more).
        frame.id = 9;
        frame.age = 20.0;
        let living = frame.living.as_mut().unwrap();
        living.y_rot = 30.0;
        living.death_time = 20.0;
        living.has_red_overlay = true;
        living.scale = 2.0;
        let mut draw = Recorder::default();
        renderer.draw_frame(&frame, &mut draw).unwrap();
        // First frame of a new instance: its controller starts at age 20, anim time 0.
        let mut draw2 = Recorder::default();
        frame.age = 40.0;
        renderer.draw_frame(&frame, &mut draw2).unwrap();
        let Op::Part(_, tint, head_y) = &draw2.0[4] else {
            panic!("{:?}", draw2.0)
        };
        assert_eq!(*tint, HURT_TINT);
        let turned = head_y - head_rest + 30f32.to_radians();
        assert!(
            (turned.abs() - std::f32::consts::FRAC_PI_2).abs() < 1e-3,
            "{turned}"
        );
        assert_eq!(draw2.0[2], Op::Rotate([0.0, 0.0, 1.0], 90.0));
        assert_eq!(draw2.0[3], Op::Scale([2.0; 3]));

        // An unknown model is an error, which leaves the type to vanilla until the next load.
        let missing = GeoEntityRenderer::new("test:nothing");
        assert!(
            missing
                .draw_frame(&frame, &mut Recorder::default())
                .is_err()
        );
        runtime().commands().clear();
    }

    /// Records each model pass: sprite, tint, the light it drew at and whether `head` / `body`
    /// drew their own faces.
    #[derive(Default)]
    struct Passes {
        light: u32,
        passes: Vec<(String, u32, u32, bool, bool)>,
    }

    impl BlockEntityDrawContext for Passes {
        fn push(&mut self) {}
        fn pop(&mut self) {}
        fn rotate_about(&mut self, _: [f32; 3], _: f32, _: [f32; 3]) {}
        fn scale(&mut self, _: [f32; 3]) {}
        fn light(&self) -> u32 {
            self.light
        }
        fn set_light(&mut self, light: u32) {
            self.light = light;
        }
        fn model_part(&mut self, part: &ModelPart, sprite: &str, tint: u32) -> bool {
            let body = part.get_child("root").and_then(|p| p.get_child("body"));
            let head = body.and_then(|p| p.get_child("head"));
            self.passes.push((
                sprite.to_owned(),
                tint,
                self.light,
                head.is_some_and(|h| !h.skip_draw),
                body.is_some_and(|b| !b.skip_draw),
            ));
            true
        }
    }

    struct LayerHooks;

    impl GeoEntityHooks for LayerHooks {
        fn texture(&self, _: &Frame, _: &GeoRenderState) -> Option<String> {
            Some("test:entity/drake_alt".to_owned())
        }
        fn adjust_bones(
            &self,
            _: &Frame,
            _: &GeoRenderState,
            _: &BakedGeoModel,
            bones: &mut BoneSnapshots,
        ) {
            if let Some(b) = bones.get_mut("tail") {
                b.hidden = true;
            }
        }
        fn layers(&self, _: &Frame, _: &GeoRenderState, out: &mut Vec<GeoLayer>) {
            out.push(GeoLayer::BoneTexture {
                bone: "head".to_owned(),
                texture: "test:entity/drake_soul".to_owned(),
                light: Some(FULL_BRIGHT),
            });
            out.push(GeoLayer::Texture {
                texture: "test:entity/drake_wool".to_owned(),
                tint: 0x12_3456,
                light: None,
            });
        }
    }

    #[test]
    fn hooks_pick_the_texture_adjust_bones_and_add_layers() {
        let _models = RUNTIME_MODELS
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        use crate::{GeoParts, bake::bake_model_part};
        use geckolib_core::{parse_animations_json, parse_geometry_json};

        let geo = Arc::new(
            parse_geometry_json(include_str!(
                "../geckolib-core/tests/fixtures/drake.geo.json"
            ))
            .unwrap(),
        );
        let anims = Arc::new(
            parse_animations_json(include_str!(
                "../geckolib-core/tests/fixtures/drake.animation.json"
            ))
            .unwrap(),
        );
        let part = bake_model_part(&geo);
        runtime().publish_models(HashMap::from([(
            "test:entity/layered".to_owned(),
            Arc::new(GeoParts { geo, part }),
        )]));
        runtime()
            .cache()
            .replace_animations(HashMap::from([("test:entity/layered".to_owned(), anims)]));
        let renderer = GeoEntityRenderer::new("test:layered").hooks(Arc::new(LayerHooks));
        let frame = Frame {
            id: 41,
            ..Frame::default()
        };
        let mut draw = Passes {
            light: 0x0050,
            ..Passes::default()
        };
        renderer.draw_frame(&frame, &mut draw).unwrap();
        assert_eq!(
            draw.passes,
            vec![
                // The model pass leaves the head's own faces to its bone texture.
                (
                    "test:entity/drake_alt".to_owned(),
                    0xFF_FFFF,
                    0x0050,
                    false,
                    true
                ),
                // The head alone, full bright.
                (
                    "test:entity/drake_soul".to_owned(),
                    0xFF_FFFF,
                    FULL_BRIGHT,
                    true,
                    false
                ),
                // The whole model again with the layer texture and tint.
                (
                    "test:entity/drake_wool".to_owned(),
                    0x12_3456,
                    0x0050,
                    true,
                    true
                ),
            ]
        );
        assert_eq!(draw.light, 0x0050, "layer lights are restored");
    }

    #[test]
    fn defaulted_paths() {
        let r = GeoEntityRenderer::new("sift:glimmer")
            .texture("sift:entity/glimmer_blue")
            .glowmask(true);
        assert_eq!(r.model_id, "sift:entity/glimmer");
        assert_eq!(r.animations_id, "sift:entity/glimmer");
        assert_eq!(r.texture, "sift:entity/glimmer_blue");
        assert_eq!(r.glowmask_texture, "sift:entity/glimmer_blue_glowmask");
    }
}
