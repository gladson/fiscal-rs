#!/bin/sh
set -eu
json='{"merged":true,"base":{"ref":"deploy"},"head":{"ref":"master","repo":{"full_name":"gladson/fiscal-rs"}},"merge_commit_sha":"abc123"}'
run='{"id":123,"path":".github/workflows/publish.yml","event":"pull_request","head_branch":"master","head_repository":{"full_name":"gladson/fiscal-rs"}}'
export RETRY_RUN_JSON="$run"
if GITHUB_REPOSITORY=gladson/fiscal-rs RETRY_PR_JSON="$json" ./scripts/validate-retry.sh abc123 123 >/dev/null; then :; else exit 1; fi
for bad in '{"merged":false}' '{"merged":true,"base":{"ref":"master"}}'; do
  if GITHUB_REPOSITORY=gladson/fiscal-rs RETRY_PR_JSON="$bad" ./scripts/validate-retry.sh abc123 123; then exit 1; fi
done
if GITHUB_REPOSITORY=gladson/fiscal-rs RETRY_PR_JSON="$json" ./scripts/validate-retry.sh def456 123; then exit 1; fi
if GITHUB_REPOSITORY=gladson/fiscal-rs RETRY_PR_JSON="$json" ./scripts/validate-retry.sh abc123 12x; then exit 1; fi
for bad in '.head_repository.full_name="fork/fiscal-rs"' '.path=".github/workflows/ci.yml"' '.head_branch="outra"' '.id=9'; do
  if GITHUB_REPOSITORY=gladson/fiscal-rs RETRY_PR_JSON="$json" RETRY_RUN_JSON=$(printf '%s' "$run" | jq -c "$bad") ./scripts/validate-retry.sh abc123 123; then exit 1; fi
done
if GITHUB_REPOSITORY=gladson/fiscal-rs RETRY_PR_JSON="$json" RETRY_RUN_JSON='' ./scripts/validate-retry.sh abc123 123; then exit 1; fi
echo 'retry validation tests passed'
