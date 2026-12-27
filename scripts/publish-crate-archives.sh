#!/bin/sh
set -eu
dir=${1:?crate archive directory required}
endpoint=${CRATE_PUBLISH_ENDPOINT-}
metadata_dir=${2:?crate metadata directory required}
test -n "$endpoint" || { echo 'crate publish endpoint unavailable; refusing partial release' >&2; exit 78; }
for package in fiscalbr-core fiscalbr-crypto fiscalbr-xsd fiscalbr-sefaz fiscalbr-cte fiscalbr-mdfe fiscalbr-nfse fiscalbr-nfse-mun fiscalbr; do
  if [ "$package" = fiscalbr ]; then
    archive=$(find "$dir" -maxdepth 1 -type f -name 'fiscalbr-*.crate' | grep -E '/fiscalbr-[0-9]' | head -n 1 || :)
  else
    archive=$(find "$dir" -maxdepth 1 -type f -name "$package-*.crate" | head -n 1)
  fi
  test -n "$archive" || { echo "missing crate archive: $package" >&2; exit 1; }
  test -s "$archive" || exit 1
  package=$(basename "$archive" | sed -E 's/-[0-9].*\.crate$//')
  metadata="$metadata_dir/$package.json"
  test -s "$metadata" || { echo "missing Cargo metadata: $package" >&2; exit 1; }
  digest=$(sha256sum "$archive" | cut -d' ' -f1)
  frame=$(mktemp /tmp/cargo-publish-frame.XXXXXX); config=$(mktemp /tmp/cargo-publish-config.XXXXXX)
  trap 'rm -f "$frame" "$config"' EXIT
  ruby scripts/cargo-publish-frame.rb "$metadata" "$archive" > "$frame"
  chmod 600 "$config"
  printf 'header = "Authorization: Bearer %s"\n' "${CARGO_REGISTRY_TOKEN:?token missing}" > "$config"
  code=$(curl --fail --silent --show-error --retry 2 --config "$config" -X PUT -o /dev/null -w '%{http_code}' \
    -H 'Content-Type: application/octet-stream' -H 'Accept: application/json' \
    --data-binary "@$frame" "$endpoint/api/v1/crates/new")
  rm -f "$frame" "$config"
  case "$code" in 200|201) :;; *) echo "crate publish rejected ($code): $package digest=$digest" >&2; exit 1;; esac
done
echo 'exact crate archives submitted'
