//! `net.minecraft.world.item.TooltipFlag`.
use crate::jrt::*;
use std::any::Any;
/// @javaclass net/minecraft/world/item/TooltipFlag - - interface
pub static TOOLTIP_FLAG: Class = Class { name: "net/minecraft/world/item/TooltipFlag", super_class: None, interfaces: &[] };
pub struct Flag(pub bool);
impl Object for Flag {
    fn class(&self) -> &'static Class {
        &TOOLTIP_FLAG
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}
/// @java virtual net/minecraft/world/item/TooltipFlag.isAdvanced()Z
pub fn is_advanced(this: &Ref) -> Result<bool, Throw> {
    Ok(req::<Flag>(this)?.0)
}
