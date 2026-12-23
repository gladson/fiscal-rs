#!/bin/sh
set -eu
root=$(mktemp -d /tmp/fiscalbr-integrity-record.XXXXXX)
json='{}'
for n in @immensa3g/fiscalbr @immensa3g/fiscalbr-linux-x64-gnu @immensa3g/fiscalbr-linux-arm64-gnu @immensa3g/fiscalbr-darwin-x64 @immensa3g/fiscalbr-darwin-arm64 @immensa3g/fiscalbr-win32-x64-msvc @immensa3g/fiscalbr-win32-arm64-msvc fiscalbr fiscalbr-core fiscalbr-crypto fiscalbr-sefaz fiscalbr-xsd fiscalbr-cte fiscalbr-mdfe fiscalbr-nfse fiscalbr-nfse-mun; do json=$(printf '%s' "$json" | jq --arg k "$n@0.8.1" '. + {($k):"0.8.1"}'); done
REMOTE_NPM_JSON="$json" REMOTE_CRATES_JSON="$json" ./scripts/record-remote-integrity.sh 0.8.1 aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa "$root/record.json"
test "$(jq -r .release_sha "$root/record.json")" = aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
if REMOTE_NPM_JSON='{}' REMOTE_CRATES_JSON="$json" ./scripts/record-remote-integrity.sh 0.8.1 aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa "$root/missing.json"; then exit 1; fi
bad=$(printf '%s' "$json" | jq 'with_entries(if .key|contains("fiscalbr-core@") then .value="9.9.9" else . end)')
if REMOTE_NPM_JSON="$json" REMOTE_CRATES_JSON="$bad" ./scripts/record-remote-integrity.sh 0.8.1 aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa "$root/divergent.json"; then exit 1; fi
echo 'remote integrity record tests passed'
