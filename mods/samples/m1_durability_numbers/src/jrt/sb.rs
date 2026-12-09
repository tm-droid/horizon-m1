//! java.lang.StringBuilder over UTF-16 units.
use super::string::{display, jstr16, value_str};
use super::*;
use std::any::Any;
use std::sync::Mutex;

class!(STRING_BUILDER, "java/lang/StringBuilder", Some(&OBJECT), &[&CHAR_SEQUENCE, &COMPARABLE]);

pub struct StringBuilder {
    v: Mutex<Vec<u16>>,
}
impl Object for StringBuilder {
    fn class(&self) -> &'static Class {
        &STRING_BUILDER
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn java_to_string(&self) -> Result<Ref, Throw> {
        Ok(jstr16(lk(&self.v).clone()))
    }
}

fn sbo(this: &Ref) -> Result<&StringBuilder, Throw> {
    req::<StringBuilder>(this)
}
fn push(this: &Ref, u: Vec<u16>) -> Result<Ref, Throw> {
    lk(&sbo(this)?.v).extend(u);
    Ok(this.clone())
}
fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// @java ctor java/lang/StringBuilder.<init>()V
pub fn new_sb() -> Result<Ref, Throw> {
    Ok(rf(StringBuilder { v: Mutex::new(Vec::new()) }))
}
/// @java ctor java/lang/StringBuilder.<init>(I)V
pub fn new_sb_cap(n: i32) -> Result<Ref, Throw> {
    if n < 0 {
        return Err(negative_size(n));
    }
    new_sb()
}
/// @java ctor java/lang/StringBuilder.<init>(Ljava/lang/String;)V java/lang/StringBuilder.<init>(Ljava/lang/CharSequence;)V
pub fn new_sb_str(s: &Ref) -> Result<Ref, Throw> {
    if s.is_none() {
        return Err(npe());
    }
    Ok(rf(StringBuilder { v: Mutex::new(units(&display(s)?)) }))
}

