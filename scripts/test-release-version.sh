#!/bin/sh
set -eu
root=$(mktemp -d /tmp/fiscalbr-version-state.XXXXXX)
sha1=$(printf 'a%.0s' $(seq 1 40)); sha2=$(printf 'b%.0s' $(seq 1 40))
one=$(./scripts/reserve-release-version.sh "$root/state.json" "$sha1" 0.8.1)
test "$(printf '%s' "$one" | jq -r .version)" = 0.8.2
retry=$(./scripts/reserve-release-version.sh "$root/state.json" "$sha1" 0.8.2)
test "$retry" = "$one"
two=$(./scripts/reserve-release-version.sh "$root/state.json" "$sha2" 0.8.2)
test "$(printf '%s' "$two" | jq -r .version)" = 0.8.3
if ./scripts/reserve-release-version.sh "$root/state.json" bad 9.x.1; then exit 1; fi
mkdir "$root/state.json.lock"
if ./scripts/reserve-release-version.sh "$root/state.json" cccccccccccccccccccccccccccccccccccccccc 0.8.3; then exit 1; fi
rmdir "$root/state.json.lock"
echo 'release version tests passed'
