//! java.util.stream (eager: every stage materialises its elements) and `Collectors`.
//! `Stream` elements are `Value::R`, `IntStream` elements `Value::I`.
use super::func::*;
use super::list::{new_list, ARRAY_LIST};
use super::objects::{keq, sort_refs};
use super::string::{display, JString};
use super::*;
use std::any::Any;
use std::sync::Mutex;

class!(BASE_STREAM, "java/util/stream/BaseStream", None, &[]);
class!(STREAM, "java/util/stream/Stream", None, &[&BASE_STREAM]);
class!(INT_STREAM, "java/util/stream/IntStream", None, &[&BASE_STREAM]);
class!(COLLECTOR, "java/util/stream/Collector", None, &[]);
class!(COLLECTORS_IMPL, "java/util/stream/Collectors$CollectorImpl", Some(&OBJECT), &[&COLLECTOR]);

pub struct StreamObj {
    class: &'static Class,
    v: Mutex<Option<Vec<Value>>>,
}
impl Object for StreamObj {
    fn class(&self) -> &'static Class {
        self.class
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}
pub fn from_values(class: &'static Class, v: Vec<Value>) -> Ref {
    rf(StreamObj { class, v: Mutex::new(Some(v)) })
}
/// Takes the elements; a second use throws like Java's "stream has already been operated upon or closed".
fn take(this: &Ref) -> Result<Vec<Value>, Throw> {
    lk(&req::<StreamObj>(this)?.v).take().ok_or_else(|| ise("stream has already been operated upon or closed"))
}
fn refs(v: Vec<Value>) -> Result<Vec<Ref>, Throw> {
    v.iter().map(|x| x.as_ref()).collect()
}
fn rs(v: Vec<Ref>) -> Ref {
    from_values(&STREAM, v.into_iter().map(Value::R).collect())
}
fn ints(v: Vec<i32>) -> Ref {
    from_values(&INT_STREAM, v.into_iter().map(Value::I).collect())
}
fn int_vec(v: Vec<Value>) -> Result<Vec<i32>, Throw> {
    v.iter().map(|x| x.as_i32()).collect()
}

/// @java static java/util/stream/Stream.of([Ljava/lang/Object;)Ljava/util/stream/Stream;
pub fn stream_of(a: &Ref) -> Result<Ref, Throw> {
    Ok(rs(array::to_vec::<Ref>(a)?))
}
/// @java static java/util/stream/Stream.empty()Ljava/util/stream/Stream;
pub fn empty() -> Result<Ref, Throw> {
    Ok(rs(vec![]))
}
/// @java static java/util/stream/IntStream.range(II)Ljava/util/stream/IntStream;
pub fn int_range(a: i32, b: i32) -> Result<Ref, Throw> {
    Ok(ints((a..b).collect()))
}
/// @java static java/util/stream/IntStream.rangeClosed(II)Ljava/util/stream/IntStream;
pub fn int_range_closed(a: i32, b: i32) -> Result<Ref, Throw> {
    Ok(ints((a..=b).collect()))
}
/// @java static java/util/stream/IntStream.of([I)Ljava/util/stream/IntStream;
pub fn int_stream_of(a: &Ref) -> Result<Ref, Throw> {
    Ok(ints(array::to_vec::<i32>(a)?))
}

