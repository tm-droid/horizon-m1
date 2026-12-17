//! Easing curves, keyframe sampling (step, Catmull-Rom, pre/post) and loop types.

use geckolib_core::*;
use std::collections::HashMap;
use std::sync::Arc;

const EPS: f64 = 1e-6;

/// `transform(t)` at t = 0 and 0.5 with default arguments, worked out by hand from GeckoLib's
/// `EasingType` formulas (Java constants included). At t = 1 every easing is checked through
/// `apply`, which returns `to` exactly, as GeckoLib's `EasingType.apply` does.
#[test]
fn every_easing_at_0_half_and_1() {
    use EasingType::*;
    let half_sin = 1.0 - (std::f64::consts::FRAC_PI_4).cos(); // 1 - cos(pi/4)
    let circ_half = 1.0 - 0.75f64.sqrt();
    let back_half = 0.25 * (2.70158 * 0.5 - 1.70158);
    let table: &[(EasingType, f64, f64)] = &[
        (Linear, 0.0, 0.5),
        (Step, 0.0, 0.0),
        (EaseInSine, 0.0, half_sin),
        (EaseOutSine, 0.0, 1.0 - half_sin),
        (EaseInOutSine, 0.0, 0.5),
        (EaseInQuad, 0.0, 0.25),
        (EaseOutQuad, 0.0, 0.75),
        (EaseInOutQuad, 0.0, 0.5),
        (EaseInCubic, 0.0, 0.125),
        (EaseOutCubic, 0.0, 0.875),
        (EaseInOutCubic, 0.0, 0.5),
        (EaseInQuart, 0.0, 0.0625),
        (EaseOutQuart, 0.0, 0.9375),
        (EaseInOutQuart, 0.0, 0.5),
        (EaseInQuint, 0.0, 0.03125),
        (EaseOutQuint, 0.0, 0.96875),
        (EaseInOutQuint, 0.0, 0.5),
        // 2^(10(t-1)) is not 0 at t = 0 in GeckoLib either.
        (EaseInExpo, 0.0009765625, 0.03125),
        (EaseOutExpo, 0.0, 0.96875),
        (EaseInOutExpo, 0.00048828125, 0.5),
        (EaseInCirc, 0.0, circ_half),
        (EaseOutCirc, 0.0, 1.0 - circ_half),
        (EaseInOutCirc, 0.0, 0.5),
        (EaseInBack, 0.0, back_half),
        (EaseOutBack, 0.0, 1.0 - back_half),
        (EaseInOutBack, 0.0, 0.5),
        (EaseInElastic, 0.0, 1.0),
        (EaseOutElastic, 0.0, 0.0),
        (EaseInOutElastic, 0.0, 0.5),
        (EaseInBounce, 0.0, 0.53125),
        (EaseOutBounce, 0.0, 0.46875),
        (EaseInOutBounce, 0.0, 0.5),
        // GeckoLib's `catmullRom(n)` reduces to n + 2; its eased form is only used when a
        // keyframe has no control points (the loader always gives it two).
        (CatmullRom, 1.0, -0.5),
    ];
    assert_eq!(table.len(), 33, "every EasingType variant");
    for &(easing, at0, at_half) in table {
        let got0 = easing.transform(0.0, None);
        let got_half = easing.transform(0.5, None);
        assert!((got0 - at0).abs() < EPS, "{easing:?} at 0: {got0} != {at0}");
        assert!(
            (got_half - at_half).abs() < EPS,
            "{easing:?} at 0.5: {got_half} != {at_half}"
        );
        let mut ctx = MolangContext::empty();
        assert_eq!(
            easing.apply(1.0, 3.0, 7.0, &[], &mut ctx),
            7.0,
            "{easing:?} at 1"
        );
        assert_eq!(
            easing.apply(1.5, 3.0, 7.0, &[], &mut ctx),
            7.0,
            "{easing:?} past 1"
        );
    }
    // The names GeckoLib's `EasingType.fromString` accepts round-trip, case-insensitively.
    for &(easing, _, _) in table {
        let name = format!("{easing:?}").to_ascii_lowercase();
        let name = if name == "catmullrom" {
            "catmullrom".into()
        } else {
            name
        };
        assert_eq!(
            EasingType::from_name(&name.to_uppercase()),
            easing,
            "{name}"
        );
    }
}

