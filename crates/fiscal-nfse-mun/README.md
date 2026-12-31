# fiscalbr-nfse-mun

NFS-e de municípios com sistema próprio, com interface única (`MunicipalProvider`),
motor ABRASF `1.00–2.04`, catálogo IBGE e provedores Tiers 1, 2 e 3. Para NF-e e NFC-e,
o ponto de entrada é o crate [`fiscalbr`](https://crates.io/crates/fiscalbr).

**MSRV:** Rust `1.88`.

Para municípios que aderiram ao Ambiente Nacional, use
[`fiscalbr-nfse`](https://crates.io/crates/fiscalbr-nfse).
`registry::is_municipal(ibge)` informa se há provedor próprio registrado para o município.

> **Nota de maturidade (experimental em perfis não validados):** os provedores abaixo foram
> construídos a partir de WSDLs, XSDs e manuais públicos das prefeituras e testados contra
> servidores locais simulados. A maioria dos perfis ainda **não foi testada com certificado real
> em servidor governamental**. Confira as capacidades (`provedor.capabilities()`), valide em
> homologação e informe `ProviderCtx::endpoint_override` sempre que o município operar em URL
> própria.

## Provedores registrados

### Tier 1

| Provedor | Padrão | Municípios no catálogo | Autenticação |
|----------|--------|------------------------|--------------|
| `SAOPAULO` | PMSP próprio (`v1`/`v2`, com IBS/CBS) | São Paulo (`3550308`) | Certificado (mTLS) |
| `ISSNet` | ABRASF `2.04` | Brasília (`5300108`), Goiânia (`5208707`), Macapá (`1600303`), Ribeirão Preto (`3543402`) | Certificado (mTLS) |
| `Giss` | ABRASF `2.04` (`aliquota_dividir_100 = true`) | Maceió (`2704302`), Guarulhos (`3518800`), Santo André (`3547809`), Caraguatatuba (`3513801`) | Certificado (mTLS) |
| `DSF` | ABRASF `2.03` | Sorocaba (`3552205`), Belém (`1501402`), Campinas (`3509502`), Campo Grande (`5002704`), Teresina (`2211001`), João Pessoa (`2507507`) | Certificado (mTLS) |
| `WebISS` | ABRASF `2.02` | Aracaju (`2800308`), Palmas (`1721000`) | Certificado (mTLS) e/ou usuário/senha |
| `Simpliss` | DPS Nacional `1.02` em endpoint municipal + ABRASF `2.03` | Santana de Parnaíba (`3547304`), Presidente Prudente (`3541406`) | Certificado (mTLS) |

### Tier 2 (ABRASF)

| Provedor | ABRASF | Autenticação | Município no catálogo |
|----------|--------|--------------|-----------------------|
| `Fiorilli` | `2.01` | Usuário e senha, no corpo SOAP | Nenhum (usar `endpoint_override`) |
| `Betha` | `2.02` | Certificado (mTLS) | Lages (`4209300`) |
| `Pronim` / `Pronim 2.02` | `2.03` / `2.02` | Certificado (mTLS) | Nenhum (usar `endpoint_override`) |
| `EloTech` | `2.03` (esquema próprio) | Senha, no XML | Nenhum (usar `endpoint_override`) |
| `Tributus` | `2.04`, **perfil não confirmado com o provedor** | Não confirmada | Nenhum (usar `endpoint_override`) |
| `Sintese` | `2.04`, **perfil não confirmado com o provedor** | Não confirmada | Nenhum (usar `endpoint_override`) |

### Tier 3

| Provedor | Padrão | Municípios no catálogo | Autenticação |
|----------|--------|------------------------|--------------|
| `IPM` | XML proprietário `<nfse>` (Atende.Net `2.9`) | Cascavel (`4104808`), Rio do Sul (`4214805`), Timbó (`4218202`) | Usuário/senha (Basic) e mTLS |
| `EL` | ABRASF `2.04` JAX-WS (`NfseWSService`) | Porto Velho (`1100205`) | mTLS, usuário/senha ou token |
| `ISSSalvador` | ABRASF `1.00` WCF (Nota Salvador) | Salvador (`2927408`) | Certificado (mTLS) |
| `GINFES` | ABRASF `1.00` / V3 (`ServiceGinfesImpl`) | São Bernardo do Campo (`3548708`) | Certificado (mTLS) |

## Observações e proteções de homologação

- **Proteções de homologação (`endpoint_override` obrigatório):**
  - **Betha** usa o mesmo endereço em produção e homologação; `Ambiente::Homologacao` exige
    `endpoint_override` para evitar emissão real acidental.
  - **IPM** e **SAOPAULO** não distinguem homologação de produção no cancelamento no mesmo
    endpoint; `cancelar()` em `Ambiente::Homologacao` exige `endpoint_override` explícito.
  - **EL** não possui URL pública de homologação no catálogo; informe `endpoint_override`.
- **Municípios fora do catálogo:** todos os provedores recusam município sem mapeamento quando
  não há `endpoint_override`, evitando fallback silencioso para outro município. Resolva o
  provedor via `registry::resolve_por_nome(...)` e informe `codigo_municipio` e
  `endpoint_override` (no `IPM`, informe também `codigo_tom` se o município não estiver mapeado).
- **Tributus e Sintese** não publicam documentação técnica; versão, namespace, `SOAPAction` e
  operações seguem o padrão ABRASF `2.04` e devem ser confirmados com o provedor antes do uso.
- **EloTech**: as mensagens **não são assinadas** (onde a prefeitura exigir WS-Security/OASIS, a
  emissão não funciona) e a emissão ocorre apenas em lote (`emitir` devolve `NaoImplementado`;
  use `emitir_lote` com um RPS).
- **ISSSalvador**: o cancelamento via webservice é desabilitado pela SEFAZ Salvador
  (`capabilities().cancelar == false`).
- **SAOPAULO**: a emissão é unitária via `emitir()` (`emitir_lote_sincrono` e
  `emitir_lote_assincrono` são `false` em `capabilities()`).
- Municípios podem migrar para o Padrão Nacional a qualquer momento; confirme a situação atual da
  prefeitura antes de integrar.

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

### Perfil ABRASF próprio

Para um provedor ABRASF que o crate não traz, crie um `AbrasfProfile` a partir da versão
(`1.00`, `2.01`, `2.02`, `2.03` ou `2.04`) e ajuste apenas o necessário:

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
