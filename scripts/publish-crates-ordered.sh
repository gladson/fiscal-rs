#!/bin/sh
set -eu
script_dir=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
. "$script_dir/registry.sh"
dry_run=${DRY_RUN-true}
for package in $crate_order; do
  if [ "$dry_run" = true ]; then
    cargo publish --dry-run --allow-dirty -p "$package"
  else
    cargo publish -p "$package"
  fi
done
