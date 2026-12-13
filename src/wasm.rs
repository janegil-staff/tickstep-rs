// src/wasm.rs
//! JavaScript bindings (enable with `--features wasm`).
//!
//! Fixed-point values cross the boundary as their raw `i64`, which
//! wasm-bindgen maps to `BigInt`. Keep simulation values as raw numbers in
//! JS and only call `fxToNumber` when rendering.
use wasm_bindgen::prelude::*;

use crate::{Fx, FxVec2, HashCheck, Lockstep, LockstepError, Rng, StateHasher, TickInputs};

#[wasm_bindgen(js_name = fxFromInt)]
pub fn fx_from_int(n: i32) -> i64 {
    Fx::from_int(n).raw()
}

#[wasm_bindgen(js_name = fxFromRatio)]
pub fn fx_from_ratio(num: i32, den: i32) -> Result<i64, JsError> {
    if den == 0 {
        return Err(JsError::new("fxFromRatio: zero denominator"));
    }
    Ok(Fx::from_ratio(num, den).raw())
}

#[wasm_bindgen(js_name = fxMul)]
pub fn fx_mul(a: i64, b: i64) -> i64 {
    (Fx::from_raw(a) * Fx::from_raw(b)).raw()
}

#[wasm_bindgen(js_name = fxDiv)]
pub fn fx_div(a: i64, b: i64) -> Result<i64, JsError> {
    Fx::from_raw(a)
        .checked_div(Fx::from_raw(b))
        .map(Fx::raw)
        .ok_or_else(|| JsError::new("fxDiv: division by zero or overflow"))
}

#[wasm_bindgen(js_name = fxSqrt)]
pub fn fx_sqrt(a: i64) -> i64 {
    Fx::from_raw(a).sqrt().raw()
}

// ---------- trigonometry ----------

#[wasm_bindgen(js_name = fxPi)]
pub fn fx_pi() -> i64 {
    Fx::PI.raw()
}

#[wasm_bindgen(js_name = fxHalfPi)]
pub fn fx_half_pi() -> i64 {
    Fx::FRAC_PI_2.raw()
}

#[wasm_bindgen(js_name = fxTau)]
pub fn fx_tau() -> i64 {
    Fx::TAU.raw()
}

#[wasm_bindgen(js_name = fxSin)]
pub fn fx_sin(angle: i64) -> i64 {
    Fx::from_raw(angle).sin().raw()
}

#[wasm_bindgen(js_name = fxCos)]
pub fn fx_cos(angle: i64) -> i64 {
    Fx::from_raw(angle).cos().raw()
}

/// atan2(y, x) in radians, in [-pi, pi].
#[wasm_bindgen(js_name = fxAtan2)]
pub fn fx_atan2(y: i64, x: i64) -> i64 {
    Fx::atan2(Fx::from_raw(y), Fx::from_raw(x)).raw()
}

// ---------- vectors (raw x, y pairs; results as BigInt64Array) ----------

fn v(x: i64, y: i64) -> FxVec2 {
    FxVec2::new(Fx::from_raw(x), Fx::from_raw(y))
}

fn out(p: FxVec2) -> Vec<i64> {
    vec![p.x.raw(), p.y.raw()]
}

#[wasm_bindgen(js_name = vecLength)]
pub fn vec_length(x: i64, y: i64) -> i64 {
    v(x, y).length().raw()
}

#[wasm_bindgen(js_name = vecDist)]
pub fn vec_dist(ax: i64, ay: i64, bx: i64, by: i64) -> i64 {
    v(ax, ay).dist(v(bx, by)).raw()
}

/// Exact "is b within radius of a" test, no rounding.
#[wasm_bindgen(js_name = vecWithin)]
pub fn vec_within(ax: i64, ay: i64, bx: i64, by: i64, radius: i64) -> bool {
    v(ax, ay).within(v(bx, by), Fx::from_raw(radius))
}

/// [x, y] with length 1 (or [0, 0]).
#[wasm_bindgen(js_name = vecNormalize)]
pub fn vec_normalize(x: i64, y: i64) -> Vec<i64> {
    out(v(x, y).normalize())
}

#[wasm_bindgen(js_name = vecWithLength)]
pub fn vec_with_length(x: i64, y: i64, len: i64) -> Vec<i64> {
    out(v(x, y).with_length(Fx::from_raw(len)))
}

/// [x, y, arrived] where arrived is 1 or 0.
#[wasm_bindgen(js_name = vecMoveToward)]
pub fn vec_move_toward(px: i64, py: i64, tx: i64, ty: i64, max_step: i64) -> Vec<i64> {
    let (p, arrived) = v(px, py).move_toward(v(tx, ty), Fx::from_raw(max_step));
    vec![p.x.raw(), p.y.raw(), arrived as i64]
}

