#!/usr/bin/env bash
# The fixture's two builds answer the same bytes (core kernel-bindings.md, "The proof"): it is built as a module and
# as a native program, and ds-parity runs four calls through both (an answer, two refusals, bytes that are not a
# call). Prints ds-parity's lines and exits as it does.
# usage: native_parity_tests.sh <ds-parity program>   (CARGO_TARGET_DIR is used when set)
set -euo pipefail
parity=$(realpath "${1:?the ds-parity program}")
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
target=${CARGO_TARGET_DIR:-$here/target}
calls=$(mktemp -d)
trap 'rm -rf "$calls"' EXIT
(cd "$here" && cargo build -q --release --target wasm32-unknown-unknown && cargo build -q --release --features native --bin echo-part-native)
printf '%s' '{"command":"echo.say","args":{"text":"hello"}}' > "$calls/1-answer.call"
printf '%s' '{"command":"echo.say","args":{"text":""}}' > "$calls/2-refused.call"
printf '%s' '{"command":"echo.nothing","args":{}}' > "$calls/3-unknown.call"
printf 'not a call' > "$calls/4-unreadable.call"
"$parity" "$target/wasm32-unknown-unknown/release/ds_core_fixture_echo_part.wasm" "$target/release/echo-part-native" "$calls"