#[test]
fn easing_arguments_change_the_curve() {
    // step with 4 steps: 0, .25, .5, .75 buckets.
    assert!((EasingType::Step.transform(0.3, Some(4.0)) - 0.25).abs() < EPS);
    assert!((EasingType::Step.transform(0.9, Some(4.0)) - 0.75).abs() < EPS);
    // back with argument 2 overshoots twice as hard: n2 = 2 * 1.70158.
    let n2 = 2.0 * 1.70158;
    let want = 0.25 * ((n2 + 1.0) * 0.5 - n2);
    assert!((EasingType::EaseInBack.transform(0.5, Some(2.0)) - want).abs() < EPS);
}

fn anims(json: &str) -> BakedAnimations {
    parse_animations_json(json).expect("valid animation json")
}

fn model_with(bones: &[&str]) -> BakedGeoModel {
    let bones: Vec<String> = bones
        .iter()
        .map(|b| format!(r#"{{"name": "{b}", "pivot": [0, 0, 0], "cubes": []}}"#))
        .collect();
    parse_geometry_json(&format!(
        r#"{{"format_version": "1.12.0", "minecraft:geometry": [{{
            "description": {{"identifier": "geometry.t", "texture_width": 16, "texture_height": 16}},
            "bones": [{}]}}]}}"#,
        bones.join(",")
    ))
    .expect("valid geometry")
}

/// Pose `bone` of `anim` at `time` seconds, outside any controller.
fn sample(
    anims: &BakedAnimations,
    anim: &str,
    model: &BakedGeoModel,
    bone: &str,
    time: f64,
) -> BoneSnapshot {
    let animation = Arc::clone(anims.get(anim).expect("animation"));
    let state = ControllerState {
        animation_point: AnimationPoint::create(animation, None, LoopType::Default, time),
        prev_animation_point: None,
        transition_time: -1.0,
        transition_ticks: 0,
        additive: false,
        easing_override: None,
        query_values: HashMap::new(),
    };
    let mut snaps = BoneSnapshots::from_model(model);
    AnimationProcessor::apply_controller_state(&state, &mut snaps);
    snaps.get(bone).expect("bone").clone()
}

#[test]
fn step_keyframes_hold_then_jump() {
    let a = anims(
        r#"{"format_version": "1.8.0", "animations": {"a": {"animation_length": 1.0, "bones": {
            "b": {"position": {"0.0": [0, 0, 0], "1.0": {"vector": [0, 10, 0], "lerp_mode": "step"}}}
        }}}}"#,
    );
    let m = model_with(&["b"]);
    let y = |t| sample(&a, "a", &m, "b", t).translation.y;
    assert!(y(0.0).abs() < 1e-5);
    assert!(y(0.25).abs() < 1e-5, "first half holds the start");
    assert!(y(0.49).abs() < 1e-5);
    assert!(
        (y(0.75) - 5.0).abs() < 1e-5,
        "two steps: halfway after the middle"
    );
    assert!((y(1.0) - 10.0).abs() < 1e-5);
}

