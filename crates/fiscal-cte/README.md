# fiscalbr-cte

Versão publicada em 28/12/2026: `0.1.5`.

Tipos e geração de XML para os documentos fiscais de transporte. Para NF-e e NFC-e,
o ponto de entrada é o crate [`fiscalbr`](https://crates.io/crates/fiscalbr).

| Documento | Modelo | Status |
|-----------|--------|--------|
| CT-e | 57 | Implementado (rodoviário, aéreo, aquaviário, ferroviário, dutoviário, multimodal) |
| CT-e OS | 67 | Implementado |
| GTV-e | 64 | Implementado |
| BP-e | 63 | Implementado |

## Uso

O nome usado no código é `fiscal_cte`. Com um `CteBuildData` preenchido:

```rust,ignore
use fiscal_cte::{build_cte_xml, sign_cte_xml};

let xml = build_cte_xml(&data)?;
let assinado = sign_cte_xml(&xml, &private_key, &certificate)?;
```

Projeto no GitHub: <https://github.com/gladson/fiscal-rs>

## License

MIT No Attribution (MIT-0) — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).
