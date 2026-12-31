use thiserror::Error;

/// Por que o PDF não foi gerado.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum PdfError {
    /// O XML não é do documento esperado ou não pôde ser lido.
    #[error("o XML não pôde ser lido: {0}")]
    InvalidXml(String),
    /// Falta no documento um dado sem o qual o leiaute não existe.
    #[error("falta {0} no documento")]
    MissingField(&'static str),
    /// O logo não é uma imagem aceita.
    #[error("logo inválido: {0}")]
    InvalidImage(String),
    /// A fonte informada não pôde ser usada.
    #[error("fonte inválida: {0}")]
    InvalidFont(String),
    /// O texto do QR Code não cabe em um QR Code.
    #[error("QR Code inválido: {0}")]
    InvalidQrCode(String),
    /// O texto não pode ser escrito em Code 128.
    #[error("texto inválido para o código de barras: {0:?}")]
    InvalidBarcode(String),
}

impl From<fiscal_core::FiscalError> for PdfError {
    fn from(error: fiscal_core::FiscalError) -> Self {
        Self::InvalidXml(error.to_string())
    }
}
