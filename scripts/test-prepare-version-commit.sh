#!/bin/sh
# Prepara releases em um clone do repositório, contra registros falsos onde a
# versão atual de cada crate está publicada com o conteúdo atual.
set -eu
root=$(mktemp -d /tmp/fiscalbr-version-prepare.XXXXXX)
crates_pid=''; npm_pid=''
trap 'kill $crates_pid $npm_pid 2>/dev/null || :; rm -rf "$root"' EXIT HUP INT TERM
. ./scripts/registry.sh
scripts=$(pwd)/scripts
repo="$root/repo"; git clone -q . "$repo"
git -C "$repo" config core.hooksPath /dev/null
git -C "$repo" config user.name Fixture; git -C "$repo" config user.email fixture@example.invalid
git -C "$repo" tag -l | xargs git -C "$repo" tag -d >/dev/null
cd "$repo"

version_of() { cargo metadata --no-deps --format-version 1 | jq -r --arg n "$1" '.packages[] | select(.name == $n) | .version'; }

# Arquivos equivalentes aos do cargo package, sem compilar nem consultar a rede.
mkdir "$root/published" "$root/pack"; echo '{}' > "$root/seed.json"
for name in $crate_order; do
  version=$(version_of "$name"); top="$root/pack/$name-$version"; mkdir "$top"
  dir=$(dirname "$(cargo metadata --no-deps --format-version 1 | jq -r --arg n "$name" '.packages[] | select(.name == $n) | .manifest_path')")
  CARGO_TARGET_DIR="$root/target" cargo package --list --allow-dirty -p "$name" | grep -Ev '^(Cargo.lock|Cargo.toml.orig|.cargo_vcs_info.json)$' > "$root/files"
  (cd "$dir" && tar -cf - -T "$root/files") | tar -xf - -C "$top"
  mv "$top/Cargo.toml" "$top/Cargo.toml.orig"; echo '# normalizado' > "$top/Cargo.toml"; echo '{"git":{"sha1":"outro"}}' > "$top/.cargo_vcs_info.json"
  tar -czf "$root/published/$name-$version.crate" -C "$root/pack" "$name-$version"
  digest=$(sha256sum "$root/published/$name-$version.crate" | cut -d' ' -f1)
  jq --arg n "$name" --arg v "$version" --arg c "$digest" '.[$n] = [{vers:$v,cksum:$c}]' "$root/seed.json" > "$root/seed.tmp"; mv "$root/seed.tmp" "$root/seed.json"
done
facade=$(version_of fiscalbr); core=$(version_of fiscalbr-core); xsd=$(version_of fiscalbr-xsd); mun=$(version_of fiscalbr-nfse-mun); via=$(version_of fiscalbr-nfse-via); ibscbs=$(version_of fiscalbr-ibscbs)
bump() { echo "${1%.*}.$((${1##*.} + 1))"; }
echo '{}' > "$root/npm.json"
for name in $npm_packages; do jq --arg n "$name" --arg v "$facade" '.[$n] = {($v):"sha512-x"}' "$root/npm.json" > "$root/npm.tmp"; mv "$root/npm.tmp" "$root/npm.json"; done

start() {
  kill $crates_pid $npm_pid 2>/dev/null || :; rm -f "$root/crates-port" "$root/npm-port"
  SEED_INDEX="$root/seed.json" DOWNLOAD_DIR="$root/published" ruby "$scripts/fake-crates-server.rb" "$root/crates-port" "$root/digests" & crates_pid=$!
  SEED_NPM="$root/npm.json" ruby "$scripts/fake-npm-registry.rb" "$root/npm-port" "$root/digests" & npm_pid=$!
  while test ! -s "$root/crates-port" || test ! -s "$root/npm-port"; do sleep 0.01; done
  export CRATE_INDEX_ENDPOINT="http://127.0.0.1:$(cat "$root/crates-port")" NPM_REGISTRY_ENDPOINT="http://127.0.0.1:$(cat "$root/npm-port")"
  export CRATE_DOWNLOAD_ENDPOINT="$CRATE_INDEX_ENDPOINT/crates"
}
prepare() { "$scripts/prepare-version-commit.sh" . "$(git rev-parse HEAD)" > "$root/log" 2>&1 || { cat "$root/log" >&2; return 1; }; }
start

