//! `net.fabricmc.fabric.api.event.Event`: a listener list.
use crate::jrt::*;
use std::any::Any;
/// @javaclass net/fabricmc/fabric/api/event/Event java/lang/Object - class
pub static EVENT: Class = Class { name: "net/fabricmc/fabric/api/event/Event", super_class: Some(&OBJECT), interfaces: &[] };
pub struct Ev;
impl Object for Ev {
    fn class(&self) -> &'static Class {
        &EVENT
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}
/// @java virtual net/fabricmc/fabric/api/event/Event.register(Ljava/lang/Object;)V
pub fn register(this: &Ref, l: &Ref) -> Result<(), Throw> {
    req::<Ev>(this)?;
    crate::compat::runtime::add_listener(l.clone());
    Ok(())
}
