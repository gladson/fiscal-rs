#!/bin/sh
set -eu

if [ "${1-}" = "--staged" ]; then
  paths=$(git diff --cached --name-only --diff-filter=ACMR)
else
  old=${1:?old commit required}
  new=${2:?new commit required}
  paths=$(git diff-tree --no-commit-id --name-only -r "$old" "$new")
fi

if printf '%s\n' "$paths" | awk 'index($0,"specs/rtc-nfe-nfce/")==1 {found=1} END{exit found ? 0 : 1}'; then
  exit 1
fi
exit 0
