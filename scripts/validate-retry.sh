#!/bin/sh
set -eu

approved_sha=${1:?approved merge SHA required}
run_id=${2:?original run ID required}
payload=${RETRY_PR_JSON-}
test -n "$payload" || { echo 'retry PR metadata unavailable; failing closed' >&2; exit 1; }
command -v jq >/dev/null 2>&1 || { echo 'jq required for retry metadata validation' >&2; exit 1; }
test "$(printf '%s' "$run_id" | grep -E '^[0-9]+$')" = "$run_id" || { echo 'invalid original run ID' >&2; exit 1; }
test "$(printf '%s' "$payload" | jq -r '.merged')" = true || { echo 'retry PR is not merged' >&2; exit 1; }
test "$(printf '%s' "$payload" | jq -r '.base.ref')" = deploy || { echo 'retry PR base is not deploy' >&2; exit 1; }
test "$(printf '%s' "$payload" | jq -r '.head.ref')" = master || { echo 'retry PR head is not master' >&2; exit 1; }
test "$(printf '%s' "$payload" | jq -r '.head.repo.full_name')" = "${GITHUB_REPOSITORY:?repository unavailable}" || { echo 'retry PR is from another repository' >&2; exit 1; }
test "$(printf '%s' "$payload" | jq -r '.merge_commit_sha')" = "$approved_sha" || { echo 'retry SHA differs from merged PR' >&2; exit 1; }
run=${RETRY_RUN_JSON-}
test -n "$run" || { echo 'retry run metadata unavailable; failing closed' >&2; exit 1; }
# Um run de fork poderia expor artefatos com os mesmos nomes.
test "$(printf '%s' "$run" | jq -r '[.id, .path, .event, .head_branch, .head_repository.full_name] | map(tostring) | join(" ")')" = \
  "$run_id .github/workflows/publish.yml pull_request master $GITHUB_REPOSITORY" || { echo 'retry run is not a master-to-deploy publication' >&2; exit 1; }
echo "retry metadata verified for $approved_sha run $run_id"
