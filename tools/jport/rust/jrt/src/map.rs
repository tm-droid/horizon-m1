//! java.util.HashMap / LinkedHashMap / HashSet / LinkedHashSet / Set.of / Map.of with Java's iteration order.
//! A HashMap iterates by bucket (`spread(hash) & (capacity-1)`), insertion order inside a bucket; the capacity
//! starts at 16 (or `tableSizeFor` of the requested size) and doubles when `size > capacity * 3/4`.
//! Views (`keySet`, `values`, `entrySet`) are snapshots, not live views.
use super::func::*;
use super::list::{new_list, ENTRY_SET_VIEW, KEY_SET_VIEW, VALUES_VIEW};
use super::objects::{keq, khash};
use super::string::display;
use super::*;
use std::any::Any;
use std::collections::HashMap as StdMap;
use std::sync::Mutex;

class!(HASH_MAP, "java/util/HashMap", Some(&OBJECT), &[&MAP]);
class!(LINKED_HASH_MAP, "java/util/LinkedHashMap", Some(&HASH_MAP), &[&MAP]);
class!(HASH_SET, "java/util/HashSet", Some(&OBJECT), &[&SET]);
class!(LINKED_HASH_SET, "java/util/LinkedHashSet", Some(&HASH_SET), &[&SET]);
class!(IMMUTABLE_SET, "java/util/ImmutableCollections$SetN", Some(&OBJECT), &[&SET]);
class!(IMMUTABLE_MAP, "java/util/ImmutableCollections$MapN", Some(&OBJECT), &[&MAP]);
class!(SIMPLE_ENTRY, "java/util/AbstractMap$SimpleEntry", Some(&OBJECT), &[&MAP_ENTRY]);

type Entry = (i32, Ref, Ref);
pub struct JMap {
    ents: Vec<Option<Entry>>,
    idx: StdMap<i32, Vec<usize>>,
    live: usize,
    cap: usize,
}
fn spread(h: i32) -> i32 {
    h ^ ((h as u32) >> 16) as i32
}
fn table_size_for(n: i32) -> usize {
    (n.max(1) as usize).next_power_of_two()
}
impl JMap {
    fn new(cap: usize) -> JMap {
        JMap { ents: vec![], idx: StdMap::new(), live: 0, cap }
    }
    fn find(&self, h: i32, k: &Ref) -> Result<Option<usize>, Throw> {
        if let Some(b) = self.idx.get(&h) {
            for &i in b {
                if let Some((_, key, _)) = &self.ents[i] {
                    if keq(k, key)? {
                        return Ok(Some(i));
                    }
                }
            }
        }
        Ok(None)
    }
    pub(crate) fn put(&mut self, k: &Ref, v: &Ref) -> Result<Option<Ref>, Throw> {
        let h = spread(khash(k)?);
        if let Some(i) = self.find(h, k)? {
            let e = self.ents[i].as_mut().unwrap_or_else(|| unreachable!());
            return Ok(Some(std::mem::replace(&mut e.2, v.clone())));
        }
        self.ents.push(Some((h, k.clone(), v.clone())));
        self.idx.entry(h).or_default().push(self.ents.len() - 1);
        self.live += 1;
        while self.live > self.cap * 3 / 4 {
            self.cap *= 2;
        }
        Ok(None)
    }
    fn get(&self, k: &Ref) -> Result<Option<Ref>, Throw> {
        let h = spread(khash(k)?);
        Ok(self.find(h, k)?.and_then(|i| self.ents[i].as_ref().map(|e| e.2.clone())))
    }
    fn remove(&mut self, k: &Ref) -> Result<Option<Ref>, Throw> {
        let h = spread(khash(k)?);
        let Some(i) = self.find(h, k)? else { return Ok(None) };
        let e = self.ents[i].take();
        if let Some(b) = self.idx.get_mut(&h) {
            b.retain(|&j| j != i);
        }
        self.live -= 1;
        if self.ents.len() > 32 && self.live * 2 < self.ents.len() {
            let all: Vec<Entry> = self.ents.drain(..).flatten().collect();
            self.idx.clear();
            for (j, e) in all.iter().enumerate() {
                self.idx.entry(e.0).or_default().push(j);
            }
            self.ents = all.into_iter().map(Some).collect();
        }
        Ok(e.map(|e| e.2))
    }
    fn ordered(&self, linked: bool) -> Vec<(Ref, Ref)> {
        let mut v: Vec<&Entry> = self.ents.iter().flatten().collect();
        if !linked {
            let mask = (self.cap - 1) as i32;
            v.sort_by_key(|e| e.0 & mask); // stable: insertion order inside a bucket
        }
        v.into_iter().map(|e| (e.1.clone(), e.2.clone())).collect()
    }
}

