#!/bin/sh
# Testa a reunião e conferência dos artefatos N-API separados por plataforma.
set -eu

root=$(mktemp -d /tmp/fiscalbr-collect-napi-test.XXXXXX)
trap 'rm -rf "$root"' EXIT HUP INT TERM

fail() {
  echo "$1" >&2
  exit 1
}

make_fixture() {
  base=$1
  rm -rf "$base"
  for target in linux-x64-gnu linux-arm64-gnu win32-x64-msvc; do
    dir="$base/canary-binding-$target"
    mkdir -p "$dir"
    printf 'binary-%s\n' "$target" > "$dir/fiscal.$target.node"
    printf 'module.exports.buildInvoice = function buildInvoice() {\n  return 1\n}\n' > "$dir/index.js"
    printf 'export declare function buildInvoice(): number\nexport declare const ok: boolean\n' > "$dir/index.d.ts"
  done
}

expect_fail() {
  label=$1
  shift
  if "$@" > "$root/out" 2> "$root/err"; then
    fail "$label: esperado erro, mas passou"
  fi
  test -s "$root/err" || fail "$label: falhou sem mensagem de erro"
}

# 1. Sucesso com os três artefatos idênticos em LF.
make_fixture "$root/ok-lf"
./scripts/collect-napi-artifacts.sh "$root/ok-lf" "$root/dest-lf" 3 >/dev/null
for f in fiscal.linux-x64-gnu.node fiscal.linux-arm64-gnu.node fiscal.win32-x64-msvc.node index.js index.d.ts; do
  test -s "$root/dest-lf/$f" || fail "arquivo ausente no destino: $f"
done
cmp -s "$root/ok-lf/canary-binding-linux-x64-gnu/index.js" "$root/dest-lf/index.js"
cmp -s "$root/ok-lf/canary-binding-linux-x64-gnu/index.d.ts" "$root/dest-lf/index.d.ts"

# 2. Sucesso com CRLF no Windows contra LF no Linux; destino deve receber o par LF do Linux x64.
make_fixture "$root/ok-crlf"
printf 'module.exports.buildInvoice = function buildInvoice() {\r\n  return 1\r\n}\r\n' > "$root/ok-crlf/canary-binding-win32-x64-msvc/index.js"
printf 'export declare function buildInvoice(): number\r\nexport declare const ok: boolean\r\n' > "$root/ok-crlf/canary-binding-win32-x64-msvc/index.d.ts"
./scripts/collect-napi-artifacts.sh "$root/ok-crlf" "$root/dest-crlf" 3 >/dev/null
cmp -s "$root/ok-crlf/canary-binding-linux-x64-gnu/index.js" "$root/dest-crlf/index.js"
cmp -s "$root/ok-crlf/canary-binding-linux-x64-gnu/index.d.ts" "$root/dest-crlf/index.d.ts"
if grep -q "$(printf '\r')" "$root/dest-crlf/index.d.ts"; then
  fail 'destino recebeu index.d.ts com CRLF em vez do par do Linux x64'
fi

# 3. Conteúdo diferente em index.d.ts e em index.js.
make_fixture "$root/diff-dts"
printf 'export declare function buildInvoice(): string\nexport declare const ok: boolean\n' > "$root/diff-dts/canary-binding-win32-x64-msvc/index.d.ts"
expect_fail 'index.d.ts diferente' ./scripts/collect-napi-artifacts.sh "$root/diff-dts" "$root/dest-diff-dts" 3
grep -q 'divergência em index.d.ts' "$root/err"
test ! -e "$root/dest-diff-dts"

make_fixture "$root/diff-js"
printf 'module.exports.buildInvoice = function buildInvoice() {\n  return 2\n}\n' > "$root/diff-js/canary-binding-linux-arm64-gnu/index.js"
expect_fail 'index.js diferente' ./scripts/collect-napi-artifacts.sh "$root/diff-js" "$root/dest-diff-js" 3
grep -q 'divergência em index.js' "$root/err"
test ! -e "$root/dest-diff-js"

# CR solto (não CRLF) não é ignorado.
make_fixture "$root/lone-cr"
printf 'export declare function buildInvoice(): number\rexport declare const ok: boolean\n' > "$root/lone-cr/canary-binding-win32-x64-msvc/index.d.ts"
expect_fail 'CR solto' ./scripts/collect-napi-artifacts.sh "$root/lone-cr" "$root/dest-lone-cr" 3

# 4. Arquivo com sobras no fim (caso do index.d.ts corrompido).
make_fixture "$root/trailing"
printf 'export declare function buildInvoice(): number\r\nexport declare const ok: boolean\r\nsobra_corrompida: string\r\n' > "$root/trailing/canary-binding-win32-x64-msvc/index.d.ts"
expect_fail 'sobras no fim do index.d.ts' ./scripts/collect-napi-artifacts.sh "$root/trailing" "$root/dest-trailing" 3
grep -q 'divergência em index.d.ts' "$root/err"
grep -q 'linha 3' "$root/err"
test ! -e "$root/dest-trailing"

# 5. Arquivo ausente (index.d.ts, index.js, .node ou alvo canônico).
make_fixture "$root/missing-dts"
rm "$root/missing-dts/canary-binding-win32-x64-msvc/index.d.ts"
expect_fail 'index.d.ts ausente' ./scripts/collect-napi-artifacts.sh "$root/missing-dts" "$root/dest-missing-dts" 3
grep -q 'index.d.ts ausente' "$root/err"

