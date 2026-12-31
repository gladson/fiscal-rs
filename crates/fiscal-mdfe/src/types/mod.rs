//! Estruturas de dados públicas para os blocos XML do MDF-e (modelo 58), leiaute 3.00.
//!
//! Organizado em submódulos temáticos mantendo re-exportação plana em
//! `fiscal_mdfe::types` para compatibilidade total com versões anteriores.

mod emit;
mod extras;
mod ide;
mod inf_doc;
mod modal_outros;
mod modal_rodo;

use serde::{Deserialize, Serialize};

#[cfg(feature = "ts")]
use ts_rs::TS;

pub use emit::{Emit, EnderEmit};
pub use extras::{
    InfAdic, InfLotacao, InfPaa, InfRespTec, InfSolicNff, LocalLotacao, PaaSignature, ProdPred,
    RsaKeyValue, Seg, SegInfResp, SegInfSeg, Tot,
};
pub use ide::{Ide, MunCarrega};
pub use inf_doc::{
    InfCte, InfDoc, InfEntregaParcial, InfMdfeTransp, InfNfe, MunDescarga, Peri, PrestacaoParcial,
    UnidCarga, UnidTransp,
};
pub use modal_outros::{
    Aereo, Aquav, EmbComb, Ferrov, Modal, TermCarreg, TermDescarreg, Trem, UnidCargaVazia,
    UnidTranspVazia, Vag,
};
pub use modal_rodo::{
    CompPag, Condutor, DocParticipante, InfAntt, InfBanc, InfCiot, InfContratante, InfContrato,
    InfPag, InfPrazo, Prop, Rodo, ValePed, ValePedDisp, VeicReboque, VeicTracao,
};

/// Entrada completa para montagem de um documento MDF-e 3.00.
///
/// A chave de acesso é derivada de `ide` e `emit` na hora da geração do XML.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct MdfeBuildData {
    /// `<ide>` — identificação do MDF-e.
    pub ide: Ide,
    /// `<emit>` — identificação do emitente.
    pub emit: Emit,
    /// `<infModal>` — informações do modal de transporte.
    pub modal: Modal,
    /// `<infDoc>` — documentos fiscais vinculados por município de descarregamento.
    pub inf_doc: InfDoc,
    /// `<seg>` — informações de seguro da carga (obrigatório no modal rodoviário pela Lei 11.442/07).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub seg: Vec<Seg>,
    /// `<prodPred>` — produto predominante da carga (com opcional `infLotacao`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prod_pred: Option<ProdPred>,
    /// `<tot>` — totalizadores da carga transportada e documentos vinculados.
    pub tot: Tot,
    /// `<lacres>` — números dos lacres do MDF-e (`<lacres><nLacre>`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lacres: Vec<String>,
    /// `<autXML>` — CNPJs (14 dígitos) ou CPFs (11 dígitos) autorizados a baixar o XML (até 10).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aut_xml: Vec<String>,
    /// `<infAdic>` — informações adicionais opcionais.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inf_adic: Option<InfAdic>,
    /// `<infRespTec>` — informações do responsável técnico pelo sistema emissor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inf_resp_tec: Option<InfRespTec>,
    /// `<infSolicNFF>` — pedido de emissão da Nota Fiscal Fácil.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inf_solic_nff: Option<InfSolicNff>,
    /// `<infPAA>` — Provedor de Assinatura e Autorização.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inf_paa: Option<InfPaa>,
    /// Código numérico `cMDF` explícito (8 dígitos). Quando `None`, é gerado automaticamente.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub numeric_code: Option<String>,
}
