#!/bin/sh
set -eu
root=$(mktemp -d /tmp/fiscalbr-crate-publish.XXXXXX); mkdir "$root/src" "$root/meta"
server=''
trap 'test -z "$server" || kill "$server" 2>/dev/null || :; rm -rf "$root"' EXIT HUP INT TERM
# Dependências reais do workspace: o servidor recusa um crate enviado antes delas.
cargo metadata --no-deps --format-version 1 > "$root/workspace.json"
for p in fiscalbr-core fiscalbr-ibscbs fiscalbr-crypto fiscalbr-xsd fiscalbr-sefaz fiscalbr-cte fiscalbr-mdfe fiscalbr-nfse fiscalbr-nfse-mun fiscalbr-nfse-via fiscalbr; do
  printf 'crate-%s\n' "$p" > "$root/src/$p-0.1.0.crate"
  jq --arg p "$p" '.packages[] | select(.name == $p) | {name,vers:"0.1.0",deps:(.dependencies | map({name}))}' "$root/workspace.json" > "$root/meta/$p.json"
done
find "$root/src" -name '*.crate' -exec sha256sum {} + | awk '{print $1}' | sort > "$root/expected"

start_server() {
  test -z "$server" || { kill "$server"; wait "$server" 2>/dev/null || :; }
  port_file="$root/$1-port"; digest_file="$root/$1-digests"; : > "$digest_file"
  ruby scripts/fake-crates-server.rb "$port_file" "$digest_file" & server=$!
  while test ! -s "$port_file"; do sleep 0.01; done
  url="http://127.0.0.1:$(cat "$port_file")"
}
publish() {
  CRATE_PUBLISH_ENDPOINT="$url" CRATE_INDEX_ENDPOINT="$url" CRATE_INDEX_INTERVAL=1 CRATE_INDEX_TIMEOUT="${timeout-5}" CARGO_REGISTRY_TOKEN=test-token \
    ./scripts/publish-crate-archives.sh "$root/src" "$root/meta"
}

if CARGO_REGISTRY_TOKEN=test-token ./scripts/publish-crate-archives.sh "$root/src" "$root/meta"; then exit 1; fi

# Índice atrasado e 429 após o quinto crate novo, como no crates.io.
export INDEX_LAG=1 LIMIT_AFTER=5; start_server ok; unset INDEX_LAG LIMIT_AFTER
publish
sort "$digest_file" | diff -u "$root/expected" -
# Reexecução com os mesmos artefatos não reenvia nada.
publish | grep -c '^already published' | grep -qx 11
test "$(wc -l < "$digest_file" | tr -d ' ')" = 11

# Versão já publicada com outro conteúdo impede qualquer upload.
printf '{"fiscalbr":[{"vers":"0.1.0","cksum":"different"}]}' > "$root/seed.json"
export SEED_INDEX="$root/seed.json"; start_server divergent; unset SEED_INDEX
if publish; then exit 1; fi
test ! -s "$digest_file"

# Crate aceito mas nunca indexado interrompe a sequência.
export INDEX_LAG=1000; start_server unindexed; unset INDEX_LAG
if timeout=1 publish; then exit 1; fi
test "$(wc -l < "$digest_file" | tr -d ' ')" = 1

export FAIL_CODE=400; start_server fail; unset FAIL_CODE
if publish; then exit 1; fi
test ! -s "$digest_file"
echo 'exact Cargo framed payload tests passed'
