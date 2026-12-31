//! Digital certificate loading and XML signing for Brazilian fiscal documents.
//!
//! This module is split into:
//! - `pfx` — PFX/PKCS#12 loading, parsing, and certificate info extraction
//! - `sign` — XML-DSig signing for NF-e, CT-e family, MDF-e, events, inutilização
//! - `verify` — conferência da assinatura XML-DSig de um documento recebido
//! - `dom` — árvore XML e C14N 1.0 estrita, usadas na conferência
//! - `c14n` — XML Canonicalization (C14N 1.0) and element helpers

mod c14n;
mod dom;
mod pfx;
mod pkcs12_parser;
mod sign;
mod verify;

#[cfg(test)]
mod tests;

pub use pfx::{SignatureAlgorithm, ensure_modern_pfx, get_certificate_info, load_certificate};
pub use sign::{
    rsa_sha1_base64, sign_abrasf_element_with_algorithm, sign_abrasf_xml, sign_bpe_xml,
    sign_bpe_xml_with_algorithm, sign_cte_event_xml, sign_cte_event_xml_with_algorithm,
    sign_cte_xml, sign_cte_xml_with_algorithm, sign_cteos_xml, sign_cteos_xml_with_algorithm,
    sign_dps_xml, sign_dps_xml_with_algorithm, sign_event_xml, sign_event_xml_with_algorithm,
    sign_gtve_xml, sign_gtve_xml_with_algorithm, sign_inutilizacao_xml,
    sign_inutilizacao_xml_with_algorithm, sign_mdfe_event_xml, sign_mdfe_event_xml_with_algorithm,
    sign_mdfe_xml, sign_mdfe_xml_with_algorithm, sign_nfse_evento_xml,
    sign_nfse_evento_xml_with_algorithm, sign_nfse_via_evento_xml_with_algorithm,
    sign_nfse_via_xml_with_algorithm, sign_sp_lote_xml, sign_xml, sign_xml_with_algorithm,
};
pub use verify::{SignatureVerification, VerifiedSignature, verify_xml_signature};
