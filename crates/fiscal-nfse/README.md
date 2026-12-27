# fiscalbr-nfse

Tipos e geração de XML para a **NFS-e Nacional** (DPS 1.01), usada pelos municípios
que aderiram ao Ambiente Nacional. Para NF-e e NFC-e, o ponto de entrada é o crate
[`fiscalbr`](https://crates.io/crates/fiscalbr).

Para municípios com sistema próprio, use
[`fiscalbr-nfse-mun`](https://crates.io/crates/fiscalbr-nfse-mun).

## Uso

O nome usado no código é `fiscal_nfse`. A assinatura vem do crate
[`fiscalbr-crypto`](https://crates.io/crates/fiscalbr-crypto). Com um `DpsBuildData`
preenchido:

```rust,ignore
use fiscal_crypto::certificate::sign_dps_xml;
use fiscal_nfse::build_dps_xml;

let xml = build_dps_xml(&data);
let assinado = sign_dps_xml(&xml, &private_key, &certificate)?;
```

O envio à SEFIN Nacional (REST, com o XML comprimido em gzip) fica por conta da sua
aplicação.

Projeto no GitHub: <https://github.com/gladson/fiscal-rs>

## License

MIT License — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).

Copyright (c) 2026 Gladson Brito
