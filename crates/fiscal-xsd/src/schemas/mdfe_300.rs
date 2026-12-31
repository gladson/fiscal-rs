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
        "eventoMDFe_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/eventoMDFe_v3.00.xsd"),
    ),
    (
        "eventoMDFeTiposBasico_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/eventoMDFeTiposBasico_v3.00.xsd"),
    ),
    (
        "evCancMDFe_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/evCancMDFe_v3.00.xsd"),
    ),
    (
        "evEncMDFe_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/evEncMDFe_v3.00.xsd"),
    ),
    (
        "evIncCondutorMDFe_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/evIncCondutorMDFe_v3.00.xsd"),
    ),
    (
        "evInclusaoDFeMDFe_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/evInclusaoDFeMDFe_v3.00.xsd"),
    ),
    (
        "evPagtoOperMDFe_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/evPagtoOperMDFe_v3.00.xsd"),
    ),
    (
        "evConfirmaServMDFe_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/evConfirmaServMDFe_v3.00.xsd"),
    ),
    (
        "evAlteracaoPagtoServMDFe_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/evAlteracaoPagtoServMDFe_v3.00.xsd"),
    ),
    (
        "consSitMDFe_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/consSitMDFe_v3.00.xsd"),
    ),
    (
        "consSitMDFeTiposBasico_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/consSitMDFeTiposBasico_v3.00.xsd"),
    ),
    (
        "consMDFeNaoEnc_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/consMDFeNaoEnc_v3.00.xsd"),
    ),
    (
        "consMDFeNaoEncTiposBasico_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/consMDFeNaoEncTiposBasico_v3.00.xsd"),
    ),
    (
        "consStatServMDFe_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/consStatServMDFe_v3.00.xsd"),
    ),
    (
        "consStatServTiposBasico_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/consStatServTiposBasico_v3.00.xsd"),
    ),
    (
        "procMDFe_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/procMDFe_v3.00.xsd"),
    ),
    (
        "procEventoMDFe_v3.00.xsd",
        include_bytes!("../../schemas/mdfe_300/procEventoMDFe_v3.00.xsd"),
    ),
    (
        "distDFeInt_v1.00.xsd",
        include_bytes!("../../schemas/mdfe_300/distDFeInt_v1.00.xsd"),
    ),
    (
        "retDistDFeInt_v1.00.xsd",
        include_bytes!("../../schemas/mdfe_300/retDistDFeInt_v1.00.xsd"),
    ),
    (
        "tiposDistDFe_v1.00.xsd",
        include_bytes!("../../schemas/mdfe_300/tiposDistDFe_v1.00.xsd"),
    ),
    (
        "tiposGeralMDFe_v1.00.xsd",
        include_bytes!("../../schemas/mdfe_300/tiposGeralMDFe_v1.00.xsd"),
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
static EVENTO_SCHEMA: XsdSchema = XsdSchema::new("mdfe_300_evento", FILES, "eventoMDFe_v3.00.xsd");
static EV_CANC_SCHEMA: XsdSchema =
    XsdSchema::new("mdfe_300_ev_canc", FILES, "evCancMDFe_v3.00.xsd");
static EV_ENC_SCHEMA: XsdSchema = XsdSchema::new("mdfe_300_ev_enc", FILES, "evEncMDFe_v3.00.xsd");
static EV_INC_CONDUTOR_SCHEMA: XsdSchema = XsdSchema::new(
    "mdfe_300_ev_inc_condutor",
    FILES,
    "evIncCondutorMDFe_v3.00.xsd",
);
static EV_INC_DFE_SCHEMA: XsdSchema =
    XsdSchema::new("mdfe_300_ev_inc_dfe", FILES, "evInclusaoDFeMDFe_v3.00.xsd");
static EV_PAGTO_OPER_SCHEMA: XsdSchema =
    XsdSchema::new("mdfe_300_ev_pagto_oper", FILES, "evPagtoOperMDFe_v3.00.xsd");
static EV_CONFIRMA_SERV_SCHEMA: XsdSchema = XsdSchema::new(
    "mdfe_300_ev_confirma_serv",
    FILES,
    "evConfirmaServMDFe_v3.00.xsd",
);
static EV_ALTERACAO_PAGTO_SCHEMA: XsdSchema = XsdSchema::new(
    "mdfe_300_ev_alteracao_pagto",
    FILES,
    "evAlteracaoPagtoServMDFe_v3.00.xsd",
);
static CONS_SIT_SCHEMA: XsdSchema =
    XsdSchema::new("mdfe_300_cons_sit", FILES, "consSitMDFe_v3.00.xsd");
static CONS_NAO_ENC_SCHEMA: XsdSchema =
    XsdSchema::new("mdfe_300_cons_nao_enc", FILES, "consMDFeNaoEnc_v3.00.xsd");
static CONS_STAT_SERV_SCHEMA: XsdSchema = XsdSchema::new(
    "mdfe_300_cons_stat_serv",
    FILES,
    "consStatServMDFe_v3.00.xsd",
);
static DIST_DFE_SCHEMA: XsdSchema =
    XsdSchema::new("mdfe_100_dist_dfe", FILES, "distDFeInt_v1.00.xsd");
static PROC_MDFE_SCHEMA: XsdSchema = XsdSchema::new("mdfe_300_proc", FILES, "procMDFe_v3.00.xsd");
static PROC_EVENTO_SCHEMA: XsdSchema =
    XsdSchema::new("mdfe_300_proc_evento", FILES, "procEventoMDFe_v3.00.xsd");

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

/// Retorna o bundle compilado do envelope de evento MDF-e 3.00 (`eventoMDFe_v3.00.xsd`).
pub fn mdfe_evento() -> &'static XsdSchema {
    &EVENTO_SCHEMA
}

