//! Aritmética do IBS e da CBS.
//!
//! As fórmulas são as da NT 2025.002-RTC v1.62 para NF-e e NFC-e:
//!
//! | Resultado | Fórmula | Regras |
//! |---|---|---|
//! | Alíquota efetiva | alíquota × (1 − redução) × (1 − redutor) | UB28-10, UB47-10, UB66-10 |
//! | Diferimento | base × alíquota × % diferido | UB23-10, UB42-10, UB61-10 |
//! | Valor | (base − redução BC) × alíquota − diferimento − devolução | UB35-10, UB54-10, UB67-10 |
//! | IBS do item | vIBSUF + vIBSMun − vCredPres (quando deduz do tributo) | UB54a-10 |
//! | Tributação regular | base × alíquota efetiva regular | UB72-10, UB72b-10, UB72d-10 |
//!
//! Havendo redução ou redutor, a alíquota do diferimento e do valor é a efetiva.
//! Na redução de base (`gRedBC`), o diferimento usa a base cheia enquanto o valor do
//! tributo desconta a redução de base.
//!
//! **Arredondamento pendente de confirmação oficial.** A NT manda arredondar a
//! alíquota efetiva na quarta casa, mas não diz o que fazer com a metade exata.
//! Aqui ela sobe, tanto na alíquota quanto nos centavos.

use fiscal_core::FiscalDate;
use fiscal_core::newtypes::{Cents, Rate4};

use crate::classificacao::{
    CompraGovernamental, EnteGovernamental, Grupo, PercentualCredPres, Regra, classificar,
    credito_presumido,
};
use crate::erro::{Erro, Result, Tributo};
use crate::monofasia::{ItemMonofasicoCalculado, TotaisMonofasia, totalizar_monofasia};
use crate::vigencia::{Aliquotas, vigencia_em};

/// 100% com quatro casas.
pub(crate) const CEM_POR_CENTO: i128 = 1_000_000;

/// Maior valor dos leiautes: 15 dígitos inteiros e 2 decimais, em centavos.
const VALOR_MAXIMO: i128 = 99_999_999_999_999_999;

/// Percentuais e ajustes aplicados a um tributo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Parametros {
    /// Alíquota nominal.
    pub aliquota: Rate4,
    /// Redução da alíquota, como 60% em `Rate4(600_000)`.
    ///
    /// É uma só: as reduções não se acumulam, salvo previsão legal, e vale a
    /// maior (LC 214/2025, art. 7º-A).
    pub reducao: Option<Rate4>,
    /// Redutor de compras governamentais. Veja
    /// [`redutor_cbs`](crate::vigencia::redutor_cbs).
    pub redutor: Option<Rate4>,
    /// Parte do tributo que fica diferida.
    pub diferimento: Option<Rate4>,
    /// Valor de devolução de tributo (`gDevTrib/vDevTrib`), descontado do valor devido.
    pub devolucao: Option<Cents>,
    /// Percentual opcional de devolução de tributo (`gDevTrib/pDevTrib`).
    pub percentual_devolucao: Option<Rate4>,
}

impl Parametros {
    /// Só a alíquota nominal, sem redução, redutor, diferimento nem devolução.
    pub fn new(aliquota: Rate4) -> Self {
        Self {
            aliquota,
            reducao: None,
            redutor: None,
            diferimento: None,
            devolucao: None,
            percentual_devolucao: None,
        }
    }

    /// Alíquota depois da redução e do redutor, com quatro casas. Sem nenhum
    /// dos dois, é a nominal.
    pub fn aliquota_efetiva(&self, tributo: Tributo) -> Result<Rate4> {
        let aliquota = percentual(tributo, "alíquota", self.aliquota)?;
        let reducao = percentual(tributo, "redução", self.reducao.unwrap_or_default())?;
        let redutor = percentual(tributo, "redutor", self.redutor.unwrap_or_default())?;
        let efetiva = dividir(
            aliquota * (CEM_POR_CENTO - reducao) * (CEM_POR_CENTO - redutor),
            CEM_POR_CENTO * CEM_POR_CENTO,
        );
        // Nunca passa da alíquota nominal, que é um i64.
        Ok(Rate4(efetiva as i64))
    }

    pub(crate) fn calcular(&self, tributo: Tributo, base: Cents) -> Result<TributoCalculado> {
        self.calcular_com_reducao_base(tributo, base, Cents(0))
    }

