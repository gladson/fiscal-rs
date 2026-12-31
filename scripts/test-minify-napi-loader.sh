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

# Um index.d.ts com CRLF (Windows) precisa produzir o mesmo conteúdo normalizado
# que o do Linux depois de remover o comentário interno inicial.
mkdir -p "$root/crlf"
cp "$root/index.js" "$root/crlf/index.js"
printf '/* Comentário interno. */\r\n\r\n/** Comentário de uso. */\r\nexport declare function estavel(): number\r\n/**\r\n * Recurso novo.\r\n *\r\n * @experimental Não validado.\r\n */\r\nexport declare function novidade(): number\r\n' > "$root/crlf/index.d.ts"
./scripts/minify-napi-loader.sh "$root/crlf"
node - "$root/index.d.ts" "$root/crlf/index.d.ts" <<'NODE'
const fs = require('fs')
const a = fs.readFileSync(process.argv[2], 'latin1').replace(/\r\n/g, '\n')
const b = fs.readFileSync(process.argv[3], 'latin1').replace(/\r\n/g, '\n')
if (a !== b) {
  console.error('minified CRLF index.d.ts diverged from LF')
  process.exit(1)
}
NODE

echo 'napi loader minification tests passed'
