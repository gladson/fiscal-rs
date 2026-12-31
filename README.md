<p align="center">
  <img src="assets/logo-200.png" alt="fiscalbr logo" width="120" />
</p>

<p align="center">
  <strong>fiscalbr</strong><br>
  <em>Biblioteca Rust de alta performance para documentos fiscais brasileiros (NF-e / NFC-e)</em>
</p>

<p align="center">
  <a href="https://crates.io/crates/fiscalbr"><img src="https://img.shields.io/crates/v/fiscalbr.svg" alt="crates.io" /></a>
  <a href="https://docs.rs/fiscalbr"><img src="https://docs.rs/fiscalbr/badge.svg" alt="docs.rs" /></a>
  <a href="https://github.com/gladson/fiscal-rs/actions/workflows/ci.yml"><img src="https://github.com/gladson/fiscal-rs/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://codecov.io/gh/gladson/fiscal-rs"><img src="https://codecov.io/gh/gladson/fiscal-rs/branch/master/graph/badge.svg" alt="coverage" /></a>
  <a href="https://www.npmjs.com/package/@immensa3g/fiscalbr"><img src="https://img.shields.io/npm/v/@immensa3g/fiscalbr.svg?label=npm" alt="npm" /></a>
  <a href="https://fiscal-rs-docs.vercel.app/"><img src="https://img.shields.io/badge/docs-passing-brightgreen" alt="docs" /></a>
  <a href="https://github.com/gladson/fiscal-rs/blob/master/LICENSE"><img src="https://img.shields.io/crates/l/fiscalbr.svg" alt="license" /></a>
</p>

<p align="center">
  <a href="https://fiscal-rs-docs.vercel.app/">Documentação</a> &middot;
  <a href="https://docs.rs/fiscalbr">API Reference</a> &middot;
  <a href="https://fiscal-rs-docs.vercel.app/docs/benchmarks">Benchmarks</a>
</p>

---

