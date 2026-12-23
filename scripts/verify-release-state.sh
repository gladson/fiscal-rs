#!/bin/sh
set -eu
manifest=${1:?manifest required}
artifact_dir=${2:?artifact directory required}
expected_sha=${3:?approved merge SHA required}
expected_run=${4:?original run ID required}
command -v jq >/dev/null 2>&1 || { echo 'jq required' >&2; exit 1; }
test -s "$manifest" || { echo 'manifest expired or missing' >&2; exit 1; }
test "$(jq -r .merge_sha "$manifest")" = "$expected_sha" || { echo 'manifest SHA mismatch' >&2; exit 1; }
test "$(jq -r .run_id "$manifest")" = "$expected_run" || { echo 'manifest run mismatch' >&2; exit 1; }
count=$(jq '.artifacts|length' "$manifest"); test "$count" -gt 0 || { echo 'manifest has no artifacts' >&2; exit 1; }
jq -r '.artifacts[]|[.path,.sha256]|@tsv' "$manifest" | while IFS='	' read -r path digest; do
  file="$artifact_dir/$path"; test -s "$file" || { echo "artifact missing: $path" >&2; exit 1; }
  actual=$(sha256sum "$file" | cut -d' ' -f1); test "$actual" = "$digest" || { echo "artifact digest mismatch: $path" >&2; exit 1; }
done
echo "release state verified: $expected_sha run $expected_run"
