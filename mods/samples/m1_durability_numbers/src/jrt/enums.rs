//! java.lang.Enum support. Generated enums embed an `EnumBase` and return it from `Object::enum_base`.
use super::string::display;
use super::*;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

pub struct EnumBase {
    pub name: Ref,
    pub ordinal: i32,
    pub class: &'static Class,
}

impl EnumBase {
    pub fn new(class: &'static Class, name: &str, ordinal: i32) -> Self {
        EnumBase { name: lit(name), ordinal, class }
    }
}

/// @java ctor java/lang/Enum.<init>(Ljava/lang/String;I)V
pub fn enum_init(name: Ref, ordinal: i32, class: &'static Class) -> EnumBase {
    EnumBase { name, ordinal, class }
}

type Reg = Mutex<HashMap<usize, Vec<Ref>>>;
fn reg() -> &'static Reg {
    static R: OnceLock<Reg> = OnceLock::new();
    R.get_or_init(Default::default)
}

/// Records an enum's constants (in ordinal order) so `valueOf` and `values` can find them.
pub fn register_enum(class: &'static Class, values: Vec<Ref>) {
    lk(reg()).insert(class as *const Class as usize, values);
}
pub fn values(class: &'static Class) -> Vec<Ref> {
    lk(reg()).get(&(class as *const Class as usize)).cloned().unwrap_or_default()
}
/// `Enum.valueOf(Class, String)` for an enum class.
pub fn value_of(class: &'static Class, name: &Ref) -> Result<Ref, Throw> {
    if name.is_none() {
        return Err(throw_new(&NULL_POINTER_EXCEPTION, Some("Name is null".into())));
    }
    let n = display(name)?;
    for v in values(class) {
        if let Some(b) = v.as_ref().and_then(|o| o.enum_base()) {
            if display(&b.name)? == n {
                return Ok(v);
            }
        }
    }
    Err(iae(&format!("No enum constant {}.{}", class.java_name().replace('$', "."), n)))
}

fn eb(this: &Ref) -> Result<&EnumBase, Throw> {
    this.as_ref().ok_or_else(npe)?.enum_base().ok_or_else(|| class_cast("not an enum"))
}

/// @java virtual java/lang/Enum.name()Ljava/lang/String;
pub fn name(this: &Ref) -> Result<Ref, Throw> {
    Ok(eb(this)?.name.clone())
}
/// @java virtual java/lang/Enum.ordinal()I
pub fn ordinal(this: &Ref) -> Result<i32, Throw> {
    Ok(eb(this)?.ordinal)
}
/// @java virtual java/lang/Enum.toString()Ljava/lang/String;
pub fn to_string(this: &Ref) -> Result<Ref, Throw> {
    obj_to_string(this)
}
/// @java virtual java/lang/Enum.compareTo(Ljava/lang/Enum;)I java/lang/Enum.compareTo(Ljava/lang/Object;)I
pub fn compare_to(this: &Ref, o: &Ref) -> Result<i32, Throw> {
    Ok(eb(this)?.ordinal - eb(o)?.ordinal)
}
/// @java static java/lang/Enum.valueOf(Ljava/lang/Class;Ljava/lang/String;)Ljava/lang/Enum;
pub fn enum_value_of(class: &Ref, name: &Ref) -> Result<Ref, Throw> {
    value_of(req::<objects::ClassObj>(class)?.class, name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::any::Any;

    class!(COLOR, "p/Outer$Color", Some(&ENUM), &[]);
    struct Color(EnumBase);
    impl Object for Color {
        fn class(&self) -> &'static Class {
            &COLOR
        }
        fn as_any(&self) -> &dyn Any {
            self
        }
        fn enum_base(&self) -> Option<&EnumBase> {
            Some(&self.0)
        }
    }

    #[test]
    fn registry_and_names() {
        let vals: Vec<Ref> =
            ["RED", "GREEN"].iter().enumerate().map(|(i, n)| rf(Color(EnumBase::new(&COLOR, n, i as i32)))).collect();
        register_enum(&COLOR, vals.clone());
        let g = value_of(&COLOR, &jstr("GREEN")).unwrap();
        assert!(ref_eq(&g, &vals[1]));
        assert_eq!(ordinal(&g).unwrap(), 1);
        assert_eq!(display(&to_string(&g).unwrap()).unwrap(), "GREEN");
        assert_eq!(compare_to(&vals[0], &g).unwrap(), -1);
        let e = value_of(&COLOR, &jstr("BLUE")).err().unwrap();
        assert_eq!(display(&get_message(&e.0).unwrap()).unwrap(), "No enum constant p.Outer.Color.BLUE");
        assert!(value_of(&COLOR, &None).is_err());
    }
}
