#!/bin/bash
# Points the Patrol cask in tokibi/homebrew-tap at a release: its version and the zip's SHA-256.
# Usage: scripts/update-homebrew-cask.sh MAJOR.MINOR.PATCH CHECKSUM_FILE
# release.yml runs it after it publishes the release. GH_TOKEN must be able to write to the tap's contents.
# It does nothing when the cask already points at the release, so running it again is safe.

set -euo pipefail

version="${1:-}"
checksum_file="${2:-}"
repo="tokibi/homebrew-tap"
path="Casks/patrol.rb"

if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "error: VERSION must use MAJOR.MINOR.PATCH (for example, 1.0.0)" >&2
  exit 64
fi

sha256="$(cut -d ' ' -f 1 "$checksum_file")"
if [[ ! "$sha256" =~ ^[0-9a-f]{64}$ ]]; then
  echo "error: $checksum_file does not start with a SHA-256" >&2
  exit 65
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

gh api "repos/$repo/contents/$path" --jq .sha >"$work/blob"
gh api "repos/$repo/contents/$path" --jq .content | base64 --decode >"$work/before.rb"

sed -E \
  -e "s/^  version \"[^\"]*\"$/  version \"$version\"/" \
  -e "s/^  sha256 \"[^\"]*\"$/  sha256 \"$sha256\"/" \
  "$work/before.rb" >"$work/after.rb"

# Both lines must have matched, or the cask's layout has changed and needs a look
if ! grep -qx "  version \"$version\"" "$work/after.rb" || ! grep -qx "  sha256 \"$sha256\"" "$work/after.rb"; then
  echo "error: $repo/$path has no version or sha256 line to replace" >&2
  exit 1
fi

if cmp -s "$work/before.rb" "$work/after.rb"; then
  echo "$repo/$path already points at $version"
  exit 0
fi

gh api --method PUT "repos/$repo/contents/$path" \
  -f message="Update Patrol to $version" \
  -f content="$(base64 <"$work/after.rb" | tr -d '\n')" \
  -f sha="$(cat "$work/blob")" \
  --jq .commit.html_url
