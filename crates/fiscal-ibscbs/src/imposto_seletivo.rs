//! Cálculo do Imposto Seletivo (IS — LC 214/2025, arts. 409 a 438).
//!
//! Suporta os três regimes de incidência usando exclusivamente aritmética inteira exata:
//! - **Ad-valorem:** `vBCIS * pIS`
//! - **Específico (ad rem):** `qTrib * adRemIS`
//! - **Híbrido:** soma das parcelas ad-valorem e específica.
//!
//! Converte o resultado diretamente para [`IsData`] e [`IsTotData`] do `fiscal-core`.

use fiscal_core::newtypes::{Cents, Rate4};
use fiscal_core::tax_ibs_cbs::IsTotData;
use fiscal_core::tax_is::IsData;

use crate::calculo::{CEM_POR_CENTO, centavos, dividir};
use crate::erro::{Erro, Result};
use crate::monofasia::{DIVISOR_AD_REM, Quantidade4};

/// Entrada de cálculo do Imposto Seletivo de um item.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct ItemImpostoSeletivo {
    /// CST do Imposto Seletivo (`CSTIS`, 3 dígitos).
    pub cst_is: String,
    /// Classificação tributária do Imposto Seletivo (`cClassTribIS`, 6 dígitos).
    pub c_class_trib_is: String,
    /// Base de cálculo ad-valorem (`vBCIS`), em centavos.
    pub base: Option<Cents>,
    /// Alíquota ad-valorem (`pIS`), em `Rate4` (ex.: `Rate4(50_000)` = 5%).
    pub aliquota_ad_valorem: Option<Rate4>,
    /// Unidade de medida tributável (`uTrib`, ex.: `"LT"`).
    pub unidade_tributavel: Option<String>,
    /// Quantidade tributável (`qTrib`), com 4 casas decimais.
    pub quantidade_tributavel: Option<Quantidade4>,
    /// Alíquota específica em reais por unidade (`adRemIS`/`pISEspec`), com 4 casas decimais.
    pub aliquota_especifica: Option<Rate4>,
}

impl ItemImpostoSeletivo {
    /// Cria um item sujeito apenas à alíquota ad-valorem (`vBCIS * pIS`).
    pub fn ad_valorem(
        cst_is: impl Into<String>,
        c_class_trib_is: impl Into<String>,
        base: Cents,
        aliquota_ad_valorem: Rate4,
    ) -> Self {
        Self {
            cst_is: cst_is.into(),
            c_class_trib_is: c_class_trib_is.into(),
            base: Some(base),
            aliquota_ad_valorem: Some(aliquota_ad_valorem),
            unidade_tributavel: None,
            quantidade_tributavel: None,
            aliquota_especifica: None,
        }
    }

    /// Cria um item sujeito apenas à alíquota específica (`qTrib * adRemIS`).
    pub fn especifico(
        cst_is: impl Into<String>,
        c_class_trib_is: impl Into<String>,
        unidade_tributavel: impl Into<String>,
        quantidade_tributavel: Quantidade4,
        aliquota_especifica: Rate4,
    ) -> Self {
        Self {
            cst_is: cst_is.into(),
            c_class_trib_is: c_class_trib_is.into(),
            base: None,
            aliquota_ad_valorem: None,
            unidade_tributavel: Some(unidade_tributavel.into()),
            quantidade_tributavel: Some(quantidade_tributavel),
            aliquota_especifica: Some(aliquota_especifica),
        }
    }

    /// Cria um item com tributação híbrida (ad-valorem + específica).
    #[allow(clippy::too_many_arguments)]
    pub fn hibrido(
        cst_is: impl Into<String>,
        c_class_trib_is: impl Into<String>,
        base: Cents,
        aliquota_ad_valorem: Rate4,
        unidade_tributavel: impl Into<String>,
        quantidade_tributavel: Quantidade4,
        aliquota_especifica: Rate4,
    ) -> Self {
        Self {
            cst_is: cst_is.into(),
            c_class_trib_is: c_class_trib_is.into(),
            base: Some(base),
            aliquota_ad_valorem: Some(aliquota_ad_valorem),
            unidade_tributavel: Some(unidade_tributavel.into()),
            quantidade_tributavel: Some(quantidade_tributavel),
            aliquota_especifica: Some(aliquota_especifica),
        }
    }

