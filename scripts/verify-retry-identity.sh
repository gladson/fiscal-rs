#!/bin/sh
# Confere que manifesto e plano descrevem a mesma release do merge aprovado e
# imprime o SHA dela.
set -eu
manifest=${1:?canonical manifest required}
plan=${2:?publication plan required}
approved=${3:?approved merge SHA required}
test "$(jq -r .approvedMergeSHA "$manifest")" = "$approved" || { echo 'manifest approved SHA mismatch' >&2; exit 1; }
release=$(jq -r '.releaseSHA // empty' "$manifest")
test -n "$release" || { echo 'manifest release SHA missing' >&2; exit 1; }
test "$(jq -r .release_sha "$plan")" = "$release" || { echo 'publication plan release SHA mismatch' >&2; exit 1; }
test "$(jq -r .version "$plan")" = "$(jq -r .version "$manifest")" || { echo 'publication plan version mismatch' >&2; exit 1; }
printf '%s\n' "$release"
