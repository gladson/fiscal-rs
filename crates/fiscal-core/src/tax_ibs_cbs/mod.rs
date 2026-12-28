//! IBS/CBS (Imposto sobre Bens e Servicos / Contribuicao sobre Bens e Servicos) XML generation
//! for NF-e items -- PL_010 tax reform.
//!
//! This module provides all the data types and XML builders corresponding to
//! the PHP `TraitTagDetIBSCBS` methods:
//!
//! - `IbsCbsData` / `build_ibs_cbs_xml` -- `<IBSCBS>` element inside `<imposto>`
//! - Sub-groups: `GIbsCbsData`, `GIbsUfData`, `GIbsMunData`, `GCbsData`
//! - `GDifData`, `GDevTribData`, `GRedData` -- optional sub-sub-groups
//! - `GTribRegularData` -- tributacao regular
//! - `GTribCompraGovData` -- compra governamental
//! - `GIbsCbsMonoData` -- monofasico (combustiveis)
//! - `GTransfCredData` -- transferencia de credito
//! - `GCredPresIbsZfmData` -- credito presumido ZFM
//! - `GAjusteCompetData` -- ajuste de competencia
//! - `GEstornoCredData` -- estorno de credito
//! - `GCredPresOperData` -- credito presumido por operacao

use serde::{Deserialize, Serialize};

mod build_item;
mod totals;
mod types_advalorem;
mod types_mono;
mod types_special;

pub use build_item::build_ibs_cbs_xml;
pub use totals::*;
pub use types_advalorem::*;
pub use types_mono::*;
pub use types_special::*;

#[cfg(test)]
mod tests;

// ── Main IBS/CBS data ───────────────────────────────────────────────────

/// Complete IBS/CBS data for a single invoice item: `<IBSCBS>` inside `<imposto>`.
///
/// Follows the PHP `tagIBSCBS` + all appended sub-groups.
/// `gIBSCBS` and `gIBSCBSMono` are mutually exclusive (choice).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[non_exhaustive]
pub struct IbsCbsData {
    /// CST code (`CST`).
    pub cst: String,
    /// Codigo de classificacao tributaria (`cClassTrib`).
    pub c_class_trib: String,
    /// Indicador de doacao (`indDoacao`). When `true`, emits `<indDoacao>1</indDoacao>`.
    #[serde(default)]
    pub ind_doacao: bool,
    /// Tributacao ad-valorem (`gIBSCBS`). Optional -- choice with `g_ibs_cbs_mono`.
    pub g_ibs_cbs: Option<GIbsCbsData>,
    /// Tributacao regular (`gTribRegular`). Optional.
    pub g_trib_regular: Option<GTribRegularData>,
    /// Tributacao compra governamental (`gTribCompraGov`). Optional.
    pub g_trib_compra_gov: Option<GTribCompraGovData>,
    /// Monofasico (`gIBSCBSMono`). Optional -- choice with `g_ibs_cbs`.
    pub g_ibs_cbs_mono: Option<GIbsCbsMonoData>,
    /// Transferencia de credito (`gTransfCred`). Optional.
    pub g_transf_cred: Option<GTransfCredData>,
    /// Credito presumido ZFM (`gCredPresIBSZFM`). Optional.
    pub g_cred_pres_ibs_zfm: Option<GCredPresIbsZfmData>,
    /// Ajuste de competencia (`gAjusteCompet`). Optional.
    pub g_ajuste_compet: Option<GAjusteCompetData>,
    /// Estorno de credito (`gEstornoCred`). Optional.
    pub g_estorno_cred: Option<GEstornoCredData>,
    /// Credito presumido por operacao (`gCredPresOper`). Optional.
    pub g_cred_pres_oper: Option<GCredPresOperData>,
    /// IBS e CBS que compõem o valor pago pelo optante do Simples Nacional (`gTribSN`,
    /// NT 2026.005).
    pub g_trib_sn: Option<GTribSnData>,
}

