//! `net.minecraft.world.item.ItemStack` and `Item` over the SDK's `ItemStack`/`ItemKey`. Component reads
//! go through the current host (`runtime::with_host`); outside a hook there is none and max damage reads 0.
use crate::compat::runtime;
use crate::jrt::*;
use mod_api::*;
use std::any::Any;

/// @javaclass net/minecraft/world/item/ItemStack java/lang/Object - class
pub static ITEM_STACK: Class = Class { name: "net/minecraft/world/item/ItemStack", super_class: Some(&OBJECT), interfaces: &[] };
/// @javaclass net/minecraft/world/item/Item java/lang/Object - class
pub static ITEM: Class = Class { name: "net/minecraft/world/item/Item", super_class: Some(&OBJECT), interfaces: &[] };

pub struct StackObj(pub ItemStack);
impl Object for StackObj {
    fn class(&self) -> &'static Class {
        &ITEM_STACK
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}
pub struct ItemObj(pub ItemKey);
impl Object for ItemObj {
    fn class(&self) -> &'static Class {
        &ITEM
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn java_equals(&self, o: &Ref) -> Result<bool, Throw> {
        Ok(downcast::<ItemObj>(o).is_some_and(|i| i.0 == self.0))
    }
    fn java_hash_code(&self) -> Result<i32, Throw> {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.0.hash(&mut h);
        Ok(h.finish() as i32)
    }
}

fn component(s: &ItemStack, id: &str) -> Option<Tag> {
    runtime::with_host(|h| ItemResource::of(s).value(h?, &ComponentId::new(id)?))
}
fn max_damage(s: &ItemStack) -> i32 {
    match component(s, "minecraft:max_damage") {
        Some(Tag::Int(m)) => m.max(0),
        _ => 0,
    }
}
fn damageable(s: &ItemStack) -> bool {
    max_damage(s) > 0 && component(s, "minecraft:unbreakable").is_none()
}
fn damage(s: &ItemStack) -> i32 {
    (s.damage() as i64).clamp(0, max_damage(s) as i64) as i32
}

/// @java virtual net/minecraft/world/item/ItemStack.getItem()Lnet/minecraft/world/item/Item;
pub fn get_item(this: &Ref) -> Result<Ref, Throw> {
    Ok(rf(ItemObj(req::<StackObj>(this)?.0.item())))
}
/// @java virtual net/minecraft/world/item/ItemStack.getMaxDamage()I
pub fn get_max_damage(this: &Ref) -> Result<i32, Throw> {
    Ok(max_damage(&req::<StackObj>(this)?.0))
}
/// @java virtual net/minecraft/world/item/ItemStack.getDamageValue()I
pub fn get_damage_value(this: &Ref) -> Result<i32, Throw> {
    Ok(damage(&req::<StackObj>(this)?.0))
}
/// @java virtual net/minecraft/world/item/ItemStack.isDamageableItem()Z
pub fn is_damageable_item(this: &Ref) -> Result<bool, Throw> {
    Ok(damageable(&req::<StackObj>(this)?.0))
}
/// @java virtual net/minecraft/world/item/ItemStack.isDamaged()Z
pub fn is_damaged(this: &Ref) -> Result<bool, Throw> {
    let s = &req::<StackObj>(this)?.0;
    Ok(damageable(s) && damage(s) > 0)
}
