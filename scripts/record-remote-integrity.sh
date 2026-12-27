#!/bin/sh
set -eu
version=${1:?version required}
sha=${2:?release SHA required}
out=${3:?output required}
crate_dir=${4-}
npm_dir=${5-}
remote_npm=${REMOTE_NPM_JSON-}
remote_crates=${REMOTE_CRATES_JSON-}
command -v jq >/dev/null 2>&1 || { echo 'jq required' >&2; exit 1; }
npm_packages='@immensa3g/fiscalbr @immensa3g/fiscalbr-linux-x64-gnu @immensa3g/fiscalbr-linux-arm64-gnu @immensa3g/fiscalbr-win32-x64-msvc'
crate_packages='fiscalbr fiscalbr-core fiscalbr-crypto fiscalbr-sefaz fiscalbr-xsd fiscalbr-cte fiscalbr-mdfe fiscalbr-nfse fiscalbr-nfse-mun'
npm='[]'
for name in $npm_packages; do
  if [ -n "$remote_npm" ]; then value=$(printf '%s' "$remote_npm" | jq -r --arg k "$name@$version" '.[$k] // empty'); else value=$(npm view "$name@$version" dist.integrity --json | tr -d '\r\n"'); fi
  test -n "$value" || { echo "package absent: $name@$version" >&2; exit 1; }
  if [ -n "$npm_dir" ]; then
    archive=''
    for candidate in "$npm_dir"/*.tgz; do
      test -s "$candidate" || continue
      package_json=$(tar -xOf "$candidate" package/package.json)
      test "$(printf '%s' "$package_json" | jq -r .name)" = "$name" || continue
      test "$(printf '%s' "$package_json" | jq -r .version)" = "$version" || continue
      archive="$candidate"; break
    done
    test -n "$archive" || { echo "npm tarball missing: $name@$version" >&2; exit 1; }
    local_sri="sha512-$(sha512sum "$archive" | cut -d' ' -f1 | xxd -r -p | base64 | tr -d '\r\n')"
    test "$value" = "$local_sri" || { echo "npm dist.integrity mismatch: $name@$version" >&2; exit 1; }
  fi
  npm=$(printf '%s' "$npm" | jq --arg n "$name" --arg v "$version" --arg i "$value" '. + [{name:$n,version:$v,integrity:$i}]')
done
crates='[]'
for name in $crate_packages; do
  # Cada crate tem versão própria; só a fachada acompanha a versão da release.
  crate_version=$version
  if [ -n "$crate_dir" ]; then
    archive=$(find "$crate_dir" -maxdepth 1 -type f -name "$name-[0-9]*.crate")
    test -n "$archive" && test -s "$archive" || { echo "crate archive missing or ambiguous: $name" >&2; exit 1; }
    crate_version=$(basename "$archive" .crate); crate_version=${crate_version#"$name-"}
  fi
  if [ -n "$remote_crates" ]; then value=$(printf '%s' "$remote_crates" | jq -r --arg k "$name@$crate_version" '.[$k] // empty'); else value=$(curl --fail --silent --show-error -A 'crate-release-verifier/1.0' "https://crates.io/api/v1/crates/$name/$crate_version" | jq -r '.version.checksum // empty'); fi
  test -n "$value" || { echo "crate absent or checksum missing: $name@$crate_version" >&2; exit 1; }
  if [ -n "$crate_dir" ]; then
    expected=$(sha256sum "$archive" | cut -d' ' -f1)
    test "$value" = "$expected" || { echo "crate checksum mismatch: $name@$crate_version" >&2; exit 1; }
  fi
  crates=$(printf '%s' "$crates" | jq --arg n "$name" --arg v "$crate_version" --arg i "$value" '. + [{name:$n,version:$v,integrity:$i}]')
done
approved=${APPROVED_MERGE_SHA-}
run_id=${ARTIFACT_RUN_ID-}
jq -n --arg sha "$sha" --arg approved "$approved" --arg run "$run_id" --arg version "$version" --argjson npm "$npm" --argjson crates "$crates" '{release_sha:$sha,releaseSHA:$sha,version:$version,npm:$npm,crates:$crates} + (if $approved == "" then {} else {approvedMergeSHA:$approved} end) + (if $run == "" then {} else {run_id:($run|tonumber)} end)' > "$out"
echo "recorded remote integrity: $out"