# 1. Nada mudou nos crates: só a fachada e os quatro pacotes npm avançam.
prepare
test "$(version_of fiscalbr)" = "$(bump "$facade")"
test "$(version_of fiscalbr-core)" = "$core"
test "$(cat crates/fiscal-napi/package.json crates/fiscal-napi/npm/*/package.json | jq -r '.version, (.optionalDependencies // {})[]' | sort -u)" = "$(bump "$facade")"
git diff --name-only | grep -E 'crates/.*/Cargo.toml' && exit 1
# No lock, só a versão da fachada muda; nenhuma dependência de terceiros.
test "$(git diff --numstat Cargo.lock | cut -f1,2 | tr '\t' ' ')" = '1 1'
test "$(jq -r .merge_sha release-versions.json)" = "$(git rev-parse HEAD)"
# Repetir para o mesmo merge, sem nada publicado, reserva a mesma versão.
git checkout -q .; prepare; test "$(version_of fiscalbr)" = "$(bump "$facade")"
git checkout -q .

# 2. Um crate mudou: ele e os dependentes avançam; o que não depende dele, não.
printf '\n// mudança\n' >> crates/fiscal-core/src/lib.rs; git commit -qam 'mudança no core'
prepare
test "$(version_of fiscalbr-core)" = "$(bump "$core")"
test "$(version_of fiscalbr-nfse-mun)" = "$(bump "$mun")"
test "$(version_of fiscalbr-xsd)" = "$xsd"
grep -q "package = \"fiscalbr-core\", path = \"crates/fiscal-core\", version = \"$(bump "$core")\"" Cargo.toml
cargo metadata --locked --offline --format-version 1 >/dev/null
git checkout -q .

# 3. A versão seguinte já foi publicada por uma release incompleta: é pulada.
jq --arg v "$(bump "$core")" '."fiscalbr-core" += [{vers:$v,cksum:"parcial"}]' "$root/seed.json" > "$root/seed.tmp"; mv "$root/seed.tmp" "$root/seed.json"
jq --arg v "$(bump "$facade")" '."@immensa3g/fiscalbr-linux-x64-gnu"[$v] = "sha512-y"' "$root/npm.json" > "$root/npm.tmp"; mv "$root/npm.tmp" "$root/npm.json"
start; prepare
test "$(version_of fiscalbr-core)" = "$(bump "$(bump "$core")")"
test "$(version_of fiscalbr)" = "$(bump "$(bump "$facade")")"
git checkout -q .

# 4. Crates ainda não publicados estreiam com a versão do manifesto, mesmo que uma
# dependência avance; só o requisito dela muda.
cp "$root/seed.json" "$root/seed.full"
jq 'del(."fiscalbr-nfse-via", ."fiscalbr-ibscbs")' "$root/seed.full" > "$root/seed.json"
start; prepare
test "$(version_of fiscalbr-nfse-via)" = "$via"
test "$(version_of fiscalbr-ibscbs)" = "$ibscbs"
grep -q "package = \"fiscalbr-ibscbs\", path = \"../fiscal-ibscbs\", version = \"$ibscbs\"" crates/fiscal-nfse-via/Cargo.toml
grep -q "package = \"fiscalbr-core\", path = \"../fiscal-core\", version = \"$(bump "$(bump "$core")")\"" crates/fiscal-nfse-via/Cargo.toml
git checkout -q .
mv "$root/seed.full" "$root/seed.json"; start

# 5. Uma tag também reserva a versão; registro fora do ar interrompe sem adivinhar.
git tag "v$(bump "$(bump "$facade")")"; prepare
test "$(version_of fiscalbr)" = "$(bump "$(bump "$(bump "$facade")")")"
git checkout -q .
export NPM_REGISTRY_ENDPOINT=http://127.0.0.1:1
if prepare 2>/dev/null; then exit 1; fi
echo 'version preparation tests passed'
