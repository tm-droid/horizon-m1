//! Byte-exact round trips for GeckoLib 26.3's 12 clientbound payloads.
//!
//! Each expected body is written out by hand from the packet's `StreamCodec.composite` field
//! order (see the wire table in the plan), not produced by the encoder under test.

use geckolib_core::net::*;
use geckolib_core::{LoopType, RawAnimation};

/// A `STRING_UTF8`: VarInt byte length (all strings here are under 128 bytes), then the bytes.
fn s(text: &str) -> Vec<u8> {
    assert!(text.len() < 128);
    let mut out = vec![text.len() as u8];
    out.extend_from_slice(text.as_bytes());
    out
}

fn cat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

/// BlockPos (1, 64, -2) as `BlockPos.asLong`, big-endian.
const POS: [i32; 3] = [1, 64, -2];
fn pos_bytes() -> Vec<u8> {
    let x = 1i64 << 38;
    let z = ((-2i64) & ((1 << 26) - 1)) << 12;
    let y = 64i64;
    (x | z | y).to_be_bytes().to_vec()
}

/// VarLong 300 = 0xAC 0x02.
const INSTANCE: i64 = 300;
const INSTANCE_BYTES: [u8; 2] = [0xAC, 0x02];
const SYNCABLE: &str = "com.example.item.DrillItem";

fn walk_then_hold() -> RawAnimation {
    RawAnimation::begin()
        .then_loop("walk")
        .then_wait(5)
        .then_play_and_hold("attack")
}

/// The RawAnimation above as Java writes it: count, then (name, loop type id, wait ticks).
fn walk_then_hold_bytes() -> Vec<u8> {
    cat(&[
        &[3],
        &s("walk"),
        &s("loop"),
        &[0],
        &s("internal.wait"),
        &s("false"),
        &[5],
        &s("attack"),
        &s("hold_on_last_frame"),
        &[0],
    ])
}

fn check(payload: Payload, channel: &str, expected: Vec<u8>) {
    assert_eq!(payload.channel(), channel);
    assert_eq!(payload.encode(), expected, "encode {channel}");
    assert_eq!(
        Payload::decode(channel, &expected).as_ref(),
        Ok(&payload),
        "decode {channel}"
    );
    // A byte left over is refused, as vanilla refuses a payload it does not read fully.
    let mut longer = expected.clone();
    longer.push(0);
    assert_eq!(
        Payload::decode(channel, &longer),
        Err(DecodeError::Trailing(1))
    );
    // Every proper prefix is refused.
    for cut in 0..expected.len() {
        assert!(
            Payload::decode(channel, &expected[..cut]).is_err(),
            "{channel} cut at {cut}"
        );
    }
}

fn entity(replaced: bool) -> Target {
    Target::Entity {
        entity_id: 300,
        replaced,
    }
}
const ENTITY_300: [u8; 2] = [0xAC, 0x02];

#[test]
fn wait_stage_name_matches_java() {
    // The wire table's RawAnimation fixture depends on the wait stage's name and loop type.
    let raw = RawAnimation::begin().then_wait(5);
    let stage = &raw.stages()[0];
    assert_eq!(stage.animation_name, "internal.wait");
    assert_eq!(stage.loop_type, LoopType::PlayOnce);
    assert_eq!(stage.wait_ticks, 5);
}

#[test]
fn entity_anim_trigger() {
    let p = Payload {
        target: entity(true),
        action: Action::Trigger {
            controller: Some("main".into()),
            anim: "attack".into(),
        },
    };
    check(
        p,
        ENTITY_ANIM_TRIGGER,
        cat(&[&ENTITY_300, &[1], &[1], &s("main"), &s("attack")]),
    );
    let p = Payload {
        target: entity(false),
        action: Action::Trigger {
            controller: None,
            anim: "roar".into(),
        },
    };
    check(
        p,
        ENTITY_ANIM_TRIGGER,
        cat(&[&ENTITY_300, &[0], &[0], &s("roar")]),
    );
}

