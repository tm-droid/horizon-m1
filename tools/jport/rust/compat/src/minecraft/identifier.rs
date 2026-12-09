//! `net.minecraft.resources.Identifier`: `namespace:path`.
use crate::jrt::string::jstr;
use crate::jrt::*;
use std::any::Any;

/// @javaclass net/minecraft/resources/Identifier java/lang/Object - class
pub static IDENTIFIER: Class = Class { name: "net/minecraft/resources/Identifier", super_class: Some(&OBJECT), interfaces: &[] };

pub struct Ident {
    pub namespace: String,
    pub path: String,
}
impl Ident {
    /// From `namespace:path` (no colon means `minecraft`).
    pub fn parse(id: &str) -> Ref {
        let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
        rf(Ident { namespace: namespace.to_string(), path: path.to_string() })
    }
}
impl Object for Ident {
    fn class(&self) -> &'static Class {
        &IDENTIFIER
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn java_equals(&self, o: &Ref) -> Result<bool, Throw> {
        Ok(downcast::<Ident>(o).is_some_and(|i| i.namespace == self.namespace && i.path == self.path))
    }
    fn java_hash_code(&self) -> Result<i32, Throw> {
        let h = |s: &str| s.encode_utf16().fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(c as i32));
        Ok(h(&self.namespace).wrapping_mul(31).wrapping_add(h(&self.path)))
    }
    fn java_to_string(&self) -> Result<Ref, Throw> {
        Ok(jstr(&format!("{}:{}", self.namespace, self.path)))
    }
}
/// @java virtual net/minecraft/resources/Identifier.getNamespace()Ljava/lang/String;
pub fn get_namespace(this: &Ref) -> Result<Ref, Throw> {
    Ok(jstr(&req::<Ident>(this)?.namespace))
}
/// @java virtual net/minecraft/resources/Identifier.getPath()Ljava/lang/String;
pub fn get_path(this: &Ref) -> Result<Ref, Throw> {
    Ok(jstr(&req::<Ident>(this)?.path))
}
