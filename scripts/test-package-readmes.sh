#!/bin/sh
# Garante que todo pacote publicado leva o próprio README, com a seção de licença
# no fim, e que o README do npm só importa nomes que o binding exporta.
set -eu
root=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
cd "$root"
. ./scripts/registry.sh
work=$(mktemp -d /tmp/package-readmes.XXXXXX)
trap 'rm -rf "$work"' EXIT HUP INT TERM
# `cargo package --list` cria target/, que não é ignorado pelo repositório.
export CARGO_TARGET_DIR="$work/target"
fail() { echo "$1" >&2; exit 1; }

cat > "$work/license" <<'TEXT'
## License

MIT License — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).

Copyright (c) 2026 Gladson Brito
TEXT
check_readme() {
  tail -n 5 "$1" | cmp -s - "$work/license" || fail "README must end with the license section: $1"
  grep -q 'https://github.com/gladson/fiscal-rs>' "$1" || fail "README must link to the repository: $1"
}

cargo metadata --no-deps --format-version 1 > "$work/metadata"
for name in $crate_order; do
  record=$(jq -c --arg n "$name" '.packages[] | select(.name == $n)' "$work/metadata")
  readme=$(printf '%s' "$record" | jq -r '.readme // empty')
  test -n "$readme" || fail "crate without readme: $name"
  check_readme "$(dirname "$(printf '%s' "$record" | jq -r .manifest_path)")/$readme"
  cargo package --list --allow-dirty -p "$name" > "$work/list"
  grep -qxF "$readme" "$work/list" || fail "README not packaged: $name ($readme)"
done

napi=crates/fiscal-napi
check_readme "$napi/README.md"
(cd "$napi" && npm pack --dry-run --json --ignore-scripts) > "$work/pack"
grep -q '"path": "README.md"' "$work/pack" || fail 'README not packaged: npm root'
sed -n "s/^import {\(.*\)} from '@immensa3g\/fiscalbr'\$/\1/p" "$napi/README.md" | tr -d ' ' | tr ',' '\n' | sort -u > "$work/imports"
test -s "$work/imports" || fail 'npm README has no import example'
while IFS= read -r export; do
  # O napi-rs exporta as funções em camelCase e mantém o nome das classes.
  snake=$(printf '%s' "$export" | sed 's/\([A-Z]\)/_\1/g' | tr '[:upper:]' '[:lower:]')
  grep -qE "^pub (fn $snake\(|struct $export )" "$napi"/src/*.rs || fail "npm README imports an unknown name: $export"
done < "$work/imports"
echo 'package README tests passed'