pub struct MapObj {
    pub class: &'static Class,
    pub linked: bool,
    pub set: bool,
    pub immutable: bool,
    pub m: Mutex<JMap>,
}
impl MapObj {
    pub fn check_mut(&self) -> Result<(), Throw> {
        if self.immutable { Err(throw_new(&UNSUPPORTED_OPERATION_EXCEPTION, None)) } else { Ok(()) }
    }
    pub fn entries(&self) -> Vec<(Ref, Ref)> {
        lk(&self.m).ordered(self.linked)
    }
    pub fn keys(&self) -> Vec<Ref> {
        self.entries().into_iter().map(|e| e.0).collect()
    }
    pub fn len(&self) -> usize {
        lk(&self.m).live
    }
    pub fn put(&self, k: &Ref, v: &Ref) -> Result<Option<Ref>, Throw> {
        self.check_mut()?;
        lk(&self.m).put(k, v)
    }
    pub fn get(&self, k: &Ref) -> Result<Option<Ref>, Throw> {
        lk(&self.m).get(k)
    }
    pub fn remove(&self, k: &Ref) -> Result<Option<Ref>, Throw> {
        self.check_mut()?;
        lk(&self.m).remove(k)
    }
    pub fn clear(&self) -> Result<(), Throw> {
        self.check_mut()?;
        let mut m = lk(&self.m);
        let cap = m.cap;
        *m = JMap::new(cap);
        Ok(())
    }
}
impl Object for MapObj {
    fn class(&self) -> &'static Class {
        self.class
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn java_equals(&self, o: &Ref) -> Result<bool, Throw> {
        let Some(p) = downcast::<MapObj>(o) else { return Ok(false) };
        if p.set != self.set || p.len() != self.len() {
            return Ok(false);
        }
        for (k, v) in self.entries() {
            match p.get(&k)? {
                Some(w) if self.set || keq(&v, &w)? => {}
                _ => return Ok(false),
            }
        }
        Ok(true)
    }
    fn java_hash_code(&self) -> Result<i32, Throw> {
        let mut h = 0i32;
        for (k, v) in self.entries() {
            h = h.wrapping_add(if self.set { khash(&k)? } else { khash(&k)? ^ khash(&v)? });
        }
        Ok(h)
    }
    fn java_to_string(&self) -> Result<Ref, Throw> {
        let mut parts = vec![];
        for (k, v) in self.entries() {
            parts.push(if self.set { display(&k)? } else { format!("{}={}", display(&k)?, display(&v)?) });
        }
        let (a, b) = if self.set { ('[', ']') } else { ('{', '}') };
        Ok(jstr(&format!("{a}{}{b}", parts.join(", "))))
    }
}

pub struct EntryObj {
    k: Ref,
    v: Mutex<Ref>,
}
impl Object for EntryObj {
    fn class(&self) -> &'static Class {
        &SIMPLE_ENTRY
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn java_equals(&self, o: &Ref) -> Result<bool, Throw> {
        match downcast::<EntryObj>(o) {
            Some(p) => Ok(keq(&self.k, &p.k)? && keq(&lk(&self.v), &lk(&p.v))?),
            None => Ok(false),
        }
    }
    fn java_hash_code(&self) -> Result<i32, Throw> {
        Ok(khash(&self.k)? ^ khash(&lk(&self.v))?)
    }
    fn java_to_string(&self) -> Result<Ref, Throw> {
        Ok(jstr(&format!("{}={}", display(&self.k)?, display(&lk(&self.v))?)))
    }
}
pub fn new_entry(k: Ref, v: Ref) -> Ref {
    rf(EntryObj { k, v: Mutex::new(v) })
}

