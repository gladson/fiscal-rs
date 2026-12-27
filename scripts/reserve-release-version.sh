#!/bin/sh
# Reserva a versão da fachada para o merge $1. Recebe em stdin as versões já
# lançadas (released-versions.sh). A versão do manifesto ($2) é usada se for maior
# que todas elas; senão, a maior lançada avança um patch.
set -eu
sha=${1:?merge SHA required}
current=${2:?current facade version required}
command -v jq >/dev/null 2>&1 || { echo 'jq required' >&2; exit 1; }
printf '%s\n' "$current" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' || { echo 'invalid semver' >&2; exit 1; }
jq -Rnc --arg sha "$sha" --arg current "$current" '
  def parts: split(".") | map(tonumber);
  ([inputs | select(length > 0) | parts] | max) as $last
  | (if $last == null or ($current | parts) > $last then $current
     else [$last[0], $last[1], $last[2] + 1] | join(".") end) as $version
  | {version: $version, merge_sha: $sha, status: "reserved"}'
