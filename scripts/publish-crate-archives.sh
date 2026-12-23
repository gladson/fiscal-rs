#!/bin/sh
set -eu
dir=${1:?crate archive directory required}
endpoint=${CRATE_PUBLISH_ENDPOINT-}
test -n "$endpoint" || { echo 'crate publish endpoint unavailable; refusing partial release' >&2; exit 78; }
for package in fiscalbr-core fiscalbr-crypto fiscalbr-xsd fiscalbr-sefaz fiscalbr-cte fiscalbr-mdfe fiscalbr-nfse fiscalbr-nfse-mun fiscalbr; do
  if [ "$package" = fiscalbr ]; then
    archive=$(find "$dir" -maxdepth 1 -type f -name 'fiscalbr-*.crate' | grep -E '/fiscalbr-[0-9]' | head -n 1 || :)
  else
    archive=$(find "$dir" -maxdepth 1 -type f -name "$package-*.crate" | head -n 1)
  fi
  test -n "$archive" || { echo "missing crate archive: $package" >&2; exit 1; }
  test -s "$archive" || exit 1
  if [ -n "${FILE_SINK-}" ]; then
    mkdir -p "$FILE_SINK"; cp "$archive" "$FILE_SINK/"
  else
    curl --fail --silent --show-error --retry 2 -H "Authorization: Bearer ${CARGO_REGISTRY_TOKEN:?token missing}" --data-binary "@$archive" "$endpoint/$(basename "$archive")" >/dev/null
  fi
done
echo 'exact crate archives submitted'
