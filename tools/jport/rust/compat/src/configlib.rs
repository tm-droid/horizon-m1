//! configlib (com.supermartijn642): the builder records settings; suppliers read the current host.
use crate::jrt::enums::values;
use crate::jrt::func::rust_fn;
use crate::jrt::string::{display, jstr};
use crate::jrt::*;
use crate::compat::runtime::{self, Def, Kind};
use std::any::Any;

/// @javaclass com/supermartijn642/configlib/api/IConfigBuilder - - interface
pub static I_CONFIG_BUILDER: Class = Class { name: "com/supermartijn642/configlib/api/IConfigBuilder", super_class: None, interfaces: &[] };
/// @javaclass com/supermartijn642/configlib/api/ConfigBuilders java/lang/Object - class
pub static CONFIG_BUILDERS: Class = Class { name: "com/supermartijn642/configlib/api/ConfigBuilders", super_class: Some(&OBJECT), interfaces: &[] };

pub struct Builder;
impl Object for Builder {
    fn class(&self) -> &'static Class {
        &I_CONFIG_BUILDER
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

const SUPPLIER_GET: &str = "java/util/function/Supplier.get()Ljava/lang/Object;";
const B: &str = "Lcom/supermartijn642/configlib/api/IConfigBuilder;";

/// @java static com/supermartijn642/configlib/api/ConfigBuilders.newTomlConfig(Ljava/lang/String;Ljava/lang/String;Z)Lcom/supermartijn642/configlib/api/IConfigBuilder;
pub fn new_toml_config(_modid: &Ref, _name: &Ref, _client: bool) -> Result<Ref, Throw> {
    Ok(rf(Builder))
}
/// @java virtual com/supermartijn642/configlib/api/IConfigBuilder.build()V
pub fn build(this: &Ref) -> Result<(), Throw> {
    req::<Builder>(this).map(|_| ())
}
/// @java virtual com/supermartijn642/configlib/api/IConfigBuilder.comment(Ljava/lang/String;)Lcom/supermartijn642/configlib/api/IConfigBuilder;
pub fn comment(this: &Ref, _c: &Ref) -> Result<Ref, Throw> {
    req::<Builder>(this)?;
    Ok(this.clone())
}
/// @java virtual com/supermartijn642/configlib/api/IConfigBuilder.dontSync()Lcom/supermartijn642/configlib/api/IConfigBuilder;
pub fn dont_sync(this: &Ref) -> Result<Ref, Throw> {
    req::<Builder>(this)?;
    Ok(this.clone())
}
/// @java virtual com/supermartijn642/configlib/api/IConfigBuilder.push(Ljava/lang/String;)Lcom/supermartijn642/configlib/api/IConfigBuilder;
pub fn push(this: &Ref, name: &Ref) -> Result<Ref, Throw> {
    req::<Builder>(this)?;
    runtime::push_path(&display(name)?);
    Ok(this.clone())
}
/// @java virtual com/supermartijn642/configlib/api/IConfigBuilder.pop()Lcom/supermartijn642/configlib/api/IConfigBuilder;
pub fn pop(this: &Ref) -> Result<Ref, Throw> {
    req::<Builder>(this)?;
    runtime::pop_path();
    Ok(this.clone())
}

fn supplier(f: impl Fn() -> Result<Ref, Throw> + Send + Sync + 'static) -> Ref {
    rust_fn(move |_key, _args| {
        debug_assert!(_key.is_empty() || _key == SUPPLIER_GET);
        f().map(Value::R)
    })
}

/// @java virtual com/supermartijn642/configlib/api/IConfigBuilder.define(Ljava/lang/String;Z)Ljava/util/function/Supplier;
pub fn define_bool(this: &Ref, name: &Ref, default: bool) -> Result<Ref, Throw> {
    req::<Builder>(this)?;
    let key = runtime::key_for(&display(name)?);
    runtime::add_setting(Def { key: key.clone(), kind: Kind::Bool(default) });
    Ok(supplier(move || {
        boxed::boolean_value_of(runtime::with_host(|h| h.and_then(|h| h.setting_bool(&key))).unwrap_or(default))
    }))
}
/// @java virtual com/supermartijn642/configlib/api/IConfigBuilder.define(Ljava/lang/String;Ljava/lang/Enum;)Ljava/util/function/Supplier;
pub fn define_enum(this: &Ref, name: &Ref, default: &Ref) -> Result<Ref, Throw> {
    req::<Builder>(this)?;
    let base = default.as_ref().ok_or_else(npe)?.enum_base().ok_or_else(|| class_cast("not an enum"))?;
    let (class, ord) = (base.class, base.ordinal);
    let key = runtime::key_for(&display(name)?);
    runtime::add_setting(Def { key: key.clone(), kind: Kind::Enum { class, default: ord } });
    Ok(supplier(move || {
        let vals = values(class);
        let idx = runtime::with_host(|h| h.and_then(|h| h.setting_choice(&key))).map_or(ord as usize, |i| i as usize);
        Ok(vals.get(idx).or_else(|| vals.get(ord as usize)).cloned().unwrap_or(None))
    }))
}
/// @java virtual com/supermartijn642/configlib/api/IConfigBuilder.define(Ljava/lang/String;Ljava/lang/String;II)Ljava/util/function/Supplier;
pub fn define_string(this: &Ref, name: &Ref, default: &Ref, _min: i32, _max: i32) -> Result<Ref, Throw> {
    req::<Builder>(this)?;
    let d = display(default)?;
    runtime::add_setting(Def { key: runtime::key_for(&display(name)?), kind: Kind::Str(d.clone()) });
    Ok(supplier(move || Ok(jstr(&d))))
}
#[allow(dead_code)]
const _: &str = B;
