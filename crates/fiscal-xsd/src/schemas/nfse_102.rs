use crate::XsdSchema;

static DPS_FILES: &[(&str, &[u8])] = &[
    (
        "DPS_v1.02.xsd",
        include_bytes!("../../schemas/nfse_102/DPS_v1.02.xsd"),
    ),
    (
        "tiposComplexos_v1.02.xsd",
        include_bytes!("../../schemas/nfse_102/tiposComplexos_v1.02.xsd"),
    ),
    (
        "tiposSimples_v1.02.xsd",
        include_bytes!("../../schemas/nfse_102/tiposSimples_v1.02.xsd"),
    ),
    (
        "xmldsig-core-schema.xsd",
        include_bytes!("../../schemas/nfse_102/xmldsig-core-schema.xsd"),
    ),
];
static NFSE_FILES: &[(&str, &[u8])] = &[
    (
        "NFSe_v1.02.xsd",
        include_bytes!("../../schemas/nfse_102/NFSe_v1.02.xsd"),
    ),
    (
        "tiposComplexos_v1.02.xsd",
        include_bytes!("../../schemas/nfse_102/tiposComplexos_v1.02.xsd"),
    ),
    (
        "tiposSimples_v1.02.xsd",
        include_bytes!("../../schemas/nfse_102/tiposSimples_v1.02.xsd"),
    ),
    (
        "xmldsig-core-schema.xsd",
        include_bytes!("../../schemas/nfse_102/xmldsig-core-schema.xsd"),
    ),
];
static EVENTO_FILES: &[(&str, &[u8])] = &[
    (
        "evento_v1.02.xsd",
        include_bytes!("../../schemas/nfse_102/evento_v1.02.xsd"),
    ),
    (
        "pedRegEvento_v1.02.xsd",
        include_bytes!("../../schemas/nfse_102/pedRegEvento_v1.02.xsd"),
    ),
    (
        "tiposEventos_v1.02.xsd",
        include_bytes!("../../schemas/nfse_102/tiposEventos_v1.02.xsd"),
    ),
    (
        "tiposComplexos_v1.02.xsd",
        include_bytes!("../../schemas/nfse_102/tiposComplexos_v1.02.xsd"),
    ),
    (
        "tiposSimples_v1.02.xsd",
        include_bytes!("../../schemas/nfse_102/tiposSimples_v1.02.xsd"),
    ),
    (
        "xmldsig-core-schema.xsd",
        include_bytes!("../../schemas/nfse_102/xmldsig-core-schema.xsd"),
    ),
];
static CNC_FILES: &[(&str, &[u8])] = &[
    (
        "CNC_v1.00.xsd",
        include_bytes!("../../schemas/nfse_102/CNC_v1.00.xsd"),
    ),
    (
        "tiposCnc_v1.02.xsd",
        include_bytes!("../../schemas/nfse_102/tiposCnc_v1.02.xsd"),
    ),
    (
        "tiposComplexos_v1.02.xsd",
        include_bytes!("../../schemas/nfse_102/tiposComplexos_v1.02.xsd"),
    ),
    (
        "tiposSimples_v1.02.xsd",
        include_bytes!("../../schemas/nfse_102/tiposSimples_v1.02.xsd"),
    ),
    (
        "xmldsig-core-schema.xsd",
        include_bytes!("../../schemas/nfse_102/xmldsig-core-schema.xsd"),
    ),
];

static DPS: XsdSchema = XsdSchema::new("nfse_dps_102", DPS_FILES, "DPS_v1.02.xsd");
static NFSE: XsdSchema = XsdSchema::new("nfse_102", NFSE_FILES, "NFSe_v1.02.xsd");
static EVENTO: XsdSchema =
    XsdSchema::new("nfse_evento_102", EVENTO_FILES, "pedRegEvento_v1.02.xsd");
static EVENTO_RETORNO: XsdSchema =
    XsdSchema::new("nfse_evento_retorno_102", EVENTO_FILES, "evento_v1.02.xsd");
static CNC: XsdSchema = XsdSchema::new("nfse_cnc_102", CNC_FILES, "CNC_v1.00.xsd");

/// Schema da DPS 1.02 (`DPS_v1.02.xsd`).
pub fn dps() -> &'static XsdSchema {
    &DPS
}
/// Schema da NFS-e 1.02 (`NFSe_v1.02.xsd`).
pub fn nfse() -> &'static XsdSchema {
    &NFSE
}
/// Schema do pedido de registro de evento 1.02 (`pedRegEvento_v1.02.xsd`).
pub fn evento() -> &'static XsdSchema {
    &EVENTO
}
/// Schema do retorno de evento 1.02 (`evento_v1.02.xsd`).
pub fn evento_retorno() -> &'static XsdSchema {
    &EVENTO_RETORNO
}
/// Schema do Cadastro Nacional de Contribuintes (`CNC_v1.00.xsd`).
pub fn cnc() -> &'static XsdSchema {
    &CNC
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_nt009_bundles_compile_offline() {
        assert!(
            dps()
                .validate("<DPS xmlns=\"http://www.sped.fazenda.gov.br/nfse\"/>")
                .is_err()
        );
        assert!(
            nfse()
                .validate("<NFSe xmlns=\"http://www.sped.fazenda.gov.br/nfse\"/>")
                .is_err()
        );
        assert!(
            evento()
                .validate("<pedRegEvento xmlns=\"http://www.sped.fazenda.gov.br/nfse\"/>")
                .is_err()
        );
        assert!(
            evento_retorno()
                .validate("<evento xmlns=\"http://www.sped.fazenda.gov.br/nfse\"/>")
                .is_err()
        );
        assert!(
            cnc()
                .validate("<CNC xmlns=\"http://www.sped.fazenda.gov.br/nfse\"/>")
                .is_err()
        );
    }
}
