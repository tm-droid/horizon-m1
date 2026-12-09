//! The object model: `Ref`, `Class`, `Object`, `Value`, `Field`, `Static`, `ClassInit`.
use super::*;
use std::any::Any;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::ThreadId;

pub type Ref = Option<Arc<dyn Object>>;

pub struct Class {
    /// Internal name, e.g. `java/lang/String`.
    pub name: &'static str,
    pub super_class: Option<&'static Class>,
    pub interfaces: &'static [&'static Class],
}

impl Class {
    pub fn java_name(&self) -> String {
        self.name.replace('/', ".")
    }
    pub fn is_assignable_to(&'static self, other: &'static Class) -> bool {
        std::ptr::eq(self, other)
            || self.super_class.is_some_and(|s| s.is_assignable_to(other))
            || self.interfaces.iter().any(|i| i.is_assignable_to(other))
    }
}

macro_rules! class {
    ($id:ident, $name:expr, $sup:expr, $ifs:expr) => {
        pub static $id: Class = Class { name: $name, super_class: $sup, interfaces: $ifs };
    };
}

class!(OBJECT, "java/lang/Object", None, &[]);
class!(COMPARABLE, "java/lang/Comparable", None, &[]);
class!(CHAR_SEQUENCE, "java/lang/CharSequence", None, &[]);
class!(NUMBER, "java/lang/Number", Some(&OBJECT), &[]);
class!(ITERABLE, "java/lang/Iterable", None, &[]);
class!(COLLECTION, "java/util/Collection", None, &[&ITERABLE]);
class!(LIST, "java/util/List", None, &[&COLLECTION]);
class!(SET, "java/util/Set", None, &[&COLLECTION]);
class!(MAP, "java/util/Map", None, &[]);
class!(MAP_ENTRY, "java/util/Map$Entry", None, &[]);
class!(ITERATOR, "java/util/Iterator", None, &[]);
class!(RECORD, "java/lang/Record", Some(&OBJECT), &[]);
class!(ENUM, "java/lang/Enum", Some(&OBJECT), &[&COMPARABLE]);

#[derive(Clone)]
pub enum Value {
    Void,
    Z(bool),
    B(i8),
    C(u16),
    S(i16),
    I(i32),
    J(i64),
    F(f32),
    D(f64),
    R(Ref),
}

impl Value {
    fn bad(&self) -> Throw {
        class_cast("unexpected Value type")
    }
    pub fn as_bool(&self) -> Result<bool, Throw> {
        match self {
            Value::Z(v) => Ok(*v),
            Value::I(v) => Ok(*v != 0),
            _ => Err(self.bad()),
        }
    }
    pub fn as_i32(&self) -> Result<i32, Throw> {
        match self {
            Value::I(v) => Ok(*v),
            Value::Z(v) => Ok(*v as i32),
            Value::B(v) => Ok(*v as i32),
            Value::C(v) => Ok(*v as i32),
            Value::S(v) => Ok(*v as i32),
            _ => Err(self.bad()),
        }
    }
    pub fn as_i64(&self) -> Result<i64, Throw> {
        match self {
            Value::J(v) => Ok(*v),
            _ => self.as_i32().map(|v| v as i64),
        }
    }
    pub fn as_f32(&self) -> Result<f32, Throw> {
        match self {
            Value::F(v) => Ok(*v),
            _ => Err(self.bad()),
        }
    }
    pub fn as_f64(&self) -> Result<f64, Throw> {
        match self {
            Value::D(v) => Ok(*v),
            Value::F(v) => Ok(*v as f64),
            _ => Err(self.bad()),
        }
    }
    pub fn as_ref(&self) -> Result<Ref, Throw> {
        match self {
            Value::R(r) => Ok(r.clone()),
            _ => Err(self.bad()),
        }
    }
}

/// A Java throwable in flight.
pub struct Throw(pub Ref);

impl std::fmt::Debug for Throw {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match downcast::<Throwable>(&self.0) {
            Some(t) => write!(f, "Throw({}: {:?})", t.class.java_name(), t.message),
            None => write!(f, "Throw(?)"),
        }
    }
}

pub trait Object: Any + Send + Sync {
    fn class(&self) -> &'static Class;
    fn as_any(&self) -> &dyn Any;
    /// Library -> mod callbacks by `"owner.name(desc)"` key.
    fn call(&self, method: &str, args: Vec<Value>) -> Result<Value, Throw> {
        let _ = args;
        Err(abstract_method(method))
    }
    /// Generated enums override this (see `enums`); `toString` then defaults to the constant name.
    fn enum_base(&self) -> Option<&enums::EnumBase> {
        None
    }
    /// Arrays report their length here (`arraylength` needs it without knowing the element type).
    fn array_length(&self) -> Option<usize> {
        None
    }
    /// `array.clone()`: a shallow copy of an array of any element type.
    fn array_clone(&self) -> Option<Ref> {
        None
    }
    fn java_equals(&self, other: &Ref) -> Result<bool, Throw> {
        Ok(other.as_ref().is_some_and(|o| Arc::as_ptr(o) as *const u8 == self as *const Self as *const u8))
    }
    fn java_hash_code(&self) -> Result<i32, Throw> {
        Ok(addr_hash(self as *const Self as *const u8 as usize))
    }
    fn java_to_string(&self) -> Result<Ref, Throw> {
        if let Some(b) = self.enum_base() {
            return Ok(b.name.clone());
        }
        let h = self.java_hash_code()?;
        Ok(jstr(&format!("{}@{:x}", self.class().java_name(), h)))
    }
}

pub fn addr_hash(p: usize) -> i32 {
    (((p >> 4) ^ (p >> 20)) as u32 & 0x7fff_ffff) as i32
}