/// Retorna o schema oficial do evento `110111` (`evCancMDFe_v3.00.xsd`).
pub fn mdfe_ev_canc() -> &'static XsdSchema {
    &EV_CANC_SCHEMA
}

/// Retorna o schema oficial do evento `110112` (`evEncMDFe_v3.00.xsd`).
pub fn mdfe_ev_enc() -> &'static XsdSchema {
    &EV_ENC_SCHEMA
}

/// Retorna o schema oficial do evento `110114` (`evIncCondutorMDFe_v3.00.xsd`).
pub fn mdfe_ev_inc_condutor() -> &'static XsdSchema {
    &EV_INC_CONDUTOR_SCHEMA
}

/// Retorna o schema oficial do evento `110115` (`evInclusaoDFeMDFe_v3.00.xsd`).
pub fn mdfe_ev_inc_dfe() -> &'static XsdSchema {
    &EV_INC_DFE_SCHEMA
}

/// Retorna o schema oficial do evento `110116` (`evPagtoOperMDFe_v3.00.xsd`).
pub fn mdfe_ev_pagto_oper() -> &'static XsdSchema {
    &EV_PAGTO_OPER_SCHEMA
}

/// Retorna o schema oficial do evento `110117` (`evConfirmaServMDFe_v3.00.xsd`).
pub fn mdfe_ev_confirma_serv() -> &'static XsdSchema {
    &EV_CONFIRMA_SERV_SCHEMA
}

/// Retorna o schema oficial do evento `110118` (`evAlteracaoPagtoServMDFe_v3.00.xsd`).
pub fn mdfe_ev_alteracao_pagto() -> &'static XsdSchema {
    &EV_ALTERACAO_PAGTO_SCHEMA
}

/// Retorna o schema oficial da consulta de situação (`consSitMDFe_v3.00.xsd`).
pub fn mdfe_cons_sit() -> &'static XsdSchema {
    &CONS_SIT_SCHEMA
}

/// Retorna o schema oficial da consulta de MDF-es não encerrados (`consMDFeNaoEnc_v3.00.xsd`).
pub fn mdfe_cons_nao_enc() -> &'static XsdSchema {
    &CONS_NAO_ENC_SCHEMA
}

/// Retorna o schema oficial da consulta de status de serviço (`consStatServMDFe_v3.00.xsd`).
pub fn mdfe_cons_stat_serv() -> &'static XsdSchema {
    &CONS_STAT_SERV_SCHEMA
}

/// Retorna o schema oficial da distribuição de DF-e (`distDFeInt_v1.00.xsd`).
pub fn mdfe_dist_dfe() -> &'static XsdSchema {
    &DIST_DFE_SCHEMA
}

/// Retorna o schema oficial do documento protocolado `<mdfeProc>` (`procMDFe_v3.00.xsd`).
pub fn mdfe_proc() -> &'static XsdSchema {
    &PROC_MDFE_SCHEMA
}

/// Retorna o schema oficial do evento protocolado `<procEventoMDFe>` (`procEventoMDFe_v3.00.xsd`).
pub fn mdfe_proc_evento() -> &'static XsdSchema {
    &PROC_EVENTO_SCHEMA
}
