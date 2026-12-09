//! `Collection` / `Iterator` / `Collections`: operations that work on every collection jrt provides, and on
//! mod classes through `Iterable.iterator()`.
use super::func::*;
use super::list::{new_list, ListObj, IMMUTABLE_LIST};
use super::map::MapObj;
use super::objects::{keq, sort_refs};
use super::*;
use std::any::Any;
use std::sync::Mutex;

class!(ITER_OBJ, "java/util/Iterator", None, &[]);

/// Snapshot iterator. `owner` receives `remove()`.
pub struct IterObj {
    items: Vec<Ref>,
    st: Mutex<(usize, usize, bool)>, // (cursor, removed, can remove)
    owner: Ref,
}
impl Object for IterObj {
    fn class(&self) -> &'static Class {
        &ITER_OBJ
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}
pub fn new_iter(items: Vec<Ref>, owner: Ref) -> Ref {
    rf(IterObj { items, st: Mutex::new((0, 0, false)), owner })
}

/// @java virtual java/util/Iterator.hasNext()Z
pub fn has_next(this: &Ref) -> Result<bool, Throw> {
    if let Some(it) = downcast::<IterObj>(this) {
        return Ok(lk(&it.st).0 < it.items.len());
    }
    this.as_ref().ok_or_else(npe)?.call("java/util/Iterator.hasNext()Z", vec![])?.as_bool()
}
/// @java virtual java/util/Iterator.next()Ljava/lang/Object;
pub fn next(this: &Ref) -> Result<Ref, Throw> {
    if let Some(it) = downcast::<IterObj>(this) {
        let mut st = lk(&it.st);
        let x = it.items.get(st.0).cloned().ok_or_else(|| nsee(""))?;
        st.0 += 1;
        st.2 = true;
        return Ok(x);
    }
    this.as_ref().ok_or_else(npe)?.call("java/util/Iterator.next()Ljava/lang/Object;", vec![])?.as_ref()
}
/// @java virtual java/util/Iterator.remove()V
pub fn iter_remove(this: &Ref) -> Result<(), Throw> {
    let it = req::<IterObj>(this)?;
    let mut st = lk(&it.st);
    if !st.2 {
        return Err(ise(""));
    }
    let x = it.items[st.0 - 1].clone();
    if let Some(l) = downcast::<ListObj>(&it.owner) {
        l.check_mut()?;
        let pos = st.0 - 1 - st.1;
        lk(&l.v).remove(pos);
    } else if let Some(m) = downcast::<MapObj>(&it.owner) {
        m.remove(&x)?;
    } else {
        return Err(throw_new(&UNSUPPORTED_OPERATION_EXCEPTION, None));
    }
    st.1 += 1;
    st.2 = false;
    Ok(())
}

/// Every element of a collection, in iteration order.
pub fn elements(c: &Ref) -> Result<Vec<Ref>, Throw> {
    if let Some(l) = downcast::<ListObj>(c) {
        return Ok(l.items());
    }
    if let Some(m) = downcast::<MapObj>(c) {
        return Ok(if m.set { m.keys() } else { return Err(class_cast("Map is not a Collection")) });
    }
    let it = c.as_ref().ok_or_else(npe)?.call("java/lang/Iterable.iterator()Ljava/util/Iterator;", vec![])?.as_ref()?;
    let mut out = vec![];
    while has_next(&it)? {
        out.push(next(&it)?);
    }
    Ok(out)
}

