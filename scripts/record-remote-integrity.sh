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
. "$(dirname "$0")/registry.sh"
# Prazo único para os quatorze pacotes: o npm já levou cerca de 10 minutos.
deadline=$(($(date +%s) + ${REGISTRY_WAIT_TIMEOUT-1200}))
npm='[]'
for name in $npm_packages; do
  if [ -n "$remote_npm" ]; then value=$(printf '%s' "$remote_npm" | jq -r --arg k "$name@$version" '.[$k] // empty'); else value=$(wait_published "$deadline" npm_integrity "$name" "$version"); fi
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
    local_sri=$(tarball_integrity "$archive")
    test "$value" = "$local_sri" || { echo "npm dist.integrity mismatch: $name@$version" >&2; exit 1; }
  fi
  npm=$(printf '%s' "$npm" | jq --arg n "$name" --arg v "$version" --arg i "$value" '. + [{name:$n,version:$v,integrity:$i}]')
done
crates='[]'
for name in $crate_order; do
  # Cada crate tem versão própria; só a fachada acompanha a versão da release.
  crate_version=$version
  if [ -n "$crate_dir" ]; then
    archive=$(find "$crate_dir" -maxdepth 1 -type f -name "$name-[0-9]*.crate")
    test -n "$archive" && test -s "$archive" || { echo "crate archive missing or ambiguous: $name" >&2; exit 1; }
    crate_version=$(basename "$archive" .crate); crate_version=${crate_version#"$name-"}
  fi
  if [ -n "$remote_crates" ]; then value=$(printf '%s' "$remote_crates" | jq -r --arg k "$name@$crate_version" '.[$k] // empty'); else value=$(wait_published "$deadline" crate_checksum "$name" "$crate_version"); fi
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
