//! PDF de documentos fiscais brasileiros, em Rust puro.
//!
//! - [`render_danfe_xml`]: DANFE da NF-e em folha A4, no modelo do Manual ou no da
//!   NT 2026.010, com IBS, CBS e Imposto Seletivo.
//! - [`render_danfce_xml`]: DANFE da NFC-e, em bobina de 80 ou 58 mm ou em folha A4.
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

pub use error::PdfError;
pub use extract::nfe::{
    DanfeDoc, DanfeInstallment, DanfeIssqn, DanfeItem, DanfeParty, DanfePayment, DanfeProtocol,
    DanfeReformTotals, DanfeTax, DanfeTaxKind, DanfeTransport, DanfeVolume,
};
#[cfg(feature = "embed-fonts")]
pub use options::EmbeddedFonts;
pub use options::{DanfceOptions, DanfcePaper, DanfeLayout, DanfeOptions, Orientation};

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
/// Os de [`DanfeDoc::from_xml`] e de [`render_danfe`].
pub fn render_danfe_xml(xml: &str, options: &DanfeOptions) -> Result<Vec<u8>, PdfError> {
    let mut doc = DanfeDoc::from_xml(xml)?;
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
/// Os de [`DanfeDoc::from_xml`] e de [`render_danfce`].
pub fn render_danfce_xml(xml: &str, options: &DanfceOptions) -> Result<Vec<u8>, PdfError> {
    render_danfce(&DanfeDoc::from_xml(xml)?, options)
}

/// Compila e executa os exemplos do README.
#[doc = include_str!("../README.md")]
#[cfg(doctest)]
struct ReadmeDoctests;
