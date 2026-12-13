// src/wasm.rs
//! JavaScript bindings (enable with `--features wasm`).
//!
//! Fixed-point values cross the boundary as their raw `i64`, which
//! wasm-bindgen maps to `BigInt`. Keep simulation values as raw numbers in
//! JS and only call `fxToNumber` when rendering.
use wasm_bindgen::prelude::*;

use crate::{Fx, HashCheck, Lockstep, LockstepError, Rng, StateHasher, TickInputs};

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
