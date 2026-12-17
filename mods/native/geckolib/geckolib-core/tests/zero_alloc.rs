//! The plan's hot-path rule (perf 4a): sampling bones every frame allocates nothing.
//!
//! A counting global allocator counts this thread's allocations, so tests running in parallel
//! do not disturb each other. 1,000 bones are sampled for 1,000 frames: steady playback with
//! linear, step, Catmull-Rom and Molang keyframes, then a transition from another animation.

use geckolib_core::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;

struct Counting;

thread_local! {
    static ALLOCS: Cell<u64> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.with(|c| c.set(c.get() + 1));
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.with(|c| c.set(c.get() + 1));
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCS.with(|c| c.set(c.get() + 1));
        unsafe { System.realloc(ptr, layout, new_size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn allocs() -> u64 {
    ALLOCS.with(Cell::get)
}

const BONES: usize = 1000;
const FRAMES: usize = 1000;

fn geometry() -> BakedGeoModel {
    let bones: Vec<String> = (0..BONES)
        .map(|i| {
            let parent = if i == 0 { String::new() } else { format!(r#""parent": "b{}","#, i - 1) };
            format!(r#"{{"name": "b{i}", {parent} "pivot": [0, {i}, 0], "cubes": [{{"origin": [-1, {i}, -1], "size": [2, 1, 2], "uv": [0, 0]}}]}}"#)
        })
        .collect();
    parse_geometry_json(&format!(
        r#"{{"format_version": "1.12.0", "minecraft:geometry": [{{
            "description": {{"identifier": "geometry.big", "texture_width": 64, "texture_height": 64}},
            "bones": [{}]}}]}}"#,
        bones.join(",")
    ))
    .unwrap()
}

fn animations() -> BakedAnimations {
    let bone = |i: usize| {
        let track = match i % 4 {
            0 => r#""rotation": {"0.0": [0, 0, 0], "1.0": [10, 20, 30], "2.0": [0, 0, 0]}"#.to_owned(),
            1 => r#""position": {"0.0": [0, 0, 0], "1.0": {"vector": [0, 4, 0], "lerp_mode": "step"}, "2.0": [0, 0, 0]}"#.to_owned(),
            2 => r#""rotation": {"0.0": [0, 0, 0], "0.5": {"vector": [0, 30, 0], "lerp_mode": "catmullrom"}, "1.5": {"vector": [0, -30, 0], "lerp_mode": "catmullrom"}, "2.0": {"vector": [0, 0, 0], "lerp_mode": "catmullrom"}}"#.to_owned(),
            _ => r#""rotation": [0, 0, "math.sin(query.anim_time * 180) * 15"], "scale": {"0.0": [1, 1, 1], "1.0": {"vector": [1.2, 1.2, 1.2], "easing": "easeInOutSine"}}"#.to_owned(),
        };
        format!(r#""b{i}": {{{track}}}"#)
    };
    let walk: Vec<String> = (0..BONES).map(bone).collect();
    let idle: Vec<String> = (0..BONES)
        .step_by(2)
        .map(|i| format!(r#""b{i}": {{"position": [0, 1, 0]}}"#))
        .collect();
    parse_animations_json(&format!(
        r#"{{"format_version": "1.8.0", "animations": {{
            "walk": {{"animation_length": 2.0, "loop": true, "bones": {{{}}}}},
            "idle": {{"animation_length": 1.0, "loop": true, "bones": {{{}}}}}
        }}}}"#,
        walk.join(","),
        idle.join(",")
    ))
    .unwrap()
}

fn state(
    point: AnimationPoint,
    prev: Option<AnimationPoint>,
    transition_time: f64,
) -> ControllerState {
    ControllerState {
        animation_point: point,
        prev_animation_point: prev,
        transition_time,
        transition_ticks: if transition_time >= 0.0 { 10 } else { 0 },
        additive: false,
        easing_override: None,
        query_values: HashMap::new(),
    }
}

#[test]
fn sampling_1000_bones_for_1000_frames_allocates_nothing() {
    let model = geometry();
    let anims = animations();
    let walk = Arc::clone(anims.get("walk").unwrap());
    let idle = Arc::clone(anims.get("idle").unwrap());
    let mut snaps = BoneSnapshots::from_model(&model);
    assert_eq!(snaps.len(), BONES);

    // Steady playback.
    let mut steady = state(
        AnimationPoint::create(Arc::clone(&walk), None, LoopType::Loop, 0.0),
        None,
        -1.0,
    );
    // Warm-up frame: the Molang evaluator's reusable stack grows once per thread.
    AnimationProcessor::apply_controller_state_with_life_time(&steady, &mut snaps, Some(0.0));

    let before = allocs();
    let mut checksum = 0.0f32;
    for frame in 0..FRAMES {
        let t = (frame as f64 * 0.05) % 2.0;
        steady.animation_point.advance_to(t);
        snaps.reset();
        AnimationProcessor::apply_controller_state_with_life_time(&steady, &mut snaps, Some(t));
        checksum += snaps.get_index(frame % BONES).unwrap().rotation.z;
    }
    let steady_allocs = allocs() - before;

    // A transition from idle into walk (blending the bones both animate, resetting the rest).
    let mut blend = state(
        AnimationPoint::create(Arc::clone(&walk), None, LoopType::Loop, 0.0),
        Some(AnimationPoint::create(
            Arc::clone(&idle),
            None,
            LoopType::Loop,
            0.3,
        )),
        0.0,
    );
    AnimationProcessor::apply_controller_state_with_life_time(&blend, &mut snaps, Some(0.0));
    let before = allocs();
    for frame in 0..FRAMES {
        blend.transition_time = (frame as f64 * 0.0005).min(0.5);
        snaps.reset();
        AnimationProcessor::apply_controller_state_with_life_time(&blend, &mut snaps, Some(0.0));
        checksum += snaps.get_index(frame % BONES).unwrap().translation.y;
    }
    let transition_allocs = allocs() - before;

    assert!(checksum.is_finite());
    assert_eq!(steady_allocs, 0, "steady sampling allocated");
    assert_eq!(transition_allocs, 0, "transition sampling allocated");
}

#[test]
fn the_counter_sees_allocations() {
    let before = allocs();
    let v: Vec<u64> = Vec::with_capacity(16);
    std::hint::black_box(&v);
    assert!(allocs() > before);
}
