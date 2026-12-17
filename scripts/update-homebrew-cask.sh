#!/bin/bash
# Points the Patrol cask in tokibi/homebrew-tap at a release: its version and the zip's SHA-256.
# Usage: scripts/update-homebrew-cask.sh MAJOR.MINOR.PATCH CHECKSUM_FILE
# release.yml runs it after it publishes the release. GH_TOKEN must be able to write to the tap's contents.
# Retries never downgrade the cask or change the checksum of an already recorded version.

set -euo pipefail

version="${1:-}"
checksum_file="${2:-}"
repo="tokibi/homebrew-tap"
path="Casks/patrol.rb"

version_pattern='^(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})$'
if [[ ! "$version" =~ $version_pattern ]]; then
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

# Take the contents and optimistic-lock SHA from the same snapshot.
gh api "repos/$repo/contents/$path" --jq '[.sha, (.content | gsub("\n"; ""))] | .[]' >"$work/snapshot"
blob="$(sed -n '1p' "$work/snapshot")"
sed -n '2p' "$work/snapshot" | base64 --decode >"$work/before.rb"
current="$(sed -nE 's/^  version "([^"]*)"$/\1/p' "$work/before.rb")"
current_sha256="$(sed -nE 's/^  sha256 "([^"]*)"$/\1/p' "$work/before.rb")"
if [[ ! "$blob" =~ ^[0-9a-f]{40}$ || ! "$current" =~ $version_pattern || ! "$current_sha256" =~ ^[0-9a-f]{64}$ ]]; then
  echo "error: unexpected cask contents or blob SHA for $repo/$path" >&2
  exit 1
fi

IFS=. read -r -a target_parts <<< "$version"
IFS=. read -r -a current_parts <<< "$current"
for i in 0 1 2; do
  if (( target_parts[i] < current_parts[i] )); then
    echo "$repo/$path already points at newer version $current; leaving it alone"
    exit 0
  fi
  if (( target_parts[i] > current_parts[i] )); then
    break
  fi
done

if [[ "$current" == "$version" ]]; then
  if [[ "$current_sha256" != "$sha256" ]]; then
    echo "error: published checksum differs from the checksum already recorded for $version" >&2
    exit 1
  fi
  echo "$repo/$path already points at $version"
  exit 0
fi

sed -E \
  -e "s/^  version \"[^\"]*\"$/  version \"$version\"/" \
  -e "s/^  sha256 \"[^\"]*\"$/  sha256 \"$sha256\"/" \
  "$work/before.rb" >"$work/after.rb"

# Both lines must have matched, or the cask's layout has changed and needs a look
if ! grep -qx "  version \"$version\"" "$work/after.rb" || ! grep -qx "  sha256 \"$sha256\"" "$work/after.rb"; then
  echo "error: $repo/$path has no version or sha256 line to replace" >&2
  exit 1
fi

gh api --method PUT "repos/$repo/contents/$path" \
  -f message="Update Patrol to $version" \
  -f content="$(base64 <"$work/after.rb" | tr -d '\n')" \
  -f sha="$blob" \
  --jq .commit.html_url
