//! Demais modais do MDF-e 3.00 (`aereo`, `aquav`, `ferrov`) e enum [`Modal`].

use serde::{Deserialize, Serialize};

#[cfg(feature = "ts")]
use ts_rs::TS;

use super::Rodo;

/// `<infModal>` — modal de transporte. Exatamente um modal é emitido dentro de
/// `<infModal versaoModal="3.00">`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Modal {
    /// Modal rodoviário (`rodo`).
    Rodo(Rodo),
    /// Modal aéreo (`aereo`).
    Aereo(Aereo),
    /// Modal aquaviário (`aquav`).
    Aquav(Aquav),
    /// Modal ferroviário (`ferrov`).
    Ferrov(Ferrov),
}

// ── aereo ─────────────────────────────────────────────────────────────────────

/// `aereo` — bloco do modal aéreo. Todos os campos são obrigatórios no XSD 3.00.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct Aereo {
    /// `nac` — marca da nacionalidade da aeronave (1–4 caracteres).
    pub nac: String,
    /// `matr` — marca de matrícula da aeronave (1–6 caracteres).
    pub matr: String,
    /// `nVoo` — número do voo (5–9 caracteres).
    pub n_voo: String,
    /// `cAerEmb` — aeródromo de embarque (IATA/OACI, 3–4 caracteres).
    pub c_aer_emb: String,
    /// `cAerDes` — aeródromo de destino (3–4 caracteres).
    pub c_aer_des: String,
    /// `dVoo` — data do voo (`AAAA-MM-DD`).
    pub d_voo: String,
}

// ── aquav ─────────────────────────────────────────────────────────────────────

/// `aquav` — bloco do modal aquaviário.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct Aquav {
    /// `irin` — IRIN do navio (1–10 caracteres).
    pub irin: String,
    /// `tpEmb` — código do tipo de embarcação (2 dígitos).
    pub tp_emb: String,
    /// `cEmbar` — código da embarcação (1–10 caracteres).
    pub c_embar: String,
    /// `xEmbar` — nome da embarcação (1–60 caracteres).
    pub x_embar: String,
    /// `nViag` — número da viagem.
    pub n_viag: String,
    /// `cPrtEmb` — código do porto de embarque (1–5 caracteres).
    pub c_prt_emb: String,
    /// `cPrtDest` — código do porto de destino (1–5 caracteres).
    pub c_prt_dest: String,
    /// `prtTrans` — porto de transbordo (opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prt_trans: Option<String>,
    /// `tpNav` — tipo de navegação: `0` interior, `1` cabotagem (opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tp_nav: Option<String>,
    /// `infTermCarreg` — terminais de carregamento (0–5).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inf_term_carreg: Vec<TermCarreg>,
    /// `infTermDescarreg` — terminais de descarregamento (0–5).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inf_term_descarreg: Vec<TermDescarreg>,
    /// `infEmbComb` — embarcações do comboio (0–30).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inf_emb_comb: Vec<EmbComb>,
    /// `infUnidCargaVazia` — unidades de carga vazias.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inf_unid_carga_vazia: Vec<UnidCargaVazia>,
    /// `infUnidTranspVazia` — unidades de transporte vazias.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inf_unid_transp_vazia: Vec<UnidTranspVazia>,
    /// `MMSI` — Maritime Mobile Service Identity (9 dígitos, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mmsi: Option<String>,
}

/// `infTermCarreg` — terminal de carregamento.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct TermCarreg {
    /// `cTermCarreg` — código do terminal (1–8 caracteres).
    pub c_term_carreg: String,
    /// `xTermCarreg` — nome do terminal (1–60 caracteres).
    pub x_term_carreg: String,
}

/// `infTermDescarreg` — terminal de descarregamento.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct TermDescarreg {
    /// `cTermDescarreg` — código do terminal (1–8 caracteres).
    pub c_term_descarreg: String,
    /// `xTermDescarreg` — nome do terminal (1–60 caracteres).
    pub x_term_descarreg: String,
}

/// `infEmbComb` — embarcação do comboio.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct EmbComb {
    /// `cEmbComb` — código da embarcação do comboio (1–10 caracteres).
    pub c_emb_comb: String,
    /// `xBalsa` — identificador da balsa (1–60 caracteres).
    pub x_balsa: String,
}

/// `infUnidCargaVazia` — unidade de carga vazia.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct UnidCargaVazia {
    /// `idUnidCargaVazia` — identificador da unidade de carga vazia.
    pub id_unid_carga_vazia: String,
    /// `tpUnidCargaVazia` — tipo: `1` container, `2` ULD, `3` pallet, `4` outros.
    pub tp_unid_carga_vazia: String,
}

/// `infUnidTranspVazia` — unidade de transporte vazia.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct UnidTranspVazia {
    /// `idUnidTranspVazia` — identificador da unidade de transporte vazia.
    pub id_unid_transp_vazia: String,
    /// `tpUnidTranspVazia` — tipo: `1` rodoviário tração, `2` rodoviário reboque.
    pub tp_unid_transp_vazia: String,
}

// ── ferrov ────────────────────────────────────────────────────────────────────

/// `ferrov` — bloco do modal ferroviário.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct Ferrov {
    /// `trem` — composição do trem.
    pub trem: Trem,
    /// `vag` — vagões (ao menos um).
    pub vag: Vec<Vag>,
}

/// `trem` — informações da composição do trem.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct Trem {
    /// `xPref` — prefixo do trem (1–10 caracteres).
    pub x_pref: String,
    /// `dhTrem` — data e hora de liberação na origem (opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dh_trem: Option<String>,
    /// `xOri` — sigla da estação de origem (1–3 caracteres).
    pub x_ori: String,
    /// `xDest` — sigla da estação de destino (1–3 caracteres).
    pub x_dest: String,
    /// `qVag` — quantidade de vagões carregados.
    pub q_vag: String,
}

/// `vag` — informações de um vagão.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct Vag {
    /// `pesoBC` — peso base de cálculo do frete em toneladas (decimal exato).
    pub peso_bc: String,
    /// `pesoR` — peso real em toneladas (decimal exato).
    pub peso_r: String,
    /// `tpVag` — tipo de vagão (3 caracteres, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tp_vag: Option<String>,
    /// `serie` — série de identificação do vagão (3 caracteres).
    pub serie: String,
    /// `nVag` — número de identificação do vagão.
    pub n_vag: String,
    /// `nSeq` — sequência do vagão na composição (opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n_seq: Option<String>,
    /// `TU` — tonelada útil (decimal exato).
    pub tu: String,
}