impl IbsCbsData {
    /// Create a new `IbsCbsData` with required CST and classification code.
    pub fn new(cst: impl Into<String>, c_class_trib: impl Into<String>) -> Self {
        Self {
            cst: cst.into(),
            c_class_trib: c_class_trib.into(),
            ..Default::default()
        }
    }
    /// Set indicador de doacao.
    pub fn ind_doacao(mut self, v: bool) -> Self {
        self.ind_doacao = v;
        self
    }
    /// Set tributacao ad-valorem.
    pub fn g_ibs_cbs(mut self, v: GIbsCbsData) -> Self {
        self.g_ibs_cbs = Some(v);
        self
    }
    /// Set tributacao regular.
    pub fn g_trib_regular(mut self, v: GTribRegularData) -> Self {
        self.g_trib_regular = Some(v);
        self
    }
    /// Set tributacao compra governamental.
    pub fn g_trib_compra_gov(mut self, v: GTribCompraGovData) -> Self {
        self.g_trib_compra_gov = Some(v);
        self
    }
    /// Set monofasico.
    pub fn g_ibs_cbs_mono(mut self, v: GIbsCbsMonoData) -> Self {
        self.g_ibs_cbs_mono = Some(v);
        self
    }
    /// Set transferencia de credito.
    pub fn g_transf_cred(mut self, v: GTransfCredData) -> Self {
        self.g_transf_cred = Some(v);
        self
    }
    /// Set credito presumido ZFM.
    pub fn g_cred_pres_ibs_zfm(mut self, v: GCredPresIbsZfmData) -> Self {
        self.g_cred_pres_ibs_zfm = Some(v);
        self
    }
    /// Set ajuste de competencia.
    pub fn g_ajuste_compet(mut self, v: GAjusteCompetData) -> Self {
        self.g_ajuste_compet = Some(v);
        self
    }
    /// Set estorno de credito.
    pub fn g_estorno_cred(mut self, v: GEstornoCredData) -> Self {
        self.g_estorno_cred = Some(v);
        self
    }
    /// Set credito presumido por operacao.
    pub fn g_cred_pres_oper(mut self, v: GCredPresOperData) -> Self {
        self.g_cred_pres_oper = Some(v);
        self
    }
    /// Define a composição do Simples Nacional.
    pub fn g_trib_sn(mut self, v: GTribSnData) -> Self {
        self.g_trib_sn = Some(v);
        self
    }

    /// Validate this IBS/CBS data against the PL_010 structural restrictions.
    ///
    /// This is additive and does not build XML or alter the legacy builder.
    pub fn validate(&self) -> Result<(), crate::FiscalError> {
        validate_code("CST", &self.cst, 3)?;
        validate_code("cClassTrib", &self.c_class_trib, 6)?;

        let primary_count = [
            self.g_ibs_cbs.is_some(),
            self.g_ibs_cbs_mono.is_some(),
            self.g_transf_cred.is_some(),
            self.g_ajuste_compet.is_some(),
        ]
        .into_iter()
        .filter(|present| *present)
        .count();
        if primary_count > 1 {
            return invalid("IBSCBS", "choice groups are mutually exclusive");
        }
        if (self.g_trib_regular.is_some() || self.g_trib_compra_gov.is_some())
            && self.g_ibs_cbs.is_none()
        {
            return invalid("IBSCBS.gTribRegular/gTribCompraGov", "requires gIBSCBS");
        }
        if self.g_cred_pres_ibs_zfm.is_some() && self.g_cred_pres_oper.is_some() {
            return invalid(
                "IBSCBS.gCredPresIBSZFM/gCredPresOper",
                "choice groups are mutually exclusive",
            );
        }
        if let Some(value) = &self.g_ibs_cbs {
            value.validate()?;
        }
        if let Some(value) = &self.g_ibs_cbs_mono {
            value.validate()?;
        }
        if let Some(value) = &self.g_trib_regular {
            value.validate()?;
        }
        if let Some(value) = &self.g_trib_compra_gov {
            value.validate()?;
        }
        if let Some(value) = &self.g_transf_cred {
            value.validate()?;
        }
        if let Some(value) = &self.g_cred_pres_ibs_zfm {
            value.validate()?;
        }
        if let Some(value) = &self.g_ajuste_compet {
            value.validate()?;
        }
        if let Some(value) = &self.g_estorno_cred {
            value.validate()?;
        }
        if let Some(value) = &self.g_cred_pres_oper {
            value.validate()?;
        }
        if let Some(value) = &self.g_trib_sn {
            value.validate()?;
        }
        Ok(())
    }
}

/// Build `<IBSCBS>` after validating the complete data structure.
pub fn try_build_ibs_cbs_xml(data: &IbsCbsData) -> Result<String, crate::FiscalError> {
    data.validate()?;
    Ok(build_item::serialize_ibs_cbs_xml(data))
}

fn invalid(path: &str, reason: &str) -> Result<(), crate::FiscalError> {
    Err(crate::FiscalError::InvalidTaxData(format!(
        "{path}: {reason}"
    )))
}

