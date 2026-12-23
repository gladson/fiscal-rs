#!/bin/sh
set -eu
publish=.github/workflows/publish.yml
if grep -Eq '^  push:' "$publish"; then echo 'publish workflow has push trigger' >&2; exit 1; fi
grep -q 'github.event.pull_request.merged == true' "$publish"
grep -q 'github.event.pull_request.base.ref == '\''deploy'\''' "$publish"
grep -q 'github.event.pull_request.head.ref == '\''master'\''' "$publish"
grep -q 'github.event_name == '\''workflow_dispatch'\''' "$publish"
if grep -Eq 'CARGO_REGISTRY_TOKEN|NPM_TOKEN|NODE_AUTH_TOKEN' .github/workflows/ci.yml .github/workflows/release-plz.yml; then
  echo 'CI/release-plz exposes registry credentials' >&2; exit 1
fi
grep -q 'CARGO_REGISTRY_TOKEN' "$publish"
grep -q 'NPM_TOKEN' "$publish"
echo 'workflow safety gates passed: no push publisher, PR publish requires merged master->deploy, CI has no registry credentials'
