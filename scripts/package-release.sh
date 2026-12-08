#!/bin/bash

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
derived_data="$repo_root/build/release"
app_path="$derived_data/Build/Products/Release/Patrol.app"
executable_path="$app_path/Contents/MacOS/Patrol"
dist_dir="$repo_root/dist"
archive_name="Patrol-$version-macOS.zip"
checksum_name="$archive_name.sha256"
archive_path="$dist_dir/$archive_name"
checksum_path="$dist_dir/$checksum_name"

cd "$repo_root"
xcodegen generate

xcodebuild \
  -project Patrol.xcodeproj \
  -scheme Patrol \
  -configuration Release \
  -destination "generic/platform=macOS" \
  -derivedDataPath "$derived_data" \
  "ARCHS=arm64 x86_64" \
  ONLY_ACTIVE_ARCH=NO \
  MARKETING_VERSION="$version" \
  CURRENT_PROJECT_VERSION="$build_number" \
  build

actual_version="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app_path/Contents/Info.plist")"
actual_build_number="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' "$app_path/Contents/Info.plist")"

if [[ "$actual_version" != "$version" ]]; then
  echo "error: built version is $actual_version, expected $version" >&2
  exit 1
fi

if [[ "$actual_build_number" != "$build_number" ]]; then
  echo "error: built number is $actual_build_number, expected $build_number" >&2
  exit 1
fi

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
