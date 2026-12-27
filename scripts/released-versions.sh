#!/bin/sh
# Lista, uma por linha, as versões da fachada que já não podem ser reutilizadas:
# tags v*, crate fiscalbr e os quatro pacotes npm (inclusive despublicados, que o
# npm mantém em `time`). Falha se algum registro não responder.
set -eu
. "$(dirname "$0")/registry.sh"
tags=$(git tag --list 'v*' | sed 's/^v//')
crates=$(crate_entries fiscalbr)
crates=$(printf '%s' "$crates" | jq -r .vers)
npm=''
for name in $npm_packages; do
  packument=$(npm_packument "$name")
  npm="$npm
$(printf '%s' "$packument" | jq -r '((.versions // {}) + (.time // {})) | keys[]')"
done
printf '%s\n%s\n%s\n' "$tags" "$crates" "$npm" | grep -E '^[0-9]+\.[0-9]+\.[0-9]+$' | sort -u || :
