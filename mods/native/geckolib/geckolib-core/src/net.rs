//! Byte-exact codecs for GeckoLib 26.3's 12 clientbound play payloads.
//!
//! Each payload's body is what its Java `StreamCodec.composite` writes, field by field, with
//! vanilla's buffer encodings:
//!
//! - `VAR_INT` / `VAR_LONG`: LEB128-style 7-bit groups, at most 5 / 10 bytes.
//! - `BOOL`: one byte. Java's `readBoolean` takes any non-zero byte as true; so does [`Reader`].
//! - `STRING_UTF8` (`stringUtf8(32767)`): a VarInt byte length, then UTF-8 (malformed bytes
//!   become U+FFFD, as Netty decodes them). Refused when the length is negative or above
//!   `32767 * 3`, or the decoded text has more than 32767 UTF-16 units.
//! - `optional(STRING_UTF8)`: a bool, then the string when the bool is true.
//! - `BlockPos.STREAM_CODEC`: one big-endian `long`, `BlockPos.asLong` (x 26 bits, z 26 bits,
//!   y 12 bits).
//! - `RawAnimation.STREAM_CODEC`: `list()` of `Stage`: a VarInt count, then for each stage
//!   `STRING_UTF8` name, `STRING_UTF8` loop type (`LoopType.getId` / `fromString`) and `VAR_INT`
//!   wait ticks.
//!
//! Channel ids are `geckolib:<path>` with the paths below (from each packet's `TYPE`).

use crate::animation::{LoopType, RawAnimation, Stage};

/// `ByteBufCodecs.STRING_UTF8`'s maximum length in UTF-16 units.
pub const MAX_STRING_CHARS: usize = 32767;

/// Why a body could not be decoded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// The body ended inside a field.
    UnexpectedEnd,
    /// A VarInt longer than 5 bytes or a VarLong longer than 10.
    VarIntTooLong,
    /// A negative string length or list count.
    NegativeLength,
    /// A string longer than `STRING_UTF8` allows.
    StringTooLong,
    /// Bytes left over after the last field (vanilla refuses a payload it does not read fully).
    Trailing(usize),
    /// A channel id that is not one of the 12.
    UnknownChannel(String),
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for DecodeError {}

