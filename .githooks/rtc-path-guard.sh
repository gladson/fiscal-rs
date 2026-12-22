#!/bin/sh
set -eu

target='specs/rtc-nfe-nfce/'

if [ "${1-}" = "--staged" ]; then
  if git diff --cached --name-status | awk -F '\t' -v p="$target" '$1 ~ /^(A|M|C|R)/ && ($2 == p || $3 == p || index($2,p)==1 || index($3,p)==1) {found=1} END{exit found ? 0 : 1}'; then
    exit 1
  fi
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
    [ -z "$(git ls-tree -r --name-only "$commit" -- "$target")" ] || exit 1
  done
fi
exit 0
