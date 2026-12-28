#!/bin/sh
set -eu

root=${1:-.}
cd "$root"

test "$(git rev-parse --is-inside-work-tree)" = true
head=$(git rev-parse HEAD)
if [ -n "${APPROVED_SHA-}" ]; then
  test "$head" = "$APPROVED_SHA"
else
  test "$(git rev-parse --abbrev-ref HEAD)" = master || test "${GITHUB_REF_NAME-}" = master
fi
test -z "$(git ls-tree -r --name-only HEAD | grep -E '(^|/)(\.claude|specs|PlanFlow)(/|$)' || true)"
test "$head" = "${APPROVED_SHA:-${GITHUB_SHA:-$head}}"

for name in fiscalbr fiscalbr-core fiscalbr-crypto fiscalbr-sefaz fiscalbr-xsd fiscalbr-cte fiscalbr-mdfe fiscalbr-nfse fiscalbr-nfse-mun fiscalbr-nfse-via fiscalbr-ibscbs; do
  cargo package --list --allow-dirty -p "$name" | grep -E '(^|/)(\.claude|specs|PlanFlow|credentials|node_modules|target)(/|$)' && exit 1 || :
done

echo "preflight ok: $GITHUB_SHA"
