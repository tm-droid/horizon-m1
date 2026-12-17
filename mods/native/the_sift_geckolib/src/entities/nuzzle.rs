//! Nuzzle: `NuzzleRenderer` / `NuzzleModel` / `NuzzleWoolLayer` / `NuzzleEntity` (a vanilla
//! `Sheep` subclass).

use super::{
    SiftRenderer, attach, base, facts_of, is_baby, is_invisible, leg_stride, looped, state_facts,
    swing_legs, with_bone,
};
use crate::facts::{FrameFacts, index};
use geckolib::{
    AnimationController, BakedGeoModel, BoneSnapshots, Frame, GeoEntityHooks, GeoLayer,
    GeoRenderState, PlayState,
};
use glam::Vec3;
use std::f32::consts::PI;
use std::sync::Arc;

/// `DyeColor.getTextureDiffuseColor()`, by dye id.
pub const DYE_DIFFUSE: [u32; 16] = [
    0xF9FFFE, 0xF9801D, 0xC74EBD, 0x3AB3DA, 0xFED83D, 0x80C71F, 0xF38BAA, 0x474F52, 0x9D9D97,
    0x169C9C, 0x8932B8, 0x3C44AA, 0x835432, 0x5E7C16, 0xB02E26, 0x1D1D21,
];

/// `Sheep.isSheared()`: wool byte (index 18) bit 0x10.
pub fn is_sheared(f: &FrameFacts) -> bool {
    f.byte(index::SHEEP_WOOL) & 0x10 != 0
}

/// `Sheep.getColor()`: wool byte low four bits.
pub fn wool_dye(f: &FrameFacts) -> usize {
    (f.byte(index::SHEEP_WOOL) & 0x0F) as usize
}

/// `SheepRenderState.getModifiedColor`: white is `0xE6E6E6`, any other dye its diffuse colour
/// at 75%.
pub fn modified_color(dye: usize) -> u32 {
    if dye == 0 {
        return 0xE6_E6E6;
    }
    let c = DYE_DIFFUSE[dye % 16];
    let ch = |shift: u32| ((((c >> shift) & 0xFF) as f32 * 0.75) as u32) << shift;
    ch(16) | ch(8) | ch(0)
}

/// `NuzzleWoolColor.get`: a fresh `SheepRenderState` (id 0) with the wool colour, the
/// `jeb_` flag and `ageInTicks = tickCount + partial`, then `getWoolColor()`.
pub fn wool_color(dye: usize, jeb: bool, age_in_ticks: f32) -> u32 {
    if !jeb {
        return modified_color(dye);
    }
    let j = age_in_ticks.floor() as i64;
    let k = j / 25;
    let m = k.rem_euclid(16) as usize;
    let n = (k + 1).rem_euclid(16) as usize;
    let t = ((j % 25) as f32 + age_in_ticks.fract()) / 25.0;
    let (a, b) = (modified_color(m), modified_color(n));
    let lerp = |shift: u32| {
        let x = ((a >> shift) & 0xFF) as f32;
        let y = ((b >> shift) & 0xFF) as f32;
        ((x + (y - x) * t) as u32 & 0xFF) << shift
    };
    lerp(16) | lerp(8) | lerp(0)
}

/// `Sheep.getHeadEatPositionScale(partial)`.
pub fn head_eat_position_scale(eat_tick: i32, partial: f32) -> f32 {
    if eat_tick <= 0 {
        0.0
    } else if (4..=36).contains(&eat_tick) {
        1.0
    } else if eat_tick < 4 {
        (eat_tick as f32 - partial) / 4.0
    } else {
        -((eat_tick - 40) as f32 - partial) / 4.0
    }
}

/// `Sheep.getHeadEatAngleScale(partial)`; `x_rot_deg` is the entity's `getXRot()`.
pub fn head_eat_angle_scale(eat_tick: i32, partial: f32, x_rot_deg: f32) -> f32 {
    if eat_tick > 4 && eat_tick <= 36 {
        let f = ((eat_tick - 4) as f32 - partial) / 32.0;
        PI / 5.0 + 0.219_911_49 * (f * 28.7).sin()
    } else if eat_tick > 0 {
        PI / 5.0
    } else {
        x_rot_deg * (PI / 180.0)
    }
}

