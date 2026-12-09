//! Entrypoint interfaces. The converter drives the entrypoints; these only exist as classes.
use crate::jrt::*;

/// @javaclass net/fabricmc/api/ModInitializer - - interface
pub static MOD_INITIALIZER: Class = Class { name: "net/fabricmc/api/ModInitializer", super_class: None, interfaces: &[] };
/// @javaclass net/fabricmc/api/ClientModInitializer - - interface
pub static CLIENT_MOD_INITIALIZER: Class = Class { name: "net/fabricmc/api/ClientModInitializer", super_class: None, interfaces: &[] };
/// @javaclass net/fabricmc/fabric/api/client/item/v1/ItemTooltipCallback - - interface
pub static ITEM_TOOLTIP_CALLBACK: Class = Class { name: "net/fabricmc/fabric/api/client/item/v1/ItemTooltipCallback", super_class: None, interfaces: &[] };
