#!/bin/sh
# Publica os tarballs npm de $1: `platforms` (os três binários) ou `root` (o
# pacote principal, que depende deles). Pula o que já está publicado.
set -eu
dir=$(CDPATH= cd -- "${1:?npm tarballs directory required}" && pwd)
kind=${2:?platforms or root required}
case "$kind" in platforms|root) :;; *) echo "unknown npm package kind: $kind" >&2; exit 64;; esac
script_dir=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
. "$script_dir/registry.sh"
"$script_dir/verify-npm-tarballs.sh" "$dir" 4
log=$(mktemp /tmp/npm-publish.XXXXXX)
trap 'rm -f "$log"' EXIT HUP INT TERM

load_tarball() {
  name=$(tar -xOf "$1" package/package.json | jq -r .name)
  version=$(tar -xOf "$1" package/package.json | jq -r .version)
  remote=$(npm_integrity "$name" "$version")
}

# Valida os quatro antes do primeiro upload: uma versão npm não pode ser refeita.
for tarball in "$dir"/*.tgz; do
  load_tarball "$tarball"
  test -z "$remote" || test "$remote" = "$(tarball_integrity "$tarball")" || { echo "divergent remote package: $name@$version" >&2; exit 1; }
done

for tarball in "$dir"/*.tgz; do
  load_tarball "$tarball"
  if [ "$name" = '@immensa3g/fiscalbr' ]; then test "$kind" = root || continue; else test "$kind" = platforms || continue; fi
  if [ -n "$remote" ]; then echo "already published: $name@$version"; continue; fi
  # $tarball é absoluto: `dir/x.tgz` seria lido pelo npm como repositório GitHub.
  if npm publish "$tarball" --registry "$npm_registry" --access public --provenance="${NPM_PROVENANCE-true}" > "$log" 2>&1; then
    cat "$log"; echo "published: $name@$version"
  elif grep -qiE 'previously published|EPUBLISHCONFLICT' "$log"; then
    # Aceito antes, mas ainda não visível; record-integrity espera e compara.
    echo "already accepted by npm: $name@$version"
  else
    cat "$log" >&2; echo "npm publish failed: $name@$version" >&2; exit 1
  fi
done
