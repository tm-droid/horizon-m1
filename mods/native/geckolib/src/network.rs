//! GeckoLib's 12 clientbound play payloads as Horizon typed payloads, and the queue that carries
//! what they ask for to the renderers.
//!
//! The bodies are exactly what Java GeckoLib writes (`geckolib_core::net` documents the field
//! order; its tests pin the bytes). The channels are declared as raw play channels the client
//! receives from any server (`play_raw_client`), so a Fabric or NeoForge server running GeckoLib
//! reaches the renderers; the client names them in its play `minecraft:register`. Each payload
//! also has a [`PayloadCodec`] newtype over [`net::Payload`], which the tests use to pin that
//! Horizon's bounded reader and writer give the core's bytes.

use geckolib_core::net::{self, Action, Payload, Target};
use geckolib_core::{LoopType, RawAnimation, Stage};
use mod_api::{
    IPayloadContext, IPayloadHandler, PayloadBytes, PayloadCodec, PayloadDecodeError,
    PayloadHandleError, PayloadId, PayloadReader, PayloadWriter, Registrar, payload_schema_leaf,
};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// `STRING_UTF8`'s byte bound (32767 UTF-16 units, at most 3 bytes each).
const MAX_STRING_BYTES: usize = net::MAX_STRING_CHARS * 3;
/// A RawAnimation with more stages than this is refused (Java has no bound; 4096 is the codec's
/// default list bound and far past any real chain).
const MAX_STAGES: usize = 4096;
/// Commands kept for animatables nobody has drawn yet; the oldest go first past this.
const MAX_PENDING: usize = 4096;

fn string(r: &mut PayloadReader<'_>) -> Result<String, PayloadDecodeError> {
    let text = r.str_within(MAX_STRING_BYTES)?;
    if text.encode_utf16().count() > net::MAX_STRING_CHARS {
        return Err(PayloadDecodeError::InvalidValue);
    }
    Ok(text.to_owned())
}

fn opt_string(r: &mut PayloadReader<'_>) -> Result<Option<String>, PayloadDecodeError> {
    // `ByteBufCodecs.optional`: a bool, then the value. Horizon's reader refuses a bool byte
    // other than 0 or 1 (Java reads any non-zero byte as true); Java's server only writes 0 or 1.
    if r.bool()? {
        string(r).map(Some)
    } else {
        Ok(None)
    }
}

fn raw_animation(r: &mut PayloadReader<'_>) -> Result<RawAnimation, PayloadDecodeError> {
    let stages = r.list(MAX_STAGES, |r| {
        Ok(Stage {
            animation_name: string(r)?,
            loop_type: LoopType::from_wire(&string(r)?),
            wait_ticks: r.var_int()?,
        })
    })?;
    Ok(stages
        .into_iter()
        .fold(RawAnimation::begin(), RawAnimation::then_stage))
}

/// Read one body of `channel` with Horizon's bounded reader, field for field as
/// [`Payload::decode`] reads it.
fn read(channel: &str, r: &mut PayloadReader<'_>) -> Result<Payload, PayloadDecodeError> {
    let family = channel_family(channel);
    let target = match family {
        Family::Entity => Target::Entity {
            entity_id: r.var_int()?,
            replaced: r.bool()?,
        },
        Family::BlockEntity => Target::BlockEntity {
            pos: net::block_pos_from_long(r.i64()?),
        },
        Family::Singleton => Target::Singleton {
            syncable_id: string(r)?,
            instance_id: r.var_long()?,
        },
    };
    let action = match channel_kind(channel) {
        Kind::Trigger => Action::Trigger {
            controller: opt_string(r)?,
            anim: string(r)?,
        },
        Kind::StopTriggered => Action::StopTriggered {
            controller: opt_string(r)?,
            anim: opt_string(r)?,
        },
        Kind::StatelessPlay => Action::StatelessPlay(raw_animation(r)?),
        Kind::StatelessStop => Action::StatelessStop(string(r)?),
    };
    Ok(Payload { target, action })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    Entity,
    BlockEntity,
    Singleton,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Trigger,
    StopTriggered,
    StatelessPlay,
    StatelessStop,
}

fn channel_family(channel: &str) -> Family {
    if channel.contains("singleton") {
        Family::Singleton
    } else if channel.contains("block") {
        Family::BlockEntity
    } else {
        Family::Entity
    }
}

