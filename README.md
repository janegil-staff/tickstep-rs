# tickstep

Deterministic simulation core for lockstep multiplayer games, in Rust with optional WASM bindings for JavaScript.

In lockstep networking every client runs the same simulation from the same inputs, so every client must reach **bit-identical** state. Floats can't promise that across browsers, CPUs and compilers. `tickstep` gives you the integer-only pieces you need:

| Piece | What it does |
|---|---|
| `Fx` | 48.16 fixed-point number (`i64`) with `+ - * /`, `sqrt`, `lerp`, `clamp`, `floor` |
| `Rng` | Seeded xoshiro128** RNG; unbiased `below`, `range_i32`, `chance`, `next_fx`; snapshot/restore state |
| `StateHasher` | FNV-1a 64 hasher for per-tick desync checks |

Golden-value tests pin the RNG sequence and fixed-point results, so saved replays keep working across versions.

## Rust

```toml
[dependencies]
tickstep = "0.1"
```

```rust
use tickstep::{Fx, Rng, StateHasher};

let mut rng = Rng::new(2026);
let mut x = Fx::from_int(10);
x += Fx::from_ratio(3, 10) * Fx::from_int(rng.range_i32(1, 6));

let hash = StateHasher::new().write_fx(x).finish();
```

Run the two-client demo:

```bash
cargo run --example determinism
```

## JavaScript (WASM)

```bash
wasm-pack build --release --target web --features wasm
```

```js
import init, { Rng, StateHasher, fxFromInt, fxMul, fxToNumber } from "./pkg/tickstep.js";

await init();
const rng = new Rng(2026);
const x = fxMul(fxFromInt(3), rng.nextFx()); // BigInt raw value
const h = new StateHasher();
h.writeFx(x);
console.log(fxToNumber(x), h.finishHex());
```

Fixed-point values cross into JS as raw `BigInt`. Keep them raw in your sim; call `fxToNumber` only for rendering.

## License

MIT
