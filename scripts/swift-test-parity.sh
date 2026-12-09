#!/bin/sh
# Swift版のテスト関数が、Rust版に移植されているか(または移植しない理由が記録されているか)を検証する。
# 使い方: scripts/swift-test-parity.sh ModelsTests ChannelsTests ...
#   引数は Core/Tests/CoreTests/ 内のファイル名(拡張子 .swift は省略できる)。
#
# 各Swiftの `func testFooBar` を snake_case(`foo_bar`)にして、次のどちらかがなければ報告し、非0で終了する。
#   - crates/core または src-tauri 以下に `fn foo_bar` がある(src-tauri は、実プロセスなどコアで起動できないものをシェル側で移したテスト)
#   - crates/core/tests/swift-parity-skips.txt に `SwiftFile.swift testFooBar — 理由` の行がある
set -eu
cd "$(dirname "$0")/.."

swift_dir="Core/Tests/CoreTests"
skips="crates/core/tests/swift-parity-skips.txt"

if [ "$#" -eq 0 ]; then
  echo "使い方: $0 <Swiftテストのファイル名>..." >&2
  exit 2
fi

# testFooBar -> foo_bar(連続する大文字は1語: testIsCIFailing -> is_ci_failing、複数形のIDs・UUIDsも1語)
to_snake() {
  printf '%s' "$1" |
    sed -E 's/^test//; s/IDs([A-Z]|$)/IDS\1/g; s/([a-z0-9])([A-Z])/\1_\2/g; s/([A-Z]+)([A-Z][a-z])/\1_\2/g' |
    tr '[:upper:]' '[:lower:]'
}

missing=0
total=0
for name in "$@"; do
  file="$swift_dir/${name%.swift}.swift"
  if [ ! -f "$file" ]; then
    echo "見つからない: $file" >&2
    exit 2
  fi
  base="$(basename "$file")"
  tests="$(sed -nE 's/^[[:space:]]*(@MainActor[[:space:]]+)?func (test[A-Za-z0-9_]*)[[:space:]]*\(.*/\2/p' "$file")"
  for test_name in $tests; do
    total=$((total + 1))
    snake="$(to_snake "$test_name")"
    if grep -rqE "fn[[:space:]]+$snake[[:space:]]*\(" crates/core src-tauri/src --include='*.rs'; then
      continue
    fi
    if [ -f "$skips" ] && grep -qE "^$base $test_name " "$skips"; then
      continue
    fi
    echo "未移植: $base $test_name (期待するRustの関数名: $snake)"
    missing=$((missing + 1))
  done
done

if [ "$missing" -ne 0 ]; then
  echo "$missing 件が未移植です(全 $total 件)。移植するか、$skips に理由を記録する" >&2
  exit 1
fi
echo "OK: $total 件のSwiftテストがすべて移植済み、または理由付きでスキップ済みです"
