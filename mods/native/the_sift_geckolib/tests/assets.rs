//! The shipped Sift assets against the converted renderers: every geometry and animation file
//! parses, every animation a controller can ask for exists, and every animation samples to
//! finite bone transforms.

use geckolib::core::{
    AnimationController, AnimationPoint, AnimationProcessor, BakedAnimations, BakedGeoModel,
    BoneSnapshots, ControllerState, GeoRenderState, LoopType, parse_animations_json,
    parse_geometry_json,
};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use the_sift_geckolib::entities::{self, singer};
use the_sift_geckolib::facts::{EntityFacts, FrameFacts, Synced};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/the_sift/geckolib");

fn files(dir: &str, suffix: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![Path::new(ROOT).join(dir)];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else if p.to_string_lossy().ends_with(suffix) {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

fn geo(name: &str) -> BakedGeoModel {
    let p = Path::new(ROOT).join(format!("models/entity/{name}.geo.json"));
    parse_geometry_json(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn anims(name: &str) -> BakedAnimations {
    let p = Path::new(ROOT).join(format!("animations/entity/{name}.animation.json"));
    parse_animations_json(&std::fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn every_geometry_and_animation_file_parses() {
    let models = files("models", ".geo.json");
    let animations = files("animations", ".animation.json");
    assert_eq!((models.len(), animations.len()), (16, 16));
    for p in models {
        parse_geometry_json(&std::fs::read_to_string(&p).unwrap())
            .unwrap_or_else(|e| panic!("{}: {e}", p.display()));
    }
    for p in animations {
        let a = parse_animations_json(&std::fs::read_to_string(&p).unwrap())
            .unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        assert!(!a.animations.is_empty(), "{}", p.display());
    }
}

/// Each registered type: its controllers, the source of its module (for the static name check)
/// and the model/animation files it draws with.
struct Row {
    entity_type: &'static str,
    controllers: fn() -> Vec<AnimationController>,
    source: &'static str,
    files: &'static [&'static str],
    /// Names the module uses only for the other files (the Blub's antennae and variant idle,
    /// gated on `getVisualVariant() != DEFAULT`, are not in the default `blub` file; the Meadows
    /// blub never flaps its ears).
    not_in: &'static [(&'static str, &'static [&'static str])],
}

/// What a frame of `file` can be: the Blub draws the file of its visual variant.
fn draws_file(entity_type: &str, file: &str, f: &FrameFacts) -> bool {
    entity_type != "the_sift:blub" || entities::blub::visual_variant(f).suffix() == &file[4..]
}

const BLUB_VARIANT_ONLY: &[&str] = &[
    "antennae_flapping",
    "antennae_hopping",
    "antennae_idle",
    "variant_idle",
];

fn expected(row: &Row, file: &str) -> BTreeSet<String> {
    let mut names = names_in_source(row.source);
    for (f, skip) in row.not_in {
        if *f == file {
            for n in *skip {
                names.remove(*n);
            }
        }
    }
    names
}

fn rows() -> Vec<Row> {
    use entities::*;
    macro_rules! src {
        ($f:literal) => {
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/src/entities/", $f))
        };
    }
    vec![
        Row {
            entity_type: "the_sift:singer",
            controllers: singer::controllers,
            source: src!("singer.rs"),
            files: &["singer"],
            not_in: &[],
        },
        Row {
            entity_type: "the_sift:echo_golem",
            controllers: echo_golem::controllers,
            source: src!("echo_golem.rs"),
            files: &["echo_golem"],
            not_in: &[],
        },
        Row {
            entity_type: "the_sift:blub",
            controllers: blub::controllers,
            source: src!("blub.rs"),
            files: &["blub", "blub_carapace", "blub_meadows"],
            not_in: &[("blub", BLUB_VARIANT_ONLY), ("blub_meadows", &["flapping"])],
        },
        Row {
            entity_type: "the_sift:seedling",
            controllers: seedling::controllers,
            source: src!("seedling.rs"),
            files: &["seedling"],
            not_in: &[],
        },
        Row {
            entity_type: "the_sift:scavenger",
            controllers: scavenger::controllers,
            source: src!("scavenger.rs"),
            files: &["scavenger"],
            not_in: &[],
        },
        Row {
            entity_type: "the_sift:monarch",
            controllers: monarch::controllers,
            source: src!("monarch.rs"),
            files: &["monarch"],
            not_in: &[],
        },
        Row {
            entity_type: "the_sift:stalker",
            controllers: stalker::controllers,
            source: src!("stalker.rs"),
            files: &["stalker"],
            not_in: &[],
        },
        Row {
            entity_type: "the_sift:nuzzle",
            controllers: nuzzle::controllers,
            source: src!("nuzzle.rs"),
            files: &["nuzzle"],
            not_in: &[],
        },
        Row {
            entity_type: "the_sift:slabber",
            controllers: slabber::controllers,
            source: src!("slabber.rs"),
            files: &["slabber"],
            not_in: &[],
        },
        Row {
            entity_type: "the_sift:nester",
            controllers: nester::controllers,
            source: src!("nester.rs"),
            files: &["nester"],
            not_in: &[],
        },
        Row {
            entity_type: "the_sift:pollinator",
            controllers: pollinator::controllers,
            source: src!("pollinator.rs"),
            files: &["pollinator"],
            not_in: &[],
        },
        Row {
            entity_type: "projectiles",
            controllers: projectiles::controllers,
            source: src!("projectiles.rs"),
            files: &["pollinator_projectile"],
            not_in: &[],
        },
    ]
}

/// The animation names a module's source passes to `looped`, `play` or `hold`.
fn names_in_source(src: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for call in ["looped(\"", "play(\"", "hold(\""] {
        for (i, _) in src.match_indices(call) {
            let rest = &src[i + call.len()..];
            if let Some(end) = rest.find('"') {
                out.insert(rest[..end].to_owned());
            }
        }
    }
    out
}

#[test]
fn every_animation_named_in_a_converted_module_exists() {
    for row in rows() {
        assert!(
            !names_in_source(row.source).is_empty(),
            "{}",
            row.entity_type
        );
        for file in row.files {
            let a = anims(file);
            for n in &expected(&row, file) {
                assert!(
                    a.get(n).is_some(),
                    "{}: {file} has no animation {n}",
                    row.entity_type
                );
            }
        }
    }
}

/// A small deterministic generator.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as u32
    }
    fn one_in(&mut self, n: u32) -> bool {
        self.next().is_multiple_of(n)
    }
    fn pick<T: Copy>(&mut self, xs: &[T]) -> T {
        xs[self.next() as usize % xs.len()]
    }
}

