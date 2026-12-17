//! Local stand-ins for Java's `java.lang.Math` and Minecraft's `Mth`, so the core depends on no
//! engine crate.
//!
//! The special cases where Java differs from C's libm are reproduced exactly (`pow` with a NaN
//! exponent or `|x| == 1` with an infinite exponent is NaN; `round` is `floor(x + 1/2)` without
//! the 0.49999999999999994 bug and saturates). The transcendental functions themselves call Rust's
//! `f64` methods (the platform libm). HotSpot's x86-64 intrinsics for `sin`/`cos`/`log`/`exp`/`pow`
//! and fdlibm for `asin`/`acos`/`atan`/`atan2` agree with a correctly rounded libm except in rare
//! last-bit cases; that is the one deliberate approximation here.

/// `java.lang.Math` semantics.
pub mod java_math {
    /// `Math.sin`.
    #[inline]
    pub fn sin(x: f64) -> f64 {
        x.sin()
    }

    /// `Math.cos`.
    #[inline]
    pub fn cos(x: f64) -> f64 {
        x.cos()
    }

    /// `Math.asin` (NaN outside [-1, 1]).
    #[inline]
    pub fn asin(x: f64) -> f64 {
        x.asin()
    }

    /// `Math.acos` (NaN outside [-1, 1]).
    #[inline]
    pub fn acos(x: f64) -> f64 {
        x.acos()
    }

    /// `Math.atan`.
    #[inline]
    pub fn atan(x: f64) -> f64 {
        x.atan()
    }

    /// `Math.atan2(y, x)`.
    #[inline]
    pub fn atan2(y: f64, x: f64) -> f64 {
        y.atan2(x)
    }

    /// `Math.exp`.
    #[inline]
    pub fn exp(x: f64) -> f64 {
        x.exp()
    }

    /// `Math.log` (natural log; NaN for negatives, -Infinity for zero).
    #[inline]
    pub fn log(x: f64) -> f64 {
        x.ln()
    }

    /// `Math.pow`, with Java's special cases where C's `pow` differs.
    #[inline]
    pub fn pow(x: f64, y: f64) -> f64 {
        if y == 0.0 {
            return 1.0;
        }
        if y.is_nan() || (x.abs() == 1.0 && y.is_infinite()) {
            return f64::NAN;
        }
        x.powf(y)
    }

    /// `Math.round(double)`: the closest `long`, ties towards positive infinity, NaN to 0,
    /// saturating at `Long.MIN_VALUE` / `Long.MAX_VALUE`.
    #[inline]
    pub fn round(x: f64) -> i64 {
        if x.is_nan() {
            return 0;
        }
        let f = x.floor();
        // `x - f` is exact for every finite double, so this has no 0.49999999999999994 bug.
        let r = if x - f >= 0.5 { f + 1.0 } else { f };
        // Rust's float-to-int cast saturates, as Java's does.
        r as i64
    }
}

/// `net.minecraft.util.Mth` semantics used by GeckoLib.
pub mod mth {
    use std::sync::OnceLock;

    /// `Mth.PI` (`(float)Math.PI`).
    pub const PI: f32 = std::f64::consts::PI as f32;
    /// `Mth.DEG_TO_RAD` (`PI / 180.0F`, float arithmetic).
    pub const DEG_TO_RAD: f32 = PI / 180.0;
    /// `Mth.RAD_TO_DEG` (`180.0F / PI`, float arithmetic).
    pub const RAD_TO_DEG: f32 = 180.0 / PI;

    /// `65536 / (2 * PI)`, the double scale 26.x's table lookup uses.
    const SIN_SCALE: f64 = 10430.378350470453;

    fn table() -> &'static [f32; 65536] {
        static TABLE: OnceLock<Box<[f32; 65536]>> = OnceLock::new();
        TABLE.get_or_init(|| {
            let mut t = Box::new([0.0f32; 65536]);
            for (i, v) in t.iter_mut().enumerate() {
                *v = (i as f64 / SIN_SCALE).sin() as f32;
            }
            t
        })
    }

    /// Java `(long) d`: NaN to 0, saturating.
    #[inline]
    fn to_long(d: f64) -> i64 {
        d as i64
    }

    /// `Mth.sin(double)`: `SIN[(int)((long)(value * SIN_SCALE) & 65535)]`.
    #[inline]
    pub fn sin(value: f64) -> f32 {
        table()[(to_long(value * SIN_SCALE) & 65535) as usize]
    }

    /// `Mth.cos(double)`: `SIN[(int)((long)(value * SIN_SCALE + 16384) & 65535)]`.
    #[inline]
    pub fn cos(value: f64) -> f32 {
        table()[(to_long(value * SIN_SCALE + 16384.0) & 65535) as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pow_java_special_cases() {
        assert!(java_math::pow(1.0, f64::INFINITY).is_nan());
        assert!(java_math::pow(-1.0, f64::NEG_INFINITY).is_nan());
        assert!(java_math::pow(2.0, f64::NAN).is_nan());
        assert_eq!(java_math::pow(f64::NAN, 0.0), 1.0);
        assert_eq!(java_math::pow(2.0, 10.0), 1024.0);
    }

    #[test]
    fn round_matches_java() {
        assert_eq!(java_math::round(0.49999999999999994), 0);
        assert_eq!(java_math::round(0.5), 1);
        assert_eq!(java_math::round(-0.5), 0);
        assert_eq!(java_math::round(-1.5), -1);
        assert_eq!(java_math::round(2.5), 3);
        assert_eq!(java_math::round(f64::NAN), 0);
        assert_eq!(java_math::round(1e300), i64::MAX);
        assert_eq!(java_math::round(-1e300), i64::MIN);
    }

    #[test]
    fn mth_table_trig() {
        assert_eq!(mth::sin(0.0), 0.0);
        assert_eq!(mth::cos(0.0), 1.0);
        assert!((mth::sin(std::f64::consts::FRAC_PI_2) - 1.0).abs() < 1e-6);
        assert_eq!(mth::DEG_TO_RAD.to_bits(), 0x3c8e_fa35);
        assert_eq!(mth::RAD_TO_DEG.to_bits(), 0x4265_2ee0);
    }
}
