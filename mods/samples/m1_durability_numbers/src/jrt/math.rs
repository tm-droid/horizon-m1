//! Java arithmetic helpers for translated bytecode, and the `java.lang.Math` subset.
use super::*;

pub fn idiv(a: i32, b: i32) -> Result<i32, Throw> {
    if b == 0 { Err(arithmetic("/ by zero")) } else { Ok(a.wrapping_div(b)) }
}
pub fn irem(a: i32, b: i32) -> Result<i32, Throw> {
    if b == 0 { Err(arithmetic("/ by zero")) } else { Ok(a.wrapping_rem(b)) }
}
pub fn ldiv(a: i64, b: i64) -> Result<i64, Throw> {
    if b == 0 { Err(arithmetic("/ by zero")) } else { Ok(a.wrapping_div(b)) }
}
pub fn lrem(a: i64, b: i64) -> Result<i64, Throw> {
    if b == 0 { Err(arithmetic("/ by zero")) } else { Ok(a.wrapping_rem(b)) }
}
/// Rust's `as` casts already saturate and map NaN to 0, exactly as Java's.
pub fn f2i(x: f32) -> i32 { x as i32 }
pub fn f2l(x: f32) -> i64 { x as i64 }
pub fn d2i(x: f64) -> i32 { x as i32 }
pub fn d2l(x: f64) -> i64 { x as i64 }
pub fn ishl(a: i32, n: i32) -> i32 { a.wrapping_shl(n as u32) }
pub fn ishr(a: i32, n: i32) -> i32 { a.wrapping_shr(n as u32) }
pub fn iushr(a: i32, n: i32) -> i32 { (a as u32).wrapping_shr(n as u32) as i32 }
pub fn lshl(a: i64, n: i32) -> i64 { a.wrapping_shl(n as u32) }
pub fn lshr(a: i64, n: i32) -> i64 { a.wrapping_shr(n as u32) }
pub fn lushr(a: i64, n: i32) -> i64 { (a as u64).wrapping_shr(n as u32) as i64 }
pub fn lcmp(a: i64, b: i64) -> i32 { (a > b) as i32 - (a < b) as i32 }
pub fn fcmpl(a: f32, b: f32) -> i32 { if a > b { 1 } else if a == b { 0 } else { -1 } }
pub fn fcmpg(a: f32, b: f32) -> i32 { if a < b { -1 } else if a == b { 0 } else { 1 } }
pub fn dcmpl(a: f64, b: f64) -> i32 { if a > b { 1 } else if a == b { 0 } else { -1 } }
pub fn dcmpg(a: f64, b: f64) -> i32 { if a < b { -1 } else if a == b { 0 } else { 1 } }
pub fn i2b(a: i32) -> i8 { a as i8 }
pub fn i2c(a: i32) -> u16 { a as u16 }
pub fn i2s(a: i32) -> i16 { a as i16 }

/// @java static java/lang/Math.abs(I)I
pub fn abs_i(a: i32) -> Result<i32, Throw> { Ok(a.wrapping_abs()) }
/// @java static java/lang/Math.abs(J)J
pub fn abs_j(a: i64) -> Result<i64, Throw> { Ok(a.wrapping_abs()) }
/// @java static java/lang/Math.abs(F)F
pub fn abs_f(a: f32) -> Result<f32, Throw> { Ok(a.abs()) }
/// @java static java/lang/Math.abs(D)D
pub fn abs_d(a: f64) -> Result<f64, Throw> { Ok(a.abs()) }
/// @java static java/lang/Math.min(II)I
pub fn min_i(a: i32, b: i32) -> Result<i32, Throw> { Ok(a.min(b)) }
/// @java static java/lang/Math.min(JJ)J
pub fn min_j(a: i64, b: i64) -> Result<i64, Throw> { Ok(a.min(b)) }
/// @java static java/lang/Math.max(II)I
pub fn max_i(a: i32, b: i32) -> Result<i32, Throw> { Ok(a.max(b)) }
/// @java static java/lang/Math.max(JJ)J
pub fn max_j(a: i64, b: i64) -> Result<i64, Throw> { Ok(a.max(b)) }

