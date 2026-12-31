//! PDF de documentos fiscais brasileiros, em Rust puro.
//!
//! - [`render_danfe_xml`]: DANFE da NF-e em folha A4, no modelo do Manual ou no da
//!   NT 2026.010, com IBS, CBS e Imposto Seletivo.
//! - [`render_danfce_xml`]: DANFE da NFC-e, em bobina de 80 ou 58 mm ou em folha A4.
//! - [`render_damdfe_xml`]: DAMDFE do MDF-e em folha A4, nos quatro modais.
//! - [`render_danfse_xml`]: DANFSe da NFS-e em folha A4, do padrão nacional, do ABRASF e da
//!   Prefeitura de São Paulo.
//!
//! As funções recebem o XML, de preferência o autorizado, com o protocolo, e devolvem os
//! bytes do PDF. Não gravam arquivo nem acessam a rede. Para mudar o que é impresso ou
//! visualizar antes de emitir, use [`DanfeDoc`] com [`render_danfe`] ou [`render_danfce`].
//!
//! O PDF usa Helvetica e Courier, que todo leitor tem, e por isso fica pequeno. A feature
//! `embed-fonts` troca por fontes TrueType informadas por quem chama, e a feature `png`
//! aceita logo em PNG.
//!
//! O XML não é validado: nem o esquema, nem a assinatura, nem a situação na SEFAZ.

mod engine;
mod error;
mod extract;
mod format;
mod layout;
mod options;

use fiscal_core::types::InvoiceModel;
use fiscal_core::xml_parser::parse_nfe_xml;

pub use error::PdfError;
pub use extract::mdfe::DamdfeDoc;
pub use extract::nfe::{
    DanfeDoc, DanfeInstallment, DanfeIssqn, DanfeItem, DanfeParty, DanfePayment, DanfeProtocol,
    DanfeReformTotals, DanfeTax, DanfeTaxKind, DanfeTransport, DanfeVolume,
};
pub use extract::nfse::{
    DanfseDoc, DanfseFederal, DanfseIbsCbs, DanfseIbsCbsTax, DanfseIssqn, DanfseParty,
    DanfseRecipient, DanfseService, DanfseTotals,
};
#[cfg(feature = "embed-fonts")]
pub use options::EmbeddedFonts;
pub use options::{
    DamdfeOptions, DanfceOptions, DanfcePaper, DanfeLayout, DanfeOptions, DanfseOptions,
    Orientation,
};

/// Gera o DANFE da NF-e em folha A4.
///
/// Imprime os valores como estão no documento. [`render_danfe_xml`] antes chama
/// [`DanfeDoc::apply_commercial_prices`] se o modelo é o da NT 2026.010.
///
/// # Errors
///
/// Devolve erro se o logo, a fonte, a chave ou o QR Code não puderem ser usados.
pub fn render_danfe(doc: &DanfeDoc, options: &DanfeOptions) -> Result<Vec<u8>, PdfError> {
    layout::danfe::render(doc, options)
}

/// Gera o DANFE a partir do XML de uma `<NFe>` ou um `<nfeProc>`.
///
/// ```no_run
/// use fiscal_pdf::{DanfeOptions, render_danfe_xml};
///
/// let xml = std::fs::read_to_string("nota-procNFe.xml")?;
/// let mut options = DanfeOptions::default();
/// options.logo = Some(std::fs::read("logo.jpg")?);
/// std::fs::write("danfe.pdf", render_danfe_xml(&xml, &options)?)?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// Os de [`DanfeDoc::from_xml`] e de [`render_danfe`], e [`PdfError::InvalidXml`] se a nota não
/// for do modelo 55.
pub fn render_danfe_xml(xml: &str, options: &DanfeOptions) -> Result<Vec<u8>, PdfError> {
    let mut doc = read_note(xml, InvoiceModel::Nfe)?;
    if layout::danfe::uses_rtc(&doc, options) {
        doc.apply_commercial_prices();
    }
    render_danfe(&doc, options)
}

/// Gera o DANFE da NFC-e. Em bobina, a página tem a altura exata do conteúdo.
///
/// # Errors
///
/// Devolve erro se o logo, a fonte ou o QR Code não puderem ser usados.
pub fn render_danfce(doc: &DanfeDoc, options: &DanfceOptions) -> Result<Vec<u8>, PdfError> {
    layout::danfce::render(doc, options)
}

