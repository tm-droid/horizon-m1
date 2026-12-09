//! Java arrays (`Array<T>` per element type), `multianewarray`, and the `java.util.Arrays` subset.
use super::*;
use std::any::Any;
use std::sync::Mutex;

class!(ARRAY_Z, "[Z", Some(&OBJECT), &[]);
class!(ARRAY_B, "[B", Some(&OBJECT), &[]);
class!(ARRAY_C, "[C", Some(&OBJECT), &[]);
class!(ARRAY_S, "[S", Some(&OBJECT), &[]);
class!(ARRAY_I, "[I", Some(&OBJECT), &[]);
class!(ARRAY_J, "[J", Some(&OBJECT), &[]);
class!(ARRAY_F, "[F", Some(&OBJECT), &[]);
class!(ARRAY_D, "[D", Some(&OBJECT), &[]);
class!(ARRAY_OBJECT, "[Ljava/lang/Object;", Some(&OBJECT), &[]);
class!(ARRAY_STRING, "[Ljava/lang/String;", Some(&OBJECT), &[]);

/// An array of `T`: `bool`, `i8`, `u16`, `i16`, `i32`, `i64`, `f32`, `f64` or `Ref`. Reference arrays of
/// other element types use their own `Class` static (generated code declares them).
pub struct Array<T> {
    pub class: &'static Class,
    pub data: Mutex<Vec<T>>,
}

impl<T: Clone + Send + Sync + 'static> Object for Array<T> {
    fn class(&self) -> &'static Class {
        self.class
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn array_length(&self) -> Option<usize> {
        Some(lk(&self.data).len())
    }
    fn array_clone(&self) -> Option<Ref> {
        Some(from_vec(self.class, lk(&self.data).clone()))
    }
}

/// `array.clone()`: NullPointerException for null.
pub fn clone_ref(a: &Ref) -> Result<Ref, Throw> {
    a.as_ref().ok_or_else(npe)?.array_clone().ok_or_else(|| class_cast("not an array"))
}

pub fn from_vec<T: Clone + Send + Sync + 'static>(class: &'static Class, v: Vec<T>) -> Ref {
    rf(Array { class, data: Mutex::new(v) })
}
/// `newarray` / `anewarray`: NegativeArraySizeException for a negative length.
pub fn new<T: Clone + Send + Sync + 'static>(class: &'static Class, len: i32, init: T) -> Result<Ref, Throw> {
    if len < 0 {
        return Err(negative_size(len));
    }
    Ok(from_vec(class, vec![init; len as usize]))
}
pub fn new_z(n: i32) -> Result<Ref, Throw> { new(&ARRAY_Z, n, false) }
pub fn new_b(n: i32) -> Result<Ref, Throw> { new(&ARRAY_B, n, 0i8) }
pub fn new_c(n: i32) -> Result<Ref, Throw> { new(&ARRAY_C, n, 0u16) }
pub fn new_s(n: i32) -> Result<Ref, Throw> { new(&ARRAY_S, n, 0i16) }
pub fn new_i(n: i32) -> Result<Ref, Throw> { new(&ARRAY_I, n, 0i32) }
pub fn new_j(n: i32) -> Result<Ref, Throw> { new(&ARRAY_J, n, 0i64) }
pub fn new_f(n: i32) -> Result<Ref, Throw> { new(&ARRAY_F, n, 0f32) }
pub fn new_d(n: i32) -> Result<Ref, Throw> { new(&ARRAY_D, n, 0f64) }
pub fn new_ref(class: &'static Class, n: i32) -> Result<Ref, Throw> { new(class, n, None::<std::sync::Arc<dyn Object>>) }

/// `xaload`: AIOOBE when out of range, NPE for a null array.
pub fn get<T: Clone + Send + Sync + 'static>(a: &Ref, i: i32) -> Result<T, Throw> {
    let d = lk(&req::<Array<T>>(a)?.data);
    usize::try_from(i).ok().and_then(|u| d.get(u).cloned()).ok_or_else(|| aioobe(i, d.len()))
}
/// `xastore`.
pub fn set<T: Clone + Send + Sync + 'static>(a: &Ref, i: i32, v: T) -> Result<(), Throw> {
    let mut d = lk(&req::<Array<T>>(a)?.data);
    let n = d.len();
    match usize::try_from(i).ok().and_then(|u| d.get_mut(u)) {
        Some(slot) => {
            *slot = v;
            Ok(())
        }
        None => Err(aioobe(i, n)),
    }
}
/// `arraylength`.
pub fn length(a: &Ref) -> Result<i32, Throw> {
    let o = a.as_ref().ok_or_else(npe)?;
    Ok(o.array_length().ok_or_else(|| class_cast("not an array"))? as i32)
}
pub fn to_vec<T: Clone + Send + Sync + 'static>(a: &Ref) -> Result<Vec<T>, Throw> {
    Ok(lk(&req::<Array<T>>(a)?.data).clone())
}

