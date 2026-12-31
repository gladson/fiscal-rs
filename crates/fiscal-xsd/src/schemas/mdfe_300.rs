use crate::XsdSchema;

static FILES: &[(&str, &[u8])] = &[
    (
        "mdfe_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/mdfe_v3.00.xsd"),
    ),
    (
        "mdfeTiposBasico_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/mdfeTiposBasico_v3.00.xsd"),
    ),
    (
        "tiposGeralMDFe_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/tiposGeralMDFe_v3.00.xsd"),
    ),
    (
        "mdfeModalRodoviario_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/mdfeModalRodoviario_v3.00.xsd"),
    ),
    (
        "mdfeModalAereo_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/mdfeModalAereo_v3.00.xsd"),
    ),
    (
        "mdfeModalAquaviario_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/mdfeModalAquaviario_v3.00.xsd"),
    ),
    (
        "mdfeModalFerroviario_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/mdfeModalFerroviario_v3.00.xsd"),
    ),
    (
        "xmldsig-core-schema_v1.01.xsd",
        include_bytes!("../../schemas/mdfe_300/xmldsig-core-schema_v1.01.xsd"),
    ),
];

static SCHEMA: XsdSchema = XsdSchema::new("mdfe_300", FILES, "mdfe_v3.00.xsd");
static RODO_SCHEMA: XsdSchema =
    XsdSchema::new("mdfe_300_rodo", FILES, "mdfeModalRodoviario_v3.00.xsd");
static AEREO_SCHEMA: XsdSchema =
    XsdSchema::new("mdfe_300_aereo", FILES, "mdfeModalAereo_v3.00.xsd");
static AQUAV_SCHEMA: XsdSchema =
    XsdSchema::new("mdfe_300_aquav", FILES, "mdfeModalAquaviario_v3.00.xsd");
static FERROV_SCHEMA: XsdSchema =
    XsdSchema::new("mdfe_300_ferrov", FILES, "mdfeModalFerroviario_v3.00.xsd");

/// Retorna o bundle compilado do schema principal MDF-e 3.00 (`mdfe_v3.00.xsd`).
pub fn mdfe() -> &'static XsdSchema {
    &SCHEMA
}

/// Retorna o bundle compilado do schema do modal rodoviário MDF-e 3.00.
pub fn mdfe_rodo() -> &'static XsdSchema {
    &RODO_SCHEMA
}

/// Retorna o bundle compilado do schema do modal aéreo MDF-e 3.00.
pub fn mdfe_aereo() -> &'static XsdSchema {
    &AEREO_SCHEMA
}

/// Retorna o bundle compilado do schema do modal aquaviário MDF-e 3.00.
pub fn mdfe_aquav() -> &'static XsdSchema {
    &AQUAV_SCHEMA
}

/// Retorna o bundle compilado do schema do modal ferroviário MDF-e 3.00.
pub fn mdfe_ferrov() -> &'static XsdSchema {
    &FERROV_SCHEMA
}
