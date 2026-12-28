#!/bin/sh
set -eu
packages='fiscalbr-xsd fiscalbr-core fiscalbr-ibscbs fiscalbr-crypto fiscalbr-sefaz fiscalbr-cte fiscalbr-mdfe fiscalbr-nfse fiscalbr-nfse-mun fiscalbr-nfse-via fiscalbr'
dry_run=${DRY_RUN-true}
for package in $packages; do
  if [ "$dry_run" = true ]; then
    cargo publish --dry-run --allow-dirty -p "$package"
  else
    cargo publish -p "$package"
  fi
done
