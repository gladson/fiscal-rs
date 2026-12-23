#!/bin/sh
set -eu
manifest=${1:?canonical manifest required}
plan=${2:?publication plan required}
integrity=${3:?remote integrity required}
approved=${4:?approved merge SHA required}
run_id=${5:?original run ID required}
test "$(jq -r .approvedMergeSHA "$manifest")" = "$approved" || { echo 'manifest approved SHA mismatch' >&2; exit 1; }
release=$(jq -r .releaseSHA "$manifest")
test "$release" != null && test -n "$release" || { echo 'manifest release SHA missing' >&2; exit 1; }
test "$(jq -r .release_sha "$plan")" = "$release" || { echo 'publication plan release SHA mismatch' >&2; exit 1; }
test "$(jq -r .approvedMergeSHA "$integrity")" = "$approved" || { echo 'integrity approved SHA mismatch' >&2; exit 1; }
test "$(jq -r .releaseSHA "$integrity")" = "$release" || { echo 'integrity release SHA mismatch' >&2; exit 1; }
test "$(jq -r .run_id "$integrity")" = "$run_id" || { echo 'integrity artifact run mismatch' >&2; exit 1; }
echo "retry identity verified: $approved -> $release run $run_id"