#[test]
fn stop_triggered_entity_anim() {
    let p = Payload {
        target: entity(false),
        action: Action::StopTriggered {
            controller: Some("main".into()),
            anim: None,
        },
    };
    check(
        p,
        STOP_TRIGGERED_ENTITY_ANIM,
        cat(&[&ENTITY_300, &[0], &[1], &s("main"), &[0]]),
    );
    let p = Payload {
        target: entity(true),
        action: Action::StopTriggered {
            controller: None,
            anim: Some("roar".into()),
        },
    };
    check(
        p,
        STOP_TRIGGERED_ENTITY_ANIM,
        cat(&[&ENTITY_300, &[1], &[0], &[1], &s("roar")]),
    );
}

#[test]
fn stateless_entity_play_anim() {
    let p = Payload {
        target: entity(false),
        action: Action::StatelessPlay(walk_then_hold()),
    };
    check(
        p,
        STATELESS_ENTITY_PLAY_ANIM,
        cat(&[&ENTITY_300, &[0], &walk_then_hold_bytes()]),
    );
}

#[test]
fn stateless_entity_stop_anim() {
    let p = Payload {
        target: entity(true),
        action: Action::StatelessStop("walk".into()),
    };
    check(
        p,
        STATELESS_ENTITY_STOP_ANIM,
        cat(&[&ENTITY_300, &[1], &s("walk")]),
    );
}

#[test]
fn blockentity_anim_trigger() {
    let p = Payload {
        target: Target::BlockEntity { pos: POS },
        action: Action::Trigger {
            controller: Some("lid".into()),
            anim: "open".into(),
        },
    };
    check(
        p,
        BLOCK_ENTITY_ANIM_TRIGGER,
        cat(&[&pos_bytes(), &[1], &s("lid"), &s("open")]),
    );
}

#[test]
fn stop_triggered_blockentity_anim() {
    let p = Payload {
        target: Target::BlockEntity { pos: POS },
        action: Action::StopTriggered {
            controller: None,
            anim: None,
        },
    };
    check(
        p,
        STOP_TRIGGERED_BLOCK_ENTITY_ANIM,
        cat(&[&pos_bytes(), &[0], &[0]]),
    );
}

#[test]
fn stateless_block_entity_play_anim() {
    let p = Payload {
        target: Target::BlockEntity { pos: POS },
        action: Action::StatelessPlay(walk_then_hold()),
    };
    check(
        p,
        STATELESS_BLOCK_ENTITY_PLAY_ANIM,
        cat(&[&pos_bytes(), &walk_then_hold_bytes()]),
    );
}

#[test]
fn stateless_block_entity_stop_anim() {
    let p = Payload {
        target: Target::BlockEntity { pos: POS },
        action: Action::StatelessStop("open".into()),
    };
    check(
        p,
        STATELESS_BLOCK_ENTITY_STOP_ANIM,
        cat(&[&pos_bytes(), &s("open")]),
    );
}

fn singleton() -> Target {
    Target::Singleton {
        syncable_id: SYNCABLE.into(),
        instance_id: INSTANCE,
    }
}

#[test]
fn singleton_anim_trigger() {
    let p = Payload {
        target: singleton(),
        action: Action::Trigger {
            controller: Some("drill".into()),
            anim: "spin".into(),
        },
    };
    check(
        p,
        SINGLETON_ANIM_TRIGGER,
        cat(&[&s(SYNCABLE), &INSTANCE_BYTES, &[1], &s("drill"), &s("spin")]),
    );
}

#[test]
fn stop_triggered_singleton_anim() {
    let p = Payload {
        target: singleton(),
        action: Action::StopTriggered {
            controller: Some("drill".into()),
            anim: Some("spin".into()),
        },
    };
    check(
        p,
        STOP_TRIGGERED_SINGLETON_ANIM,
        cat(&[
            &s(SYNCABLE),
            &INSTANCE_BYTES,
            &[1],
            &s("drill"),
            &[1],
            &s("spin"),
        ]),
    );
}

