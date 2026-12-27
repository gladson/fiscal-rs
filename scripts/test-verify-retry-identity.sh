#!/bin/sh
set -eu
root=$(mktemp -d /tmp/fiscalbr-retry-identity.XXXXXX)
trap 'rm -rf "$root"' EXIT HUP INT TERM
approved=$(printf 'a%.0s' $(seq 1 40)); release=$(printf 'b%.0s' $(seq 1 40))
jq -n --arg a "$approved" --arg r "$release" '{approvedMergeSHA:$a,releaseSHA:$r,version:"0.8.2"}' > "$root/manifest"
jq -n --arg r "$release" '{release_sha:$r,version:"0.8.2"}' > "$root/plan"
test "$(./scripts/verify-retry-identity.sh "$root/manifest" "$root/plan" "$approved")" = "$release"
if ./scripts/verify-retry-identity.sh "$root/manifest" "$root/plan" "$release"; then exit 1; fi
for change in '.release_sha="c"' '.version="0.8.3"'; do
  jq "$change" "$root/plan" > "$root/bad"
  if ./scripts/verify-retry-identity.sh "$root/manifest" "$root/bad" "$approved"; then exit 1; fi
done
jq 'del(.releaseSHA)' "$root/manifest" > "$root/bad"
if ./scripts/verify-retry-identity.sh "$root/bad" "$root/plan" "$approved"; then exit 1; fi
echo 'retry identity tests passed'
