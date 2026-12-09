//! `BuiltInRegistries.ITEM`: item key -> `Identifier`, from the SDK's registration slot names.
use crate::compat::minecraft::{identifier::Ident, item_stack::ItemObj};
use crate::jrt::*;
use std::any::Any;

/// @javaclass net/minecraft/core/registries/BuiltInRegistries java/lang/Object - class
pub static BUILT_IN_REGISTRIES: Class = Class { name: "net/minecraft/core/registries/BuiltInRegistries", super_class: Some(&OBJECT), interfaces: &[] };
/// @javaclass net/minecraft/core/DefaultedRegistry java/lang/Object - class
pub static DEFAULTED_REGISTRY: Class = Class { name: "net/minecraft/core/DefaultedRegistry", super_class: Some(&OBJECT), interfaces: &[] };

pub struct ItemRegistry;
impl Object for ItemRegistry {
    fn class(&self) -> &'static Class {
        &DEFAULTED_REGISTRY
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}
/// @java field net/minecraft/core/registries/BuiltInRegistries.ITEM:Lnet/minecraft/core/DefaultedRegistry;
pub fn item() -> Ref {
    rf(ItemRegistry)
}
/// The id of an item that has none in the SDK is `minecraft:air` (vanilla's default for an unknown item).
/// @java virtual net/minecraft/core/DefaultedRegistry.getKey(Ljava/lang/Object;)Lnet/minecraft/resources/Identifier;
pub fn get_key(this: &Ref, item: &Ref) -> Result<Ref, Throw> {
    req::<ItemRegistry>(this)?;
    let key = req::<ItemObj>(item)?.0;
    Ok(Ident::parse(mod_api::__private::item_key_id(key).unwrap_or("minecraft:air")))
}
