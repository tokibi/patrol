#!/bin/sh
# Verifies that the committed TS types match the ones generated again from the core's Rust types.
# It does not depend on the git state: it generates into a temporary directory and compares the content.
set -eu
cd "$(dirname "$0")/.."
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
scripts/bindings.sh "$tmp"
if ! diff -r "$tmp" src/ui/shared/core/generated; then
  echo "TS の型が古い。pnpm bindings を実行してコミットする" >&2
  exit 1
fi
