//! NF-e e NFC-e: do resultado do cálculo para os tipos do `fiscal-core`.
//!
//! [`calcular`] e [`calcular_com_contexto`] montam a nota toda a partir dos códigos,
//! contexto operacional e bases. [`calcular_base`] apura a `vBC` segundo a LC 214/2025
//! art. 12 e o cronograma da NT 2025.002. [`grupo`] e [`total`] convertem um cálculo
//! já feito.
//!
//! Nada aqui roda sozinho. Quem já informa os grupos prontos continua com a mesma
//! saída.
//!
//! ```
//! use fiscal_core::{FiscalDate, newtypes::Cents, tax_ibs_cbs::IbsCbsData};
//! use fiscal_ibscbs::{Aliquotas, Item, adaptadores::nfe, totalizar};
//!
//! let data = FiscalDate::new(2027, 3, 1).unwrap();
//! let item = Item::new(Cents(100_000), Aliquotas::vigentes(data)?).calcular()?;
//!
//! let ibs_cbs = IbsCbsData::new("000", "000001").g_ibs_cbs(nfe::grupo(&item));
//! let total = nfe::total(&totalizar(&[item])?);
//! assert_eq!(total.g_cbs_v_cbs.as_deref(), Some("104.00"));
//! # Ok::<(), fiscal_ibscbs::Erro>(())
//! ```

use fiscal_core::FiscalDate;
use fiscal_core::newtypes::{Cents, Rate4};
use fiscal_core::tax_ibs_cbs::{
    GCbsCredPresData, GCbsData, GCredPresOperData, GDevTribData, GDifData, GIbsCbsData,
    GIbsCredPresData, GIbsMunData, GIbsUfData, GRedBcData, GRedData, GTribCompraGovData,
    GTribRegularData, IbsCbsData, IbsCbsTotData,
};

use crate::calculo::{
    CredPresCalculado, Item, ItemCalculado, ParametrosCredPres, ParametrosTribRegular,
    ParcelaCredPres, Totais, TribCompraGovCalculado, TribRegularCalculado, TributoCalculado,
    aplicar_compra_governamental, centavos, totalizar_com_monofasia,
};
use crate::classificacao::{ContextoOperacao, Documento, Grupo, Regra, TipoAliquota, classificar};
use crate::erro::{Erro, Result};
use crate::monofasia::{ItemMonofasico, ItemMonofasicoCalculado};
use crate::vigencia::Aliquotas;

/// Componentes monetários de um item da NF-e/NFC-e para composição da base de cálculo
/// (`vBC`) do IBS e da CBS conforme LC 214/2025, art. 12 e NT 2025.002.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct ComponentesBaseNfe {
    /// Valor bruto do produto (`vProd`).
    pub v_prod: Cents,
    /// Valor do frete (`vFrete`).
    pub v_frete: Cents,
    /// Valor do seguro (`vSeg`).
    pub v_seg: Cents,
    /// Outras despesas acessórias (`vOutro`).
    pub v_outro: Cents,
    /// Valor do desconto incondicional (`vDesc`).
    pub v_desc: Cents,
    /// Imposto de Importação (`vII`).
    pub v_ii: Cents,
    /// Imposto Seletivo (`vIS`), compõe a base do IBS/CBS (LC 214/2025, art. 12, § 1º).
    pub v_is: Cents,
    /// ICMS destacado (`vICMS`), excluído da base até 2032 (art. 12, § 2º, I).
    pub v_icms: Cents,
    /// ICMS interestadual de destino (`vICMSUFDest`), excluído até 2032.
    pub v_icms_uf_dest: Cents,
    /// Fundo de Combate à Pobreza (`vFCP`), excluído até 2032.
    pub v_fcp: Cents,
    /// PIS destacado (`vPIS`), excluído da base até 2032 (art. 12, § 2º, II).
    pub v_pis: Cents,
    /// COFINS destacado (`vCOFINS`), excluído da base até 2032 (art. 12, § 2º, II).
    pub v_cofins: Cents,
    /// ISSQN destacado (`vISSQN`), excluído da base até 2032 (art. 12, § 2º, I).
    pub v_issqn: Cents,
}