#[test]
fn catmull_rom_keyframes_follow_the_spline_through_neighbours() {
    let a = anims(
        r#"{"format_version": "1.8.0", "animations": {"a": {"animation_length": 3.0, "bones": {
            "b": {"position": {
                "0.0": [0, 0, 0],
                "1.0": {"vector": [0, 10, 0], "lerp_mode": "catmullrom"},
                "2.0": {"vector": [0, 20, 0], "lerp_mode": "catmullrom"},
                "3.0": {"vector": [0, 0, 0], "lerp_mode": "catmullrom"}
            }}
        }}}}"#,
    );
    let m = model_with(&["b"]);
    let y = |t| f64::from(sample(&a, "a", &m, "b", t).translation.y);
    // Keyframe 1 (0 -> 10): p0 is its own start (fewer than two before it), p3 the next end.
    let want1 = 0.5 * (10.0 * 0.5 + (40.0 - 20.0) * 0.25 + (-30.0 + 20.0) * 0.125);
    assert!((y(0.5) - want1).abs() < 1e-4, "{} != {want1}", y(0.5));
    assert!((y(0.5) - 4.375).abs() < 1e-4);
    // Keyframe 2 (10 -> 20): p0 is keyframe 0's end, p3 keyframe 3's end.
    let want2 = geckolib_core::animation::easing::catmull_rom_spline(0.5, 0.0, 10.0, 20.0, 0.0);
    assert!((y(1.5) - want2).abs() < 1e-4, "{} != {want2}", y(1.5));
    assert!((y(1.5) - 16.875).abs() < 1e-4);
    // On the keyframes themselves the spline passes through the values.
    assert!((y(1.0) - 10.0).abs() < 1e-4);
    assert!((y(2.0) - 20.0).abs() < 1e-4);
}

#[test]
fn pre_and_post_keyframes_make_a_jump() {
    let a = anims(
        r#"{"format_version": "1.8.0", "animations": {"a": {"animation_length": 2.0, "bones": {
            "b": {"position": {
                "0.0": [0, 0, 0],
                "1.0": {"pre": [0, 5, 0], "post": [0, 20, 0]},
                "2.0": [0, 20, 0]
            }}
        }}}}"#,
    );
    let m = model_with(&["b"]);
    let y = |t| sample(&a, "a", &m, "b", t).translation.y;
    assert!((y(0.5) - 2.5).abs() < 1e-4, "towards pre: {}", y(0.5));
    assert!((y(0.99) - 4.95).abs() < 1e-3, "just before: {}", y(0.99));
    assert!(
        (y(1.01) - 20.0).abs() < 1e-3,
        "just after the jump: {}",
        y(1.01)
    );
    assert!((y(1.5) - 20.0).abs() < 1e-4);
}

#[test]
fn rotation_keyframes_are_radians_with_x_and_y_negated() {
    let a = anims(
        r#"{"format_version": "1.8.0", "animations": {"a": {"animation_length": 1.0, "bones": {
            "b": {"rotation": [30, 45, 60]}
        }}}}"#,
    );
    let m = model_with(&["b"]);
    let r = sample(&a, "a", &m, "b", 0.0).rotation;
    assert!((r.x + 30f32.to_radians()).abs() < 1e-5);
    assert!((r.y + 45f32.to_radians()).abs() < 1e-5);
    assert!((r.z - 60f32.to_radians()).abs() < 1e-5);
}

const LINEAR_ONE_SECOND: &str = r#"{"format_version": "1.8.0", "animations": {
    "a": {"animation_length": 1.0, "loop": true, "bones": {
        "b": {"position": {"0.0": [0, 0, 0], "1.0": [0, 10, 0]}}}},
    "hold": {"animation_length": 1.0, "loop": "hold_on_last_frame", "bones": {
        "b": {"position": {"0.0": [0, 0, 0], "1.0": [0, 10, 0]}}}},
    "once": {"animation_length": 1.0, "bones": {
        "b": {"position": {"0.0": [0, 0, 0], "1.0": [0, 10, 0]}}}}
}}"#;

