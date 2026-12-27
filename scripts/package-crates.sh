#!/bin/sh
# Empacota e verifica os nove crates publicáveis em uma única invocação do cargo.
#
# Com vários `-p`, o cargo (>= 1.90) resolve as dependências internas por um
# registro local temporário, então nenhum crate precisa existir no crates.io.
# Um `cargo package -p` por crate buscaria as dependências internas no índice.
set -eu
out=${1:?crate output directory required}
packages='fiscalbr-xsd fiscalbr-core fiscalbr-crypto fiscalbr-sefaz fiscalbr-cte fiscalbr-mdfe fiscalbr-nfse fiscalbr-nfse-mun fiscalbr'
command -v jq >/dev/null 2>&1 || { echo 'jq required' >&2; exit 1; }
mkdir -p "$out/metadata"
test -z "$(find "$out" -name '*.crate' -print)" || { echo "crate output directory already has archives: $out" >&2; exit 1; }

set --
for package in $packages; do set -- "$@" -p "$package"; done
cargo package --locked --allow-dirty "$@"

metadata=$(cargo metadata --no-deps --format-version 1)
target=$(printf '%s' "$metadata" | jq -r .target_directory)
for package in $packages; do
  record=$(printf '%s' "$metadata" | jq -c --arg p "$package" '.packages[] | select(.name == $p)')
  version=$(printf '%s' "$record" | jq -r .version)
  # Nome exato: um glob `fiscalbr-*` também casaria com os outros oito crates.
  cp "$target/package/$package-$version.crate" "$out/"
  # A API recebe o conteúdo do README em `readme` e o caminho em `readme_file`.
  readme_file=$(printf '%s' "$record" | jq -r '.readme // empty')
  readme=/dev/null
  if [ -n "$readme_file" ]; then
    readme="$(dirname "$(printf '%s' "$record" | jq -r .manifest_path)")/$readme_file"
  fi
  printf '%s' "$record" | jq --rawfile readme "$readme" '{name,vers:.version,description,homepage,documentation,readme:(if .readme then $readme else null end),readme_file:.readme,repository,license,license_file,keywords,categories,features,deps:(.dependencies | map({name,version_req:.req,features,optional,default_features:.uses_default_features,target,kind:(.kind // "normal"),registry,explicit_name_in_toml:.rename}))}' > "$out/metadata/$package.json"
done
count=$(find "$out" -maxdepth 1 -type f -name '*.crate' | wc -l | tr -d ' ')
test "$count" = 9 || { echo "expected nine crate archives, found $count" >&2; exit 1; }
echo "packaged nine crates into $out"
