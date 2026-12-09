//! Boxed primitives (`Integer`, `Long`, ...) with Java's equality, hashing, text forms and value caches.
use super::string::{fmt_f32, fmt_f64, rstr, value_str};
use super::*;
use std::any::Any;
use std::sync::OnceLock;

class!(INTEGER, "java/lang/Integer", Some(&NUMBER), &[&COMPARABLE]);
class!(LONG, "java/lang/Long", Some(&NUMBER), &[&COMPARABLE]);
class!(SHORT, "java/lang/Short", Some(&NUMBER), &[&COMPARABLE]);
class!(BYTE, "java/lang/Byte", Some(&NUMBER), &[&COMPARABLE]);
class!(FLOAT, "java/lang/Float", Some(&NUMBER), &[&COMPARABLE]);
class!(DOUBLE, "java/lang/Double", Some(&NUMBER), &[&COMPARABLE]);
class!(BOOLEAN, "java/lang/Boolean", Some(&OBJECT), &[&COMPARABLE]);
class!(CHARACTER, "java/lang/Character", Some(&OBJECT), &[&COMPARABLE]);

pub struct Boxed {
    pub class: &'static Class,
    pub v: Value,
}

fn fbits(x: f32) -> i32 {
    if x.is_nan() { 0x7fc0_0000 } else { x.to_bits() as i32 }
}
fn dbits(x: f64) -> i64 {
    if x.is_nan() { 0x7ff8_0000_0000_0000 } else { x.to_bits() as i64 }
}

impl Object for Boxed {
    fn class(&self) -> &'static Class {
        self.class
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn java_equals(&self, o: &Ref) -> Result<bool, Throw> {
        let Some(b) = downcast::<Boxed>(o) else { return Ok(false) };
        if !std::ptr::eq(self.class, b.class) {
            return Ok(false);
        }
        Ok(match (&self.v, &b.v) {
            (Value::Z(x), Value::Z(y)) => x == y,
            (Value::B(x), Value::B(y)) => x == y,
            (Value::C(x), Value::C(y)) => x == y,
            (Value::S(x), Value::S(y)) => x == y,
            (Value::I(x), Value::I(y)) => x == y,
            (Value::J(x), Value::J(y)) => x == y,
            (Value::F(x), Value::F(y)) => fbits(*x) == fbits(*y),
            (Value::D(x), Value::D(y)) => dbits(*x) == dbits(*y),
            _ => false,
        })
    }
    fn java_hash_code(&self) -> Result<i32, Throw> {
        let long = |x: i64| (x ^ ((x as u64) >> 32) as i64) as i32;
        Ok(match &self.v {
            Value::Z(b) => if *b { 1231 } else { 1237 },
            Value::B(x) => *x as i32,
            Value::C(x) => *x as i32,
            Value::S(x) => *x as i32,
            Value::I(x) => *x,
            Value::J(x) => long(*x),
            Value::F(x) => fbits(*x),
            Value::D(x) => long(dbits(*x)),
            _ => 0,
        })
    }
    fn java_to_string(&self) -> Result<Ref, Throw> {
        Ok(jstr(&value_str(&self.v)?))
    }
}

fn cached(cell: &'static OnceLock<Vec<Ref>>, class: &'static Class, key: i64, lo: i64, hi: i64, mk: fn(i64) -> Value) -> Ref {
    if key < lo || key > hi {
        return rf(Boxed { class, v: mk(key) });
    }
    cell.get_or_init(|| (lo..=hi).map(|k| rf(Boxed { class, v: mk(k) })).collect())[(key - lo) as usize].clone()
}

static C_I: OnceLock<Vec<Ref>> = OnceLock::new();
static C_J: OnceLock<Vec<Ref>> = OnceLock::new();
static C_S: OnceLock<Vec<Ref>> = OnceLock::new();
static C_B: OnceLock<Vec<Ref>> = OnceLock::new();
static C_C: OnceLock<Vec<Ref>> = OnceLock::new();
static C_Z: OnceLock<Vec<Ref>> = OnceLock::new();

