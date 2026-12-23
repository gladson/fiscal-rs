#!/bin/sh
set -eu
state=${1:?state file required}
sha=${2:?merge SHA required}
current=${3:?current facade version required}
mkdir -p "$(dirname "$state")"
lock="$state.lock"
if ! mkdir "$lock" 2>/dev/null; then echo 'release state is busy; retry later' >&2; exit 75; fi
trap 'rmdir "$lock"' EXIT
command -v jq >/dev/null 2>&1 || { echo 'jq required' >&2; exit 1; }
if [ -s "$state" ] && jq -e --arg sha "$sha" '.[$sha]' "$state" >/dev/null; then
  jq -c --arg sha "$sha" '.[$sha]' "$state"
  exit 0
fi
if [ ! -s "$state" ]; then
  next="$current"
else
case "$current" in
  *[!0-9.]*|''|*.*.*.*) echo 'invalid semver' >&2; exit 1;;
  0.8.1) next=0.8.2;;
  *.*.*) major=${current%%.*}; rest=${current#*.}; minor=${rest%%.*}; patch=${rest#*.}; next="$major.$minor.$((patch + 1))";;
  *) echo 'invalid semver' >&2; exit 1;;
esac
fi
tmp="$state.tmp.$$"
if [ -s "$state" ]; then base=$(cat "$state"); else base='{}'; fi
jq --arg sha "$sha" --arg version "$next" '. + {($sha): {version:$version, merge_sha:$sha, status:"reserved"}}' <<EOF > "$tmp"
$base
EOF
mv "$tmp" "$state"
jq -c --arg sha "$sha" '.[$sha]' "$state"