    pub(crate) fn calcular_com_reducao_base(
        &self,
        tributo: Tributo,
        base: Cents,
        reducao_base: Cents,
    ) -> Result<TributoCalculado> {
        let efetiva = self.aliquota_efetiva(tributo)?;
        let diferimento = percentual(tributo, "diferimento", self.diferimento.unwrap_or_default())?;
        if let Some(p_dev) = self.percentual_devolucao {
            percentual(tributo, "devolução", p_dev)?;
        }
        let v_dev = self.devolucao.unwrap_or(Cents(0));
        if v_dev.0 < 0 {
            return Err(Erro::DevolucaoInvalida(format!(
                "vDevTrib de {tributo} não pode ser negativo"
            )));
        }
        centavos("a devolução", i128::from(v_dev.0))?;

        // Diferimento usa a base cheia (NT 2025.002 v1.62).
        let bruto_cheio = i128::from(base.0) * i128::from(efetiva.0);
        let v_dif = dividir(bruto_cheio * diferimento, CEM_POR_CENTO * CEM_POR_CENTO);

        // Valor final desconta a redução de base (`gRedBC`), o diferimento e a devolução.
        let base_efetiva = i128::from(base.0) - i128::from(reducao_base.0);
        let bruto_efetivo = base_efetiva * i128::from(efetiva.0);
        let devido_antes_dev = dividir(bruto_efetivo, CEM_POR_CENTO) - v_dif;
        let valor = devido_antes_dev - i128::from(v_dev.0);
        if valor < 0 {
            return Err(Erro::DevolucaoInvalida(format!(
                "vDevTrib de {tributo} ({v_dev}) supera o valor devido ({})",
                Cents(devido_antes_dev as i64)
            )));
        }

        Ok(TributoCalculado {
            aliquota: self.aliquota,
            reducao: self.reducao,
            aliquota_efetiva: (self.reducao.is_some() || self.redutor.is_some()).then_some(efetiva),
            diferimento: self.diferimento,
            v_dif: centavos("o diferimento", v_dif)?,
            v_dev_trib: v_dev,
            percentual_devolucao: self.percentual_devolucao,
            valor: centavos("o tributo", valor)?,
        })
    }
}

/// Parâmetros de crédito presumido por operação (`gCredPresOper`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct ParametrosCredPres {
    /// Código de crédito presumido (`cCredPres`, 2 dígitos).
    pub c_cred_pres: String,
    /// Base de cálculo do crédito presumido (`vBCCredPres`). Se `None`, usa `item.base`.
    pub base: Option<Cents>,
    /// Percentual de crédito presumido do IBS. Se `None`, tenta usar o percentual fixo da tabela.
    pub percentual_ibs: Option<Rate4>,
    /// Percentual de crédito presumido da CBS. Se `None`, tenta usar o percentual fixo da tabela.
    pub percentual_cbs: Option<Rate4>,
    /// Se `true`, o crédito de IBS fica em condição suspensiva (`vCredPresCondSus`).
    pub condicao_suspensiva_ibs: bool,
    /// Se `true`, o crédito de CBS fica em condição suspensiva (`vCredPresCondSus`).
    pub condicao_suspensiva_cbs: bool,
    /// Declaração de pagamento ao fornecedor (`xDecPag`), quando exigida.
    pub declaracao_pagamento: Option<String>,
}

impl ParametrosCredPres {
    /// Cria parâmetros básicos de crédito presumido com o código `cCredPres`.
    pub fn new(c_cred_pres: impl Into<String>) -> Self {
        Self {
            c_cred_pres: c_cred_pres.into(),
            base: None,
            percentual_ibs: None,
            percentual_cbs: None,
            condicao_suspensiva_ibs: false,
            condicao_suspensiva_cbs: false,
            declaracao_pagamento: None,
        }
    }

