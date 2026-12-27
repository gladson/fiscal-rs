#!/bin/sh
# Depois de cada sincronização, o PR master -> deploy seguinte não pode conflitar,
# e a master só pode receber arquivos de versão.
set -eu
root=$(mktemp -d /tmp/fiscalbr-sync-master.XXXXXX)
trap 'rm -rf "$root"' EXIT HUP INT TERM
script=$(pwd)/scripts/sync-version-master.sh
grep -q 'run: ./scripts/sync-version-master.sh "$RELEASE_SHA"' .github/workflows/publish.yml || { echo 'publish workflow does not use the sync script' >&2; exit 1; }
git init -q --bare "$root/remote.git"; git clone -q "$root/remote.git" "$root/work" 2>/dev/null; cd "$root/work"
git config core.hooksPath /dev/null; git config user.name Fixture; git config user.email fixture@example.invalid
manifest() { printf '[package]\nname = "fixture"\nversion = "%s"\n\n[dependencies]\ncore = "%s"\n%s' "$1" "$1" "$2" > Cargo.toml; }
versions() { printf '{"version":"%s"}\n' "$1" > release-versions.json; }
commit() { git add -A; git commit -qm "$1"; }
remote() { git ls-remote origin "refs/heads/$1" | cut -f1; }
fail() { echo "$1" >&2; exit 1; }
# PR master -> deploy aprovado, seguido do commit de versão $1. Define release.
release() {
  git fetch -q origin; git checkout -q --detach origin/deploy
  git merge -q --no-ff -m "promove master ($1)" origin/master || fail "release PR conflicts: $1"
  sed -E "s/^(version|core) = .*/\1 = \"$1\"/" Cargo.toml > Cargo.tmp; mv Cargo.tmp Cargo.toml
  versions "$1"; commit "versão $1"; git push -q origin HEAD:deploy; release=$(git rev-parse HEAD)
}
checkout_master() { git fetch -q origin; git checkout -q --detach origin/master; }
sync() { "$script" "$release" > "$root/log" 2>&1; }
refused() { before=$(remote master); if sync; then fail "$1"; fi; test "$(remote master)" = "$before" || fail "master changed: $1"; }

manifest 1.0.0 ''; versions 1.0.0; mkdir src; echo um > src/lib.rs; commit inicial
git push -q origin HEAD:master HEAD:deploy

# 1. Três releases seguidas. A release muda a versão e o requisito de `core`; entre
# elas, a master inclui uma dependência na linha de baixo, como na 0.8.3. Cada PR de
# release precisa entrar sem conflito.
dependencies=''
for version in 1.0.1 1.0.2 1.0.3; do
  release "$version"; checkout_master; previous=$(git rev-parse HEAD); sync || { cat "$root/log" >&2; exit 1; }
  test "$(remote master)" = "$(git rev-parse HEAD)"
  git merge-base --is-ancestor "$release" HEAD || fail 'deploy ancestry is missing on master'
  test "$(git rev-parse HEAD^1)" = "$previous" || fail 'first parent is not master'
  grep -qx "version = \"$version\"" Cargo.toml
  dependencies="$dependencies\"crate-$version\" = \"1\"
"
  manifest "$version" "$dependencies"; echo "$version" > src/lib.rs; commit "produto após $version"; git push -q origin HEAD:master
done

# 2. A master avançou antes do sync: a mudança dela é mantida.
release 1.0.4; checkout_master; echo avanço > src/lib.rs; commit avanço; git push -q origin HEAD:master
checkout_master; sync; test "$(cat src/lib.rs)" = avanço; grep -qx 'version = "1.0.4"' Cargo.toml
# Repetir o job não cria outro merge.
synced=$(remote master); checkout_master; sync; test "$(remote master)" = "$synced"

# 3. A master avança depois do checkout: o push é recusado, e repetir resolve.
release 1.0.5; checkout_master
git clone -q -b master "$root/remote.git" "$root/other"
git -C "$root/other" -c core.hooksPath=/dev/null -c user.name=Fixture -c user.email=fixture@example.invalid commit -q --allow-empty -m concorrente
git -C "$root/other" push -q origin master
refused 'concurrent master advance was accepted'
checkout_master; sync

# 4. A master mudou a mesma versão: conflito não é resolvido por adivinhação.
release 1.0.6; checkout_master; before_conflict=$(git rev-parse HEAD)
manifest 9.0.0 "$dependencies"; commit 'versão divergente'; git push -q origin HEAD:master
refused 'conflicting version was accepted'; grep -q 'conflicts with master' "$root/log"
test -z "$(git status --porcelain)" || fail 'conflicted merge was left in progress'
git push -q -f origin "$before_conflict:refs/heads/master"; checkout_master; sync

# 5. Código alterado só na deploy não vai para a master.
git checkout -q --detach origin/deploy; echo produto > src/lib.rs; commit 'código direto na deploy'; git push -q origin HEAD:deploy
release 1.0.7; checkout_master; refused 'product change was synced'; grep -q 'product change cannot sync: src/lib.rs' "$root/log"

# 6. Só commits que estão na deploy são aceitos.
git commit -q --allow-empty -m solto; release=$(git rev-parse HEAD); checkout_master; refused 'commit outside deploy was accepted'
echo 'version sync to master tests passed'
