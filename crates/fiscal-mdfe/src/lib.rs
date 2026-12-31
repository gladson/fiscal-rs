//! Tipos, geração XML, QR Code, protocolação e validação para o **MDF-e**
//! (Manifesto Eletrônico de Documentos Fiscais), modelo **58**, leiaute **3.00**.
//!
//! Todos os quatro modais de transporte são suportados via `Modal`: rodoviário
//! (`infModal/rodo`), aéreo (`aereo`), aquaviário (`aquav`) e ferroviário (`ferrov`).
//!
//! # Exemplo
//!
//! ```
//! use fiscal_mdfe::{build_mdfe_xml, types::*};
//! # fn demo(data: &MdfeBuildData) -> Result<(), fiscal_core::FiscalError> {
//! # let data: &MdfeBuildData = data;
//! let xml = build_mdfe_xml(data)?;
//! assert!(xml.contains("<MDFe"));
//! # Ok(()) }
//! ```

/// Geração e composição da chave de acesso de 44 dígitos do MDF-e.
pub mod access_key;
/// Builder XML do documento `<MDFe>` no leiaute 3.00.
pub mod builder;
/// Montagem dos envelopes de protocolação `<mdfeProc>` e `<procEventoMDFe>`.
pub mod complement;
/// Geração e inserção do QR Code do MDF-e (`<infMDFeSupl><qrCodMDFe>`).
pub mod qrcode;
/// Assinatura XML-DSig do elemento `<infMDFe>`.
pub mod signing;
/// Estruturas de dados públicas para os blocos do MDF-e 3.00.
pub mod types;
/// Validação estrutural pré-transmissão de documentos MDF-e.
pub mod validate;

pub use access_key::{MdfeAccessKey, build_mdfe_access_key};
pub use builder::build_mdfe_xml;
pub use complement::{attach_mdfe_event_protocol, attach_mdfe_protocol};
pub use qrcode::{MDFE_QRCODE_URL, build_mdfe_qr_code_url, put_mdfe_qr_code};
pub use signing::{sign_mdfe_xml, sign_mdfe_xml_with_algorithm};
pub use validate::validate_mdfe_xml;

/// Namespace XML oficial do MDF-e (`xmlns`).
pub const MDFE_NAMESPACE: &str = "http://www.portalfiscal.inf.br/mdfe";

/// Versão do leiaute MDF-e emitida por este crate.
pub const MDFE_VERSION: &str = "3.00";

/// Modelo do documento fiscal para o MDF-e.
pub const MDFE_MODEL: &str = "58";
