//! Blocos complementares de topo de `<infMDFe>`: `<seg>`, `<prodPred>`,
//! `<tot>`, `<infAdic>`, `<infRespTec>`, `<infSolicNFF>` e `<infPAA>`.

use serde::{Deserialize, Serialize};

#[cfg(feature = "ts")]
use ts_rs::TS;

// ── seg ──────────────────────────────────────────────────────────────────────

/// `<seg>` — informações de seguro da carga.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct Seg {
    /// `infResp` — responsável pelo seguro da carga.
    pub inf_resp: SegInfResp,
    /// `infSeg` — informações da seguradora (opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inf_seg: Option<SegInfSeg>,
    /// `nApol` — número da apólice (1–20 caracteres, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub n_apol: Option<String>,
    /// `nAver` — números das averbações do seguro (0..N, 1–40 caracteres cada).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub n_aver: Vec<String>,
}

/// `infResp` — responsável pelo seguro da carga.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct SegInfResp {
    /// `respSeg` — `"1"` emitente do MDF-e, `"2"` contratante do transporte.
    pub resp_seg: String,
    /// `CNPJ` (14 dígitos) ou `CPF` (11 dígitos) do responsável pelo seguro (opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_id: Option<String>,
}

/// `infSeg` — informações da seguradora.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct SegInfSeg {
    /// `xSeg` — nome da seguradora (1–30 caracteres).
    pub x_seg: String,
    /// `CNPJ` — CNPJ da seguradora (14 caracteres).
    pub cnpj: String,
}

// ── prodPred ─────────────────────────────────────────────────────────────────

/// `<prodPred>` — produto predominante da carga (Resolução ANTT 5.867/2020).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct ProdPred {
    /// `tpCarga` — tipo de carga (`"01"` a `"12"`, Resolução ANTT 5.849/2019).
    pub tp_carga: String,
    /// `xProd` — descrição do produto predominante (1–120 caracteres).
    pub x_prod: String,
    /// `cEAN` — GTIN/EAN do produto (opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub c_ean: Option<String>,
    /// `NCM` — código NCM (2 ou 8 dígitos, opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ncm: Option<String>,
    /// `infLotacao` — informações da carga lotação (opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inf_lotacao: Option<InfLotacao>,
}

/// `infLotacao` — localização de carregamento e descarregamento da carga lotação.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct InfLotacao {
    /// `infLocalCarrega` — local de carregamento (CEP ou latitude/longitude).
    pub inf_local_carrega: LocalLotacao,
    /// `infLocalDescarrega` — local de descarregamento (CEP ou latitude/longitude).
    pub inf_local_descarrega: LocalLotacao,
}

/// Local geográfico da carga lotação (`CEP` ou par `latitude`/`longitude`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LocalLotacao {
    /// Localização por CEP (8 dígitos).
    Cep {
        /// `CEP` — 8 dígitos.
        cep: String,
    },
    /// Localização por coordenadas geográficas.
    Coordenadas {
        /// `latitude` — coordenada com 6 casas decimais (ex.: `"-30.034647"`).
        latitude: String,
        /// `longitude` — coordenada com 6 casas decimais (ex.: `"-51.217658"`).
        longitude: String,
    },
}

// ── tot ──────────────────────────────────────────────────────────────────────

/// `<tot>` — totalizadores da carga transportada e documentos vinculados.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct Tot {
    /// `qCTe` — quantidade total de CT-e relacionados.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub q_cte: Option<u32>,
    /// `qNFe` — quantidade total de NF-e relacionadas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub q_nfe: Option<u32>,
    /// `qMDFe` — quantidade total de MDF-e relacionados (aquaviário).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub q_mdfe: Option<u32>,
    /// `vCarga` — valor total da carga transportada em BRL.
    pub v_carga: f64,
    /// `cUnid` — unidade de medida do peso bruto: `"01"` KG, `"02"` TON.
    pub c_unid: String,
    /// `qCarga` — peso bruto total da carga na unidade indicada por `c_unid`.
    pub q_carga: f64,
}

// ── infAdic ──────────────────────────────────────────────────────────────────

/// `<infAdic>` — informações adicionais opcionais.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct InfAdic {
    /// `infAdFisco` — informações adicionais de interesse do Fisco (1–2000 caracteres).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inf_ad_fisco: Option<String>,
    /// `infCpl` — informações complementares de interesse do contribuinte (1–5000 caracteres).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inf_cpl: Option<String>,
}

// ── infRespTec ───────────────────────────────────────────────────────────────

/// `<infRespTec>` — informações do responsável técnico pelo sistema emissor.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct InfRespTec {
    /// `CNPJ` — CNPJ do responsável técnico (14 caracteres).
    pub cnpj: String,
    /// `xContato` — nome do contato técnico (2–60 caracteres).
    pub x_contato: String,
    /// `email` — e-mail do responsável técnico (6–60 caracteres).
    pub email: String,
    /// `fone` — telefone com DDD (7–12 dígitos).
    pub fone: String,
    /// `idCSRT` — identificador do CSRT (3 dígitos, deve acompanhar `hash_csrt`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_csrt: Option<String>,
    /// `hashCSRT` — hash SHA-1 em Base64 do CSRT + chave (20 bytes codificados).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash_csrt: Option<String>,
}

// ── infSolicNFF ──────────────────────────────────────────────────────────────

/// `<infSolicNFF>` — pedido de emissão da Nota Fiscal Fácil.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct InfSolicNff {
    /// `xSolic` — solicitação serializada do aplicativo emissor (2–8000 caracteres).
    pub x_solic: String,
}

// ── infPAA ───────────────────────────────────────────────────────────────────

/// `<infPAA>` — Provedor de Assinatura e Autorização.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct InfPaa {
    /// `CNPJPAA` — CNPJ do provedor de assinatura e autorização (14 caracteres).
    pub cnpj_paa: String,
    /// `PAASignature` — assinatura RSA do emitente para DF-e gerado por PAA.
    pub paa_signature: PaaSignature,
}

/// `PAASignature` — assinatura RSA do emitente no bloco `<infPAA>`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct PaaSignature {
    /// `SignatureValue` — assinatura RSA-SHA1 do atributo `Id` em Base64.
    pub signature_value: String,
    /// `RSAKeyValue` — chave pública RSA no padrão XML.
    pub rsa_key_value: RsaKeyValue,
}

/// `RSAKeyValue` — chave pública RSA (`Modulus` e `Exponent` em Base64).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct RsaKeyValue {
    /// `Modulus` — módulo da chave pública RSA em Base64.
    pub modulus: String,
    /// `Exponent` — expoente da chave pública RSA em Base64.
    pub exponent: String,
}
