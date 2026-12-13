// demo/sim.js
// Pure simulation + fake network for the demo. No DOM here, so it can be
// tested in Node. `ts` is the tickstep-wasm module.

const UNITS_PER_PLAYER = 24;
const WORLD = 400; // world is WORLD x WORLD units

/** A tiny deterministic RTS-ish world: units steer to their player's rally point. */
export class World {
  constructor(ts, seed) {
    this.ts = ts;
    this.rng = new ts.Rng(seed);
    this.speed = ts.fxFromRatio(3, 2);
    this.rally = [
      { x: ts.fxFromInt(100), y: ts.fxFromInt(200) },
      { x: ts.fxFromInt(300), y: ts.fxFromInt(200) },
    ];
    this.units = [];
    for (let p = 0; p < 2; p++) {
      for (let i = 0; i < UNITS_PER_PLAYER; i++) {
        this.units.push({
          owner: p,
          x: ts.fxFromInt(this.rng.rangeInt(20, WORLD - 20)),
          y: ts.fxFromInt(this.rng.rangeInt(20, WORLD - 20)),
        });
      }
    }
  }

  /** commands[p] is an array like [{ rally: [x, y] }] */
  step(commands) {
    const ts = this.ts;
    commands.forEach((cmds, p) => {
      for (const c of cmds) {
        if (c.rally) {
          this.rally[p] = { x: ts.fxFromInt(c.rally[0] | 0), y: ts.fxFromInt(c.rally[1] | 0) };
        }
      }
    });
    const one = ts.fxFromInt(1);
    for (const u of this.units) {
      const target = this.rally[u.owner];
      // jitter from the shared seeded RNG: in [-1, 1)
      const jx = this.rng.nextFx() * 2n - one;
      const jy = this.rng.nextFx() * 2n - one;
      const dx = target.x - u.x + jx * 12n;
      const dy = target.y - u.y + jy * 12n;
      const dist = ts.fxSqrt(ts.fxMul(dx, dx) + ts.fxMul(dy, dy));
      if (dist > one) {
        const k = ts.fxDiv(this.speed, dist);
        u.x += ts.fxMul(dx, k);
        u.y += ts.fxMul(dy, k);
      }
    }
  }

  hash() {
    const h = new this.ts.StateHasher();
    for (const w of this.rng.state()) h.writeU32(w);
    for (const u of this.units) {
      h.writeFx(u.x);
      h.writeFx(u.y);
    }
    const out = h.finish();
    h.free?.();
    return out;
  }
}

const enc = new TextEncoder();
const dec = new TextDecoder();

/** One peer: its own Lockstep, World and inbox. */
export class Client {
  constructor(ts, me, seed, inputDelay) {
    this.ts = ts;
    this.me = me;
    this.ls = new ts.Lockstep(2, inputDelay);
    this.world = new World(ts, seed);
    this.inbox = []; // { at, msg }, kept in arrival order
    this.pending = []; // local commands waiting for the next input slot
    this.stalled = 0;
    this.lastHash = 0n;
    this.desyncTick = undefined;
  }

  queueCommand(cmd) {
    this.pending.push(cmd);
  }

  /** Runs one network frame. Returns messages to send to the other peer. */
  frame(now) {
    const out = [];
    while (this.inbox.length && this.inbox[0].at <= now) {
      const { msg } = this.inbox.shift();
      if (msg.type === "input") {
        this.ls.submit(msg.player, msg.tick, enc.encode(JSON.stringify(msg.cmds)));
      } else {
        this.checkHash(msg.player, msg.tick, BigInt(msg.hash));
      }
    }

    if (this.ls.needsInput(this.me)) {
      const tick = this.ls.nextInputTick(this.me);
      const cmds = this.pending.splice(0);
      this.ls.submit(this.me, tick, enc.encode(JSON.stringify(cmds)));
      out.push({ type: "input", player: this.me, tick, cmds });
    }

    // Fixed tick rate: one tick per frame. After a stall, catch up by
    // running one extra tick per frame until we're back on schedule.
    if (!this.ls.canAdvance()) this.stalled++;
    const behind = now - this.ls.currentTick > 0;
    const budget = behind ? 2 : 1;
    let t;
    for (let i = 0; i < budget && (t = this.ls.advance()); i++) {
      const commands = [];
      for (let p = 0; p < t.playerCount; p++) {
        commands.push(JSON.parse(dec.decode(t.commands(p)) || "[]"));
      }
      const tick = t.tick;
      t.free?.();
      this.world.step(commands);
      this.lastHash = this.world.hash();
      this.checkHash(this.me, tick, this.lastHash);
      out.push({ type: "hash", player: this.me, tick, hash: this.lastHash.toString() });
    }
    return out;
  }

  checkHash(player, tick, hash) {
    if (this.ls.recordHash(player, tick, hash) === "desync" && this.desyncTick === undefined) {
      this.desyncTick = tick;
    }
  }

  get tick() {
    return this.ls.currentTick;
  }

  get waitingFor() {
    return this.ls.canAdvance() ? [] : [...this.ls.missingPlayers()];
  }
}

/** Two clients joined by a fake network with configurable latency (in frames). */
export class Network {
  constructor(ts, { seed = 2026, inputDelay = 4, latency = 1, jitter = 2 } = {}) {
    this.clients = [new Client(ts, 0, seed, inputDelay), new Client(ts, 1, seed, inputDelay)];
    this.latency = latency;
    this.jitter = jitter;
    this.now = 0;
  }

  frame() {
    const outs = this.clients.map((c) => c.frame(this.now));
    outs.forEach((msgs, from) => {
      const inbox = this.clients[1 - from].inbox;
      for (const msg of msgs) {
        let at = this.now + 1 + this.latency + Math.floor(Math.random() * (this.jitter + 1));
        // keep per-link order, like TCP/WebSocket
        if (inbox.length) at = Math.max(at, inbox[inbox.length - 1].at);
        inbox.push({ at, msg });
      }
    });
    this.now++;
  }

  /** Nudge one unit on one client by a single raw fixed-point step. */
  injectDesync(clientIndex = 1) {
    this.clients[clientIndex].world.units[0].x += 1n;
  }
}

export { WORLD };
