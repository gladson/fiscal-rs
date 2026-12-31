#!/bin/sh
set -eu
dir=${1:?crate archive directory required}
metadata_dir=${2:?crate metadata directory required}
endpoint=${CRATE_PUBLISH_ENDPOINT-}
index_timeout=${CRATE_INDEX_TIMEOUT-600}
index_interval=${CRATE_INDEX_INTERVAL-5}
test -n "$endpoint" || { echo 'crate publish endpoint unavailable; refusing partial release' >&2; exit 78; }
test -n "${CRATE_INDEX_ENDPOINT-}" || { echo 'crate index endpoint unavailable; refusing partial release' >&2; exit 78; }
. "$(dirname "$0")/registry.sh"

work=$(mktemp -d /tmp/cargo-publish.XXXXXX)
trap 'rm -rf "$work"' EXIT
frame="$work/frame"; config="$work/config"; response="$work/response"
(umask 077; printf 'header = "Authorization: Bearer %s"\n' "${CARGO_REGISTRY_TOKEN:?token missing}" > "$config")

# Define archive, version e digest do pacote.
load_archive() {
  archive=$(find "$dir" -maxdepth 1 -type f -name "$1-[0-9]*.crate")
  test -n "$archive" || { echo "missing crate archive: $1" >&2; exit 1; }
  test "$(printf '%s\n' "$archive" | wc -l | tr -d ' ')" = 1 || { echo "ambiguous crate archive: $1" >&2; exit 1; }
  test -s "$archive" || { echo "empty crate archive: $1" >&2; exit 1; }
  version=$(basename "$archive" .crate); version=${version#"$1-"}
  digest=$(sha256sum "$archive" | cut -d' ' -f1)
}

# Valida todos os crates antes do primeiro upload: publicação no crates.io é irreversível.
for package in $crate_order; do
  load_archive "$package"
  test -s "$metadata_dir/$package.json" || { echo "missing Cargo metadata: $package" >&2; exit 1; }
  remote=$(crate_checksum "$package" "$version")
  test -z "$remote" || test "$remote" = "$digest" || { echo "divergent remote crate: $package@$version" >&2; exit 1; }
done

for package in $crate_order; do
  load_archive "$package"
  remote=$(crate_checksum "$package" "$version")
  if [ "$remote" = "$digest" ]; then
    echo "already published: $package@$version"
    continue
  fi
  ruby scripts/cargo-publish-frame.rb "$metadata_dir/$package.json" "$archive" > "$frame"
  # O limite de crates novos é de 5 seguidos e depois 1 a cada 10 minutos. O
  # --retry do curl trata o 429 como transitório e respeita o Retry-After.
  code=$(curl --fail-with-body --silent --show-error --retry 5 --config "$config" -A "$registry_user_agent" -X PUT -o "$response" -w '%{http_code}' \
    -H 'Content-Type: application/octet-stream' -H 'Accept: application/json' \
    --data-binary "@$frame" "$endpoint/api/v1/crates/new") || :
  case "$code" in 200|201) :;; *) echo "crate publish rejected ($code): $package@$version digest=$digest" >&2; cat "$response" >&2 || :; exit 1;; esac
  waited=0
  until remote=$(crate_checksum "$package" "$version") && test -n "$remote"; do
    test "$waited" -lt "$index_timeout" || { echo "crate not indexed after ${index_timeout}s: $package@$version" >&2; exit 1; }
    sleep "$index_interval"; waited=$((waited + index_interval))
  done
  test "$remote" = "$digest" || { echo "indexed checksum mismatch: $package@$version" >&2; exit 1; }
  echo "published and indexed: $package@$version"
done
echo 'exact crate archives submitted'