    /// Calcula o crédito presumido sobre a base informada (ou `base_item`).
    pub fn calcular(&self, base_item: Cents) -> Result<CredPresCalculado> {
        let linha = credito_presumido(&self.c_cred_pres)?;
        let base = self.base.unwrap_or(base_item);
        if base.0 < 0 {
            return Err(Erro::BaseNegativa);
        }
        centavos("vBCCredPres", i128::from(base.0))?;

        let p_ibs = self
            .percentual_ibs
            .or_else(|| match linha.percentual_ibs_tipado() {
                Some(PercentualCredPres::Fixo(r)) => Some(r),
                _ => None,
            });
        let p_cbs = self
            .percentual_cbs
            .or_else(|| match linha.percentual_cbs_tipado() {
                Some(PercentualCredPres::Fixo(r)) => Some(r),
                _ => None,
            });

        let ibs = if linha.grupo_ibs {
            if let Some(p) = p_ibs {
                let taxa = percentual(Tributo::IbsUf, "pCredPres", p)?;
                let valor = centavos(
                    "vCredPres de IBS",
                    dividir(i128::from(base.0) * taxa, CEM_POR_CENTO),
                )?;
                Some(ParcelaCredPres {
                    percentual: p,
                    v_cred_pres: if self.condicao_suspensiva_ibs {
                        Cents(0)
                    } else {
                        valor
                    },
                    v_cred_pres_cond_sus: if self.condicao_suspensiva_ibs {
                        valor
                    } else {
                        Cents(0)
                    },
                })
            } else {
                None
            }
        } else if self.percentual_ibs.is_some() {
            return Err(Erro::CreditoPresumidoInvalido(format!(
                "o cCredPres {} não possui grupo de IBS",
                self.c_cred_pres
            )));
        } else {
            None
        };

        let cbs = if linha.grupo_cbs {
            if let Some(p) = p_cbs {
                let taxa = percentual(Tributo::Cbs, "pCredPres", p)?;
                let valor = centavos(
                    "vCredPres de CBS",
                    dividir(i128::from(base.0) * taxa, CEM_POR_CENTO),
                )?;
                Some(ParcelaCredPres {
                    percentual: p,
                    v_cred_pres: if self.condicao_suspensiva_cbs {
                        Cents(0)
                    } else {
                        valor
                    },
                    v_cred_pres_cond_sus: if self.condicao_suspensiva_cbs {
                        valor
                    } else {
                        Cents(0)
                    },
                })
            } else {
                None
            }
        } else if self.percentual_cbs.is_some() {
            return Err(Erro::CreditoPresumidoInvalido(format!(
                "o cCredPres {} não possui grupo de CBS",
                self.c_cred_pres
            )));
        } else {
            None
        };

        if ibs.is_none() && cbs.is_none() {
            return Err(Erro::CreditoPresumidoInvalido(format!(
                "informe o percentual de crédito presumido para o cCredPres {}",
                self.c_cred_pres
            )));
        }

        Ok(CredPresCalculado {
            c_cred_pres: self.c_cred_pres.clone(),
            base,
            deduz_do_tributo: linha.deduz_do_tributo,
            ibs,
            cbs,
            declaracao_pagamento: self.declaracao_pagamento.clone(),
        })
    }
}

/// Parcela de crédito presumido calculada para IBS ou CBS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ParcelaCredPres {
    /// Percentual aplicado (`pCredPres`).
    pub percentual: Rate4,
    /// Valor apropriável (`vCredPres`).
    pub v_cred_pres: Cents,
    /// Valor em condição suspensiva (`vCredPresCondSus`).
    pub v_cred_pres_cond_sus: Cents,
}

/// Resultado do cálculo de `gCredPresOper`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CredPresCalculado {
    /// Código `cCredPres`.
    pub c_cred_pres: String,
    /// Base de cálculo (`vBCCredPres`).
    pub base: Cents,
    /// Se desconta de `vIBS` (regra UB54a-10).
    pub deduz_do_tributo: bool,
    /// Crédito presumido do IBS (`gIBSCredPres`).
    pub ibs: Option<ParcelaCredPres>,
    /// Crédito presumido da CBS (`gCBSCredPres`).
    pub cbs: Option<ParcelaCredPres>,
    /// Declaração de pagamento (`xDecPag`), quando informada.
    pub declaracao_pagamento: Option<String>,
}

/// Parâmetros de tributação regular (`gTribRegular`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct ParametrosTribRegular {
    /// CST da tributação regular (`CSTReg`).
    pub cst_reg: String,
    /// Classificação tributária regular (`cClassTribReg`).
    pub c_class_trib_reg: String,
    /// Alíquota efetiva regular do IBS da UF (`pAliqEfetRegIBSUF`).
    pub p_aliq_efet_reg_ibs_uf: Rate4,
    /// Alíquota efetiva regular do IBS do município (`pAliqEfetRegIBSMun`).
    pub p_aliq_efet_reg_ibs_mun: Rate4,
    /// Alíquota efetiva regular da CBS (`pAliqEfetRegCBS`).
    pub p_aliq_efet_reg_cbs: Rate4,
}

