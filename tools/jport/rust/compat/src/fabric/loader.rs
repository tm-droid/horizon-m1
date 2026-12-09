//! `FabricLoader`: only `isModLoaded` is answered. True for the converted mod's own id and the platform
//! ids `minecraft`, `fabric`, `fabric-api`, `fabricloader`; false for every other mod.
use crate::compat::runtime;
use crate::jrt::string::display;
use crate::jrt::*;
use std::any::Any;

/// @javaclass net/fabricmc/loader/api/FabricLoader - - interface
pub static FABRIC_LOADER: Class = Class { name: "net/fabricmc/loader/api/FabricLoader", super_class: None, interfaces: &[] };
pub struct Loader;
impl Object for Loader {
    fn class(&self) -> &'static Class {
        &FABRIC_LOADER
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}
/// @java static net/fabricmc/loader/api/FabricLoader.getInstance()Lnet/fabricmc/loader/api/FabricLoader;
pub fn get_instance() -> Result<Ref, Throw> {
    Ok(rf(Loader))
}
/// @java virtual net/fabricmc/loader/api/FabricLoader.isModLoaded(Ljava/lang/String;)Z
pub fn is_mod_loaded(this: &Ref, id: &Ref) -> Result<bool, Throw> {
    req::<Loader>(this)?;
    let id = display(id)?;
    Ok(matches!(id.as_str(), "minecraft" | "fabric" | "fabric-api" | "fabricloader") || id == runtime::mod_id())
}