pub fn identity_hash(r: &Ref) -> i32 {
    r.as_ref().map_or(0, |a| addr_hash(Arc::as_ptr(a) as *const u8 as usize))
}

pub fn rf<T: Object>(t: T) -> Ref {
    Some(Arc::new(t))
}

pub fn lk<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn downcast<T: Object>(r: &Ref) -> Option<&T> {
    r.as_ref().and_then(|a| a.as_any().downcast_ref::<T>())
}

/// `downcast` that throws: NullPointerException for null, ClassCastException for another class.
pub fn req<T: Object>(r: &Ref) -> Result<&T, Throw> {
    match r {
        None => Err(npe()),
        Some(a) => a.as_any().downcast_ref::<T>().ok_or_else(|| {
            class_cast(&format!("class {} cannot be cast to {}", a.class().java_name(), std::any::type_name::<T>()))
        }),
    }
}

pub fn instance_of(r: &Ref, c: &'static Class) -> bool {
    match r {
        None => false,
        Some(a) => std::ptr::eq(c, &OBJECT) || a.class().is_assignable_to(c),
    }
}

pub fn checkcast(r: Ref, c: &'static Class) -> Result<Ref, Throw> {
    match &r {
        Some(a) if !instance_of(&r, c) => {
            Err(class_cast(&format!("class {} cannot be cast to class {}", a.class().java_name(), c.java_name())))
        }
        _ => Ok(r),
    }
}

pub fn ref_eq(a: &Ref, b: &Ref) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => Arc::as_ptr(x) as *const u8 == Arc::as_ptr(y) as *const u8,
        _ => false,
    }
}

/// `a.equals(b)`; NullPointerException if `a` is null.
pub fn obj_equals(a: &Ref, b: &Ref) -> Result<bool, Throw> {
    match a {
        None => Err(npe()),
        Some(x) => {
            if ref_eq(a, b) {
                return Ok(true);
            }
            x.java_equals(b)
        }
    }
}

pub fn obj_hash(a: &Ref) -> Result<i32, Throw> {
    a.as_ref().ok_or_else(npe)?.java_hash_code()
}

/// `a.toString()`; NullPointerException if `a` is null.
pub fn obj_to_string(a: &Ref) -> Result<Ref, Throw> {
    a.as_ref().ok_or_else(npe)?.java_to_string()
}

/// Interior-mutable Java field. Never holds the lock across calls.
pub struct Field<T>(Mutex<T>);

impl<T: Clone> Field<T> {
    pub const fn new(v: T) -> Self {
        Field(Mutex::new(v))
    }
    pub fn get(&self) -> T {
        lk(&self.0).clone()
    }
    pub fn set(&self, v: T) {
        *lk(&self.0) = v;
    }
}

impl<T: Clone + Default> Default for Field<T> {
    fn default() -> Self {
        Field::new(T::default())
    }
}

/// Static field: `static X: Static<i32> = Static::new(0);`
pub type Static<T> = Field<T>;

/// JVM class initialisation: `<clinit>` runs once; the initialising thread re-entering gets through, other
/// threads wait; a failed initialiser makes later uses throw NoClassDefFoundError.
pub struct ClassInit {
    name: &'static str,
    st: Mutex<(u8, Option<ThreadId>)>,
    cv: Condvar,
}

pub type Once = ClassInit;

impl ClassInit {
    pub const fn new(name: &'static str) -> Self {
        ClassInit { name, st: Mutex::new((0, None)), cv: Condvar::new() }
    }
    pub fn ensure<F: FnOnce() -> Result<(), Throw>>(&self, clinit: F) -> Result<(), Throw> {
        let me = std::thread::current().id();
        let mut g = lk(&self.st);
        loop {
            match g.0 {
                2 => return Ok(()),
                3 => return Err(no_class_def(self.name)),
                1 if g.1 == Some(me) => return Ok(()),
                1 => g = self.cv.wait(g).unwrap_or_else(|e| e.into_inner()),
                _ => break,
            }
        }
        *g = (1, Some(me));
        drop(g);
        let r = clinit();
        let mut g = lk(&self.st);
        *g = (if r.is_ok() { 2 } else { 3 }, None);
        self.cv.notify_all();
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI32, Ordering};

    #[test]
    fn class_init_runs_once_and_recursion_returns() {
        static CI: ClassInit = ClassInit::new("p/A");
        static RUNS: AtomicI32 = AtomicI32::new(0);
        for _ in 0..3 {
            CI.ensure(|| {
                RUNS.fetch_add(1, Ordering::SeqCst);
                CI.ensure(|| unreachable!("a recursive request returns at once"))
            })
            .unwrap();
        }
        assert_eq!(RUNS.load(Ordering::SeqCst), 1);
    }
    #[test]
    fn class_init_failure_poisons_the_class() {
        static CI: ClassInit = ClassInit::new("p/B");
        assert!(CI.ensure(|| Err(npe())).is_err());
        let e = CI.ensure(|| Ok(())).err().unwrap();
        assert!(instance_of(&e.0, &NO_CLASS_DEF_FOUND_ERROR));
    }
    #[test]
    fn class_init_other_threads_wait() {
        static CI: ClassInit = ClassInit::new("p/C");
        static DONE: AtomicI32 = AtomicI32::new(0);
        let t = std::thread::spawn(|| {
            CI.ensure(|| {
                std::thread::sleep(std::time::Duration::from_millis(100));
                DONE.store(1, Ordering::SeqCst);
                Ok(())
            })
        });
        std::thread::sleep(std::time::Duration::from_millis(20));
        CI.ensure(|| unreachable!("the waiting thread must not run clinit")).unwrap();
        assert_eq!(DONE.load(Ordering::SeqCst), 1);
        t.join().unwrap().unwrap();
    }
}