impl ParametrosTribRegular {
    /// Cria parâmetros explícitos de tributação regular.
    pub fn new(
        cst_reg: impl Into<String>,
        c_class_trib_reg: impl Into<String>,
        p_aliq_efet_reg_ibs_uf: Rate4,
        p_aliq_efet_reg_ibs_mun: Rate4,
        p_aliq_efet_reg_cbs: Rate4,
    ) -> Self {
        Self {
            cst_reg: cst_reg.into(),
            c_class_trib_reg: c_class_trib_reg.into(),
            p_aliq_efet_reg_ibs_uf,
            p_aliq_efet_reg_ibs_mun,
            p_aliq_efet_reg_cbs,
        }
    }

    /// Calcula as alíquotas efetivas regulares a partir de `(CSTReg, cClassTribReg)` e da data.
    pub fn de_classificacao(
        cst_reg: &str,
        c_class_trib_reg: &str,
        data: FiscalDate,
    ) -> Result<Self> {
        let classe = classificar(cst_reg, c_class_trib_reg, data)?;
        let aliq = Aliquotas::vigentes(data)?;
        let exige_red = classe.regra(Grupo::Reducao) == Regra::Exige;

        let mut p_uf = Parametros::new(aliq.ibs_uf);
        let mut p_mun = Parametros::new(aliq.ibs_mun);
        let mut p_cbs = Parametros::new(aliq.cbs);
        if exige_red {
            p_uf.reducao = Some(classe.reducao_ibs);
            p_mun.reducao = Some(classe.reducao_ibs);
            p_cbs.reducao = Some(classe.reducao_cbs);
        }

        Ok(Self {
            cst_reg: cst_reg.to_owned(),
            c_class_trib_reg: c_class_trib_reg.to_owned(),
            p_aliq_efet_reg_ibs_uf: p_uf.aliquota_efetiva(Tributo::IbsUf)?,
            p_aliq_efet_reg_ibs_mun: p_mun.aliquota_efetiva(Tributo::IbsMun)?,
            p_aliq_efet_reg_cbs: p_cbs.aliquota_efetiva(Tributo::Cbs)?,
        })
    }

    /// Calcula os valores de `gTribRegular` sobre `base`.
    pub fn calcular(&self, base: Cents) -> Result<TribRegularCalculado> {
        if base.0 < 0 {
            return Err(Erro::BaseNegativa);
        }
        let p_uf = percentual(
            Tributo::IbsUf,
            "pAliqEfetRegIBSUF",
            self.p_aliq_efet_reg_ibs_uf,
        )?;
        let p_mun = percentual(
            Tributo::IbsMun,
            "pAliqEfetRegIBSMun",
            self.p_aliq_efet_reg_ibs_mun,
        )?;
        let p_cbs = percentual(Tributo::Cbs, "pAliqEfetRegCBS", self.p_aliq_efet_reg_cbs)?;
        let b = i128::from(base.0);

        Ok(TribRegularCalculado {
            cst_reg: self.cst_reg.clone(),
            c_class_trib_reg: self.c_class_trib_reg.clone(),
            p_aliq_efet_reg_ibs_uf: self.p_aliq_efet_reg_ibs_uf,
            v_trib_reg_ibs_uf: centavos("vTribRegIBSUF", dividir(b * p_uf, CEM_POR_CENTO))?,
            p_aliq_efet_reg_ibs_mun: self.p_aliq_efet_reg_ibs_mun,
            v_trib_reg_ibs_mun: centavos("vTribRegIBSMun", dividir(b * p_mun, CEM_POR_CENTO))?,
            p_aliq_efet_reg_cbs: self.p_aliq_efet_reg_cbs,
            v_trib_reg_cbs: centavos("vTribRegCBS", dividir(b * p_cbs, CEM_POR_CENTO))?,
        })
    }
}

