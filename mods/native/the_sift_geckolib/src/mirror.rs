//! What a Fabric server running The Sift tells about each Sift entity, received on the entity
//! mirror channels Horizon fills for entity types a mod declares (`the_sift:entity/<type>`; see
//! `horizon-client`'s `net/entity_mirror.rs`), written into the [`facts`](crate::facts) store
//! the renderers read.
//!
//! Synched values are decoded by the serializer the server names, and only where
//! `the_sift-entity-data.json` (indices and serializers read from the 2.0.6 jar, with vanilla
//! 26.3's inherited ones) expects that serializer at that index for the entity's type: BYTE, INT,
//! FLOAT and BOOLEAN values, and the custom name (index 2, OPTIONAL_COMPONENT) as its plain text.
//! A value at an index the manifest does not list, or with another serializer, is skipped and
//! logged once per type and index.
use crate::facts::{Synced, facts};
use mod_api::{
    IPayloadContext, IPayloadHandler, PayloadBytes, PayloadHandleError, PayloadId, Registrar,
};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

/// The entity data manifest, as the jar has it.
const MANIFEST: &str = include_str!("../entity-data/the_sift-entity-data.json");

/// Message kinds (`net/entity_mirror.rs`).
const ADDED: u8 = 0;
const DATA: u8 = 1;
const MOTION: u8 = 2;
const ON_GROUND: u8 = 3;
const REMOVED: u8 = 4;
const EVENT: u8 = 5;
const PASSENGERS: u8 = 6;

/// Vanilla 26.3 serializer wire ids the renderers read.
const BYTE: i32 = 0;
const INT: i32 = 1;
const FLOAT: i32 = 3;
const OPTIONAL_COMPONENT: i32 = 6;
const BOOLEAN: i32 = 8;

/// `Entity.DATA_CUSTOM_NAME`.
const CUSTOM_NAME: u8 = 2;
/// `Sheep.handleEntityEvent`'s eat event, which starts `eatAnimationTick` at 40.
const EAT_EVENT: i8 = 10;
const EAT_TICKS: i32 = 40;

/// The mirror channel of entity type `the_sift:x`.
pub fn channel(entity_type: &str) -> String {
    let path = entity_type.strip_prefix("the_sift:").unwrap_or(entity_type);
    format!("the_sift:entity/{path}")
}

/// The manifest's serializer wire ids by entity type and index.
pub struct Manifest {
    types: HashMap<String, HashMap<u8, i32>>,
}

impl Manifest {
    fn parse(text: &str) -> Result<Self, String> {
        let root: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let mut types = HashMap::new();
        let entity_types = root["entity_types"]
            .as_object()
            .ok_or("no entity_types object")?;
        for (kind, row) in entity_types {
            let mut indices = HashMap::new();
            for part in ["inherited", "own"] {
                for entry in row[part].as_array().into_iter().flatten() {
                    let (Some(index), Some(wire)) =
                        (entry["index"].as_u64(), entry["wire_id"].as_i64())
                    else {
                        return Err(format!("{kind}: an entry without index or wire_id"));
                    };
                    indices.insert(index as u8, wire as i32);
                }
            }
            types.insert(kind.clone(), indices);
        }
        Ok(Self { types })
    }

    /// The serializer the manifest gives `entity_type`'s index `index`.
    pub fn serializer(&self, entity_type: &str, index: u8) -> Option<i32> {
        self.types.get(entity_type)?.get(&index).copied()
    }
}

/// The embedded manifest.
pub fn manifest() -> &'static Manifest {
    static MANIFEST_PARSED: LazyLock<Manifest> = LazyLock::new(|| {
        Manifest::parse(MANIFEST).unwrap_or_else(|e| {
            log::error!("the_sift: the entity data manifest does not read: {e}");
            Manifest {
                types: HashMap::new(),
            }
        })
    });
    &MANIFEST_PARSED
}

