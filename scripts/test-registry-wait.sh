#!/bin/sh
# record-remote-integrity e verify-remote-publications esperam os registros
# exibirem as versões, até um limite, e não confundem espera com divergência.
set -eu
root=$(mktemp -d /tmp/fiscalbr-registry-wait.XXXXXX); mkdir "$root/crates" "$root/npm"
pids=''
trap 'kill $pids 2>/dev/null || :; rm -rf "$root"' EXIT HUP INT TERM
. ./scripts/registry.sh
index='{}'; npm='{}'; i=0
for name in $crate_order; do
  printf '%s' "$name" > "$root/crates/$name-0.8.2.crate"
  # Cada crate só aparece na segunda consulta.
  index=$(printf '%s' "$index" | jq --arg n "$name" --arg c "$(sha256sum "$root/crates/$name-0.8.2.crate" | cut -d' ' -f1)" '.[$n] = [{vers:"0.8.2",cksum:$c,lag:1}]')
done
for name in $npm_packages; do
  i=$((i + 1)); mkdir -p "$root/p$i/package"; printf '{"name":"%s","version":"0.8.2"}\n' "$name" > "$root/p$i/package/package.json"
  tar -czf "$root/npm/$i.tgz" -C "$root/p$i" package
  npm=$(printf '%s' "$npm" | jq --arg n "$name" --arg s "$(tarball_integrity "$root/npm/$i.tgz")" '.[$n] = {"0.8.2":$s}')
done
printf '%s' "$index" > "$root/index.json"; printf '%s' "$npm" > "$root/npm.json"
start() {
  SEED_INDEX="$root/index.json" ruby scripts/fake-crates-server.rb "$root/$1-crates" "$root/unused" & pids="$pids $!"
  SEED_NPM="$2" VISIBLE_AFTER="$3" ruby scripts/fake-npm-registry.rb "$root/$1-npm" "$root/unused" & pids="$pids $!"
  while test ! -s "$root/$1-crates" || test ! -s "$root/$1-npm"; do sleep 0.01; done
  export CRATE_INDEX_ENDPOINT="http://127.0.0.1:$(cat "$root/$1-crates")" NPM_REGISTRY_ENDPOINT="http://127.0.0.1:$(cat "$root/$1-npm")"
}
record() { REGISTRY_WAIT_INTERVAL=1 ./scripts/record-remote-integrity.sh 0.8.2 "$(printf 'a%.0s' $(seq 1 40))" "$root/record.json" "$root/crates" "$root/npm" > "$root/log" 2>&1; }

# O npm responde 404 por 3 s, como na primeira release, e depois exibe.
start late "$root/npm.json" 3
REGISTRY_WAIT_TIMEOUT=60 record
grep -q 'waiting for @immensa3g/fiscalbr@0.8.2' "$root/log"; grep -q 'waiting for fiscalbr-xsd@0.8.2' "$root/log"
test "$(jq '(.npm | length) + (.crates | length)' "$root/record.json")" = "$expected_artifact_count"
jq -r '.npm[] | [.name,.version,.integrity] | @tsv' "$root/record.json" > "$root/npm.tsv"
jq -r '.crates[] | [.name,.version,.integrity] | @tsv' "$root/record.json" > "$root/crates.tsv"
./scripts/verify-remote-publications.sh "$root/npm.tsv" "$root/crates.tsv" >/dev/null

# Nunca exibido: falha ao fim do limite.
start never "$root/npm.json" 600
began=$(date +%s); if REGISTRY_WAIT_TIMEOUT=2 record; then exit 1; fi
test "$(($(date +%s) - began))" -lt 15; grep -q 'not visible in the registry in time' "$root/log"

# Conteúdo divergente falha na hora, sem esperar.
jq '."@immensa3g/fiscalbr"["0.8.2"] = "sha512-outro"' "$root/npm.json" > "$root/bad.json"; start divergent "$root/bad.json" 0
began=$(date +%s); if REGISTRY_WAIT_TIMEOUT=600 record; then exit 1; fi
test "$(($(date +%s) - began))" -lt 15; grep -q 'integrity mismatch' "$root/log"
echo 'registry wait tests passed'
