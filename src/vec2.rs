// src/vec2.rs
use core::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

use crate::fixed::{isqrt_u128, Fx};

/// 2D vector of [`Fx`] values, for positions, velocities and directions.
///
/// Lengths and distances are computed from the exact 128-bit sum of
/// squares, so they never overflow and never lose precision before the
/// square root.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FxVec2 {
    pub x: Fx,
    pub y: Fx,
}

/// Exact squared length in raw units (raw_x² + raw_y²).
#[inline]
fn raw_len_sq(x: Fx, y: Fx) -> u128 {
    let (x, y) = (x.raw() as i128, y.raw() as i128);
    (x * x + y * y) as u128
}

impl FxVec2 {
    pub const ZERO: FxVec2 = FxVec2 {
        x: Fx::ZERO,
        y: Fx::ZERO,
    };

    #[inline]
    pub const fn new(x: Fx, y: Fx) -> FxVec2 {
        FxVec2 { x, y }
    }

    #[inline]
    pub const fn from_int(x: i32, y: i32) -> FxVec2 {
        FxVec2 {
            x: Fx::from_int(x),
            y: Fx::from_int(y),
        }
    }

    /// Unit vector pointing at `angle` radians (0 = +x, pi/2 = +y).
    pub fn from_angle(angle: Fx) -> FxVec2 {
        let (s, c) = angle.sin_cos();
        FxVec2 { x: c, y: s }
    }

    /// Angle of this vector in radians, in `[-pi, pi]`.
    pub fn angle(self) -> Fx {
        Fx::atan2(self.y, self.x)
    }

    #[inline]
    pub fn dot(self, o: FxVec2) -> Fx {
        self.x * o.x + self.y * o.y
    }

    /// 2D cross product (z of the 3D cross). Positive if `o` is
    /// counter-clockwise from `self`.
    #[inline]
    pub fn cross(self, o: FxVec2) -> Fx {
        self.x * o.y - self.y * o.x
    }

    /// Squared length, saturating at `Fx::MAX`.
    pub fn length_sq(self) -> Fx {
        let raw = raw_len_sq(self.x, self.y) >> Fx::FRAC_BITS;
        Fx::from_raw(i64::try_from(raw).unwrap_or(i64::MAX))
    }

    pub fn length(self) -> Fx {
        Fx::from_raw(isqrt_u128(raw_len_sq(self.x, self.y)) as i64)
    }

    pub fn dist(self, o: FxVec2) -> Fx {
        (o - self).length()
    }

    pub fn dist_sq(self, o: FxVec2) -> Fx {
        (o - self).length_sq()
    }

    /// `true` if `o` is within `radius` (inclusive). Exact, no square root.
    pub fn within(self, o: FxVec2, radius: Fx) -> bool {
        let d = o - self;
        let r = radius.raw().unsigned_abs() as u128;
        raw_len_sq(d.x, d.y) <= r * r
    }

    /// Same direction with length 1, or zero for a zero vector.
    pub fn normalize(self) -> FxVec2 {
        self.with_length(Fx::ONE)
    }

    /// Same direction with the given length, or zero for a zero vector.
    pub fn with_length(self, len: Fx) -> FxVec2 {
        let cur = isqrt_u128(raw_len_sq(self.x, self.y)) as i128;
        if cur == 0 {
            return FxVec2::ZERO;
        }
        let scale =
            |v: Fx| Fx::from_raw((v.raw() as i128 * len.raw() as i128).div_euclid(cur) as i64);
        FxVec2 {
            x: scale(self.x),
            y: scale(self.y),
        }
    }

    /// Step from `self` toward `target` by at most `max_step`.
    /// Returns the new position and whether it reached the target.
    pub fn move_toward(self, target: FxVec2, max_step: Fx) -> (FxVec2, bool) {
        let d = target - self;
        let step = max_step.raw().max(0) as u128;
        if raw_len_sq(d.x, d.y) <= step * step {
            return (target, true);
        }
        (self + d.with_length(max_step), false)
    }

    /// Rotate counter-clockwise by `angle` radians.
    pub fn rotate(self, angle: Fx) -> FxVec2 {
        let (s, c) = angle.sin_cos();
        FxVec2 {
            x: self.x * c - self.y * s,
            y: self.x * s + self.y * c,
        }
    }

    /// Clamp each component into the box `[min, max]`.
    pub fn clamp(self, min: FxVec2, max: FxVec2) -> FxVec2 {
        FxVec2 {
            x: self.x.clamp(min.x, max.x),
            y: self.y.clamp(min.y, max.y),
        }
    }

    pub fn lerp(self, to: FxVec2, t: Fx) -> FxVec2 {
        FxVec2 {
            x: self.x.lerp(to.x, t),
            y: self.y.lerp(to.y, t),
        }
    }
}

