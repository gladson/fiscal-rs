#!/bin/sh
set -eu
root=$(mktemp -d /tmp/fiscalbr-tarballs.XXXXXX)
mkdir -p "$root/package"
printf '{"name":"fixture"}\n' > "$root/package/package.json"
tar -czf "$root/one.tgz" -C "$root" package
cp "$root/one.tgz" "$root/two.tgz"
if ./scripts/verify-npm-tarballs.sh "$root" 7; then exit 1; fi
for i in 3 4 5 6 7; do cp "$root/one.tgz" "$root/$i.tgz"; done
./scripts/verify-npm-tarballs.sh "$root" 7
truncate -s 0 "$root/7.tgz"
if ./scripts/verify-npm-tarballs.sh "$root" 7; then exit 1; fi
echo 'npm tarball tests passed'
