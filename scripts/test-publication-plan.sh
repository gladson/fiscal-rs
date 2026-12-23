#!/bin/sh
set -eu
root=$(mktemp -d /tmp/fiscalbr-publication-plan.XXXXXX); mkdir "$root/tarballs" "$root/crates"
for i in 1 2 3 4 5 6 7; do printf 'tarball-%s\n' "$i" > "$root/tarballs/$i.tgz"; done
sha=$(printf 'a%.0s' $(seq 1 40))
for i in 1 2 3 4 5 6 7 8 9; do printf 'crate-%s\n' "$i" > "$root/crates/$i.crate"; done
./scripts/write-publication-plan.sh "$sha" 0.8.2 "$root/tarballs" "$root/plan.json" "$root/crates"
./scripts/check-publication-plan.sh "$root/plan.json"
remote=$(jq -c '([.tarballs[]|{key:.tarball,value:.sha256}]+[.crates[]|{key:.crate,value:.sha256}])|from_entries' "$root/plan.json")
REMOTE_PUBLICATIONS_JSON="$remote" ./scripts/check-publication-plan.sh "$root/plan.json"
bad=$(printf '%s' "$remote" | jq '.["3.tgz"]="bad"')
if REMOTE_PUBLICATIONS_JSON="$bad" ./scripts/check-publication-plan.sh "$root/plan.json"; then exit 1; fi
if REMOTE_NETWORK_ERROR=1 ./scripts/check-publication-plan.sh "$root/plan.json"; then exit 1; fi
rm "$root/plan.json"; if ./scripts/check-publication-plan.sh "$root/plan.json"; then exit 1; fi
echo 'publication plan tests passed'
