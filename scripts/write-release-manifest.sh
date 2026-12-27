#!/bin/sh
set -eu
sha=${1:?merge SHA required}
run_id=${2:?build run ID required}
version=${3:?release version required}
artifact_dir=${4:?artifact directory required}
out=${5:-$artifact_dir/release-manifest.json}
command -v jq >/dev/null 2>&1 || { echo 'jq required' >&2; exit 1; }
test "$(printf '%s' "$sha" | grep -E '^[0-9a-f]{40}$')" = "$sha" || { echo 'invalid merge SHA' >&2; exit 1; }
test "$(printf '%s' "$run_id" | grep -E '^[0-9]+$')" = "$run_id" || { echo 'invalid run ID' >&2; exit 1; }
files=$(find "$artifact_dir" -type f \( -name '*.node' -o -name '*.tgz' -o -name '*.crate' \) -print | sort)
test -n "$files" || { echo 'no release artifacts' >&2; exit 1; }
artifacts=$(printf '%s\n' "$files" | while IFS= read -r f; do [ -n "$f" ] || continue; test -s "$f" || exit 1; sha256=$(sha256sum "$f" | cut -d' ' -f1); jq -cn --arg path "${f#"$artifact_dir"/}" --arg digest "$sha256" '{path:$path,sha256:$digest}'; done | jq -s '.')
jq -n --arg sha "$sha" --arg run "$run_id" --arg version "$version" --argjson artifacts "$artifacts" '{merge_sha:$sha,run_id:($run|tonumber),version:$version,artifacts:$artifacts}' > "$out"
echo "release manifest written: $out"