fn required(path: &str, value: &str) -> Result<(), crate::FiscalError> {
    if value.is_empty() {
        return invalid(path, "value must not be empty");
    }
    Ok(())
}

fn validate_code(path: &str, value: &str, len: usize) -> Result<(), crate::FiscalError> {
    required(path, value)?;
    if value.len() != len || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return invalid(path, "must contain only digits with the XSD length");
    }
    Ok(())
}

pub(crate) fn validate_decimal(
    path: &str,
    value: &str,
    max_integer: usize,
    decimals: usize,
) -> Result<(), crate::FiscalError> {
    required(path, value)?;
    let (integer, fraction) = value
        .split_once('.')
        .map_or((value, None), |(i, f)| (i, Some(f)));
    if integer.is_empty()
        || integer.len() > max_integer
        || !integer.bytes().all(|byte| byte.is_ascii_digit())
    {
        return invalid(path, "does not match the PL_010 decimal format");
    }
    if integer.len() > 1 && integer.starts_with('0') {
        return invalid(path, "does not match the PL_010 decimal format");
    }
    if let Some(fraction) = fraction {
        if fraction.len() != decimals || !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
            return invalid(path, "does not match the PL_010 decimal format");
        }
    }
    if integer == "0" && fraction.is_some_and(|part| part.len() != decimals) {
        return invalid(path, "does not match the PL_010 decimal format");
    }
    Ok(())
}

fn validate_rate(path: &str, value: &str) -> Result<(), crate::FiscalError> {
    required(path, value)?;
    let (integer, fraction) = value
        .split_once('.')
        .map_or((value, None), |(i, f)| (i, Some(f)));
    if integer.is_empty() || integer.len() > 3 || !integer.bytes().all(|byte| byte.is_ascii_digit())
    {
        return invalid(path, "does not match the PL_010 rate format");
    }
    if integer.len() > 1 && integer.starts_with('0') {
        return invalid(path, "does not match the PL_010 rate format");
    }
    if let Some(fraction) = fraction {
        if !(2..=4).contains(&fraction.len()) || !fraction.bytes().all(|byte| byte.is_ascii_digit())
        {
            return invalid(path, "does not match the PL_010 rate format");
        }
    }
    Ok(())
}

fn validate_compet(path: &str, value: &str) -> Result<(), crate::FiscalError> {
    required(path, value)?;
    let Some((year, month)) = value.split_once('-') else {
        return invalid(path, "must use YYYY-MM format");
    };
    let Ok(year) = year.parse::<u32>() else {
        return invalid(path, "must use YYYY-MM format");
    };
    let Ok(month) = month.parse::<u32>() else {
        return invalid(path, "must use YYYY-MM format");
    };
    if value.len() != 7 || !(1..=12).contains(&month) || year < 2025 {
        return invalid(path, "must be a valid PL_010 period from 2025-01 onward");
    }
    if year == 2025 && month == 0 {
        return invalid(path, "must be a valid PL_010 period");
    }
    Ok(())
}

impl GIbsCbsData {
    pub fn validate(&self) -> Result<(), crate::FiscalError> {
        validate_decimal("gIBSCBS.vBC", &self.v_bc, 13, 2)?;
        if let Some(value) = &self.g_red_bc {
            value.validate()?;
        }
        self.g_ibs_uf.validate()?;
        self.g_ibs_mun.validate()?;
        if let Some(value) = &self.v_ibs {
            validate_decimal("gIBSCBS.vIBS", value, 13, 2)?;
        }
        self.g_cbs.validate()
    }
}

impl GIbsUfData {
    pub fn validate(&self) -> Result<(), crate::FiscalError> {
        validate_rate("gIBSCBS.gIBSUF.pIBSUF", &self.p_ibs_uf)?;
        if let Some(value) = &self.g_dif {
            value.validate()?;
        }
        if let Some(value) = &self.g_dev_trib {
            value.validate()?;
        }
        if let Some(value) = &self.g_red {
            value.validate()?;
        }
        validate_decimal("gIBSCBS.gIBSUF.vIBSUF", &self.v_ibs_uf, 13, 2)
    }
}