/// What the mirror keeps beside the facts: each mirrored entity's type and the client tick it
/// was added at (its `tickCount` is counted from there), the passengers each vehicle had, and the
/// nuzzles still grazing.
#[derive(Default)]
struct Mirror {
    types: HashMap<u32, &'static str>,
    added_at: HashMap<u32, u64>,
    passengers: HashMap<u32, Vec<u32>>,
    grazing: HashSet<u32>,
    warned: HashSet<(&'static str, u8)>,
}

static MIRROR: LazyLock<Mutex<Mirror>> = LazyLock::new(Mutex::default);

/// The client tick count a received value is stamped against.
fn now() -> u64 {
    geckolib::runtime().tick()
}

/// A bounded reader over one message.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.0.len() < n {
            return Err("message ends early".into());
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(head)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn bool(&mut self) -> Result<bool, String> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            b => Err(format!("bool byte {b}")),
        }
    }
    fn var_int(&mut self) -> Result<i32, String> {
        let mut value: u32 = 0;
        for shift in (0..35).step_by(7) {
            let b = self.u8()?;
            value |= u32::from(b & 0x7F) << shift;
            if b & 0x80 == 0 {
                return Ok(value as i32);
            }
        }
        Err("VarInt too long".into())
    }
    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_be_bytes(
            self.take(4)?.try_into().unwrap_or_default(),
        ))
    }
    fn f64(&mut self) -> Result<f64, String> {
        Ok(f64::from_be_bytes(
            self.take(8)?.try_into().unwrap_or_default(),
        ))
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_be_bytes(
            self.take(2)?.try_into().unwrap_or_default(),
        ))
    }
    fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_be_bytes(
            self.take(4)?.try_into().unwrap_or_default(),
        ))
    }
    fn nbt_string(&mut self) -> Result<String, String> {
        let len = usize::from(self.u16()?);
        Ok(String::from_utf8_lossy(self.take(len)?).into_owned())
    }
}

/// Skip one NBT payload of tag type `tag`.
fn skip_nbt(r: &mut Bytes<'_>, tag: u8, depth: u8) -> Result<(), String> {
    if depth > 32 {
        return Err("NBT too deep".into());
    }
    let sized = |n: usize, r: &mut Bytes<'_>| r.take(n).map(drop);
    match tag {
        1 => sized(1, r),
        2 => sized(2, r),
        3 | 5 => sized(4, r),
        4 | 6 => sized(8, r),
        7 => {
            let n = r.i32()?.max(0) as usize;
            sized(n, r)
        }
        8 => r.nbt_string().map(drop),
        9 => {
            let inner = r.u8()?;
            let n = r.i32()?.max(0);
            (0..n).try_for_each(|_| skip_nbt(r, inner, depth + 1))
        }
        10 => loop {
            let inner = r.u8()?;
            if inner == 0 {
                return Ok(());
            }
            r.nbt_string()?;
            skip_nbt(r, inner, depth + 1)?;
        },
        11 => {
            let n = r.i32()?.max(0) as usize;
            sized(n * 4, r)
        }
        12 => {
            let n = r.i32()?.max(0) as usize;
            sized(n * 8, r)
        }
        other => Err(format!("NBT tag {other}")),
    }
}

/// An OPTIONAL_COMPONENT value's plain text: a string tag, or a compound's `text` (the literal
/// a name tag gives). Other components read as no name.
fn optional_component_text(value: &[u8]) -> Result<Option<String>, String> {
    let mut r = Bytes(value);
    if !r.bool()? {
        return Ok(None);
    }
    match r.u8()? {
        8 => r.nbt_string().map(Some),
        10 => {
            let mut text = None;
            loop {
                let tag = r.u8()?;
                if tag == 0 {
                    return Ok(text);
                }
                let name = r.nbt_string()?;
                if tag == 8 && name == "text" {
                    text = Some(r.nbt_string()?);
                } else {
                    skip_nbt(&mut r, tag, 0)?;
                }
            }
        }
        _ => Ok(None),
    }
}

/// One synched value as the renderers read it, when its serializer is one they read.
fn synced(serializer: i32, value: &[u8]) -> Result<Option<Synced>, String> {
    let mut r = Bytes(value);
    Ok(Some(match serializer {
        BYTE => Synced::Byte(r.u8()?),
        INT => Synced::Int(r.var_int()?),
        FLOAT => Synced::Float(r.f32()?),
        BOOLEAN => Synced::Bool(r.bool()?),
        _ => return Ok(None),
    }))
}

