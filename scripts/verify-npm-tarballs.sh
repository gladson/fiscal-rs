#!/bin/sh
set -eu
dir=${1:?tarball directory required}
expected=${2:-7}
count=$(find "$dir" -maxdepth 1 -type f -name '*.tgz' | wc -l | tr -d ' ')
[ "$count" = "$expected" ] || { echo "expected $expected npm tarballs, found $count" >&2; exit 1; }
for tarball in "$dir"/*.tgz; do
  test -s "$tarball" || { echo "empty npm tarball: $tarball" >&2; exit 1; }
  tar -tzf "$tarball" | grep -q '^package/package.json$' || { echo "missing package metadata: $tarball" >&2; exit 1; }
done
echo "verified $count complete npm tarballs"
