#!/bin/sh
set -eu
manifest=${1:?release manifest required}
npm_dir=${2:?npm tarballs directory required}
crate_dir=${3:?crate archives directory required}
approved=${4:?approved merge SHA required}
release=${5:?release SHA required}
script_dir=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
root=$(mktemp -d "${TMPDIR:-/tmp}/fiscalbr-release-inputs.XXXXXX")
trap 'rm -rf "$root"' EXIT HUP INT TERM
mkdir -p "$root/npm" "$root/crate"
cp "$npm_dir"/*.tgz "$root/npm/"
cp "$crate_dir"/*.crate "$root/crate/"
"$script_dir/verify-canonical-manifest.sh" "$manifest" "$root" "$approved" "$release"
