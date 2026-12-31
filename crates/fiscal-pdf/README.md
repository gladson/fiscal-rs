# fiscalbr-pdf

PDF de documentos fiscais brasileiros em Rust puro, sem navegador nem biblioteca C. Para
emitir a nota, o ponto de entrada é o crate [`fiscalbr`](https://crates.io/crates/fiscalbr).

**MSRV:** Rust `1.88`.

| Documento | Função | Papel |
|-----------|--------|-------|
| DANFE (NF-e) | `render_danfe_xml` | A4, retrato ou paisagem |
| DANFCE (NFC-e) | `render_danfce_xml` | Bobina de 80 ou 58 mm, ou A4 |
| DAMDFE (MDF-e) | `render_damdfe_xml` | A4, retrato ou paisagem |
| DANFSe (NFS-e) | `render_danfse_xml` | A4, retrato |

## Uso

O nome usado no código é `fiscal_pdf`:

```bash
cargo add fiscalbr-pdf
```

As funções recebem o XML, de preferência o autorizado (`nfeProc`), e devolvem os bytes do PDF:

```rust,no_run
use fiscal_pdf::{DanfceOptions, DanfcePaper, DanfeOptions, render_danfce_xml, render_danfe_xml};

let mut options = DanfeOptions::default();
options.logo = Some(std::fs::read("logo.jpg")?);
let pdf = render_danfe_xml(&std::fs::read_to_string("nota-procNFe.xml")?, &options)?;
std::fs::write("danfe.pdf", pdf)?;

let mut options = DanfceOptions::default();
options.paper = DanfcePaper::Mm58;
let pdf = render_danfce_xml(&std::fs::read_to_string("cupom-procNFe.xml")?, &options)?;
std::fs::write("danfce.pdf", pdf)?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

Para visualizar antes de emitir ou mudar o que é impresso, use `DanfeDoc`, `DamdfeDoc` ou
`DanfseDoc`:

```rust
use fiscal_core::newtypes::Cents;
use fiscal_pdf::{DanfeDoc, DanfeOptions, render_danfe};

let mut doc = DanfeDoc::default();
doc.issuer.name = "Papelaria Exemplo".into();
doc.total = Cents(1_500);
let pdf = render_danfe(&doc, &DanfeOptions::default())?;
assert!(pdf.starts_with(b"%PDF-"));
# Ok::<(), fiscal_pdf::PdfError>(())
```

## Modelo da reforma tributária

`DanfeLayout::Auto`, o padrão, usa o modelo da NT 2026.010 v1.10 se a nota tem IBS, CBS ou
Imposto Seletivo ou foi emitida a partir de 01/12/2026. Nos demais casos, usa o do Manual de
Orientação do Contribuinte. `Classic` e `Rtc` fixam a escolha.

No modelo novo, os preços dos itens incluem IBS, CBS e Imposto Seletivo quando a diferença entre
`vNFTot` e `vNF` é a soma desses tributos. Se não é, saem os preços do XML.

## NFS-e

`render_danfse_xml` não consulta servidor algum. Ele reconhece o documento pelo XML:

- **NFS-e Nacional**, leiautes 1.01 e 1.02: segue a NT SE/CGNFS-e 008/2026, em uma página. A NT
  pede a logomarca da NFS-e, que o crate não distribui: informe-a em `logo`. Para usar Arial, como
  na NT, ative `embed-fonts`.
- **Municipal**, no padrão ABRASF ou de São Paulo: usa os mesmos quadros, sem os que só existem no
  nacional, e continua em outra folha se a discriminação for longa. O QR Code leva ao endereço do
  XML, ao do portal de São Paulo ou ao de `consult_url`. Sem endereço, não há QR Code.
  O quadro do IBS e da CBS sai se a nota traz os grupos do padrão nacional (`IBSCBS` ou
  `IBSCBSTotal`) que os provedores acrescentam ao ABRASF.

O XML deve ter uma única nota. No XML de São Paulo não há o valor líquido, que sai em branco.

## Situação da nota

- Nota de homologação ou sem protocolo sai com a marca d'água `SEM VALOR FISCAL`.
- Nota cancelada sai com `CANCELADA`, pelo evento no XML ou pela opção `cancelled`.
- MDF-e cancelado ou encerrado sai com `CANCELADO` ou `ENCERRADO` pelas opções `cancelled` e
  `closed`, porque esses eventos não estão no XML dele.
- NFS-e cancelada ou substituída sai com a marca pelas opções ou, na municipal, pelo XML.
- Em contingência com formulário de segurança, o DANFE leva o segundo código de barras. Em
  contingência offline, o DANFCE leva o aviso; gere um PDF para cada via.

O crate não valida o esquema nem a assinatura do XML e não consulta a SEFAZ.

## Features

| Feature | O que faz |
|---------|-----------|
| `embed-fonts` | Embute fontes TrueType informadas por quem chama, no lugar de Helvetica e Courier |
| `png` | Aceita logo em PNG. JPEG funciona sem feature |

O crate não distribui fontes. Confira se a licença da fonte escolhida permite embutir.

Projeto no GitHub: <https://github.com/gladson/fiscal-rs>

## License

MIT No Attribution (MIT-0) — see [LICENSE](https://github.com/gladson/fiscal-rs/blob/master/LICENSE).
