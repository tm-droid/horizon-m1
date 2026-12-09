//! java.lang.String, string concatenation and Java-exact float printing.
use super::*;
use std::any::Any;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

class!(STRING, "java/lang/String", Some(&OBJECT), &[&COMPARABLE, &CHAR_SEQUENCE]);

/// A Java string: the Rust text plus its UTF-16 units (Java's indices and `hashCode` are over UTF-16).
pub struct JString {
    s: String,
    u: Vec<u16>,
}

impl JString {
    pub fn new(s: &str) -> Self {
        JString { s: s.to_string(), u: s.encode_utf16().collect() }
    }
    pub fn from_utf16(u: Vec<u16>) -> Self {
        JString { s: String::from_utf16_lossy(&u), u }
    }
    pub fn rust(&self) -> String {
        self.s.clone()
    }
    pub fn as_str(&self) -> &str {
        &self.s
    }
    pub fn utf16(&self) -> &[u16] {
        &self.u
    }
}

impl Object for JString {
    fn class(&self) -> &'static Class {
        &STRING
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn java_equals(&self, o: &Ref) -> Result<bool, Throw> {
        Ok(downcast::<JString>(o).is_some_and(|x| x.u == self.u))
    }
    fn java_hash_code(&self) -> Result<i32, Throw> {
        Ok(hash_u16(&self.u))
    }
    fn java_to_string(&self) -> Result<Ref, Throw> {
        Ok(jstr(&self.s))
    }
}

pub fn hash_u16(u: &[u16]) -> i32 {
    u.iter().fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(*c as i32))
}
pub fn jstr(s: &str) -> Ref {
    rf(JString::new(s))
}
pub fn jstr16(u: Vec<u16>) -> Ref {
    rf(JString::from_utf16(u))
}

static INTERN: OnceLock<Mutex<HashMap<String, Ref>>> = OnceLock::new();

/// A string literal: the same text always gives the same object (`ldc`).
pub fn lit(s: &str) -> Ref {
    let m = INTERN.get_or_init(Default::default);
    lk(m).entry(s.to_string()).or_insert_with(|| jstr(s)).clone()
}

/// `String.valueOf(Object)` semantics: null prints as "null".
pub fn display(r: &Ref) -> Result<String, Throw> {
    match r {
        None => Ok("null".into()),
        Some(a) => {
            if let Some(s) = a.as_any().downcast_ref::<JString>() {
                return Ok(s.s.clone());
            }
            let t = a.java_to_string()?;
            Ok(downcast::<JString>(&t).map_or_else(|| "null".into(), |s| s.s.clone()))
        }
    }
}
/// The Rust text of a non-null `String`.
pub fn rstr(r: &Ref) -> Result<String, Throw> {
    Ok(req::<JString>(r)?.s.clone())
}

fn java_fp(sci: String, neg: bool) -> String {
    let (m, e) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = e.parse().unwrap_or(0);
    let digits: String = m.chars().filter(|c| *c != '.').collect();
    let mut out = String::new();
    if neg {
        out.push('-');
    }
    if (-3..7).contains(&exp) {
        if exp >= 0 {
            let int_len = exp as usize + 1;
            if digits.len() <= int_len {
                out += &digits;
                out += &"0".repeat(int_len - digits.len());
                out += ".0";
            } else {
                out += &digits[..int_len];
                out.push('.');
                out += &digits[int_len..];
            }
        } else {
            out += "0.";
            out += &"0".repeat((-exp - 1) as usize);
            out += &digits;
        }
    } else {
        out += &digits[..1];
        out.push('.');
        if digits.len() > 1 {
            out += &digits[1..];
        } else {
            out.push('0');
        }
        out.push('E');
        out += &exp.to_string();
    }
    out
}

/// `Double.toString`.
pub fn fmt_f64(x: f64) -> String {
    if x.is_nan() {
        "NaN".into()
    } else if x.is_infinite() {
        (if x < 0.0 { "-Infinity" } else { "Infinity" }).into()
    } else if x == 0.0 {
        (if x.is_sign_negative() { "-0.0" } else { "0.0" }).into()
    } else {
        java_fp(format!("{:e}", x.abs()), x < 0.0)
    }
}
/// `Float.toString`.
pub fn fmt_f32(x: f32) -> String {
    if x.is_nan() {
        "NaN".into()
    } else if x.is_infinite() {
        (if x < 0.0 { "-Infinity" } else { "Infinity" }).into()
    } else if x == 0.0 {
        (if x.is_sign_negative() { "-0.0" } else { "0.0" }).into()
    } else {
        java_fp(format!("{:e}", x.abs()), x < 0.0)
    }
}