/// @java virtual java/util/stream/Stream.filter(Ljava/util/function/Predicate;)Ljava/util/stream/Stream;
pub fn filter(this: &Ref, p: &Ref) -> Result<Ref, Throw> {
    let mut out = vec![];
    for x in refs(take(this)?)? {
        if predicate_test(p, &x)? {
            out.push(x);
        }
    }
    Ok(rs(out))
}
/// @java virtual java/util/stream/Stream.map(Ljava/util/function/Function;)Ljava/util/stream/Stream;
pub fn map(this: &Ref, f: &Ref) -> Result<Ref, Throw> {
    let mut out = vec![];
    for x in refs(take(this)?)? {
        out.push(function_apply(f, &x)?);
    }
    Ok(rs(out))
}
/// @java virtual java/util/stream/Stream.mapToInt(Ljava/util/function/ToIntFunction;)Ljava/util/stream/IntStream;
pub fn map_to_int(this: &Ref, f: &Ref) -> Result<Ref, Throw> {
    let mut out = vec![];
    for x in refs(take(this)?)? {
        out.push(to_int_function_apply(f, &x)?);
    }
    Ok(ints(out))
}
/// @java virtual java/util/stream/Stream.flatMap(Ljava/util/function/Function;)Ljava/util/stream/Stream;
pub fn flat_map(this: &Ref, f: &Ref) -> Result<Ref, Throw> {
    let mut out = vec![];
    for x in refs(take(this)?)? {
        let s = function_apply(f, &x)?;
        out.extend(refs(take(&s)?)?);
    }
    Ok(rs(out))
}
/// @java virtual java/util/stream/Stream.forEach(Ljava/util/function/Consumer;)V java/util/stream/Stream.forEachOrdered(Ljava/util/function/Consumer;)V
pub fn for_each(this: &Ref, f: &Ref) -> Result<(), Throw> {
    for x in refs(take(this)?)? {
        consumer_accept(f, &x)?;
    }
    Ok(())
}
/// @java virtual java/util/stream/Stream.peek(Ljava/util/function/Consumer;)Ljava/util/stream/Stream;
pub fn peek(this: &Ref, f: &Ref) -> Result<Ref, Throw> {
    let v = refs(take(this)?)?;
    for x in &v {
        consumer_accept(f, x)?;
    }
    Ok(rs(v))
}
/// @java virtual java/util/stream/Stream.sorted()Ljava/util/stream/Stream;
pub fn sorted(this: &Ref) -> Result<Ref, Throw> {
    Ok(rs(sort_refs(refs(take(this)?)?, &None)?))
}
/// @java virtual java/util/stream/Stream.sorted(Ljava/util/Comparator;)Ljava/util/stream/Stream;
pub fn sorted_cmp(this: &Ref, c: &Ref) -> Result<Ref, Throw> {
    Ok(rs(sort_refs(refs(take(this)?)?, c)?))
}
/// @java virtual java/util/stream/Stream.distinct()Ljava/util/stream/Stream;
pub fn distinct(this: &Ref) -> Result<Ref, Throw> {
    let mut out: Vec<Ref> = vec![];
    for x in refs(take(this)?)? {
        let mut seen = false;
        for y in &out {
            if keq(&x, y)? {
                seen = true;
                break;
            }
        }
        if !seen {
            out.push(x);
        }
    }
    Ok(rs(out))
}
/// @java virtual java/util/stream/Stream.limit(J)Ljava/util/stream/Stream;
pub fn limit(this: &Ref, n: i64) -> Result<Ref, Throw> {
    if n < 0 {
        return Err(iae(&n.to_string()));
    }
    Ok(rs(refs(take(this)?)?.into_iter().take(n as usize).collect()))
}
/// @java virtual java/util/stream/Stream.skip(J)Ljava/util/stream/Stream;
pub fn skip(this: &Ref, n: i64) -> Result<Ref, Throw> {
    if n < 0 {
        return Err(iae(&n.to_string()));
    }
    Ok(rs(refs(take(this)?)?.into_iter().skip(n as usize).collect()))
}
/// @java virtual java/util/stream/Stream.count()J java/util/stream/IntStream.count()J
pub fn count(this: &Ref) -> Result<i64, Throw> {
    Ok(take(this)?.len() as i64)
}
fn matches(this: &Ref, p: &Ref, want: bool) -> Result<bool, Throw> {
    for x in refs(take(this)?)? {
        if predicate_test(p, &x)? == want {
            return Ok(true);
        }
    }
    Ok(false)
}
/// @java virtual java/util/stream/Stream.anyMatch(Ljava/util/function/Predicate;)Z
pub fn any_match(this: &Ref, p: &Ref) -> Result<bool, Throw> {
    matches(this, p, true)
}
/// @java virtual java/util/stream/Stream.allMatch(Ljava/util/function/Predicate;)Z
pub fn all_match(this: &Ref, p: &Ref) -> Result<bool, Throw> {
    Ok(!matches(this, p, false)?)
}
/// @java virtual java/util/stream/Stream.noneMatch(Ljava/util/function/Predicate;)Z
pub fn none_match(this: &Ref, p: &Ref) -> Result<bool, Throw> {
    Ok(!matches(this, p, true)?)
}
/// @java virtual java/util/stream/Stream.findFirst()Ljava/util/Optional; java/util/stream/Stream.findAny()Ljava/util/Optional;
pub fn find_first(this: &Ref) -> Result<Ref, Throw> {
    match refs(take(this)?)?.into_iter().next() {
        Some(x) => optional::of(&x),
        None => optional::empty(),
    }
}
/// @java virtual java/util/stream/Stream.reduce(Ljava/lang/Object;Ljava/util/function/BinaryOperator;)Ljava/lang/Object;
pub fn reduce(this: &Ref, init: &Ref, f: &Ref) -> Result<Ref, Throw> {
    let mut acc = init.clone();
    for x in refs(take(this)?)? {
        acc = bi_function_apply(f, &acc, &x)?;
    }
    Ok(acc)
}
/// @java virtual java/util/stream/Stream.toList()Ljava/util/List;
pub fn to_list(this: &Ref) -> Result<Ref, Throw> {
    Ok(new_list(&list::IMMUTABLE_LIST, refs(take(this)?)?, true))
}
/// @java virtual java/util/stream/Stream.toArray()[Ljava/lang/Object;
pub fn to_array(this: &Ref) -> Result<Ref, Throw> {
    Ok(array::from_vec(&array::ARRAY_OBJECT, refs(take(this)?)?))
}
/// @java virtual java/util/stream/Stream.collect(Ljava/util/stream/Collector;)Ljava/lang/Object;
pub fn collect(this: &Ref, c: &Ref) -> Result<Ref, Throw> {
    let items = refs(take(this)?)?;
    (req::<CollectorObj>(c)?.f)(items)
}

