#!/bin/sh
set -eu

dir=${1:?artifact directory required}
expected=${2:-6}
manifest=${3-}
count=$(find "$dir" -type f -name '*.node' | wc -l | tr -d ' ')
[ "$count" = "$expected" ] || { echo "expected $expected node artifacts, found $count" >&2; exit 1; }
for node_file in "$dir"/*.node; do
  test -s "$node_file" || { echo "empty native artifact: $node_file" >&2; exit 1; }
  file "$node_file" | grep -Eq 'ELF|Mach-O|PE32' || {
    echo "unrecognized native artifact: $node_file" >&2
    exit 1
  }
done
if [ -n "$manifest" ]; then
  (cd "$dir" && sha256sum -c "$manifest")
fi