pub(crate) fn mk(class: &'static Class, linked: bool, set: bool, immutable: bool, cap: usize) -> MapObj {
    MapObj { class, linked, set, immutable, m: Mutex::new(JMap::new(cap)) }
}
fn mo(this: &Ref) -> Result<&MapObj, Throw> {
    req::<MapObj>(this)
}
fn map_cap(size: usize) -> usize {
    if size == 0 { 16 } else { table_size_for((size as f32 / 0.75 + 1.0) as i32) }
}

/// @java ctor java/util/HashMap.<init>()V
pub fn new_hash_map() -> Result<Ref, Throw> {
    Ok(rf(mk(&HASH_MAP, false, false, false, 16)))
}
/// @java ctor java/util/HashMap.<init>(I)V
pub fn new_hash_map_cap(n: i32) -> Result<Ref, Throw> {
    if n < 0 {
        return Err(iae(&format!("Illegal initial capacity: {n}")));
    }
    Ok(rf(mk(&HASH_MAP, false, false, false, table_size_for(n))))
}
/// @java ctor java/util/HashMap.<init>(Ljava/util/Map;)V
pub fn new_hash_map_copy(m: &Ref) -> Result<Ref, Throw> {
    let src = mo(m)?;
    let r = rf(mk(&HASH_MAP, false, false, false, map_cap(src.len())));
    put_all(&r, m)?;
    Ok(r)
}
/// @java ctor java/util/LinkedHashMap.<init>()V
pub fn new_linked_hash_map() -> Result<Ref, Throw> {
    Ok(rf(mk(&LINKED_HASH_MAP, true, false, false, 16)))
}
/// @java ctor java/util/LinkedHashMap.<init>(Ljava/util/Map;)V
pub fn new_linked_hash_map_copy(m: &Ref) -> Result<Ref, Throw> {
    let r = new_linked_hash_map()?;
    put_all(&r, m)?;
    Ok(r)
}
/// @java ctor java/util/HashSet.<init>()V
pub fn new_hash_set() -> Result<Ref, Throw> {
    Ok(rf(mk(&HASH_SET, false, true, false, 16)))
}
/// @java ctor java/util/HashSet.<init>(I)V
pub fn new_hash_set_cap(n: i32) -> Result<Ref, Throw> {
    if n < 0 {
        return Err(iae(&format!("Illegal initial capacity: {n}")));
    }
    Ok(rf(mk(&HASH_SET, false, true, false, table_size_for(n))))
}
/// @java ctor java/util/HashSet.<init>(Ljava/util/Collection;)V
pub fn new_hash_set_coll(c: &Ref) -> Result<Ref, Throw> {
    let items = collection::elements(c)?;
    let cap = table_size_for(((items.len() as f32 / 0.75) as i32 + 1).max(16));
    let r = rf(mk(&HASH_SET, false, true, false, cap));
    let s = mo(&r)?;
    for x in &items {
        s.put(x, &None)?;
    }
    Ok(r)
}
/// @java ctor java/util/LinkedHashSet.<init>()V
pub fn new_linked_hash_set() -> Result<Ref, Throw> {
    Ok(rf(mk(&LINKED_HASH_SET, true, true, false, 16)))
}
/// @java ctor java/util/LinkedHashSet.<init>(Ljava/util/Collection;)V
pub fn new_linked_hash_set_coll(c: &Ref) -> Result<Ref, Throw> {
    let r = new_linked_hash_set()?;
    for x in collection::elements(c)? {
        mo(&r)?.put(&x, &None)?;
    }
    Ok(r)
}

