//! What the renderers know about each entity beyond Horizon's `EntityRenderState`.
//!
//! The Sift's predicates read synched entity data, the entity's motion and a few other fields
//! that Horizon does not hand to a mod's renderer yet. The engine (or a content mod that sees
//! the packets) fills [`FactsStore`] by network id; the renderers read it each frame. With no
//! facts for an entity every predicate falls back to what the render state gives: moving comes
//! from `walkAnimationSpeed`, and every synched value reads as its Java default (false, 0).

use geckolib::{Frame, LivingFrame};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

/// One synched entity data value (`ClientboundSetEntityDataPacket`), as the serializers The
/// Sift's renderers read decode it.
#[derive(Clone, Debug, PartialEq)]
pub enum Synced {
    /// `EntityDataSerializers.BYTE`.
    Byte(u8),
    /// `INT`.
    Int(i32),
    /// `FLOAT`.
    Float(f32),
    /// `BOOLEAN`.
    Bool(bool),
}

/// What is known about one entity, by its network id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EntityFacts {
    /// Synched data by wire index, with the entity's `tickCount` when each value last changed.
    pub synced: HashMap<u8, (Synced, i64)>,
    /// `getDeltaMovement()`, blocks per tick.
    pub delta_movement: Option<[f64; 3]>,
    /// `onGround()`.
    pub on_ground: Option<bool>,
    /// `LivingEntity.jumping`.
    pub jumping: Option<bool>,
    /// The custom name's plain text (`getCustomName().getString()`).
    pub custom_name: Option<String>,
    /// `getMaxHealth()` (the `max_health` attribute).
    pub max_health: Option<f32>,
    /// The entity's vehicle is a blub.
    pub vehicle_is_blub: bool,
    /// The entity's first passenger is a blub.
    pub first_passenger_is_blub: bool,
    /// `getNavigation().isInProgress()` (the singer's walk test).
    pub navigating: bool,
    /// The sheep eat animation tick (`Sheep.eatAnimationTick`, 40 down to 0, started by entity
    /// event 10), for the nuzzle's grazing head.
    pub eat_animation_tick: i32,
    /// The entity's `tickCount` when these facts were last written.
    pub tick_count: i64,
}

impl EntityFacts {
    /// The value at wire index `index`.
    pub fn get(&self, index: u8) -> Option<&Synced> {
        self.synced.get(&index).map(|(v, _)| v)
    }

    /// A `BOOLEAN` (or a nonzero `BYTE`) at `index`, false when unknown.
    pub fn bool(&self, index: u8) -> bool {
        match self.get(index) {
            Some(Synced::Bool(b)) => *b,
            Some(Synced::Byte(b)) => *b != 0,
            Some(Synced::Int(i)) => *i != 0,
            _ => false,
        }
    }

    /// An `INT` at `index`, 0 when unknown.
    pub fn int(&self, index: u8) -> i32 {
        match self.get(index) {
            Some(Synced::Int(i)) => *i,
            Some(Synced::Byte(b)) => i32::from(*b),
            _ => 0,
        }
    }

    /// A `BYTE` at `index`, 0 when unknown.
    pub fn byte(&self, index: u8) -> u8 {
        match self.get(index) {
            Some(Synced::Byte(b)) => *b,
            _ => 0,
        }
    }

    /// A `FLOAT` at `index`, `None` when unknown.
    pub fn float(&self, index: u8) -> Option<f32> {
        match self.get(index) {
            Some(Synced::Float(f)) => Some(*f),
            _ => None,
        }
    }

    /// The `tickCount` at which index `index` last changed value.
    pub fn changed_at(&self, index: u8) -> Option<i64> {
        self.synced.get(&index).map(|(_, t)| *t)
    }
}

/// Facts of every entity in view, by network id.
#[derive(Default)]
pub struct FactsStore {
    entities: Mutex<HashMap<u32, Arc<EntityFacts>>>,
}

static STORE: LazyLock<FactsStore> = LazyLock::new(FactsStore::default);

/// The process-wide store the renderers read.
pub fn facts() -> &'static FactsStore {
    &STORE
}

impl FactsStore {
    /// Record synched value `value` at wire index `index` for entity `id`, received when the
    /// entity's `tickCount` was `tick_count`. The change tick only moves when the value changes
    /// (`onSyncedDataUpdated` fires for changed values only).
    pub fn set_synced(&self, id: u32, index: u8, value: Synced, tick_count: i64) {
        self.update(id, |f| {
            let changed = f.synced.get(&index).is_none_or(|(old, _)| *old != value);
            if changed {
                f.synced.insert(index, (value, tick_count));
            }
            f.tick_count = f.tick_count.max(tick_count);
        });
    }

