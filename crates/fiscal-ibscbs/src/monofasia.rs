//! Cálculo da tributação monofásica (`gIBSCBSMono`) do IBS e da CBS.
//!
//! Suporta alíquotas ad rem (em reais por unidade, com 4 casas decimais) sobre
//! quantidades tributáveis (4 casas decimais) usando aritmética inteira exata:
//! - Monofasia padrão (`gMonoPadrao`): `qBCMono * adRemIBS`, `qBCMono * adRemCBS`
//! - Monofasia com retenção (`gMonoReten`)
//! - Monofasia cobrada anteriormente (`gMonoRet`)
//! - Diferimento monofásico (`gMonoDif`): `vMono * pDif`
//! - Totais do item (`vTotIBSMonoItem`, `vTotCBSMonoItem`) e do documento (`gMono`).

use std::fmt;

use fiscal_core::newtypes::{Cents, Rate4};
use fiscal_core::tax_ibs_cbs::{
    GIbsCbsMonoData, GMonoDifData, GMonoPadraoData, GMonoRetData, GMonoRetenData,
};

use crate::calculo::{CEM_POR_CENTO, centavos, dividir};
use crate::erro::{Erro, Result, Tributo};

/// Divisor para multiplicar `Quantidade4` (×10⁴) por `Rate4` (×10⁴) obtendo `Cents` (×10²).
pub(crate) const DIVISOR_AD_REM: i128 = 1_000_000;

/// Quantidade tributável com quatro casas decimais (`Quantidade4(10_000)` = `"1.0000"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Quantidade4(pub i64);

impl From<i64> for Quantidade4 {
    #[inline]
    fn from(v: i64) -> Self {
        Self(v)
    }
}

impl From<Quantidade4> for i64 {
    #[inline]
    fn from(q: Quantidade4) -> Self {
        q.0
    }
}

impl fmt::Display for Quantidade4 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let abs = self.0.unsigned_abs();
        let inteiro = abs / 10_000;
        let fracao = abs % 10_000;
        if self.0 < 0 {
            write!(f, "-{inteiro}.{fracao:04}")
        } else {
            write!(f, "{inteiro}.{fracao:04}")
        }
    }
}

/// Parâmetros ad rem para um subgrupo monofásico (`gMonoPadrao`, `gMonoReten` ou `gMonoRet`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct ParcelaMonofasica {
    /// Quantidade tributada (`qBCMono`, `qBCMonoReten` ou `qBCMonoRet`), com 4 casas decimais.
    pub quantidade: Quantidade4,
    /// Alíquota ad rem do IBS em reais por unidade, com 4 casas decimais (`Rate4`).
    pub ad_rem_ibs: Rate4,
    /// Alíquota ad rem da CBS em reais por unidade, com 4 casas decimais (`Rate4`).
    pub ad_rem_cbs: Rate4,
}

impl ParcelaMonofasica {
    /// Cria uma parcela ad rem monofásica.
    pub fn new(quantidade: Quantidade4, ad_rem_ibs: Rate4, ad_rem_cbs: Rate4) -> Self {
        Self {
            quantidade,
            ad_rem_ibs,
            ad_rem_cbs,
        }
    }

    /// Calcula os valores de IBS e CBS da parcela usando aritmética inteira exata.
    pub fn calcular(&self) -> Result<ParcelaMonofasicaCalculada> {
        if self.quantidade.0 < 0 {
            return Err(Erro::QuantidadeNegativa);
        }
        if self.ad_rem_ibs.0 < 0 {
            return Err(Erro::AliquotaAdRemNegativa(Tributo::IbsUf));
        }
        if self.ad_rem_cbs.0 < 0 {
            return Err(Erro::AliquotaAdRemNegativa(Tributo::Cbs));
        }
        let q = i128::from(self.quantidade.0);
        let v_ibs = centavos(
            "o IBS monofásico",
            dividir(q * i128::from(self.ad_rem_ibs.0), DIVISOR_AD_REM),
        )?;
        let v_cbs = centavos(
            "a CBS monofásica",
            dividir(q * i128::from(self.ad_rem_cbs.0), DIVISOR_AD_REM),
        )?;
        Ok(ParcelaMonofasicaCalculada {
            quantidade: self.quantidade,
            ad_rem_ibs: self.ad_rem_ibs,
            ad_rem_cbs: self.ad_rem_cbs,
            v_ibs,
            v_cbs,
        })
    }
}

/// Percentuais de diferimento monofásico (`gMonoDif`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct DiferimentoMonofasico {
    /// Percentual de diferimento do IBS (`pDifIBS`), entre 0% e 100%.
    pub p_dif_ibs: Rate4,
    /// Percentual de diferimento da CBS (`pDifCBS`), entre 0% e 100%.
    pub p_dif_cbs: Rate4,
}

impl DiferimentoMonofasico {
    /// Cria o diferimento monofásico para IBS e CBS.
    pub fn new(p_dif_ibs: Rate4, p_dif_cbs: Rate4) -> Self {
        Self {
            p_dif_ibs,
            p_dif_cbs,
        }
    }
}