/// Run a controller playing `raw` from tick 0, one frame a tick as a game draws it, and return
/// bone `b`'s y at each tick of `ages` (`None` once the controller animates no bones).
///
/// One frame a tick matters: like GeckoLib, a controller clamps its timeline to the stage's end
/// before it loops, so a single jump past the end restarts the loop at 0 rather than carrying
/// the overshoot.
fn play(raw: RawAnimation, ages: &[f64]) -> Vec<Option<f32>> {
    let a = anims(LINEAR_ONE_SECOND);
    let m = model_with(&["b"]);
    let mut c = AnimationController::new("main", 0, move |t| t.set_and_continue(raw.clone()));
    let rs = GeoRenderState::new(0.0, 0.0, 0);
    let last = ages.iter().copied().fold(0.0, f64::max) as u32;
    let mut out = Vec::new();
    for tick in 0..=last {
        let age = f64::from(tick);
        let y = c
            .extract_state(age, 0.0, 0.0, false, &rs, HashMap::new(), |n| {
                a.get(n).cloned()
            })
            .map(|st| {
                let mut s = BoneSnapshots::from_model(&m);
                AnimationProcessor::apply_controller_state(&st, &mut s);
                s.get("b").unwrap().translation.y
            });
        if ages.contains(&age) {
            out.push(y);
        }
    }
    out
}

fn close(got: Option<f32>, want: f32) -> bool {
    got.is_some_and(|g| (g - want).abs() < 1e-3)
}

#[test]
fn loop_type_loop_wraps_around() {
    let ys = play(
        RawAnimation::begin().then_loop("once"),
        &[0.0, 10.0, 30.0, 50.0],
    );
    assert!(close(ys[1], 5.0), "{ys:?}");
    assert!(
        close(ys[2], 5.0),
        "1.5 s into a 1 s loop is halfway: {ys:?}"
    );
    assert!(close(ys[3], 5.0), "{ys:?}");
}

#[test]
fn loop_type_default_uses_the_files_loop_flag() {
    // "a" says `"loop": true` in its file.
    let ys = play(
        RawAnimation::begin().then("a", LoopType::Default),
        &[0.0, 30.0],
    );
    assert!(close(ys[1], 5.0), "{ys:?}");
    // "hold" says `"loop": "hold_on_last_frame"`.
    let ys = play(
        RawAnimation::begin().then("hold", LoopType::Default),
        &[0.0, 30.0, 60.0],
    );
    assert!(close(ys[1], 10.0) && close(ys[2], 10.0), "{ys:?}");
}

#[test]
fn loop_type_hold_on_last_frame_stays_at_the_end() {
    let ys = play(
        RawAnimation::begin().then_play_and_hold("once"),
        &[0.0, 10.0, 30.0, 100.0],
    );
    assert!(close(ys[1], 5.0), "{ys:?}");
    assert!(close(ys[2], 10.0) && close(ys[3], 10.0), "{ys:?}");
}

#[test]
fn loop_type_play_once_stops_animating_after_the_end() {
    let ys = play(
        RawAnimation::begin().then_play("a"),
        &[0.0, 10.0, 30.0, 60.0],
    );
    assert!(close(ys[1], 5.0), "{ys:?}");
    // Past its end a play-once animation no longer poses the bone.
    assert!(ys[3].is_none_or(|y| y.abs() < 1e-3), "{ys:?}");
}

#[test]
fn loop_type_wire_and_file_names() {
    assert_eq!(LoopType::from_name("true"), LoopType::Loop);
    assert_eq!(LoopType::from_name("false"), LoopType::PlayOnce);
    assert_eq!(
        LoopType::from_name("HOLD_ON_LAST_FRAME"),
        LoopType::HoldOnLastFrame
    );
    assert_eq!(LoopType::from_wire("play_once"), LoopType::PlayOnce);
    assert_eq!(
        LoopType::from_wire("LOOP"),
        LoopType::PlayOnce,
        "wire lookup is case-sensitive"
    );
    for lt in [
        LoopType::Default,
        LoopType::PlayOnce,
        LoopType::HoldOnLastFrame,
        LoopType::Loop,
    ] {
        assert_eq!(LoopType::from_wire(lt.wire_id()), lt);
    }
}