impl ComponentesBaseNfe {
    /// Cria os componentes apenas com o valor do produto (`vProd`).
    pub fn new(v_prod: Cents) -> Self {
        Self {
            v_prod,
            ..Default::default()
        }
    }
}

/// Calcula a base de cálculo (`vBC`) do IBS e da CBS para NF-e/NFC-e segundo a
/// LC 214/2025, art. 12 e o cronograma da NT 2025.002:
///
/// `vBC = vProd + vFrete + vSeg + vOutro - vDesc + vII + vIS - tributos_excluidos`
///
/// Entre 2026 e 2032, exclui `vICMS`, `vICMSUFDest`, `vFCP`, `vISSQN`, `vPIS` e `vCOFINS`
/// (LC 214/2025, art. 12, § 2º). A partir de 2033, os tributos legados estão extintos e a
/// base corresponde integralmente aos acréscimos e descontos da operação somados a `vII` e `vIS`.
pub fn calcular_base(componentes: &ComponentesBaseNfe, data: FiscalDate) -> Result<Cents> {
    if data.year() < 2026 {
        return Err(Erro::BaseSemFormula(data));
    }
    let v = |c: Cents| i128::from(c.0);
    let mut base = v(componentes.v_prod)
        + v(componentes.v_frete)
        + v(componentes.v_seg)
        + v(componentes.v_outro)
        - v(componentes.v_desc)
        + v(componentes.v_ii)
        + v(componentes.v_is);

    if data.year() <= 2032 {
        base -= v(componentes.v_icms)
            + v(componentes.v_icms_uf_dest)
            + v(componentes.v_fcp)
            + v(componentes.v_issqn)
            + v(componentes.v_pis)
            + v(componentes.v_cofins);
    }

    if base < 0 {
        return Err(Erro::BaseNegativa);
    }
    centavos("a base de cálculo", base)
}

/// Grupo `gIBSCBS` do item. O CST e o cClassTrib ficam com quem chama.
///
/// `gRed` sai quando houve redução ou redutor. Só com o redutor, `pRedAliq` é zero,
/// como pede a regra UB27-10. `gDif` sai quando houve diferimento, `gDevTrib` quando
/// houve devolução e `gRedBC` quando houve redução de base.
pub fn grupo(item: &ItemCalculado) -> GIbsCbsData {
    let mut uf = GIbsUfData::new(item.ibs_uf.aliquota.to_string(), valor(&item.ibs_uf));
    uf.g_red = reducao(&item.ibs_uf);
    uf.g_dif = diferimento(&item.ibs_uf);
    uf.g_dev_trib = devolucao(&item.ibs_uf);

    let mut mun = GIbsMunData::new(item.ibs_mun.aliquota.to_string(), valor(&item.ibs_mun));
    mun.g_red = reducao(&item.ibs_mun);
    mun.g_dif = diferimento(&item.ibs_mun);
    mun.g_dev_trib = devolucao(&item.ibs_mun);

    let mut cbs = GCbsData::new(item.cbs.aliquota.to_string(), valor(&item.cbs));
    cbs.g_red = reducao(&item.cbs);
    cbs.g_dif = diferimento(&item.cbs);
    cbs.g_dev_trib = devolucao(&item.cbs);

    let mut g = GIbsCbsData::new(item.base.to_string(), uf, mun, cbs).v_ibs(item.v_ibs.to_string());
    if item.reducao_base_ibs.is_some() || item.reducao_base_cbs.is_some() {
        let mut red_bc = GRedBcData::new();
        if let Some(v) = item.reducao_base_ibs {
            red_bc = red_bc.v_red_bc_ibs(v.to_string());
        }
        if let Some(v) = item.reducao_base_cbs {
            red_bc = red_bc.v_red_bc_cbs(v.to_string());
        }
        g = g.g_red_bc(red_bc);
    }
    g
}

