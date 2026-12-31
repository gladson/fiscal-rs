#!/bin/sh
set -eu
plan=${1:?publication plan required}
remote=${REMOTE_PUBLICATIONS_JSON-}
script_dir=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
. "$script_dir/registry.sh"
command -v jq >/dev/null 2>&1 || exit 1
test -s "$plan" || { echo 'publication plan expired' >&2; exit 1; }
test -z "${REMOTE_NETWORK_ERROR-}" || { echo 'registry network error; retry later' >&2; exit 75; }
test "$(jq -r .status "$plan")" = prepublish || { echo 'invalid publication plan state' >&2; exit 1; }
test "$(jq '.tarballs|length' "$plan")" = "$expected_npm_count" || { echo 'incomplete publication plan' >&2; exit 1; }
test "$(jq '.crates|length' "$plan")" = "$expected_crate_count" || { echo 'incomplete crate plan' >&2; exit 1; }
absent=0; equal=0
for row in $(jq -c '.tarballs[]' "$plan"); do
  file=$(printf '%s' "$row" | jq -r .tarball); digest=$(printf '%s' "$row" | jq -r .sha256); state=absent
  if [ -n "$remote" ]; then state=$(printf '%s' "$remote" | jq -r --arg f "$file" --arg d "$digest" 'if .[$f] == null then "absent" elif .[$f] == $d then "equal" else "divergent" end'); fi
  case "$state" in
    absent) absent=$((absent + 1));;
    equal) equal=$((equal + 1));;
    divergent) echo "divergent remote package: $file" >&2; exit 1;;
    *) echo "unknown remote state: $file" >&2; exit 1;;
  esac
done
for row in $(jq -c '.crates[]' "$plan"); do
  file=$(printf '%s' "$row" | jq -r .crate); digest=$(printf '%s' "$row" | jq -r .sha256); state=absent
  if [ -n "$remote" ]; then state=$(printf '%s' "$remote" | jq -r --arg f "$file" --arg d "$digest" 'if .[$f] == null then "absent" elif .[$f] == $d then "equal" else "divergent" end'); fi
  case "$state" in
    absent) absent=$((absent + 1));;
    equal) equal=$((equal + 1));;
    divergent) echo "divergent remote crate: $file" >&2; exit 1;;
    *) echo "unknown remote crate state: $file" >&2; exit 1;;
  esac
done
echo "publication plan checked: absent=$absent equal=$equal"