/// `multianewarray`: `classes[d]` is the array class at depth `d` (all but the last dimension, which `leaf` builds).
pub fn multi_new(classes: &[&'static Class], dims: &[i32], leaf: &dyn Fn(i32) -> Result<Ref, Throw>) -> Result<Ref, Throw> {
    if let Some(n) = dims.iter().find(|n| **n < 0) {
        return Err(negative_size(*n));
    }
    fn go(classes: &[&'static Class], dims: &[i32], leaf: &dyn Fn(i32) -> Result<Ref, Throw>) -> Result<Ref, Throw> {
        if dims.len() == 1 {
            return leaf(dims[0]);
        }
        let mut v = Vec::with_capacity(dims[0] as usize);
        for _ in 0..dims[0] {
            v.push(go(&classes[1..], &dims[1..], leaf)?);
        }
        Ok(from_vec(classes[0], v))
    }
    go(classes, dims, leaf)
}

/// @java static java/util/Arrays.stream([Ljava/lang/Object;)Ljava/util/stream/Stream;
pub fn stream_obj(a: &Ref) -> Result<Ref, Throw> {
    Ok(stream::from_values(&stream::STREAM, to_vec::<Ref>(a)?.into_iter().map(Value::R).collect()))
}
/// @java static java/util/Arrays.stream([I)Ljava/util/stream/IntStream;
pub fn stream_int(a: &Ref) -> Result<Ref, Throw> {
    Ok(stream::from_values(&stream::INT_STREAM, to_vec::<i32>(a)?.into_iter().map(Value::I).collect()))
}
/// @java static java/util/Arrays.asList([Ljava/lang/Object;)Ljava/util/List;
pub fn as_list(a: &Ref) -> Result<Ref, Throw> {
    Ok(list::new_list(&list::ARRAY_LIST, to_vec::<Ref>(a)?, false))
}
/// @java static java/util/Arrays.fill([II)V
pub fn fill_i(a: &Ref, v: i32) -> Result<(), Throw> {
    lk(&req::<Array<i32>>(a)?.data).iter_mut().for_each(|x| *x = v);
    Ok(())
}
/// @java static java/util/Arrays.fill([Ljava/lang/Object;Ljava/lang/Object;)V
pub fn fill_obj(a: &Ref, v: &Ref) -> Result<(), Throw> {
    lk(&req::<Array<Ref>>(a)?.data).iter_mut().for_each(|x| *x = v.clone());
    Ok(())
}
/// @java static java/util/Arrays.copyOf([II)[I
pub fn copy_of_i(a: &Ref, n: i32) -> Result<Ref, Throw> {
    if n < 0 {
        return Err(negative_size(n));
    }
    let mut v = to_vec::<i32>(a)?;
    v.resize(n as usize, 0);
    Ok(from_vec(&ARRAY_I, v))
}
/// @java static java/util/Arrays.copyOf([Ljava/lang/Object;I)[Ljava/lang/Object;
pub fn copy_of_obj(a: &Ref, n: i32) -> Result<Ref, Throw> {
    if n < 0 {
        return Err(negative_size(n));
    }
    let class = req::<Array<Ref>>(a)?.class;
    let mut v = to_vec::<Ref>(a)?;
    v.resize(n as usize, None);
    Ok(from_vec(class, v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_and_sizes() {
        let a = new_i(3).unwrap();
        set(&a, 2, 7i32).unwrap();
        assert_eq!(get::<i32>(&a, 2).unwrap(), 7);
        assert_eq!(length(&a).unwrap(), 3);
        let e = get::<i32>(&a, 3).unwrap_err();
        assert_eq!(super::string::display(&get_message(&e.0).unwrap()).unwrap(), "Index 3 out of bounds for length 3");
        assert!(get::<i32>(&a, -1).is_err());
        assert!(set(&a, 5, 1i32).is_err());
        assert!(new_i(-1).is_err());
        assert!(get::<i32>(&None, 0).is_err());
        assert_eq!(a.as_ref().unwrap().class().name, "[I");
    }

    #[test]
    fn multi_and_copy() {
        let m = multi_new(&[&ARRAY_OBJECT], &[2, 3], &new_i).unwrap();
        assert_eq!(length(&m).unwrap(), 2);
        let row = get::<Ref>(&m, 1).unwrap();
        assert_eq!(length(&row).unwrap(), 3);
        assert!(multi_new(&[&ARRAY_OBJECT], &[2, -3], &new_i).is_err());
        let a = from_vec(&ARRAY_I, vec![1, 2]);
        assert_eq!(to_vec::<i32>(&copy_of_i(&a, 4).unwrap()).unwrap(), [1, 2, 0, 0]);
        fill_i(&a, 9).unwrap();
        assert_eq!(to_vec::<i32>(&a).unwrap(), [9, 9]);
    }
}
