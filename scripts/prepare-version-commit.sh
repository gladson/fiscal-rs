#!/bin/sh
# Prepara o commit de versão do merge $2 no workspace $1: avança a fachada e os
# pacotes npm, e só os crates internos cujo conteúdo difere do publicado.
set -eu
root=${1:-.}
sha=${2:?merge SHA required}
script_dir=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
. "$script_dir/registry.sh"
cd "$root"
test "$(git rev-parse --is-inside-work-tree)" = true
test -z "$(git status --porcelain)" || { echo 'working tree must be clean' >&2; exit 1; }
third_party() { cargo metadata --format-version 1 | jq -r '.packages[] | select(.source != null) | .id' | sort; }
crate_field() { cargo metadata --no-deps --format-version 1 | jq -r --arg n "$1" ".packages[] | select(.name == \$n) | .$2"; }
# Troca só a primeira linha `version`, que é a de [package].
set_version() {
  awk -v v="$2" '!done && /^version = "/ { $0 = "version = \"" v "\""; done = 1 } { print }' "$1" > "$1.tmp"
  mv "$1.tmp" "$1"
}
work=$(mktemp -d /tmp/version-commit.XXXXXX)
trap 'rm -rf "$work"' EXIT HUP INT TERM
# `cargo package --list` cria target/, que não é ignorado pelo repositório.
export CARGO_TARGET_DIR="$work/target"
third_party > "$work/before"

current=$(crate_field fiscalbr version)
"$script_dir/released-versions.sh" > "$work/released"
record=$("$script_dir/reserve-release-version.sh" "$sha" "$current" < "$work/released")
version=$(printf '%s' "$record" | jq -r .version)
set_version Cargo.toml "$version"
for package in crates/fiscal-napi/package.json crates/fiscal-napi/npm/*/package.json; do
  jq --arg v "$version" '.version = $v | if .optionalDependencies then .optionalDependencies |= map_values($v) else . end' "$package" > "$package.tmp"
  mv "$package.tmp" "$package"
done

# Em ordem de dependências: avançar um crate muda o requisito nos manifestos dos
# dependentes, que por isso também passam a diferir do publicado.
for name in $crate_order; do
  test "$name" != fiscalbr || continue
  old=$(crate_field "$name" version)
  published=$(crate_entries "$name")
  is_published() { printf '%s' "$published" | jq -e -s --arg v "$1" 'any(.vers == $v)' >/dev/null; }
  is_published "$old" || continue
  status=0; "$script_dir/crate-matches-published.sh" "$name" "$old" || status=$?
  case "$status" in 0) continue;; 3) :;; *) exit "$status";; esac
  next=$old
  while is_published "$next"; do next="${next%.*}.$((${next##*.} + 1))"; done
  set_version "$(crate_field "$name" manifest_path)" "$next"
  for manifest in Cargo.toml crates/*/Cargo.toml; do
    sed "/package = \"$name\"/s/version = \"$old\"/version = \"$next\"/" "$manifest" > "$manifest.tmp"
    mv "$manifest.tmp" "$manifest"
  done
  echo "bumped $name $old -> $next"
done

# `generate-lockfile` atualizaria as dependências de terceiros.
cargo update --workspace
third_party > "$work/after"
diff -u "$work/before" "$work/after" || { echo 'version commit would change third-party dependencies' >&2; exit 1; }
jq -n --arg sha "$sha" --arg version "$version" --argjson record "$record" '{merge_sha:$sha,version:$version,record:$record}' > release-versions.json
git status --porcelain | cut -c4- | tr '\n' '\0' | xargs -0 "$script_dir/check-sync-diff.sh"
echo "prepared version $version for $sha"