#[test]
fn stateless_singleton_play_anim() {
    let p = Payload {
        target: singleton(),
        action: Action::StatelessPlay(walk_then_hold()),
    };
    check(
        p,
        STATELESS_SINGLETON_PLAY_ANIM,
        cat(&[&s(SYNCABLE), &INSTANCE_BYTES, &walk_then_hold_bytes()]),
    );
}

#[test]
fn stateless_singleton_stop_anim() {
    let p = Payload {
        target: singleton(),
        action: Action::StatelessStop("spin".into()),
    };
    check(
        p,
        STATELESS_SINGLETON_STOP_ANIM,
        cat(&[&s(SYNCABLE), &INSTANCE_BYTES, &s("spin")]),
    );
}

#[test]
fn all_twelve_channels_are_distinct_and_classified() {
    let mut seen = std::collections::HashSet::new();
    for ch in ALL_CHANNELS {
        assert!(seen.insert(ch));
        assert!(ch.starts_with("geckolib:"));
        // Every channel decodes something (or fails on content), never as an unknown channel.
        assert_ne!(
            Payload::decode(ch, &[]),
            Err(DecodeError::UnknownChannel(ch.into())),
        );
    }
    assert_eq!(
        Payload::decode("geckolib:nope", &[]),
        Err(DecodeError::UnknownChannel("geckolib:nope".into()))
    );
}

#[test]
fn primitive_edges() {
    // Java reads any non-zero byte as true.
    let body = cat(&[&ENTITY_300, &[7], &[0], &s("x")]);
    let p = Payload::decode(ENTITY_ANIM_TRIGGER, &body).unwrap();
    assert_eq!(p.target, entity(true));
    // A negative entity id is a 5-byte VarInt.
    let p = Payload {
        target: Target::Entity {
            entity_id: -1,
            replaced: false,
        },
        action: Action::StatelessStop("x".into()),
    };
    let bytes = p.encode();
    assert_eq!(&bytes[..5], &[0xFF, 0xFF, 0xFF, 0xFF, 0x0F]);
    assert_eq!(Payload::decode(STATELESS_ENTITY_STOP_ANIM, &bytes), Ok(p));
    // A 6-byte VarInt is refused.
    assert_eq!(
        Payload::decode(
            STATELESS_ENTITY_STOP_ANIM,
            &[0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x01]
        ),
        Err(DecodeError::VarIntTooLong)
    );
    // Negative VarLong instance ids round-trip in 10 bytes.
    let p = Payload {
        target: Target::Singleton {
            syncable_id: "A".into(),
            instance_id: i64::MIN,
        },
        action: Action::StatelessStop("x".into()),
    };
    let bytes = p.encode();
    assert_eq!(bytes.len(), 2 + 10 + 2);
    assert_eq!(
        Payload::decode(STATELESS_SINGLETON_STOP_ANIM, &bytes),
        Ok(p)
    );
    // Extreme block positions round-trip through BlockPos.asLong.
    for pos in [
        [-33_554_432, -2048, 33_554_431],
        [33_554_431, 2047, -33_554_432],
        [0, 0, 0],
    ] {
        assert_eq!(block_pos_from_long(block_pos_as_long(pos)), pos);
    }
    // A negative string length is refused.
    assert_eq!(
        Payload::decode(
            STATELESS_ENTITY_STOP_ANIM,
            &cat(&[&[1, 0], &[0xFF, 0xFF, 0xFF, 0xFF, 0x0F]])
        ),
        Err(DecodeError::NegativeLength)
    );
    // Multi-byte UTF-8 counts bytes in the length prefix.
    let p = Payload {
        target: entity(false),
        action: Action::StatelessStop("é".into()),
    };
    assert_eq!(p.encode(), cat(&[&ENTITY_300, &[0], &[2, 0xC3, 0xA9]]));
}