impl GIbsMunData {
    pub fn validate(&self) -> Result<(), crate::FiscalError> {
        validate_rate("gIBSCBS.gIBSMun.pIBSMun", &self.p_ibs_mun)?;
        if let Some(value) = &self.g_dif {
            value.validate()?;
        }
        if let Some(value) = &self.g_dev_trib {
            value.validate()?;
        }
        if let Some(value) = &self.g_red {
            value.validate()?;
        }
        validate_decimal("gIBSCBS.gIBSMun.vIBSMun", &self.v_ibs_mun, 13, 2)
    }
}

impl GCbsData {
    pub fn validate(&self) -> Result<(), crate::FiscalError> {
        validate_rate("gIBSCBS.gCBS.pCBS", &self.p_cbs)?;
        if let Some(value) = &self.g_dif {
            value.validate()?;
        }
        if let Some(value) = &self.g_dev_trib {
            value.validate()?;
        }
        if let Some(value) = &self.g_red {
            value.validate()?;
        }
        if let Some(value) = &self.g_alc_zfm_cbs {
            value.validate()?;
        }
        validate_decimal("gIBSCBS.gCBS.vCBS", &self.v_cbs, 13, 2)
    }
}

impl GTribSnData {
    pub fn validate(&self) -> Result<(), crate::FiscalError> {
        if let Some(ibs) = &self.g_ibs_sn {
            validate_rate("gTribSN.gIBSSN.pIBSSN", &ibs.aliquota)?;
            validate_decimal("gTribSN.gIBSSN.vIBSSN", &ibs.valor, 13, 2)?;
        }
        validate_rate("gTribSN.gCBSSN.pCBSSN", &self.g_cbs_sn.aliquota)?;
        validate_decimal("gTribSN.gCBSSN.vCBSSN", &self.g_cbs_sn.valor, 13, 2)
    }
}

impl GRedBcData {
    pub fn validate(&self) -> Result<(), crate::FiscalError> {
        if self.v_red_bc_ibs.is_none() && self.v_red_bc_cbs.is_none() {
            return invalid("gIBSCBS.gRedBC", "informe vRedBCIBS ou vRedBCCBS");
        }
        if let Some(value) = &self.v_red_bc_ibs {
            validate_decimal("gIBSCBS.gRedBC.vRedBCIBS", value, 13, 2)?;
        }
        if let Some(value) = &self.v_red_bc_cbs {
            validate_decimal("gIBSCBS.gRedBC.vRedBCCBS", value, 13, 2)?;
        }
        Ok(())
    }
}

impl GAlcZfmCbsData {
    pub fn validate(&self) -> Result<(), crate::FiscalError> {
        if !matches!(self.tp_alc_zfm_cbs.as_str(), "1" | "2") {
            return invalid("gCBS.gALCZFMCBS.tpALCZFMCBS", "deve ser 1 ou 2");
        }
        if let Some(value) = &self.n_proc_suframa {
            if !(8..=12).contains(&value.chars().count()) || value.trim() != value {
                return invalid(
                    "gCBS.gALCZFMCBS.nProcSuframa",
                    "deve ter de 8 a 12 caracteres, sem espaço nas pontas",
                );
            }
        }
        validate_rate("gCBS.gALCZFMCBS.pAliqEfetRegCBS", &self.p_aliq_efet_reg_cbs)?;
        validate_decimal("gCBS.gALCZFMCBS.vTribRegCBS", &self.v_trib_reg_cbs, 13, 2)
    }
}

impl GDifData {
    pub fn validate(&self) -> Result<(), crate::FiscalError> {
        validate_rate("gDif.pDif", &self.p_dif)?;
        validate_decimal("gDif.vDif", &self.v_dif, 13, 2)
    }
}
impl GDevTribData {
    pub fn validate(&self) -> Result<(), crate::FiscalError> {
        if let Some(value) = &self.p_dev_trib {
            validate_rate("gDevTrib.pDevTrib", value)?;
        }
        validate_decimal("gDevTrib.vDevTrib", &self.v_dev_trib, 13, 2)
    }
}
impl GRedData {
    pub fn validate(&self) -> Result<(), crate::FiscalError> {
        validate_rate("gRed.pRedAliq", &self.p_red_aliq)?;
        validate_rate("gRed.pAliqEfet", &self.p_aliq_efet)
    }
}

