# tickstep-wasm

Deterministic lockstep core for multiplayer games, written in Rust and compiled to WebAssembly.

Every client runs the same inputs through the same simulation and must reach **bit-identical** state. JS numbers are floats, and floats can drift across browsers and CPUs. `tickstep-wasm` gives you integer-only building blocks:

- **Fixed-point math**: `fxFromInt`, `fxFromRatio`, `fxMul`, `fxDiv`, `fxSqrt`, `fxToNumber` (values are `BigInt`)
- **Trig**: `fxSin`, `fxCos`, `fxAtan2`, `fxPi`, `fxHalfPi`, `fxTau`, identical on every platform
- **2D vectors**: `vecLength`, `vecDist`, `vecWithin`, `vecNormalize`, `vecWithLength`, `vecMoveToward`, `vecMoveTowardMany` (batch, in place), `vecRotate`, `vecFromAngle`, `vecAngle`
- **`Rng`**: seeded xoshiro128** with `nextU32`, `below`, `rangeInt`, `chance`, `nextFx`, `state()` / `Rng.fromState()`
- **`StateHasher`**: FNV-1a 64 for per-tick desync checks
- **`Lockstep`**: input buffer + tick scheduler with input delay and hash comparison

```bash
npm install tickstep-wasm
```

```js
import init, { Lockstep, Rng, StateHasher, fxFromInt, fxMul, fxToNumber } from "tickstep-wasm";

await init(); // loads the .wasm once

const ls = new Lockstep(2, 3); // 2 players, 3 ticks input delay
const rng = new Rng(2026);
const enc = new TextEncoder();
const dec = new TextDecoder();

function frame() {
  if (ls.needsInput(me)) {
    const tick = ls.nextInputTick(me);
    const bytes = enc.encode(JSON.stringify(myCommands));
    ls.submit(me, tick, bytes);
    socket.send(JSON.stringify({ tick, cmds: myCommands }));
  }

  let t;
  while ((t = ls.advance())) {
    for (let p = 0; p < t.playerCount; p++) {
      const cmds = JSON.parse(dec.decode(t.commands(p)) || "[]");
      // apply cmds for player p using fx* math and rng
    }
    const h = new StateHasher();
    // h.writeFx(unit.x); h.writeI32(unit.hp); ...
    const hash = h.finish();
    socket.send(JSON.stringify({ hashTick: t.tick, hash: hash.toString() }));
    if (ls.recordHash(me, t.tick, hash) === "desync") console.error("desync at", t.tick);
  }

  if (!ls.canAdvance()) showWaiting(ls.missingPlayers());
  requestAnimationFrame(frame);
}

// from the network:
// ls.submit(peer, msg.tick, enc.encode(JSON.stringify(msg.cmds)));
// ls.recordHash(peer, msg.hashTick, BigInt(msg.hash));
```

### Example

[![Qup RTS](https://raw.githubusercontent.com/janegil-staff/qup-rts/main/docs/battle.gif)](https://qup-rts.vercel.app)

[Qup RTS](https://github.com/janegil-staff/qup-rts) is a full 1v1 browser RTS built on `tickstep-wasm`: lockstep over WebSockets, a bot that plays through its own lockstep session, and desync detection. **[Play it in your browser](https://qup-rts.vercel.app).**

### Rules for determinism

- Keep simulation numbers as raw `BigInt` fixed-point. `fxToNumber` is for rendering only.
- Plain `BigInt` `+` and `-` are safe. Use `fxMul`, `fxDiv` and `fxSqrt` for the rest.
- Use the shared seeded `Rng` for anything random in the simulation, never `Math.random()`.
- Iterate units in a stable order (arrays, not `Set`/`Map` insertion races).

Rust crate: [`tickstep`](https://crates.io/crates/tickstep) · Source: [github.com/janegil-staff/tickstep-rs](https://github.com/janegil-staff/tickstep-rs)

MIT