/// @java virtual java/util/stream/IntStream.filter(Ljava/util/function/IntPredicate;)Ljava/util/stream/IntStream;
pub fn int_filter(this: &Ref, p: &Ref) -> Result<Ref, Throw> {
    let mut out = vec![];
    for x in int_vec(take(this)?)? {
        if int_predicate_test(p, x)? {
            out.push(x);
        }
    }
    Ok(ints(out))
}
/// @java virtual java/util/stream/IntStream.map(Ljava/util/function/IntUnaryOperator;)Ljava/util/stream/IntStream;
pub fn int_map(this: &Ref, f: &Ref) -> Result<Ref, Throw> {
    let mut out = vec![];
    for x in int_vec(take(this)?)? {
        out.push(int_unary_apply(f, x)?);
    }
    Ok(ints(out))
}
/// @java virtual java/util/stream/IntStream.forEach(Ljava/util/function/IntConsumer;)V
pub fn int_for_each(this: &Ref, f: &Ref) -> Result<(), Throw> {
    for x in int_vec(take(this)?)? {
        int_consumer_accept(f, x)?;
    }
    Ok(())
}
/// @java virtual java/util/stream/IntStream.sum()I
pub fn int_sum(this: &Ref) -> Result<i32, Throw> {
    Ok(int_vec(take(this)?)?.into_iter().fold(0i32, |a, b| a.wrapping_add(b)))
}
/// @java virtual java/util/stream/IntStream.boxed()Ljava/util/stream/Stream;
pub fn int_boxed(this: &Ref) -> Result<Ref, Throw> {
    let mut out = vec![];
    for x in int_vec(take(this)?)? {
        out.push(boxed::integer_value_of(x)?);
    }
    Ok(rs(out))
}
/// @java virtual java/util/stream/IntStream.toArray()[I
pub fn int_to_array(this: &Ref) -> Result<Ref, Throw> {
    Ok(array::from_vec(&array::ARRAY_I, int_vec(take(this)?)?))
}

