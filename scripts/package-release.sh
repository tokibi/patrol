#!/bin/bash
# Builds and verifies a Universal Release app, and creates a zip and a SHA-256 checksum in dist/.
# Usage: scripts/package-release.sh MAJOR.MINOR.PATCH [BUILD_NUMBER]
# It signs ad hoc only (no Developer ID and no notarization).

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

# A Universal build needs both targets (if they are already installed, this does nothing)
rustup target add aarch64-apple-darwin x86_64-apple-darwin

# The version and the build number come from the arguments and are layered on top of the release configuration,
# so the bundle carries the version of the tag being built and the build number of the CI run.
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
