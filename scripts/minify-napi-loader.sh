#!/bin/sh
set -eu

dir=${1:-crates/fiscal-napi}
test -f "$dir/index.js" && test -f "$dir/index.d.ts"
npx --yes terser@5.44.0 "$dir/index.js" --compress --mangle --comments false -o "$dir/index.js"
node - "$dir/index.d.ts" <<'NODE'
const fs = require('fs')
const file = process.argv[2]
// O editor mostra os comentários JSDoc (/** */) a quem usa o pacote. Só os outros saem.
// Quebras CRLF (Windows) e LF (Linux) precisam sair do mesmo jeito para manter o index.d.ts igual entre alvos.
const text = fs.readFileSync(file, 'utf8').replace(/\/\*[\s\S]*?\*\/(?:\r?\n)*/g, (c) => (c.startsWith('/**') ? c : ''))
fs.writeFileSync(file, text)
NODE
