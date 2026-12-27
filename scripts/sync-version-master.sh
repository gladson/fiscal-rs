#!/bin/sh
# Leva o commit de versão $1, já na deploy, para a master em checkout, por merge.
# Um cherry-pick copiaria só o conteúdo: sem a ancestralidade, o próximo PR
# master -> deploy compararia as versões com uma base antiga e conflitaria.
# Só arquivos de versão podem mudar, e o push nunca é forçado.
set -eu
sha=${1:?release SHA required}
script_dir=$(CDPATH= cd -- "$(dirname "$0")" && pwd)
only_metadata() {
  files=$(git diff --name-only "$@")
  # Nenhum caminho aceito tem espaço, então a separação por palavras é segura.
  # shellcheck disable=SC2086
  "$script_dir/check-sync-diff.sh" $files
}
git fetch -q origin deploy
git merge-base --is-ancestor "$sha" FETCH_HEAD || { echo "release commit is not on deploy: $sha" >&2; exit 1; }
if git merge-base --is-ancestor "$sha" HEAD; then echo "master already contains $sha"; exit 0; fi
# O que a deploy mudou desde a base comum com a master.
only_metadata "HEAD...$sha"
version=$(git show "$sha:release-versions.json" | jq -r .version)
git merge --no-ff -m "chore: sincroniza a versão $version da deploy com a master" "$sha" || { git merge --abort || :; echo "version merge conflicts with master: $sha" >&2; exit 1; }
# O que o merge mudou na master.
only_metadata HEAD^1 HEAD
# Recusado se a master avançou depois do checkout; basta repetir o job.
git push origin HEAD:refs/heads/master || { echo 'push to master refused; rerun this job if master advanced' >&2; exit 1; }
