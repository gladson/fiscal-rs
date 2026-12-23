#!/bin/sh
set -eu
root=$(mktemp -d /tmp/fiscalbr-retry-identity.XXXXXX)
trap 'rm -rf "$root"' EXIT HUP INT TERM
approved=$(printf 'a%.0s' $(seq 1 40)); release=$(printf 'b%.0s' $(seq 1 40))
jq -n --arg a "$approved" --arg r "$release" '{approvedMergeSHA:$a,releaseSHA:$r}' > "$root/manifest"
jq -n --arg r "$release" '{release_sha:$r}' > "$root/plan"
jq -n --arg a "$approved" --arg r "$release" '{approvedMergeSHA:$a,releaseSHA:$r,run_id:42}' > "$root/integrity"
./scripts/verify-retry-identity.sh "$root/manifest" "$root/plan" "$root/integrity" "$approved" 42
if ./scripts/verify-retry-identity.sh "$root/manifest" "$root/plan" "$root/integrity" "$approved" 43; then exit 1; fi
if jq '.releaseSHA="c"' "$root/integrity" > "$root/bad" && ./scripts/verify-retry-identity.sh "$root/manifest" "$root/plan" "$root/bad" "$approved" 42; then exit 1; fi
echo 'retry identity tests passed'