/// @java virtual java/util/{Map,HashMap,LinkedHashMap}.put(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;
pub fn put(this: &Ref, k: &Ref, v: &Ref) -> Result<Ref, Throw> {
    Ok(mo(this)?.put(k, v)?.unwrap_or(None))
}
/// @java virtual java/util/{Map,HashMap,LinkedHashMap}.get(Ljava/lang/Object;)Ljava/lang/Object;
pub fn get(this: &Ref, k: &Ref) -> Result<Ref, Throw> {
    Ok(mo(this)?.get(k)?.unwrap_or(None))
}
/// @java virtual java/util/{Map,HashMap,LinkedHashMap}.getOrDefault(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;
pub fn get_or_default(this: &Ref, k: &Ref, d: &Ref) -> Result<Ref, Throw> {
    Ok(mo(this)?.get(k)?.unwrap_or_else(|| d.clone()))
}
/// @java virtual java/util/{Map,HashMap,LinkedHashMap}.containsKey(Ljava/lang/Object;)Z
pub fn contains_key(this: &Ref, k: &Ref) -> Result<bool, Throw> {
    Ok(mo(this)?.get(k)?.is_some())
}
/// @java virtual java/util/{Map,HashMap,LinkedHashMap}.containsValue(Ljava/lang/Object;)Z
pub fn contains_value(this: &Ref, v: &Ref) -> Result<bool, Throw> {
    for (_, w) in mo(this)?.entries() {
        if keq(v, &w)? {
            return Ok(true);
        }
    }
    Ok(false)
}
/// @java virtual java/util/{Map,HashMap,LinkedHashMap}.remove(Ljava/lang/Object;)Ljava/lang/Object;
pub fn remove(this: &Ref, k: &Ref) -> Result<Ref, Throw> {
    Ok(mo(this)?.remove(k)?.unwrap_or(None))
}
/// @java virtual java/util/{Map,HashMap,LinkedHashMap}.putAll(Ljava/util/Map;)V
pub fn put_all(this: &Ref, other: &Ref) -> Result<(), Throw> {
    let m = mo(this)?;
    for (k, v) in mo(other)?.entries() {
        m.put(&k, &v)?;
    }
    Ok(())
}
/// @java virtual java/util/{Map,HashMap,LinkedHashMap}.putIfAbsent(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;
pub fn put_if_absent(this: &Ref, k: &Ref, v: &Ref) -> Result<Ref, Throw> {
    let m = mo(this)?;
    match m.get(k)? {
        Some(old) if old.is_some() => Ok(old),
        _ => {
            m.put(k, v)?;
            Ok(None)
        }
    }
}
/// @java virtual java/util/{Map,HashMap,LinkedHashMap}.computeIfAbsent(Ljava/lang/Object;Ljava/util/function/Function;)Ljava/lang/Object;
pub fn compute_if_absent(this: &Ref, k: &Ref, f: &Ref) -> Result<Ref, Throw> {
    let m = mo(this)?;
    if let Some(old) = m.get(k)? {
        if old.is_some() {
            return Ok(old);
        }
    }
    let v = function_apply(f, k)?;
    if v.is_some() {
        m.put(k, &v)?;
    }
    Ok(v)
}
/// @java virtual java/util/{Map,HashMap,LinkedHashMap}.merge(Ljava/lang/Object;Ljava/lang/Object;Ljava/util/function/BiFunction;)Ljava/lang/Object;
pub fn merge(this: &Ref, k: &Ref, v: &Ref, f: &Ref) -> Result<Ref, Throw> {
    if v.is_none() {
        return Err(npe());
    }
    let m = mo(this)?;
    let new = match m.get(k)? {
        Some(old) if old.is_some() => bi_function_apply(f, &old, v)?,
        _ => v.clone(),
    };
    if new.is_none() {
        m.remove(k)?;
    } else {
        m.put(k, &new)?;
    }
    Ok(new)
}
/// @java virtual java/util/{Map,HashMap,LinkedHashMap}.forEach(Ljava/util/function/BiConsumer;)V
pub fn for_each(this: &Ref, f: &Ref) -> Result<(), Throw> {
    for (k, v) in mo(this)?.entries() {
        bi_consumer_accept(f, &k, &v)?;
    }
    Ok(())
}
/// @java virtual java/util/{Map,HashMap,LinkedHashMap}.keySet()Ljava/util/Set;
pub fn key_set(this: &Ref) -> Result<Ref, Throw> {
    Ok(new_list(&KEY_SET_VIEW, mo(this)?.keys(), false))
}
/// @java virtual java/util/{Map,HashMap,LinkedHashMap}.values()Ljava/util/Collection;
pub fn values(this: &Ref) -> Result<Ref, Throw> {
    Ok(new_list(&VALUES_VIEW, mo(this)?.entries().into_iter().map(|e| e.1).collect(), false))
}
/// @java virtual java/util/{Map,HashMap,LinkedHashMap}.entrySet()Ljava/util/Set;
pub fn entry_set(this: &Ref) -> Result<Ref, Throw> {
    Ok(new_list(&ENTRY_SET_VIEW, mo(this)?.entries().into_iter().map(|(k, v)| new_entry(k, v)).collect(), false))
}
/// @java virtual java/util/Map.size()I java/util/HashMap.size()I java/util/LinkedHashMap.size()I
pub fn size(this: &Ref) -> Result<i32, Throw> {
    Ok(mo(this)?.len() as i32)
}
/// @java virtual java/util/Map.isEmpty()Z java/util/HashMap.isEmpty()Z java/util/LinkedHashMap.isEmpty()Z
pub fn is_empty(this: &Ref) -> Result<bool, Throw> {
    Ok(mo(this)?.len() == 0)
}
/// @java virtual java/util/Map.clear()V java/util/HashMap.clear()V java/util/LinkedHashMap.clear()V
pub fn clear(this: &Ref) -> Result<(), Throw> {
    mo(this)?.clear()
}

