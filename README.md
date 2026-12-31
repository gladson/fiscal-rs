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

Em 28/12/2026, a versão publicada do `fiscalbr` no crates.io e do
`@immensa3g/fiscalbr` no npm é a 0.8.4. Estas mudanças entraram na `master` depois
dela e só chegam aos pacotes na próxima publicação:

- FCP-ST dos itens com CSOSN somado no `vFCPST` e no `vNF`
  ([#41](https://github.com/gladson/fiscal-rs/pull/41));
- emitente MEI, `CRT` 4 ([#42](https://github.com/gladson/fiscal-rs/pull/42));
- cliente **experimental** da NFS-e Nacional, com emissão, consultas, eventos e distribuição
  pelo ADN: no `fiscalbr-nfse`, na feature `national-client`
  ([#45](https://github.com/gladson/fiscal-rs/pull/45)), e no pacote npm
  ([#46](https://github.com/gladson/fiscal-rs/pull/46)).
- Leitura de arquivos INI de NF-e, NFC-e, MDF-e, NFS-e e eventos, no crate novo
  [`fiscalbr-ini`](crates/fiscal-ini).
- PDF do DANFE, DANFCE, DAMDFE e DANFSe, no crate novo [`fiscalbr-pdf`](crates/fiscal-pdf) e no
  pacote npm.
- Leitura do XML de NF-e, NFC-e e MDF-e e conferência da assinatura, no Rust e no pacote npm.

## Migração para fiscalbr

Os pacotes Rust agora usam o prefixo `fiscalbr-` e mantêm os nomes de biblioteca
e imports Rust (`fiscal_core`, `fiscal_crypto`, `fiscal_sefaz`, entre outros).
Atualize dependências Cargo para `fiscalbr`, `fiscalbr-core`,
`fiscalbr-crypto`, `fiscalbr-sefaz`, `fiscalbr-xsd`, `fiscalbr-cte`,
`fiscalbr-mdfe`, `fiscalbr-nfse` e `fiscalbr-nfse-mun`. No Node, use
`npm install @immensa3g/fiscalbr`; os binários de plataforma são instalados
como dependências opcionais.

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

- **Ciclo completo NF-e/NFC-e**: geração, assinatura, autorização, eventos, cancelamento, inutilização
- **Typestate pattern**: `InvoiceBuilder<Draft>` → `<Built>` → `<Signed>` — erros impossíveis em compilação
- **Todos os ICMS**: 15 CST (00-90) + 10 CSOSN (101-900), ICMSPart, ICMSST, ICMSUFDest
- **Todos os tributos**: PIS, COFINS (Aliq/Qtde/NT/Outr/ST), IPI, II, ISSQN
- **Crypto nativo**: carregamento PFX, assinatura XML-DSig RSA-SHA1 C14N, mTLS — sem child_process
- **Zero float drift**: valores monetários em centavos `i64` (`10000` = R$ 100,00)
- **Newtypes validados**: `TaxId`, `Gtin`, `Ncm`, `Cfop` — parse, don't validate
- **Layout 4.00**: schema SEFAZ atual
- **FFI-ready**: uma base Rust → PyO3, napi-rs, wasm-bindgen, UniFFI

## Workspace

| Pacote | Descrição | Versão |
|--------|-----------|--------|
| [`fiscalbr`](.) | Fachada que reexporta core, crypto e sefaz | [![](https://img.shields.io/crates/v/fiscalbr.svg)](https://crates.io/crates/fiscalbr) |
| [`fiscalbr-core`](crates/fiscal-core) | Tipos, cálculos, builder XML | [![](https://img.shields.io/crates/v/fiscalbr-core.svg)](https://crates.io/crates/fiscalbr-core) |
| [`fiscalbr-crypto`](crates/fiscal-crypto) | Certificados e assinatura XML | [![](https://img.shields.io/crates/v/fiscalbr-crypto.svg)](https://crates.io/crates/fiscalbr-crypto) |
| [`fiscalbr-sefaz`](crates/fiscal-sefaz) | URLs SEFAZ, builders, respostas e cliente assíncrono | [![](https://img.shields.io/crates/v/fiscalbr-sefaz.svg)](https://crates.io/crates/fiscalbr-sefaz) |
| [`fiscalbr-xsd`](crates/fiscal-xsd) | Validação contra os schemas XSD oficiais | [![](https://img.shields.io/crates/v/fiscalbr-xsd.svg)](https://crates.io/crates/fiscalbr-xsd) |
| [`fiscalbr-cte`](crates/fiscal-cte) | CT-e, CT-e OS, GTV-e e BP-e | [![](https://img.shields.io/crates/v/fiscalbr-cte.svg)](https://crates.io/crates/fiscalbr-cte) |
| [`fiscalbr-mdfe`](crates/fiscal-mdfe) | MDF-e | [![](https://img.shields.io/crates/v/fiscalbr-mdfe.svg)](https://crates.io/crates/fiscalbr-mdfe) |
| [`fiscalbr-nfse`](crates/fiscal-nfse) | NFS-e Nacional | [![](https://img.shields.io/crates/v/fiscalbr-nfse.svg)](https://crates.io/crates/fiscalbr-nfse) |
| [`fiscalbr-nfse-mun`](crates/fiscal-nfse-mun) | NFS-e de sistemas municipais | [![](https://img.shields.io/crates/v/fiscalbr-nfse-mun.svg)](https://crates.io/crates/fiscalbr-nfse-mun) |
| [`fiscalbr-nfse-via`](crates/fiscal-nfse-via) | **Experimental.** NFS-e Via (pedágio), leiaute 1.01 | [![](https://img.shields.io/crates/v/fiscalbr-nfse-via.svg)](https://crates.io/crates/fiscalbr-nfse-via) |
| [`fiscalbr-ini`](crates/fiscal-ini) | Leitura de INI de NF-e, NFC-e, MDF-e e NFS-e | [![](https://img.shields.io/crates/v/fiscalbr-ini.svg)](https://crates.io/crates/fiscalbr-ini) |
| [`fiscalbr-ibscbs`](crates/fiscal-ibscbs) | **Experimental.** Alíquotas, cálculo e tabelas do IBS e da CBS | [![](https://img.shields.io/crates/v/fiscalbr-ibscbs.svg)](https://crates.io/crates/fiscalbr-ibscbs) |
| [`fiscalbr-pdf`](crates/fiscal-pdf) | PDF do DANFE, DANFCE, DAMDFE e DANFSe | [![](https://img.shields.io/crates/v/fiscalbr-pdf.svg)](https://crates.io/crates/fiscalbr-pdf) |
| [`@immensa3g/fiscalbr`](crates/fiscal-napi) | Binding para Node.js | [![](https://img.shields.io/npm/v/@immensa3g/fiscalbr.svg)](https://www.npmjs.com/package/@immensa3g/fiscalbr) |

O `fiscalbr-nfse-via` é experimental: não foi validado no Ambiente Nacional, e as rotas e
os campos da API REST ainda precisam ser confirmados no Swagger. Não use em produção.

O `fiscalbr-ibscbs` também é experimental: a API pode mudar entre versões 0.x.
O suporte a IBS/CBS documentado não equivale a apuração fiscal nem a garantia de
vigência futura das alíquotas.

A NFS-e Nacional usa o `fiscalbr-nfse`. A feature `national-client` emite a DPS, consulta
notas, registra eventos e recebe documentos do ADN. É experimental: nunca foi testada com
certificado real nem contra os servidores oficiais. A maior parte dos campos do JSON ainda
precisa ser confirmada no Swagger, e rotas e campos podem ser trocados na configuração. Veja
o [README do crate](crates/fiscal-nfse/README.md) e o
[do pacote npm](crates/fiscal-napi/README.md).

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