fn fmin(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else if a == 0.0 && b == 0.0 { if a.is_sign_negative() { a } else { b } } else { a.min(b) }
}
fn fmax(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() { f64::NAN } else if a == 0.0 && b == 0.0 { if a.is_sign_negative() { b } else { a } } else { a.max(b) }
}
/// @java static java/lang/Math.min(FF)F
pub fn min_f(a: f32, b: f32) -> Result<f32, Throw> { Ok(fmin(a as f64, b as f64) as f32) }
/// @java static java/lang/Math.min(DD)D
pub fn min_d(a: f64, b: f64) -> Result<f64, Throw> { Ok(fmin(a, b)) }
/// @java static java/lang/Math.max(FF)F
pub fn max_f(a: f32, b: f32) -> Result<f32, Throw> { Ok(fmax(a as f64, b as f64) as f32) }
/// @java static java/lang/Math.max(DD)D
pub fn max_d(a: f64, b: f64) -> Result<f64, Throw> { Ok(fmax(a, b)) }
/// @java static java/lang/Math.floor(D)D
pub fn floor(a: f64) -> Result<f64, Throw> { Ok(a.floor()) }
/// @java static java/lang/Math.ceil(D)D
pub fn ceil(a: f64) -> Result<f64, Throw> { Ok(a.ceil()) }
/// @java static java/lang/Math.sqrt(D)D
pub fn sqrt(a: f64) -> Result<f64, Throw> { Ok(a.sqrt()) }
/// @java static java/lang/Math.sin(D)D
pub fn sin(a: f64) -> Result<f64, Throw> { Ok(a.sin()) }
/// @java static java/lang/Math.cos(D)D
pub fn cos(a: f64) -> Result<f64, Throw> { Ok(a.cos()) }
/// @java static java/lang/Math.atan2(DD)D
pub fn atan2(a: f64, b: f64) -> Result<f64, Throw> { Ok(a.atan2(b)) }
/// @java static java/lang/Math.exp(D)D
pub fn exp(a: f64) -> Result<f64, Throw> { Ok(a.exp()) }
/// @java static java/lang/Math.log(D)D
pub fn log(a: f64) -> Result<f64, Throw> { Ok(a.ln()) }
/// @java static java/lang/Math.pow(DD)D
pub fn pow(a: f64, b: f64) -> Result<f64, Throw> {
    Ok(if b.is_nan() || (a.abs() == 1.0 && b.is_infinite()) { f64::NAN } else { a.powf(b) })
}
/// Java rounding: floor(x + 0.5) computed without the precision loss of the addition.
fn round_half_up(x: f64) -> f64 {
    let r = x.floor();
    if x - r >= 0.5 { r + 1.0 } else { r }
}
/// @java static java/lang/Math.round(F)I
pub fn round_f(a: f32) -> Result<i32, Throw> { Ok(round_half_up(a as f64) as i32) }
/// @java static java/lang/Math.round(D)J
pub fn round_d(a: f64) -> Result<i64, Throw> { Ok(round_half_up(a) as i64) }
/// @java static java/lang/Math.signum(D)D
pub fn signum_d(a: f64) -> Result<f64, Throw> { Ok(if a == 0.0 || a.is_nan() { a } else { a.signum() }) }
/// @java static java/lang/Math.signum(F)F
pub fn signum_f(a: f32) -> Result<f32, Throw> { Ok(if a == 0.0 || a.is_nan() { a } else { a.signum() }) }
/// @java static java/lang/Math.floorDiv(II)I
pub fn floor_div(a: i32, b: i32) -> Result<i32, Throw> {
    let q = idiv(a, b)?;
    Ok(if (a % b != 0) && ((a < 0) != (b < 0)) { q - 1 } else { q })
}
/// @java static java/lang/Math.floorMod(II)I
pub fn floor_mod(a: i32, b: i32) -> Result<i32, Throw> {
    let m = irem(a, b)?;
    Ok(if m != 0 && ((m < 0) != (b < 0)) { m + b } else { m })
}
/// @java static java/lang/Math.clamp(JII)I
pub fn clamp_jii(v: i64, lo: i32, hi: i32) -> Result<i32, Throw> {
    if lo > hi { return Err(iae(&format!("{lo} > {hi}"))); }
    Ok(v.clamp(lo as i64, hi as i64) as i32)
}
/// @java static java/lang/Math.clamp(JJJ)J
pub fn clamp_jjj(v: i64, lo: i64, hi: i64) -> Result<i64, Throw> {
    if lo > hi { return Err(iae(&format!("{lo} > {hi}"))); }
    Ok(v.clamp(lo, hi))
}
/// @java static java/lang/Math.clamp(DDD)D
pub fn clamp_d(v: f64, lo: f64, hi: f64) -> Result<f64, Throw> {
    if lo.is_nan() || hi.is_nan() || lo > hi { return Err(iae(&format!("{lo} > {hi}"))); }
    Ok(fmin(hi, fmax(v, lo)))
}
/// @java static java/lang/Math.clamp(FFF)F
pub fn clamp_f(v: f32, lo: f32, hi: f32) -> Result<f32, Throw> {
    Ok(clamp_d(v as f64, lo as f64, hi as f64)? as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_arithmetic() {
        assert!(idiv(1, 0).is_err());
        assert_eq!(idiv(i32::MIN, -1).unwrap(), i32::MIN);
        assert_eq!(irem(i32::MIN, -1).unwrap(), 0);
        assert_eq!(irem(-7, 3).unwrap(), -1);
        assert_eq!(f2i(f32::NAN), 0);
        assert_eq!(d2i(1e20), i32::MAX);
        assert_eq!(d2l(-1e30), i64::MIN);
        assert_eq!(ishl(1, 33), 2);
        assert_eq!(iushr(-1, 28), 15);
        assert_eq!(lushr(-1, 63), 1);
        assert_eq!(fcmpl(f32::NAN, 1.0), -1);
        assert_eq!(fcmpg(f32::NAN, 1.0), 1);
        assert_eq!(i2b(200), -56);
        assert_eq!(i2c(-1), 65535);
        assert_eq!(i2s(70000), 4464);
    }

    #[test]
    fn java_math() {
        assert_eq!(round_f(-2.5).unwrap(), -2);
        assert_eq!(round_f(2.5).unwrap(), 3);
        assert_eq!(round_f(0.49999997).unwrap(), 0);
        assert_eq!(round_f(f32::NAN).unwrap(), 0);
        assert_eq!(round_d(0.49999999999999994).unwrap(), 0);
        assert_eq!(round_d(-0.5).unwrap(), 0);
        assert_eq!(round_d(1e300).unwrap(), i64::MAX);
        assert_eq!(floor_mod(-7, 3).unwrap(), 2);
        assert_eq!(floor_div(-7, 2).unwrap(), -4);
        assert!(min_d(0.0, -0.0).unwrap().is_sign_negative());
        assert!(max_d(f64::NAN, 1.0).unwrap().is_nan());
        assert!(pow(1.0, f64::NAN).unwrap().is_nan());
        assert_eq!(clamp_jii(300, 0, 255).unwrap(), 255);
    }
}
