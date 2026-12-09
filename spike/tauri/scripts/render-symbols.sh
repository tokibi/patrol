#!/bin/sh
# Renders the SF Symbols used by the panel into spike/tauri/ui/symbols/ (git-ignored; Apple's licence
# only allows SF Symbols in Apple-platform apps). macOS only. Run once before `tauri build`.
set -e
cd "$(dirname "$0")"
OUT="${1:-../ui/symbols}"
BIN="$(mktemp -d)/render-symbols"
swiftc -O render-symbols.swift -o "$BIN"
"$BIN" "$OUT"
