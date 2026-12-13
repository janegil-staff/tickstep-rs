# Changelog

## 0.3.1

- Docs: README links to the live example game ([qup-rts.vercel.app](https://qup-rts.vercel.app)), with a GIF and crates.io/npm/docs.rs badges. No code changes.

## 0.3.0

- `Fx::sin`, `Fx::cos`, `Fx::sin_cos`, `Fx::atan2` using lookup tables (within 2/65536 of f64, bit-identical everywhere), plus `Fx::PI`, `Fx::FRAC_PI_2`, `Fx::TAU`
- `FxVec2`: fixed-point 2D vector with exact 128-bit lengths: `length`, `length_sq`, `dist`, `dist_sq`, `within`, `normalize`, `with_length`, `move_toward`, `rotate`, `from_angle`, `angle`, `dot`, `cross`, `clamp`, `lerp`, operators
- WASM: `fxSin/fxCos/fxAtan2/fxPi/fxHalfPi/fxTau`, `vec*` functions, and `vecMoveTowardMany` for batch movement
- Golden tests cross-checked against an independent Python implementation

## 0.2.0

- npm package `tickstep-wasm` (wasm-pack), smoke test, browser demo, CI wasm job, tag-based release workflow

## 0.1.0

- `Fx` fixed-point numbers, `Rng` (xoshiro128**), `StateHasher` (FNV-1a 64), `Lockstep` scheduler, WASM bindings
