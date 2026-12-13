// src/trig.rs
//! Deterministic trigonometry for [`Fx`], using integer lookup tables with
//! linear interpolation. Angles are in radians. Results match `f64` to
//! within 2/65536 and are bit-identical on every platform.
use crate::fixed::Fx;
use crate::trig_tables::{ATAN_UNIT, SIN_QUARTER};

/// 2^40 / (2*pi), for converting radians to a Q24 fraction of a turn.
const INV_TAU_Q40: i128 = 174_992_710_548;
const PHASE_BITS: u32 = 24;
const PHASE_MASK: u32 = (1 << PHASE_BITS) - 1;
const QUARTER: u32 = 1 << (PHASE_BITS - 2);
/// bits of interpolation between table entries (table has 1024 per quadrant)
const FRAC_BITS: u32 = PHASE_BITS - 2 - 10;

impl Fx {
    /// pi
    pub const PI: Fx = Fx::from_raw(205_887);
    /// pi / 2
    pub const FRAC_PI_2: Fx = Fx::from_raw(102_944);
    /// 2 * pi
    pub const TAU: Fx = Fx::from_raw(411_775);

    /// Angle in radians to a 24-bit fraction of a full turn (wraps),
    /// rounded to nearest.
    #[inline]
    fn to_turn_phase(self) -> u32 {
        let turns_q24 = (self.raw() as i128 * INV_TAU_Q40 + (1 << 31)) >> 32;
        (turns_q24 as i64 as u32) & PHASE_MASK
    }

    /// Sine of a 24-bit turn phase (0..2^24 = one full turn).
    fn sin_phase(phase: u32) -> Fx {
        let quadrant = (phase >> (PHASE_BITS - 2)) & 3;
        let within = phase & (QUARTER - 1);
        let idx = (within >> FRAC_BITS) as usize; // 0..1023
        let frac = (within & ((1 << FRAC_BITS) - 1)) as i64;
        let half = 1i64 << (FRAC_BITS - 1);
        let lerp = |a: i32, b: i32| a as i64 + (((b - a) as i64 * frac + half) >> FRAC_BITS);
        let v = match quadrant {
            0 => lerp(SIN_QUARTER[idx], SIN_QUARTER[idx + 1]),
            1 => lerp(SIN_QUARTER[1024 - idx], SIN_QUARTER[1023 - idx]),
            2 => -lerp(SIN_QUARTER[idx], SIN_QUARTER[idx + 1]),
            _ => -lerp(SIN_QUARTER[1024 - idx], SIN_QUARTER[1023 - idx]),
        };
        Fx::from_raw(v)
    }

    /// Sine of an angle in radians.
    pub fn sin(self) -> Fx {
        Fx::sin_phase(self.to_turn_phase())
    }

    /// Cosine of an angle in radians.
    pub fn cos(self) -> Fx {
        Fx::sin_phase((self.to_turn_phase() + QUARTER) & PHASE_MASK)
    }

    /// Sine and cosine together.
    pub fn sin_cos(self) -> (Fx, Fx) {
        let p = self.to_turn_phase();
        (Fx::sin_phase(p), Fx::sin_phase((p + QUARTER) & PHASE_MASK))
    }

    /// Four-quadrant arctangent of `y / x` in radians, in `[-pi, pi]`.
    /// `atan2(0, 0)` is 0.
    pub fn atan2(y: Fx, x: Fx) -> Fx {
        let (yr, xr) = (y.raw(), x.raw());
        if xr == 0 && yr == 0 {
            return Fx::ZERO;
        }
        let ax = xr.unsigned_abs() as u128;
        let ay = yr.unsigned_abs() as u128;
        // ratio = min/max in Q22, so 0..=2^22; 1024 table steps of 2^12
        let (num, den, swapped) = if ay <= ax {
            (ay, ax, false)
        } else {
            (ax, ay, true)
        };
        let ratio = ((num << 22) / den) as usize;
        let idx = ratio >> 12; // 0..=1024
        let frac = (ratio & 4095) as i64;
        let a = if idx >= 1024 {
            ATAN_UNIT[1024] as i64
        } else {
            let (lo, hi) = (ATAN_UNIT[idx] as i64, ATAN_UNIT[idx + 1] as i64);
            lo + (((hi - lo) * frac + 2048) >> 12)
        };
        // octant reduction
        let mut angle = if swapped { Fx::FRAC_PI_2.raw() - a } else { a };
        if xr < 0 {
            angle = Fx::PI.raw() - angle;
        }
        if yr < 0 {
            angle = -angle;
        }
        Fx::from_raw(angle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOL: f64 = 2.0 / 65536.0;

    fn fx(v: f64) -> Fx {
        Fx::from_raw((v * 65536.0).round() as i64)
    }

    #[test]
    fn sin_cos_match_f64() {
        let mut worst: f64 = 0.0;
        for i in -5000..=5000 {
            let a = i as f64 * 0.00731; // about -36..36 rad, many wraps
            let x = fx(a);
            let exact = x.to_f64();
            worst = worst.max((x.sin().to_f64() - exact.sin()).abs());
            worst = worst.max((x.cos().to_f64() - exact.cos()).abs());
        }
        assert!(worst <= TOL, "worst error {worst}");
    }

    #[test]
    fn atan2_matches_f64() {
        let mut worst: f64 = 0.0;
        for yi in -40..=40 {
            for xi in -40..=40 {
                let (y, x) = (fx(yi as f64 * 7.3), fx(xi as f64 * 5.1));
                let got = Fx::atan2(y, x).to_f64();
                let exact = y.to_f64().atan2(x.to_f64());
                let mut err = (got - exact).abs();
                if err > 6.0 {
                    err = (err - std::f64::consts::TAU).abs(); // -pi vs pi
                }
                worst = worst.max(err);
            }
        }
        assert!(worst <= TOL, "worst error {worst}");
        assert_eq!(Fx::atan2(Fx::ZERO, Fx::ZERO), Fx::ZERO);
    }

    #[test]
    fn exact_special_values() {
        assert_eq!(Fx::ZERO.sin(), Fx::ZERO);
        assert_eq!(Fx::ZERO.cos(), Fx::ONE);
        assert_eq!(Fx::FRAC_PI_2.sin(), Fx::ONE);
        assert_eq!(Fx::atan2(Fx::ONE, Fx::ZERO), Fx::FRAC_PI_2);
        assert_eq!(Fx::atan2(Fx::ZERO, -Fx::ONE), Fx::PI);
        assert_eq!(Fx::atan2(Fx::ONE, Fx::ONE).raw(), 51472); // pi/4
    }

    #[test]
    fn golden_values() {
        // Pin exact outputs so a refactor can't silently change replays.
        // Values cross-checked against an independent Python implementation.
        assert_eq!(Fx::from_int(1).sin().raw(), 55147);
        assert_eq!(Fx::from_int(1).cos().raw(), 35410);
        assert_eq!(Fx::from_int(-3).sin().raw(), -9248);
        assert_eq!(Fx::atan2(Fx::from_int(3), Fx::from_int(-4)).raw(), 163715);
    }
}
