#!/bin/sh
set -eu

targets='specs/rtc-nfe-nfce/ .claude/'

is_target_path() {
  path=$1
  for target in $targets; do
    case "$path" in
      "$target"*) return 0 ;;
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

if [ "${1-}" = "--staged" ]; then
  while read -r status old_path new_path; do
    [ -n "$status" ] || continue
    changed_internal_path "$status" "$old_path" "$new_path" && exit 1
  done <<EOF
$(git diff --cached --name-status)
EOF
  exit 0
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
    while read -r status old_path new_path; do
      [ -n "$status" ] || continue
      changed_internal_path "$status" "$old_path" "$new_path" && exit 1
    done <<EOF
$changes
EOF
  done
fi
exit 0
