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
/// Tipos e builders XML para os 7 eventos oficiais do MDF-e 3.00.
pub mod events;
/// Leitura de MDF-e emitido para os tipos da emissão.
pub mod parser;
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
pub use events::{
    EvAlteracaoPagtoServMdfe, EvCancMdfe, EvConfirmaServMdfe, EvEncMdfe, EvIncCondutorMdfe,
    EvIncDfeMdfe, EvPagtoOperMdfe, IncDfeDoc, InfViagens, MdfeEvento, MdfeEventoDetalhe,
    MdfeEventoHeader, TP_EVENTO_ALTERACAO_PAGAMENTO, TP_EVENTO_CANCELAMENTO,
    TP_EVENTO_CONFIRMACAO_SERVICO, TP_EVENTO_ENCERRAMENTO, TP_EVENTO_INCLUSAO_CONDUTOR,
    TP_EVENTO_INCLUSAO_DFE, TP_EVENTO_PAGAMENTO_OPERACAO, build_alteracao_pagamento_mdfe_xml,
    build_cancelamento_mdfe_xml, build_confirmacao_servico_mdfe_xml, build_encerramento_mdfe_xml,
    build_inclusao_condutor_mdfe_xml, build_inclusao_dfe_mdfe_xml, build_mdfe_event_xml,
    build_pagamento_operacao_mdfe_xml,
};
pub use parser::{ParsedMdfe, parse_mdfe_xml};
pub use qrcode::{MDFE_QRCODE_URL, build_mdfe_qr_code_url, put_mdfe_qr_code};
pub use signing::{
    sign_mdfe_event_xml, sign_mdfe_event_xml_with_algorithm, sign_mdfe_xml,
    sign_mdfe_xml_with_algorithm,
};
pub use validate::validate_mdfe_xml;

/// Namespace XML oficial do MDF-e (`xmlns`).
pub const MDFE_NAMESPACE: &str = "http://www.portalfiscal.inf.br/mdfe";

/// Versão do leiaute MDF-e emitida por este crate.
pub const MDFE_VERSION: &str = "3.00";

/// Modelo do documento fiscal para o MDF-e.
pub const MDFE_MODEL: &str = "58";