/// A cursor over a payload body.
pub struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    /// Read from the start of `bytes`.
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    /// Bytes not read yet.
    pub fn remaining(&self) -> usize {
        self.bytes.len() - self.pos
    }

    fn byte(&mut self) -> Result<u8, DecodeError> {
        let b = *self.bytes.get(self.pos).ok_or(DecodeError::UnexpectedEnd)?;
        self.pos += 1;
        Ok(b)
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        if self.remaining() < n {
            return Err(DecodeError::UnexpectedEnd);
        }
        let out = &self.bytes[self.pos..self.pos + n];
        self.pos += n;
        Ok(out)
    }

    /// `VarInt.read`.
    pub fn var_int(&mut self) -> Result<i32, DecodeError> {
        let mut value: u32 = 0;
        for i in 0..5 {
            let b = self.byte()?;
            value |= u32::from(b & 0x7f) << (7 * i);
            if b & 0x80 == 0 {
                return Ok(value as i32);
            }
        }
        Err(DecodeError::VarIntTooLong)
    }

    /// `VarLong.read`.
    pub fn var_long(&mut self) -> Result<i64, DecodeError> {
        let mut value: u64 = 0;
        for i in 0..10 {
            let b = self.byte()?;
            value |= u64::from(b & 0x7f) << (7 * i);
            if b & 0x80 == 0 {
                return Ok(value as i64);
            }
        }
        Err(DecodeError::VarIntTooLong)
    }

    /// `ByteBuf.readBoolean`: any non-zero byte is true.
    pub fn bool(&mut self) -> Result<bool, DecodeError> {
        Ok(self.byte()? != 0)
    }

    /// `ByteBuf.readLong` (big-endian).
    pub fn long(&mut self) -> Result<i64, DecodeError> {
        let b = self.take(8)?;
        Ok(i64::from_be_bytes(b.try_into().expect("8 bytes")))
    }

    /// `ByteBufCodecs.STRING_UTF8`.
    pub fn string(&mut self) -> Result<String, DecodeError> {
        let len = self.var_int()?;
        if len < 0 {
            return Err(DecodeError::NegativeLength);
        }
        let len = len as usize;
        if len > MAX_STRING_CHARS * 3 {
            return Err(DecodeError::StringTooLong);
        }
        let bytes = self.take(len)?;
        // Netty's `ByteBuf.toString(UTF_8)` replaces malformed sequences with U+FFFD rather than
        // failing; `from_utf8_lossy` does the same.
        let s = String::from_utf8_lossy(bytes).into_owned();
        if s.encode_utf16().count() > MAX_STRING_CHARS {
            return Err(DecodeError::StringTooLong);
        }
        Ok(s)
    }

    /// `ByteBufCodecs.optional(STRING_UTF8)`.
    pub fn opt_string(&mut self) -> Result<Option<String>, DecodeError> {
        if self.bool()? {
            Ok(Some(self.string()?))
        } else {
            Ok(None)
        }
    }

    /// `BlockPos.STREAM_CODEC`.
    pub fn block_pos(&mut self) -> Result<[i32; 3], DecodeError> {
        Ok(block_pos_from_long(self.long()?))
    }

    /// `RawAnimation.STREAM_CODEC`.
    pub fn raw_animation(&mut self) -> Result<RawAnimation, DecodeError> {
        let count = self.var_int()?;
        if count < 0 {
            return Err(DecodeError::NegativeLength);
        }
        let mut anim = RawAnimation::begin();
        for _ in 0..count {
            let name = self.string()?;
            let loop_type = LoopType::from_wire(&self.string()?);
            let wait_ticks = self.var_int()?;
            anim = anim.then_stage(Stage {
                animation_name: name,
                loop_type,
                wait_ticks,
            });
        }
        Ok(anim)
    }

    /// Refuse what is left over.
    pub fn finish(&self) -> Result<(), DecodeError> {
        match self.remaining() {
            0 => Ok(()),
            n => Err(DecodeError::Trailing(n)),
        }
    }
}

/// A growing payload body.
#[derive(Default)]
pub struct Writer {
    /// The bytes written so far.
    pub bytes: Vec<u8>,
}

impl Writer {
    /// `VarInt.write`.
    pub fn var_int(&mut self, v: i32) {
        let mut v = v as u32;
        loop {
            if v & !0x7f == 0 {
                self.bytes.push(v as u8);
                return;
            }
            self.bytes.push((v as u8 & 0x7f) | 0x80);
            v >>= 7;
        }
    }

    /// `VarLong.write`.
    pub fn var_long(&mut self, v: i64) {
        let mut v = v as u64;
        loop {
            if v & !0x7f == 0 {
                self.bytes.push(v as u8);
                return;
            }
            self.bytes.push((v as u8 & 0x7f) | 0x80);
            v >>= 7;
        }
    }

    /// `writeBoolean`.
    pub fn bool(&mut self, v: bool) {
        self.bytes.push(u8::from(v));
    }

    /// `writeLong`.
    pub fn long(&mut self, v: i64) {
        self.bytes.extend_from_slice(&v.to_be_bytes());
    }

    /// `STRING_UTF8` (the caller keeps it within 32767 UTF-16 units, as Java's encoder checks).
    pub fn string(&mut self, s: &str) {
        self.var_int(s.len() as i32);
        self.bytes.extend_from_slice(s.as_bytes());
    }

    /// `optional(STRING_UTF8)`.
    pub fn opt_string(&mut self, s: Option<&str>) {
        self.bool(s.is_some());
        if let Some(s) = s {
            self.string(s);
        }
    }

    /// `BlockPos.STREAM_CODEC`.
    pub fn block_pos(&mut self, pos: [i32; 3]) {
        self.long(block_pos_as_long(pos));
    }