/// @java static java/lang/Integer.valueOf(I)Ljava/lang/Integer;
pub fn integer_value_of(v: i32) -> Result<Ref, Throw> {
    Ok(cached(&C_I, &INTEGER, v as i64, -128, 127, |k| Value::I(k as i32)))
}
/// @java static java/lang/Long.valueOf(J)Ljava/lang/Long;
pub fn long_value_of(v: i64) -> Result<Ref, Throw> {
    Ok(cached(&C_J, &LONG, v, -128, 127, Value::J))
}
/// @java static java/lang/Short.valueOf(S)Ljava/lang/Short;
pub fn short_value_of(v: i16) -> Result<Ref, Throw> {
    Ok(cached(&C_S, &SHORT, v as i64, -128, 127, |k| Value::S(k as i16)))
}
/// @java static java/lang/Byte.valueOf(B)Ljava/lang/Byte;
pub fn byte_value_of(v: i8) -> Result<Ref, Throw> {
    Ok(cached(&C_B, &BYTE, v as i64, -128, 127, |k| Value::B(k as i8)))
}
/// @java static java/lang/Character.valueOf(C)Ljava/lang/Character;
pub fn char_value_of(v: u16) -> Result<Ref, Throw> {
    Ok(cached(&C_C, &CHARACTER, v as i64, 0, 127, |k| Value::C(k as u16)))
}
/// @java static java/lang/Boolean.valueOf(Z)Ljava/lang/Boolean;
pub fn boolean_value_of(v: bool) -> Result<Ref, Throw> {
    Ok(cached(&C_Z, &BOOLEAN, v as i64, 0, 1, |k| Value::Z(k != 0)))
}
/// @java static java/lang/Float.valueOf(F)Ljava/lang/Float;
pub fn float_value_of(v: f32) -> Result<Ref, Throw> {
    Ok(rf(Boxed { class: &FLOAT, v: Value::F(v) }))
}
/// @java static java/lang/Double.valueOf(D)Ljava/lang/Double;
pub fn double_value_of(v: f64) -> Result<Ref, Throw> {
    Ok(rf(Boxed { class: &DOUBLE, v: Value::D(v) }))
}

/// @java field java/lang/Boolean.TRUE:Ljava/lang/Boolean;
pub fn boolean_true() -> Ref {
    boolean_value_of(true).unwrap_or(None)
}
/// @java field java/lang/Boolean.FALSE:Ljava/lang/Boolean;
pub fn boolean_false() -> Ref {
    boolean_value_of(false).unwrap_or(None)
}
/// @java field java/lang/Integer.MAX_VALUE:I
pub const INTEGER_MAX_VALUE: i32 = i32::MAX;
/// @java field java/lang/Integer.MIN_VALUE:I
pub const INTEGER_MIN_VALUE: i32 = i32::MIN;
/// @java field java/lang/Long.MAX_VALUE:J
pub const LONG_MAX_VALUE: i64 = i64::MAX;
/// @java field java/lang/Long.MIN_VALUE:J
pub const LONG_MIN_VALUE: i64 = i64::MIN;

fn bx(this: &Ref) -> Result<&Value, Throw> {
    Ok(&req::<Boxed>(this)?.v)
}
fn to_i32(v: &Value) -> i32 {
    match v {
        Value::I(x) => *x,
        Value::J(x) => *x as i32,
        Value::S(x) => *x as i32,
        Value::B(x) => *x as i32,
        Value::C(x) => *x as i32,
        Value::F(x) => math::f2i(*x),
        Value::D(x) => math::d2i(*x),
        _ => 0,
    }
}
fn to_i64(v: &Value) -> i64 {
    match v {
        Value::F(x) => math::f2l(*x),
        Value::D(x) => math::d2l(*x),
        o => to_i32(o) as i64 + if let Value::J(x) = o { *x - to_i32(o) as i64 } else { 0 },
    }
}
fn to_f64(v: &Value) -> f64 {
    match v {
        Value::F(x) => *x as f64,
        Value::D(x) => *x,
        o => to_i64(o) as f64,
    }
}

