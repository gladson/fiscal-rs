#!/bin/sh
set -eu
json='{"merged":true,"base":{"ref":"deploy"},"head":{"ref":"master","repo":{"full_name":"gladson/fiscal-rs"}},"merge_commit_sha":"abc123"}'
if GITHUB_REPOSITORY=gladson/fiscal-rs RETRY_PR_JSON="$json" ./scripts/validate-retry.sh abc123 123 >/dev/null; then :; else exit 1; fi
for bad in '{"merged":false}' '{"merged":true,"base":{"ref":"master"}}'; do
  if GITHUB_REPOSITORY=gladson/fiscal-rs RETRY_PR_JSON="$bad" ./scripts/validate-retry.sh abc123 123; then exit 1; fi
done
if GITHUB_REPOSITORY=gladson/fiscal-rs RETRY_PR_JSON="$json" ./scripts/validate-retry.sh def456 123; then exit 1; fi
if GITHUB_REPOSITORY=gladson/fiscal-rs RETRY_PR_JSON="$json" ./scripts/validate-retry.sh abc123 12x; then exit 1; fi
echo 'retry validation tests passed'
