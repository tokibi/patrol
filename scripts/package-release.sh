#!/bin/bash
# UniversalなReleaseアプリをビルドして検証し、zipとSHA-256チェックサムを dist/ に作る。
# 使い方: scripts/package-release.sh MAJOR.MINOR.PATCH [BUILD_NUMBER]
# 署名はアドホックのみ(Developer IDと公証は使わない)。

set -euo pipefail

version="${1:-}"
build_number="${2:-1}"

if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "error: VERSION must use MAJOR.MINOR.PATCH (for example, 1.0.0)" >&2
  exit 64
fi

if [[ ! "$build_number" =~ ^[1-9][0-9]*$ ]]; then
  echo "error: BUILD_NUMBER must be a positive integer" >&2
  exit 64
fi

repo_root="$(cd "$(dirname "$0")/.." && pwd)"
app_path="$repo_root/target/universal-apple-darwin/release/bundle/macos/Patrol.app"
plist_path="$app_path/Contents/Info.plist"
executable_path="$app_path/Contents/MacOS/patrol"
dist_dir="$repo_root/dist"
archive_name="Patrol-$version-macOS.zip"
checksum_name="$archive_name.sha256"
archive_path="$dist_dir/$archive_name"
checksum_path="$dist_dir/$checksum_name"

cd "$repo_root"

# Universalビルドには両方のターゲットが要る(すでに入っていれば何もしない)
rustup target add aarch64-apple-darwin x86_64-apple-darwin

# バージョンとビルド番号は、リリース用の設定の上にコマンドラインで重ねる。
# 設定の値(tauri.conf.json の version)はタグと無関係に固定されているため
overrides="{\"version\":\"$version\",\"bundle\":{\"macOS\":{\"bundleVersion\":\"$build_number\"}}}"
pnpm tauri build \
  --bundles app \
  --target universal-apple-darwin \
  --config src-tauri/tauri.release.conf.json \
  --config "$overrides"

plist_value() {
  /usr/libexec/PlistBuddy -c "Print :$1" "$plist_path"
}

expect() {
  local key="$1" expected="$2" actual
  actual="$(plist_value "$key")"
  if [[ "$actual" != "$expected" ]]; then
    echo "error: $key is $actual, expected $expected" >&2
    exit 1
  fi
}

expect CFBundleIdentifier com.tokibi.Patrol
expect CFBundleName Patrol
expect CFBundleShortVersionString "$version"
expect CFBundleVersion "$build_number"
expect LSUIElement true

for arch in arm64 x86_64; do
  lipo "$executable_path" -verify_arch "$arch"
done
codesign --verify --deep --strict "$app_path"

signature_info="$(codesign --display --verbose=2 "$app_path" 2>&1)"
if ! grep -q '^Signature=adhoc$' <<<"$signature_info"; then
  echo "error: application is not ad-hoc signed" >&2
  exit 1
fi

mkdir -p "$dist_dir"
rm -f "$archive_path" "$checksum_path"
ditto -c -k --sequesterRsrc --keepParent "$app_path" "$archive_path"
unzip -tq "$archive_path"

(
  cd "$dist_dir"
  shasum -a 256 "$archive_name" > "$checksum_name"
  shasum -a 256 -c "$checksum_name"
)

echo "Created $archive_path"
echo "Created $checksum_path"