fn entry_of(this: &Ref) -> Result<&EntryObj, Throw> {
    req::<EntryObj>(this)
}
/// @java virtual java/util/Map$Entry.getKey()Ljava/lang/Object;
pub fn entry_get_key(this: &Ref) -> Result<Ref, Throw> {
    Ok(entry_of(this)?.k.clone())
}
/// @java virtual java/util/Map$Entry.getValue()Ljava/lang/Object;
pub fn entry_get_value(this: &Ref) -> Result<Ref, Throw> {
    Ok(lk(&entry_of(this)?.v).clone())
}
/// @java virtual java/util/Map$Entry.setValue(Ljava/lang/Object;)Ljava/lang/Object;
pub fn entry_set_value(this: &Ref, v: &Ref) -> Result<Ref, Throw> {
    Ok(std::mem::replace(&mut *lk(&entry_of(this)?.v), v.clone()))
}
/// @java static java/util/Map.entry(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map$Entry;
pub fn map_entry(k: &Ref, v: &Ref) -> Result<Ref, Throw> {
    if k.is_none() || v.is_none() { Err(npe()) } else { Ok(new_entry(k.clone(), v.clone())) }
}

/// Immutable map from pairs; null keys or values and duplicate keys throw like `Map.of`.
pub fn map_of_pairs(pairs: &[(&Ref, &Ref)]) -> Result<Ref, Throw> {
    let r = mk(&IMMUTABLE_MAP, true, false, false, 16);
    for (k, v) in pairs {
        if k.is_none() || v.is_none() {
            return Err(npe());
        }
        if r.put(k, v)?.is_some() {
            return Err(iae(&format!("duplicate key: {}", display(k)?)));
        }
    }
    Ok(rf(MapObj { immutable: true, ..r }))
}
/// @java static java/util/Map.of()Ljava/util/Map;
pub fn map_of0() -> Result<Ref, Throw> {
    map_of_pairs(&[])
}
/// @java static java/util/Map.of(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map;
pub fn map_of1(k1: &Ref, v1: &Ref) -> Result<Ref, Throw> {
    map_of_pairs(&[(k1, v1)])
}
/// @java static java/util/Map.of(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map;
pub fn map_of2(k1: &Ref, v1: &Ref, k2: &Ref, v2: &Ref) -> Result<Ref, Throw> {
    map_of_pairs(&[(k1, v1), (k2, v2)])
}
/// @java static java/util/Map.of(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Map;
pub fn map_of3(k1: &Ref, v1: &Ref, k2: &Ref, v2: &Ref, k3: &Ref, v3: &Ref) -> Result<Ref, Throw> {
    map_of_pairs(&[(k1, v1), (k2, v2), (k3, v3)])
}

