# fiscalbr-mdfe

Tipos, geração de XML, QR Code, eventos, protocolação e leitura para o **MDF-e**
(Manifesto Eletrônico de Documentos Fiscais, modelo **58**), leiaute **3.00**.
Para NF-e e NFC-e, o ponto de entrada é o crate [`fiscalbr`](https://crates.io/crates/fiscalbr).

**MSRV:** Rust `1.88`.

## Recursos

- **Grupos 3.00 completos**: `ide`, `emit` (CNPJ e **CPF**), `infModal`, `infDoc`, `seg`, `prodPred`,
  `tot`, `lacres`, `autXML`, `infAdic` e `infRespTec`
- **Quatro modais**: rodoviário (`rodo`), aéreo (`aereo`), aquaviário (`aquav`) e ferroviário (`ferrov`)
- **Chave de acesso** de 44 dígitos com dígito verificador (`build_mdfe_access_key`)
- **QR Code do MDF-e** (`build_mdfe_qr_code_url` e `put_mdfe_qr_code`)
- **7 eventos oficiais** (`110111` cancelamento, `110112` encerramento, `110114` inclusão de condutor,
  `110115` inclusão de DF-e, `110116` pagamento da operação de transporte, `110117` confirmação do
  serviço de transporte e `110118` alteração do pagamento do serviço)
- **Assinatura digital e protocolação**: `sign_mdfe_xml`, `sign_mdfe_event_xml`,
  `attach_mdfe_protocol` e `attach_mdfe_event_protocol`
- **Leitura de XML emitido**: `parse_mdfe_xml`
- **Validação XSD SVRS**: pacote de schemas MDF-e 3.00 disponível em
  [`fiscalbr-xsd`](https://crates.io/crates/fiscalbr-xsd)
- **Transmissão SVRS (experimental)**: cliente assíncrono com os 6 serviços oficiais (recepção
  síncrona, eventos, consulta, status do serviço, não encerrados e distribuição DF-e) disponível
  em `fiscal_sefaz::mdfe` no crate [`fiscalbr-sefaz`](https://crates.io/crates/fiscalbr-sefaz) —
  ainda não testado com certificado real no ambiente SVRS

## Uso

O nome usado no código é `fiscal_mdfe`. Com um `MdfeBuildData` preenchido:

```rust,ignore
use fiscal_mdfe::{build_mdfe_xml, put_mdfe_qr_code, sign_mdfe_xml};

let xml = build_mdfe_xml(&data)?;
let com_qr = put_mdfe_qr_code(&xml, None)?;
let assinado = sign_mdfe_xml(&com_qr, &private_key, &certificate)?;
```

Projeto no GitHub: <https://github.com/gladson/fiscal-rs>

## License

MIT No Attribution (MIT-0) — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).
