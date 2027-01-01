# Build your first plugin

With read access to this repository, you can compile and test the example without the host source, an account in a customer project or a signing key. Start with **Echo**, a single command that returns the text it receives.

## Follow one call

| What to inspect | What it tells you |
| --- | --- |
| [Echo manifest](core/fixtures/echo-part/manifest.json) | The plugin owns the `echo` namespace. The command `echo.say` requires a string named `text` and declares a read operation. |
| [Echo handler](core/fixtures/echo-part/src/lib.rs) | The host supplies a call. The handler returns data or a named refusal. The module embeds its manifest. |
| [Fixture tests](core/fixtures/echo-part/tests/) | Run the example against the SDK before using a host. |
| [Command catalog](commands/index.json) | Look up host operations, arguments and documented refusals. Check the installed host's catalog for the version you target. |

For `echo.say`, input `{"text":"hello"}` produces the data `{"text":"hello"}`. An empty string produces `empty_text`. Both outcomes are part of the interface.

## Build and check

Use Rust 1.95 or a compatible later toolchain. With rustup, install the target using `rustup target add wasm32-unknown-unknown`. From the SDK root, run

```sh
cd core/fixtures/echo-part
cargo test --locked
cargo build --locked --release --target wasm32-unknown-unknown
```

The output is `wasm32-unknown-unknown/release/ds_core_fixture_echo_part.wasm` below the Cargo target directory. Add `--offline` when the locked dependencies are already available. For a separate plugin, use the [versioned dependency](README.md#using-it) instead of relying on the fixture's relative path. Choose your own plugin ID and namespace. Use the [fixture’s Cargo configuration](core/fixtures/echo-part/Cargo.toml) for the `cdylib` and `rlib` outputs. The optional native executable is separate from the WebAssembly example.

With Node.js, run `node check-wasm.mjs` from the fixture directory to exercise **your locally built Echo** without installing anything. The [test](core/fixtures/echo-part/check-wasm.mjs) reads the embedded manifest, checks the minimum host version and calls the WebAssembly module with no imports. It is specific to Echo. Do not use it to run files from other publishers. Native parity tests require a separate host tool that is outside this kit.

Use the [host trial](README.md#acceptance-test) on an authorized, isolated test device. A refusal of `right_missing` at installation means the host has withheld a right. Stop and ask the administrator of the test environment about that specific right. If the refusal persists, report the operation, host build, kit tag and refusal. Do not request a customer credential or a company signing key.

## Model an object

The [Note example](core/door/conformance/src/note.rs) declares one text model and computes a word count. Its [tests](core/door/conformance/tests/kind_tests.rs) exercise a simulated host. It is a library example. Echo builds a plugin file for the host. The [specification](core/docs/public-plugin-specification.md) also describes an earlier model fixture. Follow Note for a model. For a model and a derived artifact declared together, see the [paired declarations](core/door/manifest/tests/kinds_tests.rs).

A plugin supplies its own data, metadata, validation and domain calculations. For example, two engineering plugins can both declare a model with revision history while defining different units, properties and validation rules. Each uses the same host save operation. Request a shared behavior through [feedback](README.md#ask-or-report) if the contract cannot express it. Include small synthetic inputs, the expected result and the actual response.

The [schemas](core/docs/schemas/plugin-contract/v1/) document part of the format. The manifest schema does not check `kinds`. Use the [manifest checker](core/door/manifest/) and the conformance tests as well. This kit does not yet provide a standalone screen packager or an end-to-end third-party installation path. Read the [trust criteria](TRUST.md) before distributing a plugin.