type CollectFn = Box<dyn Fn(Vec<Ref>) -> Result<Ref, Throw> + Send + Sync>;
pub struct CollectorObj {
    f: CollectFn,
}
impl Object for CollectorObj {
    fn class(&self) -> &'static Class {
        &COLLECTORS_IMPL
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}
fn collector(f: impl Fn(Vec<Ref>) -> Result<Ref, Throw> + Send + Sync + 'static) -> Result<Ref, Throw> {
    Ok(rf(CollectorObj { f: Box::new(f) }))
}
/// @java static java/util/stream/Collectors.toList()Ljava/util/stream/Collector;
pub fn collectors_to_list() -> Result<Ref, Throw> {
    collector(|v| Ok(new_list(&ARRAY_LIST, v, false)))
}
/// @java static java/util/stream/Collectors.toSet()Ljava/util/stream/Collector;
pub fn collectors_to_set() -> Result<Ref, Throw> {
    collector(|v| {
        let s = map::new_hash_set()?;
        for x in v {
            collection::add(&s, &x)?;
        }
        Ok(s)
    })
}
/// @java static java/util/stream/Collectors.counting()Ljava/util/stream/Collector;
pub fn collectors_counting() -> Result<Ref, Throw> {
    collector(|v| boxed::long_value_of(v.len() as i64))
}
fn join(v: &[Ref], sep: &str, pre: &str, post: &str) -> Result<Ref, Throw> {
    let parts: Result<Vec<String>, Throw> = v.iter().map(|x| Ok(x.as_ref().and_then(|o| o.as_any().downcast_ref::<JString>()).map(|_| ()).map_or_else(|| display(x), |_| display(x))?)).collect();
    Ok(jstr(&format!("{pre}{}{post}", parts?.join(sep))))
}
/// @java static java/util/stream/Collectors.joining()Ljava/util/stream/Collector;
pub fn collectors_joining() -> Result<Ref, Throw> {
    collector(|v| join(&v, "", "", ""))
}
/// @java static java/util/stream/Collectors.joining(Ljava/lang/CharSequence;)Ljava/util/stream/Collector;
pub fn collectors_joining_sep(sep: &Ref) -> Result<Ref, Throw> {
    let s = display(sep)?;
    collector(move |v| join(&v, &s, "", ""))
}
/// @java static java/util/stream/Collectors.joining(Ljava/lang/CharSequence;Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Ljava/util/stream/Collector;
pub fn collectors_joining_full(sep: &Ref, pre: &Ref, post: &Ref) -> Result<Ref, Throw> {
    let (s, a, b) = (display(sep)?, display(pre)?, display(post)?);
    collector(move |v| join(&v, &s, &a, &b))
}
/// @java static java/util/stream/Collectors.toMap(Ljava/util/function/Function;Ljava/util/function/Function;)Ljava/util/stream/Collector;
pub fn collectors_to_map(kf: &Ref, vf: &Ref) -> Result<Ref, Throw> {
    let (kf, vf) = (kf.clone(), vf.clone());
    collector(move |v| {
        let m = map::new_hash_map()?;
        for x in v {
            let k = function_apply(&kf, &x)?;
            let val = function_apply(&vf, &x)?;
            if val.is_none() {
                return Err(npe());
            }
            if map::put_if_absent(&m, &k, &val)?.is_some() {
                return Err(ise(&format!("Duplicate key {} (attempted merging values {} and {})", display(&k)?, display(&map::get(&m, &k)?)?, display(&val)?)));
            }
        }
        Ok(m)
    })
}
/// @java static java/util/stream/Collectors.groupingBy(Ljava/util/function/Function;)Ljava/util/stream/Collector;
pub fn collectors_grouping_by(kf: &Ref) -> Result<Ref, Throw> {
    let kf = kf.clone();
    collector(move |v| {
        let m = map::new_hash_map()?;
        for x in v {
            let k = function_apply(&kf, &x)?;
            if k.is_none() {
                return Err(throw_new(&NULL_POINTER_EXCEPTION, Some("element cannot be mapped to a null key".into())));
            }
            let l = map::compute_if_absent(&m, &k, &rust_fn(|_, _| Ok(Value::R(new_list(&ARRAY_LIST, vec![], false)))))?;
            collection::add(&l, &x)?;
        }
        Ok(m)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(x: &str) -> Ref {
        jstr(x)
    }
    fn show(r: &Ref) -> String {
        display(&obj_to_string(r).unwrap()).unwrap()
    }
    fn pred(f: fn(&str) -> bool) -> Ref {
        rust_fn(move |_, a| Ok(Value::Z(f(&display(&a[0].as_ref()?)?))))
    }
    #[test]
    fn filter_map_collect() {
        let arr = array::from_vec(&array::ARRAY_OBJECT, vec![s("a"), s("bb"), s("ccc"), s("bb")]);
        let st = stream_of(&arr).unwrap();
        let st = filter(&st, &pred(|x| x.len() > 1)).unwrap();
        let up = rust_fn(|_, a| Ok(Value::R(jstr(&display(&a[0].as_ref()?)?.to_uppercase()))));
        let st = distinct(&map(&st, &up).unwrap()).unwrap();
        assert_eq!(show(&collect(&st, &collectors_to_list().unwrap()).unwrap()), "[BB, CCC]");
        assert!(count(&st).is_err(), "a consumed stream cannot be reused");
    }
    #[test]
    fn joining_grouping_and_ints() {
        let l = list::list_of3(&s("x"), &s("yy"), &s("zz")).unwrap();
        let j = collect(&collection::stream(&l).unwrap(), &collectors_joining_full(&s(", "), &s("<"), &s(">")).unwrap()).unwrap();
        assert_eq!(show(&j), "<x, yy, zz>");
        let len = rust_fn(|_, a| Ok(Value::R(boxed::integer_value_of(display(&a[0].as_ref()?)?.len() as i32)?)));
        let g = collect(&collection::stream(&l).unwrap(), &collectors_grouping_by(&len).unwrap()).unwrap();
        assert_eq!(show(&g), "{1=[x], 2=[yy, zz]}");
        assert_eq!(int_sum(&int_range_closed(1, 100).unwrap()).unwrap(), 5050);
        let sq = rust_fn(|_, a| Ok(Value::I(a[0].as_i32()? * a[0].as_i32()?)));
        assert_eq!(int_sum(&int_map(&int_range(1, 4).unwrap(), &sq).unwrap()).unwrap(), 14);
        assert_eq!(show(&find_first(&empty().unwrap()).unwrap()), "Optional.empty");
    }
}
