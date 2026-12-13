// src/fixed.rs
use core::fmt;
use core::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

/// Signed 48.16 fixed-point number.
///
/// All arithmetic is integer arithmetic, so results are bit-identical on
/// every platform. Multiplication and division widen to `i128` internally
/// and round toward negative infinity.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Fx(i64);

impl Fx {
    /// Number of fractional bits.
    pub const FRAC_BITS: u32 = 16;
    const ONE_RAW: i64 = 1 << Self::FRAC_BITS;

    pub const ZERO: Fx = Fx(0);
    pub const ONE: Fx = Fx(Self::ONE_RAW);
    pub const HALF: Fx = Fx(Self::ONE_RAW / 2);
    pub const MAX: Fx = Fx(i64::MAX);
    pub const MIN: Fx = Fx(i64::MIN);

    /// Build from the raw underlying integer.
    #[inline]
    pub const fn from_raw(raw: i64) -> Fx {
        Fx(raw)
    }

    /// The raw underlying integer. Use this for serialization and hashing.
    #[inline]
    pub const fn raw(self) -> i64 {
        self.0
    }

    /// Build from a whole number.
    #[inline]
    pub const fn from_int(n: i32) -> Fx {
        Fx((n as i64) << Self::FRAC_BITS)
    }

    /// Build from a ratio, e.g. `Fx::from_ratio(3, 4)` is 0.75.
    ///
    /// # Panics
    /// Panics if `den` is zero.
    #[inline]
    pub const fn from_ratio(num: i32, den: i32) -> Fx {
        assert!(den != 0, "Fx::from_ratio: zero denominator");
        Fx(((num as i64) << Self::FRAC_BITS).div_euclid(den as i64))
    }

    /// Whole part, rounded toward negative infinity.
    #[inline]
    pub const fn floor_int(self) -> i64 {
        self.0 >> Self::FRAC_BITS
    }

    #[inline]
    pub const fn floor(self) -> Fx {
        Fx(self.0 & !(Self::ONE_RAW - 1))
    }

    #[inline]
    pub const fn abs(self) -> Fx {
        Fx(self.0.wrapping_abs())
    }

    #[inline]
    pub fn min(self, other: Fx) -> Fx {
        if self <= other {
            self
        } else {
            other
        }
    }

    #[inline]
    pub fn max(self, other: Fx) -> Fx {
        if self >= other {
            self
        } else {
            other
        }
    }

    #[inline]
    pub fn clamp(self, lo: Fx, hi: Fx) -> Fx {
        self.max(lo).min(hi)
    }

    /// Linear interpolation: `self + (to - self) * t`.
    #[inline]
    pub fn lerp(self, to: Fx, t: Fx) -> Fx {
        self + (to - self) * t
    }

    /// Square root, rounded down. Negative input returns zero.
    pub fn sqrt(self) -> Fx {
        if self.0 <= 0 {
            return Fx::ZERO;
        }
        // sqrt(raw / 2^16) * 2^16 == sqrt(raw * 2^16)
        let n = (self.0 as u128) << Self::FRAC_BITS;
        Fx(isqrt_u128(n) as i64)
    }

    /// Checked division. Returns `None` when dividing by zero or on overflow.
    pub fn checked_div(self, rhs: Fx) -> Option<Fx> {
        if rhs.0 == 0 {
            return None;
        }
        let q = ((self.0 as i128) << Self::FRAC_BITS).div_euclid(rhs.0 as i128);
        i64::try_from(q).ok().map(Fx)
    }

    /// Lossy conversion for rendering and debugging only.
    /// Never feed the result back into the simulation.
    #[inline]
    pub fn to_f64(self) -> f64 {
        self.0 as f64 / Self::ONE_RAW as f64
    }
}

pub(crate) fn isqrt_u128(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    // Newton's method from an over-estimate; converges monotonically down.
    let shift = (128 - n.leading_zeros() + 1) / 2;
    let mut x = 1u128 << shift;
    loop {
        let y = (x + n / x) >> 1;
        if y >= x {
            return x;
        }
        x = y;
    }
}

impl Add for Fx {
    type Output = Fx;
    #[inline]
    fn add(self, rhs: Fx) -> Fx {
        Fx(self.0.wrapping_add(rhs.0))
    }
}