fn channel_kind(channel: &str) -> Kind {
    if channel.contains("stateless") {
        if channel.ends_with("play_anim") {
            Kind::StatelessPlay
        } else {
            Kind::StatelessStop
        }
    } else if channel.contains("stop_triggered") {
        Kind::StopTriggered
    } else {
        Kind::Trigger
    }
}

macro_rules! payloads {
    ($($name:ident = $channel:path;)*) => {
        $(
            #[doc = concat!("The `", stringify!($name), "` payload, on its GeckoLib channel.")]
            #[derive(Clone, Debug, PartialEq, Eq)]
            pub struct $name(pub Payload);

            impl $name {
                /// Its channel id.
                pub const CHANNEL: &'static str = $channel;
            }

            impl PayloadCodec for $name {
                fn encode(&self, out: &mut PayloadWriter) {
                    debug_assert_eq!(self.0.channel(), $channel, "payload on the wrong channel");
                    out.raw(&self.0.encode());
                }
                fn decode(input: &mut PayloadReader<'_>) -> Result<Self, PayloadDecodeError> {
                    read($channel, input).map(Self)
                }
                fn schema(_: &mut Vec<std::any::TypeId>) -> u64 {
                    // Hand-written codec: a leaf named after the channel and GeckoLib's major version.
                    payload_schema_leaf(&format!("{}/geckolib-5", $channel))
                }
            }
        )*

        /// The 12 channel ids, in GeckoLib's registration order.
        pub const CHANNELS: [&str; 12] = [$($channel),*];
    };
}

