#!/bin/sh
set -eu
approved=${1:?approved merge SHA required}
release=${2:?release SHA required}
version=${3:?version required}
npm_dir=${4:?npm tarballs directory required}
crate_dir=${5:?crate archives directory required}
out=${6:?manifest output required}
script_dir=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
. "$script_dir/registry.sh"
command -v jq >/dev/null 2>&1 || exit 1
test "$(printf '%s' "$approved" | grep -E '^[0-9a-f]{40}$')" = "$approved" || exit 1
test "$(printf '%s' "$release" | grep -E '^[0-9a-f]{40}$')" = "$release" || exit 1
entries='[]'
npm_count=$(find "$npm_dir" -maxdepth 1 -type f -name '*.tgz' | wc -l | tr -d ' '); test "$npm_count" = "$expected_npm_count" || exit 1
for file in "$npm_dir"/*.tgz; do
  test -s "$file"; pkg=$(tar -xOf "$file" package/package.json | jq -r '.name'); vers=$(tar -xOf "$file" package/package.json | jq -r '.version'); digest=$(sha256sum "$file" | cut -d' ' -f1)
  entries=$(printf '%s' "$entries" | jq --arg n "$pkg" --arg v "$vers" --arg f "$(basename "$file")" --arg d "$digest" '. + [{name:$n,version:$v,type:"npm",file:$f,sha256:$d}]')
done
crate_count=$(find "$crate_dir" -maxdepth 1 -type f -name '*.crate' | wc -l | tr -d ' '); test "$crate_count" = "$expected_crate_count" || exit 1
for file in "$crate_dir"/*.crate; do
  test -s "$file"; base=$(basename "$file" .crate); vers=${base##*-}; pkg=${base%-"$vers"}; digest=$(sha256sum "$file" | cut -d' ' -f1)
  entries=$(printf '%s' "$entries" | jq --arg n "$pkg" --arg v "$vers" --arg f "$(basename "$file")" --arg d "$digest" '. + [{name:$n,version:$v,type:"crate",file:$f,sha256:$d}]')
done
jq -n --arg approved "$approved" --arg release "$release" --arg version "$version" --argjson entries "$entries" '{approvedMergeSHA:$approved,releaseSHA:$release,version:$version,artifacts:$entries}' > "$out"
