#!/usr/bin/env bash
# The modules a page offers a part (`ds-frame/...`), cut out of a core checkout's shells/web/runtime.mjs: the one thing of
# the screen that is contract, because a part imports these names. No screen code comes with it. The door's own test reads it.
# usage: tools/frame-offer.sh <core checkout> <commit>            writes shells/web/runtime.mjs
#        tools/frame-offer.sh <core checkout> <commit> --check    fails where the core offers something else
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd); file=$here/shells/web/runtime.mjs
[[ $# -ge 2 ]] || { echo "usage: tools/frame-offer.sh <core checkout> <commit> [--check]" >&2; exit 2; }
block=$(git -C "$1" show "$2:shells/web/runtime.mjs" | awk '/^export const FRAME = \{$/{on=1} on{print} on&&/^\};$/{exit}')
[[ -n $block ]] || { echo "no FRAME offer in shells/web/runtime.mjs at $2" >&2; exit 1; }
said() { printf '// Written by tools/frame-offer.sh from the core: never by hand.\n%s\n' "$block"; }
if [[ ${3:-} == --check ]]; then diff <(said) "$file"; else mkdir -p "${file%/*}"; said > "$file"; fi