    /// Calcula o Imposto Seletivo do item sem ponto flutuante.
    pub fn calcular(&self) -> Result<ImpostoSeletivoCalculado> {
        let v_ad_valorem = match (self.base, self.aliquota_ad_valorem) {
            (Some(base), Some(aliquota)) => {
                if base.0 < 0 {
                    return Err(Erro::BaseNegativa);
                }
                if aliquota.0 < 0 {
                    return Err(Erro::ImpostoSeletivoInvalido(
                        "a alíquota ad-valorem (pIS) não pode ser negativa".into(),
                    ));
                }
                centavos("a base do IS", i128::from(base.0))?;
                centavos(
                    "a parcela ad-valorem do IS",
                    dividir(i128::from(base.0) * i128::from(aliquota.0), CEM_POR_CENTO),
                )?
            }
            (None, None) => Cents(0),
            _ => {
                return Err(Erro::ImpostoSeletivoInvalido(
                    "base (vBCIS) e alíquota ad-valorem (pIS) devem ser informadas juntas".into(),
                ));
            }
        };

        let v_especifico = match (
            self.unidade_tributavel.as_deref(),
            self.quantidade_tributavel,
            self.aliquota_especifica,
        ) {
            (Some(u), Some(qtd), Some(ad_rem)) => {
                if u.trim().is_empty() {
                    return Err(Erro::ImpostoSeletivoInvalido(
                        "uTrib não pode estar vazio no cálculo específico do IS".into(),
                    ));
                }
                if qtd.0 < 0 {
                    return Err(Erro::QuantidadeNegativa);
                }
                if ad_rem.0 < 0 {
                    return Err(Erro::ImpostoSeletivoInvalido(
                        "a alíquota específica do IS não pode ser negativa".into(),
                    ));
                }
                centavos(
                    "a parcela específica do IS",
                    dividir(i128::from(qtd.0) * i128::from(ad_rem.0), DIVISOR_AD_REM),
                )?
            }
            (None, None, None) => Cents(0),
            _ => {
                return Err(Erro::ImpostoSeletivoInvalido(
                    "uTrib, qTrib e alíquota específica devem ser informados juntos".into(),
                ));
            }
        };

        let v_is = centavos(
            "o valor do IS",
            i128::from(v_ad_valorem.0) + i128::from(v_especifico.0),
        )?;

        Ok(ImpostoSeletivoCalculado {
            cst_is: self.cst_is.clone(),
            c_class_trib_is: self.c_class_trib_is.clone(),
            base: self.base,
            aliquota_ad_valorem: self.aliquota_ad_valorem,
            unidade_tributavel: self.unidade_tributavel.clone(),
            quantidade_tributavel: self.quantidade_tributavel,
            aliquota_especifica: self.aliquota_especifica,
            v_ad_valorem,
            v_especifico,
            v_is,
        })
    }
}

/// Resultado do cálculo do Imposto Seletivo de um item.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ImpostoSeletivoCalculado {
    /// CST do IS (`CSTIS`).
    pub cst_is: String,
    /// Classificação tributária do IS (`cClassTribIS`).
    pub c_class_trib_is: String,
    /// Base de cálculo ad-valorem (`vBCIS`), quando aplicável.
    pub base: Option<Cents>,
    /// Alíquota ad-valorem (`pIS`), quando aplicável.
    pub aliquota_ad_valorem: Option<Rate4>,
    /// Unidade de medida tributável (`uTrib`), quando aplicável.
    pub unidade_tributavel: Option<String>,
    /// Quantidade tributável (`qTrib`), quando aplicável.
    pub quantidade_tributavel: Option<Quantidade4>,
    /// Alíquota específica (`adRemIS`/`pISEspec`), quando aplicável.
    pub aliquota_especifica: Option<Rate4>,
    /// Valor da parcela ad-valorem.
    pub v_ad_valorem: Cents,
    /// Valor da parcela específica.
    pub v_especifico: Cents,
    /// Valor total do Imposto Seletivo do item (`vIS`).
    pub v_is: Cents,
}

impl ImpostoSeletivoCalculado {
    /// Converte o resultado para [`IsData`] do `fiscal-core`.
    pub fn to_is_data(&self) -> IsData {
        let mut d = IsData::new(&self.cst_is, &self.c_class_trib_is, self.v_is.to_string());
        if let Some(base) = self.base {
            d = d.v_bc_is(base.to_string());
        }
        if let Some(p_is) = self.aliquota_ad_valorem {
            d = d.p_is(p_is.to_string());
        }
        if let Some(ad_rem) = self.aliquota_especifica {
            d = d.p_is_espec(ad_rem.to_string());
        }
        if let Some(ref u) = self.unidade_tributavel {
            d = d.u_trib(u);
        }
        if let Some(q) = self.quantidade_tributavel {
            d = d.q_trib(q.to_string());
        }
        d
    }
}

/// Totais do Imposto Seletivo do documento (`ISTot`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct TotaisImpostoSeletivo {
    /// Valor total do Imposto Seletivo (`vIS`).
    pub v_is: Cents,
}

impl TotaisImpostoSeletivo {
    /// Converte para [`IsTotData`] do `fiscal-core`.
    pub fn to_is_tot_data(&self) -> IsTotData {
        IsTotData::new(self.v_is.to_string())
    }
}

/// Soma o Imposto Seletivo dos itens do documento.
pub fn totalizar_is(itens: &[ImpostoSeletivoCalculado]) -> Result<TotaisImpostoSeletivo> {
    let soma: i128 = itens.iter().map(|i| i128::from(i.v_is.0)).sum();
    Ok(TotaisImpostoSeletivo {
        v_is: centavos("o total do IS", soma)?,
    })
}
