#!/bin/sh
set -eu
if NPM_VIEW_OUTPUT=sha512-good ./scripts/verify-npm-integrity.sh '@immensa3g/fiscalbr' 0.8.1 sha512-good >/dev/null; then :; else exit 1; fi
if NPM_VIEW_OUTPUT=sha512-bad ./scripts/verify-npm-integrity.sh '@immensa3g/fiscalbr' 0.8.1 sha512-good; then
  echo 'integrity mismatch unexpectedly accepted' >&2
  exit 1
fi
echo 'npm integrity tests passed'
