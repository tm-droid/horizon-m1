//! java.lang.Object / Class, java.util.Objects, natural ordering and the stable fallible sort.
use super::boxed::{compare_values, Boxed};
use super::func::comparator_compare;
use super::string::{display, JString};
use super::*;
use std::any::Any;

class!(CLASS, "java/lang/Class", Some(&OBJECT), &[]);

pub struct ClassObj {
    pub class: &'static Class,
}
impl Object for ClassObj {
    fn class(&self) -> &'static Class {
        &CLASS
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn java_equals(&self, o: &Ref) -> Result<bool, Throw> {
        Ok(downcast::<ClassObj>(o).is_some_and(|c| std::ptr::eq(c.class, self.class)))
    }
    fn java_hash_code(&self) -> Result<i32, Throw> {
        Ok(addr_hash(self.class as *const Class as usize))
    }
    fn java_to_string(&self) -> Result<Ref, Throw> {
        let kind = if self.class.super_class.is_none() && !std::ptr::eq(self.class, &OBJECT) { "interface " } else { "class " };
        Ok(jstr(&format!("{kind}{}", self.class.java_name())))
    }
}
struct Plain;
impl Object for Plain {
    fn class(&self) -> &'static Class {
        &OBJECT
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// @java ctor java/lang/Object.<init>()V
pub fn new_object() -> Result<Ref, Throw> {
    Ok(rf(Plain))
}
/// @java virtual java/lang/Object.equals(Ljava/lang/Object;)Z
pub fn object_equals(this: &Ref, o: &Ref) -> Result<bool, Throw> {
    obj_equals(this, o)
}
/// @java virtual java/lang/Object.hashCode()I
pub fn object_hash_code(this: &Ref) -> Result<i32, Throw> {
    obj_hash(this)
}
/// @java virtual java/lang/Object.toString()Ljava/lang/String;
pub fn object_to_string(this: &Ref) -> Result<Ref, Throw> {
    obj_to_string(this)
}
/// @java virtual java/lang/Object.getClass()Ljava/lang/Class;
pub fn get_class(this: &Ref) -> Result<Ref, Throw> {
    Ok(rf(ClassObj { class: this.as_ref().ok_or_else(npe)?.class() }))
}
/// @java virtual java/lang/Class.getName()Ljava/lang/String;
pub fn class_get_name(this: &Ref) -> Result<Ref, Throw> {
    Ok(jstr(&req::<ClassObj>(this)?.class.java_name()))
}
/// @java virtual java/lang/Class.getSimpleName()Ljava/lang/String;
pub fn class_get_simple_name(this: &Ref) -> Result<Ref, Throw> {
    let n = req::<ClassObj>(this)?.class.java_name();
    Ok(jstr(n.rsplit(['.', '$']).next().unwrap_or(&n)))
}

/// Null-safe `a.equals(b)`.
pub fn keq(a: &Ref, b: &Ref) -> Result<bool, Throw> {
    match (a, b) {
        (None, None) => Ok(true),
        (None, _) | (_, None) => Ok(false),
        _ => obj_equals(a, b),
    }
}
/// Null-safe `hashCode` (0 for null).
pub fn khash(a: &Ref) -> Result<i32, Throw> {
    if a.is_none() { Ok(0) } else { obj_hash(a) }
}

/// @java static java/util/Objects.equals(Ljava/lang/Object;Ljava/lang/Object;)Z
pub fn objects_equals(a: &Ref, b: &Ref) -> Result<bool, Throw> {
    keq(a, b)
}
/// @java static java/util/Objects.hashCode(Ljava/lang/Object;)I
pub fn objects_hash_code(a: &Ref) -> Result<i32, Throw> {
    khash(a)
}
/// @java static java/util/Objects.hash([Ljava/lang/Object;)I java/util/Arrays.hashCode([Ljava/lang/Object;)I
pub fn objects_hash(arr: &Ref) -> Result<i32, Throw> {
    if arr.is_none() {
        return Ok(0);
    }
    let mut h = 1i32;
    for x in array::to_vec::<Ref>(arr)? {
        h = h.wrapping_mul(31).wrapping_add(khash(&x)?);
    }
    Ok(h)
}
/// @java static java/util/Objects.toString(Ljava/lang/Object;)Ljava/lang/String;
pub fn objects_to_string(a: &Ref) -> Result<Ref, Throw> {
    Ok(jstr(&display(a)?))
}
/// @java static java/util/Objects.isNull(Ljava/lang/Object;)Z
pub fn is_null(a: &Ref) -> Result<bool, Throw> {
    Ok(a.is_none())
}
/// @java static java/util/Objects.nonNull(Ljava/lang/Object;)Z
pub fn non_null(a: &Ref) -> Result<bool, Throw> {
    Ok(a.is_some())
}
/// @java static java/util/Objects.requireNonNull(Ljava/lang/Object;)Ljava/lang/Object;
pub fn require_non_null(a: &Ref) -> Result<Ref, Throw> {
    if a.is_none() { Err(npe()) } else { Ok(a.clone()) }
}
/// @java static java/util/Objects.requireNonNull(Ljava/lang/Object;Ljava/lang/String;)Ljava/lang/Object;
pub fn require_non_null_msg(a: &Ref, msg: &Ref) -> Result<Ref, Throw> {
    if a.is_none() { Err(throw_new(&NULL_POINTER_EXCEPTION, msg.as_ref().map(|_| display(msg)).transpose()?)) } else { Ok(a.clone()) }
}
/// @java static java/util/Objects.requireNonNullElse(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;
pub fn require_non_null_else(a: &Ref, d: &Ref) -> Result<Ref, Throw> {
    if a.is_some() { Ok(a.clone()) } else { require_non_null_msg(d, &jstr("defaultObj")) }
}

fn cmp_units(a: &[u16], b: &[u16]) -> i32 {
    for (x, y) in a.iter().zip(b) {
        if x != y {
            return *x as i32 - *y as i32;
        }
    }
    a.len() as i32 - b.len() as i32
}
/// `((Comparable) a).compareTo(b)` for strings, boxes, enums and mod classes implementing Comparable.
pub fn natural_compare(a: &Ref, b: &Ref) -> Result<i32, Throw> {
    let x = a.as_ref().ok_or_else(npe)?;
    if b.is_none() {
        return Err(npe());
    }
    if let (Some(p), Some(q)) = (downcast::<JString>(a), downcast::<JString>(b)) {
        return Ok(cmp_units(p.utf16(), q.utf16()));
    }
    if let (Some(p), Some(q)) = (downcast::<Boxed>(a), downcast::<Boxed>(b)) {
        return compare_values(&p.v, &q.v).ok_or_else(|| class_cast("not comparable"));
    }
    if let (Some(p), Some(q)) = (x.enum_base(), b.as_ref().and_then(|y| y.enum_base())) {
        return Ok(p.ordinal - q.ordinal);
    }
    x.call("java/lang/Comparable.compareTo(Ljava/lang/Object;)I", vec![Value::R(b.clone())])?.as_i32()
}

/// Stable merge sort with a fallible comparator (Java's `List.sort` is stable too).
pub fn sort_by<T>(v: Vec<T>, cmp: &mut dyn FnMut(&T, &T) -> Result<i32, Throw>) -> Result<Vec<T>, Throw> {
    if v.len() <= 1 {
        return Ok(v);
    }
    let mut left = v;
    let right = left.split_off(left.len() / 2);
    let (left, right) = (sort_by(left, cmp)?, sort_by(right, cmp)?);
    let mut out = Vec::with_capacity(left.len() + right.len());
    let (mut l, mut r) = (left.into_iter().peekable(), right.into_iter().peekable());
    while let (Some(x), Some(y)) = (l.peek(), r.peek()) {
        if cmp(x, y)? > 0 {
            out.extend(r.next());
        } else {
            out.extend(l.next());
        }
    }
    out.extend(l);
    out.extend(r);
    Ok(out)
}
/// Sorts references by `cmp` (a Comparator, or null for natural order).
pub fn sort_refs(v: Vec<Ref>, cmp: &Ref) -> Result<Vec<Ref>, Throw> {
    if cmp.is_none() {
        sort_by(v, &mut |a, b| natural_compare(a, b))
    } else {
        sort_by(v, &mut |a, b| comparator_compare(cmp, a, b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_order_and_sort() {
        assert_eq!(natural_compare(&jstr("apple"), &jstr("apricot")).unwrap(), 'p' as i32 - 'r' as i32);
        assert_eq!(natural_compare(&jstr("ab"), &jstr("abcd")).unwrap(), -2);
        assert!(natural_compare(&None, &jstr("a")).is_err());
        let v: Vec<Ref> = ["b", "c", "a"].iter().map(|s| jstr(s)).collect();
        let s = sort_refs(v, &None).unwrap();
        let t: Vec<String> = s.iter().map(|x| display(x).unwrap()).collect();
        assert_eq!(t, ["a", "b", "c"]);
        let pairs = vec![(2, 'a'), (1, 'b'), (2, 'c'), (1, 'd')];
        let s = sort_by(pairs, &mut |x, y| Ok(x.0 - y.0)).unwrap();
        assert_eq!(s.iter().map(|p| p.1).collect::<String>(), "bdac");
    }

    #[test]
    fn objects_helpers() {
        assert!(keq(&None, &None).unwrap() && !keq(&jstr("a"), &None).unwrap());
        assert_eq!(khash(&jstr("hello")).unwrap(), 99162322);
        let arr = array::from_vec(&array::ARRAY_OBJECT, vec![jstr("a"), None]);
        assert_eq!(objects_hash(&arr).unwrap(), (31 + 97) * 31);
        let c = get_class(&jstr("x")).unwrap();
        assert_eq!(display(&class_get_name(&c).unwrap()).unwrap(), "java.lang.String");
        assert_eq!(display(&class_get_simple_name(&c).unwrap()).unwrap(), "String");
        assert!(require_non_null(&None).is_err());
    }
}