/// Move many points at once. `positions` and `targets` are interleaved
/// [x0, y0, x1, y1, ...]; `steps` has one max step per point. `positions`
/// is updated in place. Returns one byte per point: 1 if it arrived.
#[wasm_bindgen(js_name = vecMoveTowardMany)]
pub fn vec_move_toward_many(
    positions: &mut [i64],
    targets: &[i64],
    steps: &[i64],
) -> Result<Vec<u8>, JsError> {
    let n = steps.len();
    if positions.len() != n * 2 || targets.len() != n * 2 {
        return Err(JsError::new(
            "vecMoveTowardMany: positions and targets must be 2x steps.length",
        ));
    }
    let mut arrived = Vec::with_capacity(n);
    for i in 0..n {
        let (p, a) = v(positions[2 * i], positions[2 * i + 1]).move_toward(
            v(targets[2 * i], targets[2 * i + 1]),
            Fx::from_raw(steps[i]),
        );
        positions[2 * i] = p.x.raw();
        positions[2 * i + 1] = p.y.raw();
        arrived.push(a as u8);
    }
    Ok(arrived)
}

#[wasm_bindgen(js_name = vecRotate)]
pub fn vec_rotate(x: i64, y: i64, angle: i64) -> Vec<i64> {
    out(v(x, y).rotate(Fx::from_raw(angle)))
}

/// Unit vector [cos, sin] for an angle in radians.
#[wasm_bindgen(js_name = vecFromAngle)]
pub fn vec_from_angle(angle: i64) -> Vec<i64> {
    out(FxVec2::from_angle(Fx::from_raw(angle)))
}

#[wasm_bindgen(js_name = vecAngle)]
pub fn vec_angle(x: i64, y: i64) -> i64 {
    v(x, y).angle().raw()
}

/// For rendering only. Never feed this back into the simulation.
#[wasm_bindgen(js_name = fxToNumber)]
pub fn fx_to_number(a: i64) -> f64 {
    Fx::from_raw(a).to_f64()
}

#[wasm_bindgen(js_name = Rng)]
pub struct JsRng(Rng);

#[wasm_bindgen(js_class = Rng)]
impl JsRng {
    #[wasm_bindgen(constructor)]
    pub fn new(seed: u32) -> JsRng {
        JsRng(Rng::new(seed))
    }

    #[wasm_bindgen(js_name = nextU32)]
    pub fn next_u32(&mut self) -> u32 {
        self.0.next_u32()
    }

    pub fn below(&mut self, bound: u32) -> Result<u32, JsError> {
        if bound == 0 {
            return Err(JsError::new("Rng.below: bound must be > 0"));
        }
        Ok(self.0.below(bound))
    }

    #[wasm_bindgen(js_name = rangeInt)]
    pub fn range_int(&mut self, min: i32, max: i32) -> Result<i32, JsError> {
        if min > max {
            return Err(JsError::new("Rng.rangeInt: min > max"));
        }
        Ok(self.0.range_i32(min, max))
    }

    /// Raw fixed-point value in [0, 1).
    #[wasm_bindgen(js_name = nextFx)]
    pub fn next_fx(&mut self) -> i64 {
        self.0.next_fx().raw()
    }

    pub fn chance(&mut self, num: u32, den: u32) -> Result<bool, JsError> {
        if den == 0 {
            return Err(JsError::new("Rng.chance: den must be > 0"));
        }
        Ok(self.0.chance(num, den))
    }

    /// Four u32 words, for snapshots and rollback.
    pub fn state(&self) -> Vec<u32> {
        self.0.state().to_vec()
    }

    #[wasm_bindgen(js_name = fromState)]
    pub fn from_state(state: &[u32]) -> Result<JsRng, JsError> {
        let s: [u32; 4] = state
            .try_into()
            .map_err(|_| JsError::new("Rng.fromState: expected 4 words"))?;
        Ok(JsRng(Rng::from_state(s)))
    }
}

#[wasm_bindgen(js_name = StateHasher)]
pub struct JsStateHasher(StateHasher);

#[wasm_bindgen(js_class = StateHasher)]
impl JsStateHasher {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> JsStateHasher {
        JsStateHasher(StateHasher::new())
    }

    #[wasm_bindgen(js_name = writeU32)]
    pub fn write_u32(&mut self, v: u32) {
        self.0.write_u32(v);
    }

    #[wasm_bindgen(js_name = writeI32)]
    pub fn write_i32(&mut self, v: i32) {
        self.0.write_i32(v);
    }

    #[wasm_bindgen(js_name = writeFx)]
    pub fn write_fx(&mut self, raw: i64) {
        self.0.write_i64(raw);
    }

    #[wasm_bindgen(js_name = writeBool)]
    pub fn write_bool(&mut self, v: bool) {
        self.0.write_bool(v);
    }

    #[wasm_bindgen(js_name = writeBytes)]
    pub fn write_bytes(&mut self, bytes: &[u8]) {
        self.0.write_bytes(bytes);
    }

    /// 64-bit hash as a BigInt.
    pub fn finish(&self) -> u64 {
        self.0.finish()
    }

    /// 16-character hex string, handy for sending over the network.
    #[wasm_bindgen(js_name = finishHex)]
    pub fn finish_hex(&self) -> String {
        format!("{:016x}", self.0.finish())
    }
}

/// One tick of inputs, returned by `Lockstep.advance()`.
#[wasm_bindgen(js_name = TickInputs)]
pub struct JsTickInputs(TickInputs<u8>);

