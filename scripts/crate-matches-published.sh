#!/bin/sh
# Compara o crate $1@$2 do workspace com o arquivo publicado, que é salvo em $3
# se informado. Sai com 0 se o conteúdo é igual, 3 se difere, outro código em erro.
# Ignora o que o cargo gera a cada empacotamento: Cargo.lock, o SHA do git e o
# Cargo.toml normalizado, comparado pelo original.
set -eu
name=${1:?crate name required}
version=${2:?crate version required}
. "$(dirname "$0")/registry.sh"
work=$(mktemp -d /tmp/crate-published.XXXXXX)
trap 'rm -rf "$work"' EXIT HUP INT TERM
expected=$(crate_checksum "$name" "$version")
test -n "$expected" || { echo "crate not published: $name@$version" >&2; exit 1; }
archive="$work/$name-$version.crate"
curl --fail --silent --show-error --location --retry 2 -A "$registry_user_agent" -o "$archive" "$crate_download/$name/$name-$version.crate"
test "$(sha256sum "$archive" | cut -d' ' -f1)" = "$expected" || { echo "downloaded crate checksum mismatch: $name@$version" >&2; exit 1; }
tar -xzf "$archive" -C "$work"
published="$work/$name-$version"
source_dir=$(dirname "$(cargo metadata --no-deps --format-version 1 | jq -r --arg n "$name" '.packages[] | select(.name == $n) | .manifest_path')")
generated='^(Cargo\.lock|Cargo\.toml\.orig|\.cargo_vcs_info\.json)$'
cargo package --list --allow-dirty -p "$name" > "$work/list"
grep -Ev "$generated" "$work/list" | sort > "$work/local-files"
(cd "$published" && find . -type f | sed 's|^\./||') | grep -Ev "$generated" | sort > "$work/published-files"
if ! cmp -s "$work/local-files" "$work/published-files"; then echo "file list differs from published: $name@$version" >&2; exit 3; fi
while IFS= read -r file; do
  other=$file; test "$file" != Cargo.toml || other=Cargo.toml.orig
  cmp -s "$source_dir/$file" "$published/$other" || { echo "content differs from published: $name@$version ($file)" >&2; exit 3; }
done < "$work/local-files"
test -z "${3-}" || cp "$archive" "$3/"
