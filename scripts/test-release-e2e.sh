#!/bin/sh
set -eu
root=$(mktemp -d /tmp/fiscalbr-release-e2e.XXXXXX)
mkdir "$root/npm" "$root/crates" "$root/publish" "$root/retry"
for i in 1 2 3 4 5 6 7; do printf 'npm-%s\n' "$i" > "$root/npm/$i.tgz"; done
for i in 1 2 3 4 5 6 7 8 9; do printf 'crate-%s\n' "$i" > "$root/crates/$i.crate"; done
sha=$(printf 'a%.0s' $(seq 1 40)); ./scripts/write-publication-plan.sh "$sha" 0.8.1 "$root/npm" "$root/plan.json" "$root/crates"
cp "$root/npm"/* "$root/crates"/* "$root/publish/"; cp "$root/publish"/* "$root/retry/"
find "$root/publish" -type f -print0 | xargs -0 sha256sum | awk '{print $1}' | sort > "$root/publish.sha"
find "$root/retry" -type f -print0 | xargs -0 sha256sum | awk '{print $1}' | sort > "$root/retry.sha"
diff -u "$root/publish.sha" "$root/retry.sha"
state="$root/versions.json"; s1=$(./scripts/reserve-release-version.sh "$state" "$sha" 0.8.1); test "$(printf '%s' "$s1" | jq -r .version)" = 0.8.1
sha2=$(printf 'b%.0s' $(seq 1 40)); s2=$(./scripts/reserve-release-version.sh "$state" "$sha2" 0.8.1); test "$(printf '%s' "$s2" | jq -r .version)" = 0.8.2
retry=$(./scripts/reserve-release-version.sh "$state" "$sha2" 0.8.1); test "$retry" = "$s2"
for i in fiscalbr fiscalbr-linux-x64-gnu fiscalbr-linux-arm64-gnu fiscalbr-darwin-x64 fiscalbr-darwin-arm64 fiscalbr-win32-x64-msvc fiscalbr-win32-arm64-msvc; do printf '%s\t0.8.2\n' "$i"; done > "$root/npm-versions.tsv"
test "$(awk '$2 != "0.8.2" {print}' "$root/npm-versions.tsv" | wc -l | tr -d ' ')" = 0
./scripts/check-sync-diff.sh Cargo.toml Cargo.lock crates/fiscal-napi/package.json release-versions.json
if ./scripts/check-sync-diff.sh src/lib.rs; then exit 1; fi
echo 'release e2e tests passed'