/// @java virtual java/lang/Iterable.iterator()Ljava/util/Iterator; java/util/{Collection,List,Set,ArrayList,LinkedList,HashSet,LinkedHashSet}.iterator()Ljava/util/Iterator;
pub fn iterator(this: &Ref) -> Result<Ref, Throw> {
    Ok(new_iter(elements(this)?, this.clone()))
}
/// @java virtual java/lang/Iterable.forEach(Ljava/util/function/Consumer;)V java/util/{Collection,List,Set,ArrayList,LinkedList,HashSet,LinkedHashSet}.forEach(Ljava/util/function/Consumer;)V
pub fn for_each(this: &Ref, f: &Ref) -> Result<(), Throw> {
    for x in elements(this)? {
        consumer_accept(f, &x)?;
    }
    Ok(())
}
/// @java virtual java/util/{Collection,List,Set,ArrayList,LinkedList,HashSet,LinkedHashSet}.size()I
pub fn size(this: &Ref) -> Result<i32, Throw> {
    if let Some(l) = downcast::<ListObj>(this) {
        return Ok(lk(&l.v).len() as i32);
    }
    if let Some(m) = downcast::<MapObj>(this) {
        return Ok(m.len() as i32);
    }
    this.as_ref().ok_or_else(npe)?.call("java/util/Collection.size()I", vec![])?.as_i32()
}
/// @java virtual java/util/{Collection,List,Set,ArrayList,LinkedList,HashSet,LinkedHashSet}.isEmpty()Z
pub fn is_empty(this: &Ref) -> Result<bool, Throw> {
    Ok(size(this)? == 0)
}
/// @java virtual java/util/{Collection,List,Set,ArrayList,LinkedList,HashSet,LinkedHashSet}.contains(Ljava/lang/Object;)Z
pub fn contains(this: &Ref, x: &Ref) -> Result<bool, Throw> {
    if let Some(m) = downcast::<MapObj>(this) {
        return Ok(m.get(x)?.is_some());
    }
    for y in elements(this)? {
        if keq(x, &y)? {
            return Ok(true);
        }
    }
    Ok(false)
}
/// @java virtual java/util/{Collection,List,Set,ArrayList,LinkedList,HashSet,LinkedHashSet}.containsAll(Ljava/util/Collection;)Z
pub fn contains_all(this: &Ref, c: &Ref) -> Result<bool, Throw> {
    for x in elements(c)? {
        if !contains(this, &x)? {
            return Ok(false);
        }
    }
    Ok(true)
}
/// @java virtual java/util/{Collection,List,Set,ArrayList,LinkedList,HashSet,LinkedHashSet}.add(Ljava/lang/Object;)Z java/util/{LinkedList,List}.addLast(Ljava/lang/Object;)V
pub fn add(this: &Ref, x: &Ref) -> Result<bool, Throw> {
    if let Some(l) = downcast::<ListObj>(this) {
        l.check_mut()?;
        lk(&l.v).push(x.clone());
        return Ok(true);
    }
    let m = req::<MapObj>(this)?;
    Ok(m.put(x, &None)?.is_none())
}
/// @java virtual java/util/{Collection,List,Set,ArrayList,LinkedList,HashSet,LinkedHashSet}.remove(Ljava/lang/Object;)Z
pub fn remove(this: &Ref, x: &Ref) -> Result<bool, Throw> {
    if let Some(l) = downcast::<ListObj>(this) {
        l.check_mut()?;
        let items = l.items();
        for (i, y) in items.iter().enumerate() {
            if keq(x, y)? {
                lk(&l.v).remove(i);
                return Ok(true);
            }
        }
        return Ok(false);
    }
    Ok(req::<MapObj>(this)?.remove(x)?.is_some())
}
/// @java virtual java/util/{Collection,List,Set,ArrayList,LinkedList,HashSet,LinkedHashSet}.addAll(Ljava/util/Collection;)Z
pub fn add_all(this: &Ref, c: &Ref) -> Result<bool, Throw> {
    let mut changed = false;
    for x in elements(c)? {
        changed |= add(this, &x)?;
    }
    Ok(changed)
}
/// @java virtual java/util/{Collection,List,Set,ArrayList,LinkedList,HashSet,LinkedHashSet}.removeAll(Ljava/util/Collection;)Z
pub fn remove_all(this: &Ref, c: &Ref) -> Result<bool, Throw> {
    retain_where(this, |x| Ok(!contains(c, x)?))
}
/// @java virtual java/util/{Collection,List,Set,ArrayList,LinkedList,HashSet,LinkedHashSet}.retainAll(Ljava/util/Collection;)Z
pub fn retain_all(this: &Ref, c: &Ref) -> Result<bool, Throw> {
    retain_where(this, |x| contains(c, x))
}
/// @java virtual java/util/{Collection,List,Set,ArrayList,LinkedList,HashSet,LinkedHashSet}.removeIf(Ljava/util/function/Predicate;)Z
pub fn remove_if(this: &Ref, p: &Ref) -> Result<bool, Throw> {
    retain_where(this, |x| Ok(!predicate_test(p, x)?))
}
fn retain_where(this: &Ref, mut keep: impl FnMut(&Ref) -> Result<bool, Throw>) -> Result<bool, Throw> {
    let items = elements(this)?;
    let mut kept = vec![];
    for x in &items {
        if keep(x)? {
            kept.push(x.clone());
        }
    }
    let changed = kept.len() != items.len();
    if changed {
        if let Some(l) = downcast::<ListObj>(this) {
            l.check_mut()?;
            *lk(&l.v) = kept;
        } else {
            let m = req::<MapObj>(this)?;
            m.check_mut()?;
            for x in items.iter().filter(|x| !kept.iter().any(|k| ref_eq(k, x))) {
                m.remove(x)?;
            }
        }
    }
    Ok(changed)
}
/// @java virtual java/util/{Collection,List,Set,ArrayList,LinkedList,HashSet,LinkedHashSet}.clear()V
pub fn clear(this: &Ref) -> Result<(), Throw> {
    if let Some(l) = downcast::<ListObj>(this) {
        l.check_mut()?;
        lk(&l.v).clear();
        return Ok(());
    }
    req::<MapObj>(this)?.clear()
}
/// @java virtual java/util/{Collection,List,Set,ArrayList,LinkedList,HashSet,LinkedHashSet}.stream()Ljava/util/stream/Stream;
pub fn stream(this: &Ref) -> Result<Ref, Throw> {
    Ok(stream::from_values(&stream::STREAM, elements(this)?.into_iter().map(Value::R).collect()))
}
/// @java virtual java/util/{Collection,List,Set,ArrayList,LinkedList,HashSet,LinkedHashSet}.toArray()[Ljava/lang/Object;
pub fn to_array(this: &Ref) -> Result<Ref, Throw> {
    Ok(array::from_vec(&array::ARRAY_OBJECT, elements(this)?))
}

