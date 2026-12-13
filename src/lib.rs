// src/lib.rs
//! # tickstep
//!
//! Deterministic simulation core for lockstep games.
//!
//! Every client that runs the same inputs from the same seed must end up in
//! exactly the same state. Floating point cannot promise that across
//! browsers, CPUs and compilers, so this crate gives you:
//!
//! - [`Fx`]: 48.16 fixed-point numbers built on `i64` (no floats anywhere),
//!   with deterministic `sin`, `cos` and `atan2`
//! - [`FxVec2`]: fixed-point 2D vectors (length, normalize, move_toward, rotate)
//! - [`Rng`]: a seeded, platform-independent random number generator
//! - [`StateHasher`]: an FNV-1a hasher for cheap desync checks
//! - [`Lockstep`]: input buffer and tick scheduler with input delay and
//!   per-tick desync detection
//!
//! Enable the `wasm` feature to get `wasm-bindgen` exports for JavaScript.
#![forbid(unsafe_code)]

mod fixed;
mod hash;
mod lockstep;
mod rng;
mod trig;
mod trig_tables;
mod vec2;

#[cfg(feature = "wasm")]
pub mod wasm;

pub use fixed::Fx;
pub use hash::StateHasher;
pub use lockstep::{HashCheck, Lockstep, LockstepError, PlayerId, Tick, TickInputs};
pub use rng::Rng;
pub use vec2::FxVec2;