    /// `RawAnimation.STREAM_CODEC`, loop types written as Java's `LoopType.getId` names them.
    pub fn raw_animation(&mut self, anim: &RawAnimation) {
        self.var_int(anim.stages().len() as i32);
        for stage in anim.stages() {
            self.string(&stage.animation_name);
            self.string(stage.loop_type.wire_id());
            self.var_int(stage.wait_ticks);
        }
    }
}

const PACKED_XZ_BITS: u32 = 26;
const PACKED_Y_BITS: u32 = 64 - 2 * PACKED_XZ_BITS;
const X_OFFSET: u32 = PACKED_Y_BITS + PACKED_XZ_BITS;
const Z_OFFSET: u32 = PACKED_Y_BITS;

/// `BlockPos.asLong`.
pub fn block_pos_as_long([x, y, z]: [i32; 3]) -> i64 {
    let mask_xz = (1i64 << PACKED_XZ_BITS) - 1;
    let mask_y = (1i64 << PACKED_Y_BITS) - 1;
    ((i64::from(x) & mask_xz) << X_OFFSET)
        | (i64::from(y) & mask_y)
        | ((i64::from(z) & mask_xz) << Z_OFFSET)
}

/// `BlockPos.of(long)` (sign-extending each field).
pub fn block_pos_from_long(v: i64) -> [i32; 3] {
    let x = (v << (64 - X_OFFSET - PACKED_XZ_BITS)) >> (64 - PACKED_XZ_BITS);
    let y = (v << (64 - PACKED_Y_BITS)) >> (64 - PACKED_Y_BITS);
    let z = (v << (64 - Z_OFFSET - PACKED_XZ_BITS)) >> (64 - PACKED_XZ_BITS);
    [x as i32, y as i32, z as i32]
}

/// Channel id of `EntityAnimTriggerPacket`.
pub const ENTITY_ANIM_TRIGGER: &str = "geckolib:entity_anim_trigger";
/// Channel id of `StopTriggeredEntityAnimPacket`.
pub const STOP_TRIGGERED_ENTITY_ANIM: &str = "geckolib:stop_triggered_entity_anim";
/// Channel id of `StatelessEntityPlayAnimPacket`.
pub const STATELESS_ENTITY_PLAY_ANIM: &str = "geckolib:stateless_entity_play_anim";
/// Channel id of `StatelessEntityStopAnimPacket`.
pub const STATELESS_ENTITY_STOP_ANIM: &str = "geckolib:stateless_entity_stop_anim";
/// Channel id of `BlockEntityAnimTriggerPacket`.
pub const BLOCK_ENTITY_ANIM_TRIGGER: &str = "geckolib:blockentity_anim_trigger";
/// Channel id of `StopTriggeredBlockEntityAnimPacket`.
pub const STOP_TRIGGERED_BLOCK_ENTITY_ANIM: &str = "geckolib:stop_triggered_blockentity_anim";
/// Channel id of `StatelessBlockEntityPlayAnimPacket`.
pub const STATELESS_BLOCK_ENTITY_PLAY_ANIM: &str = "geckolib:stateless_block_entity_play_anim";
/// Channel id of `StatelessBlockEntityStopAnimPacket`.
pub const STATELESS_BLOCK_ENTITY_STOP_ANIM: &str = "geckolib:stateless_block_entity_stop_anim";
/// Channel id of `SingletonAnimTriggerPacket`.
pub const SINGLETON_ANIM_TRIGGER: &str = "geckolib:singleton_anim_trigger";
/// Channel id of `StopTriggeredSingletonAnimPacket`.
pub const STOP_TRIGGERED_SINGLETON_ANIM: &str = "geckolib:stop_triggered_singleton_anim";
/// Channel id of `StatelessSingletonPlayAnimPacket`.
pub const STATELESS_SINGLETON_PLAY_ANIM: &str = "geckolib:stateless_singleton_play_anim";
/// Channel id of `StatelessSingletonStopAnimPacket`.
pub const STATELESS_SINGLETON_STOP_ANIM: &str = "geckolib:stateless_singleton_stop_anim";

