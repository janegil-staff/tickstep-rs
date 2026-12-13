# tickstep

Deterministic simulation core for lockstep multiplayer games, in Rust with optional WASM bindings for JavaScript.

In lockstep networking every client runs the same simulation from the same inputs, so every client must reach **bit-identical** state. Floats can't promise that across browsers, CPUs and compilers. `tickstep` gives you the integer-only pieces you need:

| Piece | What it does |
|---|---|
| `Fx` | 48.16 fixed-point number (`i64`) with `+ - * /`, `sqrt`, `lerp`, `clamp`, `floor` |
| `Rng` | Seeded xoshiro128** RNG; unbiased `below`, `range_i32`, `chance`, `next_fx`; snapshot/restore state |
| `StateHasher` | FNV-1a 64 hasher for per-tick desync checks |
| `Lockstep` | Input buffer + tick scheduler: input delay, waits for all players, out-of-order arrival, per-tick hash comparison and first-desync tracking |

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

Lockstep in JS takes commands as bytes, so encode them however you like:

```js
import { Lockstep } from "./pkg/tickstep.js";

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

## License

MIT
