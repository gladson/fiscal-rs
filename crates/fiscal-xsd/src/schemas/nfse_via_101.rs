use crate::XsdSchema;

macro_rules! arquivos {
    ($($arquivo:literal),+ $(,)?) => {
        &[$((
            $arquivo,
            include_bytes!(concat!("../../schemas/nfse_via_101/", $arquivo)),
        )),+]
    };
}

/// Arquivos do pacote oficial da NFS-e Via 1.01 (nome e conteúdo), sem alterações.
pub static NFSE_VIA_ARQUIVOS: &[(&str, &[u8])] = arquivos![
    "EventoVia_v1.01.xsd",
    "NFSeVia_v1.01.xsd",
    "ProcEventoVia_v1.01.xsd",
    "ProcNFSeVia_v1.01.xsd",
    "tiposComplexos_v1.01.xsd",
    "tiposEventos_v1.01.xsd",
    "tiposSimples_v1.01.xsd",
    "xmldsig-core-schema_v1.00.xsd",
];

static NOTA: XsdSchema = XsdSchema::new("nfse_via_101", NFSE_VIA_ARQUIVOS, "NFSeVia_v1.01.xsd");
static EVENTO: XsdSchema = XsdSchema::new(
    "nfse_via_evento_101",
    NFSE_VIA_ARQUIVOS,
    "EventoVia_v1.01.xsd",
);

/// Schema da NFS-e Via 1.01 (raiz `NFSeVia`).
pub fn nfse_via() -> &'static XsdSchema {
    &NOTA
}

/// Schema dos eventos da NFS-e Via 1.01 (raiz `evento`).
pub fn nfse_via_evento() -> &'static XsdSchema {
    &EVENTO
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Um elemento vazio só chega a "faltam filhos" se o pacote compilou.
    #[test]
    fn os_schemas_compilam_sem_rede() {
        for (schema, raiz) in [(nfse_via(), "NFSeVia"), (nfse_via_evento(), "evento")] {
            let erros = schema
                .validate(&format!(
                    r#"<{raiz} xmlns="http://www.sped.fazenda.gov.br/nfsevia" versao="1.01"/>"#
                ))
                .unwrap_err();
            assert!(
                erros.iter().any(|e| e.contains("Missing child element")),
                "{erros:?}"
            );
        }
    }
}
