#!/bin/sh
# コアの Rust の型から TS の型を生成する。出力先は第1引数(省略時は src/ui/shared/core/generated)。
# 削除した型のファイルが残らないよう、出力先を空にしてから生成する。
set -eu
cd "$(dirname "$0")/.."
out="${1:-src/ui/shared/core/generated}"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
rm -f "$out"/*.ts
TS_RS_EXPORT_DIR="$out" cargo test -p patrol-core --quiet export_bindings >/dev/null
