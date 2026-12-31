//! Assinatura digital XML-DSig de documentos e eventos do MDF-e (modelo 58).
//!
//! O MDF-e e seus eventos utilizam XML-DSig envelopado RSA-SHA1 (padrão exigido
//! pela SVRS). As funções de assinatura são reutilizadas de [`fiscal_crypto`].

pub use fiscal_crypto::certificate::SignatureAlgorithm;
pub use fiscal_crypto::certificate::{
    sign_mdfe_event_xml, sign_mdfe_event_xml_with_algorithm, sign_mdfe_xml,
    sign_mdfe_xml_with_algorithm,
};
