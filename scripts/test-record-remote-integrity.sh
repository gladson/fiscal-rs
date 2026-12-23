#!/bin/sh
set -eu
root=$(mktemp -d /tmp/fiscalbr-integrity-record.XXXXXX)
json='{}'; crate_dir="$root/crates"; mkdir -p "$crate_dir"
for n in fiscalbr fiscalbr-core fiscalbr-crypto fiscalbr-sefaz fiscalbr-xsd fiscalbr-cte fiscalbr-mdfe fiscalbr-nfse fiscalbr-nfse-mun; do printf '%s' "$n" > "$crate_dir/$n-0.8.1.crate"; digest=$(sha256sum "$crate_dir/$n-0.8.1.crate" | cut -d' ' -f1); json=$(printf '%s' "$json" | jq --arg k "$n@0.8.1" --arg d "$digest" '. + {($k):$d}'); done
for n in @immensa3g/fiscalbr @immensa3g/fiscalbr-linux-x64-gnu @immensa3g/fiscalbr-linux-arm64-gnu @immensa3g/fiscalbr-darwin-x64 @immensa3g/fiscalbr-darwin-arm64 @immensa3g/fiscalbr-win32-x64-msvc @immensa3g/fiscalbr-win32-arm64-msvc; do json=$(printf '%s' "$json" | jq --arg k "$n@0.8.1" '. + {($k):"npm-sha"}'); done
APPROVED_MERGE_SHA=$(printf 'b%.0s' $(seq 1 40)) ARTIFACT_RUN_ID=42 REMOTE_NPM_JSON="$json" REMOTE_CRATES_JSON="$json" ./scripts/record-remote-integrity.sh 0.8.1 aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa "$root/record.json" "$crate_dir"
test "$(jq -r .release_sha "$root/record.json")" = aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
test "$(jq -r .approvedMergeSHA "$root/record.json")" = "$(printf 'b%.0s' $(seq 1 40))"
if REMOTE_NPM_JSON='{}' REMOTE_CRATES_JSON="$json" ./scripts/record-remote-integrity.sh 0.8.1 aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa "$root/missing.json" "$crate_dir"; then exit 1; fi
bad=$(printf '%s' "$json" | jq 'with_entries(if .key|contains("fiscalbr-core@") then .value="9.9.9" else . end)')
if REMOTE_NPM_JSON="$json" REMOTE_CRATES_JSON="$bad" ./scripts/record-remote-integrity.sh 0.8.1 aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa "$root/divergent.json" "$crate_dir"; then exit 1; fi
echo 'remote integrity record tests passed'
