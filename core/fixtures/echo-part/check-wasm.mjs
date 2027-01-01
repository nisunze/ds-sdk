// Verify the locally built Echo example with only the public SDK and Node.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const fixture = fileURLToPath(new URL(".", import.meta.url));
const target = process.env.CARGO_TARGET_DIR || join(fixture, "target");
const wasm = join(target, "wasm32-unknown-unknown", "release", "ds_core_fixture_echo_part.wasm");
const module = new WebAssembly.Module(readFileSync(wasm));
const sections = WebAssembly.Module.customSections(module, "ds.manifest");
assert.equal(sections.length, 1);
assert.deepEqual(JSON.parse(new TextDecoder().decode(sections[0])),
  { ...JSON.parse(readFileSync(join(fixture, "manifest.json"), "utf8")), needs: { core: "1.4.540" } });
assert.deepEqual(WebAssembly.Module.imports(module), []);
const { memory, ds_part_alloc, ds_part_free, ds_part_call } = new WebAssembly.Instance(module).exports;

function call(text) {
  const bytes = new TextEncoder().encode(JSON.stringify({ command: "echo.say", args: { text } }));
  const input = ds_part_alloc(bytes.length) >>> 0;
  try {
    new Uint8Array(memory.buffer, input, bytes.length).set(bytes);
    const result = ds_part_call(input, bytes.length);
    const output = Number(BigInt.asUintN(32, result >> 32n));
    const length = Number(BigInt.asUintN(32, result));
    try {
      return JSON.parse(new TextDecoder().decode(new Uint8Array(memory.buffer, output, length)));
    } finally {
      ds_part_free(output, length);
    }
  } finally {
    ds_part_free(input, bytes.length);
  }
}

assert.deepEqual(call("hello"), { data: { text: "hello" } });
assert.equal(call("").refusal.code, "empty_text");
console.log("Echo WebAssembly passed: manifest, no imports, hello, empty_text");
