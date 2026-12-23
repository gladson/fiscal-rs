#!/bin/sh
set -eu
root=$(mktemp -d /tmp/fiscalbr-crate-publish.XXXXXX); mkdir "$root/src" "$root/sink"
for p in fiscalbr-core fiscalbr-crypto fiscalbr-xsd fiscalbr-sefaz fiscalbr-cte fiscalbr-mdfe fiscalbr-nfse fiscalbr-nfse-mun fiscalbr; do printf 'crate-%s\n' "$p" > "$root/src/$p-0.1.0.crate"; done
FILE_SINK="$root/sink" CRATE_PUBLISH_ENDPOINT=fixture ./scripts/publish-crate-archives.sh "$root/src"
for f in "$root/src"/*.crate; do test "$(sha256sum "$f" | cut -d' ' -f1)" = "$(sha256sum "$root/sink/$(basename "$f")" | cut -d' ' -f1)"; done
if ./scripts/publish-crate-archives.sh "$root/src"; then exit 1; fi
echo 'exact crate payload tests passed'