/// Resultado do cálculo de `gTribRegular`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct TribRegularCalculado {
    /// CST regular (`CSTReg`).
    pub cst_reg: String,
    /// Classificação regular (`cClassTribReg`).
    pub c_class_trib_reg: String,
    /// Alíquota efetiva IBS UF (`pAliqEfetRegIBSUF`).
    pub p_aliq_efet_reg_ibs_uf: Rate4,
    /// Valor IBS UF (`vTribRegIBSUF`).
    pub v_trib_reg_ibs_uf: Cents,
    /// Alíquota efetiva IBS Município (`pAliqEfetRegIBSMun`).
    pub p_aliq_efet_reg_ibs_mun: Rate4,
    /// Valor IBS Município (`vTribRegIBSMun`).
    pub v_trib_reg_ibs_mun: Cents,
    /// Alíquota efetiva CBS (`pAliqEfetRegCBS`).
    pub p_aliq_efet_reg_cbs: Rate4,
    /// Valor CBS (`vTribRegCBS`).
    pub v_trib_reg_cbs: Cents,
}

/// Resultado do cálculo de `gTribCompraGov` (composição por ente federativo).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct TribCompraGovCalculado {
    /// Alíquota do IBS UF (`pAliqIBSUF`).
    pub p_aliq_ibs_uf: Rate4,
    /// Valor do IBS UF (`vTribIBSUF`).
    pub v_trib_ibs_uf: Cents,
    /// Alíquota do IBS Município (`pAliqIBSMun`).
    pub p_aliq_ibs_mun: Rate4,
    /// Valor do IBS Município (`vTribIBSMun`).
    pub v_trib_ibs_mun: Cents,
    /// Alíquota da CBS (`pAliqCBS`).
    pub p_aliq_cbs: Rate4,
    /// Valor da CBS (`vTribCBS`).
    pub v_trib_cbs: Cents,
}

/// Calcula a alocação de alíquotas e a composição `gTribCompraGov` conforme o ente
/// federativo (`tpEnteGov` 1..4 — regras UB18-20, UB37-20, UB56-20 e UB82a).
pub(crate) fn aplicar_compra_governamental(
    item: &mut Item,
    data: FiscalDate,
    aliquotas_originais: Aliquotas,
    compra: CompraGovernamental,
) -> Result<TribCompraGovCalculado> {
    let vig = vigencia_em(data)?;
    let ibs_total = Rate4(aliquotas_originais.ibs_uf.0 + aliquotas_originais.ibs_mun.0);

    // A partir de 2027, realoca alíquotas nominais para o ente adquirente.
    if data.year() >= 2027 {
        match compra.ente {
            EnteGovernamental::Uniao => {
                item.ibs_uf.aliquota = Rate4(0);
                item.ibs_mun.aliquota = Rate4(0);
                item.cbs.aliquota = if vig.cobranca {
                    Rate4(ibs_total.0 + aliquotas_originais.cbs.0)
                } else {
                    aliquotas_originais.cbs
                };
            }
            EnteGovernamental::Estado | EnteGovernamental::DistritoFederal => {
                item.ibs_uf.aliquota = ibs_total;
                item.ibs_mun.aliquota = Rate4(0);
                item.cbs.aliquota = aliquotas_originais.cbs;
            }
            EnteGovernamental::Municipio => {
                item.ibs_uf.aliquota = Rate4(0);
                item.ibs_mun.aliquota = ibs_total;
                item.cbs.aliquota = aliquotas_originais.cbs;
            }
        }
    }

    // Aplica o redutor nos três tributos (gera `gRed` com `pRedAliq=0` se sem redução própria).
    item.ibs_uf.redutor = Some(compra.redutor_de(Tributo::IbsUf));
    item.ibs_mun.redutor = Some(compra.redutor_de(Tributo::IbsMun));
    item.cbs.redutor = Some(compra.redutor_de(Tributo::Cbs));

    // Calcula a composição demonstrativa de `gTribCompraGov` sobre as alíquotas originais
    // com a mesma redução/redutor do item, garantindo consistência com UB82a-20.
    let mut comp_uf = item.ibs_uf;
    comp_uf.aliquota = aliquotas_originais.ibs_uf;
    let mut comp_mun = item.ibs_mun;
    comp_mun.aliquota = aliquotas_originais.ibs_mun;
    let mut comp_cbs = item.cbs;
    comp_cbs.aliquota = aliquotas_originais.cbs;

    let red_ibs = item.reducao_base_ibs.unwrap_or(Cents(0));
    let red_cbs = item.reducao_base_cbs.unwrap_or(Cents(0));
    let calc_uf = comp_uf.calcular_com_reducao_base(Tributo::IbsUf, item.base, red_ibs)?;
    let calc_mun = comp_mun.calcular_com_reducao_base(Tributo::IbsMun, item.base, red_ibs)?;
    let calc_cbs = comp_cbs.calcular_com_reducao_base(Tributo::Cbs, item.base, red_cbs)?;

    Ok(TribCompraGovCalculado {
        p_aliq_ibs_uf: aliquotas_originais.ibs_uf,
        v_trib_ibs_uf: calc_uf.valor,
        p_aliq_ibs_mun: aliquotas_originais.ibs_mun,
        v_trib_ibs_mun: calc_mun.valor,
        p_aliq_cbs: aliquotas_originais.cbs,
        v_trib_cbs: calc_cbs.valor,
    })
}