/// @java virtual java/lang/StringBuilder.append(Ljava/lang/String;)Ljava/lang/StringBuilder; java/lang/StringBuilder.append(Ljava/lang/Object;)Ljava/lang/StringBuilder; java/lang/StringBuilder.append(Ljava/lang/CharSequence;)Ljava/lang/StringBuilder;
pub fn append_obj(this: &Ref, o: &Ref) -> Result<Ref, Throw> {
    push(this, units(&display(o)?))
}
/// @java virtual java/lang/StringBuilder.append(C)Ljava/lang/StringBuilder;
pub fn append_c(this: &Ref, c: u16) -> Result<Ref, Throw> {
    push(this, vec![c])
}
/// @java virtual java/lang/StringBuilder.append(I)Ljava/lang/StringBuilder;
pub fn append_i(this: &Ref, v: i32) -> Result<Ref, Throw> {
    push(this, units(&v.to_string()))
}
/// @java virtual java/lang/StringBuilder.append(J)Ljava/lang/StringBuilder;
pub fn append_j(this: &Ref, v: i64) -> Result<Ref, Throw> {
    push(this, units(&v.to_string()))
}
/// @java virtual java/lang/StringBuilder.append(F)Ljava/lang/StringBuilder;
pub fn append_f(this: &Ref, v: f32) -> Result<Ref, Throw> {
    push(this, units(&value_str(&Value::F(v))?))
}
/// @java virtual java/lang/StringBuilder.append(D)Ljava/lang/StringBuilder;
pub fn append_d(this: &Ref, v: f64) -> Result<Ref, Throw> {
    push(this, units(&value_str(&Value::D(v))?))
}
/// @java virtual java/lang/StringBuilder.append(Z)Ljava/lang/StringBuilder;
pub fn append_z(this: &Ref, v: bool) -> Result<Ref, Throw> {
    push(this, units(if v { "true" } else { "false" }))
}
/// @java virtual java/lang/StringBuilder.insert(ILjava/lang/String;)Ljava/lang/StringBuilder;
pub fn insert_str(this: &Ref, i: i32, s: &Ref) -> Result<Ref, Throw> {
    let u = units(&display(s)?);
    let mut v = lk(&sbo(this)?.v);
    if i < 0 || i as usize > v.len() {
        return Err(sioobe(format!("offset {i}, length {}", v.len())));
    }
    v.splice(i as usize..i as usize, u);
    Ok(this.clone())
}
/// @java virtual java/lang/StringBuilder.insert(IC)Ljava/lang/StringBuilder;
pub fn insert_c(this: &Ref, i: i32, c: u16) -> Result<Ref, Throw> {
    let mut v = lk(&sbo(this)?.v);
    if i < 0 || i as usize > v.len() {
        return Err(sioobe(format!("offset {i}, length {}", v.len())));
    }
    v.insert(i as usize, c);
    Ok(this.clone())
}
/// @java virtual java/lang/StringBuilder.reverse()Ljava/lang/StringBuilder;
pub fn reverse(this: &Ref) -> Result<Ref, Throw> {
    let mut v = lk(&sbo(this)?.v);
    v.reverse();
    let mut i = 0;
    while i + 1 < v.len() {
        if (0xDC00..0xE000).contains(&v[i]) && (0xD800..0xDC00).contains(&v[i + 1]) {
            v.swap(i, i + 1);
            i += 2;
        } else {
            i += 1;
        }
    }
    drop(v);
    Ok(this.clone())
}
/// @java virtual java/lang/StringBuilder.setLength(I)V
pub fn set_length(this: &Ref, n: i32) -> Result<(), Throw> {
    if n < 0 {
        return Err(sioobe(format!("String index out of range: {n}")));
    }
    lk(&sbo(this)?.v).resize(n as usize, 0);
    Ok(())
}
/// @java virtual java/lang/StringBuilder.length()I
pub fn length(this: &Ref) -> Result<i32, Throw> {
    Ok(lk(&sbo(this)?.v).len() as i32)
}
/// @java virtual java/lang/StringBuilder.isEmpty()Z
pub fn is_empty(this: &Ref) -> Result<bool, Throw> {
    Ok(lk(&sbo(this)?.v).is_empty())
}
/// @java virtual java/lang/StringBuilder.charAt(I)C
pub fn char_at(this: &Ref, i: i32) -> Result<u16, Throw> {
    let v = lk(&sbo(this)?.v);
    usize::try_from(i).ok().and_then(|u| v.get(u).copied()).ok_or_else(|| sioobe(format!("index {i},length {}", v.len())))
}
/// @java virtual java/lang/StringBuilder.setCharAt(IC)V
pub fn set_char_at(this: &Ref, i: i32, c: u16) -> Result<(), Throw> {
    let mut v = lk(&sbo(this)?.v);
    let n = v.len();
    match usize::try_from(i).ok().and_then(|u| v.get_mut(u)) {
        Some(x) => {
            *x = c;
            Ok(())
        }
        None => Err(sioobe(format!("index {i},length {n}"))),
    }
}
/// @java virtual java/lang/StringBuilder.deleteCharAt(I)Ljava/lang/StringBuilder;
pub fn delete_char_at(this: &Ref, i: i32) -> Result<Ref, Throw> {
    let mut v = lk(&sbo(this)?.v);
    if i < 0 || i as usize >= v.len() {
        return Err(sioobe(format!("index {i},length {}", v.len())));
    }
    v.remove(i as usize);
    Ok(this.clone())
}
/// @java virtual java/lang/StringBuilder.delete(II)Ljava/lang/StringBuilder;
pub fn delete(this: &Ref, start: i32, end: i32) -> Result<Ref, Throw> {
    let mut v = lk(&sbo(this)?.v);
    let end = (end.max(0) as usize).min(v.len());
    if start < 0 || start as usize > end {
        return Err(sioobe(format!("start {start}, end {end}, length {}", v.len())));
    }
    v.drain(start as usize..end);
    Ok(this.clone())
}
/// @java virtual java/lang/StringBuilder.toString()Ljava/lang/String;
pub fn to_string(this: &Ref) -> Result<Ref, Throw> {
    obj_to_string(this)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_and_edit() {
        let sb = new_sb().unwrap();
        append_obj(&sb, &jstr("ab")).unwrap();
        append_obj(&sb, &None).unwrap();
        append_i(&sb, -5).unwrap();
        append_c(&sb, 'x' as u16).unwrap();
        append_f(&sb, 1.0).unwrap();
        append_z(&sb, true).unwrap();
        assert_eq!(display(&to_string(&sb).unwrap()).unwrap(), "abnull-5x1.0true");
        let t = new_sb_str(&jstr("hello")).unwrap();
        insert_str(&t, 0, &jstr(">")).unwrap();
        delete_char_at(&t, 1).unwrap();
        delete(&t, 3, 99).unwrap();
        assert_eq!(display(&to_string(&t).unwrap()).unwrap(), ">el");
        set_length(&t, 1).unwrap();
        assert_eq!(length(&t).unwrap(), 1);
        assert!(char_at(&t, 1).is_err());
    }

    #[test]
    fn reverse_keeps_surrogate_pairs() {
        let sb = new_sb_str(&jstr("a\u{1F600}b")).unwrap();
        reverse(&sb).unwrap();
        assert_eq!(display(&to_string(&sb).unwrap()).unwrap(), "b\u{1F600}a");
    }
}
