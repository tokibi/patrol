#!/bin/sh
# コミット済みの TS の型が、コアの Rust の型から生成し直したものと一致するかを検証する。
# git の状態には頼らず、一時ディレクトリに生成して内容を比較する。
set -eu
cd "$(dirname "$0")/.."
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
scripts/bindings.sh "$tmp"
if ! diff -r "$tmp" src/ui/shared/core/generated; then
  echo "TS の型が古い。pnpm bindings を実行してコミットする" >&2
  exit 1
fi
