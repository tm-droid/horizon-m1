//! java.util.ArrayList / LinkedList / List.of and the list-specific `List` members.
use super::func::*;
use super::objects::{keq, khash, sort_refs};
use super::string::display;
use super::*;
use std::any::Any;
use std::sync::Mutex;

class!(ARRAY_LIST, "java/util/ArrayList", Some(&OBJECT), &[&LIST]);
class!(LINKED_LIST, "java/util/LinkedList", Some(&OBJECT), &[&LIST]);
class!(IMMUTABLE_LIST, "java/util/ImmutableCollections$ListN", Some(&OBJECT), &[&LIST]);
class!(KEY_SET_VIEW, "java/util/HashMap$KeySet", Some(&OBJECT), &[&SET]);
class!(ENTRY_SET_VIEW, "java/util/HashMap$EntrySet", Some(&OBJECT), &[&SET]);
class!(VALUES_VIEW, "java/util/HashMap$Values", Some(&OBJECT), &[&COLLECTION]);

pub struct ListObj {
    pub class: &'static Class,
    pub v: Mutex<Vec<Ref>>,
    pub immutable: bool,
}
impl ListObj {
    pub fn check_mut(&self) -> Result<(), Throw> {
        if self.immutable { Err(throw_new(&UNSUPPORTED_OPERATION_EXCEPTION, None)) } else { Ok(()) }
    }
    pub fn items(&self) -> Vec<Ref> {
        lk(&self.v).clone()
    }
}
impl Object for ListObj {
    fn class(&self) -> &'static Class {
        self.class
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn java_equals(&self, o: &Ref) -> Result<bool, Throw> {
        let Some(p) = downcast::<ListObj>(o) else { return Ok(false) };
        if !p.class.is_assignable_to(&LIST) || !self.class.is_assignable_to(&LIST) {
            return Ok(false);
        }
        let (a, b) = (self.items(), p.items());
        if a.len() != b.len() {
            return Ok(false);
        }
        for (x, y) in a.iter().zip(&b) {
            if !keq(x, y)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn java_hash_code(&self) -> Result<i32, Throw> {
        let mut h = 1i32;
        for x in self.items() {
            h = h.wrapping_mul(31).wrapping_add(khash(&x)?);
        }
        Ok(h)
    }
    fn java_to_string(&self) -> Result<Ref, Throw> {
        let parts: Result<Vec<String>, Throw> = self.items().iter().map(display).collect();
        Ok(jstr(&format!("[{}]", parts?.join(", "))))
    }
}

pub fn new_list(class: &'static Class, v: Vec<Ref>, immutable: bool) -> Ref {
    rf(ListObj { class, v: Mutex::new(v), immutable })
}
fn lo(this: &Ref) -> Result<&ListObj, Throw> {
    req::<ListObj>(this)
}
fn idx(i: i32, len: usize) -> Result<usize, Throw> {
    if i < 0 || i as usize >= len { Err(ioobe(i as i64, len)) } else { Ok(i as usize) }
}

/// @java ctor java/util/ArrayList.<init>()V
pub fn new_array_list() -> Result<Ref, Throw> {
    Ok(new_list(&ARRAY_LIST, vec![], false))
}
/// @java ctor java/util/ArrayList.<init>(I)V
pub fn new_array_list_cap(n: i32) -> Result<Ref, Throw> {
    if n < 0 {
        return Err(iae(&format!("Illegal Capacity: {n}")));
    }
    new_array_list()
}
/// @java ctor java/util/ArrayList.<init>(Ljava/util/Collection;)V
pub fn new_array_list_coll(c: &Ref) -> Result<Ref, Throw> {
    Ok(new_list(&ARRAY_LIST, collection::elements(c)?, false))
}
/// @java ctor java/util/LinkedList.<init>()V
pub fn new_linked_list() -> Result<Ref, Throw> {
    Ok(new_list(&LINKED_LIST, vec![], false))
}
/// @java ctor java/util/LinkedList.<init>(Ljava/util/Collection;)V
pub fn new_linked_list_coll(c: &Ref) -> Result<Ref, Throw> {
    Ok(new_list(&LINKED_LIST, collection::elements(c)?, false))
}

/// @java virtual java/util/{List,ArrayList,LinkedList}.get(I)Ljava/lang/Object;
pub fn get(this: &Ref, i: i32) -> Result<Ref, Throw> {
    let l = lo(this)?;
    let v = lk(&l.v);
    Ok(v[idx(i, v.len())?].clone())
}
/// @java virtual java/util/{List,ArrayList,LinkedList}.set(ILjava/lang/Object;)Ljava/lang/Object;
pub fn set(this: &Ref, i: i32, x: &Ref) -> Result<Ref, Throw> {
    let l = lo(this)?;
    if l.immutable {
        return Err(throw_new(&UNSUPPORTED_OPERATION_EXCEPTION, None));
    }
    let mut v = lk(&l.v);
    let i = idx(i, v.len())?;
    Ok(std::mem::replace(&mut v[i], x.clone()))
}
/// @java virtual java/util/{List,ArrayList,LinkedList}.add(ILjava/lang/Object;)V
pub fn add_at(this: &Ref, i: i32, x: &Ref) -> Result<(), Throw> {
    let l = lo(this)?;
    l.check_mut()?;
    let mut v = lk(&l.v);
    if i < 0 || i as usize > v.len() {
        return Err(ioobe(i as i64, v.len()));
    }
    v.insert(i as usize, x.clone());
    Ok(())
}
/// @java virtual java/util/{List,ArrayList,LinkedList}.remove(I)Ljava/lang/Object;
pub fn remove_at(this: &Ref, i: i32) -> Result<Ref, Throw> {
    let l = lo(this)?;
    l.check_mut()?;
    let mut v = lk(&l.v);
    let i = idx(i, v.len())?;
    Ok(v.remove(i))
}
/// @java virtual java/util/{List,ArrayList,LinkedList}.indexOf(Ljava/lang/Object;)I
pub fn index_of(this: &Ref, x: &Ref) -> Result<i32, Throw> {
    for (i, y) in lo(this)?.items().iter().enumerate() {
        if keq(x, y)? {
            return Ok(i as i32);
        }
    }
    Ok(-1)
}
/// @java virtual java/util/{List,ArrayList,LinkedList}.lastIndexOf(Ljava/lang/Object;)I
pub fn last_index_of(this: &Ref, x: &Ref) -> Result<i32, Throw> {
    for (i, y) in lo(this)?.items().iter().enumerate().rev() {
        if keq(x, y)? {
            return Ok(i as i32);
        }
    }
    Ok(-1)
}
/// @java virtual java/util/{List,ArrayList,LinkedList}.sort(Ljava/util/Comparator;)V
pub fn sort(this: &Ref, cmp: &Ref) -> Result<(), Throw> {
    let l = lo(this)?;
    l.check_mut()?;
    let sorted = sort_refs(l.items(), cmp)?;
    *lk(&l.v) = sorted;
    Ok(())
}
/// @java virtual java/util/{List,ArrayList,LinkedList}.subList(II)Ljava/util/List;
pub fn sub_list(this: &Ref, from: i32, to: i32) -> Result<Ref, Throw> {
    let items = lo(this)?.items();
    if from < 0 || to as usize > items.len() || from > to {
        return Err(ioobe(if from < 0 { from } else { to } as i64, items.len()));
    }
    Ok(new_list(&ARRAY_LIST, items[from as usize..to as usize].to_vec(), false))
}
/// @java virtual java/util/{List,ArrayList,LinkedList}.replaceAll(Ljava/util/function/UnaryOperator;)V
pub fn replace_all(this: &Ref, f: &Ref) -> Result<(), Throw> {
    let l = lo(this)?;
    l.check_mut()?;
    let mut out = vec![];
    for x in l.items() {
        out.push(function_apply(f, &x)?);
    }
    *lk(&l.v) = out;
    Ok(())
}
/// @java virtual java/util/{LinkedList,List}.getFirst()Ljava/lang/Object;
pub fn get_first(this: &Ref) -> Result<Ref, Throw> {
    lo(this)?.items().first().cloned().ok_or_else(|| nsee(""))
}
/// @java virtual java/util/{LinkedList,List}.getLast()Ljava/lang/Object;
pub fn get_last(this: &Ref) -> Result<Ref, Throw> {
    lo(this)?.items().last().cloned().ok_or_else(|| nsee(""))
}

fn no_nulls(v: &[Ref]) -> Result<(), Throw> {
    if v.iter().any(|x| x.is_none()) { Err(npe()) } else { Ok(()) }
}
/// @java static java/util/List.of([Ljava/lang/Object;)Ljava/util/List;
pub fn list_of_array(a: &Ref) -> Result<Ref, Throw> {
    let v = array::to_vec::<Ref>(a)?;
    no_nulls(&v)?;
    Ok(new_list(&IMMUTABLE_LIST, v, true))
}
/// @java static java/util/List.of()Ljava/util/List;
pub fn list_of0() -> Result<Ref, Throw> {
    Ok(new_list(&IMMUTABLE_LIST, vec![], true))
}
/// @java static java/util/List.of(Ljava/lang/Object;)Ljava/util/List;
pub fn list_of1(a: &Ref) -> Result<Ref, Throw> {
    list_of_vec(vec![a.clone()])
}
/// @java static java/util/List.of(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/List;
pub fn list_of2(a: &Ref, b: &Ref) -> Result<Ref, Throw> {
    list_of_vec(vec![a.clone(), b.clone()])
}
/// @java static java/util/List.of(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/List;
pub fn list_of3(a: &Ref, b: &Ref, c: &Ref) -> Result<Ref, Throw> {
    list_of_vec(vec![a.clone(), b.clone(), c.clone()])
}
/// @java static java/util/List.of(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/List;
pub fn list_of4(a: &Ref, b: &Ref, c: &Ref, d: &Ref) -> Result<Ref, Throw> {
    list_of_vec(vec![a.clone(), b.clone(), c.clone(), d.clone()])
}
pub fn list_of_vec(v: Vec<Ref>) -> Result<Ref, Throw> {
    no_nulls(&v)?;
    Ok(new_list(&IMMUTABLE_LIST, v, true))
}
/// @java static java/util/List.copyOf(Ljava/util/Collection;)Ljava/util/List;
pub fn list_copy_of(c: &Ref) -> Result<Ref, Throw> {
    list_of_vec(collection::elements(c)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn int(i: i32) -> Ref {
        boxed::integer_value_of(i).unwrap()
    }
    #[test]
    fn array_list_basics() {
        let l = new_array_list().unwrap();
        for i in [3, 1, 2] {
            collection::add(&l, &int(i)).unwrap();
        }
        add_at(&l, 0, &int(9)).unwrap();
        assert_eq!(display(&obj_to_string(&l).unwrap()).unwrap(), "[9, 3, 1, 2]");
        sort(&l, &None).unwrap();
        assert_eq!(display(&obj_to_string(&l).unwrap()).unwrap(), "[1, 2, 3, 9]");
        assert_eq!(index_of(&l, &int(3)).unwrap(), 2);
        assert!(get(&l, 4).is_err());
        assert_eq!(remove_at(&l, 0).unwrap().is_some(), true);
        assert_eq!(obj_hash(&l).unwrap(), ((31 + 2) * 31 + 3) * 31 + 9);
        assert!(obj_equals(&l, &list_of3(&int(2), &int(3), &int(9)).unwrap()).unwrap());
    }
    #[test]
    fn immutable_list_rejects_changes() {
        let l = list_of2(&int(1), &int(2)).unwrap();
        assert!(collection::add(&l, &int(3)).is_err());
        assert!(set(&l, 0, &int(3)).is_err());
        assert!(list_of1(&None).is_err());
    }
}
