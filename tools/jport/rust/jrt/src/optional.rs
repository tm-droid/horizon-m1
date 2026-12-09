//! java.util.Optional.
use super::func::*;
use super::objects::keq;
use super::string::display;
use super::*;
use std::any::Any;

class!(OPTIONAL, "java/util/Optional", Some(&OBJECT), &[]);

pub struct Optional {
    v: Ref,
}
impl Object for Optional {
    fn class(&self) -> &'static Class {
        &OPTIONAL
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn java_equals(&self, o: &Ref) -> Result<bool, Throw> {
        match downcast::<Optional>(o) {
            Some(p) => keq(&self.v, &p.v),
            None => Ok(false),
        }
    }
    fn java_hash_code(&self) -> Result<i32, Throw> {
        objects::khash(&self.v)
    }
    fn java_to_string(&self) -> Result<Ref, Throw> {
        Ok(jstr(&if self.v.is_some() { format!("Optional[{}]", display(&self.v)?) } else { "Optional.empty".into() }))
    }
}
fn op(this: &Ref) -> Result<&Optional, Throw> {
    req::<Optional>(this)
}
fn mk(v: Ref) -> Result<Ref, Throw> {
    Ok(rf(Optional { v }))
}

/// @java static java/util/Optional.empty()Ljava/util/Optional;
pub fn empty() -> Result<Ref, Throw> {
    mk(None)
}
/// @java static java/util/Optional.of(Ljava/lang/Object;)Ljava/util/Optional;
pub fn of(v: &Ref) -> Result<Ref, Throw> {
    if v.is_none() { Err(npe()) } else { mk(v.clone()) }
}
/// @java static java/util/Optional.ofNullable(Ljava/lang/Object;)Ljava/util/Optional;
pub fn of_nullable(v: &Ref) -> Result<Ref, Throw> {
    mk(v.clone())
}
/// @java virtual java/util/Optional.isPresent()Z
pub fn is_present(this: &Ref) -> Result<bool, Throw> {
    Ok(op(this)?.v.is_some())
}
/// @java virtual java/util/Optional.isEmpty()Z
pub fn is_empty(this: &Ref) -> Result<bool, Throw> {
    Ok(op(this)?.v.is_none())
}
/// @java virtual java/util/Optional.get()Ljava/lang/Object; java/util/Optional.orElseThrow()Ljava/lang/Object;
pub fn get(this: &Ref) -> Result<Ref, Throw> {
    let v = &op(this)?.v;
    if v.is_none() { Err(nsee("No value present")) } else { Ok(v.clone()) }
}
/// @java virtual java/util/Optional.orElse(Ljava/lang/Object;)Ljava/lang/Object;
pub fn or_else(this: &Ref, d: &Ref) -> Result<Ref, Throw> {
    let v = &op(this)?.v;
    Ok(if v.is_some() { v.clone() } else { d.clone() })
}
/// @java virtual java/util/Optional.orElseGet(Ljava/util/function/Supplier;)Ljava/lang/Object;
pub fn or_else_get(this: &Ref, s: &Ref) -> Result<Ref, Throw> {
    let v = &op(this)?.v;
    if v.is_some() { Ok(v.clone()) } else { supplier_get(s) }
}
/// @java virtual java/util/Optional.orElseThrow(Ljava/util/function/Supplier;)Ljava/lang/Object;
pub fn or_else_throw(this: &Ref, s: &Ref) -> Result<Ref, Throw> {
    let v = &op(this)?.v;
    if v.is_some() { Ok(v.clone()) } else { Err(Throw(supplier_get(s)?)) }
}
/// @java virtual java/util/Optional.ifPresent(Ljava/util/function/Consumer;)V
pub fn if_present(this: &Ref, c: &Ref) -> Result<(), Throw> {
    let v = &op(this)?.v;
    if v.is_some() { consumer_accept(c, v) } else { Ok(()) }
}
/// @java virtual java/util/Optional.map(Ljava/util/function/Function;)Ljava/util/Optional;
pub fn map(this: &Ref, f: &Ref) -> Result<Ref, Throw> {
    let v = &op(this)?.v;
    if v.is_some() { mk(function_apply(f, v)?) } else { empty() }
}
/// @java virtual java/util/Optional.filter(Ljava/util/function/Predicate;)Ljava/util/Optional;
pub fn filter(this: &Ref, p: &Ref) -> Result<Ref, Throw> {
    let v = &op(this)?.v;
    if v.is_some() && !predicate_test(p, v)? { empty() } else { Ok(this.clone()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn optional_behaviour() {
        let o = of(&jstr("x")).unwrap();
        assert_eq!(display(&obj_to_string(&o).unwrap()).unwrap(), "Optional[x]");
        assert_eq!(display(&obj_to_string(&empty().unwrap()).unwrap()).unwrap(), "Optional.empty");
        assert!(of(&None).is_err());
        assert!(get(&empty().unwrap()).is_err());
        assert!(obj_equals(&o, &of_nullable(&jstr("x")).unwrap()).unwrap());
        let e = empty().unwrap();
        assert_eq!(display(&or_else(&e, &jstr("d")).unwrap()).unwrap(), "d");
        assert!(is_empty(&map(&e, &None).unwrap()).unwrap());
    }
}
