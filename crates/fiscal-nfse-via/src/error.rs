use thiserror::Error;

/// Erros da NFS-e Via.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum ViaError {
    /// Um campo não atende ao formato do leiaute.
    #[error("campo {campo} inválido: {motivo}")]
    EntradaInvalida {
        /// Nome do campo, como no leiaute.
        campo: &'static str,
        /// O que está errado, sem repetir o valor recebido.
        motivo: String,
    },
}

impl ViaError {
    pub(crate) fn entrada(campo: &'static str, motivo: impl Into<String>) -> Self {
        Self::EntradaInvalida {
            campo,
            motivo: motivo.into(),
        }
    }
}

/// Resultado das operações deste crate.
pub type Result<T> = std::result::Result<T, ViaError>;
