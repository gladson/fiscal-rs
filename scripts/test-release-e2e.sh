#!/bin/sh
set -eu
. ./scripts/registry.sh
root=$(mktemp -d /tmp/fiscalbr-release-e2e.XXXXXX)
mkdir "$root/npm" "$root/crates" "$root/publish" "$root/retry"
for i in $(seq 1 "$expected_npm_count"); do printf 'npm-%s\n' "$i" > "$root/npm/$i.tgz"; done
for p in $crate_order; do printf 'crate-%s\n' "$p" > "$root/crates/$p.crate"; done
sha=$(printf 'a%.0s' $(seq 1 40)); ./scripts/write-publication-plan.sh "$sha" 0.8.1 "$root/npm" "$root/plan.json" "$root/crates"
cp "$root/npm"/* "$root/crates"/* "$root/publish/"; cp "$root/publish"/* "$root/retry/"
find "$root/publish" -type f -print0 | xargs -0 sha256sum | awk '{print $1}' | sort > "$root/publish.sha"
find "$root/retry" -type f -print0 | xargs -0 sha256sum | awk '{print $1}' | sort > "$root/retry.sha"
diff -u "$root/publish.sha" "$root/retry.sha"
for i in fiscalbr fiscalbr-linux-x64-gnu fiscalbr-linux-arm64-gnu fiscalbr-win32-x64-msvc; do printf '%s\t0.8.2\n' "$i"; done > "$root/npm-versions.tsv"
test "$(awk '$2 != "0.8.2" {print}' "$root/npm-versions.tsv" | wc -l | tr -d ' ')" = 0
./scripts/check-sync-diff.sh Cargo.toml Cargo.lock crates/fiscal-napi/package.json crates/fiscal-napi/npm/linux-x64-gnu/package.json release-versions.json
if ./scripts/check-sync-diff.sh src/lib.rs; then exit 1; fi
echo 'release e2e tests passed'
