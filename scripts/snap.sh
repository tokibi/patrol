#!/bin/zsh
# 開発用: 起動直後のフィード取得を待ってからパネルを開き、PNGを撮る。
# `make restart` の後に実行することを前提とする(アプリが十分に起動している場合は単独でも実行できる)。
# 保存先はデフォルトで build/panel.png(build/ は .gitignore 済み)で、
# 引数を渡した場合はそのパスに保存する。
set -eu
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="${1:-$ROOT/build/panel.png}"
mkdir -p "$(dirname "$OUT")"

sleep 20
swift "$ROOT/scripts/notify.swift" com.tokibi.Patrol.debug.togglePopover
sleep 2
swift "$ROOT/scripts/notify.swift" com.tokibi.Patrol.debug.snapshotPanel "$OUT"
sleep 1
ls -la "$OUT"
