#!/bin/sh
set -eu
root=$(mktemp -d /tmp/fiscalbr-npm-http.XXXXXX); mkdir "$root/pkgs"
for i in 1 2 3 4 5 6 7; do mkdir -p "$root/p$i/package"; printf '{"name":"@scope/p%d","version":"0.8.1"}\n' "$i" > "$root/p$i/package/package.json"; printf 'payload-%s\n' "$i" > "$root/p$i/package/file"; tar -czf "$root/pkgs/$i.tgz" -C "$root/p$i" package; done
port="$root/port"; digests="$root/digests"; ruby scripts/fake-npm-registry.rb "$port" "$digests" 7 & server=$!; while test ! -s "$port"; do sleep 0.01; done
userconfig="$root/npmrc"; printf '//127.0.0.1:%s/:_authToken=fake-token\n' "$(cat "$port")" > "$userconfig"; chmod 600 "$userconfig"
for tgz in "$root/pkgs"/*.tgz; do npm_config_userconfig="$userconfig" npm publish "$tgz" --registry "http://127.0.0.1:$(cat "$port")" --ignore-scripts >/dev/null; done
wait "$server"; find "$root/pkgs" -type f -exec sha256sum {} + | awk '{print $1}' | sort > "$root/expected"; sort "$digests" > "$root/actual"; diff -u "$root/expected" "$root/actual"
echo 'npm HTTP publish payload tests passed'