pub fn value_str(v: &Value) -> Result<String, Throw> {
    Ok(match v {
        Value::Z(b) => b.to_string(),
        Value::C(c) => String::from_utf16_lossy(&[*c]),
        Value::B(x) => x.to_string(),
        Value::S(x) => x.to_string(),
        Value::I(x) => x.to_string(),
        Value::J(x) => x.to_string(),
        Value::F(x) => fmt_f32(*x),
        Value::D(x) => fmt_f64(*x),
        Value::R(r) => display(r)?,
        Value::Void => return Err(iae("void in string concatenation")),
    })
}

/// `StringConcatFactory.makeConcatWithConstants`: both `\u{1}` and `\u{2}` consume the next entry of `args`.
pub fn concat(recipe: &str, args: &[Value]) -> Result<Ref, Throw> {
    let mut out = String::new();
    let mut it = args.iter();
    for ch in recipe.chars() {
        if ch == '\u{1}' || ch == '\u{2}' {
            out += &value_str(it.next().ok_or_else(|| iae("missing concat argument"))?)?;
        } else {
            out.push(ch);
        }
    }
    Ok(jstr(&out))
}

fn st(this: &Ref) -> Result<&JString, Throw> {
    req::<JString>(this)
}
fn cs(r: &Ref) -> Result<String, Throw> {
    if r.is_none() { Err(npe()) } else { display(r) }
}
fn find_sub(h: &[u16], n: &[u16], from: usize) -> Option<usize> {
    if n.len() > h.len() {
        return None;
    }
    (from..=h.len() - n.len()).find(|&i| h[i..i + n.len()] == *n)
}
fn cmp_u16(a: &[u16], b: &[u16]) -> i32 {
    for (x, y) in a.iter().zip(b) {
        if x != y {
            return *x as i32 - *y as i32;
        }
    }
    a.len() as i32 - b.len() as i32
}