impl GTribRegularData {
    pub fn validate(&self) -> Result<(), crate::FiscalError> {
        validate_code("gTribRegular.CSTReg", &self.cst_reg, 3)?;
        validate_code("gTribRegular.cClassTribReg", &self.c_class_trib_reg, 6)?;
        for (path, value) in [
            ("pAliqEfetRegIBSUF", &self.p_aliq_efet_reg_ibs_uf),
            ("pAliqEfetRegIBSMun", &self.p_aliq_efet_reg_ibs_mun),
            ("pAliqEfetRegCBS", &self.p_aliq_efet_reg_cbs),
        ] {
            validate_rate(&format!("gTribRegular.{path}"), value)?;
        }
        for (path, value) in [
            ("vTribRegIBSUF", &self.v_trib_reg_ibs_uf),
            ("vTribRegIBSMun", &self.v_trib_reg_ibs_mun),
            ("vTribRegCBS", &self.v_trib_reg_cbs),
        ] {
            validate_decimal(&format!("gTribRegular.{path}"), value, 13, 2)?;
        }
        Ok(())
    }
}

impl GTribCompraGovData {
    pub fn validate(&self) -> Result<(), crate::FiscalError> {
        for (path, value) in [
            ("pAliqIBSUF", &self.p_aliq_ibs_uf),
            ("pAliqIBSMun", &self.p_aliq_ibs_mun),
            ("pAliqCBS", &self.p_aliq_cbs),
        ] {
            validate_rate(&format!("gTribCompraGov.{path}"), value)?;
        }
        for (path, value) in [
            ("vTribIBSUF", &self.v_trib_ibs_uf),
            ("vTribIBSMun", &self.v_trib_ibs_mun),
            ("vTribCBS", &self.v_trib_cbs),
        ] {
            validate_decimal(&format!("gTribCompraGov.{path}"), value, 13, 2)?;
        }
        Ok(())
    }
}

impl GCredPresIbsZfmData {
    pub fn validate(&self) -> Result<(), crate::FiscalError> {
        let Some(compet_apur) = &self.compet_apur else {
            return Err(crate::FiscalError::MissingRequiredField {
                field: "gCredPresIBSZFM.competApur".into(),
            });
        };
        validate_compet("gCredPresIBSZFM.competApur", compet_apur)?;
        if !matches!(
            self.tp_cred_pres_ibs_zfm.as_str(),
            "0" | "1" | "2" | "3" | "4"
        ) {
            return invalid(
                "gCredPresIBSZFM.tpCredPresIBSZFM",
                "must be one of the PL_010 values",
            );
        }
        validate_decimal(
            "gCredPresIBSZFM.vCredPresIBSZFM",
            &self.v_cred_pres_ibs_zfm,
            13,
            2,
        )
    }
}

impl GTransfCredData {
    pub fn validate(&self) -> Result<(), crate::FiscalError> {
        let Some(compet_apur) = &self.compet_apur else {
            return Err(crate::FiscalError::MissingRequiredField {
                field: "gTransfCred.competApur".into(),
            });
        };
        validate_compet("gTransfCred.competApur", compet_apur)?;
        validate_decimal("gTransfCred.vIBS", &self.v_ibs, 13, 2)?;
        validate_decimal("gTransfCred.vCBS", &self.v_cbs, 13, 2)
    }
}
impl GAjusteCompetData {
    pub fn validate(&self) -> Result<(), crate::FiscalError> {
        validate_compet("gAjusteCompet.competApur", &self.compet_apur)?;
        validate_decimal("gAjusteCompet.vIBS", &self.v_ibs, 13, 2)?;
        validate_decimal("gAjusteCompet.vCBS", &self.v_cbs, 13, 2)
    }
}
impl GEstornoCredData {
    pub fn validate(&self) -> Result<(), crate::FiscalError> {
        validate_decimal("gEstornoCred.vIBSEstCred", &self.v_ibs_est_cred, 13, 2)?;
        validate_decimal("gEstornoCred.vCBSEstCred", &self.v_cbs_est_cred, 13, 2)?;
        if let Some(value) = &self.d_perda {
            let valid = value.starts_with("20")
                && value.len() == 10
                && value.parse::<crate::FiscalDate>().is_ok();
            if !valid {
                return invalid("gEstornoCred.dPerda", "deve ser uma data AAAA-MM-DD");
            }
        }
        Ok(())
    }
}