/// Receives one GeckoLib channel's exact Java body and queues what it asks for.
struct Receive(&'static str);

impl IPayloadHandler for Receive {
    fn handle(
        &self,
        payload: PayloadBytes,
        _context: &mut dyn IPayloadContext,
    ) -> Result<(), PayloadHandleError> {
        let payload = decode(self.0, &payload.0)
            .map_err(|e| PayloadHandleError::Failed(format!("{}: {e:?}", self.0)))?;
        crate::runtime().commands().push(payload);
        Ok(())
    }
}

/// Decode one whole body of `channel` (refusing trailing bytes), as Java GeckoLib writes it.
pub fn decode(channel: &str, body: &[u8]) -> Result<Payload, PayloadDecodeError> {
    let mut input = PayloadReader::new(body);
    let payload = read(channel, &mut input)?;
    input.finish()?;
    Ok(payload)
}

/// Declare the 12 channels as raw play channels this mod receives on the client, from any
/// server: a Java (Fabric or NeoForge) server running GeckoLib sends them as plain
/// `minecraft:custom_payload`s with no Horizon envelope. Each received body is decoded and queued
/// for the renderers; a body that does not decode is logged and dropped, the connection stays.
pub fn register_payloads(r: &mut dyn Registrar) {
    let mut payloads = r.payload_handlers();
    let mut view = payloads.registrar("1");
    for channel in CHANNELS {
        view.play_raw_client(PayloadId(channel.into()), Arc::new(Receive(channel)));
    }
}

/// Send `payload` to `player` on its raw channel (the server half of `triggerAnim` and its
/// kin), as Java GeckoLib's bytes. `Err` as the raw send refuses.
pub fn send(
    host: &mut dyn mod_api::ServerHost,
    player: mod_api::PlayerRef,
    payload: Payload,
) -> Result<(), String> {
    let channel = payload.channel();
    if !CHANNELS.contains(&channel) {
        return Err(format!("no geckolib channel {channel}"));
    }
    player
        .send_payload(
            host,
            &PayloadId(channel.into()),
            PayloadBytes(payload.encode()),
        )
        .map(drop)
        .map_err(|e| format!("{e:?}"))
}

payloads! {
    EntityAnimTrigger = net::ENTITY_ANIM_TRIGGER;
    StopTriggeredEntityAnim = net::STOP_TRIGGERED_ENTITY_ANIM;
    StatelessEntityPlayAnim = net::STATELESS_ENTITY_PLAY_ANIM;
    StatelessEntityStopAnim = net::STATELESS_ENTITY_STOP_ANIM;
    BlockEntityAnimTrigger = net::BLOCK_ENTITY_ANIM_TRIGGER;
    StopTriggeredBlockEntityAnim = net::STOP_TRIGGERED_BLOCK_ENTITY_ANIM;
    StatelessBlockEntityPlayAnim = net::STATELESS_BLOCK_ENTITY_PLAY_ANIM;
    StatelessBlockEntityStopAnim = net::STATELESS_BLOCK_ENTITY_STOP_ANIM;
    SingletonAnimTrigger = net::SINGLETON_ANIM_TRIGGER;
    StopTriggeredSingletonAnim = net::STOP_TRIGGERED_SINGLETON_ANIM;
    StatelessSingletonPlayAnim = net::STATELESS_SINGLETON_PLAY_ANIM;
    StatelessSingletonStopAnim = net::STATELESS_SINGLETON_STOP_ANIM;
}

/// Received payloads waiting for the animatable they name to be drawn: entities by network id,
/// block entities by position, singletons by `(syncable_id, instance_id)`. Bounded; cleared when
/// the client leaves its level.
#[derive(Default)]
pub struct CommandQueue {
    pending: Mutex<VecDeque<Payload>>,
    entities: AtomicUsize,
}

impl CommandQueue {
    /// An empty queue.
    pub fn new() -> Self {
        Self::default()
    }

    /// Queue a received payload.
    pub fn push(&self, payload: Payload) {
        let mut q = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        if q.len() >= MAX_PENDING
            && let Some(old) = q.pop_front()
            && matches!(old.target, Target::Entity { .. })
        {
            self.entities.fetch_sub(1, Ordering::Relaxed);
        }
        if matches!(payload.target, Target::Entity { .. }) {
            self.entities.fetch_add(1, Ordering::Relaxed);
        }
        q.push_back(payload);
    }

    /// Hand every queued command for entity `entity_id` to `apply`, in arrival order, and drop
    /// them from the queue. Takes no lock when no entity command waits.
    pub fn drain_entity(&self, entity_id: i32, mut apply: impl FnMut(&Payload)) {
        if self.entities.load(Ordering::Relaxed) == 0 {
            return;
        }
        let mut q = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        let mut taken = 0;
        q.retain(|p| match p.target {
            Target::Entity { entity_id: id, .. } if id == entity_id => {
                apply(p);
                taken += 1;
                false
            }
            _ => true,
        });
        self.entities.fetch_sub(taken, Ordering::Relaxed);
    }

    /// Hand every queued command matching `pick` to `apply` and drop it (block entities and
    /// singletons, whose renderers are not built yet, read them this way).
    pub fn drain_matching(
        &self,
        mut pick: impl FnMut(&Target) -> bool,
        mut apply: impl FnMut(&Payload),
    ) {
        let mut q = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        let mut entities = 0;
        q.retain(|p| {
            if pick(&p.target) {
                if matches!(p.target, Target::Entity { .. }) {
                    entities += 1;
                }
                apply(p);
                false
            } else {
                true
            }
        });
        self.entities.fetch_sub(entities, Ordering::Relaxed);
    }

    /// How many commands wait.
    pub fn len(&self) -> usize {
        self.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// Whether none wait.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Drop everything (level unload, resource reload).
    pub fn clear(&self) {
        self.pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        self.entities.store(0, Ordering::Relaxed);
    }
}

/// Apply one payload's action to an animatable's manager at `tick` (its age in ticks), as
/// GeckoLib's client handlers do (`AnimatableManager.tryTriggerAnimation`,
/// `stopTriggeredAnimation`, `StatelessAnimatable.handleClientAnimationPlay/Stop`).
pub fn apply_action(manager: &mut geckolib_core::AnimatableManager, action: &Action, tick: f64) {
    match action {
        Action::Trigger { controller, anim } => {
            manager.trigger_anim(controller.as_deref(), anim, tick);
        }
        Action::StopTriggered { controller, anim } => {
            manager.stop_triggered_anim(controller.as_deref(), anim.as_deref());
        }
        Action::StatelessPlay(raw) => manager.play_stateless(raw.clone()),
        Action::StatelessStop(name) => manager.stop_stateless(name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::{decode_payload, encode_payload};

    fn samples() -> Vec<Payload> {
        let raw = RawAnimation::begin()
            .then_loop("walk")
            .then_wait(3)
            .then_play_and_hold("die");
        let targets = [
            Target::Entity {
                entity_id: 300,
                replaced: true,
            },
            Target::BlockEntity { pos: [1, 64, -2] },
            Target::Singleton {
                syncable_id: "com.example.Drill".into(),
                instance_id: -5,
            },
        ];
        let actions = [
            Action::Trigger {
                controller: Some("main".into()),
                anim: "attack".into(),
            },
            Action::StopTriggered {
                controller: None,
                anim: Some("attack".into()),
            },
            Action::StatelessPlay(raw),
            Action::StatelessStop("walk".into()),
        ];
        let mut out = Vec::new();
        for t in &targets {
            for a in &actions {
                out.push(Payload {
                    target: t.clone(),
                    action: a.clone(),
                });
            }
        }
        out
    }

    fn round_trip<T: PayloadCodec + PartialEq + std::fmt::Debug>(
        wrap: fn(Payload) -> T,
        p: Payload,
    ) {
        let bytes = p.encode();
        let typed = encode_payload(&wrap(p.clone()), 1 << 20).unwrap();
        assert_eq!(typed, bytes, "{}", p.channel());
        assert_eq!(decode_payload::<T>(&bytes).unwrap(), wrap(p.clone()));
        assert!(decode_payload::<T>(&bytes[..bytes.len() - 1]).is_err());
        // What the raw channel's receiver decodes: the same value, and no prefix or extra byte.
        assert_eq!(decode(p.channel(), &bytes).unwrap(), p);
        assert!(decode(p.channel(), &bytes[..bytes.len() - 1]).is_err());
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(decode(p.channel(), &longer).is_err());
    }

    #[test]
    fn the_raw_receiver_queues_what_a_java_server_sends() {
        // GeckoLib 5.5.7's `ClientboundEntityAnimTriggerPacket` for entity 300 as a Fabric server
        // writes it: VarInt id, bool isReplacedEntity, Optional<String> controller, String anim.
        let body = [
            0xAC, 0x02, 0x00, 0x01, 0x04, b'b', b'o', b'd', b'y', 0x05, b'h', b'a', b'p', b'p',
            b'y',
        ];
        let got = decode(EntityAnimTrigger::CHANNEL, &body).unwrap();
        assert_eq!(
            got,
            Payload {
                target: Target::Entity {
                    entity_id: 300,
                    replaced: false
                },
                action: Action::Trigger {
                    controller: Some("body".into()),
                    anim: "happy".into()
                },
            }
        );
        assert_eq!(CHANNELS.len(), 12);
        assert!(CHANNELS.iter().all(|c| c.starts_with("geckolib:")));
    }

    #[test]
    fn typed_codecs_match_the_core_wire_bytes_for_all_twelve() {
        let mut seen = 0;
        for p in samples() {
            match p.channel() {
                EntityAnimTrigger::CHANNEL => round_trip(EntityAnimTrigger, p),
                StopTriggeredEntityAnim::CHANNEL => round_trip(StopTriggeredEntityAnim, p),
                StatelessEntityPlayAnim::CHANNEL => round_trip(StatelessEntityPlayAnim, p),
                StatelessEntityStopAnim::CHANNEL => round_trip(StatelessEntityStopAnim, p),
                BlockEntityAnimTrigger::CHANNEL => round_trip(BlockEntityAnimTrigger, p),
                StopTriggeredBlockEntityAnim::CHANNEL => {
                    round_trip(StopTriggeredBlockEntityAnim, p)
                }
                StatelessBlockEntityPlayAnim::CHANNEL => {
                    round_trip(StatelessBlockEntityPlayAnim, p)
                }
                StatelessBlockEntityStopAnim::CHANNEL => {
                    round_trip(StatelessBlockEntityStopAnim, p)
                }
                SingletonAnimTrigger::CHANNEL => round_trip(SingletonAnimTrigger, p),
                StopTriggeredSingletonAnim::CHANNEL => round_trip(StopTriggeredSingletonAnim, p),
                StatelessSingletonPlayAnim::CHANNEL => round_trip(StatelessSingletonPlayAnim, p),
                StatelessSingletonStopAnim::CHANNEL => round_trip(StatelessSingletonStopAnim, p),
                other => panic!("{other}"),
            }
            seen += 1;
        }
        assert_eq!(seen, 12);
    }

    #[test]
    fn queue_drains_one_entity_and_stays_bounded() {
        let q = CommandQueue::new();
        for p in samples() {
            q.push(p);
        }
        let mut got = 0;
        q.drain_entity(300, |_| got += 1);
        assert_eq!(got, 4);
        assert_eq!(q.len(), 8);
        q.drain_entity(300, |_| got += 1);
        assert_eq!(got, 4);
        for _ in 0..(MAX_PENDING + 10) {
            q.push(samples()[0].clone());
        }
        assert_eq!(q.len(), MAX_PENDING);
        let mut n = 0;
        q.drain_entity(300, |_| n += 1);
        assert!(n > 0);
        q.clear();
        assert!(q.is_empty());
    }
}