/// Converte um [`ItemCalculado`] em [`IbsCbsData`] completo, incluindo `gIBSCBS`,
/// `gCredPresOper`, `gTribRegular` e `gTribCompraGov`.
pub fn ibs_cbs_item(cst: &str, c_class_trib: &str, item: &ItemCalculado) -> IbsCbsData {
    let mut d = IbsCbsData::new(cst, c_class_trib).g_ibs_cbs(grupo(item));
    if let Some(ref cred) = item.credito_presumido {
        d = d.g_cred_pres_oper(cred_pres_data(cred));
    }
    if let Some(ref reg) = item.tributacao_regular {
        d = d.g_trib_regular(trib_regular_data(reg));
    }
    if let Some(gov) = item.compra_gov {
        d = d.g_trib_compra_gov(trib_compra_gov_data(&gov));
    }
    d
}

/// Grupo `IBSCBSTot` da nota.
pub fn total(totais: &Totais) -> IbsCbsTotData {
    let mut t = IbsCbsTotData::new(totais.base.to_string());
    t.g_ibs_uf_v_dif = Some(totais.v_dif_ibs_uf.to_string());
    t.g_ibs_uf_v_dev_trib = Some(totais.v_dev_trib_ibs_uf.to_string());
    t.g_ibs_uf_v_ibs_uf = Some(totais.v_ibs_uf.to_string());
    t.g_ibs_mun_v_dif = Some(totais.v_dif_ibs_mun.to_string());
    t.g_ibs_mun_v_dev_trib = Some(totais.v_dev_trib_ibs_mun.to_string());
    t.g_ibs_mun_v_ibs_mun = Some(totais.v_ibs_mun.to_string());
    t.g_ibs_v_ibs = Some(totais.v_ibs.to_string());
    t.g_ibs_v_cred_pres = Some(totais.v_cred_pres_ibs.to_string());
    t.g_ibs_v_cred_pres_cond_sus = Some(totais.v_cred_pres_cond_sus_ibs.to_string());
    t.g_cbs_v_dif = Some(totais.v_dif_cbs.to_string());
    t.g_cbs_v_dev_trib = Some(totais.v_dev_trib_cbs.to_string());
    t.g_cbs_v_cbs = Some(totais.v_cbs.to_string());
    t.g_cbs_v_cred_pres = Some(totais.v_cred_pres_cbs.to_string());
    t.g_cbs_v_cred_pres_cond_sus = Some(totais.v_cred_pres_cond_sus_cbs.to_string());
    if let Some(mono) = totais.monofasia {
        t.g_mono_v_ibs_mono = Some(mono.v_ibs_mono.to_string());
        t.g_mono_v_cbs_mono = Some(mono.v_cbs_mono.to_string());
        t.g_mono_v_ibs_mono_reten = Some(mono.v_ibs_mono_reten.to_string());
        t.g_mono_v_cbs_mono_reten = Some(mono.v_cbs_mono_reten.to_string());
        t.g_mono_v_ibs_mono_ret = Some(mono.v_ibs_mono_ret.to_string());
        t.g_mono_v_cbs_mono_ret = Some(mono.v_cbs_mono_ret.to_string());
    }
    t
}

fn valor(t: &TributoCalculado) -> String {
    t.valor.to_string()
}

fn reducao(t: &TributoCalculado) -> Option<GRedData> {
    let efetiva = t.aliquota_efetiva?;
    let percentual = t.reducao.unwrap_or_default();
    Some(GRedData::new(percentual.to_string(), efetiva.to_string()))
}

fn diferimento(t: &TributoCalculado) -> Option<GDifData> {
    let percentual = t.diferimento?;
    Some(GDifData::new(percentual.to_string(), t.v_dif.to_string()))
}