/// Gera o DANFE da NFC-e a partir do XML de uma `<NFe>` ou um `<nfeProc>`.
///
/// ```no_run
/// use fiscal_pdf::{DanfceOptions, DanfcePaper, render_danfce_xml};
///
/// let xml = std::fs::read_to_string("cupom-procNFe.xml")?;
/// let mut options = DanfceOptions::default();
/// options.paper = DanfcePaper::Mm58;
/// std::fs::write("danfce.pdf", render_danfce_xml(&xml, &options)?)?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// Os de [`DanfeDoc::from_xml`] e de [`render_danfce`], e [`PdfError::InvalidXml`] se a nota não
/// for do modelo 65.
pub fn render_danfce_xml(xml: &str, options: &DanfceOptions) -> Result<Vec<u8>, PdfError> {
    render_danfce(&read_note(xml, InvoiceModel::Nfce)?, options)
}

/// Lê a nota e confere o modelo: o DANFE de uma NFC-e, ou o contrário, não teria validade.
fn read_note(xml: &str, model: InvoiceModel) -> Result<DanfeDoc, PdfError> {
    let note = parse_nfe_xml(xml)?;
    let found = note.invoice.model;
    if found != model {
        let (found, expected) = (found.as_str(), model.as_str());
        let reason = format!("a nota é do modelo {found}, e este DANFE é do modelo {expected}");
        return Err(PdfError::InvalidXml(reason));
    }
    DanfeDoc::try_from(&note)
}

/// Gera o DAMDFE em folha A4.
///
/// # Errors
///
/// Devolve erro se o logo, a fonte, a chave ou o QR Code não puderem ser usados.
pub fn render_damdfe(doc: &DamdfeDoc, options: &DamdfeOptions) -> Result<Vec<u8>, PdfError> {
    layout::damdfe::render(doc, options)
}

/// Gera o DAMDFE a partir do XML de um `<MDFe>` ou um `<mdfeProc>`.
///
/// ```no_run
/// use fiscal_pdf::{DamdfeOptions, render_damdfe_xml};
///
/// let xml = std::fs::read_to_string("manifesto-procMDFe.xml")?;
/// let mut options = DamdfeOptions::default();
/// // O encerramento é um evento à parte, que não está no XML do manifesto.
/// options.closed = true;
/// std::fs::write("damdfe.pdf", render_damdfe_xml(&xml, &options)?)?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// Os de [`DamdfeDoc::from_xml`] e de [`render_damdfe`].
pub fn render_damdfe_xml(xml: &str, options: &DamdfeOptions) -> Result<Vec<u8>, PdfError> {
    render_damdfe(&DamdfeDoc::from_xml(xml)?, options)
}

/// Gera o DANFSe em folha A4.
///
/// O modelo é o da NT SE/CGNFS-e 008/2026, em uma página. A nota dos sistemas municipais usa
/// os mesmos quadros, e o texto que não couber continua em outra folha.
///
/// # Errors
///
/// Devolve erro se o logo, a fonte ou o QR Code não puderem ser usados.
pub fn render_danfse(doc: &DanfseDoc, options: &DanfseOptions) -> Result<Vec<u8>, PdfError> {
    layout::danfse::render(doc, options)
}

/// Gera o DANFSe a partir do XML da NFS-e.
///
/// ```no_run
/// use fiscal_pdf::{DanfseOptions, render_danfse_xml};
///
/// let xml = std::fs::read_to_string("nfse.xml")?;
/// let mut options = DanfseOptions::default();
/// options.receipt_stub = true;
/// std::fs::write("danfse.pdf", render_danfse_xml(&xml, &options)?)?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// # Errors
///
/// Os de [`DanfseDoc::from_xml`] e de [`render_danfse`].
pub fn render_danfse_xml(xml: &str, options: &DanfseOptions) -> Result<Vec<u8>, PdfError> {
    render_danfse(&DanfseDoc::from_xml(xml)?, options)
}

/// Compila e executa os exemplos do README.
#[doc = include_str!("../README.md")]
#[cfg(doctest)]
struct ReadmeDoctests;