/// Entrada completa de um item com tributação monofásica (`gIBSCBSMono`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct ItemMonofasico {
    /// Monofasia padrão (`gMonoPadrao`).
    pub padrao: Option<ParcelaMonofasica>,
    /// Monofasia sujeita à retenção (`gMonoReten`).
    pub retencao: Option<ParcelaMonofasica>,
    /// Monofasia cobrada anteriormente (`gMonoRet`).
    pub retido_anteriormente: Option<ParcelaMonofasica>,
    /// Diferimento monofásico (`gMonoDif`), aplicado sobre a parcela padrão.
    pub diferimento: Option<DiferimentoMonofasico>,
}

impl ItemMonofasico {
    /// Item com monofasia padrão (`gMonoPadrao`).
    pub fn padrao(quantidade: Quantidade4, ad_rem_ibs: Rate4, ad_rem_cbs: Rate4) -> Self {
        Self {
            padrao: Some(ParcelaMonofasica::new(quantidade, ad_rem_ibs, ad_rem_cbs)),
            ..Default::default()
        }
    }

    /// Calcula todos os subgrupos monofásicos e os totais do item.
    pub fn calcular(&self) -> Result<ItemMonofasicoCalculado> {
        let padrao = self.padrao.map(|p| p.calcular()).transpose()?;
        let retencao = self.retencao.map(|p| p.calcular()).transpose()?;
        let retido_anteriormente = self
            .retido_anteriormente
            .map(|p| p.calcular())
            .transpose()?;

        let diferimento = match self.diferimento {
            Some(dif) => {
                if !(0..=CEM_POR_CENTO).contains(&i128::from(dif.p_dif_ibs.0)) {
                    return Err(Erro::PercentualInvalido {
                        tributo: Tributo::IbsUf,
                        campo: "diferimento monofásico",
                        valor: dif.p_dif_ibs,
                    });
                }
                if !(0..=CEM_POR_CENTO).contains(&i128::from(dif.p_dif_cbs.0)) {
                    return Err(Erro::PercentualInvalido {
                        tributo: Tributo::Cbs,
                        campo: "diferimento monofásico",
                        valor: dif.p_dif_cbs,
                    });
                }
                let base_ibs = padrao.map_or(0, |p| p.v_ibs.0);
                let base_cbs = padrao.map_or(0, |p| p.v_cbs.0);
                let v_ibs_dif = centavos(
                    "o diferimento do IBS monofásico",
                    dividir(
                        i128::from(base_ibs) * i128::from(dif.p_dif_ibs.0),
                        CEM_POR_CENTO,
                    ),
                )?;
                let v_cbs_dif = centavos(
                    "o diferimento da CBS monofásica",
                    dividir(
                        i128::from(base_cbs) * i128::from(dif.p_dif_cbs.0),
                        CEM_POR_CENTO,
                    ),
                )?;
                Some(DiferimentoMonofasicoCalculado {
                    p_dif_ibs: dif.p_dif_ibs,
                    v_ibs_dif,
                    p_dif_cbs: dif.p_dif_cbs,
                    v_cbs_dif,
                })
            }
            None => None,
        };

        let tot_ibs = i128::from(padrao.map_or(0, |p| p.v_ibs.0))
            + i128::from(retencao.map_or(0, |p| p.v_ibs.0))
            - i128::from(diferimento.map_or(0, |d| d.v_ibs_dif.0));
        let tot_cbs = i128::from(padrao.map_or(0, |p| p.v_cbs.0))
            + i128::from(retencao.map_or(0, |p| p.v_cbs.0))
            - i128::from(diferimento.map_or(0, |d| d.v_cbs_dif.0));

        Ok(ItemMonofasicoCalculado {
            padrao,
            retencao,
            retido_anteriormente,
            diferimento,
            v_tot_ibs_mono_item: centavos("vTotIBSMonoItem", tot_ibs)?,
            v_tot_cbs_mono_item: centavos("vTotCBSMonoItem", tot_cbs)?,
        })
    }
}

/// Resultado calculado de uma parcela ad rem monofásica.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ParcelaMonofasicaCalculada {
    /// Quantidade tributada.
    pub quantidade: Quantidade4,
    /// Alíquota ad rem do IBS.
    pub ad_rem_ibs: Rate4,
    /// Alíquota ad rem da CBS.
    pub ad_rem_cbs: Rate4,
    /// Valor do IBS monofásico.
    pub v_ibs: Cents,
    /// Valor da CBS monofásica.
    pub v_cbs: Cents,
}

/// Resultado calculado do diferimento monofásico (`gMonoDif`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct DiferimentoMonofasicoCalculado {
    /// Percentual diferido do IBS.
    pub p_dif_ibs: Rate4,
    /// Valor diferido do IBS monofásico.
    pub v_ibs_dif: Cents,
    /// Percentual diferido da CBS.
    pub p_dif_cbs: Rate4,
    /// Valor diferido da CBS monofásica.
    pub v_cbs_dif: Cents,
}

