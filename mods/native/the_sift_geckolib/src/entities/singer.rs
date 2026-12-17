//! Singer: `SingerRenderer` / `SingerModel` / `SingerSoulBlockLayer` / `SingerEntity` with its
//! `SingerAnimationController` (a phase-locked controller) and `SingerAnimationTimings`.

use super::{SiftRenderer, attach, base, facts_of, looped, play, state_facts};
use crate::facts::{FrameFacts, index};
use geckolib::{
    AnimationController, FULL_BRIGHT, Frame, GeoEntityHooks, GeoLayer, GeoRenderState, PlayState,
};
use mod_api::BlockKey;
use std::sync::{Arc, Mutex, PoisonError};

/// `SingerAnimationTimings.load()` from the shipped `singer.animation.json`:
/// `max(1, ceil(max(0.05, animation_length) * 20))` for `appear` (7.375 s), `sing`
/// (8.0417 s) and `disappear` (5 s). The asset test checks these against the file.
pub const APPEAR_TICKS: i32 = 148;
/// See [`APPEAR_TICKS`].
pub const SING_TICKS: i32 = 161;
/// See [`APPEAR_TICKS`].
pub const DISAPPEAR_TICKS: i32 = 100;

/// `SingerAnimationTimings.ticksFor` for an animation length in seconds.
pub fn ticks_for(length: Option<f64>) -> i32 {
    let len = length.map_or(1.0, |l| l.max(0.05));
    ((len * 20.0).ceil() as i32).max(1)
}

/// `SingerEntity.SoulEventPhase`, by ordinal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoulEventPhase {
    /// 0.
    Appear,
    /// 1.
    Approach,
    /// 2.
    Exchange,
    /// 3.
    Roaming,
    /// 4.
    Disappear,
    /// 5.
    Barter,
}

impl SoulEventPhase {
    /// `values()[clamp(i, 0, 5)]`.
    pub fn from_ordinal(i: i32) -> Self {
        match i.clamp(0, 5) {
            0 => Self::Appear,
            1 => Self::Approach,
            2 => Self::Exchange,
            3 => Self::Roaming,
            4 => Self::Disappear,
            _ => Self::Barter,
        }
    }
}

/// `soulEventPhase()` (`DATA_SOUL_EVENT_PHASE`, INT, index 19).
pub fn soul_event_phase(f: &FrameFacts) -> SoulEventPhase {
    SoulEventPhase::from_ordinal(f.int(index::SINGER_SOUL_EVENT_PHASE))
}

/// `isSoulEventWalkingForAnimation`: horizontal motion squared above 0.0009, or the
/// navigation in progress.
pub fn soul_event_walking(f: &FrameFacts) -> bool {
    f.h_dist_sqr > 9.0e-4 || f.facts.as_ref().is_some_and(|e| e.navigating)
}

/// `sequencePhaseStart()`.
pub fn sequence_phase_start(sequence_tick: i32) -> i32 {
    if sequence_tick >= APPEAR_TICKS + SING_TICKS {
        APPEAR_TICKS + SING_TICKS
    } else if sequence_tick >= APPEAR_TICKS {
        APPEAR_TICKS
    } else {
        0
    }
}

fn changed_at(f: &FrameFacts, i: u8) -> i64 {
    f.facts.as_ref().and_then(|e| e.changed_at(i)).unwrap_or(0)
}

/// `sequenceAnimationTick()` on the client: the server's phase tick plus the client ticks since
/// it arrived (`soulSyncClientTick` / `sequenceSyncClientTick` are the `tickCount`s at which
/// `onSyncedDataUpdated` last saw those accessors), or -1 for no lock.
pub fn sequence_animation_tick(f: &FrameFacts) -> f64 {
    let tick_count = f.tick_count();
    if f.bool(index::SINGER_SOUL_EVENT) {
        return match soul_event_phase(f) {
            SoulEventPhase::Appear | SoulEventPhase::Exchange | SoulEventPhase::Disappear => {
                let sync = changed_at(f, index::SINGER_SOUL_EVENT_TICK)
                    .max(changed_at(f, index::SINGER_SOUL_EVENT_PHASE));
                (f.int(index::SINGER_SOUL_EVENT_TICK) as i64 + (tick_count - sync).max(0)) as f64
            }
            _ => -1.0,
        };
    }
    if !f.bool(index::SINGER_SEQUENCE_STARTED) {
        return -1.0;
    }
    let tick = f.int(index::SINGER_SEQUENCE_TICK);
    let sync = changed_at(f, index::SINGER_SEQUENCE_TICK);
    ((tick - sequence_phase_start(tick)) as i64 + (tick_count - sync).max(0)) as f64
}