/// @java virtual java/lang/{Number,Integer,Long,Short,Byte,Float,Double}.intValue()I
pub fn int_value(this: &Ref) -> Result<i32, Throw> {
    Ok(to_i32(bx(this)?))
}
/// @java virtual java/lang/{Number,Integer,Long,Short,Byte,Float,Double}.longValue()J
pub fn long_value(this: &Ref) -> Result<i64, Throw> {
    Ok(to_i64(bx(this)?))
}
/// @java virtual java/lang/{Number,Integer,Long,Short,Byte,Float,Double}.doubleValue()D
pub fn double_value(this: &Ref) -> Result<f64, Throw> {
    Ok(to_f64(bx(this)?))
}
/// @java virtual java/lang/{Number,Integer,Long,Short,Byte,Float,Double}.floatValue()F
pub fn float_value(this: &Ref) -> Result<f32, Throw> {
    Ok(match bx(this)? {
        Value::F(x) => *x,
        Value::D(x) => *x as f32,
        o => to_i64(o) as f32,
    })
}
/// @java virtual java/lang/{Number,Integer,Long,Short,Byte,Float,Double}.shortValue()S
pub fn short_value(this: &Ref) -> Result<i16, Throw> {
    Ok(to_i32(bx(this)?) as i16)
}
/// @java virtual java/lang/{Number,Integer,Long,Short,Byte,Float,Double}.byteValue()B
pub fn byte_value(this: &Ref) -> Result<i8, Throw> {
    Ok(to_i32(bx(this)?) as i8)
}
/// @java virtual java/lang/Boolean.booleanValue()Z
pub fn boolean_value(this: &Ref) -> Result<bool, Throw> {
    bx(this)?.as_bool()
}
/// @java virtual java/lang/Character.charValue()C
pub fn char_value(this: &Ref) -> Result<u16, Throw> {
    Ok(to_i32(bx(this)?) as u16)
}

/// @java virtual java/lang/{Integer,Long,Short,Byte,Float,Double,Boolean,Character}.toString()Ljava/lang/String;
pub fn box_to_string(this: &Ref) -> Result<Ref, Throw> {
    obj_to_string(this)
}
/// @java virtual java/lang/{Integer,Long,Short,Byte,Float,Double,Boolean,Character}.hashCode()I
pub fn box_hash_code(this: &Ref) -> Result<i32, Throw> {
    obj_hash(this)
}
/// @java virtual java/lang/{Integer,Long,Short,Byte,Float,Double,Boolean,Character}.equals(Ljava/lang/Object;)Z
pub fn box_equals(this: &Ref, o: &Ref) -> Result<bool, Throw> {
    obj_equals(this, o)
}

fn dcmp(a: f64, b: f64) -> i32 {
    if a < b { -1 } else if a > b { 1 } else {
        let (x, y) = (dbits(a), dbits(b));
        (x > y) as i32 - (x < y) as i32
    }
}
/// Natural order of two boxes of the same class; `None` if they are not comparable boxes.
pub fn compare_values(a: &Value, b: &Value) -> Option<i32> {
    Some(match (a, b) {
        (Value::I(x), Value::I(y)) => x.cmp(y) as i32,
        (Value::J(x), Value::J(y)) => x.cmp(y) as i32,
        (Value::S(x), Value::S(y)) => *x as i32 - *y as i32,
        (Value::B(x), Value::B(y)) => *x as i32 - *y as i32,
        (Value::C(x), Value::C(y)) => *x as i32 - *y as i32,
        (Value::Z(x), Value::Z(y)) => x.cmp(y) as i32,
        (Value::F(x), Value::F(y)) => dcmp(*x as f64, *y as f64),
        (Value::D(x), Value::D(y)) => dcmp(*x, *y),
        _ => return None,
    })
}
/// @java virtual java/lang/{Integer,Long,Short,Byte,Float,Double,Boolean,Character}.compareTo(Ljava/lang/Object;)I
pub fn box_compare_to(this: &Ref, o: &Ref) -> Result<i32, Throw> {
    compare_values(bx(this)?, bx(o)?).ok_or_else(|| class_cast("not comparable"))
}
/// @java static java/lang/Integer.compare(II)I
pub fn integer_compare(a: i32, b: i32) -> Result<i32, Throw> {
    Ok(a.cmp(&b) as i32)
}
/// @java static java/lang/Long.compare(JJ)I
pub fn long_compare(a: i64, b: i64) -> Result<i32, Throw> {
    Ok(a.cmp(&b) as i32)
}
/// @java static java/lang/Double.compare(DD)I
pub fn double_compare(a: f64, b: f64) -> Result<i32, Throw> {
    Ok(dcmp(a, b))
}
/// @java static java/lang/Float.compare(FF)I
pub fn float_compare(a: f32, b: f32) -> Result<i32, Throw> {
    Ok(dcmp(a as f64, b as f64))
}
/// @java static java/lang/Integer.hashCode(I)I
pub fn integer_hash_code(v: i32) -> Result<i32, Throw> {
    Ok(v)
}
/// @java static java/lang/Long.hashCode(J)I
pub fn long_hash_code(v: i64) -> Result<i32, Throw> {
    Ok((v ^ ((v as u64) >> 32) as i64) as i32)
}
/// @java static java/lang/Integer.sum(II)I
pub fn integer_sum(a: i32, b: i32) -> Result<i32, Throw> {
    Ok(a.wrapping_add(b))
}
/// @java static java/lang/Integer.max(II)I
pub fn integer_max(a: i32, b: i32) -> Result<i32, Throw> {
    Ok(a.max(b))
}
/// @java static java/lang/Integer.min(II)I
pub fn integer_min(a: i32, b: i32) -> Result<i32, Throw> {
    Ok(a.min(b))
}