fn devolucao(t: &TributoCalculado) -> Option<GDevTribData> {
    if t.v_dev_trib == Cents(0) && t.percentual_devolucao.is_none() {
        return None;
    }
    let mut d = GDevTribData::new(t.v_dev_trib.to_string());
    if let Some(p) = t.percentual_devolucao {
        d = d.p_dev_trib(p.to_string());
    }
    Some(d)
}

fn cred_pres_parcela(p: ParcelaCredPres) -> GIbsCredPresData {
    if p.v_cred_pres_cond_sus.0 > 0 {
        GIbsCredPresData::with_cred_pres_cond_sus(
            p.percentual.to_string(),
            p.v_cred_pres_cond_sus.to_string(),
        )
    } else {
        GIbsCredPresData::with_cred_pres(p.percentual.to_string(), p.v_cred_pres.to_string())
    }
}

fn cred_pres_data(c: &CredPresCalculado) -> GCredPresOperData {
    let mut g = GCredPresOperData::new(c.base.to_string(), &c.c_cred_pres);
    if let Some(ref dec) = c.declaracao_pagamento {
        g = g.x_dec_pag(dec);
    }
    if let Some(ibs) = c.ibs {
        g = g.g_ibs_cred_pres(cred_pres_parcela(ibs));
    }
    if let Some(cbs) = c.cbs {
        let cbs_data: GCbsCredPresData = cred_pres_parcela(cbs);
        g = g.g_cbs_cred_pres(cbs_data);
    }
    g
}

fn trib_regular_data(r: &TribRegularCalculado) -> GTribRegularData {
    GTribRegularData::new(
        &r.cst_reg,
        &r.c_class_trib_reg,
        r.p_aliq_efet_reg_ibs_uf.to_string(),
        r.v_trib_reg_ibs_uf.to_string(),
        r.p_aliq_efet_reg_ibs_mun.to_string(),
        r.v_trib_reg_ibs_mun.to_string(),
        r.p_aliq_efet_reg_cbs.to_string(),
        r.v_trib_reg_cbs.to_string(),
    )
}

fn trib_compra_gov_data(g: &TribCompraGovCalculado) -> GTribCompraGovData {
    GTribCompraGovData::new(
        g.p_aliq_ibs_uf.to_string(),
        g.v_trib_ibs_uf.to_string(),
        g.p_aliq_ibs_mun.to_string(),
        g.v_trib_ibs_mun.to_string(),
        g.p_aliq_cbs.to_string(),
        g.v_trib_cbs.to_string(),
    )
}

/// Item da nota para [`calcular`] e [`calcular_com_contexto`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ItemDaNota {
    /// CST do IBS e da CBS.
    pub cst: String,
    /// Classificação tributária, que traz a redução de alíquota.
    pub c_class_trib: String,
    /// Base de cálculo.
    pub base: Cents,
    /// Percentual diferido dos três tributos, só nos códigos com `gDif`.
    pub diferimento: Option<Rate4>,
    /// Redução de base de cálculo do IBS (`gRedBC/vRedBCIBS`, bens de capital usados).
    pub reducao_base_ibs: Option<Cents>,
    /// Redução de base de cálculo da CBS (`gRedBC/vRedBCCBS`, bens de capital usados).
    pub reducao_base_cbs: Option<Cents>,
    /// Devolução de CBS (`gCBS/gDevTrib/vDevTrib`), permitida apenas na NF-e.
    pub devolucao_cbs: Option<Cents>,
    /// Crédito presumido por operação (`gCredPresOper`), quando permitido pelo código.
    pub credito_presumido: Option<ParametrosCredPres>,
    /// Tributação regular (`gTribRegular`), quando exigida pelo código.
    pub tributacao_regular: Option<ParametrosTribRegular>,
    /// Parâmetros monofásicos (`gIBSCBSMono`), nos códigos de tributação monofásica (CST 620).
    pub monofasia: Option<ItemMonofasico>,
}

