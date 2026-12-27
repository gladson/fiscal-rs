#!/bin/sh
set -eu
root=$(mktemp -d /tmp/fiscalbr-crate-publish.XXXXXX); mkdir "$root/src" "$root/meta"
for p in fiscalbr-core fiscalbr-crypto fiscalbr-xsd fiscalbr-sefaz fiscalbr-cte fiscalbr-mdfe fiscalbr-nfse fiscalbr-nfse-mun fiscalbr; do printf 'crate-%s\n' "$p" > "$root/src/$p-0.1.0.crate"; printf '{"name":"%s","vers":"0.1.0"}\n' "$p" > "$root/meta/$p.json"; done
port_file="$root/port"; digest_file="$root/digests"; ruby scripts/fake-crates-server.rb "$port_file" "$digest_file" 9 & server=$!
while test ! -s "$port_file"; do sleep 0.01; done
CRATE_PUBLISH_ENDPOINT="http://127.0.0.1:$(cat "$port_file")" CARGO_REGISTRY_TOKEN=test-token ./scripts/publish-crate-archives.sh "$root/src" "$root/meta"
wait "$server"
find "$root/src" -name '*.crate' -exec sha256sum {} + | awk '{print $1}' | sort > "$root/expected"
sort "$root/digests" > "$root/actual"; diff -u "$root/expected" "$root/actual"
if ./scripts/publish-crate-archives.sh "$root/src" "$root/meta"; then exit 1; fi
port_file="$root/fail-port"; digest_file="$root/fail-digests"; FAIL_CODE=500 ruby scripts/fake-crates-server.rb "$port_file" "$digest_file" 3 & bad_server=$!
while test ! -s "$port_file"; do sleep 0.01; done
if CRATE_PUBLISH_ENDPOINT="http://127.0.0.1:$(cat "$port_file")" CARGO_REGISTRY_TOKEN=test-token ./scripts/publish-crate-archives.sh "$root/src" "$root/meta"; then exit 1; fi
wait "$bad_server" || :
echo 'exact Cargo framed payload tests passed'