    /// Change entity `id`'s facts in place (creating them).
    pub fn update(&self, id: u32, change: impl FnOnce(&mut EntityFacts)) {
        let mut map = self.entities.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = map.entry(id).or_default();
        change(Arc::make_mut(entry));
    }

    /// Entity `id`'s facts.
    pub fn get(&self, id: u32) -> Option<Arc<EntityFacts>> {
        let map = self.entities.lock().unwrap_or_else(PoisonError::into_inner);
        map.get(&id).cloned()
    }

    /// Forget entity `id` (it left view).
    pub fn remove(&self, id: u32) {
        let mut map = self.entities.lock().unwrap_or_else(PoisonError::into_inner);
        map.remove(&id);
    }

    /// Forget every entity (level unload).
    pub fn clear(&self) {
        let mut map = self.entities.lock().unwrap_or_else(PoisonError::into_inner);
        map.clear();
    }
}

/// One frame of one entity, as the predicates and bone adjusters read it: attached to the
/// frame's `GeoRenderState` as its animatable.
#[derive(Clone, Debug, Default)]
pub struct FrameFacts {
    /// The engine's facts, if any.
    pub facts: Option<Arc<EntityFacts>>,
    /// The frame.
    pub frame: Frame,
    /// `getDeltaMovement().horizontalDistanceSqr()`, or an estimate from the walk animation.
    pub h_dist_sqr: f64,
    /// Whether `h_dist_sqr` came from real motion (false: estimated).
    pub motion_known: bool,
    /// `onGround()`, true when unknown.
    pub on_ground: bool,
    /// `jumping`, false when unknown.
    pub jumping: bool,
}

impl FrameFacts {
    /// Build a frame's facts for `frame` from the store.
    pub fn read(frame: &Frame) -> Self {
        let facts = facts().get(frame.id);
        let motion = facts.as_ref().and_then(|f| f.delta_movement);
        let (h_dist_sqr, motion_known) = match motion {
            Some([x, _, z]) => (x * x + z * z, true),
            None => {
                // Vanilla's `calculateEntityAnimation` moves `walkAnimation.speed` towards
                // `min(horizontal distance * 4, 1)`: read it back as the distance.
                let speed = frame
                    .living
                    .map_or(0.0, |l| l.walk_animation_speed.max(0.0));
                let dist = f64::from(speed) / 4.0;
                (dist * dist, false)
            }
        };
        Self {
            on_ground: facts.as_ref().and_then(|f| f.on_ground).unwrap_or(true),
            jumping: facts.as_ref().and_then(|f| f.jumping).unwrap_or(false),
            facts,
            frame: *frame,
            h_dist_sqr,
            motion_known,
        }
    }

    /// The living part of the frame (defaults for a non-living entity).
    pub fn living(&self) -> LivingFrame {
        self.frame.living.unwrap_or_default()
    }

    /// Synched `BOOLEAN` at `index`.
    pub fn bool(&self, index: u8) -> bool {
        self.facts.as_ref().is_some_and(|f| f.bool(index))
    }

    /// Synched `INT` at `index`.
    pub fn int(&self, index: u8) -> i32 {
        self.facts.as_ref().map_or(0, |f| f.int(index))
    }

    /// Synched `BYTE` at `index`.
    pub fn byte(&self, index: u8) -> u8 {
        self.facts.as_ref().map_or(0, |f| f.byte(index))
    }

    /// Synched `FLOAT` at `index`.
    pub fn float(&self, index: u8) -> Option<f32> {
        self.facts.as_ref().and_then(|f| f.float(index))
    }

    /// Horizontal speed, blocks per tick.
    pub fn h_dist(&self) -> f64 {
        self.h_dist_sqr.sqrt()
    }

    /// The custom name, if any.
    pub fn custom_name(&self) -> Option<&str> {
        self.facts.as_ref().and_then(|f| f.custom_name.as_deref())
    }

    /// `getHealth() / getMaxHealth()` clamped to 0..1, 1 when unknown.
    pub fn health_fraction(&self) -> f32 {
        let Some(f) = &self.facts else {
            return 1.0;
        };
        match (f.float(index::HEALTH), f.max_health) {
            (Some(h), Some(max)) if max > 0.0 => (h / max).clamp(0.0, 1.0),
            _ => 1.0,
        }
    }

    /// The entity's `tickCount` (its age without the partial tick).
    pub fn tick_count(&self) -> i64 {
        self.frame.age.floor() as i64
    }
}

