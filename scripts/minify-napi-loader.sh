#!/bin/sh
set -eu

dir=${1:-crates/fiscal-napi}
test -f "$dir/index.js" && test -f "$dir/index.d.ts"
npx --yes terser@5.44.0 "$dir/index.js" --compress --mangle --comments false -o "$dir/index.js"
node - "$dir/index.d.ts" <<'NODE'
const fs = require('fs')
const file = process.argv[2]
// O aviso de recurso experimental faz parte do que o usuário precisa ver.
const text = fs.readFileSync(file, 'utf8').replace(/\/\*[\s\S]*?\*\//g, (c) => (c.includes('@experimental') ? c : ''))
fs.writeFileSync(file, text)
NODE
