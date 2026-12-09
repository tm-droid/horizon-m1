//! java.util.function interfaces and Comparator. Mod lambdas implement them through `Object::call`
//! with the key of the interface method that declares the call (`Function.apply`, `BiFunction.apply`...);
//! the helpers here call with exactly those keys.
use super::objects::natural_compare;
use super::*;

class!(SUPPLIER, "java/util/function/Supplier", None, &[]);
class!(CONSUMER, "java/util/function/Consumer", None, &[]);
class!(BI_CONSUMER, "java/util/function/BiConsumer", None, &[]);
class!(FUNCTION, "java/util/function/Function", None, &[]);
class!(BI_FUNCTION, "java/util/function/BiFunction", None, &[]);
class!(PREDICATE, "java/util/function/Predicate", None, &[]);
class!(BI_PREDICATE, "java/util/function/BiPredicate", None, &[]);
class!(UNARY_OPERATOR, "java/util/function/UnaryOperator", None, &[&FUNCTION]);
class!(BINARY_OPERATOR, "java/util/function/BinaryOperator", None, &[&BI_FUNCTION]);
class!(INT_FUNCTION, "java/util/function/IntFunction", None, &[]);
class!(TO_INT_FUNCTION, "java/util/function/ToIntFunction", None, &[]);
class!(INT_PREDICATE, "java/util/function/IntPredicate", None, &[]);
class!(INT_CONSUMER, "java/util/function/IntConsumer", None, &[]);
class!(INT_UNARY_OPERATOR, "java/util/function/IntUnaryOperator", None, &[]);
class!(RUNNABLE, "java/lang/Runnable", None, &[]);
class!(COMPARATOR, "java/util/Comparator", None, &[]);
class!(RUST_FN, "jrt/RustFn", Some(&OBJECT), &[&COMPARATOR, &FUNCTION]);

fn invoke(f: &Ref, key: &str, args: Vec<Value>) -> Result<Value, Throw> {
    f.as_ref().ok_or_else(npe)?.call(key, args)
}
fn rv(x: &Ref) -> Value {
    Value::R(x.clone())
}

/// @java virtual java/util/function/Supplier.get()Ljava/lang/Object;
pub fn supplier_get(f: &Ref) -> Result<Ref, Throw> {
    invoke(f, "java/util/function/Supplier.get()Ljava/lang/Object;", vec![])?.as_ref()
}
/// @java virtual java/util/function/Consumer.accept(Ljava/lang/Object;)V
pub fn consumer_accept(f: &Ref, x: &Ref) -> Result<(), Throw> {
    invoke(f, "java/util/function/Consumer.accept(Ljava/lang/Object;)V", vec![rv(x)]).map(|_| ())
}
/// @java virtual java/util/function/BiConsumer.accept(Ljava/lang/Object;Ljava/lang/Object;)V
pub fn bi_consumer_accept(f: &Ref, a: &Ref, b: &Ref) -> Result<(), Throw> {
    invoke(f, "java/util/function/BiConsumer.accept(Ljava/lang/Object;Ljava/lang/Object;)V", vec![rv(a), rv(b)]).map(|_| ())
}
/// @java virtual java/util/function/Function.apply(Ljava/lang/Object;)Ljava/lang/Object;
pub fn function_apply(f: &Ref, x: &Ref) -> Result<Ref, Throw> {
    invoke(f, "java/util/function/Function.apply(Ljava/lang/Object;)Ljava/lang/Object;", vec![rv(x)])?.as_ref()
}
/// @java virtual java/util/function/BiFunction.apply(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;
pub fn bi_function_apply(f: &Ref, a: &Ref, b: &Ref) -> Result<Ref, Throw> {
    invoke(f, "java/util/function/BiFunction.apply(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;", vec![rv(a), rv(b)])?.as_ref()
}
/// @java virtual java/util/function/Predicate.test(Ljava/lang/Object;)Z
pub fn predicate_test(f: &Ref, x: &Ref) -> Result<bool, Throw> {
    invoke(f, "java/util/function/Predicate.test(Ljava/lang/Object;)Z", vec![rv(x)])?.as_bool()
}
/// @java virtual java/util/function/BiPredicate.test(Ljava/lang/Object;Ljava/lang/Object;)Z
pub fn bi_predicate_test(f: &Ref, a: &Ref, b: &Ref) -> Result<bool, Throw> {
    invoke(f, "java/util/function/BiPredicate.test(Ljava/lang/Object;Ljava/lang/Object;)Z", vec![rv(a), rv(b)])?.as_bool()
}
/// @java virtual java/lang/Runnable.run()V
pub fn runnable_run(f: &Ref) -> Result<(), Throw> {
    invoke(f, "java/lang/Runnable.run()V", vec![]).map(|_| ())
}
/// @java virtual java/util/function/IntFunction.apply(I)Ljava/lang/Object;
pub fn int_function_apply(f: &Ref, x: i32) -> Result<Ref, Throw> {
    invoke(f, "java/util/function/IntFunction.apply(I)Ljava/lang/Object;", vec![Value::I(x)])?.as_ref()
}
/// @java virtual java/util/function/ToIntFunction.applyAsInt(Ljava/lang/Object;)I
pub fn to_int_function_apply(f: &Ref, x: &Ref) -> Result<i32, Throw> {
    invoke(f, "java/util/function/ToIntFunction.applyAsInt(Ljava/lang/Object;)I", vec![rv(x)])?.as_i32()
}
/// @java virtual java/util/function/IntPredicate.test(I)Z
pub fn int_predicate_test(f: &Ref, x: i32) -> Result<bool, Throw> {
    invoke(f, "java/util/function/IntPredicate.test(I)Z", vec![Value::I(x)])?.as_bool()
}
/// @java virtual java/util/function/IntConsumer.accept(I)V
pub fn int_consumer_accept(f: &Ref, x: i32) -> Result<(), Throw> {
    invoke(f, "java/util/function/IntConsumer.accept(I)V", vec![Value::I(x)]).map(|_| ())
}
/// @java virtual java/util/function/IntUnaryOperator.applyAsInt(I)I
pub fn int_unary_apply(f: &Ref, x: i32) -> Result<i32, Throw> {
    invoke(f, "java/util/function/IntUnaryOperator.applyAsInt(I)I", vec![Value::I(x)])?.as_i32()
}
/// @java virtual java/util/Comparator.compare(Ljava/lang/Object;Ljava/lang/Object;)I
pub fn comparator_compare(f: &Ref, a: &Ref, b: &Ref) -> Result<i32, Throw> {
    invoke(f, "java/util/Comparator.compare(Ljava/lang/Object;Ljava/lang/Object;)I", vec![rv(a), rv(b)])?.as_i32()
}

