# fiscalbr-nfse-mun

Versão publicada em 28/12/2026: `0.1.4`.

NFS-e de municípios com sistema próprio, com uma interface única para todos os
provedores e roteamento pelo código IBGE. Para NF-e e NFC-e, o ponto de entrada é o
crate [`fiscalbr`](https://crates.io/crates/fiscalbr).

## Provedores

| Provedor | Município | Padrão | Status |
|----------|-----------|--------|--------|
| SAOPAULO | São Paulo (3550308) | Próprio | Implementado |
| DSF | Sorocaba (3552205) | ABRASF 2.03 | Implementado |
| SigISS | Caraguatatuba (3513801) | ABRASF 2.04 | Implementado |
| Simpliss | Santana de Parnaíba (3547304) | DPS nacional em endpoint municipal | Ainda não implementado |

Para municípios que aderiram ao Ambiente Nacional, use
[`fiscalbr-nfse`](https://crates.io/crates/fiscalbr-nfse).
`registry::is_municipal(ibge)` informa se há provedor próprio para o município.

### Provedores ABRASF Tier 2

| Provedor | ABRASF | Autenticação | Município no catálogo |
|----------|--------|--------------|-----------------------|
| Fiorilli | 2.01 | Usuário e senha, no corpo SOAP | Nenhum |
| Betha | 2.02 | Certificado | Lages (4209300) |
| Pronim | 2.03; `Pronim 2.02` para a 2.02 | Certificado | Nenhum |
| EloTech | 2.03, com esquema próprio | Senha, no XML | Nenhum |
| Tributus | 2.04, **perfil não confirmado com o provedor** | Não confirmada | Nenhum |
| Sintese | 2.04, **perfil não confirmado com o provedor** | Não confirmada | Nenhum |

- **Tributus e Sintese** não publicam documentação técnica. Versão, namespace, `SOAPAction` e
  operações são os do padrão ABRASF 2.04. Confira tudo com o provedor antes de usar.
- **EloTech**: as mensagens **não são assinadas**. Há prefeitura que pede "padrão de assinatura
  OASIS" (WS-Security), e o provedor não publica como assinar. **Onde a prefeitura exigir essa
  assinatura, a emissão não funciona.**
- **EloTech** só emite por lote: `emitir` devolve `NaoImplementado`, então use `emitir_lote` com um
  RPS. `consultar_lote` recebe o número do lote, e o cancelamento recebe a `ChaveAcesso` da nota
  em `codigo_verificacao`.
- **Betha** usa o mesmo endereço em produção e homologação, e o ambiente de testes é ativado no
  portal dela. `Ambiente::Homologacao` exige `endpoint_override`, para um teste não virar nota de
  verdade.
- Para os outros municípios, pegue o provedor pelo nome e informe o endereço. Sem ele, a chamada
  falha antes do envio.
- Municípios podem migrar para o Padrão Nacional, inclusive os do catálogo; várias prefeituras
  desligaram o webservice ABRASF em 2026. Confira a situação do município antes de integrar.
- `endpoint_override` sempre é aceito e vale mais que o endereço do catálogo.

```rust,ignore
use fiscal_nfse_mun::{Ambiente, CredenciaisProvedor, ProviderCtx, registry};

let provedor = registry::resolve_por_nome("Fiorilli").unwrap();
let mut ctx = ProviderCtx::novo(Ambiente::Producao, pfx, "senha do certificado");
ctx.codigo_municipio = Some("0000000".into()); // código IBGE do município
ctx.endpoint_override = Some("https://endereco-da-prefeitura/IssWebWS".into());
ctx.credenciais = Some(CredenciaisProvedor {
    usuario: Some(usuario),
    senha: Some(senha),
    ..Default::default()
});
```

### Perfil próprio

Para um provedor ABRASF que o crate não traz, crie um `AbrasfProfile` a partir da versão e troque
só o que muda:

```rust
use fiscal_nfse_mun::abrasf::{AbrasfProfile, SoapStyle, VersaoAbrasf};

let perfil = AbrasfProfile::novo(VersaoAbrasf::V2_02)
    .com_soap_style(SoapStyle::CabecDadosSemSufixo)
    .com_namespace_servico("http://nfse.exemplo.gov.br/ws")
    .com_soap_action("http://nfse.exemplo.gov.br/ws/{op}");
```

As funções `abrasf::executar_*` recebem o perfil e o endereço.

## Uso

O nome usado no código é `fiscal_nfse_mun`. O envio exige a feature `client`:

```bash
cargo add fiscalbr-nfse-mun --features client
```

```rust,ignore
use fiscal_nfse_mun::registry;

if let Some(provedor) = registry::resolve("3550308") {
    let saida = provedor.emitir(&input, &ctx).await?;
}
```

Projeto no GitHub: <https://github.com/gladson/fiscal-rs>

## License

MIT No Attribution (MIT-0) — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).
