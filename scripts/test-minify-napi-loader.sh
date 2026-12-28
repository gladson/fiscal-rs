#!/bin/sh
# A minificação do carregador não pode tirar do index.d.ts os comentários JSDoc, que
# precisam chegar ao pacote publicado. Só saem os comentários internos.
set -eu
root=$(mktemp -d /tmp/fiscalbr-minify.XXXXXX)
trap 'rm -rf "$root"' EXIT HUP INT TERM
cat > "$root/index.js" <<'JS'
// comentário
module.exports.estavel = function estavel() { return 1 }
module.exports.novidade = function novidade() { return 2 }
JS
cat > "$root/index.d.ts" <<'TS'
/* Comentário interno. */

/** Comentário de uso. */
export declare function estavel(): number
/**
 * Recurso novo.
 *
 * @experimental Não validado.
 */
export declare function novidade(): number
TS
./scripts/minify-napi-loader.sh "$root"
if grep -q 'Comentário interno' "$root/index.d.ts"; then echo 'internal comment was kept' >&2; exit 1; fi
grep -q 'Comentário de uso' "$root/index.d.ts" || { echo 'JSDoc comment was removed' >&2; exit 1; }
grep -q '@experimental Não validado.' "$root/index.d.ts" || { echo 'experimental notice was removed' >&2; exit 1; }
test "$(grep -c '^export declare function' "$root/index.d.ts")" = 2
if grep -q 'comentário' "$root/index.js"; then echo 'loader was not minified' >&2; exit 1; fi
node -e "const m=require('$root/index.js'); if (m.estavel()+m.novidade()!==3) process.exit(1)"
echo 'napi loader minification tests passed'
