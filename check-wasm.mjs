// Compares the built page module with the native build, line by line.
// Usage: wn dump 366 > native.txt && node check-wasm.mjs native.txt
import { readFileSync } from "node:fs";
const module = await WebAssembly.instantiate(readFileSync(new URL("docs/withheld_nouns.wasm", import.meta.url)));
const wasm = module.instance.exports;
const ask = (text) => {
  const bytes = new TextEncoder().encode(text);
  const at = wasm.reserve(bytes.length); // may grow the memory, so call it before looking at it
  new Uint8Array(wasm.memory.buffer, at, bytes.length).set(bytes);
  const size = wasm.call();
  return new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, wasm.answer(), size));
};
const native = readFileSync(process.argv[2], "utf8").trim().split(/\r?\n/);
let different = 0;
const start = performance.now();
native.forEach((line, i) => { if (ask(`daily ${20812 + i}`) !== line) different += 1; });
const each = ((performance.now() - start) / native.length).toFixed(1);
console.log(`${native.length} days, ${different} different, ${each} ms per day in WebAssembly`);
process.exitCode = different || native.length < 366 ? 1 : 0;