make_fixture "$root/missing-js"
rm "$root/missing-js/canary-binding-linux-arm64-gnu/index.js"
expect_fail 'index.js ausente' ./scripts/collect-napi-artifacts.sh "$root/missing-js" "$root/dest-missing-js" 3
grep -q 'index.js ausente' "$root/err"

make_fixture "$root/missing-node"
rm "$root/missing-node/canary-binding-linux-arm64-gnu/fiscal.linux-arm64-gnu.node"
expect_fail '.node ausente' ./scripts/collect-napi-artifacts.sh "$root/missing-node" "$root/dest-missing-node" 3

make_fixture "$root/missing-canonical"
mv "$root/missing-canonical/canary-binding-linux-x64-gnu/fiscal.linux-x64-gnu.node" \
   "$root/missing-canonical/canary-binding-linux-x64-gnu/fiscal.darwin-arm64.node"
expect_fail 'artefato linux-x64-gnu ausente' ./scripts/collect-napi-artifacts.sh "$root/missing-canonical" "$root/dest-missing-canonical" 3
grep -q 'artefato canônico ausente' "$root/err"

# 6. Arquivo vazio.
make_fixture "$root/empty-dts"
: > "$root/empty-dts/canary-binding-win32-x64-msvc/index.d.ts"
expect_fail 'index.d.ts vazio' ./scripts/collect-napi-artifacts.sh "$root/empty-dts" "$root/dest-empty-dts" 3
grep -q 'arquivo vazio' "$root/err"

make_fixture "$root/empty-node"
: > "$root/empty-node/canary-binding-linux-x64-gnu/fiscal.linux-x64-gnu.node"
expect_fail '.node vazio' ./scripts/collect-napi-artifacts.sh "$root/empty-node" "$root/dest-empty-node" 3
grep -q 'arquivo vazio' "$root/err"

# 7. Quantidade inesperada e layout inválido.
make_fixture "$root/too-few"
rm -rf "$root/too-few/canary-binding-win32-x64-msvc"
expect_fail 'menos artefatos que o esperado' ./scripts/collect-napi-artifacts.sh "$root/too-few" "$root/dest-too-few" 3

make_fixture "$root/too-many"
cp -R "$root/too-many/canary-binding-linux-arm64-gnu" "$root/too-many/canary-binding-darwin-arm64"
mv "$root/too-many/canary-binding-darwin-arm64/fiscal.linux-arm64-gnu.node" \
   "$root/too-many/canary-binding-darwin-arm64/fiscal.darwin-arm64.node"
expect_fail 'mais artefatos que o esperado' ./scripts/collect-napi-artifacts.sh "$root/too-many" "$root/dest-too-many" 3

make_fixture "$root/extra-file"
printf 'extra\n' > "$root/extra-file/canary-binding-linux-x64-gnu/extra.txt"
expect_fail 'arquivo extra na pasta do artefato' ./scripts/collect-napi-artifacts.sh "$root/extra-file" "$root/dest-extra-file" 3

make_fixture "$root/flat-file"
printf 'merged\n' > "$root/flat-file/index.d.ts"
expect_fail 'arquivo solto na raiz (merge-multiple)' ./scripts/collect-napi-artifacts.sh "$root/flat-file" "$root/dest-flat-file" 3

make_fixture "$root/dup-node"
mv "$root/dup-node/canary-binding-linux-arm64-gnu/fiscal.linux-arm64-gnu.node" \
   "$root/dup-node/canary-binding-linux-arm64-gnu/fiscal.linux-x64-gnu.node"
expect_fail 'binário .node duplicado' ./scripts/collect-napi-artifacts.sh "$root/dup-node" "$root/dest-dup-node" 3

mkdir -p "$root/non-empty-dest"
printf 'stale\n' > "$root/non-empty-dest/old.txt"
expect_fail 'destino não vazio' ./scripts/collect-napi-artifacts.sh "$root/ok-lf" "$root/non-empty-dest" 3

# 8. Workflows: sem merge-multiple, usando o script novo e com tsc no publish.yml.
for wf in .github/workflows/canary.yml .github/workflows/publish.yml; do
  if grep -q 'merge-multiple' "$wf"; then
    fail "$wf ainda usa merge-multiple"
  fi
  grep -q 'collect-napi-artifacts.sh' "$wf" || fail "$wf não chama collect-napi-artifacts.sh"
done
tsc_line=$(grep -n 'tsc --noEmit .*test/\*\.tipos\.ts' .github/workflows/publish.yml | head -n 1 | cut -d: -f1)
napi_line=$(grep -n 'napi artifacts --output-dir \. --npm-dir npm' .github/workflows/publish.yml | head -n 1 | cut -d: -f1)
test -n "$tsc_line" || fail 'publish.yml não roda tsc nos test/*.tipos.ts'
test -n "$napi_line" || fail 'publish.yml não roda napi artifacts'
test "$tsc_line" -lt "$napi_line" || fail 'publish.yml deve rodar tsc antes de napi artifacts'
test "$(find crates/fiscal-napi/test -maxdepth 1 -type f -name '*.tipos.ts' | wc -l | tr -d ' ')" -gt 0 || fail 'arquivos test/*.tipos.ts ausentes'

echo 'collect-napi-artifacts tests passed'
