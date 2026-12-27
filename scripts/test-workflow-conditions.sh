#!/bin/sh
set -eu
workflow=${1:-.github/workflows/publish.yml}
simulate() { ruby scripts/simulate-workflow-jobs.rb "$workflow" "$@"; }
expect() { printf '%s\n' "$jobs" | grep -qx "$1 $2" || { echo "$context: expected $1 $2" >&2; printf '%s\n' "$jobs" >&2; exit 1; }; }
context='merged PR'; jobs=$(simulate pull_request)
for job in release-ci publish-crates publish-platforms publish-root record-integrity verify-release tag-release sync-version-master; do expect "$job" success; done
for job in retry-guard retry-publish; do expect "$job" skipped; done
context='retry'; jobs=$(simulate workflow_dispatch)
for job in retry-guard retry-publish record-integrity verify-release tag-release; do expect "$job" success; done
for job in version-commit package-crates publish-crates publish-root sync-version-master; do expect "$job" skipped; done
# Nada é publicado, registrado ou marcado depois de uma falha.
context='release CI failure'; jobs=$(simulate pull_request release-ci)
for job in build publish-crates publish-platforms publish-root record-integrity verify-release tag-release; do expect "$job" skipped; done
context='npm failure'; jobs=$(simulate pull_request publish-root)
for job in record-integrity verify-release tag-release; do expect "$job" skipped; done
context='integrity failure'; jobs=$(simulate pull_request record-integrity)
for job in verify-release tag-release; do expect "$job" skipped; done
context='retry failure'; jobs=$(simulate workflow_dispatch retry-publish)
for job in record-integrity verify-release tag-release; do expect "$job" skipped; done
echo 'workflow job condition tests passed'
