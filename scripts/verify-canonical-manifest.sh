#!/bin/sh
set -eu
manifest=${1:?manifest required}
root=${2:?artifact root required}
approved=${3:?approved merge SHA required}
release=${4:?release SHA required}
command -v jq >/dev/null 2>&1 || exit 1
test -s "$manifest"; test "$(jq -r .approvedMergeSHA "$manifest")" = "$approved"; test "$(jq -r .releaseSHA "$manifest")" = "$release"; test "$(jq '.artifacts|length' "$manifest")" = 16
jq -r '.artifacts[]|[.type,.file,.sha256]|@tsv' "$manifest" | while IFS='	' read -r type file digest; do
  path="$root/$type/$file"; test -s "$path" || { echo "missing artifact $path" >&2; exit 1; }
  test "$(sha256sum "$path" | cut -d' ' -f1)" = "$digest" || { echo "digest mismatch $path" >&2; exit 1; }
done
echo 'canonical 16-artifact manifest verified'
