#!/bin/sh
# Garante que todo pacote publicado leva o próprio README, com a seção de licença
# no fim, e os arquivos de licença da raiz, e que o README do npm só importa nomes
# que o binding exporta.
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

MIT No Attribution (MIT-0) — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).
TEXT
check_readme() {
  tail -n 3 "$1" | cmp -s - "$work/license" || fail "README must end with the license section: $1"
  grep -q 'https://github.com/gladson/fiscal-rs>' "$1" || fail "README must link to the repository: $1"
}

# As cópias existem porque o cargo e o npm só empacotam arquivos do próprio pacote.
check_licenses() {
  for file in LICENSE LICENSE-ORIGINAL; do
    cmp -s "$file" "$1/$file" || fail "license file differs from the root: $1/$file"
  done
}
tail -n 3 README.md | cmp -s - "$work/license" || fail 'README must end with the license section: README.md'

cargo metadata --no-deps --format-version 1 > "$work/metadata"
for name in $crate_order; do
  record=$(jq -c --arg n "$name" '.packages[] | select(.name == $n)' "$work/metadata")
  readme=$(printf '%s' "$record" | jq -r '.readme // empty')
  test -n "$readme" || fail "crate without readme: $name"
  dir=$(dirname "$(printf '%s' "$record" | jq -r .manifest_path)")
  check_readme "$dir/$readme"
  check_licenses "$dir"
  test "$(printf '%s' "$record" | jq -r .license)" = MIT-0 || fail "crate license must be MIT-0: $name"
  cargo package --list --allow-dirty -p "$name" > "$work/list"
  for file in "$readme" LICENSE LICENSE-ORIGINAL; do
    grep -qxF "$file" "$work/list" || fail "file not packaged: $name ($file)"
  done
done

napi=crates/fiscal-napi
check_readme "$napi/README.md"
for dir in "$napi" "$napi"/npm/*; do
  check_licenses "$dir"
  test "$(jq -r .license "$dir/package.json")" = MIT-0 || fail "npm license must be MIT-0: $dir"
  (cd "$dir" && npm pack --dry-run --json --ignore-scripts) > "$work/pack"
  for file in README.md LICENSE LICENSE-ORIGINAL; do
    grep -q "\"path\": \"$file\"" "$work/pack" || fail "file not packaged: $dir ($file)"
  done
done
sed -n "s/^import {\(.*\)} from '@immensa3g\/fiscalbr'\$/\1/p" "$napi/README.md" | tr -d ' ' | tr ',' '\n' | sort -u > "$work/imports"
test -s "$work/imports" || fail 'npm README has no import example'
while IFS= read -r export; do
  # O napi-rs exporta as funções em camelCase e mantém o nome das classes.
  snake=$(printf '%s' "$export" | sed 's/\([A-Z]\)/_\1/g' | tr '[:upper:]' '[:lower:]')
  grep -qE "^pub (fn $snake\(|struct $export )" "$napi"/src/*.rs || fail "npm README imports an unknown name: $export"
done < "$work/imports"
echo 'package README tests passed'