impl GIbsCbsMonoData {
    pub fn validate(&self) -> Result<(), crate::FiscalError> {
        if let Some(value) = &self.g_mono_padrao {
            validate_decimal("gIBSCBSMono.gMonoPadrao.qBCMono", &value.q_bc_mono, 11, 4)?;
            validate_rate("gIBSCBSMono.gMonoPadrao.adRemIBS", &value.ad_rem_ibs)?;
            validate_rate("gIBSCBSMono.gMonoPadrao.adRemCBS", &value.ad_rem_cbs)?;
            validate_decimal("gIBSCBSMono.gMonoPadrao.vIBSMono", &value.v_ibs_mono, 13, 2)?;
            validate_decimal("gIBSCBSMono.gMonoPadrao.vCBSMono", &value.v_cbs_mono, 13, 2)?;
        }
        if let Some(value) = &self.g_mono_reten {
            validate_decimal(
                "gIBSCBSMono.gMonoReten.qBCMonoReten",
                &value.q_bc_mono_reten,
                11,
                4,
            )?;
            validate_rate(
                "gIBSCBSMono.gMonoReten.adRemIBSReten",
                &value.ad_rem_ibs_reten,
            )?;
            validate_decimal(
                "gIBSCBSMono.gMonoReten.vIBSMonoReten",
                &value.v_ibs_mono_reten,
                13,
                2,
            )?;
            validate_rate(
                "gIBSCBSMono.gMonoReten.adRemCBSReten",
                &value.ad_rem_cbs_reten,
            )?;
            validate_decimal(
                "gIBSCBSMono.gMonoReten.vCBSMonoReten",
                &value.v_cbs_mono_reten,
                13,
                2,
            )?;
        }
        if let Some(value) = &self.g_mono_ret {
            validate_decimal(
                "gIBSCBSMono.gMonoRet.qBCMonoRet",
                &value.q_bc_mono_ret,
                11,
                4,
            )?;
            validate_rate("gIBSCBSMono.gMonoRet.adRemIBSRet", &value.ad_rem_ibs_ret)?;
            validate_decimal(
                "gIBSCBSMono.gMonoRet.vIBSMonoRet",
                &value.v_ibs_mono_ret,
                13,
                2,
            )?;
            validate_rate("gIBSCBSMono.gMonoRet.adRemCBSRet", &value.ad_rem_cbs_ret)?;
            validate_decimal(
                "gIBSCBSMono.gMonoRet.vCBSMonoRet",
                &value.v_cbs_mono_ret,
                13,
                2,
            )?;
        }
        if let Some(value) = &self.g_mono_dif {
            validate_rate("gIBSCBSMono.gMonoDif.pDifIBS", &value.p_dif_ibs)?;
            validate_decimal(
                "gIBSCBSMono.gMonoDif.vIBSMonoDif",
                &value.v_ibs_mono_dif,
                13,
                2,
            )?;
            validate_rate("gIBSCBSMono.gMonoDif.pDifCBS", &value.p_dif_cbs)?;
            validate_decimal(
                "gIBSCBSMono.gMonoDif.vCBSMonoDif",
                &value.v_cbs_mono_dif,
                13,
                2,
            )?;
        }
        validate_decimal(
            "gIBSCBSMono.vTotIBSMonoItem",
            &self.v_tot_ibs_mono_item,
            13,
            2,
        )?;
        validate_decimal(
            "gIBSCBSMono.vTotCBSMonoItem",
            &self.v_tot_cbs_mono_item,
            13,
            2,
        )
    }
}

impl GCredPresOperData {
    pub fn validate(&self) -> Result<(), crate::FiscalError> {
        validate_decimal("gCredPresOper.vBCCredPres", &self.v_bc_cred_pres, 13, 2)?;
        validate_code("gCredPresOper.cCredPres", &self.c_cred_pres, 2)?;
        if let Some(value) = &self.x_dec_pag {
            let official = [DECLARACAO_PAGAMENTO, DECLARACAO_PAGAMENTO_SEM_ACENTOS];
            if !official.contains(&value.as_str()) {
                return invalid("gCredPresOper.xDecPag", "deve ser um dos textos oficiais");
            }
        }
        for value in [&self.g_ibs_cred_pres, &self.g_cbs_cred_pres]
            .into_iter()
            .flatten()
        {
            validate_rate("gCredPresOper.pCredPres", &value.p_cred_pres)?;
            if value.v_cred_pres.is_some() == value.v_cred_pres_cond_sus.is_some() {
                return invalid(
                    "gCredPresOper",
                    "credit value choice requires exactly one value",
                );
            }
            if let Some(amount) = &value.v_cred_pres {
                validate_decimal("gCredPresOper.vCredPres", amount, 13, 2)?;
            }
            if let Some(amount) = &value.v_cred_pres_cond_sus {
                validate_decimal("gCredPresOper.vCredPresCondSus", amount, 13, 2)?;
            }
        }
        Ok(())
    }
}