/// Synched data wire indices The Sift's renderers read (Minecraft 26.3; cross-checked with
/// `mod-content/the_sift-entity-data.json`).
pub mod index {
    /// `Entity.DATA_SHARED_FLAGS_ID` (BYTE; invisible is bit 5).
    pub const SHARED_FLAGS: u8 = 0;
    /// `LivingEntity.DATA_HEALTH_ID` (FLOAT).
    pub const HEALTH: u8 = 9;
    /// `Mob.DATA_MOB_FLAGS_ID` (BYTE; aggressive is bit 2, 0x04).
    pub const MOB_FLAGS: u8 = 15;
    /// `AgeableMob.DATA_BABY_ID` (BOOLEAN).
    pub const BABY: u8 = 16;
    /// `TamableAnimal.DATA_FLAGS_ID` (BYTE; tame is 0x04) on the blub.
    pub const TAMABLE_FLAGS: u8 = 18;
    /// `Sheep.DATA_WOOL_ID` (BYTE; colour in the low 4 bits, sheared 0x10) on the nuzzle.
    pub const SHEEP_WOOL: u8 = 18;

    /// `BlubEntity.DATA_FLAPPING` (BOOLEAN).
    pub const BLUB_FLAPPING: u8 = 20;
    /// `BlubEntity.DATA_SITTING` (BOOLEAN).
    pub const BLUB_SITTING: u8 = 21;
    /// `BlubEntity.DATA_VARIANT` (INT).
    pub const BLUB_VARIANT: u8 = 22;
    /// `EchoGolemEntity.DATA_MISSION_STATE` (INT).
    pub const ECHO_GOLEM_MISSION_STATE: u8 = 16;
    /// `EchoGolemEntity.DATA_HAS_SOUL` (BOOLEAN).
    pub const ECHO_GOLEM_HAS_SOUL: u8 = 17;
    /// `MonarchEntity.ACTION` (INT).
    pub const MONARCH_ACTION: u8 = 16;
    /// `MonarchEntity.DASHING` (BOOLEAN).
    pub const MONARCH_DASHING: u8 = 17;
    /// `NesterEntity.DATA_ACTION` (INT).
    pub const NESTER_ACTION: u8 = 16;
    /// `PollinatorEntity.SPITTING` (BOOLEAN).
    pub const POLLINATOR_SPITTING: u8 = 16;
    /// `SingerEntity.DATA_SEQUENCE_STARTED` (BOOLEAN).
    pub const SINGER_SEQUENCE_STARTED: u8 = 16;
    /// `SingerEntity.DATA_SEQUENCE_TICK` (INT).
    pub const SINGER_SEQUENCE_TICK: u8 = 17;
    /// `SingerEntity.DATA_SOUL_EVENT` (BOOLEAN).
    pub const SINGER_SOUL_EVENT: u8 = 18;
    /// `SingerEntity.DATA_SOUL_EVENT_PHASE` (INT).
    pub const SINGER_SOUL_EVENT_PHASE: u8 = 19;
    /// `SingerEntity.DATA_SOUL_EVENT_TICK` (INT).
    pub const SINGER_SOUL_EVENT_TICK: u8 = 20;
    /// `SingerEntity.DATA_HOLDING_SOUL` (BOOLEAN).
    pub const SINGER_HOLDING_SOUL: u8 = 21;
    /// `SlabberEntity.DATA_LICKING` (BOOLEAN).
    pub const SLABBER_LICKING: u8 = 18;
    /// `StalkerEntity.DASHING` (BOOLEAN).
    pub const STALKER_DASHING: u8 = 16;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn change_tick_moves_only_on_a_new_value() {
        let store = FactsStore::default();
        store.set_synced(1, 17, Synced::Int(5), 100);
        store.set_synced(1, 17, Synced::Int(5), 110);
        assert_eq!(store.get(1).unwrap().changed_at(17), Some(100));
        store.set_synced(1, 17, Synced::Int(6), 120);
        let f = store.get(1).unwrap();
        assert_eq!(
            (f.int(17), f.changed_at(17), f.tick_count),
            (6, Some(120), 120)
        );
        store.remove(1);
        assert!(store.get(1).is_none());
    }

    #[test]
    fn motion_falls_back_to_the_walk_animation() {
        let frame = Frame {
            id: 4242,
            living: Some(LivingFrame {
                walk_animation_speed: 0.4,
                ..LivingFrame::default()
            }),
            ..Frame::default()
        };
        let f = FrameFacts::read(&frame);
        assert!(!f.motion_known);
        assert!((f.h_dist() - 0.1).abs() < 1e-6);
        assert!(f.on_ground && !f.jumping);
        assert_eq!(f.health_fraction(), 1.0);
    }
}
