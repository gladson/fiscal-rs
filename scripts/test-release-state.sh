#!/bin/sh
set -eu
root=$(mktemp -d /tmp/fiscalbr-release-state.XXXXXX)
mkdir -p "$root/artifacts"
printf 'native\n' > "$root/artifacts/fiscal.linux-x64-gnu.node"
sha=$(printf 'a%.0s' $(seq 1 40))
./scripts/write-release-manifest.sh "$sha" 42 0.8.1 "$root/artifacts" "$root/manifest.json"
./scripts/verify-release-state.sh "$root/manifest.json" "$root/artifacts" "$sha" 42
if ./scripts/verify-release-state.sh "$root/manifest.json" "$root/artifacts" "$(printf 'b%.0s' $(seq 1 40))" 42; then exit 1; fi
if ./scripts/verify-release-state.sh "$root/manifest.json" "$root/artifacts" "$sha" 43; then exit 1; fi
rm "$root/manifest.json"
if ./scripts/verify-release-state.sh "$root/manifest.json" "$root/artifacts" "$sha" 42; then exit 1; fi
echo 'release state tests passed'
