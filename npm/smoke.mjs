// npm/smoke.mjs
// Checks that the WASM build gives exactly the same results as the Rust
// golden tests. Run after scripts/build-npm.sh:  node npm/smoke.mjs
import { createRequire } from "node:module";
import assert from "node:assert/strict";

const require = createRequire(import.meta.url);
const t = require("../pkg-node/tickstep.js");

// fixed-point golden values (same as src/fixed.rs)
assert.equal(t.fxFromRatio(1, 3), 21845n);
assert.equal(t.fxMul(t.fxFromRatio(1, 3), t.fxFromInt(3)), 65535n);
assert.equal(t.fxSqrt(t.fxFromInt(2)), 92681n);
assert.equal(t.fxToNumber(t.fxFromRatio(3, 4)), 0.75);
assert.throws(() => t.fxFromRatio(1, 0));
assert.throws(() => t.fxDiv(t.fxFromInt(1), 0n));

// RNG golden sequence (same as src/rng.rs)
const r = new t.Rng(1);
assert.deepEqual(
  [r.nextU32(), r.nextU32(), r.nextU32(), r.nextU32()],
  [2442144158, 3238099751, 3819917871, 2104621829],
);
const copy = t.Rng.fromState(r.state());
assert.equal(copy.nextU32(), r.nextU32());
assert.throws(() => r.below(0));

// FNV-1a reference vectors
const h = new t.StateHasher();
assert.equal(h.finish(), 0xcbf29ce484222325n);
h.writeBytes(new TextEncoder().encode("a"));
assert.equal(h.finish(), 0xaf63dc4c8601ec8cn);
assert.equal(h.finishHex(), "af63dc4c8601ec8c");

// Lockstep flow
const ls = new t.Lockstep(2, 1);
assert.ok(ls.advance()); // prefilled tick 0
assert.equal(ls.advance(), undefined);
assert.deepEqual([...ls.missingPlayers()], [0, 1]);
assert.ok(ls.needsInput(0));
ls.submit(0, ls.nextInputTick(0), new Uint8Array([1, 2]));
ls.submit(1, 1, new Uint8Array([]));
const ti = ls.advance();
assert.equal(ti.tick, 1);
assert.equal(ti.playerCount, 2);
assert.deepEqual([...ti.commands(0)], [1, 2]);
assert.throws(() => ls.submit(0, 0, new Uint8Array()), /already executed/);
assert.equal(ls.recordHash(0, 1, 5n), "pending");
assert.equal(ls.recordHash(1, 1, 6n), "desync");
assert.equal(ls.firstDesync, 1);

// trigonometry golden values (same as src/trig.rs)
const O = t.fxFromInt(1);
assert.equal(t.fxSin(O), 55147n);
assert.equal(t.fxCos(O), 35410n);
assert.equal(t.fxSin(t.fxFromInt(-3)), -9248n);
assert.equal(t.fxAtan2(t.fxFromInt(3), t.fxFromInt(-4)), 163715n);
assert.equal(t.fxSin(t.fxHalfPi()), O);
assert.equal(t.fxPi(), 205887n);

// vectors (same as src/vec2.rs)
assert.equal(t.vecLength(t.fxFromInt(3), t.fxFromInt(4)), t.fxFromInt(5));
assert.ok(t.vecWithin(0n, 0n, t.fxFromInt(3), t.fxFromInt(4), t.fxFromInt(5)));
assert.ok(!t.vecWithin(0n, 0n, t.fxFromInt(3), t.fxFromInt(4), t.fxFromInt(5) - 1n));
assert.deepEqual([...t.vecNormalize(0n, t.fxFromInt(-7))], [0n, -O]);
const mv = t.vecMoveToward(t.fxFromInt(1), t.fxFromInt(2), t.fxFromInt(400), t.fxFromInt(-37), t.fxFromRatio(8, 5));
assert.deepEqual([...mv], [169895n, 120871n, 0n]);

// batch version gives the same answer and updates positions in place
const pos = new BigInt64Array([t.fxFromInt(1), t.fxFromInt(2), 0n, 0n]);
const tgt = new BigInt64Array([t.fxFromInt(400), t.fxFromInt(-37), t.fxFromInt(1), 0n]);
const arrived = t.vecMoveTowardMany(pos, tgt, new BigInt64Array([t.fxFromRatio(8, 5), t.fxFromInt(2)]));
assert.deepEqual([...pos], [169895n, 120871n, O, 0n]);
assert.deepEqual([...arrived], [0, 1]);
assert.throws(() => t.vecMoveTowardMany(pos, tgt, new BigInt64Array([1n])), /2x steps/);

console.log("tickstep-wasm smoke test: all checks passed");
