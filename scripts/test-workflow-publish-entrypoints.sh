#!/bin/sh
set -eu
root=$(mktemp -d /tmp/fiscalbr-workflow-entrypoints.XXXXXX)
crate_server=''
trap 'test -z "$crate_server" || kill "$crate_server" 2>/dev/null || :; rm -rf "$root"' EXIT HUP INT TERM
mkdir -p "$root/npm" "$root/crate" "$root/meta" "$root/files/npm" "$root/files/crate"
names='fiscalbr fiscalbr-linux-x64-gnu fiscalbr-linux-arm64-gnu fiscalbr-win32-x64-msvc'
i=0
for name in $names; do
  i=$((i + 1)); d="$root/pkg$i"; mkdir -p "$d/package"
  printf '{"name":"@immensa3g/%s","version":"0.8.1"}\n' "$name" > "$d/package/package.json"
  printf 'npm payload %s\n' "$name" > "$d/package/index.js"
  tar -czf "$root/npm/$name-0.8.1.tgz" -C "$d" package
done
for name in fiscalbr-core fiscalbr-ibscbs fiscalbr-crypto fiscalbr-sefaz fiscalbr-xsd fiscalbr-cte fiscalbr-mdfe fiscalbr-nfse fiscalbr-nfse-mun fiscalbr-nfse-via fiscalbr; do
  printf 'crate payload %s\n' "$name" > "$root/crate/$name-0.8.1.crate"
  printf '{"name":"%s","vers":"0.8.1"}\n' "$name" > "$root/meta/$name.json"
done
approved=$(printf 'a%.0s' $(seq 1 40)); release=$(printf 'b%.0s' $(seq 1 40))
./scripts/write-canonical-manifest.sh "$approved" "$release" 0.8.1 "$root/npm" "$root/crate" "$root/manifest.json"
cp "$root/npm"/* "$root/files/npm/"; cp "$root/crate"/* "$root/files/crate/"
./scripts/verify-release-inputs.sh "$root/manifest.json" "$root/files/npm" "$root/files/crate" "$approved" "$release"
port="$root/crate-port"; digests="$root/crate-digests"
ruby scripts/fake-crates-server.rb "$port" "$digests" & crate_server=$!
while test ! -s "$port"; do sleep 0.01; done
printf altered >> "$root/files/npm/fiscalbr-0.8.1.tgz"
if ./scripts/verify-release-inputs.sh "$root/manifest.json" "$root/files/npm" "$root/files/crate" "$approved" "$release"; then
  echo 'mutated artifact was accepted' >&2; exit 1
fi
test ! -s "$digests"
cp "$root/npm/fiscalbr-0.8.1.tgz" "$root/files/npm/fiscalbr-0.8.1.tgz"
crate_url="http://127.0.0.1:$(cat "$port")"
CRATE_PUBLISH_ENDPOINT="$crate_url" CRATE_INDEX_ENDPOINT="$crate_url" CARGO_REGISTRY_TOKEN=test-token \
  ./scripts/publish-crate-archives.sh "$root/crate" "$root/meta"
kill "$crate_server"; wait "$crate_server" 2>/dev/null || :; crate_server=''
test "$(wc -l < "$digests" | tr -d ' ')" = 11

npm_port="$root/npm-port"; npm_digests="$root/npm-digests"
ruby scripts/fake-npm-registry.rb "$npm_port" "$npm_digests" 4 & npm_server=$!
while test ! -s "$npm_port"; do sleep 0.01; done
userconfig="$root/npmrc"; printf '//127.0.0.1:%s/:_authToken=fake-token\n' "$(cat "$npm_port")" > "$userconfig"; chmod 600 "$userconfig"
cd "$root/files/npm"
for tarball in *.tgz; do
  if test "$(tar -xOf "$tarball" package/package.json | jq -r .name)" != '@immensa3g/fiscalbr'; then
    npm_config_userconfig="$userconfig" npm publish "$tarball" --registry "http://127.0.0.1:$(cat "$npm_port")" --ignore-scripts >/dev/null
  fi
done
for tarball in *.tgz; do
  if test "$(tar -xOf "$tarball" package/package.json | jq -r .name)" = '@immensa3g/fiscalbr'; then
    npm_config_userconfig="$userconfig" npm publish "$tarball" --registry "http://127.0.0.1:$(cat "$npm_port")" --ignore-scripts >/dev/null
  fi
done
wait "$npm_server"
test "$(wc -l < "$npm_digests" | tr -d ' ')" = 4
echo 'workflow publish entrypoint integration passed: 15 uploads and pre-upload mutation rejection'