/// `NuzzlePose.headPitch`.
pub fn head_pitch(head: f32) -> f32 {
    -(head * 0.45).clamp(-0.5, 0.5)
}

/// `NuzzlePose.headY`.
pub fn head_y(graze: f32) -> f32 {
    -5.0 * graze.clamp(0.0, 1.0)
}

/// `NuzzlePose.headZ`.
pub fn head_z(head: f32) -> f32 {
    -(1.1 - 2.0 * head.cos() + 4.0 * head.sin().abs()).max(0.0)
}

fn eat_tick(f: &FrameFacts) -> i32 {
    f.facts.as_ref().map_or(0, |e| e.eat_animation_tick)
}

struct Hooks;

impl GeoEntityHooks for Hooks {
    fn extract(&self, frame: &Frame, state: &mut GeoRenderState) {
        attach(frame, state);
    }

    /// `NuzzleRenderer.adjustModelBonesForRender`: the leg swing always; `Wool` skipped when
    /// sheared; a baby's `bb_main` at half scale; `Body` x rotation zeroed; the `Head` grazing
    /// pose from `NuzzlePose`.
    fn adjust_bones(
        &self,
        frame: &Frame,
        state: &GeoRenderState,
        _: &BakedGeoModel,
        bones: &mut BoneSnapshots,
    ) {
        let f = state_facts(state);
        swing_legs(bones, leg_stride(frame));
        let sheared = is_sheared(&f);
        with_bone(bones, "Wool", |b| b.hidden = sheared);
        let s = if is_baby(&f) { 0.5 } else { 1.0 };
        with_bone(bones, "bb_main", |b| b.scale = Vec3::splat(s));
        with_bone(bones, "Body", |b| b.rotation.x = 0.0);
        let tick = eat_tick(&f);
        let graze = head_eat_position_scale(tick, frame.partial);
        let head = head_eat_angle_scale(tick, frame.partial, frame.pitch);
        with_bone(bones, "Head", |b| {
            b.rotation.x = head_pitch(head);
            b.translation.y = head_y(graze);
            b.translation.z = head_z(head);
        });
    }

    /// `NuzzleWoolLayer`: unless invisible, the model again with `nuzzle_wool.png`
    /// (`entityCutoutZOffset`) tinted with the wool colour.
    fn layers(&self, frame: &Frame, state: &GeoRenderState, out: &mut Vec<GeoLayer>) {
        let f = state_facts(state);
        if is_invisible(&f) {
            return;
        }
        let jeb = f.custom_name() == Some("jeb_");
        let age = f.tick_count() as f32 + frame.partial;
        out.push(GeoLayer::Texture {
            texture: super::sprite("textures/entity/nuzzle/nuzzle_wool.png"),
            tint: wool_color(wool_dye(&f), jeb, age),
            light: None,
        });
    }
}

/// `NuzzleEntity.registerControllers`: `movement`, 0 ticks, always `idle`.
pub fn controllers() -> Vec<AnimationController> {
    let idle = looped("idle");
    vec![AnimationController::new("movement", 0, move |t| {
        let _ = facts_of(t);
        t.set_animation(idle.clone());
        PlayState::Continue
    })]
}

/// `the_sift:nuzzle`.
pub fn renderer() -> SiftRenderer {
    SiftRenderer {
        entity_type: "the_sift:nuzzle",
        shadow: "0.65 * bbWidth / 0.9",
        build: || {
            base(
                "entity/nuzzle",
                "textures/entity/nuzzle/nuzzle.png",
                Arc::new(Hooks),
            )
            .controllers(controllers)
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wool_colours_and_grazing_pose() {
        assert_eq!(modified_color(0), 0xE6E6E6);
        assert_eq!(modified_color(14), 0x84_221C);
        assert_eq!(wool_color(14, false, 3.0), 0x84_221C);
        assert_eq!(wool_color(0, true, 0.0), 0xE6E6E6);
        assert_eq!(head_eat_position_scale(20, 0.5), 1.0);
        assert_eq!(head_eat_position_scale(2, 0.0), 0.5);
        assert!((head_eat_angle_scale(2, 0.0, 0.0) - PI / 5.0).abs() < 1e-6);
        assert_eq!(head_y(2.0), -5.0);
        assert_eq!(head_pitch(10.0), -0.5);
    }
}
