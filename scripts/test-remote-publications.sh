#!/bin/sh
set -eu
root=$(mktemp -d /tmp/fiscalbr-remote-fixture.XXXXXX)
printf '@immensa3g/fiscalbr\t0.8.1\tsha-good\n' > "$root/npm"
printf 'fiscalbr\t0.8.1\tcrate-sha-good\n' > "$root/crates"
export REMOTE_NPM_JSON='{"@immensa3g/fiscalbr@0.8.1":"sha-good"}'
export REMOTE_CRATES_JSON='{"fiscalbr@0.8.1":"crate-sha-good"}'
./scripts/verify-remote-publications.sh "$root/npm" "$root/crates"
if REMOTE_CRATES_JSON='{"fiscalbr@0.8.1":"0.8.1"}' ./scripts/verify-remote-publications.sh "$root/npm" "$root/crates"; then exit 1; fi
if REMOTE_NPM_JSON='{"@immensa3g/fiscalbr@0.8.1":"sha-bad"}' ./scripts/verify-remote-publications.sh "$root/npm" "$root/crates"; then exit 1; fi
if REMOTE_CRATES_JSON='{}' ./scripts/verify-remote-publications.sh "$root/npm" "$root/crates"; then exit 1; fi
echo 'remote publication tests passed'