/// @java static java/lang/Integer.toString(I)Ljava/lang/String;
pub fn integer_to_string(v: i32) -> Result<Ref, Throw> {
    Ok(jstr(&v.to_string()))
}
/// @java static java/lang/Long.toString(J)Ljava/lang/String;
pub fn long_to_string(v: i64) -> Result<Ref, Throw> {
    Ok(jstr(&v.to_string()))
}
/// @java static java/lang/Double.toString(D)Ljava/lang/String;
pub fn double_to_string(v: f64) -> Result<Ref, Throw> {
    Ok(jstr(&fmt_f64(v)))
}
/// @java static java/lang/Float.toString(F)Ljava/lang/String;
pub fn float_to_string(v: f32) -> Result<Ref, Throw> {
    Ok(jstr(&fmt_f32(v)))
}
/// @java static java/lang/Boolean.toString(Z)Ljava/lang/String;
pub fn boolean_to_string(v: bool) -> Result<Ref, Throw> {
    Ok(jstr(if v { "true" } else { "false" }))
}
/// @java static java/lang/Character.toString(C)Ljava/lang/String;
pub fn char_to_string(v: u16) -> Result<Ref, Throw> {
    Ok(jstr(&String::from_utf16_lossy(&[v])))
}
/// @java static java/lang/Integer.toHexString(I)Ljava/lang/String;
pub fn integer_to_hex_string(v: i32) -> Result<Ref, Throw> {
    Ok(jstr(&format!("{:x}", v as u32)))
}
/// @java static java/lang/Integer.toBinaryString(I)Ljava/lang/String;
pub fn integer_to_binary_string(v: i32) -> Result<Ref, Throw> {
    Ok(jstr(&format!("{:b}", v as u32)))
}

fn parse_int<T: std::str::FromStr>(s: &Ref) -> Result<T, Throw> {
    if s.is_none() {
        return Err(nfe("Cannot parse null string: null"));
    }
    let t = rstr(s)?;
    t.parse::<T>().map_err(|_| nfe(&format!("For input string: \"{t}\"")))
}
fn parse_float_text(s: &Ref) -> Result<String, Throw> {
    if s.is_none() {
        return Err(npe());
    }
    let t = rstr(s)?;
    let tt = t.trim_matches(|c: char| c <= ' ');
    if tt.is_empty() {
        return Err(nfe("empty String"));
    }
    let body = tt.trim_start_matches(['+', '-']);
    if body == "NaN" || body == "Infinity" {
        return Ok(tt.replace("Infinity", "inf").replace("NaN", "nan"));
    }
    let core = if body.len() > 1 && body.ends_with(['d', 'D', 'f', 'F']) { &tt[..tt.len() - 1] } else { tt };
    if !core.chars().all(|c| c.is_ascii_digit() || ".eE+-".contains(c)) || !core.chars().any(|c| c.is_ascii_digit()) {
        return Err(nfe(&format!("For input string: \"{t}\"")));
    }
    Ok(core.to_string())
}
/// @java static java/lang/Integer.parseInt(Ljava/lang/String;)I
pub fn parse_int_i(s: &Ref) -> Result<i32, Throw> {
    parse_int(s)
}
/// @java static java/lang/Long.parseLong(Ljava/lang/String;)J
pub fn parse_long(s: &Ref) -> Result<i64, Throw> {
    parse_int(s)
}
/// @java static java/lang/Double.parseDouble(Ljava/lang/String;)D
pub fn parse_double(s: &Ref) -> Result<f64, Throw> {
    let t = parse_float_text(s)?;
    t.parse::<f64>().map_err(|_| nfe(&format!("For input string: \"{}\"", rstr(s).unwrap_or_default())))
}
/// @java static java/lang/Float.parseFloat(Ljava/lang/String;)F
pub fn parse_float(s: &Ref) -> Result<f32, Throw> {
    let t = parse_float_text(s)?;
    t.parse::<f32>().map_err(|_| nfe(&format!("For input string: \"{}\"", rstr(s).unwrap_or_default())))
}
/// @java static java/lang/Boolean.parseBoolean(Ljava/lang/String;)Z
pub fn parse_boolean(s: &Ref) -> Result<bool, Throw> {
    Ok(s.is_some() && rstr(s)?.eq_ignore_ascii_case("true"))
}
/// @java static java/lang/Integer.valueOf(Ljava/lang/String;)Ljava/lang/Integer;
pub fn integer_value_of_str(s: &Ref) -> Result<Ref, Throw> {
    integer_value_of(parse_int_i(s)?)
}
/// @java static java/lang/Long.valueOf(Ljava/lang/String;)Ljava/lang/Long;
pub fn long_value_of_str(s: &Ref) -> Result<Ref, Throw> {
    long_value_of(parse_long(s)?)
}
/// @java static java/lang/Double.valueOf(Ljava/lang/String;)Ljava/lang/Double;
pub fn double_value_of_str(s: &Ref) -> Result<Ref, Throw> {
    double_value_of(parse_double(s)?)
}
/// @java static java/lang/Boolean.valueOf(Ljava/lang/String;)Ljava/lang/Boolean;
pub fn boolean_value_of_str(s: &Ref) -> Result<Ref, Throw> {
    boolean_value_of(parse_boolean(s)?)
}
/// @java static java/lang/Double.isNaN(D)Z
pub fn double_is_nan(v: f64) -> Result<bool, Throw> {
    Ok(v.is_nan())
}

