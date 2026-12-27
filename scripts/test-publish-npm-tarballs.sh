#!/bin/sh
set -eu
root=$(mktemp -d /tmp/fiscalbr-npm-publish.XXXXXX); mkdir "$root/pkgs"
server=''
trap 'test -z "$server" || kill "$server" 2>/dev/null || :; rm -rf "$root"' EXIT HUP INT TERM
. ./scripts/registry.sh
i=0
for name in $npm_packages; do
  i=$((i + 1)); mkdir -p "$root/p$i/package"
  printf '{"name":"%s","version":"0.8.2"}\n' "$name" > "$root/p$i/package/package.json"
  tar -czf "$root/pkgs/$i.tgz" -C "$root/p$i" package
done
start() {
  test -z "$server" || { kill "$server"; wait "$server" 2>/dev/null || :; }
  digests="$root/$1-digests"; : > "$digests"
  ruby scripts/fake-npm-registry.rb "$root/$1-port" "$digests" & server=$!
  while test ! -s "$root/$1-port"; do sleep 0.01; done
  NPM_REGISTRY_ENDPOINT="http://127.0.0.1:$(cat "$root/$1-port")"; export NPM_REGISTRY_ENDPOINT
  printf '//127.0.0.1:%s/:_authToken=fake-token\n' "$(cat "$root/$1-port")" > "$root/npmrc"
}
uploads() { wc -l < "$digests" | tr -d ' '; }
export npm_config_userconfig="$root/npmrc" NPM_PROVENANCE=false
publish() { ./scripts/publish-npm-tarballs.sh "$root/pkgs" "$1" > "$root/log" 2>&1; }

start plain
publish platforms; test "$(uploads)" = 3
# O pacote raiz não sai junto com as plataformas.
grep -q "$(sha256sum "$root/pkgs/1.tgz" | cut -d' ' -f1)" "$digests" && exit 1
publish root; test "$(uploads)" = 4
publish platforms; test "$(grep -c '^already published' "$root/log")" = 3
publish root; test "$(uploads)" = 4

# Aceito mas ainda invisível: o 403 do npm não derruba a reexecução.
export VISIBLE_AFTER=600; start hidden; unset VISIBLE_AFTER
publish platforms; publish platforms
test "$(grep -c '^already accepted by npm' "$root/log")" = 3; test "$(uploads)" = 3

# Mesma versão com outro conteúdo impede qualquer upload.
echo '{"@immensa3g/fiscalbr":{"0.8.2":"sha512-outro"}}' > "$root/seed.json"
export SEED_NPM="$root/seed.json"; start divergent; unset SEED_NPM
if publish platforms; then exit 1; fi
grep -q 'divergent remote package' "$root/log"; test "$(uploads)" = 0
echo 'idempotent npm publish tests passed'
