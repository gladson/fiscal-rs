#!/bin/sh
set -eu
sha=$(printf 'a%.0s' $(seq 1 40))
reserve() { printf '%b' "$2" | ./scripts/reserve-release-version.sh "$sha" "$1" | jq -r .version; }
test "$(reserve 0.8.1 '')" = 0.8.1
test "$(reserve 0.8.1 '0.8.1\n')" = 0.8.2
test "$(reserve 0.8.1 '0.8.1\n0.8.2\n')" = 0.8.3
# Versão reservada por uma release que falhou antes de publicar é reaproveitada.
test "$(reserve 0.8.2 '0.8.1\n')" = 0.8.2
# Comparação numérica, não alfabética; aumento manual de minor é respeitado.
test "$(reserve 0.8.1 '0.8.9\n0.8.10\n')" = 0.8.11
test "$(reserve 0.9.0 '0.8.10\n')" = 0.9.0
if ./scripts/reserve-release-version.sh "$sha" 9.x.1 </dev/null; then exit 1; fi
echo 'release version tests passed'