/// `SingerEntity.registerControllers`: one `SingerAnimationController` `singer_sequence`
/// (0 ticks) locked to [`sequence_animation_tick`].
pub fn controllers() -> Vec<AnimationController> {
    let (sing, appear, disappear, receive) = (
        play("sing"),
        play("appear"),
        play("disappear"),
        play("receive_soul"),
    );
    let (walk, idle, barter_hold) = (looped("walk"), looped("idle"), looped("barter_hold"));
    let controller = AnimationController::new("singer_sequence", 0, move |t| {
        let f = facts_of(t);
        if f.bool(index::SINGER_SOUL_EVENT) {
            let walk_or_idle = if soul_event_walking(&f) { &walk } else { &idle };
            let anim = match soul_event_phase(&f) {
                SoulEventPhase::Appear => &appear,
                SoulEventPhase::Approach | SoulEventPhase::Roaming => walk_or_idle,
                SoulEventPhase::Exchange => &receive,
                SoulEventPhase::Barter if f.bool(index::SINGER_HOLDING_SOUL) => &barter_hold,
                SoulEventPhase::Barter => &idle,
                SoulEventPhase::Disappear => &disappear,
            };
            t.set_animation(anim.clone());
            return PlayState::Continue;
        }
        if !f.bool(index::SINGER_SEQUENCE_STARTED) {
            return PlayState::Stop;
        }
        let start = sequence_phase_start(f.int(index::SINGER_SEQUENCE_TICK));
        let anim = if start == 0 {
            &appear
        } else if start == APPEAR_TICKS {
            &sing
        } else {
            &disappear
        };
        t.set_animation(anim.clone());
        PlayState::Continue
    })
    .with_phase_sync(|state| sequence_animation_tick(&state_facts(state)));
    vec![controller]
}

/// `the_sift:soul_block`, looked up through the host each client tick until found (a
/// renderer has no host, and the block exists only where the engine knows The Sift's blocks).
static SOUL_BLOCK: Mutex<Option<BlockKey>> = Mutex::new(None);

/// The soul block's key, once known.
pub fn soul_block() -> Option<BlockKey> {
    *SOUL_BLOCK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Record the soul block's key (from `client_tick_post`).
pub fn set_soul_block(key: Option<BlockKey>) {
    *SOUL_BLOCK.lock().unwrap_or_else(PoisonError::into_inner) = key;
}

struct Hooks;

impl GeoEntityHooks for Hooks {
    fn extract(&self, frame: &Frame, state: &mut GeoRenderState) {
        attach(frame, state);
    }

    /// `SingerSoulBlockLayer`: while `isHoldingSoulBlock()` (index 21), the soul block at bone
    /// `held_soul`, scaled 1.75 before GeckoLib's block transform, at light 15728880.
    fn layers(&self, _: &Frame, state: &GeoRenderState, out: &mut Vec<GeoLayer>) {
        let f = state_facts(state);
        if !f.bool(index::SINGER_HOLDING_SOUL) {
            return;
        }
        if let Some(block) = soul_block() {
            out.push(GeoLayer::BlockOnBone {
                bone: "held_soul".to_owned(),
                block,
                pre_scale: 1.75,
                light: Some(FULL_BRIGHT),
            });
        }
    }
}

/// `the_sift:singer` (shadow radius 0).
pub fn renderer() -> SiftRenderer {
    SiftRenderer {
        entity_type: "the_sift:singer",
        shadow: "0",
        build: || {
            base(
                "entity/singer",
                "textures/entity/singer/singer.png",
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
    fn timings_and_phase_starts() {
        assert_eq!(ticks_for(Some(7.375)), APPEAR_TICKS);
        assert_eq!(ticks_for(Some(8.0417)), SING_TICKS);
        assert_eq!(ticks_for(Some(5.0)), DISAPPEAR_TICKS);
        assert_eq!(ticks_for(None), 20);
        assert_eq!(sequence_phase_start(0), 0);
        assert_eq!(sequence_phase_start(150), APPEAR_TICKS);
        assert_eq!(sequence_phase_start(400), APPEAR_TICKS + SING_TICKS);
        assert_eq!(SoulEventPhase::from_ordinal(9), SoulEventPhase::Barter);
    }
}
