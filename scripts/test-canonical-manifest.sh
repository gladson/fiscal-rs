#!/bin/sh
set -eu
. ./scripts/registry.sh
root=$(mktemp -d /tmp/fiscalbr-canonical.XXXXXX); mkdir -p "$root/npm" "$root/crate"
for i in $(seq 1 "$expected_npm_count"); do mkdir -p "$root/p$i/package"; printf '{"name":"@scope/pkg%d","version":"0.8.1"}\n' "$i" > "$root/p$i/package/package.json"; tar -czf "$root/npm/$i.tgz" -C "$root/p$i" package; done
for p in $crate_order; do printf 'crate-%s\n' "$p" > "$root/crate/$p-0.1.0.crate"; done
sha=$(printf 'a%.0s' $(seq 1 40)); rel=$(printf 'b%.0s' $(seq 1 40)); ./scripts/write-canonical-manifest.sh "$sha" "$rel" 0.8.1 "$root/npm" "$root/crate" "$root/manifest.json"
mkdir -p "$root/files/npm" "$root/files/crate"; cp "$root/npm"/* "$root/files/npm"; cp "$root/crate"/* "$root/files/crate"; ./scripts/verify-canonical-manifest.sh "$root/manifest.json" "$root/files" "$sha" "$rel"
printf altered >> "$root/files/npm/1.tgz"; if ./scripts/verify-canonical-manifest.sh "$root/manifest.json" "$root/files" "$sha" "$rel"; then exit 1; fi
echo 'canonical manifest tests passed'
