#!/bin/sh
set -eu
root=$(mktemp -d /tmp/fiscalbr-integrity-record.XXXXXX)
json='{}'; crate_dir="$root/crates"; npm_dir="$root/npm"; mkdir -p "$crate_dir" "$npm_dir"
for n in fiscalbr fiscalbr-core fiscalbr-crypto fiscalbr-sefaz fiscalbr-xsd fiscalbr-cte fiscalbr-mdfe fiscalbr-nfse fiscalbr-nfse-mun fiscalbr-nfse-via fiscalbr-ibscbs; do
  case "$n" in fiscalbr) v=0.8.1;; fiscalbr-core) v=0.7.3;; *) v=0.1.0;; esac
  printf '%s' "$n" > "$crate_dir/$n-$v.crate"; digest=$(sha256sum "$crate_dir/$n-$v.crate" | cut -d' ' -f1); json=$(printf '%s' "$json" | jq --arg k "$n@$v" --arg d "$digest" '. + {($k):$d}')
done
for n in @immensa3g/fiscalbr @immensa3g/fiscalbr-linux-x64-gnu @immensa3g/fiscalbr-linux-arm64-gnu @immensa3g/fiscalbr-win32-x64-msvc; do
  safe=$(printf '%s' "$n" | tr '/@' '__'); d="$root/pkg-$safe"; mkdir -p "$d/package"
  printf '{"name":"%s","version":"0.8.1"}\n' "$n" > "$d/package/package.json"
  tar -czf "$npm_dir/$safe.tgz" -C "$d" package
  sri="sha512-$(sha512sum "$npm_dir/$safe.tgz" | cut -d' ' -f1 | xxd -r -p | base64 | tr -d '\r\n')"
  json=$(printf '%s' "$json" | jq --arg k "$n@0.8.1" --arg d "$sri" '. + {($k):$d}')
done
APPROVED_MERGE_SHA=$(printf 'b%.0s' $(seq 1 40)) ARTIFACT_RUN_ID=42 REMOTE_NPM_JSON="$json" REMOTE_CRATES_JSON="$json" ./scripts/record-remote-integrity.sh 0.8.1 aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa "$root/record.json" "$crate_dir" "$npm_dir"
test "$(jq -r .release_sha "$root/record.json")" = aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
test "$(jq -r '.crates[] | select(.name == "fiscalbr-core") | .version' "$root/record.json")" = 0.7.3
test "$(jq -r .approvedMergeSHA "$root/record.json")" = "$(printf 'b%.0s' $(seq 1 40))"
if REMOTE_NPM_JSON='{}' REMOTE_CRATES_JSON="$json" ./scripts/record-remote-integrity.sh 0.8.1 aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa "$root/missing.json" "$crate_dir"; then exit 1; fi
bad=$(printf '%s' "$json" | jq 'with_entries(if .key|contains("fiscalbr-core@") then .value="9.9.9" else . end)')
if REMOTE_NPM_JSON="$json" REMOTE_CRATES_JSON="$bad" ./scripts/record-remote-integrity.sh 0.8.1 aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa "$root/divergent.json" "$crate_dir"; then exit 1; fi
bad_npm=$(printf '%s' "$json" | jq 'with_entries(if .key|contains("@immensa3g/fiscalbr@") then .value="sha512-divergent" else . end)')
if REMOTE_NPM_JSON="$bad_npm" REMOTE_CRATES_JSON="$json" ./scripts/record-remote-integrity.sh 0.8.1 aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa "$root/divergent-npm.json" "$crate_dir" "$npm_dir"; then exit 1; fi
echo 'remote integrity record tests passed'