impl ItemDaNota {
    /// Item básico sem grupos opcionais.
    pub fn new(cst: impl Into<String>, c_class_trib: impl Into<String>, base: Cents) -> Self {
        Self {
            cst: cst.into(),
            c_class_trib: c_class_trib.into(),
            base,
            diferimento: None,
            reducao_base_ibs: None,
            reducao_base_cbs: None,
            devolucao_cbs: None,
            credito_presumido: None,
            tributacao_regular: None,
            monofasia: None,
        }
    }
}

/// Resultado de [`calcular`] e [`calcular_com_contexto`], pronto para a nota.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct NotaCalculada {
    /// Grupo `IBSCBS` de cada item, na ordem recebida.
    pub itens: Vec<IbsCbsData>,
    /// Grupo `IBSCBSTot`.
    pub total: IbsCbsTotData,
}

/// Calcula o IBS e a CBS dos itens e os totais, pela data de emissão, usando contexto
/// padrão de NF-e normal.
///
/// Para compra governamental, NFC-e ou outras exceções contextuais, use
/// [`calcular_com_contexto`].
///
/// ```
/// use fiscal_core::{FiscalDate, newtypes::Cents};
/// use fiscal_ibscbs::adaptadores::nfe::{ItemDaNota, calcular};
///
/// let data = FiscalDate::new(2027, 3, 1).unwrap();
/// let nota = calcular(data, &[ItemDaNota::new("200", "200034", Cents(100_000))])?;
/// assert_eq!(nota.itens[0].g_ibs_cbs.as_ref().unwrap().g_cbs.v_cbs, "41.60");
/// assert_eq!(nota.total.g_cbs_v_cbs.as_deref(), Some("41.60"));
/// # Ok::<(), fiscal_ibscbs::Erro>(())
/// ```
pub fn calcular(data: FiscalDate, itens: &[ItemDaNota]) -> Result<NotaCalculada> {
    calcular_com_contexto(data, &ContextoOperacao::default(), itens)
}

/// Calcula o IBS e a CBS dos itens e os totais considerando o [`ContextoOperacao`]
/// (documento, finalidade, regime e compra governamental).
pub fn calcular_com_contexto(
    data: FiscalDate,
    contexto: &ContextoOperacao,
    itens: &[ItemDaNota],
) -> Result<NotaCalculada> {
    let aliquotas = Aliquotas::vigentes(data)?;
    let mut calculados = Vec::new();
    let mut monofasicos = Vec::new();
    let mut grupos = Vec::with_capacity(itens.len());
    for item in itens {
        let dados = IbsCbsData::new(&item.cst, &item.c_class_trib);
        grupos.push(match calcular_item(data, aliquotas, contexto, item)? {
            ResultadoItem::AdValorem(calculado) => {
                let d = ibs_cbs_item(&item.cst, &item.c_class_trib, &calculado);
                calculados.push(*calculado);
                d
            }
            ResultadoItem::Monofasico(mono) => {
                let d = dados.g_ibs_cbs_mono(mono.to_nfe_data());
                monofasicos.push(mono);
                d
            }
            ResultadoItem::SemGrupo => dados,
        });
    }
    Ok(NotaCalculada {
        itens: grupos,
        total: total(&totalizar_com_monofasia(&calculados, &monofasicos)?),
    })
}

enum ResultadoItem {
    AdValorem(Box<ItemCalculado>),
    Monofasico(ItemMonofasicoCalculado),
    SemGrupo,
}