/// Immutable set (iteration order is unspecified in Java; this one keeps insertion order).
pub fn set_of_vec(items: Vec<Ref>) -> Result<Ref, Throw> {
    let r = mk(&IMMUTABLE_SET, true, true, false, 16);
    for x in &items {
        if x.is_none() {
            return Err(npe());
        }
        if r.put(x, &None)?.is_some() {
            return Err(iae(&format!("duplicate element: {}", display(x)?)));
        }
    }
    Ok(rf(MapObj { immutable: true, ..r }))
}
/// @java static java/util/Set.of([Ljava/lang/Object;)Ljava/util/Set;
pub fn set_of_array(a: &Ref) -> Result<Ref, Throw> {
    set_of_vec(array::to_vec::<Ref>(a)?)
}
/// @java static java/util/Set.of()Ljava/util/Set;
pub fn set_of0() -> Result<Ref, Throw> {
    set_of_vec(vec![])
}
/// @java static java/util/Set.of(Ljava/lang/Object;)Ljava/util/Set;
pub fn set_of1(a: &Ref) -> Result<Ref, Throw> {
    set_of_vec(vec![a.clone()])
}
/// @java static java/util/Set.of(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Set;
pub fn set_of2(a: &Ref, b: &Ref) -> Result<Ref, Throw> {
    set_of_vec(vec![a.clone(), b.clone()])
}
/// @java static java/util/Set.of(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/Set;
pub fn set_of3(a: &Ref, b: &Ref, c: &Ref) -> Result<Ref, Throw> {
    set_of_vec(vec![a.clone(), b.clone(), c.clone()])
}
/// @java static java/util/Set.copyOf(Ljava/util/Collection;)Ljava/util/Set;
pub fn set_copy_of(c: &Ref) -> Result<Ref, Throw> {
    let r = mk(&IMMUTABLE_SET, true, true, false, 16);
    for x in collection::elements(c)? {
        r.put(&x, &None)?;
    }
    Ok(rf(MapObj { immutable: true, ..r }))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn int(i: i32) -> Ref {
        boxed::integer_value_of(i).unwrap()
    }
    fn show(r: &Ref) -> String {
        display(&obj_to_string(r).unwrap()).unwrap()
    }
    #[test]
    fn hash_set_order_matches_java() {
        // buckets (cap 16): 33 -> 1, 17 -> 1 (after 33), 100 -> 4, 5 -> 5
        let s = new_hash_set().unwrap();
        for i in [100, 5, 33, 17] {
            collection::add(&s, &int(i)).unwrap();
        }
        assert_eq!(show(&s), "[33, 17, 100, 5]");
        assert!(!collection::add(&s, &int(5)).unwrap());
        assert_eq!(collection::size(&s).unwrap(), 4);
    }
    #[test]
    fn hash_map_string_keys_and_growth() {
        // "a".."e" hash to 97..101, buckets 1..5 of 16
        let m = new_hash_map().unwrap();
        for (i, k) in ["e", "d", "c", "b", "a"].iter().enumerate() {
            put(&m, &jstr(k), &int(i as i32)).unwrap();
        }
        assert_eq!(show(&m), "{a=4, b=3, c=2, d=1, e=0}");
        // 13 integers 0..12 force a resize to 32; order stays ascending for small ints
        let g = new_hash_map().unwrap();
        for i in (0..13).rev() {
            put(&g, &int(i), &int(i)).unwrap();
        }
        assert_eq!(mo(&g).unwrap().keys().iter().map(|k| display(k).unwrap()).collect::<Vec<_>>().join(","), "0,1,2,3,4,5,6,7,8,9,10,11,12");
        assert_eq!(display(&get(&g, &int(7)).unwrap()).unwrap(), "7");
        assert!(remove(&g, &int(7)).unwrap().is_some() && !contains_key(&g, &int(7)).unwrap());
    }
    #[test]
    fn linked_and_immutable() {
        let m = new_linked_hash_map().unwrap();
        for k in ["z", "a", "m"] {
            put(&m, &jstr(k), &jstr(k)).unwrap();
        }
        assert_eq!(show(&m), "{z=z, a=a, m=m}");
        assert_eq!(show(&merge(&m, &jstr("a"), &jstr("!"), &func::rust_fn(|_, a| Ok(a[1].clone()))).unwrap()), "!");
        let o = map_of1(&jstr("k"), &int(1)).unwrap();
        assert!(put(&o, &jstr("j"), &int(2)).is_err());
        assert!(map_of2(&jstr("k"), &int(1), &jstr("k"), &int(2)).is_err());
        assert!(set_of2(&int(1), &int(1)).is_err());
        assert!(obj_equals(&set_of2(&int(1), &int(2)).unwrap(), &set_copy_of(&set_of2(&int(2), &int(1)).unwrap()).unwrap()).unwrap());
    }
}
