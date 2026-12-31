#!/bin/sh
# Reúne os artefatos N-API baixados em pastas separadas ($1) dentro de $2:
# copia os binários .node e um único par index.js/index.d.ts vindo sempre do
# Linux x64, depois de conferir que todos os pares têm o mesmo conteúdo
# (ignorando só a diferença entre CRLF e LF).
set -eu

src=${1:?diretório de origem obrigatório}
dest=${2:?diretório de destino obrigatório}
expected=${3:-3}
canonical_node=${4:-fiscal.linux-x64-gnu.node}

fail() {
  echo "$1" >&2
  exit 1
}

command -v node >/dev/null 2>&1 || fail 'node é obrigatório para comparar os artefatos'

case "$expected" in
  '' | *[!0-9]* | 0) fail "quantidade esperada inválida: $expected" ;;
esac

test -d "$src" || fail "diretório de origem ausente: $src"
src=$(CDPATH= cd -- "$src" && pwd)

if [ -e "$dest" ]; then
  test -d "$dest" || fail "destino existe e não é diretório: $dest"
  if [ -n "$(find "$dest" -mindepth 1 -maxdepth 1 | head -n 1)" ]; then
    fail "diretório de destino não está vazio: $dest"
  fi
fi

work=$(mktemp -d /tmp/fiscalbr-collect-napi.XXXXXX)
trap 'rm -rf "$work"' EXIT HUP INT TERM

compare_text_artifact() {
  canonical_file=$1
  candidate_file=$2
  rel_name=$3
  candidate_label=$4

  if cmp -s "$canonical_file" "$candidate_file"; then
    return 0
  fi

  node - "$canonical_file" "$candidate_file" "$rel_name" "$candidate_label" "$canonical_node" <<'NODE'
const fs = require('fs')
const [canonicalPath, candidatePath, relName, candidateLabel, canonicalNode] = process.argv.slice(2)
const normalize = (p) => fs.readFileSync(p, 'latin1').replace(/\r\n/g, '\n')
const a = normalize(canonicalPath)
const b = normalize(candidatePath)
if (a === b) process.exit(0)
let line = 1
let col = 1
const minLen = Math.min(a.length, b.length)
let i = 0
while (i < minLen && a.charCodeAt(i) === b.charCodeAt(i)) {
  if (a.charCodeAt(i) === 10) {
    line += 1
    col = 1
  } else {
    col += 1
  }
  i += 1
}
console.error(
  `divergência em ${relName} (${candidateLabel}): conteúdo diferente de ${canonicalNode} na linha ${line}, coluna ${col} (tamanhos normalizados: ${a.length} vs ${b.length} bytes)`
)
process.exit(1)
NODE
}

find "$src" -mindepth 1 -maxdepth 1 | LC_ALL=C sort > "$work/top"
dir_count=0
canonical_dir=''
: > "$work/dirs"
: > "$work/nodes"
: > "$work/node-names"

while IFS= read -r entry; do
  [ -n "$entry" ] || continue
  if [ -L "$entry" ] || [ ! -d "$entry" ]; then
    fail "entrada inesperada fora das pastas de artefato: $entry"
  fi
  dir_count=$((dir_count + 1))
  printf '%s\n' "$entry" >> "$work/dirs"

  entry_label=$(basename "$entry")
  find "$entry" -mindepth 1 | LC_ALL=C sort > "$work/items"
  total_items=0
  node_count=0
  node_path=''
  has_js=0
  has_dts=0

  while IFS= read -r item; do
    [ -n "$item" ] || continue
    if [ -L "$item" ] || [ ! -f "$item" ]; then
      fail "entrada inesperada no artefato $entry_label: $item"
    fi
    if [ "$(dirname "$item")" != "$entry" ]; then
      fail "arquivo em subdiretório inesperado no artefato $entry_label: $item"
    fi
    total_items=$((total_items + 1))
    name=$(basename "$item")
    test -s "$item" || fail "arquivo vazio no artefato $entry_label: $name"
    case "$name" in
      index.js) has_js=1 ;;
      index.d.ts) has_dts=1 ;;
      *.node)
        node_count=$((node_count + 1))
        node_path=$item
        ;;
      *)
        fail "arquivo inesperado no artefato $entry_label: $name"
        ;;
    esac
  done < "$work/items"

  [ "$has_js" = 1 ] || fail "index.js ausente no artefato $entry_label"
  [ "$has_dts" = 1 ] || fail "index.d.ts ausente no artefato $entry_label"
  [ "$node_count" = 1 ] || fail "esperado 1 arquivo .node no artefato $entry_label, encontrados $node_count"
  [ "$total_items" = 3 ] || fail "esperados 3 arquivos no artefato $entry_label, encontrados $total_items"

  node_name=$(basename "$node_path")
  if grep -qxF "$node_name" "$work/node-names"; then
    fail "binário nativo duplicado entre artefatos: $node_name"
  fi
  printf '%s\n' "$node_name" >> "$work/node-names"
  printf '%s\n' "$node_path" >> "$work/nodes"

  if [ "$node_name" = "$canonical_node" ]; then
    canonical_dir=$entry
  fi
done < "$work/top"

[ "$dir_count" = "$expected" ] || fail "esperadas $expected pastas de artefato, encontradas $dir_count"
[ -n "$canonical_dir" ] || fail "artefato canônico ausente: $canonical_node"

while IFS= read -r dir; do
  [ -n "$dir" ] || continue
  [ "$dir" = "$canonical_dir" ] && continue
  label=$(basename "$dir")
  compare_text_artifact "$canonical_dir/index.js" "$dir/index.js" index.js "$label"
  compare_text_artifact "$canonical_dir/index.d.ts" "$dir/index.d.ts" index.d.ts "$label"
done < "$work/dirs"

mkdir -p "$dest"
while IFS= read -r node_path; do
  [ -n "$node_path" ] || continue
  cp -p "$node_path" "$dest/"
done < "$work/nodes"
cp -p "$canonical_dir/index.js" "$canonical_dir/index.d.ts" "$dest/"

echo "artefatos N-API reunidos em $dest: $expected binários e par index.js/index.d.ts de $canonical_node"
