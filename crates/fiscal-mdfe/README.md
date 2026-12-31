# fiscalbr-mdfe

Versão publicada em 28/12/2026: `0.1.4`.

Tipos e geração de XML para o **MDF-e** (Manifesto Eletrônico de Documentos Fiscais,
modelo 58), leiaute 3.00. Para NF-e e NFC-e, o ponto de entrada é o crate
[`fiscalbr`](https://crates.io/crates/fiscalbr).

## Recursos

- Tipos para os blocos do MDF-e (`ide`, `emit`, `infModal`, `infDoc`, `tot`, `infAdic`)
- Quatro modais: rodoviário (`rodo`), aéreo (`aereo`), aquaviário (`aquav`) e ferroviário (`ferrov`)
- Chave de acesso de 44 dígitos com dígito verificador
- Assinatura digital do XML
- Fuso horário correto por UF
- Leitura de um MDF-e já emitido, com `parse_mdfe_xml`

## Uso

O nome usado no código é `fiscal_mdfe`. Com um `MdfeBuildData` preenchido:

```rust,ignore
use fiscal_mdfe::{build_mdfe_xml, sign_mdfe_xml};

let xml = build_mdfe_xml(&data)?;
let assinado = sign_mdfe_xml(&xml, &private_key, &certificate)?;
```

## Limitações

- O emitente (`emit`) aceita apenas CNPJ; emitente com CPF ainda não é suportado.

Projeto no GitHub: <https://github.com/gladson/fiscal-rs>

## License

MIT No Attribution (MIT-0) — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).