/// Facts with every synched index from 0 to 22 set to a random value of a random type.
fn random_facts(rng: &mut Lcg, tick: i64) -> FrameFacts {
    let mut e = EntityFacts::default();
    for i in 0u8..=22 {
        let v = match rng.next() % 4 {
            0 => Synced::Bool(rng.one_in(2)),
            1 => Synced::Int(rng.pick(&[-1, 0, 1, 2, 3, 4, 5, 10, 12, 13, 150, 320])),
            2 => Synced::Byte(rng.next() as u8),
            _ => Synced::Float(rng.pick(&[0.0, 0.5, 4.0, 20.0])),
        };
        e.synced.insert(i, (v, tick - i64::from(rng.next() % 40)));
    }
    e.navigating = rng.one_in(2);
    e.first_passenger_is_blub = rng.one_in(5);
    e.vehicle_is_blub = rng.one_in(5);
    e.custom_name = rng
        .pick(&[None, Some("Mielon"), Some("jeb_")])
        .map(str::to_owned);
    e.max_health = Some(20.0);
    e.tick_count = tick;
    FrameFacts {
        h_dist_sqr: rng.pick(&[0.0, 0.0005, 0.001, 0.0015, 0.003, 0.05]),
        motion_known: true,
        on_ground: rng.one_in(2),
        jumping: rng.one_in(3),
        frame: geckolib::Frame {
            age: tick as f32,
            ..geckolib::Frame::default()
        },
        facts: Some(Arc::new(e)),
    }
}

