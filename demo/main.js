// demo/main.js
import init, * as ts from "../pkg/tickstep.js";
import { Network, WORLD } from "./sim.js";

await init();

const $ = (id) => document.getElementById(id);
const canvases = [$("a"), $("b")];
const COLORS = ["#4f8cff", "#ff7a45"];
const FRAME_MS = 50; // 20 network frames per second

let net;
function reset() {
  net = new Network(ts, {
    seed: Number($("seed").value) || 2026,
    inputDelay: Number($("delay").value),
    latency: Number($("latency").value),
  });
}

// messages arrive after 1 + latency + jitter(0..2) frames
const latencyLabel = (v) => `${(v + 1) * FRAME_MS}–${(v + 3) * FRAME_MS} ms`;
$("latency").addEventListener("input", (e) => {
  $("latencyOut").textContent = latencyLabel(Number(e.target.value));
  if (net) net.latency = Number(e.target.value);
});
$("delay").addEventListener("change", reset);
$("reset").addEventListener("click", reset);
$("desync").addEventListener("click", () => net.injectDesync(1));
$("latencyOut").textContent = latencyLabel(Number($("latency").value));

canvases.forEach((cv, i) => {
  cv.addEventListener("click", (e) => {
    const r = cv.getBoundingClientRect();
    const x = Math.round(((e.clientX - r.left) / r.width) * WORLD);
    const y = Math.round(((e.clientY - r.top) / r.height) * WORLD);
    net.clients[i].queueCommand({ rally: [x, y] });
  });
});

// a lazy bot moves each player's rally point now and then
function bots() {
  for (const c of net.clients) {
    if (Math.random() < 0.01) {
      c.queueCommand({ rally: [40 + Math.random() * 320, 40 + Math.random() * 320] });
    }
  }
}

function draw() {
  net.clients.forEach((c, i) => {
    const cv = canvases[i];
    const g = cv.getContext("2d");
    const s = cv.width / WORLD;
    g.fillStyle = "#0f1115";
    g.fillRect(0, 0, cv.width, cv.height);
    for (const [p, r] of c.world.rally.entries()) {
      g.strokeStyle = COLORS[p];
      g.beginPath();
      g.arc(ts.fxToNumber(r.x) * s, ts.fxToNumber(r.y) * s, 10 * s, 0, Math.PI * 2);
      g.stroke();
    }
    for (const u of c.world.units) {
      g.fillStyle = COLORS[u.owner];
      g.fillRect(ts.fxToNumber(u.x) * s - 3, ts.fxToNumber(u.y) * s - 3, 6, 6);
    }
    const waiting = c.waitingFor;
    $(`tick${i}`).textContent = c.tick;
    $(`hash${i}`).textContent = c.lastHash.toString(16).padStart(16, "0");
    $(`stall${i}`).textContent = c.stalled;
    $(`wait${i}`).textContent = waiting.length ? `waiting for player ${waiting.join(", ")}` : "running";
    const status = $(`sync${i}`);
    if (c.desyncTick !== undefined) {
      status.textContent = `DESYNC at tick ${c.desyncTick}`;
      status.className = "bad";
    } else {
      status.textContent = "in sync";
      status.className = "good";
    }
  });
}

reset();
let acc = 0;
let last = performance.now();
function loop(now) {
  acc += now - last;
  last = now;
  while (acc >= FRAME_MS) {
    bots();
    net.frame();
    acc -= FRAME_MS;
  }
  draw();
  requestAnimationFrame(loop);
}
requestAnimationFrame(loop);
