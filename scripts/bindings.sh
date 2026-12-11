#!/bin/sh
# Generates the TS types from the core's Rust types. The output location is the first argument (src/ui/shared/core/generated if omitted).
# It empties the output location before generating, so that no file of a deleted type remains.
set -eu
cd "$(dirname "$0")/.."
out="${1:-src/ui/shared/core/generated}"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
rm -f "$out"/*.ts
TS_RS_EXPORT_DIR="$out" cargo test -p patrol-core --quiet export_bindings >/dev/null
