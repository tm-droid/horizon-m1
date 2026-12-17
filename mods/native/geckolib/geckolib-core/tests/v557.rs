//! GeckoLib 5.5.7 behaviours added over the 5.0.1 port: predicate controller ops, the partial
//! tick 1 freeze, and the phase-synced controller (The Sift's `SingerAnimationController`).

use geckolib_core::{
    AnimationController, AnimationProcessor, BakedAnimations, BoneSnapshots, ControllerOp,
    DataTicket, GeoRenderState, PlayState, RawAnimation, TIMELINE_FINISHED, parse_animations_json,
    parse_geometry_json,
};
use std::collections::HashMap;

const GEO: &str = r#"{
  "format_version": "1.12.0",
  "minecraft:geometry": [{
    "description": {"identifier": "geometry.arm", "texture_width": 16, "texture_height": 16},
    "bones": [{"name": "arm", "pivot": [0, 0, 0], "cubes": []}]
  }]
}"#;

const ANIMS: &str = r#"{
  "format_version": "1.8.0",
  "animations": {
    "swing": {"loop": true, "animation_length": 1.0, "bones": {"arm": {"rotation": {
      "0.0": [0, 0, 0], "1.0": [0, 0, 90]}}}},
    "once": {"animation_length": 2.0, "bones": {"arm": {"rotation": {
      "0.0": [0, 0, 0], "2.0": [0, 0, 180]}}}}
  }
}"#;

fn anims() -> BakedAnimations {
    parse_animations_json(ANIMS).unwrap()
}

fn z_deg(
    c: &mut AnimationController,
    age: f64,
    partial: f32,
    rs: &GeoRenderState,
    a: &BakedAnimations,
) -> Option<f32> {
    let geo = parse_geometry_json(GEO).unwrap();
    let cs = c.extract_state(age, 0.0, partial, false, rs, HashMap::new(), |n| {
        a.get(n).cloned()
    })?;
    let mut snaps = BoneSnapshots::from_model(&geo);
    AnimationProcessor::apply_controller_state(&cs, &mut snaps);
    Some(snaps.get("arm").unwrap().rotation.z.to_degrees())
}

#[test]
fn predicate_ops_apply_in_order() {
    let a = anims();
    let rs = GeoRenderState::new(0.0, 0.0, 0);
    // Speed 2 from the predicate: 5 ticks advance as 10 would.
    let mut c = AnimationController::new("m", 0, |t| {
        t.set_animation_speed(2.0);
        t.set_and_continue(RawAnimation::begin().then_loop("swing"))
    });
    z_deg(&mut c, 0.0, 0.0, &rs, &a);
    assert_eq!(c.animation_speed(), 2.0);
    let z = z_deg(&mut c, 5.0, 0.0, &rs, &a).unwrap();
    assert!((z - 45.0).abs() < 1e-3, "{z}");

    // Set, then reset: the reset wins, and STOP leaves nothing animating.
    let mut c = AnimationController::new("m", 0, |t| {
        t.set_animation(RawAnimation::begin().then_loop("swing"));
        t.reset_controller();
        assert_eq!(
            t.ops(),
            &[
                ControllerOp::SetAnimation(RawAnimation::begin().then_loop("swing")),
                ControllerOp::Reset
            ]
        );
        PlayState::Stop
    });
    assert!(z_deg(&mut c, 0.0, 0.0, &rs, &a).is_none());
    assert_eq!(c.play_state(), PlayState::Stop);
}

#[test]
fn triggered_animation_seen_and_stopped_from_the_predicate() {
    let a = anims();
    let rs = GeoRenderState::new(0.0, 0.0, 0);
    let mut c = AnimationController::new("body", 0, |t| {
        if t.is_triggered_animation("happy") {
            if t.current_timeline_time() != TIMELINE_FINISHED {
                return PlayState::Continue;
            }
            t.stop_triggered_animation();
        }
        t.set_and_continue(RawAnimation::begin().then_loop("swing"))
    })
    .triggerable_anim("happy", RawAnimation::begin().then_play("once"))
    .receive_triggered_animations();
    z_deg(&mut c, 0.0, 0.0, &rs, &a);
    assert!(c.trigger_animation("happy", 0.0));
    let z = z_deg(&mut c, 20.0, 0.0, &rs, &a).unwrap();
    assert!((z - 90.0).abs() < 1e-3, "happy plays: {z}");
    assert!(c.is_triggered_animation("happy"));
    // Past its end the predicate stops it and goes back to the loop.
    for age in [40.0, 41.0, 42.0, 43.0] {
        z_deg(&mut c, age, 0.0, &rs, &a);
    }
    assert!(!c.is_triggered_animation("happy"));
}

#[test]
fn partial_tick_one_advances_nothing() {
    let a = anims();
    let rs = GeoRenderState::new(0.0, 0.0, 0);
    let mut c = AnimationController::new("m", 0, |t| {
        t.set_and_continue(RawAnimation::begin().then_loop("swing"))
    });
    z_deg(&mut c, 0.0, 0.0, &rs, &a);
    let before = z_deg(&mut c, 4.0, 0.5, &rs, &a).unwrap();
    let frozen = z_deg(&mut c, 8.0, 1.0, &rs, &a).unwrap();
    assert!((frozen - before).abs() < 1e-4, "{before} {frozen}");
    // The age it froze at still counts as seen: the next frame goes on from there.
    let after = z_deg(&mut c, 10.0, 0.5, &rs, &a).unwrap();
    assert!((after - (before + 9.0)).abs() < 1e-3, "{after}");
}

const PHASE: DataTicket<f64> = DataTicket::new("test_phase_tick");

#[test]
fn phase_sync_locks_the_timeline_to_the_server_tick() {
    let a = anims();
    let mut c = AnimationController::new("singer_sequence", 0, |t| {
        t.set_and_continue(RawAnimation::begin().then_play("once"))
    })
    .with_phase_sync(|rs| rs.get_data(PHASE).copied().unwrap_or(-1.0));
    // The server says the phase is 20 ticks in when the animation starts at age 100.
    let mut rs = GeoRenderState::new(100.0, 0.0, 0);
    rs.add_data(PHASE, 20.0);
    let z = z_deg(&mut c, 100.0, 0.0, &rs, &a).unwrap();
    assert!((z - 90.0).abs() < 1e-3, "starts 1 s in: {z}");
    // Ten ticks on: 30 ticks into the phase.
    let z = z_deg(&mut c, 110.0, 0.0, &rs, &a).unwrap();
    assert!((z - 135.0).abs() < 1e-3, "{z}");
    // Without a phase tick nothing is locked: an ordinary controller starts at 0.
    let mut plain = AnimationController::new("p", 0, |t| {
        t.set_and_continue(RawAnimation::begin().then_play("once"))
    })
    .with_phase_sync(|_| -1.0);
    let z = z_deg(&mut plain, 100.0, 0.0, &rs, &a).unwrap();
    assert!(z.abs() < 1e-3, "{z}");
}
