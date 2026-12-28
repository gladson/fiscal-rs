//! Tipos especiais: transferência de crédito, crédito presumido ZFM,
//! ajuste de competência, estorno de crédito, crédito presumido por operação.

use serde::{Deserialize, Serialize};

// ── Transferencia de Credito ────────────────────────────────────────────

/// Grupo de transferencia de creditos: `<gTransfCred>`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[non_exhaustive]
pub struct GTransfCredData {
    /// Período de apuração (`competApur`), por exemplo `"2027-01"`. Obrigatório no
    /// leiaute atual.
    pub compet_apur: Option<String>,
    /// Valor do IBS a ser transferido (`vIBS`).
    pub v_ibs: String,
    /// Valor da CBS a ser transferida (`vCBS`).
    pub v_cbs: String,
}

impl GTransfCredData {
    /// Create a new `GTransfCredData`.
    pub fn new(v_ibs: impl Into<String>, v_cbs: impl Into<String>) -> Self {
        Self {
            compet_apur: None,
            v_ibs: v_ibs.into(),
            v_cbs: v_cbs.into(),
        }
    }
    /// Define o período de apuração.
    pub fn compet_apur(mut self, v: impl Into<String>) -> Self {
        self.compet_apur = Some(v.into());
        self
    }
}

// ── Credito Presumido ZFM ───────────────────────────────────────────────

/// Grupo de credito presumido IBS com ZFM: `<gCredPresIBSZFM>`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[non_exhaustive]
pub struct GCredPresIbsZfmData {
    /// Competencia de apuracao (`competApur`), e.g. `"2025-06"`. Optional.
    pub compet_apur: Option<String>,
    /// Tipo de credito presumido ZFM (`tpCredPresIBSZFM`).
    pub tp_cred_pres_ibs_zfm: String,
    /// Valor do credito presumido ZFM (`vCredPresIBSZFM`).
    pub v_cred_pres_ibs_zfm: String,
}

impl GCredPresIbsZfmData {
    /// Create a new `GCredPresIbsZfmData`.
    pub fn new(
        tp_cred_pres_ibs_zfm: impl Into<String>,
        v_cred_pres_ibs_zfm: impl Into<String>,
    ) -> Self {
        Self {
            tp_cred_pres_ibs_zfm: tp_cred_pres_ibs_zfm.into(),
            v_cred_pres_ibs_zfm: v_cred_pres_ibs_zfm.into(),
            compet_apur: None,
        }
    }
    /// Set competencia de apuracao.
    pub fn compet_apur(mut self, v: impl Into<String>) -> Self {
        self.compet_apur = Some(v.into());
        self
    }
}

// ── Ajuste de Competencia ───────────────────────────────────────────────

/// Grupo de ajuste de competencia: `<gAjusteCompet>`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[non_exhaustive]
pub struct GAjusteCompetData {
    /// Competencia de apuracao (`competApur`), e.g. `"2025-06"`.
    pub compet_apur: String,
    /// Valor do IBS (`vIBS`).
    pub v_ibs: String,
    /// Valor da CBS (`vCBS`).
    pub v_cbs: String,
}

impl GAjusteCompetData {
    /// Create a new `GAjusteCompetData`.
    pub fn new(
        compet_apur: impl Into<String>,
        v_ibs: impl Into<String>,
        v_cbs: impl Into<String>,
    ) -> Self {
        Self {
            compet_apur: compet_apur.into(),
            v_ibs: v_ibs.into(),
            v_cbs: v_cbs.into(),
        }
    }
}

// ── Estorno de Credito ──────────────────────────────────────────────────

/// Grupo de estorno de credito: `<gEstornoCred>`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[non_exhaustive]
pub struct GEstornoCredData {
    /// Valor do IBS estornado (`vIBSEstCred`).
    pub v_ibs_est_cred: String,
    /// Valor da CBS estornada (`vCBSEstCred`).
    pub v_cbs_est_cred: String,
    /// Data da perda, do roubo ou do furto (`dPerda`), em AAAA-MM-DD. Exigida na nota
    /// de débito por perda em estoque.
    pub d_perda: Option<String>,
}

impl GEstornoCredData {
    /// Create a new `GEstornoCredData`.
    pub fn new(v_ibs_est_cred: impl Into<String>, v_cbs_est_cred: impl Into<String>) -> Self {
        Self {
            v_ibs_est_cred: v_ibs_est_cred.into(),
            v_cbs_est_cred: v_cbs_est_cred.into(),
            d_perda: None,
        }
    }
    /// Define a data da perda.
    pub fn d_perda(mut self, v: impl Into<String>) -> Self {
        self.d_perda = Some(v.into());
        self
    }
}

// ── Credito Presumido por Operacao ──────────────────────────────────────

/// IBS credito presumido sub-group: `<gIBSCredPres>`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[non_exhaustive]
pub struct GIbsCredPresData {
    /// Percentual do credito presumido (`pCredPres`).
    pub p_cred_pres: String,
    /// Valor do credito presumido (`vCredPres`). Optional -- choice with `vCredPresCondSus`.
    pub v_cred_pres: Option<String>,
    /// Valor do credito presumido em condicao suspensiva (`vCredPresCondSus`). Optional.
    pub v_cred_pres_cond_sus: Option<String>,
}