/// Apply one mirror message about an entity of `entity_type`.
pub fn receive(entity_type: &'static str, body: &[u8]) -> Result<(), String> {
    let mut r = Bytes(body);
    let kind = r.u8()?;
    let id = r.var_int()? as u32;
    let mut mirror = MIRROR.lock().unwrap_or_else(PoisonError::into_inner);
    let tick = |mirror: &Mirror| {
        now().saturating_sub(mirror.added_at.get(&id).copied().unwrap_or(0)) as i64
    };
    match kind {
        ADDED => {
            let _position = [r.f64()?, r.f64()?, r.f64()?];
            let velocity = [r.f64()?, r.f64()?, r.f64()?];
            // A re-added id is a new entity: what was known of the old one goes.
            facts().remove(id);
            mirror.grazing.remove(&id);
            mirror.types.insert(id, entity_type);
            mirror.added_at.insert(id, now());
            facts().update(id, |f| f.delta_movement = Some(velocity));
        }
        DATA => {
            let tick_count = tick(&mirror);
            loop {
                let index = r.u8()?;
                if index == 0xFF {
                    break;
                }
                let serializer = r.var_int()?;
                let len = usize::try_from(r.var_int()?).map_err(|_| "negative length")?;
                let value = r.take(len)?;
                if manifest().serializer(entity_type, index) != Some(serializer) {
                    if mirror.warned.insert((entity_type, index)) {
                        log::warn!(
                            "the_sift: {entity_type} index {index} came as serializer {serializer}, \
                             not the manifest's {:?}; skipped",
                            manifest().serializer(entity_type, index)
                        );
                    }
                    continue;
                }
                if index == CUSTOM_NAME && serializer == OPTIONAL_COMPONENT {
                    let name = optional_component_text(value)?;
                    facts().update(id, |f| f.custom_name = name);
                } else if let Some(v) = synced(serializer, value)? {
                    facts().set_synced(id, index, v, tick_count);
                }
            }
        }
        MOTION => {
            let velocity = [r.f64()?, r.f64()?, r.f64()?];
            facts().update(id, |f| f.delta_movement = Some(velocity));
        }
        ON_GROUND => {
            let on_ground = r.bool()?;
            facts().update(id, |f| f.on_ground = Some(on_ground));
        }
        REMOVED => {
            facts().remove(id);
            mirror.types.remove(&id);
            mirror.added_at.remove(&id);
            mirror.passengers.remove(&id);
            mirror.grazing.remove(&id);
        }
        EVENT => {
            if r.0.first().map(|b| *b as i8) == Some(EAT_EVENT) && entity_type == "the_sift:nuzzle"
            {
                facts().update(id, |f| f.eat_animation_tick = EAT_TICKS);
                mirror.grazing.insert(id);
            }
        }
        PASSENGERS => {
            // `id` is the vehicle.
            let count = r.var_int()?.clamp(0, 1024);
            let mut riders = Vec::new();
            for _ in 0..count {
                riders.push(r.var_int()? as u32);
            }
            let is_blub = |m: &Mirror, e: u32| m.types.get(&e) == Some(&"the_sift:blub");
            let vehicle_is_blub = is_blub(&mirror, id);
            let first_is_blub = riders.first().is_some_and(|&p| is_blub(&mirror, p));
            for gone in mirror.passengers.get(&id).cloned().unwrap_or_default() {
                if !riders.contains(&gone) {
                    facts().update(gone, |f| f.vehicle_is_blub = false);
                }
            }
            for &rider in &riders {
                if mirror.types.contains_key(&rider) {
                    facts().update(rider, |f| f.vehicle_is_blub = vehicle_is_blub);
                }
            }
            if mirror.types.contains_key(&id) {
                facts().update(id, |f| f.first_passenger_is_blub = first_is_blub);
            }
            mirror.passengers.insert(id, riders);
        }
        other => return Err(format!("unknown mirror message kind {other}")),
    }
    Ok(())
}

/// Count the grazing nuzzles' eat animation down one client tick
/// (`Sheep.aiStep`'s `eatAnimationTick = Math.max(0, eatAnimationTick - 1)`).
pub fn tick() {
    let mut mirror = MIRROR.lock().unwrap_or_else(PoisonError::into_inner);
    mirror.grazing.retain(|&id| {
        let mut left = 0;
        facts().update(id, |f| {
            f.eat_animation_tick = (f.eat_animation_tick - 1).max(0);
            left = f.eat_animation_tick;
        });
        left > 0
    });
}

/// Forget every entity (the client left its level).
pub fn clear() {
    let mut mirror = MIRROR.lock().unwrap_or_else(PoisonError::into_inner);
    let warned = std::mem::take(&mut mirror.warned);
    *mirror = Mirror {
        warned,
        ..Mirror::default()
    };
}

