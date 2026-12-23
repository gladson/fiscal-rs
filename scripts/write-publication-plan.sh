#!/bin/sh
set -eu
sha=${1:?release SHA required}
version=${2:?version required}
dir=${3:?tarball directory required}
out=${4:?plan output required}
command -v jq >/dev/null 2>&1 || exit 1
test "$(printf '%s' "$sha" | grep -E '^[0-9a-f]{40}$')" = "$sha" || exit 1
files=$(find "$dir" -maxdepth 1 -type f -name '*.tgz' -print | sort)
test "$(printf '%s\n' "$files" | sed '/^$/d' | wc -l | tr -d ' ')" = 7 || { echo 'publication plan requires seven tarballs' >&2; exit 1; }
items='[]'
for f in $files; do
  test -s "$f" || exit 1
  digest=$(sha256sum "$f" | cut -d' ' -f1)
  items=$(printf '%s' "$items" | jq --arg file "$(basename "$f")" --arg digest "$digest" '. + [{tarball:$file,sha256:$digest}]')
done
jq -n --arg sha "$sha" --arg version "$version" --argjson items "$items" '{release_sha:$sha,version:$version,tarballs:$items,status:"prepublish"}' > "$out"
echo "publication plan written: $out"