impl Add for FxVec2 {
    type Output = FxVec2;
    #[inline]
    fn add(self, o: FxVec2) -> FxVec2 {
        FxVec2 {
            x: self.x + o.x,
            y: self.y + o.y,
        }
    }
}

impl Sub for FxVec2 {
    type Output = FxVec2;
    #[inline]
    fn sub(self, o: FxVec2) -> FxVec2 {
        FxVec2 {
            x: self.x - o.x,
            y: self.y - o.y,
        }
    }
}

impl Neg for FxVec2 {
    type Output = FxVec2;
    #[inline]
    fn neg(self) -> FxVec2 {
        FxVec2 {
            x: -self.x,
            y: -self.y,
        }
    }
}

impl Mul<Fx> for FxVec2 {
    type Output = FxVec2;
    #[inline]
    fn mul(self, k: Fx) -> FxVec2 {
        FxVec2 {
            x: self.x * k,
            y: self.y * k,
        }
    }
}

impl AddAssign for FxVec2 {
    #[inline]
    fn add_assign(&mut self, o: FxVec2) {
        *self = *self + o;
    }
}

impl SubAssign for FxVec2 {
    #[inline]
    fn sub_assign(&mut self, o: FxVec2) {
        *self = *self - o;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(x: f64, y: f64) -> FxVec2 {
        FxVec2::new(
            Fx::from_raw((x * 65536.0) as i64),
            Fx::from_raw((y * 65536.0) as i64),
        )
    }

    #[test]
    fn length_and_normalize() {
        assert_eq!(FxVec2::from_int(3, 4).length(), Fx::from_int(5));
        assert_eq!(FxVec2::from_int(3, 4).length_sq(), Fx::from_int(25));
        assert_eq!(FxVec2::from_int(0, -7).normalize(), FxVec2::from_int(0, -1));
        assert_eq!(FxVec2::ZERO.normalize(), FxVec2::ZERO);
        let n = v(123.4, -56.7).normalize();
        assert!((n.length().to_f64() - 1.0).abs() < 3.0 / 65536.0);
    }

    #[test]
    fn huge_vectors_do_not_overflow() {
        let big = FxVec2::new(Fx::from_raw(i64::MAX / 2), Fx::from_raw(i64::MAX / 2));
        assert!(big.length() > Fx::ZERO);
        assert_eq!(big.length_sq(), Fx::MAX); // saturates
        assert!(big.normalize().length() <= Fx::ONE + Fx::from_raw(2));
    }

    #[test]
    fn move_toward_steps_and_arrives() {
        let mut p = FxVec2::from_int(0, 0);
        let target = FxVec2::from_int(30, 40); // distance 50
        let step = Fx::from_int(10);
        for i in 0..5 {
            let (np, arrived) = p.move_toward(target, step);
            p = np;
            assert_eq!(arrived, i == 4, "step {i}");
        }
        assert_eq!(p, target);
        assert_eq!(
            FxVec2::from_int(0, 0).move_toward(target, step).0,
            FxVec2::from_int(6, 8)
        );
    }

    #[test]
    fn within_is_exact() {
        let a = FxVec2::from_int(0, 0);
        assert!(a.within(FxVec2::from_int(3, 4), Fx::from_int(5)));
        assert!(!a.within(FxVec2::from_int(3, 4), Fx::from_int(5) - Fx::from_raw(1)));
    }

    #[test]
    fn angles_and_rotation() {
        let r = FxVec2::from_int(10, 0).rotate(Fx::FRAC_PI_2);
        assert!(r.x.abs() <= Fx::from_raw(2) && (r.y - Fx::from_int(10)).abs() <= Fx::from_raw(2));
        let a = FxVec2::from_int(-1, -1).angle().to_f64();
        assert!((a + 3.0 * std::f64::consts::FRAC_PI_4).abs() < 2.0 / 65536.0);
        let u = FxVec2::from_angle(Fx::PI);
        assert!((u.x + Fx::ONE).abs() <= Fx::from_raw(1) && u.y.abs() <= Fx::from_raw(2));
    }

    #[test]
    fn dot_cross_clamp_lerp() {
        let a = FxVec2::from_int(2, 3);
        let b = FxVec2::from_int(4, -1);
        assert_eq!(a.dot(b), Fx::from_int(5));
        assert_eq!(a.cross(b), Fx::from_int(-14));
        assert_eq!(
            FxVec2::from_int(-5, 50).clamp(FxVec2::ZERO, FxVec2::from_int(10, 10)),
            FxVec2::from_int(0, 10)
        );
        assert_eq!(a.lerp(b, Fx::HALF), FxVec2::from_int(3, 1));
    }

    #[test]
    fn golden_move_toward() {
        // pinned output for replay stability
        let (p, _) =
            FxVec2::from_int(1, 2).move_toward(FxVec2::from_int(400, -37), Fx::from_ratio(8, 5));
        // cross-checked against an independent Python implementation
        assert_eq!((p.x.raw(), p.y.raw()), (169895, 120871));
    }
}
