#!/bin/sh
# Reúne os crates da release. Um crate já publicado e inalterado entra com o
# arquivo do próprio crates.io: reempacotá-lo mudaria o digest, pois o SHA do git
# faz parte do arquivo. Os demais são empacotados e verificados em uma única
# invocação do cargo (>= 1.90), que resolve por um registro local temporário as
# dependências internas ainda não publicadas.
set -eu
out=${1:?crate output directory required}
script_dir=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
. "$script_dir/registry.sh"
command -v jq >/dev/null 2>&1 || { echo 'jq required' >&2; exit 1; }
mkdir -p "$out/metadata"
test -z "$(find "$out" -name '*.crate' -print)" || { echo "crate output directory already has archives: $out" >&2; exit 1; }

metadata=$(cargo metadata --no-deps --format-version 1)
target=$(printf '%s' "$metadata" | jq -r .target_directory)
pending=''
set --
for package in $crate_order; do
  record=$(printf '%s' "$metadata" | jq -c --arg p "$package" '.packages[] | select(.name == $p)')
  version=$(printf '%s' "$record" | jq -r .version)
  checksum=$(crate_checksum "$package" "$version")
  if [ -n "$checksum" ]; then
    "$script_dir/crate-matches-published.sh" "$package" "$version" "$out" || { echo "cannot reuse published archive: $package@$version" >&2; exit 1; }
    echo "reusing published archive: $package@$version"
  else
    pending="$pending $package-$version"
    set -- "$@" -p "$package"
  fi
  # A API recebe o conteúdo do README em `readme` e o caminho em `readme_file`.
  readme_file=$(printf '%s' "$record" | jq -r '.readme // empty')
  readme=/dev/null
  if [ -n "$readme_file" ]; then
    readme="$(dirname "$(printf '%s' "$record" | jq -r .manifest_path)")/$readme_file"
  fi
  printf '%s' "$record" | jq --rawfile readme "$readme" '{name,vers:.version,description,homepage,documentation,readme:(if .readme then $readme else null end),readme_file:.readme,repository,license,license_file,keywords,categories,features,deps:(.dependencies | map({name,version_req:.req,features,optional,default_features:.uses_default_features,target,kind:(.kind // "normal"),registry,explicit_name_in_toml:.rename}))}' > "$out/metadata/$package.json"
done

if [ "$#" -gt 0 ]; then
  cargo package --locked --allow-dirty "$@"
  for archive in $pending; do cp "$target/package/$archive.crate" "$out/"; done
fi
count=$(find "$out" -maxdepth 1 -type f -name '*.crate' | wc -l | tr -d ' ')
test "$count" = "$expected_crate_count" || { echo "expected $expected_crate_count crate archives, found $count" >&2; exit 1; }
echo "packaged $expected_crate_count crates into $out"