fn ch(c: u16) -> Option<char> {
    char::from_u32(c as u32)
}
/// @java static java/lang/Character.isDigit(C)Z
pub fn char_is_digit(c: u16) -> Result<bool, Throw> {
    Ok(ch(c).is_some_and(|c| c.is_numeric() && c.to_digit(10).is_some() || c.is_ascii_digit()))
}
/// @java static java/lang/Character.isLetter(C)Z
pub fn char_is_letter(c: u16) -> Result<bool, Throw> {
    Ok(ch(c).is_some_and(char::is_alphabetic))
}
/// @java static java/lang/Character.isLetterOrDigit(C)Z
pub fn char_is_letter_or_digit(c: u16) -> Result<bool, Throw> {
    Ok(char_is_letter(c)? || char_is_digit(c)?)
}
/// @java static java/lang/Character.isWhitespace(C)Z
pub fn char_is_whitespace(c: u16) -> Result<bool, Throw> {
    Ok(ch(c).is_some_and(|c| c.is_whitespace() && !['\u{a0}', '\u{2007}', '\u{202f}'].contains(&c)))
}
/// @java static java/lang/Character.isUpperCase(C)Z
pub fn char_is_upper_case(c: u16) -> Result<bool, Throw> {
    Ok(ch(c).is_some_and(char::is_uppercase))
}
/// @java static java/lang/Character.isLowerCase(C)Z
pub fn char_is_lower_case(c: u16) -> Result<bool, Throw> {
    Ok(ch(c).is_some_and(char::is_lowercase))
}
/// @java static java/lang/Character.toUpperCase(C)C
pub fn char_to_upper_case(c: u16) -> Result<u16, Throw> {
    Ok(ch(c).map_or(c, |x| single(x.to_uppercase(), c)))
}
/// @java static java/lang/Character.toLowerCase(C)C
pub fn char_to_lower_case(c: u16) -> Result<u16, Throw> {
    Ok(ch(c).map_or(c, |x| single(x.to_lowercase(), c)))
}
fn single(mut it: impl Iterator<Item = char>, orig: u16) -> u16 {
    match (it.next(), it.next()) {
        (Some(c), None) if (c as u32) < 0x10000 => c as u16,
        _ => orig,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::string::display;

    #[test]
    fn cache_and_equality() {
        let a = integer_value_of(127).unwrap();
        let b = integer_value_of(127).unwrap();
        assert!(ref_eq(&a, &b));
        let c = integer_value_of(128).unwrap();
        let d = integer_value_of(128).unwrap();
        assert!(!ref_eq(&c, &d));
        assert!(obj_equals(&c, &d).unwrap());
        assert!(!obj_equals(&c, &long_value_of(128).unwrap()).unwrap());
        assert!(ref_eq(&boolean_true(), &boolean_value_of(true).unwrap()));
        assert!(obj_equals(&double_value_of(f64::NAN).unwrap(), &double_value_of(f64::NAN).unwrap()).unwrap());
        assert!(!obj_equals(&double_value_of(0.0).unwrap(), &double_value_of(-0.0).unwrap()).unwrap());
    }

    #[test]
    fn hashes_and_text() {
        assert_eq!(obj_hash(&long_value_of(1 << 32).unwrap()).unwrap(), 1);
        assert_eq!(obj_hash(&boolean_value_of(false).unwrap()).unwrap(), 1237);
        assert_eq!(obj_hash(&double_value_of(1.0).unwrap()).unwrap(), 1072693248);
        assert_eq!(display(&obj_to_string(&float_value_of(0.1).unwrap()).unwrap()).unwrap(), "0.1");
        assert_eq!(display(&integer_to_hex_string(-1).unwrap()).unwrap(), "ffffffff");
    }

    #[test]
    fn parsing() {
        assert_eq!(parse_int_i(&jstr("-42")).unwrap(), -42);
        assert_eq!(parse_int_i(&jstr("+7")).unwrap(), 7);
        let e = parse_int_i(&jstr("12x")).unwrap_err();
        assert_eq!(display(&get_message(&e.0).unwrap()).unwrap(), "For input string: \"12x\"");
        assert!(parse_int_i(&jstr("2147483648")).is_err());
        assert!(parse_int_i(&None).is_err());
        assert_eq!(parse_double(&jstr(" 1.5e2d ")).unwrap(), 150.0);
        assert!(parse_double(&jstr("NaN")).unwrap().is_nan());
        assert_eq!(parse_double(&jstr("-Infinity")).unwrap(), f64::NEG_INFINITY);
        assert!(parse_double(&jstr("inf")).is_err());
        assert_eq!(parse_float(&jstr("0.1")).unwrap(), 0.1f32);
        assert!(parse_boolean(&jstr("TRUE")).unwrap());
    }

    #[test]
    fn numeric_views_and_compare() {
        let d = double_value_of(-2.7).unwrap();
        assert_eq!(int_value(&d).unwrap(), -2);
        assert_eq!(int_value(&double_value_of(f64::NAN).unwrap()).unwrap(), 0);
        assert_eq!(long_value(&integer_value_of(-5).unwrap()).unwrap(), -5);
        assert_eq!(double_compare(0.0, -0.0).unwrap(), 1);
        assert_eq!(double_compare(f64::NAN, 1.0).unwrap(), 1);
        assert_eq!(box_compare_to(&integer_value_of(3).unwrap(), &integer_value_of(9).unwrap()).unwrap(), -1);
        assert!(char_is_digit('7' as u16).unwrap() && !char_is_digit('x' as u16).unwrap());
        assert_eq!(char_to_upper_case('a' as u16).unwrap(), 'A' as u16);
    }
}

/// Convert a callback `Value` to a reference, boxing a primitive (lambda adaptation).
pub fn adapt_ref(v: Value) -> Result<Ref, Throw> {
    match v {
        Value::R(r) => Ok(r),
        Value::Z(x) => boolean_value_of(x),
        Value::B(x) => byte_value_of(x),
        Value::C(x) => char_value_of(x),
        Value::S(x) => short_value_of(x),
        Value::I(x) => integer_value_of(x),
        Value::J(x) => long_value_of(x),
        Value::F(x) => float_value_of(x),
        Value::D(x) => double_value_of(x),
        Value::Void => Ok(None),
    }
}
pub fn adapt_bool(v: Value) -> Result<bool, Throw> {
    match v {
        Value::R(r) => bx(&r)?.as_bool(),
        o => o.as_bool(),
    }
}
pub fn adapt_i32(v: Value) -> Result<i32, Throw> {
    match v {
        Value::R(r) => Ok(to_i32(bx(&r)?)),
        o => o.as_i32(),
    }
}
pub fn adapt_i64(v: Value) -> Result<i64, Throw> {
    match v {
        Value::R(r) => Ok(to_i64(bx(&r)?)),
        o => o.as_i64(),
    }
}
pub fn adapt_f32(v: Value) -> Result<f32, Throw> {
    match v {
        Value::R(r) => float_value(&r),
        o => o.as_f32(),
    }
}
pub fn adapt_f64(v: Value) -> Result<f64, Throw> {
    match v {
        Value::R(r) => Ok(to_f64(bx(&r)?)),
        o => o.as_f64(),
    }
}