/// All 12 channel ids, in `GeckoLibNetworking.init`'s registration order.
pub const ALL_CHANNELS: [&str; 12] = [
    BLOCK_ENTITY_ANIM_TRIGGER,
    SINGLETON_ANIM_TRIGGER,
    ENTITY_ANIM_TRIGGER,
    STOP_TRIGGERED_BLOCK_ENTITY_ANIM,
    STOP_TRIGGERED_ENTITY_ANIM,
    STOP_TRIGGERED_SINGLETON_ANIM,
    STATELESS_ENTITY_PLAY_ANIM,
    STATELESS_BLOCK_ENTITY_PLAY_ANIM,
    STATELESS_SINGLETON_PLAY_ANIM,
    STATELESS_ENTITY_STOP_ANIM,
    STATELESS_BLOCK_ENTITY_STOP_ANIM,
    STATELESS_SINGLETON_STOP_ANIM,
];

/// Which animatable a payload is for.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    /// An entity by network id; `replaced` is `isReplacedEntity` (a `GeoReplacedEntity`, whose
    /// animatable belongs to the entity type, not the entity).
    Entity {
        /// The entity's network id.
        entity_id: i32,
        /// `isReplacedEntity`.
        replaced: bool,
    },
    /// A block entity at a position.
    BlockEntity {
        /// The block position.
        pos: [i32; 3],
    },
    /// A singleton animatable (a `GeoItem` stack): the Java class name of the item and the
    /// stack's `geckolib:stack_animatable_id`.
    Singleton {
        /// `syncableId`, the item's Java class name.
        syncable_id: String,
        /// `instanceId`.
        instance_id: i64,
    },
}

/// What a payload asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// `*AnimTriggerPacket`: trigger `anim` on `controller` (or the first controller that has
    /// it, when `None`).
    Trigger {
        /// Controller name, if given.
        controller: Option<String>,
        /// Triggerable animation name.
        anim: String,
    },
    /// `StopTriggered*AnimPacket`: stop a triggered animation, filtered by controller and
    /// animation name when given.
    StopTriggered {
        /// Controller name, if given.
        controller: Option<String>,
        /// Animation name, if given.
        anim: Option<String>,
    },
    /// `Stateless*PlayAnimPacket`.
    StatelessPlay(RawAnimation),
    /// `Stateless*StopAnimPacket`.
    StatelessStop(String),
}

/// One decoded GeckoLib payload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Payload {
    /// Who it is for.
    pub target: Target,
    /// What to do.
    pub action: Action,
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

fn classify(channel: &str) -> Option<(Family, Kind)> {
    Some(match channel {
        ENTITY_ANIM_TRIGGER => (Family::Entity, Kind::Trigger),
        STOP_TRIGGERED_ENTITY_ANIM => (Family::Entity, Kind::StopTriggered),
        STATELESS_ENTITY_PLAY_ANIM => (Family::Entity, Kind::StatelessPlay),
        STATELESS_ENTITY_STOP_ANIM => (Family::Entity, Kind::StatelessStop),
        BLOCK_ENTITY_ANIM_TRIGGER => (Family::BlockEntity, Kind::Trigger),
        STOP_TRIGGERED_BLOCK_ENTITY_ANIM => (Family::BlockEntity, Kind::StopTriggered),
        STATELESS_BLOCK_ENTITY_PLAY_ANIM => (Family::BlockEntity, Kind::StatelessPlay),
        STATELESS_BLOCK_ENTITY_STOP_ANIM => (Family::BlockEntity, Kind::StatelessStop),
        SINGLETON_ANIM_TRIGGER => (Family::Singleton, Kind::Trigger),
        STOP_TRIGGERED_SINGLETON_ANIM => (Family::Singleton, Kind::StopTriggered),
        STATELESS_SINGLETON_PLAY_ANIM => (Family::Singleton, Kind::StatelessPlay),
        STATELESS_SINGLETON_STOP_ANIM => (Family::Singleton, Kind::StatelessStop),
        _ => return None,
    })
}

