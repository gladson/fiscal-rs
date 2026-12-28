//! NF-e e NFC-e: do resultado do cálculo para os tipos do `fiscal-core`.
//!
//! [`calcular`] faz a nota toda a partir dos códigos e das bases. [`grupo`] e [`total`]
//! convertem um cálculo já feito.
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
    GCbsData, GDifData, GIbsCbsData, GIbsMunData, GIbsUfData, GRedData, IbsCbsData, IbsCbsTotData,
};

use crate::calculo::{Item, ItemCalculado, Totais, TributoCalculado, totalizar};
use crate::classificacao::{Grupo, Regra, TipoAliquota, classificar};
use crate::erro::{Erro, Result};
use crate::vigencia::Aliquotas;

/// Grupo `gIBSCBS` do item. O CST e o cClassTrib ficam com quem chama.
///
/// `gRed` sai quando houve redução ou redutor. Só com o redutor, `pRedAliq` é zero,
/// como pede a regra UB27-10. `gDif` sai quando houve diferimento.
pub fn grupo(item: &ItemCalculado) -> GIbsCbsData {
    let mut uf = GIbsUfData::new(item.ibs_uf.aliquota.to_string(), valor(&item.ibs_uf));
    uf.g_red = reducao(&item.ibs_uf);
    uf.g_dif = diferimento(&item.ibs_uf);
    let mut mun = GIbsMunData::new(item.ibs_mun.aliquota.to_string(), valor(&item.ibs_mun));
    mun.g_red = reducao(&item.ibs_mun);
    mun.g_dif = diferimento(&item.ibs_mun);
    let mut cbs = GCbsData::new(item.cbs.aliquota.to_string(), valor(&item.cbs));
    cbs.g_red = reducao(&item.cbs);
    cbs.g_dif = diferimento(&item.cbs);
    GIbsCbsData::new(item.base.to_string(), uf, mun, cbs).v_ibs(item.v_ibs.to_string())
}

/// Grupo `IBSCBSTot` da nota.
pub fn total(totais: &Totais) -> IbsCbsTotData {
    let mut t = IbsCbsTotData::new(totais.base.to_string());
    t.g_ibs_uf_v_dif = Some(totais.v_dif_ibs_uf.to_string());
    t.g_ibs_uf_v_ibs_uf = Some(totais.v_ibs_uf.to_string());
    t.g_ibs_mun_v_dif = Some(totais.v_dif_ibs_mun.to_string());
    t.g_ibs_mun_v_ibs_mun = Some(totais.v_ibs_mun.to_string());
    t.g_ibs_v_ibs = Some(totais.v_ibs.to_string());
    t.g_cbs_v_dif = Some(totais.v_dif_cbs.to_string());
    t.g_cbs_v_cbs = Some(totais.v_cbs.to_string());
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

/// Item da nota para [`calcular`].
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
}

impl ItemDaNota {
    /// Item sem diferimento.
    pub fn new(cst: impl Into<String>, c_class_trib: impl Into<String>, base: Cents) -> Self {
        Self {
            cst: cst.into(),
            c_class_trib: c_class_trib.into(),
            base,
            diferimento: None,
        }
    }
}

/// Resultado de [`calcular`], pronto para a nota.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct NotaCalculada {
    /// Grupo `IBSCBS` de cada item, na ordem recebida.
    pub itens: Vec<IbsCbsData>,
    /// Grupo `IBSCBSTot`.
    pub total: IbsCbsTotData,
}

/// Calcula o IBS e a CBS dos itens e os totais, pela data de emissão.
///
/// A alíquota vem da tabela de [`vigencia`](crate::vigencia), e a redução, do
/// cClassTrib. O item sem tributação, como o do CST 410, sai só com os códigos.
///
/// Só calcula `gIBSCBS`, `gRed` e `gDif`. Se o código exige outro grupo ou usa uma
/// alíquota que não é a padrão, devolve erro em vez de um valor incompleto. Também não
/// trata compra governamental nem as exceções por finalidade da nota.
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
    let aliquotas = Aliquotas::vigentes(data)?;
    let mut calculados = Vec::new();
    let mut grupos = Vec::with_capacity(itens.len());
    for item in itens {
        let dados = IbsCbsData::new(&item.cst, &item.c_class_trib);
        grupos.push(match calcular_item(data, aliquotas, item)? {
            Some(calculado) => {
                calculados.push(calculado);
                dados.g_ibs_cbs(grupo(&calculado))
            }
            None => dados,
        });
    }
    Ok(NotaCalculada {
        itens: grupos,
        total: total(&totalizar(&calculados)?),
    })
}

fn calcular_item(
    data: FiscalDate,
    aliquotas: Aliquotas,
    item: &ItemDaNota,
) -> Result<Option<ItemCalculado>> {
    let classe = classificar(&item.cst, &item.c_class_trib, data)?;
    let exige = |g| classe.regra(g) == Regra::Exige;
    let calculaveis = [Grupo::IbsCbs, Grupo::Reducao, Grupo::Diferimento];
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
    if !exige(Grupo::IbsCbs) {
        return Ok(None);
    }
    if classe.tipo_aliquota != TipoAliquota::Padrao {
        return Err(Erro::AliquotaForaDaTabela(classe.codigo));
    }
    let mut calculo = Item::new(item.base, aliquotas);
    for (tributo, reducao) in [
        (&mut calculo.ibs_uf, classe.reducao_ibs),
        (&mut calculo.ibs_mun, classe.reducao_ibs),
        (&mut calculo.cbs, classe.reducao_cbs),
    ] {
        tributo.reducao = exige(Grupo::Reducao).then_some(reducao);
        tributo.diferimento = item.diferimento;
    }
    calculo.calcular().map(Some)
}
