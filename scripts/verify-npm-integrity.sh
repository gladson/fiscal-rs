#!/bin/sh
set -eu

package=${1:?package name required}
version=${2:?version required}
expected=${3:?expected dist.integrity required}
actual=${NPM_VIEW_OUTPUT-}
if [ -z "$actual" ]; then
  actual=$(npm view "$package@$version" dist.integrity --json)
fi
actual=$(printf '%s' "$actual" | tr -d '\r\n"')
test -n "$actual" || { echo "missing remote integrity for $package@$version" >&2; exit 1; }
test "$actual" = "$expected" || {
  echo "remote integrity mismatch for $package@$version" >&2
  exit 1
}
echo "remote integrity verified: $package@$version"
