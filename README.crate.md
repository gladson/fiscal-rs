# fiscalbr

Biblioteca Rust para documentos fiscais eletrônicos brasileiros: monta, assina e
transmite **NF-e** (modelo 55) e **NFC-e** (modelo 65).

## O que ela faz

- **Monta e lê o XML** no leiaute 4.00 a partir de tipos Rust (`InvoiceBuilder` e
  `parse_nfe_xml`), com a chave de acesso de 44 dígitos e os grupos de impostos.
- **Assina e verifica o XML** com certificado digital A1 (`.pfx`/`.p12`), C14N e
  `verify_xml_signature`.
- **Conversa com a SEFAZ**: autorização, consulta, cancelamento, carta de
  correção, inutilização, manifestação e distribuição de documentos; também traz
  o cliente SVRS de MDF-e (6 serviços, **experimental**) e o cliente mTLS SVRS CFF
  com cache diário de 24h (**experimental**).
- **Apoia a rotina de emissão**: contingência, QR Code da NFC-e, junção do
  protocolo de autorização e conversão de TXT para XML.

**MSRV:** Rust `1.88`.

## Como funciona

A nota passa por três etapas, e o compilador garante a ordem entre elas: você
preenche os dados no `InvoiceBuilder`, chama `build()` para gerar o XML e
`sign_with()` para assiná-lo. O XML assinado vai para a SEFAZ pelo
`SefazClient`, que é assíncrono e usa o mesmo certificado na conexão.

O pacote se chama `fiscalbr`, mas o nome usado no código é `fiscal`
(`use fiscal::...`).

## Instalação

```bash
cargo add fiscalbr
```

O cliente da SEFAZ é assíncrono; para usá-lo, adicione também o Tokio:

```bash
cargo add tokio --features full
```

## Exemplo: montar uma NF-e

Valores em dinheiro são inteiros em centavos: `Cents(10000)` é R$ 100,00.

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

## Exemplo: assinar e transmitir

Continuando com a `nota` do exemplo anterior:

```rust,no_run
use fiscal::certificate::{load_certificate, sign_xml};
use fiscal::sefaz::client::SefazClient;
use fiscal::types::SefazEnvironment;
use fiscal::xml_builder::{Built, InvoiceBuilder};

async fn transmitir(nota: InvoiceBuilder<Built>) -> Result<(), Box<dyn std::error::Error>> {
    let pfx = std::fs::read("certificado.pfx")?;
    let senha = std::env::var("CERTIFICADO_SENHA")?;

    let cert = load_certificate(&pfx, &senha)?;
    let assinada = nota.sign_with(|xml| sign_xml(xml, &cert.private_key, &cert.certificate))?;

    let sefaz = SefazClient::new(&pfx, &senha)?;
    let resposta = sefaz
        .authorize("SP", SefazEnvironment::Homologation, assinada.signed_xml(), "1")
        .await?;

    println!("{} - {}", resposta.status_code, resposta.status_message);
    Ok(())
}
```

Comece sempre em homologação (`SefazEnvironment::Homologation`): as notas
emitidas nesse ambiente não têm valor fiscal. Os códigos de imposto dos exemplos
são ilustrativos; os corretos dependem da sua operação.

## Outros documentos

O `fiscalbr` reúne [`fiscalbr-core`](https://crates.io/crates/fiscalbr-core),
[`fiscalbr-crypto`](https://crates.io/crates/fiscalbr-crypto) e
[`fiscalbr-sefaz`](https://crates.io/crates/fiscalbr-sefaz). Os demais documentos
têm crates próprios, instalados à parte:

| Crate | Para que serve |
|-------|----------------|
| [`fiscalbr-cte`](https://crates.io/crates/fiscalbr-cte) | CT-e, CT-e OS, GTV-e e BP-e |
| [`fiscalbr-mdfe`](https://crates.io/crates/fiscalbr-mdfe) | MDF-e 3.00 completo (emitente CPF, QR Code, 7 eventos e `parse_mdfe_xml`) |
| [`fiscalbr-nfse`](https://crates.io/crates/fiscalbr-nfse) | NFS-e Nacional 1.01/1.02, parser `<NFSe>`/`<evento>` e cliente Sefin/ADN/DANFSE/parâmetros (experimental) |
| [`fiscalbr-nfse-mun`](https://crates.io/crates/fiscalbr-nfse-mun) | NFS-e municipal (ABRASF `1.00–2.04`, catálogo IBGE e provedores Tiers 1, 2 e 3) |
| [`fiscalbr-nfse-via`](https://crates.io/crates/fiscalbr-nfse-via) | NFS-e Via (experimental) |
| [`fiscalbr-ibscbs`](https://crates.io/crates/fiscalbr-ibscbs) | Motor IBS/CBS/IS, `CatalogoTributario` (estático + JSON CFF), Anexos NCM/NBS e `cIndOp` (experimental) |
| [`fiscalbr-ini`](https://crates.io/crates/fiscalbr-ini) | Adaptador INI para NF-e/NFC-e, MDF-e, NFS-e e eventos |
| [`fiscalbr-pdf`](https://crates.io/crates/fiscalbr-pdf) | Geração em Rust puro de DANFE (A4/RTC), DANFCE (80/58 mm e A4), DAMDFE e DANFSE |
| [`fiscalbr-xsd`](https://crates.io/crates/fiscalbr-xsd) | Validação contra os schemas XSD oficiais (NF-e, CT-e, BP-e, MDF-e SVRS, NFS-e) |

Para Node.js, use o pacote npm
[`@immensa3g/fiscalbr`](https://www.npmjs.com/package/@immensa3g/fiscalbr).
Há binários pré-compilados para Linux x64 GNU, Linux ARM64 GNU e
Windows x64 MSVC. O binding não promete macOS ou Alpine/musl.

## Links

- Projeto no GitHub: <https://github.com/gladson/fiscal-rs>
- Referência da API: <https://docs.rs/fiscalbr>

## License

MIT No Attribution (MIT-0) — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).
