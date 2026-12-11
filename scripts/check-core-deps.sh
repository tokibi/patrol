#!/bin/sh
# Checks that patrol-core does not depend on tauri, objc2, an HTTP client, an async runtime or a serde-based YAML crate.
# The core does not touch the OS or the network. The shell (src-tauri) provides those as trait implementations.
# The settings file's YAML is handled by libyaml-safer, which comes from the same libyaml as the Swift app, so no serde_yaml crate is added.
# Transitive dependencies count too, so cargo tree lists every normal and build dependency.
set -eu
cd "$(dirname "$0")/.."
# Look only at the crate name at the start of each line (with --prefix none, a line looks like "name vVERSION ...").
# tauri / objc2 / reqwest / tokio are banned including derived crates such as tauri-utils and objc2-foundation.
found="$(cargo tree -p patrol-core -e normal,build --prefix none |
  awk '{ print $1 }' |
  grep -E '^(tauri|objc2|reqwest|tokio)(-.*)?$|^(serde_yaml|serde_yml|yaml-rust)$' |
  sort -u || true)"
if [ -n "$found" ]; then
  echo "patrol-core depends on these crates:" >&2
  echo "$found" | sed 's/^/  /' >&2
  echo "The core does not depend on the OS, the network or an async runtime. Put the dependency in the shell (src-tauri) and give the core a trait instead" >&2
  exit 1
fi
