use geckolib_core::*;
use std::collections::HashMap;
#[test]
fn probe() {
    let geo = parse_geometry_json(include_str!("fixtures/drake.geo.json")).unwrap();
    let anims = parse_animations_json(include_str!("fixtures/drake.animation.json")).unwrap();
    let mut c = AnimationController::new("main", 0, |t| {
        t.set_and_continue(RawAnimation::begin().then_loop("misc.idle"))
    });
    let rs = GeoRenderState::new(0.0, 0.0, 0);
    for age in [0.0, 5.0, 10.0, 15.0, 20.0, 30.0, 45.0] {
        let st = c
            .extract_state(age, 0.0, 0.0, false, &rs, HashMap::new(), |n| {
                anims.get(n).cloned()
            })
            .unwrap();
        let mut s = BoneSnapshots::from_model(&geo);
        AnimationProcessor::apply_controller_state(&st, &mut s);
        for b in ["head", "body", "tail"] {
            let x = s.get(b).unwrap();
            println!(
                "{age} {b} rot={:?} deg={:?} pos={:?} scale={:?}",
                x.rotation,
                x.rotation * 57.29578,
                x.translation,
                x.scale
            );
        }
    }
}