/// Resultado completo do cálculo monofásico de um item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ItemMonofasicoCalculado {
    /// Subgrupo `gMonoPadrao`.
    pub padrao: Option<ParcelaMonofasicaCalculada>,
    /// Subgrupo `gMonoReten`.
    pub retencao: Option<ParcelaMonofasicaCalculada>,
    /// Subgrupo `gMonoRet`.
    pub retido_anteriormente: Option<ParcelaMonofasicaCalculada>,
    /// Subgrupo `gMonoDif`.
    pub diferimento: Option<DiferimentoMonofasicoCalculado>,
    /// Total de IBS monofásico do item (`vTotIBSMonoItem`).
    pub v_tot_ibs_mono_item: Cents,
    /// Total de CBS monofásica do item (`vTotCBSMonoItem`).
    pub v_tot_cbs_mono_item: Cents,
}

impl ItemMonofasicoCalculado {
    /// Converte o resultado para o grupo `<gIBSCBSMono>` do `fiscal-core`.
    pub fn to_nfe_data(&self) -> GIbsCbsMonoData {
        let mut g = GIbsCbsMonoData::new(
            self.v_tot_ibs_mono_item.to_string(),
            self.v_tot_cbs_mono_item.to_string(),
        );
        if let Some(p) = self.padrao {
            g = g.g_mono_padrao(GMonoPadraoData::new(
                p.quantidade.to_string(),
                p.ad_rem_ibs.to_string(),
                p.ad_rem_cbs.to_string(),
                p.v_ibs.to_string(),
                p.v_cbs.to_string(),
            ));
        }
        if let Some(r) = self.retencao {
            g = g.g_mono_reten(GMonoRetenData::new(
                r.quantidade.to_string(),
                r.ad_rem_ibs.to_string(),
                r.v_ibs.to_string(),
                r.ad_rem_cbs.to_string(),
                r.v_cbs.to_string(),
            ));
        }
        if let Some(r) = self.retido_anteriormente {
            g = g.g_mono_ret(GMonoRetData::new(
                r.quantidade.to_string(),
                r.ad_rem_ibs.to_string(),
                r.v_ibs.to_string(),
                r.ad_rem_cbs.to_string(),
                r.v_cbs.to_string(),
            ));
        }
        if let Some(d) = self.diferimento {
            g = g.g_mono_dif(GMonoDifData::new(
                d.p_dif_ibs.to_string(),
                d.v_ibs_dif.to_string(),
                d.p_dif_cbs.to_string(),
                d.v_cbs_dif.to_string(),
            ));
        }
        g
    }
}

/// Totais de tributação monofásica do documento (`IBSCBSTot/gMono`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct TotaisMonofasia {
    /// Total de IBS monofásico (`vIBSMono`).
    pub v_ibs_mono: Cents,
    /// Total de CBS monofásica (`vCBSMono`).
    pub v_cbs_mono: Cents,
    /// Total de IBS monofásico sujeito à retenção (`vIBSMonoReten`).
    pub v_ibs_mono_reten: Cents,
    /// Total de CBS monofásica sujeita à retenção (`vCBSMonoReten`).
    pub v_cbs_mono_reten: Cents,
    /// Total de IBS monofásico retido anteriormente (`vIBSMonoRet`).
    pub v_ibs_mono_ret: Cents,
    /// Total de CBS monofásica retida anteriormente (`vCBSMonoRet`).
    pub v_cbs_mono_ret: Cents,
}

/// Totaliza os itens monofásicos do documento para compor `IBSCBSTot/gMono`.
pub fn totalizar_monofasia(itens: &[ItemMonofasicoCalculado]) -> Result<TotaisMonofasia> {
    let somar = |nome, extrair: fn(&ItemMonofasicoCalculado) -> Cents| {
        centavos(nome, itens.iter().map(|i| i128::from(extrair(i).0)).sum())
    };
    Ok(TotaisMonofasia {
        v_ibs_mono: somar("vIBSMono", |i| i.padrao.map_or(Cents(0), |p| p.v_ibs))?,
        v_cbs_mono: somar("vCBSMono", |i| i.padrao.map_or(Cents(0), |p| p.v_cbs))?,
        v_ibs_mono_reten: somar("vIBSMonoReten", |i| {
            i.retencao.map_or(Cents(0), |p| p.v_ibs)
        })?,
        v_cbs_mono_reten: somar("vCBSMonoReten", |i| {
            i.retencao.map_or(Cents(0), |p| p.v_cbs)
        })?,
        v_ibs_mono_ret: somar("vIBSMonoRet", |i| {
            i.retido_anteriormente.map_or(Cents(0), |p| p.v_ibs)
        })?,
        v_cbs_mono_ret: somar("vCBSMonoRet", |i| {
            i.retido_anteriormente.map_or(Cents(0), |p| p.v_cbs)
        })?,
    })
}
