#!/bin/sh
# patrol-core が tauri・objc2・HTTPクライアント・非同期ランタイム・serde系のYAMLクレートに依存していないかを検証する。
# コアはOSやネットワークに触れない。それらはシェル(src-tauri)がtraitの実装として持つ。
# 設定ファイルのYAMLはSwift版と同じlibyaml由来のlibyaml-saferで扱うため、serde_yaml系は入れない。
# 推移的な依存も対象にするため、cargo tree で通常依存とビルド依存を全部列挙して調べる。
set -eu
cd "$(dirname "$0")/.."
# 先頭がクレート名の行だけを見る(--prefix none では「名前 vバージョン ...」の形)。
# tauri / objc2 / reqwest / tokio は tauri-utils や objc2-foundation のような派生クレートも含めて禁止する。
found="$(cargo tree -p patrol-core -e normal,build --prefix none |
  awk '{ print $1 }' |
  grep -E '^(tauri|objc2|reqwest|tokio)(-.*)?$|^(serde_yaml|serde_yml|yaml-rust)$' |
  sort -u || true)"
if [ -n "$found" ]; then
  echo "patrol-core が次のクレートに依存している:" >&2
  echo "$found" | sed 's/^/  /' >&2
  echo "コアはOS・ネットワーク・非同期ランタイムに依存しない。この依存はシェル(src-tauri)に置き、コアにはtraitを定義して渡す" >&2
  exit 1
fi
