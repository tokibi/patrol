#!/bin/zsh
# 開発用: 起動直後のフィード取得を待ってからパネルを開き、PNGを撮る。
# `make restart` の後に実行する前提(またはアプリが十分に立ち上がっていれば単独で)。
# 保存先はデフォルトで build/panel.png(build/ は .gitignore 済み)、
# 引数を渡すとそのパスに保存する。
set -eu
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="${1:-$ROOT/build/panel.png}"
mkdir -p "$(dirname "$OUT")"

sleep 20
swift "$ROOT/scripts/notify.swift" com.tokibi.GHMenubar.debug.togglePopover
sleep 2
swift "$ROOT/scripts/notify.swift" com.tokibi.GHMenubar.debug.snapshotPanel "$OUT"
sleep 1
ls -la "$OUT"
