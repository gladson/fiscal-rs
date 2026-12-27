#!/bin/sh
set -eu
for path in "$@"; do
  case "$path" in
    Cargo.toml|Cargo.lock|crates/*/Cargo.toml|crates/fiscal-napi/package.json|crates/fiscal-napi/npm/*/package.json|release-versions.json) ;;
    *) echo "product change cannot sync: $path" >&2; exit 1;;
  esac
done
echo 'sync diff is metadata-only'
