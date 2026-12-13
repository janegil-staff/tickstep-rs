// scripts/patch-package.mjs
// wasm-pack names the npm package after the crate. Rename it to
// `tickstep-wasm` (the plain `tickstep` npm name is the pure-JS package)
// and fill in npm metadata.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const dir = process.argv[2] ?? "pkg";
const file = join(dir, "package.json");
const pkg = JSON.parse(readFileSync(file, "utf8"));

Object.assign(pkg, {
  name: "tickstep-wasm",
  description:
    "Deterministic lockstep core compiled from Rust to WebAssembly: fixed-point math, seeded RNG, state hashing and a lockstep tick scheduler.",
  keywords: ["lockstep", "deterministic", "fixed-point", "multiplayer", "gamedev", "wasm", "rts"],
  author: "Jan Egil Staff Øvretveit",
  license: "MIT",
  homepage: "https://github.com/janegil-staff/tickstep-rs#readme",
  repository: { type: "git", url: "git+https://github.com/janegil-staff/tickstep-rs.git" },
  bugs: { url: "https://github.com/janegil-staff/tickstep-rs/issues" },
  sideEffects: ["./snippets/*"],
});

writeFileSync(file, JSON.stringify(pkg, null, 2) + "\n");
console.log(`patched ${file} -> ${pkg.name}@${pkg.version}`);