#[wasm_bindgen(js_class = TickInputs)]
impl JsTickInputs {
    #[wasm_bindgen(getter)]
    pub fn tick(&self) -> u32 {
        self.0.tick
    }

    #[wasm_bindgen(getter, js_name = playerCount)]
    pub fn player_count(&self) -> u8 {
        self.0.commands.len() as u8
    }

    /// Raw command bytes for one player (empty if they sent nothing).
    pub fn commands(&self, player: u8) -> Vec<u8> {
        self.0
            .commands
            .get(player as usize)
            .cloned()
            .unwrap_or_default()
    }
}

/// Lockstep scheduler for JS. Commands are opaque bytes: encode them
/// however you like (JSON via TextEncoder, a binary format, etc).
#[wasm_bindgen(js_name = Lockstep)]
pub struct JsLockstep(Lockstep<u8>);

fn js_err(e: LockstepError) -> JsError {
    JsError::new(&e.to_string())
}

#[wasm_bindgen(js_class = Lockstep)]
impl JsLockstep {
    #[wasm_bindgen(constructor)]
    pub fn new(player_count: u8, input_delay: u32) -> Result<JsLockstep, JsError> {
        if player_count == 0 {
            return Err(JsError::new("Lockstep: playerCount must be > 0"));
        }
        Ok(JsLockstep(Lockstep::new(player_count, input_delay)))
    }

    #[wasm_bindgen(getter, js_name = currentTick)]
    pub fn current_tick(&self) -> u32 {
        self.0.current_tick()
    }

    #[wasm_bindgen(getter, js_name = firstDesync)]
    pub fn first_desync(&self) -> Option<u32> {
        self.0.first_desync()
    }

    #[wasm_bindgen(js_name = nextInputTick)]
    pub fn next_input_tick(&self, player: u8) -> Result<u32, JsError> {
        self.0.next_input_tick(player).map_err(js_err)
    }

    #[wasm_bindgen(js_name = needsInput)]
    pub fn needs_input(&self, player: u8) -> Result<bool, JsError> {
        self.0.needs_input(player).map_err(js_err)
    }

    pub fn submit(&mut self, player: u8, tick: u32, commands: &[u8]) -> Result<(), JsError> {
        self.0
            .submit(player, tick, commands.to_vec())
            .map_err(js_err)
    }

    #[wasm_bindgen(js_name = missingPlayers)]
    pub fn missing_players(&self) -> Vec<u8> {
        self.0.missing_players()
    }

    #[wasm_bindgen(js_name = canAdvance)]
    pub fn can_advance(&self) -> bool {
        self.0.can_advance()
    }

    /// Next ready tick, or `undefined` if still waiting for input.
    pub fn advance(&mut self) -> Option<JsTickInputs> {
        self.0.advance().map(JsTickInputs)
    }

    /// Returns "pending", "in-sync" or "desync".
    #[wasm_bindgen(js_name = recordHash)]
    pub fn record_hash(&mut self, player: u8, tick: u32, hash: u64) -> Result<String, JsError> {
        Ok(
            match self.0.record_hash(player, tick, hash).map_err(js_err)? {
                HashCheck::Pending => "pending",
                HashCheck::InSync { .. } => "in-sync",
                HashCheck::Desync { .. } => "desync",
            }
            .to_string(),
        )
    }
}

// The binding functions that don't create a JsError can run natively, so
// check them against the same values npm/smoke.mjs expects from the WASM build.
#[cfg(test)]
mod tests {
    use super::*;

    const O: i64 = 1 << 16;

    #[test]
    fn trig_bindings() {
        assert_eq!(fx_sin(O), 55147);
        assert_eq!(fx_cos(O), 35410);
        assert_eq!(fx_atan2(3 * O, -4 * O), 163715);
        assert_eq!(fx_sin(fx_half_pi()), O);
        assert_eq!(fx_pi(), 205887);
    }

    #[test]
    fn vector_bindings_match_smoke_test() {
        assert_eq!(vec_length(3 * O, 4 * O), 5 * O);
        assert!(vec_within(0, 0, 3 * O, 4 * O, 5 * O));
        assert!(!vec_within(0, 0, 3 * O, 4 * O, 5 * O - 1));
        assert_eq!(vec_normalize(0, -7 * O), vec![0, -O]);
        let step = fx_from_ratio_native(8, 5);
        assert_eq!(
            vec_move_toward(O, 2 * O, 400 * O, -37 * O, step),
            vec![169895, 120871, 0]
        );
    }

    #[test]
    fn batch_move_updates_in_place() {
        let mut pos = [O, 2 * O, 0, 0];
        let targets = [400 * O, -37 * O, O, 0];
        let steps = [fx_from_ratio_native(8, 5), 2 * O];
        let arrived = vec_move_toward_many(&mut pos, &targets, &steps).unwrap();
        assert_eq!(pos, [169895, 120871, O, 0]);
        assert_eq!(arrived, vec![0, 1]);
    }

    fn fx_from_ratio_native(n: i32, d: i32) -> i64 {
        Fx::from_ratio(n, d).raw()
    }
}