Port em Rust do [sped-nfe](https://github.com/nfephp-org/sped-nfe), com tipos
algébricos, typestate pattern e suporte a documentos fiscais brasileiros. Os
números de testes e benchmarks variam com o commit; consulte os checks do commit
usado em vez de tratar esta página como uma contagem permanente.

Durante o desenvolvimento, [contribuímos 370 testes de volta ao sped-nfe](https://github.com/nfephp-org/sped-nfe/pull/1313) (PR #1313, mergeado).

## Quick Start

```bash
cargo add fiscalbr
```

O pacote se chama `fiscalbr`, mas o nome usado no código é `fiscal`. Valores em
dinheiro são inteiros em centavos: `Cents(10000)` é R$ 100,00.

```rust
use fiscal::FiscalError;
use fiscal::newtypes::{Cents, IbgeCode, Rate};
use fiscal::types::{
    InvoiceItemData, InvoiceModel, IssuerData, PaymentData, RecipientData, SefazEnvironment,
    TaxRegime,
};
use fiscal::xml_builder::InvoiceBuilder;

fn main() -> Result<(), FiscalError> {
    let emitente = IssuerData::new(
        "12345678000195",
        "123456789012",
        "Minha Empresa Ltda",
        TaxRegime::SimplesNacional,
        "SP",
        IbgeCode("3550308".to_string()),
        "Sao Paulo",
        "Rua Principal",
        "100",
        "Centro",
        "01001000",
    );

    let destinatario = RecipientData::new("12345678909", "Maria da Silva")
        .street("Rua das Flores")
        .street_number("200")
        .district("Centro")
        .city_code(IbgeCode("3550308".to_string()))
        .city_name("Sao Paulo")
        .state_code("SP")
        .zip_code("01002000");

    let item = InvoiceItemData::new(
        1,                 // número do item
        "001",             // código do produto
        "Produto de teste",
        "18069000",        // NCM
        "5102",            // CFOP
        "UN",
        1.0,               // quantidade
        Cents(10000),      // preço unitário
        Cents(10000),      // total do item
        "102",             // CSOSN (Simples Nacional)
        Rate(0),           // alíquota de ICMS
        Cents(0),          // valor de ICMS
        "99",              // CST do PIS
        "99",              // CST da COFINS
    );

    let nota = InvoiceBuilder::new(emitente, SefazEnvironment::Homologation, InvoiceModel::Nfe)
        .series(1)
        .invoice_number(1)
        .operation_nature("VENDA")
        .recipient(destinatario)
        .add_item(item)
        .payments(vec![PaymentData::new("01", Cents(10000))]) // 01 = dinheiro
        .build()?;

    println!("Chave de acesso: {}", nota.access_key());
    println!("{}", nota.xml());
    Ok(())
}
```

### Node.js

O mesmo núcleo Rust roda no Node.js via addon nativo ([napi-rs](https://napi.rs)),
publicado como [`@immensa3g/fiscalbr`](https://www.npmjs.com/package/@immensa3g/fiscalbr).

```bash
npm install @immensa3g/fiscalbr
```

```javascript
import { buildInvoice } from '@immensa3g/fiscalbr';

const { xml, accessKey } = buildInvoice({
  model: 'nfe',
  environment: 'homologation',
  operationNature: 'VENDA',
  issuer: {
    taxId: '12345678000199',
    stateTaxId: '123456789',
    companyName: 'Minha Empresa',
    taxRegime: 'simplesNacional',
    stateCode: 'SP',
    cityCode: '3550308',
    cityName: 'Sao Paulo',
    street: 'Av Paulista',
    streetNumber: '1000',
    district: 'Bela Vista',
    zipCode: '01310100',
  },
  items: [{
    itemNumber: 1,
    productCode: '001',
    description: 'Produto Teste',
    ncm: '18069000',
    cfop: '5102',
    unitOfMeasure: 'UN',
    quantity: 1,
    unitPrice: 10000,   // R$ 100,00 em centavos
    totalPrice: 10000,
    icmsCst: '102',
    icmsRate: 0,
    icmsAmount: 0,
    pisCst: '99',
    cofinsCst: '99',
  }],
});

console.log(`Chave: ${accessKey}`); // 44 dígitos
console.log(xml);
```

Os pacotes npm iniciais incluem binários pré-compilados para Linux x64 GNU,
Linux arm64 GNU e Windows x64 MSVC. O CI executa smoke tests de runtime do
binding Node e monta quatro tarballs completos (a fachada e os três pacotes
opcionais); isso cobre os artefatos npm, enquanto o suporte Rust permanece
mais amplo e não é reduzido por essa matriz inicial.

O pacote raiz é `@immensa3g/fiscalbr`; não existe pacote npm sem escopo chamado
`fiscalbr`. As funções da NFS-e Via e as de cálculo e conferência do IBS e da CBS
(`calcularIbsCbs`, `conferirNfe` e `conferirNfse`) são experimentais no npm.

## Versão publicada e `master`

A versão publicada atual do `fiscalbr` no crates.io e do `@immensa3g/fiscalbr` no npm é a `0.8.5`.
Estas mudanças entraram na `master` para a próxima versão:

- **MSRV atualizado para Rust `1.88`** em todos os crates do workspace;
- **MDF-e 3.00 completo (`fiscalbr-mdfe`, `fiscalbr-sefaz::mdfe` e Node.js):** grupos 3.00 completos,
  emitente CPF, QR Code (`put_mdfe_qr_code`), 7 eventos oficiais (`110111` a `110118`), 21 XSDs
  SVRS adicionados ao pacote MDF-e em `fiscalbr-xsd`, cliente SVRS assíncrono com 6 serviços
  (**experimental**, ainda não validado em servidor real) e binding Node.js (`MdfeClient`);
- **Classificação Tributária SVRS CFF e `fiscalbr-ibscbs` (experimental):** `CatalogoTributario`
  (estático embarcado + carga JSON CFF sem rede e sem ponto flutuante), Anexos NCM/NBS, `cIndOp`,
  cliente mTLS `CffClient` com cache diário de 24h em `fiscal-sefaz::cff` (e no Node.js) e motor
  completo de IBS, CBS e Imposto Seletivo (monofasia, crédito presumido, tributação regular e base
  NF-e);
- **NFS-e Nacional 1.02 e Municipal:** download oficial de DANFSE (`obter_danfse`), consulta de
  parâmetros municipais (6 rotas) e parser `<NFSe>`/`<evento>` em `fiscalbr-nfse`; motor ABRASF
  `1.00–2.04`, catálogo IBGE, provedores Tiers 1, 2 e 3 (com suporte a `endpoint_override`,
  proteções de homologação e notas sobre perfis ainda não testados em servidor real) e
  `NfseMunicipalClient` no Node.js;
- **Novos crates [`fiscalbr-pdf`](crates/fiscal-pdf) e [`fiscalbr-ini`](crates/fiscal-ini):**
  geração de DANFE (A4 clássico e RTC), DANFCE (bobina 80/58 mm e A4), DAMDFE e DANFSE em Rust puro,
  e adaptador INI para NF-e/NFC-e, MDF-e, NFS-e e eventos — ambos expostos no
  `@immensa3g/fiscalbr`;
- **Parsers XML tipados e assinatura:** `parse_nfe_xml`, `parse_mdfe_xml`, `conferir_nfe_xml`,
  `verify_xml_signature` e correção de C14N na resolução de entidades XML.

## Migração para fiscalbr

Os pacotes Rust usam o prefixo `fiscalbr-` e mantêm os nomes de biblioteca e imports Rust
(`fiscal_core`, `fiscal_crypto`, `fiscal_sefaz`, entre outros). Atualize dependências Cargo para
`fiscalbr`, `fiscalbr-core`, `fiscalbr-crypto`, `fiscalbr-sefaz`, `fiscalbr-xsd`, `fiscalbr-cte`,
`fiscalbr-mdfe`, `fiscalbr-nfse`, `fiscalbr-nfse-mun`, `fiscalbr-nfse-via`, `fiscalbr-ibscbs`,
`fiscalbr-ini` e `fiscalbr-pdf`. No Node, use `npm install @immensa3g/fiscalbr`; os binários de
plataforma são instalados como dependências opcionais.

## Por que fiscalbr?

O ecossistema Rust para documentos fiscais brasileiros é fragmentado e incompleto:

| Feature | [nfe](https://crates.io/crates/nfe) | [Rust-Nfe-API](https://github.com/leonardo-matheus/Rust-Nfe-API) | [Fiscalidade](https://github.com/risoflora/fiscalidade) | **fiscal-rs** |
|---|:---:|:---:|:---:|:---:|
| NF-e (modelo 55) | Structs | Parse/Serialize | Transmit | **Full** |
| NFC-e (modelo 65) | - | Yes | ? | **Yes** |
| Geração XML 4.00 | - | Yes | - | **Yes** |
| SEFAZ mTLS | - | - | Yes | **Yes** |
| Certificado PFX/X.509 | - | - | Yes | **Yes** |
| XMLDSig C14N | - | - | Yes | **Yes** |
| Todos os impostos (ICMS/PIS/COFINS/IPI/II/ISSQN) | - | - | - | **Yes** |
| Contingência (SVCAN/SVCRS/EPEC) | - | - | - | **Yes** |
| QR Code NFC-e (v2 + v3) | - | - | - | **Yes** |
| Protocolo (nfeProc) | - | - | - | **Yes** |
| Eventos (cancel/CCe/manifest) | - | - | - | **Yes** |
| TXT → XML (SPED) | - | - | - | **Yes** |
| Testes | Few | Some | Some | **2.200+** |
| crates.io | Yes | No | Yes | [**Yes**](https://crates.io/crates/fiscalbr) |

## Benchmarks

Containers Docker idênticos: **1 CPU, 512 MB RAM**. [Metodologia completa →](https://fiscal-rs-docs.vercel.app/docs/benchmarks)

| Operação | Rust | Bun/TS | PHP | Rust vs Bun | Rust vs PHP |
|----------|-----:|-------:|----:|:-----------:|:-----------:|
| **invoice_builder** | 27 µs | 49 µs | 427 µs | **1.8x** | **16x** |
| **sign_xml** | 996 µs | 1.9 ms | 3.4 ms | **1.9x** | **3.4x** |
| tag_nested_item | 3.0 µs | 7.0 µs | 9.7 µs | **2.3x** | **3.2x** |
| serialize_icms00 | 829 ns | 1.0 µs | 3.3 µs | **1.2x** | **4.0x** |
| tag_simple_text | 122 ns | 224 ns | 1.0 µs | **1.8x** | **8.5x** |
| escape_xml_clean | 40 ns | 111 ns | 124 ns | **2.8x** | **3.1x** |

Reproduza você mesmo:

```bash
./benchmarks/run_all.sh   # requer Docker
```

## Features

- **MSRV Rust `1.88`**: compatibilidade verificada em CI para todo o workspace
- **Ciclo completo NF-e/NFC-e**: geração, assinatura, autorização, eventos, cancelamento, inutilização e leitura tipada (`parse_nfe_xml`)
- **MDF-e 3.00 completo**: quatro modais, emitente CPF/CNPJ, QR Code, 7 eventos, XSDs SVRS e cliente SVRS (experimental)
- **NFS-e Nacional 1.02 e Municipal**: DPS/eventos 1.02, DANFSE, parâmetros municipais, parser `<NFSe>`/`<evento>`, motor ABRASF `1.00–2.04` e provedores Tiers 1, 2 e 3
- **IBS, CBS, IS e SVRS CFF (experimental)**: cálculo, conferência, `CatalogoTributario` estático/JSON e `CffClient` mTLS com cache 24h
- **PDFs e INI nativos**: DANFE (A4/RTC), DANFCE (80/58 mm e A4), DAMDFE e DANFSE em Rust puro + adaptador INI para todos os documentos
- **Typestate pattern**: `InvoiceBuilder<Draft>` → `<Built>` → `<Signed>` — erros impossíveis em compilação
- **Todos os ICMS e tributos**: 15 CST (00-90), 10 CSOSN (101-900), ICMSPart, ICMSST, ICMSUFDest, PIS, COFINS, IPI, II e ISSQN
- **Crypto nativo**: carregamento PFX, assinatura XML-DSig C14N (com verificação `verify_xml_signature`), mTLS — sem child_process
- **Zero float drift**: valores monetários em centavos `i64` (`10000` = R$ 100,00)
- **Newtypes validados**: `TaxId`, `Gtin`, `Ncm`, `Cfop` — parse, don't validate
- **FFI-ready**: uma base Rust → napi-rs (`@immensa3g/fiscalbr`)

## Workspace

O workspace reúne **13 crates publicados** no crates.io e o binding Node.js no npm:

| Pacote | Descrição | Versão |
|--------|-----------|--------|
| [`fiscalbr`](.) | Fachada que reexporta core, crypto e sefaz | [![](https://img.shields.io/crates/v/fiscalbr.svg)](https://crates.io/crates/fiscalbr) |
| [`fiscalbr-core`](crates/fiscal-core) | Tipos, cálculos, builder e parser XML (`parse_nfe_xml`) | [![](https://img.shields.io/crates/v/fiscalbr-core.svg)](https://crates.io/crates/fiscalbr-core) |
| [`fiscalbr-crypto`](crates/fiscal-crypto) | Certificados, assinatura XML-DSig C14N e `verify_xml_signature` | [![](https://img.shields.io/crates/v/fiscalbr-crypto.svg)](https://crates.io/crates/fiscalbr-crypto) |
| [`fiscalbr-sefaz`](crates/fiscal-sefaz) | Clientes assíncronos SEFAZ (NF-e/NFC-e), MDF-e SVRS (**experimental**) e CFF mTLS (**experimental**) | [![](https://img.shields.io/crates/v/fiscalbr-sefaz.svg)](https://crates.io/crates/fiscalbr-sefaz) |
| [`fiscalbr-xsd`](crates/fiscal-xsd) | Validação contra os schemas XSD oficiais (NF-e, CT-e, BP-e, MDF-e SVRS, NFS-e) | [![](https://img.shields.io/crates/v/fiscalbr-xsd.svg)](https://crates.io/crates/fiscalbr-xsd) |
| [`fiscalbr-cte`](crates/fiscal-cte) | CT-e, CT-e OS, GTV-e e BP-e | [![](https://img.shields.io/crates/v/fiscalbr-cte.svg)](https://crates.io/crates/fiscalbr-cte) |
| [`fiscalbr-mdfe`](crates/fiscal-mdfe) | MDF-e 3.00 completo (grupos 3.00, emitente CPF, QR Code, 7 eventos e `parse_mdfe_xml`) | [![](https://img.shields.io/crates/v/fiscalbr-mdfe.svg)](https://crates.io/crates/fiscalbr-mdfe) |
| [`fiscalbr-nfse`](crates/fiscal-nfse) | NFS-e Nacional 1.01/1.02, parser `<NFSe>`/`<evento>` e cliente Sefin/ADN/DANFSE/parâmetros (**experimental**) | [![](https://img.shields.io/crates/v/fiscalbr-nfse.svg)](https://crates.io/crates/fiscalbr-nfse) |
| [`fiscalbr-nfse-mun`](crates/fiscal-nfse-mun) | NFS-e municipal: motor ABRASF `1.00–2.04`, catálogo IBGE e provedores Tiers 1, 2 e 3 (**experimental** em perfis não validados) | [![](https://img.shields.io/crates/v/fiscalbr-nfse-mun.svg)](https://crates.io/crates/fiscalbr-nfse-mun) |
| [`fiscalbr-nfse-via`](crates/fiscal-nfse-via) | **Experimental.** NFS-e Via (pedágio), leiaute 1.01 | [![](https://img.shields.io/crates/v/fiscalbr-nfse-via.svg)](https://crates.io/crates/fiscalbr-nfse-via) |
| [`fiscalbr-ibscbs`](crates/fiscal-ibscbs) | **Experimental.** Motor IBS/CBS/IS, `CatalogoTributario` (estático + JSON CFF), Anexos NCM/NBS e `cIndOp` | [![](https://img.shields.io/crates/v/fiscalbr-ibscbs.svg)](https://crates.io/crates/fiscalbr-ibscbs) |
| [`fiscalbr-ini`](crates/fiscal-ini) | Adaptador INI para NF-e/NFC-e, MDF-e, NFS-e e eventos | [![](https://img.shields.io/crates/v/fiscalbr-ini.svg)](https://crates.io/crates/fiscalbr-ini) |
| [`fiscalbr-pdf`](crates/fiscal-pdf) | Geração em Rust puro de DANFE (A4/RTC), DANFCE (80/58 mm e A4), DAMDFE e DANFSE | [![](https://img.shields.io/crates/v/fiscalbr-pdf.svg)](https://crates.io/crates/fiscalbr-pdf) |
| [`@immensa3g/fiscalbr`](crates/fiscal-napi) | Binding nativo para Node.js (NF-e/NFC-e, MDF-e, NFS-e, IBS/CBS/CFF, INI, PDF e parsers) | [![](https://img.shields.io/npm/v/@immensa3g/fiscalbr.svg)](https://www.npmjs.com/package/@immensa3g/fiscalbr) |

O `fiscalbr-nfse-via` é **experimental**: não foi validado no Ambiente Nacional, e as rotas e
os campos da API REST ainda precisam ser confirmados no Swagger. Não use em produção.

O `fiscalbr-ibscbs` e o cliente `fiscal-sefaz::cff::CffClient` também são **experimentais**: a API
pode mudar entre versões 0.x e o cliente CFF ainda não foi testado com certificado real no portal
da SVRS. O suporte a IBS/CBS/IS documentado não equivale a apuração fiscal nem a garantia de
vigência futura das alíquotas.

A NFS-e Nacional usa o `fiscalbr-nfse`. A feature `national-client` emite a DPS, consulta
notas, baixa DANFSE, consulta parâmetros municipais (6 rotas), registra eventos e recebe documentos
do ADN. É **experimental**: nunca foi testada com certificado real nem contra os servidores
oficiais. A maior parte dos campos do JSON ainda precisa ser confirmada no Swagger, e rotas e
campos podem ser trocados na configuração. Veja o [README do crate](crates/fiscal-nfse/README.md) e
o [do pacote npm](crates/fiscal-napi/README.md).

Na NFS-e municipal (`fiscalbr-nfse-mun`), vários provedores Tiers 1, 2 e 3 (como `Tributus`,
`Sintese` e demais perfis construídos a partir de WSDLs/manuais públicos) ainda não foram
testados contra servidores reais das prefeituras; use `endpoint_override` quando necessário e
consulte as proteções de homologação (`Betha`, `IPM` e cancelamento de `SAOPAULO`) no
[README do `fiscalbr-nfse-mun`](crates/fiscal-nfse-mun/README.md). Da mesma forma, o cliente SVRS
do MDF-e em `fiscal-sefaz::mdfe` permanece **experimental** até validação com certificado real em
ambiente governamental.

## Convenções de valores

| Tipo | Armazenamento | Exemplo | Significado |
|------|---------------|---------|-------------|
| Dinheiro (vProd, vNF) | `Cents(i64)` | `Cents(1050)` | R$ 10,50 |
| Alíquota ICMS (pICMS) | `Rate(i64)` centésimos | `Rate(1800)` | 18,0000% |
| Alíquota PIS/COFINS | `Rate4(i64)` décimos de milésimo | `Rate4(16500)` | 1,6500% |

## Metodologia de porting

1. **Portar todos os testes 1:1** do PHP/TypeScript
2. **Implementar código Rust** até todos passarem
3. **Validar** contra ambiente de homologação SEFAZ real
4. **Contribuir de volta**: 370 testes enviados ao [sped-nfe original](https://github.com/nfephp-org/sped-nfe/pull/1313) (cobertura 40% → 86,5%)

## Contribuindo

```bash
git clone --recurse-submodules https://github.com/gladson/fiscal-rs
./scripts/install-hooks.sh   # instala pre-push hook
cargo test
```

Usamos [conventional commits](https://www.conventionalcommits.org/) e [release-plz](https://release-plz.ieni.dev/) para releases automáticos. Veja o [guia completo de contribuição](https://fiscal-rs-docs.vercel.app/docs/contributing).

## Agradecimentos

Um agradecimento enorme a [**@robmachado**](https://github.com/robmachado) — criador e mantenedor do sped-nfe — e [**@gersonfs**](https://github.com/gersonfs), contribuidor ativo do projeto. Ambos me receberam de braços abertos nos PRs, consideraram minhas contribuições com seriedade e geraram discussões que melhoraram tanto o sped-nfe quanto o fiscal-rs. O fiscal-rs só existe porque o sped-nfe pavimentou o caminho por mais de uma década. Obrigado por manter o ecossistema fiscal brasileiro vivo e aberto.

Também deixamos nosso agradecimento à comunidade do Projeto ACBr pela contribuição histórica como referência no ecossistema fiscal brasileiro.

## Projetos relacionados

- [sped-nfe](https://github.com/nfephp-org/sped-nfe) — Implementação PHP de referência (2.400+ stars)
- [FinOpenPOS](https://fin-open-pos.johnenrique.tech/) — Port TypeScript (ancestral direto desta lib)
- [nfe](https://crates.io/crates/nfe) — Structs NF-e em Rust por Fernando Batels
- [Rust-Nfe-API](https://github.com/leonardo-matheus/Rust-Nfe-API) — Parser/serializer NF-e em Rust
- [Fiscalidade](https://github.com/risoflora/fiscalidade) — Transmissão SEFAZ em Rust

## License

MIT No Attribution (MIT-0) — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).
