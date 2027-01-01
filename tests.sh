#!/usr/bin/env bash
# Every test of the contract. It needs nothing beside this repository, Python 3 and the third-party crates.
set -euo pipefail
cd "$(dirname "$0")"
python3 -I tools/readme_tests.py
for at in core tools/frozen core/fixtures/echo-part core/fixtures/model-plugin; do
  [[ -f $at/Cargo.toml ]] || continue
  (cd "$at" && cargo test --locked --workspace "$@")
done