fn channel_for(family: Family, kind: Kind) -> &'static str {
    match (family, kind) {
        (Family::Entity, Kind::Trigger) => ENTITY_ANIM_TRIGGER,
        (Family::Entity, Kind::StopTriggered) => STOP_TRIGGERED_ENTITY_ANIM,
        (Family::Entity, Kind::StatelessPlay) => STATELESS_ENTITY_PLAY_ANIM,
        (Family::Entity, Kind::StatelessStop) => STATELESS_ENTITY_STOP_ANIM,
        (Family::BlockEntity, Kind::Trigger) => BLOCK_ENTITY_ANIM_TRIGGER,
        (Family::BlockEntity, Kind::StopTriggered) => STOP_TRIGGERED_BLOCK_ENTITY_ANIM,
        (Family::BlockEntity, Kind::StatelessPlay) => STATELESS_BLOCK_ENTITY_PLAY_ANIM,
        (Family::BlockEntity, Kind::StatelessStop) => STATELESS_BLOCK_ENTITY_STOP_ANIM,
        (Family::Singleton, Kind::Trigger) => SINGLETON_ANIM_TRIGGER,
        (Family::Singleton, Kind::StopTriggered) => STOP_TRIGGERED_SINGLETON_ANIM,
        (Family::Singleton, Kind::StatelessPlay) => STATELESS_SINGLETON_PLAY_ANIM,
        (Family::Singleton, Kind::StatelessStop) => STATELESS_SINGLETON_STOP_ANIM,
    }
}

impl Payload {
    /// Decode the body of the payload received on `channel`.
    pub fn decode(channel: &str, body: &[u8]) -> Result<Self, DecodeError> {
        let (family, kind) =
            classify(channel).ok_or_else(|| DecodeError::UnknownChannel(channel.to_owned()))?;
        let mut r = Reader::new(body);
        let target = match family {
            Family::Entity => Target::Entity {
                entity_id: r.var_int()?,
                replaced: r.bool()?,
            },
            Family::BlockEntity => Target::BlockEntity {
                pos: r.block_pos()?,
            },
            Family::Singleton => Target::Singleton {
                syncable_id: r.string()?,
                instance_id: r.var_long()?,
            },
        };
        let action = match kind {
            Kind::Trigger => Action::Trigger {
                controller: r.opt_string()?,
                anim: r.string()?,
            },
            Kind::StopTriggered => Action::StopTriggered {
                controller: r.opt_string()?,
                anim: r.opt_string()?,
            },
            Kind::StatelessPlay => Action::StatelessPlay(r.raw_animation()?),
            Kind::StatelessStop => Action::StatelessStop(r.string()?),
        };
        r.finish()?;
        Ok(Self { target, action })
    }

    /// The channel this payload goes on.
    pub fn channel(&self) -> &'static str {
        let family = match self.target {
            Target::Entity { .. } => Family::Entity,
            Target::BlockEntity { .. } => Family::BlockEntity,
            Target::Singleton { .. } => Family::Singleton,
        };
        let kind = match self.action {
            Action::Trigger { .. } => Kind::Trigger,
            Action::StopTriggered { .. } => Kind::StopTriggered,
            Action::StatelessPlay(_) => Kind::StatelessPlay,
            Action::StatelessStop(_) => Kind::StatelessStop,
        };
        channel_for(family, kind)
    }

    /// Encode the body as Java GeckoLib's server writes it.
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::default();
        match &self.target {
            Target::Entity {
                entity_id,
                replaced,
            } => {
                w.var_int(*entity_id);
                w.bool(*replaced);
            }
            Target::BlockEntity { pos } => w.block_pos(*pos),
            Target::Singleton {
                syncable_id,
                instance_id,
            } => {
                w.string(syncable_id);
                w.var_long(*instance_id);
            }
        }
        match &self.action {
            Action::Trigger { controller, anim } => {
                w.opt_string(controller.as_deref());
                w.string(anim);
            }
            Action::StopTriggered { controller, anim } => {
                w.opt_string(controller.as_deref());
                w.opt_string(anim.as_deref());
            }
            Action::StatelessPlay(anim) => w.raw_animation(anim),
            Action::StatelessStop(anim) => w.string(anim),
        }
        w.bytes
    }
}