fn unmodifiable(this: &Ref) -> Result<Ref, Throw> {
    if let Some(m) = downcast::<MapObj>(this) {
        let mut n = map::mk(m.class, m.linked, m.set, false, 16);
        for (k, v) in m.entries() {
            lk(&n.m).put(&k, &v)?;
        }
        n.immutable = true;
        return Ok(rf(n));
    }
    Ok(new_list(&IMMUTABLE_LIST, elements(this)?, true))
}
/// @java static java/util/Collections.unmodifiableList(Ljava/util/List;)Ljava/util/List; java/util/Collections.unmodifiableSet(Ljava/util/Set;)Ljava/util/Set; java/util/Collections.unmodifiableCollection(Ljava/util/Collection;)Ljava/util/Collection; java/util/Collections.unmodifiableMap(Ljava/util/Map;)Ljava/util/Map;
pub fn unmodifiable_view(this: &Ref) -> Result<Ref, Throw> {
    unmodifiable(this)
}
/// @java static java/util/Collections.emptyList()Ljava/util/List;
pub fn empty_list() -> Result<Ref, Throw> {
    list::list_of0()
}
/// @java static java/util/Collections.emptySet()Ljava/util/Set;
pub fn empty_set() -> Result<Ref, Throw> {
    map::set_of0()
}
/// @java static java/util/Collections.emptyMap()Ljava/util/Map;
pub fn empty_map() -> Result<Ref, Throw> {
    map::map_of0()
}
/// @java static java/util/Collections.singletonList(Ljava/lang/Object;)Ljava/util/List;
pub fn singleton_list(x: &Ref) -> Result<Ref, Throw> {
    Ok(new_list(&IMMUTABLE_LIST, vec![x.clone()], true))
}
/// @java static java/util/Collections.sort(Ljava/util/List;)V
pub fn collections_sort(l: &Ref) -> Result<(), Throw> {
    list::sort(l, &None)
}
/// @java static java/util/Collections.sort(Ljava/util/List;Ljava/util/Comparator;)V
pub fn collections_sort_cmp(l: &Ref, c: &Ref) -> Result<(), Throw> {
    list::sort(l, c)
}
/// @java static java/util/Collections.reverse(Ljava/util/List;)V
pub fn reverse(l: &Ref) -> Result<(), Throw> {
    let lo = req::<ListObj>(l)?;
    lo.check_mut()?;
    lk(&lo.v).reverse();
    Ok(())
}
/// @java static java/util/Collections.max(Ljava/util/Collection;)Ljava/lang/Object;
pub fn max(c: &Ref) -> Result<Ref, Throw> {
    let s = sort_refs(elements(c)?, &None)?;
    s.last().cloned().ok_or_else(|| nsee(""))
}
/// @java static java/util/Collections.min(Ljava/util/Collection;)Ljava/lang/Object;
pub fn min(c: &Ref) -> Result<Ref, Throw> {
    let s = sort_refs(elements(c)?, &None)?;
    s.first().cloned().ok_or_else(|| nsee(""))
}
/// @java static java/util/Collections.addAll(Ljava/util/Collection;[Ljava/lang/Object;)Z
pub fn collections_add_all(c: &Ref, a: &Ref) -> Result<bool, Throw> {
    let mut changed = false;
    for x in array::to_vec::<Ref>(a)? {
        changed |= add(c, &x)?;
    }
    Ok(changed)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn int(i: i32) -> Ref {
        boxed::integer_value_of(i).unwrap()
    }
    #[test]
    fn iterator_remove_and_bulk_ops() {
        let l = list::new_array_list().unwrap();
        for i in 1..=5 {
            add(&l, &int(i)).unwrap();
        }
        let it = iterator(&l).unwrap();
        while has_next(&it).unwrap() {
            let x = next(&it).unwrap();
            if boxed::int_value(&x).unwrap() % 2 == 0 {
                iter_remove(&it).unwrap();
            }
        }
        assert_eq!(size(&l).unwrap(), 3);
        assert!(next(&it).is_err());
        assert!(contains(&l, &int(5)).unwrap() && !contains(&l, &int(4)).unwrap());
        let s = map::new_hash_set_coll(&l).unwrap();
        assert!(remove_if(&s, &func::rust_fn(|_, a| Ok(Value::Z(boxed::int_value(&a[0].as_ref()?)? > 1)))).unwrap());
        assert_eq!(size(&s).unwrap(), 1);
        assert!(!unmodifiable_view(&l).and_then(|u| add(&u, &int(1))).is_ok());
        assert_eq!(boxed::int_value(&max(&l).unwrap()).unwrap(), 5);
    }
}
