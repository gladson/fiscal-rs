#!/bin/sh
set -eu
files=$(find .github/workflows -maxdepth 1 -type f -name '*.yml' -print)
for file in $files; do
  awk '
    /dtolnay\/rust-toolchain@d915a31d3cb64096b97269d1c7dd6373c82e7d31/ { pending=1; lines=0; next }
    pending && /toolchain:/ { pending=0; next }
    pending { lines++; if (lines > 6) { print FILENAME ": rust-toolchain call lacks explicit toolchain" > "/dev/stderr"; exit 1 } }
  ' "$file"
done
if test -e .github/workflows/release-plz.yml; then echo 'legacy release-plz workflow remains' >&2; exit 1; fi
echo 'all Rust toolchain actions have explicit toolchains and release-plz is absent'