impl Sub for Fx {
    type Output = Fx;
    #[inline]
    fn sub(self, rhs: Fx) -> Fx {
        Fx(self.0.wrapping_sub(rhs.0))
    }
}

impl Mul for Fx {
    type Output = Fx;
    #[inline]
    fn mul(self, rhs: Fx) -> Fx {
        let p = (self.0 as i128 * rhs.0 as i128) >> Self::FRAC_BITS;
        Fx(p as i64)
    }
}

impl Div for Fx {
    type Output = Fx;
    /// # Panics
    /// Panics on division by zero. Use [`Fx::checked_div`] to avoid that.
    #[inline]
    fn div(self, rhs: Fx) -> Fx {
        self.checked_div(rhs)
            .expect("Fx division by zero or overflow")
    }
}

impl Neg for Fx {
    type Output = Fx;
    #[inline]
    fn neg(self) -> Fx {
        Fx(self.0.wrapping_neg())
    }
}

impl AddAssign for Fx {
    #[inline]
    fn add_assign(&mut self, rhs: Fx) {
        *self = *self + rhs;
    }
}

impl SubAssign for Fx {
    #[inline]
    fn sub_assign(&mut self, rhs: Fx) {
        *self = *self - rhs;
    }
}

impl From<i32> for Fx {
    #[inline]
    fn from(n: i32) -> Fx {
        Fx::from_int(n)
    }
}

impl fmt::Debug for Fx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Fx({} raw={})", self.to_f64(), self.0)
    }
}

impl fmt::Display for Fx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_f64())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_arithmetic() {
        let a = Fx::from_int(3);
        let b = Fx::from_ratio(1, 2);
        assert_eq!(a + b, Fx::from_ratio(7, 2));
        assert_eq!(a - b, Fx::from_ratio(5, 2));
        assert_eq!(a * b, Fx::from_ratio(3, 2));
        assert_eq!(a / b, Fx::from_int(6));
        assert_eq!(-a, Fx::from_int(-3));
    }

    #[test]
    fn floor_rounds_toward_negative_infinity() {
        assert_eq!(Fx::from_ratio(7, 2).floor_int(), 3);
        assert_eq!(Fx::from_ratio(-7, 2).floor_int(), -4);
        assert_eq!(Fx::from_ratio(-7, 2).floor(), Fx::from_int(-4));
    }

    #[test]
    fn sqrt_values() {
        assert_eq!(Fx::from_int(16).sqrt(), Fx::from_int(4));
        assert_eq!(Fx::from_ratio(1, 4).sqrt(), Fx::HALF);
        assert_eq!(Fx::from_int(-1).sqrt(), Fx::ZERO);
        let two = Fx::from_int(2).sqrt();
        assert!((two.to_f64() - 2f64.sqrt()).abs() < 1.0 / 65536.0);
    }

    #[test]
    fn checked_div_by_zero() {
        assert_eq!(Fx::ONE.checked_div(Fx::ZERO), None);
    }

    #[test]
    fn lerp_and_clamp() {
        let a = Fx::from_int(10);
        let b = Fx::from_int(20);
        assert_eq!(a.lerp(b, Fx::HALF), Fx::from_int(15));
        assert_eq!(Fx::from_int(25).clamp(a, b), b);
    }

    #[test]
    fn known_raw_values_are_stable() {
        // Golden values: if these change, saved replays break.
        assert_eq!(Fx::from_ratio(1, 3).raw(), 21845);
        assert_eq!((Fx::from_ratio(1, 3) * Fx::from_int(3)).raw(), 65535);
        assert_eq!(Fx::from_int(2).sqrt().raw(), 92681);
    }
}

#[cfg(test)]
mod sqrt_sweep {
    use super::*;

    #[test]
    fn sqrt_is_floor_of_true_root() {
        let mut raw: i64 = 1;
        while raw < i64::MAX / 3 {
            let r = Fx::from_raw(raw).sqrt().raw() as i128;
            let n = (raw as i128) << Fx::FRAC_BITS;
            assert!(r * r <= n && (r + 1) * (r + 1) > n, "raw={raw}");
            raw = raw * 3 + 7;
        }
    }
}