/// Um item do documento, com a base de cálculo já apurada.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Item {
    /// Base de cálculo do IBS e da CBS.
    pub base: Cents,
    /// Redução da base de cálculo do IBS (`gRedBC/vRedBCIBS`), opcional.
    pub reducao_base_ibs: Option<Cents>,
    /// Redução da base de cálculo da CBS (`gRedBC/vRedBCCBS`), opcional.
    pub reducao_base_cbs: Option<Cents>,
    /// IBS da unidade federada.
    pub ibs_uf: Parametros,
    /// IBS do município.
    pub ibs_mun: Parametros,
    /// CBS.
    pub cbs: Parametros,
    /// Crédito presumido por operação (`gCredPresOper`), opcional.
    pub credito_presumido: Option<ParametrosCredPres>,
    /// Tributação regular (`gTribRegular`), opcional.
    pub tributacao_regular: Option<ParametrosTribRegular>,
}

impl Item {
    /// Item tributado só pelas alíquotas nominais. Os demais percentuais são
    /// preenchidos nos campos.
    ///
    /// ```
    /// use fiscal_core::{FiscalDate, newtypes::{Cents, Rate4}};
    /// use fiscal_ibscbs::{Aliquotas, Item};
    ///
    /// let data = FiscalDate::new(2027, 3, 1).unwrap();
    /// let mut item = Item::new(Cents(100_000), Aliquotas::vigentes(data)?);
    /// item.cbs.reducao = Some(Rate4(600_000)); // 60%
    ///
    /// let r = item.calcular()?;
    /// assert_eq!(r.cbs.aliquota_efetiva, Some(Rate4(41_600))); // 4,16%
    /// assert_eq!(r.cbs.valor, Cents(4_160)); // R$ 41,60
    /// # Ok::<(), fiscal_ibscbs::Erro>(())
    /// ```
    pub fn new(base: Cents, aliquotas: Aliquotas) -> Self {
        Self {
            base,
            reducao_base_ibs: None,
            reducao_base_cbs: None,
            ibs_uf: Parametros::new(aliquotas.ibs_uf),
            ibs_mun: Parametros::new(aliquotas.ibs_mun),
            cbs: Parametros::new(aliquotas.cbs),
            credito_presumido: None,
            tributacao_regular: None,
        }
    }

    /// Calcula os tributos e grupos especiais do item.
    pub fn calcular(&self) -> Result<ItemCalculado> {
        if self.base.0 < 0 {
            return Err(Erro::BaseNegativa);
        }
        centavos("a base de cálculo", self.base.0.into())?;

        let red_ibs = validar_reducao_base(
            Tributo::IbsUf,
            "vRedBCIBS",
            self.base,
            self.reducao_base_ibs,
        )?;
        let red_cbs =
            validar_reducao_base(Tributo::Cbs, "vRedBCCBS", self.base, self.reducao_base_cbs)?;

        let ibs_uf = self
            .ibs_uf
            .calcular_com_reducao_base(Tributo::IbsUf, self.base, red_ibs)?;
        let ibs_mun =
            self.ibs_mun
                .calcular_com_reducao_base(Tributo::IbsMun, self.base, red_ibs)?;
        let cbs = self
            .cbs
            .calcular_com_reducao_base(Tributo::Cbs, self.base, red_cbs)?;

        let cred_pres = self
            .credito_presumido
            .as_ref()
            .map(|c| c.calcular(self.base))
            .transpose()?;
        let trib_reg = self
            .tributacao_regular
            .as_ref()
            .map(|t| t.calcular(self.base))
            .transpose()?;

        let desconto_cred_ibs = cred_pres
            .as_ref()
            .filter(|c| c.deduz_do_tributo)
            .and_then(|c| c.ibs)
            .map_or(0, |p| p.v_cred_pres.0);
        let v_ibs_bruto = i128::from(ibs_uf.valor.0) + i128::from(ibs_mun.valor.0);
        let v_ibs = centavos("o IBS", v_ibs_bruto - i128::from(desconto_cred_ibs))?;

        Ok(ItemCalculado {
            base: self.base,
            reducao_base_ibs: self.reducao_base_ibs,
            reducao_base_cbs: self.reducao_base_cbs,
            ibs_uf,
            ibs_mun,
            v_ibs,
            cbs,
            credito_presumido: cred_pres,
            tributacao_regular: trib_reg,
            compra_gov: None,
        })
    }
}

