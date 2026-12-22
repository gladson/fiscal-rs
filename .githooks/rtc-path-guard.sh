#!/bin/sh
set -eu

if [ "${1-}" = "--staged" ]; then
  paths=$(git diff --cached --name-only --diff-filter=ACMR)
else
  old=${1:?old commit required}
  new=${2:?new commit required}
  if [ "$old" = "0000000000000000000000000000000000000000" ] || ! git cat-file -e "$old^{commit}" 2>/dev/null; then
    commits=$(git rev-list "$new")
  else
    commits=$(git rev-list "$old..$new")
  fi
  paths=$(for commit in $commits; do git diff-tree --no-commit-id --name-only -r "$commit"; done)
fi

if printf '%s\n' "$paths" | awk 'index($0,"specs/rtc-nfe-nfce/")==1 {found=1} END{exit found ? 0 : 1}'; then
  exit 1
fi
exit 0