impl GIbsCredPresData {
    /// Create with vCredPres.
    pub fn with_cred_pres(p_cred_pres: impl Into<String>, v_cred_pres: impl Into<String>) -> Self {
        Self {
            p_cred_pres: p_cred_pres.into(),
            v_cred_pres: Some(v_cred_pres.into()),
            v_cred_pres_cond_sus: None,
        }
    }
    /// Create with vCredPresCondSus.
    pub fn with_cred_pres_cond_sus(
        p_cred_pres: impl Into<String>,
        v_cred_pres_cond_sus: impl Into<String>,
    ) -> Self {
        Self {
            p_cred_pres: p_cred_pres.into(),
            v_cred_pres: None,
            v_cred_pres_cond_sus: Some(v_cred_pres_cond_sus.into()),
        }
    }
}

/// CBS credito presumido sub-group: `<gCBSCredPres>`.
pub type GCbsCredPresData = GIbsCredPresData;

/// Texto oficial de `xDecPag`, com acentos.
pub const DECLARACAO_PAGAMENTO: &str = "Declaro, para fins de apropriação do crédito presumido solicitado, relativo à operação registrada no documento fiscal eletrônico: I - já ter efetuado o pagamento integral do valor da operação ao fornecedor, nos termos do art. 126, § 5º, II, da Lei Complementar nº 214, de 16 de janeiro de 2025; II - estar ciente de que a prestação de declaração falsa sujeita-me às penalidades administrativas e sanções penais previstas na legislação, sem prejuízo do estorno do crédito indevidamente apropriado com os acréscimos legais.";

/// Texto oficial de `xDecPag`, sem acentos.
pub const DECLARACAO_PAGAMENTO_SEM_ACENTOS: &str = "Declaro, para fins de apropriacao do credito presumido solicitado, relativo a operacao registrada no documento fiscal eletronico: I - ja ter efetuado o pagamento integral do valor da operacao ao fornecedor, nos termos do art. 126, paragrafo 5o, II, da Lei Complementar no 214, de 16 de janeiro de 2025; II - estar ciente de que a prestacao de declaracao falsa sujeita-me as penalidades administrativas e sancoes penais previstas na legislacao, sem prejuizo do estorno do credito indevidamente apropriado com os acrescimos legais.";

/// Grupo de credito presumido por operacao: `<gCredPresOper>`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[non_exhaustive]
pub struct GCredPresOperData {
    /// Base de calculo do credito presumido (`vBCCredPres`).
    pub v_bc_cred_pres: String,
    /// Codigo de classificacao do credito presumido (`cCredPres`).
    pub c_cred_pres: String,
    /// Declaração de pagamento ao fornecedor (`xDecPag`): [`DECLARACAO_PAGAMENTO`] ou
    /// [`DECLARACAO_PAGAMENTO_SEM_ACENTOS`]. Opcional.
    pub x_dec_pag: Option<String>,
    /// IBS credito presumido. Optional.
    pub g_ibs_cred_pres: Option<GIbsCredPresData>,
    /// CBS credito presumido. Optional.
    pub g_cbs_cred_pres: Option<GCbsCredPresData>,
}

impl GCredPresOperData {
    /// Create a new `GCredPresOperData`.
    pub fn new(v_bc_cred_pres: impl Into<String>, c_cred_pres: impl Into<String>) -> Self {
        Self {
            v_bc_cred_pres: v_bc_cred_pres.into(),
            c_cred_pres: c_cred_pres.into(),
            x_dec_pag: None,
            g_ibs_cred_pres: None,
            g_cbs_cred_pres: None,
        }
    }
    /// Define a declaração de pagamento ao fornecedor.
    pub fn x_dec_pag(mut self, v: impl Into<String>) -> Self {
        self.x_dec_pag = Some(v.into());
        self
    }
    /// Set IBS credito presumido.
    pub fn g_ibs_cred_pres(mut self, v: GIbsCredPresData) -> Self {
        self.g_ibs_cred_pres = Some(v);
        self
    }
    /// Set CBS credito presumido.
    pub fn g_cbs_cred_pres(mut self, v: GCbsCredPresData) -> Self {
        self.g_cbs_cred_pres = Some(v);
        self
    }
}

/// Alíquota e valor de um tributo dentro do Simples Nacional.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[non_exhaustive]
pub struct GTributoSnData {
    /// Alíquota (`pIBSSN` ou `pCBSSN`), por exemplo `"0.60"`.
    pub aliquota: String,
    /// Valor (`vIBSSN` ou `vCBSSN`), por exemplo `"6.00"`.
    pub valor: String,
}

impl GTributoSnData {
    /// Cria o par de alíquota e valor.
    pub fn new(aliquota: impl Into<String>, valor: impl Into<String>) -> Self {
        Self {
            aliquota: aliquota.into(),
            valor: valor.into(),
        }
    }
}

/// Composição do IBS e da CBS no Simples Nacional: `<gTribSN>` (NT 2026.005).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[non_exhaustive]
pub struct GTribSnData {
    /// IBS (`gIBSSN`). Opcional.
    pub g_ibs_sn: Option<GTributoSnData>,
    /// CBS (`gCBSSN`).
    pub g_cbs_sn: GTributoSnData,
}

impl GTribSnData {
    /// Cria o grupo só com a CBS.
    pub fn new(g_cbs_sn: GTributoSnData) -> Self {
        Self {
            g_ibs_sn: None,
            g_cbs_sn,
        }
    }
    /// Define o IBS.
    pub fn g_ibs_sn(mut self, v: GTributoSnData) -> Self {
        self.g_ibs_sn = Some(v);
        self
    }
}
