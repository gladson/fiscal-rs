#!/bin/sh
set -eu
npm_list=${1:?npm integrity list required}
crate_list=${2:?crate integrity list required}
remote_npm=${REMOTE_NPM_JSON-}
remote_crates=${REMOTE_CRATES_JSON-}
command -v jq >/dev/null 2>&1 || { echo 'jq required' >&2; exit 1; }
while IFS='	' read -r name version expected; do
  [ -n "$name" ] || continue
  if [ -n "$remote_npm" ]; then
    actual=$(printf '%s' "$remote_npm" | jq -r --arg n "$name" --arg v "$version" '.[$n+"@"+$v] // empty')
  else
    actual=$(npm view "$name@$version" dist.integrity --json | tr -d '\r\n"')
  fi
  test -n "$actual" && test "$actual" = "$expected" || { echo "npm integrity mismatch: $name@$version" >&2; exit 1; }
done < "$npm_list"
while IFS='	' read -r name version expected; do
  [ -n "$name" ] || continue
  if [ -n "$remote_crates" ]; then
    actual=$(printf '%s' "$remote_crates" | jq -r --arg n "$name" --arg v "$version" '.[$n+"@"+$v] // empty')
  else
    actual=$(curl --fail --silent --show-error -A 'crate-release-verifier/1.0' "https://crates.io/api/v1/crates/$name/$version" | jq -r '.version.checksum // empty')
  fi
  test -n "$actual" && test "$actual" = "$expected" || { echo "crate publication mismatch: $name@$version" >&2; exit 1; }
done < "$crate_list"
echo 'remote publication integrity verified'
