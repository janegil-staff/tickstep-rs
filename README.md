# tickstep

[![crates.io](https://img.shields.io/crates/v/tickstep.svg)](https://crates.io/crates/tickstep)
[![npm](https://img.shields.io/npm/v/tickstep-wasm.svg)](https://www.npmjs.com/package/tickstep-wasm)
[![docs.rs](https://img.shields.io/docsrs/tickstep)](https://docs.rs/tickstep)

**▶ [Play the example game](https://qup-rts.vercel.app)**: a 1v1 RTS running on tickstep in your browser.

Deterministic simulation core for lockstep multiplayer games, in Rust with optional WASM bindings for JavaScript.

In lockstep networking every client runs the same simulation from the same inputs, so every client must reach **bit-identical** state. Floats can't promise that across browsers, CPUs and compilers. `tickstep` gives you the integer-only pieces you need:

| Piece | What it does |
|---|---|
| `Fx` | 48.16 fixed-point number (`i64`) with `+ - * /`, `sqrt`, `lerp`, `clamp`, `floor`, and table-based `sin`, `cos`, `atan2` |
| `FxVec2` | fixed-point 2D vector: `length`, `dist`, `within`, `normalize`, `with_length`, `move_toward`, `rotate`, `angle`, `from_angle`, `dot`, `cross`, `clamp`, `lerp` |
| `Rng` | Seeded xoshiro128** RNG; unbiased `below`, `range_i32`, `chance`, `next_fx`; snapshot/restore state |
| `StateHasher` | FNV-1a 64 hasher for per-tick desync checks |
| `Lockstep` | Input buffer + tick scheduler: input delay, waits for all players, out-of-order arrival, per-tick hash comparison and first-desync tracking |

Golden-value tests pin the RNG sequence and fixed-point results, so saved replays keep working across versions.

## Example: Qup RTS

[![Qup RTS: knights and archers clashing](https://raw.githubusercontent.com/janegil-staff/qup-rts/main/docs/battle.gif)](https://qup-rts.vercel.app)

**[Play it now](https://qup-rts.vercel.app)** (vs bot, in your browser) · [source](https://github.com/janegil-staff/qup-rts)

[**Qup RTS**](https://github.com/janegil-staff/qup-rts) is a complete 1v1 browser real-time strategy game built on `tickstep-wasm`. It is the reference example for this crate:

- **Deterministic simulation:** castles, gold, knights and archers, with every position a raw fixed-point value and all randomness from `Rng`
- **Lockstep over WebSockets:** a Node relay server pairs players and forwards inputs; `Lockstep` runs 20 ticks/s with a 4-tick input delay
- **Desync detection:** `StateHasher` hashes the game every 10 ticks, and both clients compare hashes
- **Untrusted input:** every command from the network is validated the same way on both clients
- **Play vs bot:** the bot runs its own lockstep session in the same page, connected through an in-page network with simulated lag, so it needs no server
- **Tests:** full headless matches over real WebSockets and against the bot, checking both clients end with identical state

```bash
git clone https://github.com/janegil-staff/qup-rts && cd qup-rts
npm install && npm start    # open http://localhost:3000: vs bot, or online in two windows
```

## Rust

```toml
[dependencies]
tickstep = "0.3"
```

```rust
use tickstep::{Fx, Rng, StateHasher};

let mut rng = Rng::new(2026);
let mut x = Fx::from_int(10);
x += Fx::from_ratio(3, 10) * Fx::from_int(rng.range_i32(1, 6));

let hash = StateHasher::new().write_fx(x).finish();
```

### Lockstep loop

`Lockstep` doesn't do networking. You send inputs and hashes over your own transport (WebSocket, WebRTC, relay) and feed them in.

```rust
use tickstep::{HashCheck, Lockstep};

let me = 0;
let mut ls: Lockstep<MyCmd> = Lockstep::new(2, 3); // 2 players, 3 ticks input delay

// every frame:
if ls.needs_input(me)? {
    let tick = ls.next_input_tick(me)?;
    ls.submit(me, tick, local_commands.clone())?;
    send_to_peers(Input { tick, commands: local_commands });
}
// on message from peer: ls.submit(peer, tick, commands)?;

while let Some(inputs) = ls.advance() {
    world.step(&inputs.commands);          // commands[i] = player i
    let h = world.hash();
    send_to_peers(Hash { tick: inputs.tick, h });
    if let HashCheck::Desync { tick, .. } = ls.record_hash(me, inputs.tick, h)? {
        eprintln!("desync at tick {tick}");
    }
}
if !ls.can_advance() {
    show_waiting(ls.missing_players());
}
```

### Examples

```bash
cargo run --example determinism   # two sims, same seed, 1000 ticks, hashes match
cargo run --example two_clients   # two clients over a fake laggy network
```

## JavaScript (WASM)

Published on npm as [`tickstep-wasm`](https://www.npmjs.com/package/tickstep-wasm):

```bash
npm install tickstep-wasm
```

Or build it yourself (needs [wasm-pack](https://github.com/rustwasm/wasm-pack)):

```bash
bash scripts/build-npm.sh   # -> pkg/ (npm package) and pkg-node/
node npm/smoke.mjs          # checks WASM output == Rust golden values
```

Vector functions take raw `x, y` BigInts and return `BigInt64Array`s. `vecMoveTowardMany` moves a whole array of units in one call:

```js
import { vecMoveToward, vecMoveTowardMany, vecWithin, fxAtan2 } from "tickstep-wasm";

const [x, y, arrived] = vecMoveToward(ux, uy, tx, ty, speed);
// positions/targets interleaved [x0, y0, x1, y1, ...], updated in place
const done = vecMoveTowardMany(positions, targets, steps);
```

```js
import init, { Rng, StateHasher, fxFromInt, fxMul, fxToNumber } from "tickstep-wasm";

await init();
const rng = new Rng(2026);
const x = fxMul(fxFromInt(3), rng.nextFx()); // BigInt raw value
const h = new StateHasher();
h.writeFx(x);
console.log(fxToNumber(x), h.finishHex());
```

Lockstep in JS takes commands as bytes, so encode them however you like:

```js
import { Lockstep } from "tickstep-wasm";

const enc = new TextEncoder(), dec = new TextDecoder();
const ls = new Lockstep(2, 3);

if (ls.needsInput(me)) {
  const tick = ls.nextInputTick(me);
  const bytes = enc.encode(JSON.stringify(myCommands));
  ls.submit(me, tick, bytes);
  socket.send(/* tick + bytes */);
}

let t;
while ((t = ls.advance())) {
  for (let p = 0; p < t.playerCount; p++) {
    const cmds = JSON.parse(dec.decode(t.commands(p)) || "[]");
    // apply cmds for player p
  }
}
```

Fixed-point values cross into JS as raw `BigInt`. Keep them raw in your sim; call `fxToNumber` only for rendering.

## Live demo

`demo/` is a browser demo: two clients over a fake laggy network, with sliders for latency and input delay and a button that breaks one client to show desync detection.

```bash
bash scripts/build-npm.sh
npx serve .            # any static server from the repo root
# open http://localhost:3000/demo/
```

## Releasing

Push a tag matching the `Cargo.toml` version (e.g. `v0.3.0`). The Release workflow publishes the crate to crates.io and `tickstep-wasm` to npm. It needs the repo secrets `CARGO_REGISTRY_TOKEN` and `NPM_TOKEN`.

## License

MIT