fn calcular_item(
    data: FiscalDate,
    aliquotas: Aliquotas,
    contexto: &ContextoOperacao,
    item: &ItemDaNota,
) -> Result<ResultadoItem> {
    let classe = classificar(&item.cst, &item.c_class_trib, data)?;
    let regra = |g| classe.regra_no_contexto(g, contexto);
    let exige = |g| regra(g) == Regra::Exige;

    // Monofasia (CST 620): calcula quando `item.monofasia` foi informado.
    if exige(Grupo::IbsCbsMono) {
        let Some(ref mono) = item.monofasia else {
            return Err(Erro::GrupoNaoCalculado {
                codigo: classe.codigo,
                grupo: Grupo::IbsCbsMono,
            });
        };
        return mono.calcular().map(ResultadoItem::Monofasico);
    }

    let mut calculaveis = vec![Grupo::IbsCbs, Grupo::Reducao, Grupo::Diferimento];
    if item.tributacao_regular.is_some() {
        calculaveis.push(Grupo::TributacaoRegular);
    }
    if item.reducao_base_ibs.is_some() || item.reducao_base_cbs.is_some() {
        calculaveis.push(Grupo::ReducaoBase);
    }
    let faltando = classe.conferir_grupos(&calculaveis);
    if let Some((grupo, _)) = faltando.iter().find(|(_, r)| *r == Regra::Exige) {
        return Err(Erro::GrupoNaoCalculado {
            codigo: classe.codigo,
            grupo: *grupo,
        });
    }

    if exige(Grupo::Diferimento) != item.diferimento.is_some() {
        return Err(Erro::DiferimentoIncompativel(classe.codigo));
    }

    if item.devolucao_cbs.is_some() && contexto.documento == Documento::Nfce {
        return Err(Erro::DevolucaoInvalida(
            "gDevTrib não é permitido na NFC-e (regra UB62-10)".into(),
        ));
    }

    if item.credito_presumido.is_some() && regra(Grupo::CreditoPresumidoOperacao) == Regra::Veda {
        return Err(Erro::CreditoPresumidoInvalido(format!(
            "o cClassTrib {} não permite gCredPresOper",
            classe.codigo
        )));
    }

    if regra(Grupo::IbsCbs) == Regra::Veda {
        return Ok(ResultadoItem::SemGrupo);
    }
    let trib_reg_exigida = exige(Grupo::TributacaoRegular);
    if !trib_reg_exigida && classe.tipo_aliquota != TipoAliquota::Padrao {
        return Err(Erro::AliquotaForaDaTabela(classe.codigo));
    }
    let aliq_efetivas = if trib_reg_exigida {
        // Quando gTribRegular é exigida, as alíquotas nominais do gIBSCBS são zeradas (UB18/37/56).
        Aliquotas {
            ibs_uf: Rate4(0),
            ibs_mun: Rate4(0),
            cbs: Rate4(0),
        }
    } else {
        aliquotas
    };

    let mut calculo = Item::new(item.base, aliq_efetivas);
    calculo.reducao_base_ibs = item.reducao_base_ibs;
    calculo.reducao_base_cbs = item.reducao_base_cbs;
    calculo.cbs.devolucao = item.devolucao_cbs;
    calculo.credito_presumido = item.credito_presumido.clone();
    calculo.tributacao_regular = item.tributacao_regular.clone();

    let exige_reducao_tabela = classe.regra(Grupo::Reducao) == Regra::Exige;
    for (tributo, reducao) in [
        (&mut calculo.ibs_uf, classe.reducao_ibs),
        (&mut calculo.ibs_mun, classe.reducao_ibs),
        (&mut calculo.cbs, classe.reducao_cbs),
    ] {
        tributo.reducao = exige_reducao_tabela.then_some(reducao);
        tributo.diferimento = item.diferimento;
    }

    let compra_gov_calc = if let Some(compra) = contexto.compra_gov {
        if contexto.documento == Documento::Nfce {
            None
        } else {
            Some(aplicar_compra_governamental(
                &mut calculo,
                data,
                aliq_efetivas,
                compra,
            )?)
        }
    } else {
        None
    };

    let mut resultado = calculo.calcular()?;
    resultado.compra_gov = compra_gov_calc;
    Ok(ResultadoItem::AdValorem(Box::new(resultado)))
}