fn validar_reducao_base(
    tributo: Tributo,
    campo: &'static str,
    base: Cents,
    reducao: Option<Cents>,
) -> Result<Cents> {
    let Some(r) = reducao else {
        return Ok(Cents(0));
    };
    if r.0 < 0 || r.0 > base.0 {
        return Err(Erro::ReducaoBaseInvalida { tributo, campo });
    }
    Ok(r)
}

/// Resultado de um tributo em um item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct TributoCalculado {
    /// Alíquota nominal usada.
    pub aliquota: Rate4,
    /// Redução pedida.
    pub reducao: Option<Rate4>,
    /// Alíquota efetiva, quando houve redução ou redutor.
    pub aliquota_efetiva: Option<Rate4>,
    /// Percentual de diferimento pedido.
    pub diferimento: Option<Rate4>,
    /// Valor diferido.
    pub v_dif: Cents,
    /// Valor de devolução de tributo (`gDevTrib/vDevTrib`).
    pub v_dev_trib: Cents,
    /// Percentual opcional de devolução (`gDevTrib/pDevTrib`).
    pub percentual_devolucao: Option<Rate4>,
    /// Valor do tributo, já sem o diferimento e a devolução.
    pub valor: Cents,
}

/// Resultado de um item.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ItemCalculado {
    /// Base de cálculo.
    pub base: Cents,
    /// Redução da base do IBS (`gRedBC/vRedBCIBS`), quando aplicada.
    pub reducao_base_ibs: Option<Cents>,
    /// Redução da base da CBS (`gRedBC/vRedBCCBS`), quando aplicada.
    pub reducao_base_cbs: Option<Cents>,
    /// IBS da unidade federada.
    pub ibs_uf: TributoCalculado,
    /// IBS do município.
    pub ibs_mun: TributoCalculado,
    /// Soma do IBS da unidade federada e do município (descontando crédito dedutível).
    pub v_ibs: Cents,
    /// CBS.
    pub cbs: TributoCalculado,
    /// Crédito presumido calculado (`gCredPresOper`), quando presente.
    pub credito_presumido: Option<CredPresCalculado>,
    /// Tributação regular calculada (`gTribRegular`), quando presente.
    pub tributacao_regular: Option<TribRegularCalculado>,
    /// Composição de compra governamental (`gTribCompraGov`), quando presente.
    pub compra_gov: Option<TribCompraGovCalculado>,
}

/// Totais do documento. Cada um é a soma dos itens já arredondados, como pedem
/// as regras W38-10 a W56a-10 da NT 2025.002 v1.62.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Totais {
    /// Base de cálculo.
    pub base: Cents,
    /// Diferimento do IBS da unidade federada.
    pub v_dif_ibs_uf: Cents,
    /// Devolução do IBS da unidade federada.
    pub v_dev_trib_ibs_uf: Cents,
    /// IBS da unidade federada.
    pub v_ibs_uf: Cents,
    /// Diferimento do IBS do município.
    pub v_dif_ibs_mun: Cents,
    /// Devolução do IBS do município.
    pub v_dev_trib_ibs_mun: Cents,
    /// IBS do município.
    pub v_ibs_mun: Cents,
    /// IBS.
    pub v_ibs: Cents,
    /// Crédito presumido apropriável de IBS (`gIBS/vCredPres`).
    pub v_cred_pres_ibs: Cents,
    /// Crédito presumido em condição suspensiva de IBS (`gIBS/vCredPresCondSus`).
    pub v_cred_pres_cond_sus_ibs: Cents,
    /// Diferimento da CBS.
    pub v_dif_cbs: Cents,
    /// Devolução da CBS (`gCBS/vDevTrib`).
    pub v_dev_trib_cbs: Cents,
    /// CBS.
    pub v_cbs: Cents,
    /// Crédito presumido apropriável de CBS (`gCBS/vCredPres`).
    pub v_cred_pres_cbs: Cents,
    /// Crédito presumido em condição suspensiva de CBS (`gCBS/vCredPresCondSus`).
    pub v_cred_pres_cond_sus_cbs: Cents,
    /// Totais monofásicos (`gMono`), quando houver itens monofásicos no documento.
    pub monofasia: Option<TotaisMonofasia>,
}

