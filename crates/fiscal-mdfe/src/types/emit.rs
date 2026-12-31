//! Bloco `<emit>` — identificação do emitente do MDF-e 3.00.

use serde::{Deserialize, Serialize};

#[cfg(feature = "ts")]
use ts_rs::TS;

/// `<emit>` — bloco do emitente do MDF-e.
///
/// Aceita tanto pessoa jurídica (`CNPJ` de 14 dígitos) quanto pessoa física
/// (`CPF` de 11 dígitos). Para emitente CPF, o leiaute 3.00 exige série na
/// faixa `920..=969` (exceto no Regime Especial NFF, `tpEmis = "3"`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct Emit {
    /// Documento do emitente: CNPJ (14 dígitos) ou CPF (11 dígitos).
    /// A tag `<CNPJ>` ou `<CPF>` é escolhida automaticamente pela quantidade de dígitos.
    pub tax_id: String,
    /// `IE` — inscrição estadual.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ie: Option<String>,
    /// `xNome` — razão social ou nome.
    pub x_nome: String,
    /// `xFant` — nome fantasia.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_fant: Option<String>,
    /// `enderEmit` — endereço do emitente.
    pub ender_emit: EnderEmit,
}

/// `enderEmit` — endereço do emitente.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct EnderEmit {
    /// `xLgr` — logradouro.
    pub x_lgr: String,
    /// `nro` — número.
    pub nro: String,
    /// `xCpl` — complemento.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_cpl: Option<String>,
    /// `xBairro` — bairro.
    pub x_bairro: String,
    /// `cMun` — código IBGE do município (7 dígitos).
    pub c_mun: String,
    /// `xMun` — nome do município.
    pub x_mun: String,
    /// `CEP` — código postal (8 dígitos).
    pub cep: String,
    /// `UF` — sigla da UF.
    pub uf: String,
    /// `fone` — telefone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fone: Option<String>,
    /// `email` — endereço de e-mail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
}
