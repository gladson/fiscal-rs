#!/bin/sh
set -eu
sha=${1:?release SHA required}
version=${2:?version required}
dir=${3:?tarball directory required}
out=${4:?plan output required}
crate_dir=${5:?crate directory required}
script_dir=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
. "$script_dir/registry.sh"
command -v jq >/dev/null 2>&1 || exit 1
test "$(printf '%s' "$sha" | grep -E '^[0-9a-f]{40}$')" = "$sha" || exit 1
files=$(find "$dir" -maxdepth 1 -type f -name '*.tgz' -print | sort)
test "$(printf '%s\n' "$files" | sed '/^$/d' | wc -l | tr -d ' ')" = "$expected_npm_count" || { echo "publication plan requires $expected_npm_count tarballs" >&2; exit 1; }
items='[]'
for f in $files; do
  test -s "$f" || exit 1
  digest=$(sha256sum "$f" | cut -d' ' -f1)
  items=$(printf '%s' "$items" | jq --arg file "$(basename "$f")" --arg digest "$digest" '. + [{tarball:$file,sha256:$digest}]')
done
crate_items='[]'
crate_files=$(find "$crate_dir" -maxdepth 1 -type f -name '*.crate' -print | sort)
test "$(printf '%s\n' "$crate_files" | sed '/^$/d' | wc -l | tr -d ' ')" = "$expected_crate_count" || { echo "publication plan requires $expected_crate_count crate archives" >&2; exit 1; }
for f in $crate_files; do
  test -s "$f" || exit 1
  digest=$(sha256sum "$f" | cut -d' ' -f1)
  crate_items=$(printf '%s' "$crate_items" | jq --arg file "$(basename "$f")" --arg digest "$digest" '. + [{crate:$file,sha256:$digest}]')
done
jq -n --arg sha "$sha" --arg version "$version" --argjson items "$items" --argjson crates "$crate_items" '{release_sha:$sha,version:$version,tarballs:$items,crates:$crates,status:"prepublish"}' > "$out"
echo "publication plan written: $out"