/// Soma os itens ad-valorem do documento.
pub fn totalizar(itens: &[ItemCalculado]) -> Result<Totais> {
    totalizar_com_monofasia(itens, &[])
}

/// Soma os itens ad-valorem e monofásicos do documento.
pub fn totalizar_com_monofasia(
    itens: &[ItemCalculado],
    monofasicos: &[ItemMonofasicoCalculado],
) -> Result<Totais> {
    let total = |nome, campo: fn(&ItemCalculado) -> Cents| somar(nome, itens.iter().map(campo));
    let monofasia = if monofasicos.is_empty() {
        None
    } else {
        Some(totalizar_monofasia(monofasicos)?)
    };
    Ok(Totais {
        base: total("o total da base", |i| i.base)?,
        v_dif_ibs_uf: total("o total diferido do IBS da UF", |i| i.ibs_uf.v_dif)?,
        v_dev_trib_ibs_uf: total("o total devolvido do IBS da UF", |i| i.ibs_uf.v_dev_trib)?,
        v_ibs_uf: total("o total do IBS da UF", |i| i.ibs_uf.valor)?,
        v_dif_ibs_mun: total("o total diferido do IBS do município", |i| i.ibs_mun.v_dif)?,
        v_dev_trib_ibs_mun: total("o total devolvido do IBS do município", |i| {
            i.ibs_mun.v_dev_trib
        })?,
        v_ibs_mun: total("o total do IBS do município", |i| i.ibs_mun.valor)?,
        v_ibs: total("o total do IBS", |i| i.v_ibs)?,
        v_cred_pres_ibs: total("o total de crédito presumido do IBS", |i| {
            i.credito_presumido
                .as_ref()
                .and_then(|c| c.ibs)
                .map_or(Cents(0), |p| p.v_cred_pres)
        })?,
        v_cred_pres_cond_sus_ibs: total("o total de crédito presumido suspensivo do IBS", |i| {
            i.credito_presumido
                .as_ref()
                .and_then(|c| c.ibs)
                .map_or(Cents(0), |p| p.v_cred_pres_cond_sus)
        })?,
        v_dif_cbs: total("o total diferido da CBS", |i| i.cbs.v_dif)?,
        v_dev_trib_cbs: total("o total devolvido da CBS", |i| i.cbs.v_dev_trib)?,
        v_cbs: total("o total da CBS", |i| i.cbs.valor)?,
        v_cred_pres_cbs: total("o total de crédito presumido da CBS", |i| {
            i.credito_presumido
                .as_ref()
                .and_then(|c| c.cbs)
                .map_or(Cents(0), |p| p.v_cred_pres)
        })?,
        v_cred_pres_cond_sus_cbs: total("o total de crédito presumido suspensivo da CBS", |i| {
            i.credito_presumido
                .as_ref()
                .and_then(|c| c.cbs)
                .map_or(Cents(0), |p| p.v_cred_pres_cond_sus)
        })?,
        monofasia,
    })
}

/// Divide valores não negativos; a metade exata sobe. Todo arredondamento do
/// crate passa por aqui.
pub(crate) fn dividir(numerador: i128, divisor: i128) -> i128 {
    (numerador + divisor / 2) / divisor
}

pub(crate) fn percentual(tributo: Tributo, campo: &'static str, valor: Rate4) -> Result<i128> {
    let v = i128::from(valor.0);
    if (0..=CEM_POR_CENTO).contains(&v) {
        Ok(v)
    } else {
        Err(Erro::PercentualInvalido {
            tributo,
            campo,
            valor,
        })
    }
}

pub(crate) fn centavos(nome: &'static str, valor: i128) -> Result<Cents> {
    if valor > VALOR_MAXIMO {
        return Err(Erro::ValorExcedido(nome));
    }
    Ok(Cents(valor as i64))
}

fn somar(nome: &'static str, valores: impl IntoIterator<Item = Cents>) -> Result<Cents> {
    centavos(nome, valores.into_iter().map(|v| i128::from(v.0)).sum())
}