/// @java virtual java/lang/String.length()I
pub fn length(this: &Ref) -> Result<i32, Throw> {
    Ok(st(this)?.u.len() as i32)
}
/// @java virtual java/lang/String.charAt(I)C
pub fn char_at(this: &Ref, i: i32) -> Result<u16, Throw> {
    let s = st(this)?;
    usize::try_from(i)
        .ok()
        .and_then(|u| s.u.get(u).copied())
        .ok_or_else(|| sioobe(format!("Index {} out of bounds for length {}", i, s.u.len())))
}
/// @java virtual java/lang/String.isEmpty()Z
pub fn is_empty(this: &Ref) -> Result<bool, Throw> {
    Ok(st(this)?.u.is_empty())
}
/// @java virtual java/lang/String.trim()Ljava/lang/String;
pub fn trim(this: &Ref) -> Result<Ref, Throw> {
    let u = &st(this)?.u;
    let a = u.iter().position(|c| *c > 0x20).unwrap_or(u.len());
    let b = u.iter().rposition(|c| *c > 0x20).map_or(a, |p| p + 1);
    Ok(jstr16(u[a..b].to_vec()))
}
/// @java virtual java/lang/String.strip()Ljava/lang/String;
pub fn strip(this: &Ref) -> Result<Ref, Throw> {
    Ok(jstr(st(this)?.s.trim()))
}
/// @java virtual java/lang/String.split(Ljava/lang/String;)[Ljava/lang/String;
pub fn split(this: &Ref, regex: &Ref) -> Result<Ref, Throw> {
    let parts = regex::split(&st(this)?.s, &rstr(regex)?)?;
    Ok(array::from_vec(&array::ARRAY_STRING, parts.iter().map(|p| jstr(p)).collect()))
}
/// @java virtual java/lang/String.matches(Ljava/lang/String;)Z
pub fn matches(this: &Ref, regex: &Ref) -> Result<bool, Throw> {
    regex::matches(&st(this)?.s, &rstr(regex)?)
}
/// @java virtual java/lang/String.replaceAll(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;
pub fn replace_all(this: &Ref, regex: &Ref, rep: &Ref) -> Result<Ref, Throw> {
    Ok(jstr(&regex::replace(&st(this)?.s, &rstr(regex)?, &rstr(rep)?, true)?))
}
/// @java virtual java/lang/String.replaceFirst(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;
pub fn replace_first(this: &Ref, regex: &Ref, rep: &Ref) -> Result<Ref, Throw> {
    Ok(jstr(&regex::replace(&st(this)?.s, &rstr(regex)?, &rstr(rep)?, false)?))
}
/// @java virtual java/lang/String.contains(Ljava/lang/CharSequence;)Z
pub fn contains(this: &Ref, other: &Ref) -> Result<bool, Throw> {
    Ok(st(this)?.s.contains(&cs(other)?))
}
/// @java virtual java/lang/String.startsWith(Ljava/lang/String;)Z
pub fn starts_with(this: &Ref, p: &Ref) -> Result<bool, Throw> {
    Ok(st(this)?.s.starts_with(&rstr(p)?))
}
/// @java virtual java/lang/String.endsWith(Ljava/lang/String;)Z
pub fn ends_with(this: &Ref, p: &Ref) -> Result<bool, Throw> {
    Ok(st(this)?.s.ends_with(&rstr(p)?))
}
/// @java virtual java/lang/String.indexOf(I)I
pub fn index_of_char(this: &Ref, c: i32) -> Result<i32, Throw> {
    Ok(st(this)?.u.iter().position(|x| *x as i32 == c).map_or(-1, |p| p as i32))
}
/// @java virtual java/lang/String.indexOf(Ljava/lang/String;)I
pub fn index_of_str(this: &Ref, sub: &Ref) -> Result<i32, Throw> {
    Ok(find_sub(&st(this)?.u, &req::<JString>(sub)?.u, 0).map_or(-1, |p| p as i32))
}
/// @java virtual java/lang/String.indexOf(Ljava/lang/String;I)I
pub fn index_of_str_from(this: &Ref, sub: &Ref, from: i32) -> Result<i32, Throw> {
    Ok(find_sub(&st(this)?.u, &req::<JString>(sub)?.u, from.max(0) as usize).map_or(-1, |p| p as i32))
}
/// @java virtual java/lang/String.substring(I)Ljava/lang/String;
pub fn substring1(this: &Ref, b: i32) -> Result<Ref, Throw> {
    let n = length(this)?;
    substring2(this, b, n)
}
/// @java virtual java/lang/String.substring(II)Ljava/lang/String;
pub fn substring2(this: &Ref, b: i32, e: i32) -> Result<Ref, Throw> {
    let u = &st(this)?.u;
    if b < 0 || b > e || e as usize > u.len() {
        return Err(sioobe(format!("begin {}, end {}, length {}", b, e, u.len())));
    }
    Ok(jstr16(u[b as usize..e as usize].to_vec()))
}
/// @java virtual java/lang/String.toLowerCase()Ljava/lang/String;
pub fn to_lower_case(this: &Ref) -> Result<Ref, Throw> {
    Ok(jstr(&st(this)?.s.to_lowercase()))
}
/// @java virtual java/lang/String.toUpperCase()Ljava/lang/String;
pub fn to_upper_case(this: &Ref) -> Result<Ref, Throw> {
    Ok(jstr(&st(this)?.s.to_uppercase()))
}
/// @java virtual java/lang/String.equals(Ljava/lang/Object;)Z
pub fn equals(this: &Ref, o: &Ref) -> Result<bool, Throw> {
    st(this)?.java_equals(o)
}
/// @java virtual java/lang/String.equalsIgnoreCase(Ljava/lang/String;)Z
pub fn equals_ignore_case(this: &Ref, o: &Ref) -> Result<bool, Throw> {
    let a = st(this)?;
    Ok(downcast::<JString>(o).is_some_and(|b| a.s.to_lowercase() == b.s.to_lowercase()))
}
/// @java virtual java/lang/String.hashCode()I
pub fn hash_code(this: &Ref) -> Result<i32, Throw> {
    Ok(hash_u16(&st(this)?.u))
}
/// @java virtual java/lang/String.toString()Ljava/lang/String;
pub fn to_string(this: &Ref) -> Result<Ref, Throw> {
    st(this)?;
    Ok(this.clone())
}
/// @java virtual java/lang/String.compareTo(Ljava/lang/String;)I
pub fn compare_to(this: &Ref, o: &Ref) -> Result<i32, Throw> {
    Ok(cmp_u16(&st(this)?.u, &req::<JString>(o)?.u))
}
/// @java virtual java/lang/String.concat(Ljava/lang/String;)Ljava/lang/String;
pub fn concat_str(this: &Ref, o: &Ref) -> Result<Ref, Throw> {
    Ok(jstr(&format!("{}{}", st(this)?.s, rstr(o)?)))
}
/// @java virtual java/lang/String.replace(CC)Ljava/lang/String;
pub fn replace_char(this: &Ref, a: u16, b: u16) -> Result<Ref, Throw> {
    Ok(jstr16(st(this)?.u.iter().map(|c| if *c == a { b } else { *c }).collect()))
}
/// @java virtual java/lang/String.replace(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Ljava/lang/String;
pub fn replace_cs(this: &Ref, a: &Ref, b: &Ref) -> Result<Ref, Throw> {
    Ok(jstr(&st(this)?.s.replace(&cs(a)?, &cs(b)?)))
}
/// @java virtual java/lang/String.intern()Ljava/lang/String;
pub fn intern(this: &Ref) -> Result<Ref, Throw> {
    Ok(lit(&st(this)?.s))
}
/// @java virtual java/lang/String.toCharArray()[C
pub fn to_char_array(this: &Ref) -> Result<Ref, Throw> {
    Ok(array::from_vec(&array::ARRAY_C, st(this)?.u.clone()))
}
/// @java static java/lang/String.valueOf(Ljava/lang/Object;)Ljava/lang/String;
pub fn value_of_obj(o: &Ref) -> Result<Ref, Throw> {
    Ok(jstr(&display(o)?))
}
/// @java static java/lang/String.valueOf(I)Ljava/lang/String;
pub fn value_of_i(v: i32) -> Result<Ref, Throw> {
    Ok(jstr(&v.to_string()))
}
/// @java static java/lang/String.valueOf(J)Ljava/lang/String;
pub fn value_of_j(v: i64) -> Result<Ref, Throw> {
    Ok(jstr(&v.to_string()))
}
/// @java static java/lang/String.valueOf(F)Ljava/lang/String;
pub fn value_of_f(v: f32) -> Result<Ref, Throw> {
    Ok(jstr(&fmt_f32(v)))
}
/// @java static java/lang/String.valueOf(D)Ljava/lang/String;
pub fn value_of_d(v: f64) -> Result<Ref, Throw> {
    Ok(jstr(&fmt_f64(v)))
}
/// @java static java/lang/String.valueOf(Z)Ljava/lang/String;
pub fn value_of_z(v: bool) -> Result<Ref, Throw> {
    Ok(jstr(&v.to_string()))
}
/// @java static java/lang/String.valueOf(C)Ljava/lang/String;
pub fn value_of_c(v: u16) -> Result<Ref, Throw> {
    Ok(jstr16(vec![v]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_and_basics() {
        assert_eq!(hash_code(&jstr("hello")).unwrap(), 99162322);
        assert_eq!(hash_code(&jstr("")).unwrap(), 0);
        assert_eq!(length(&jstr("a\u{1F600}b")).unwrap(), 4);
        assert_eq!(char_at(&jstr("a\u{1F600}b"), 3).unwrap(), 'b' as u16);
        assert!(char_at(&jstr("abc"), 3).is_err());
        let t = trim(&jstr("  x y\t\n")).unwrap();
        assert_eq!(display(&t).unwrap(), "x y");
        assert_eq!(display(&substring2(&jstr("hello"), 1, 3).unwrap()).unwrap(), "el");
        assert!(substring2(&jstr("hello"), 3, 9).is_err());
        assert_eq!(index_of_str(&jstr("hello"), &jstr("ll")).unwrap(), 2);
        assert_eq!(index_of_char(&jstr("hello"), 'z' as i32).unwrap(), -1);
        assert_eq!(compare_to(&jstr("apple"), &jstr("apricot")).unwrap(), 'p' as i32 - 'r' as i32);
        assert!(equals_ignore_case(&jstr("AbC"), &jstr("aBc")).unwrap());
        assert_eq!(display(&replace_cs(&jstr("a.b.c"), &jstr("."), &jstr("-")).unwrap()).unwrap(), "a-b-c");
    }

    #[test]
    fn literals_are_interned() {
        assert!(ref_eq(&lit("same"), &lit("same")));
        assert!(!ref_eq(&lit("same"), &jstr("same")));
    }

    #[test]
    fn java_float_printing() {
        assert_eq!(fmt_f64(1.0), "1.0");
        assert_eq!(fmt_f32(0.1), "0.1");
        assert_eq!(fmt_f64(1e7), "1.0E7");
        assert_eq!(fmt_f64(1.0e-5), "1.0E-5");
        assert_eq!(fmt_f64(100.0), "100.0");
        assert_eq!(fmt_f64(-0.0), "-0.0");
        assert_eq!(fmt_f64(f64::NAN), "NaN");
        assert_eq!(fmt_f64(f64::NEG_INFINITY), "-Infinity");
        assert_eq!(fmt_f64(123456.789), "123456.789");
        assert_eq!(fmt_f64(0.001), "0.001");
        assert_eq!(fmt_f64(1.2345e10), "1.2345E10");
        assert_eq!(fmt_f32(16777216.0), "1.6777216E7");
        assert_eq!(fmt_f64(0.1 + 0.2), "0.30000000000000004");
    }

    #[test]
    fn concat_recipe() {
        let r = concat("n=\u{1}, f=\u{1}, s=\u{2}!", &[Value::I(5), Value::F(0.5), Value::R(jstr("x"))]).unwrap();
        assert_eq!(display(&r).unwrap(), "n=5, f=0.5, s=x!");
        let r = concat("\u{1}\u{1}", &[Value::R(None), Value::Z(true)]).unwrap();
        assert_eq!(display(&r).unwrap(), "nulltrue");
    }
}