/// Drive every controller through many random states (and every triggerable animation), and
/// check that each animation it asks for is in the type's file.
#[test]
fn every_animation_a_controller_asks_for_exists() {
    let triggers = [
        "happy",
        "claw",
        "shoot",
        "split",
        "wing_guard",
        "bite",
        "attack",
        "ram",
    ];
    for row in rows() {
        for file in row.files {
            let a = anims(file);
            let mut asked = BTreeSet::new();
            let mut missing = BTreeSet::new();
            let mut controllers = (row.controllers)();
            let mut rng = Lcg(0x51F7 ^ row.entity_type.len() as u64);
            for step in 0..600i64 {
                let tick = 100 + step;
                let mut facts = random_facts(&mut rng, tick);
                while !draws_file(row.entity_type, file, &facts) {
                    facts = random_facts(&mut rng, tick);
                }
                let mut rs = GeoRenderState::new(tick as f64, 0.0, 0);
                rs.set_animatable(Arc::new(facts));
                if step % 20 == 10 {
                    let t = triggers[(step / 20) as usize % triggers.len()];
                    for c in &mut controllers {
                        c.trigger_animation(t, tick as f64);
                    }
                }
                for c in &mut controllers {
                    let moving = rng.one_in(2);
                    let cs = c.extract_state(
                        tick as f64,
                        100.0,
                        0.0,
                        moving,
                        &rs,
                        HashMap::new(),
                        |n| {
                            asked.insert(n.to_owned());
                            let got = a.get(n).cloned();
                            if got.is_none() {
                                missing.insert(n.to_owned());
                            }
                            got
                        },
                    );
                    if let Some(cs) = cs {
                        let model = geo(file);
                        let mut snaps = BoneSnapshots::from_model(&model);
                        AnimationProcessor::apply_controller_state(&cs, &mut snaps);
                        assert_finite(&snaps, row.entity_type);
                    }
                }
            }
            assert!(
                missing.is_empty(),
                "{} ({file}) asks for missing {missing:?}",
                row.entity_type
            );
            // Everything the module names is reached by some state or trigger.
            let named = expected(&row, file);
            let unreached: Vec<_> = named.difference(&asked).collect();
            assert!(
                unreached.is_empty(),
                "{} ({file}) never asked for {unreached:?}",
                row.entity_type
            );
        }
    }
}

fn assert_finite(snaps: &BoneSnapshots, what: &str) {
    for (name, s) in snaps.iter() {
        let ok = s.rotation.is_finite() && s.translation.is_finite() && s.scale.is_finite();
        assert!(ok, "{what}: bone {name} {s:?}");
    }
}

/// Every animation of every file, sampled outside any controller at the start, a quarter, a
/// half, the end and past the end.
#[test]
fn every_animation_samples_to_finite_transforms() {
    let mut count = 0;
    for p in files("animations/entity", ".animation.json") {
        let stem = p
            .file_name()
            .unwrap()
            .to_string_lossy()
            .replace(".animation.json", "");
        let model = geo(&stem);
        let a = anims(&stem);
        for (name, anim) in &a.animations {
            let len = if anim.length.is_finite() && anim.length < 1e6 {
                anim.length
            } else {
                1.0
            };
            for t in [0.0, len * 0.25, len * 0.5, len, len + 0.5] {
                let state = ControllerState {
                    animation_point: AnimationPoint::create(
                        Arc::clone(anim),
                        None,
                        LoopType::Default,
                        t,
                    ),
                    prev_animation_point: None,
                    transition_time: -1.0,
                    transition_ticks: 0,
                    additive: false,
                    easing_override: None,
                    query_values: HashMap::new(),
                };
                let mut snaps = BoneSnapshots::from_model(&model);
                AnimationProcessor::apply_controller_state(&state, &mut snaps);
                assert_finite(&snaps, &format!("{stem}/{name}@{t}"));
            }
            count += 1;
        }
    }
    assert!(count > 60, "{count}");
}

/// The Singer's hard-coded timings are `SingerAnimationTimings.load()` of the shipped file.
#[test]
fn singer_timings_match_the_shipped_file() {
    let a = anims("singer");
    let len = |n: &str| a.get(n).map(|x| x.length);
    assert_eq!(singer::ticks_for(len("appear")), singer::APPEAR_TICKS);
    assert_eq!(singer::ticks_for(len("sing")), singer::SING_TICKS);
    assert_eq!(singer::ticks_for(len("disappear")), singer::DISAPPEAR_TICKS);
}

/// One row per type, the renderers build, every texture a renderer names is shipped.
#[test]
fn registration_rows_and_textures() {
    let all = entities::all();
    assert_eq!(all.len(), 16);
    let types: BTreeSet<_> = all.iter().map(|r| r.entity_type).collect();
    assert_eq!(types.len(), 16);
    for r in &all {
        let _ = (r.build)();
    }
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/");
    let mut textures = BTreeSet::new();
    for src in rows().iter().map(|r| r.source).chain([include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/entities/projectiles.rs"
    ))]) {
        for (i, _) in src.match_indices("\"textures/entity/") {
            let rest = &src[i + 1..];
            textures.insert(rest[..rest.find('"').unwrap()].to_owned());
        }
    }
    assert!(textures.len() > 20, "{textures:?}");
    for t in textures {
        let p = format!("{root}assets/the_sift/{t}");
        let bytes = std::fs::read(&p).unwrap_or_else(|_| panic!("missing {p}"));
        assert_eq!(&bytes[1..4], b"PNG", "{p}");
    }
}
