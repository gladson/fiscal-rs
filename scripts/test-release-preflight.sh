#!/bin/sh
set -eu

root=$(mktemp -d /tmp/fiscalbr-preflight-test.XXXXXX)
mkdir -p "$root/artifacts"
for target in linux-x64-gnu linux-arm64-gnu darwin-x64 darwin-arm64 win32-x64-msvc win32-arm64-msvc; do
  cp "$(command -v sh)" "$root/artifacts/fiscal.$target.node"
done
./scripts/verify-artifacts.sh "$root/artifacts" 6
sha256sum "$root/artifacts"/*.node | sed 's#  .*fiscal#  fiscal#' > "$root/manifest"
./scripts/verify-artifacts.sh "$root/artifacts" 6 "$root/manifest"
if sed '1s/./0/' "$root/manifest" > "$root/bad" && ./scripts/verify-artifacts.sh "$root/artifacts" 6 "$root/bad"; then
  echo 'integrity divergence unexpectedly accepted' >&2
  exit 1
fi
if ./scripts/verify-artifacts.sh "$root/artifacts" 7; then
  echo 'partial matrix unexpectedly accepted' >&2
  exit 1
fi
truncate -s 0 "$root/artifacts/fiscal.linux-x64-gnu.node"
if ./scripts/verify-artifacts.sh "$root/artifacts" 6; then
  echo 'empty artifact unexpectedly accepted' >&2
  exit 1
fi
echo 'release preflight tests passed'
