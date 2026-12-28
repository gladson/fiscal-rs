#!/bin/sh
set -eu

targets='specs/rtc-nfe-nfce/ .claude/'

is_target_path() {
  path=$1
  for target in $targets; do
    case "$path" in
      # O git põe entre aspas os nomes com acento ou caractere especial.
      "$target"* | \""$target"*) return 0 ;;
    esac
  done
  return 1
}

changed_internal_path() {
  status=$1
  old_path=$2
  new_path=${3-}
  case "$status" in
    A|M|T|C*) is_target_path "$old_path" || is_target_path "$new_path" ;;
    R*) is_target_path "$old_path" || is_target_path "$new_path" ;;
    *) return 1 ;;
  esac
}

refuse() {
  echo "BLOQUEADO: $1" >&2
  exit 1
}

new_ref=
if [ "${1-}" = "--staged" ]; then
  while read -r status old_path new_path; do
    [ -n "$status" ] || continue
    changed_internal_path "$status" "$old_path" "$new_path" && exit 1
  done <<EOF
$(git diff --cached --name-status)
EOF
  exit 0
elif [ "${1-}" = "--new-ref" ]; then
  # Ref nova: examina todo commit que nenhuma branch do origin alcança. A lista
  # vem do próprio servidor, porque as refs locais podem estar velhas.
  new_ref=1
  url=${2-}
  new=${3:?new commit required}
  case "${url%.git}" in
    https://github.com/gladson/fiscal-rs | git@github.com:gladson/fiscal-rs | \
      ssh://git@github.com/gladson/fiscal-rs) ;;
    *) refuse "ref nova só pode ir para o origin gladson/fiscal-rs" ;;
  esac
  git cat-file -e "$new^{commit}" 2>/dev/null || refuse "commit local ausente: $new"
  heads=$(GIT_TERMINAL_PROMPT=0 git ls-remote --heads "$url" </dev/null) ||
    refuse "não foi possível ler as branches do origin"
  master=$(printf '%s\n' "$heads" | awk '$2 == "refs/heads/master" { print $1 }')
  case "$master" in
    '' | *[!0-9a-f]*) refuse "o origin não anunciou uma única branch master" ;;
  esac
  git cat-file -e "$master^{commit}" 2>/dev/null ||
    refuse "a master do origin não está neste clone; rode git fetch origin"
  # Branch que não está no clone fica fora da exclusão: só aumenta o que é examinado.
  known=
  for oid in $(printf '%s\n' "$heads" | awk '{ print $1 }'); do
    ! git cat-file -e "$oid^{commit}" 2>/dev/null || known="$known ^$oid"
  done
  commits=$(git rev-list "$new" $known) || refuse "não foi possível listar os commits novos"
else
  old=${1:?old commit required}
  new=${2:?new commit required}
  [ "$new" = "0000000000000000000000000000000000000000" ] && exit 0
  git cat-file -e "$new^{commit}" 2>/dev/null || exit 1
  if [ "$old" = "0000000000000000000000000000000000000000" ]; then
    commits=$(git rev-list "$new")
  elif ! git cat-file -e "$old^{commit}" 2>/dev/null; then
    exit 1
  elif ! git merge-base --is-ancestor "$old" "$new" 2>/dev/null; then
    exit 1
  else
    commits=$(git rev-list "$old..$new")
  fi
fi
for commit in $commits; do
  # The three prohibited specs remain a strict tree invariant at every
  # reachable commit in the checked range.
  [ -z "$(git ls-tree -r --name-only "$commit" -- specs/rtc-nfe-nfce/)" ] || exit 1
  parent=$(git rev-parse "$commit^" 2>/dev/null || true)
  if [ -n "$parent" ]; then
    changes=$(git diff-tree --no-commit-id --name-status -r "$parent" "$commit")
  else
    changes=$(git diff-tree --root --no-commit-id --name-status -r "$commit")
  fi
  # O diff-tree mostra a renomeação como exclusão mais inclusão; em ref nova, também
  # bloqueia tirar o conteúdo de um path proibido.
  if [ -n "$new_ref" ] && [ -n "$parent" ]; then
    changes="$changes
$(git diff-tree -M --diff-filter=R --no-commit-id --name-status -r "$parent" "$commit")"
  fi
  while read -r status old_path new_path; do
    [ -n "$status" ] || continue
    changed_internal_path "$status" "$old_path" "$new_path" && exit 1
  done <<EOF
$changes
EOF
done
exit 0
