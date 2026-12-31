//! Leitura de arquivos INI de documentos fiscais brasileiros.
//!
//! Converte INI de NF-e, NFC-e, MDF-e e NFS-e (nacional e municipal), e dos seus eventos, nos
//! tipos públicos dos crates `fiscalbr`. Este crate não gera XML: os atalhos `*_to_xml`
//! chamam os montadores oficiais.
//!
//! Três regras valem para todos os documentos:
//!
//! - seção ou chave com valor que o crate não reconhece é erro, nunca é ignorada;
//! - valor, taxa e quantidade são convertidos como texto, sem ponto flutuante e sem
//!   arredondar: casa decimal a mais é erro;
//! - todo erro é um [`IniError`] com seção, chave e linha.
//!
//! ## Features
//!
//! | Feature | Documento | Crate de destino |
//! |---|---|---|
//! | `nfe` | NF-e e NFC-e 4.00 e eventos | `fiscalbr-core` |
//! | `mdfe` | MDF-e 3.00 e eventos | `fiscalbr-mdfe` |
//! | `nfse` | NFS-e Nacional 1.02 | `fiscalbr-nfse` |
//! | `nfse-mun` | NFS-e municipal | `fiscalbr-nfse-mun` |
//!
//! Todas vêm ligadas e cada uma funciona sozinha.
#![deny(missing_docs)]

mod error;
#[cfg(feature = "mdfe")]
pub mod mdfe;
#[cfg(feature = "nfe")]
pub mod nfe;
#[cfg(any(feature = "nfse", feature = "nfse-mun"))]
pub mod nfse;
pub mod parser;

pub use error::IniError;
#[cfg(feature = "mdfe")]
pub use mdfe::{mdfe_ini_to_xml, parse_mdfe_evento_ini, parse_mdfe_ini};
#[cfg(feature = "nfe")]
pub use nfe::{
    CreditoPresumidoRtc, DetalheEventoNfe, EpecNfe, EventoNfe, ItemEventoRtc, LocalEntrega,
    LoteEventosNfe, nfe_ini_to_xml, parse_nfe_evento_ini, parse_nfe_ini,
};
#[cfg(feature = "nfse-mun")]
pub use nfse::parse_nfse_municipal_ini;
#[cfg(any(feature = "nfse", feature = "nfse-mun"))]
pub use nfse::{CancelamentoNfse, parse_nfse_cancelamento_ini};
#[cfg(feature = "nfse")]
pub use nfse::{
    NfseNacionalIniResult, NfseNacionalXml, nfse_nacional_ini_to_xml, parse_nfse_nacional_ini,
};