/// The receiver of one type's mirror channel.
struct Receive(&'static str);

impl IPayloadHandler for Receive {
    fn handle(
        &self,
        payload: PayloadBytes,
        _context: &mut dyn IPayloadContext,
    ) -> Result<(), PayloadHandleError> {
        receive(self.0, &payload.0)
            .map_err(|e| PayloadHandleError::Failed(format!("{}: {e}", self.0)))
    }
}

/// Receive the mirror channel of every type The Sift draws with GeckoLib.
pub fn register(registrar: &mut dyn Registrar) {
    let mut payloads = registrar.payload_handlers();
    let mut view = payloads.registrar("1");
    for row in crate::entities::all() {
        view.play_raw_client(
            PayloadId(channel(row.entity_type)),
            Arc::new(Receive(row.entity_type)),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(id: i32, entries: &[(u8, i32, &[u8])]) -> Vec<u8> {
        let mut out = vec![DATA, id as u8];
        for (index, serializer, value) in entries {
            out.push(*index);
            out.push(*serializer as u8);
            out.push(value.len() as u8);
            out.extend_from_slice(value);
        }
        out.push(0xFF);
        out
    }

    #[test]
    fn the_manifest_reads_and_names_the_blub_s_own_indices() {
        let m = manifest();
        assert_eq!(m.serializer("the_sift:blub", 22), Some(INT));
        assert_eq!(m.serializer("the_sift:blub", 20), Some(BOOLEAN));
        assert_eq!(m.serializer("the_sift:singer", 17), Some(INT));
        assert_eq!(m.serializer("the_sift:blub", 2), Some(OPTIONAL_COMPONENT));
        assert_eq!(m.serializer("the_sift:blub", 40), None);
    }

    #[test]
    fn messages_fill_the_facts_store() {
        let id = 91;
        let mut added = vec![ADDED, id as u8];
        added.extend([0u8; 48]);
        added.push(0);
        receive("the_sift:blub", &added).unwrap();
        // Variant 2, flapping, a FLOAT where the manifest wants an INT (skipped), and a name.
        let name = [1u8, 8, 0, 6, b'm', b'i', b'e', b'l', b'o', b'n'];
        receive(
            "the_sift:blub",
            &data(
                id,
                &[
                    (22, INT, &[2]),
                    (20, BOOLEAN, &[1]),
                    (21, FLOAT, &[0, 0, 0, 0]),
                    (2, OPTIONAL_COMPONENT, &name),
                ],
            ),
        )
        .unwrap();
        let mut motion = vec![MOTION, id as u8];
        for v in [0.25f64, 0.0, 0.0] {
            motion.extend_from_slice(&v.to_be_bytes());
        }
        receive("the_sift:blub", &motion).unwrap();
        receive("the_sift:blub", &[ON_GROUND, id as u8, 0]).unwrap();
        let f = facts().get(id as u32).unwrap();
        assert_eq!(f.int(22), 2);
        assert!(f.bool(20));
        assert_eq!(f.get(21), None);
        assert_eq!(f.custom_name.as_deref(), Some("mielon"));
        assert_eq!(f.delta_movement, Some([0.25, 0.0, 0.0]));
        assert_eq!(f.on_ground, Some(false));
        receive("the_sift:blub", &[REMOVED, id as u8]).unwrap();
        assert!(facts().get(id as u32).is_none());
    }

    #[test]
    fn a_compound_name_reads_its_text() {
        // {"color": "red", "text": "Bo"} as network NBT.
        let mut v = vec![1u8, 10];
        v.extend([8, 0, 5]);
        v.extend(b"color");
        v.extend([0, 3]);
        v.extend(b"red");
        v.extend([8, 0, 4]);
        v.extend(b"text");
        v.extend([0, 2]);
        v.extend(b"Bo");
        v.push(0);
        assert_eq!(optional_component_text(&v).unwrap().as_deref(), Some("Bo"));
        assert_eq!(optional_component_text(&[0]).unwrap(), None);
    }

    #[test]
    fn a_nuzzle_grazes_for_forty_ticks() {
        let id = 92;
        receive("the_sift:nuzzle", &[EVENT, id as u8, EAT_EVENT as u8]).unwrap();
        assert_eq!(facts().get(id).unwrap().eat_animation_tick, 40);
        tick();
        assert_eq!(facts().get(id).unwrap().eat_animation_tick, 39);
    }
}
