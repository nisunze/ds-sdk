# Data Solutions plugin SDK

**Build and test preview.** Compile the example with Rust and run the SDK tests with Python 3 and Rust. A host application is only required for an installation trial. The `core/` directory here contains the developer interface, examples and tests. The host runtime and store live separately.

[Build your first plugin](DEVELOPERS.md) · [How the SDK is maintained](MAINTAINING.md) · [Plugin trust and release criteria](TRUST.md)

The SDK release identifier is `contract-v1.1.1`. These guides follow the running branch. Repository access and permission to install a plugin are separate decisions.

| Where | What |
| --- | --- |
| `core/door` | What a plugin is asked and what it answers (`ds-core-door`), what it declares and the checks of it (`ds-core-door-manifest`), the life of a kind (`ds-core-door-conformance`) |
| `core/door/conformance/src/note.rs` | This worked example of a kind includes its manifest and kernel. Run `core/door/conformance/tests/kind_tests.rs` to exercise its lifecycle against a simulated host. |
| `core/fixtures` | The `echo-part` example builds a WebAssembly plugin file. The `model-plugin` library tests fields from an earlier draft, now superseded by `kinds`. |
| `tools/frozen` | Compatibility tests read earlier calls, answers and manifests. The public set contains synthetic fixtures. |
| `core/docs` | The public plugin specification and its schemas. Start with the [developer guide](DEVELOPERS.md) |
| `commands` | Every command of the core with its arguments, answer and refusals, one file a namespace; `index.json` lists them. Written by the released `ds` (`commands/write.py`), never by hand |
| `shells/web/runtime.mjs` | Only the names a page offers a part, cut from the core by `tools/frame-offer.sh` |

The SDK preserves the host interface layout. The Rust crates offer [MIT](LICENSE) or [Apache 2.0](LICENSE-APACHE) licensing.

## Using it

Use the HTTPS URL of this SDK repository from GitHub’s **Code** menu. From your own plugin package, set `SDK_URL` to that URL and run

```sh
cargo add --git "${SDK_URL:?Set SDK_URL to the public ds-sdk HTTPS URL}" --tag contract-v1.1.1 ds-core-door
cargo add --dev --git "$SDK_URL" --tag contract-v1.1.1 ds-core-door-manifest ds-core-door-conformance
```

Keep the tag and your Cargo lockfile pinned. The crate name is `ds-core-door`. The SDK version and the host version advance independently.

| SDK release | Origin of the interface | Command snapshot |
| --- | --- | --- |
| `contract-v1.1.1` | Interface from host 1.4.547 with updated guides and example checks | 293 commands from build `2026.12.25.002234` (host 1.4.546) |

The Echo build declares a minimum host version of 1.4.540. Version compatibility alone does not authorize installation.

## Tests

`./tests.sh`. With the released `ds` on the machine, `commands/write.py --check` says whether the commands are still as written.

## Building against the public contract

Use the released interface, manifest checks, conformance tests, one headless sample plugin, one worked kind and the command catalog. The kit still needs an installable sample kind, a screen example and a public packager for screens, skills and tutorials.

### Compatibility

Within a major SDK version the compatibility goal is to keep previous plugins working unchanged. The frozen tests check older data formats. They do not yet cover the `kinds` declaration. See the Note conformance test for that case. They do not run a compiled plugin on each host. Additions must preserve existing meanings. A plugin requiring a capability that an older host cannot enforce should receive `needs_newer_core`.

### Ask or report

Report SDK documentation or example issues through **Issues** on the public SDK repository. Include only public, synthetic data. With a host account, sign in and use `ds feedback submit --kind idea --title "…" --detail "…"` or use `--kind bug` for a fault. Include the kit tag, host version, minimal example and expected and actual behavior. Omit customer data. Track the response with `ds feedback mine`.

Plugins own domain logic, data, metadata and the schemas defining that metadata. A shared API should reduce Core code. Show the same operation in two domains using different declarations. Identify the special cases removed and measure the net reduction, including schema handling.

### Acceptance test

In `core/fixtures/echo-part`, with Rust and its WebAssembly target installed, run

```sh
cargo test --locked
cargo build --locked --release --target wasm32-unknown-unknown
```

Run `node check-wasm.mjs` from the same directory to call the compiled module offline. This checks the embedded manifest, successful reply and empty-input refusal. The preview ends at this module test. The SDK does not include a host download, test account or signing key. If your deployment provides a host and an isolated test device authorized for local installation, first ensure that no plugin named `echo` is installed. Then run

```sh
ds plugin install --from "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/ds_core_fixture_echo_part.wasm"
ds echo say --text hello
ds echo say --text ""
ds plugin remove --plugin echo --confirm
```

Expect `hello` offline and `empty_text` for empty input. Repeat with the same file on the next host. If an author needs Core source to answer a question, the contract is incomplete.

**Open issue.** Echo built offline without the host implementation. On empty offline devices, releases `2026.12.29.104517` and `2026.12.31.150909` refused installation with `right_missing` for `plugin.file` / `write`. The catalog lists authority as `none` without explaining the extra right for a local file. The host owns `right_missing` across commands. The run and removal checks remain unverified. The kit needs a documented route to an authorized test device.