type Body = Box<dyn Fn(&str, Vec<Value>) -> Result<Value, Throw> + Send + Sync>;
/// A function object written in Rust (comparators from `Comparator.naturalOrder` and friends).
pub struct RustFn {
    f: Body,
}
impl Object for RustFn {
    fn class(&self) -> &'static Class {
        &RUST_FN
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn call(&self, method: &str, args: Vec<Value>) -> Result<Value, Throw> {
        (self.f)(method, args)
    }
}
pub fn rust_fn(f: impl Fn(&str, Vec<Value>) -> Result<Value, Throw> + Send + Sync + 'static) -> Ref {
    rf(RustFn { f: Box::new(f) })
}
fn cmp_fn(f: impl Fn(&Ref, &Ref) -> Result<i32, Throw> + Send + Sync + 'static) -> Result<Ref, Throw> {
    Ok(rust_fn(move |_, a| f(&a[0].as_ref()?, &a[1].as_ref()?).map(Value::I)))
}

/// @java static java/util/Comparator.naturalOrder()Ljava/util/Comparator;
pub fn natural_order() -> Result<Ref, Throw> {
    cmp_fn(natural_compare)
}
/// @java static java/util/Comparator.reverseOrder()Ljava/util/Comparator; java/util/Collections.reverseOrder()Ljava/util/Comparator;
pub fn reverse_order() -> Result<Ref, Throw> {
    cmp_fn(|a, b| natural_compare(b, a))
}
/// @java static java/util/Comparator.comparing(Ljava/util/function/Function;)Ljava/util/Comparator;
pub fn comparing(key: &Ref) -> Result<Ref, Throw> {
    let key = key.clone();
    cmp_fn(move |a, b| natural_compare(&function_apply(&key, a)?, &function_apply(&key, b)?))
}
/// @java virtual java/util/Comparator.reversed()Ljava/util/Comparator;
pub fn reversed(this: &Ref) -> Result<Ref, Throw> {
    let c = this.clone();
    cmp_fn(move |a, b| comparator_compare(&c, b, a))
}
/// @java virtual java/util/Comparator.thenComparing(Ljava/util/Comparator;)Ljava/util/Comparator;
pub fn then_comparing(this: &Ref, next: &Ref) -> Result<Ref, Throw> {
    let (c, n) = (this.clone(), next.clone());
    cmp_fn(move |a, b| match comparator_compare(&c, a, b)? {
        0 => comparator_compare(&n, a, b),
        r => Ok(r),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comparators_and_lambdas() {
        let (a, b) = (boxed::integer_value_of(1).unwrap(), boxed::integer_value_of(2).unwrap());
        assert_eq!(comparator_compare(&natural_order().unwrap(), &a, &b).unwrap(), -1);
        assert_eq!(comparator_compare(&reverse_order().unwrap(), &a, &b).unwrap(), 1);
        let rev = reversed(&natural_order().unwrap()).unwrap();
        assert_eq!(comparator_compare(&rev, &a, &b).unwrap(), 1);
        let f = rust_fn(|k, a| {
            assert_eq!(k, "java/util/function/Function.apply(Ljava/lang/Object;)Ljava/lang/Object;");
            Ok(a[0].clone())
        });
        assert!(ref_eq(&function_apply(&f, &a).unwrap(), &a));
        let by = comparing(&f).unwrap();
        assert_eq!(comparator_compare(&by, &b, &a).unwrap(), 1);
        assert!(predicate_test(&None, &a).is_err());
    }
}
