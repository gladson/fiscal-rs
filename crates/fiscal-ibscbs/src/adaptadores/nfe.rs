//! NF-e e NFC-e: do resultado do cálculo para os tipos do `fiscal-core`.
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

use fiscal_core::tax_ibs_cbs::{
    GCbsData, GDifData, GIbsCbsData, GIbsMunData, GIbsUfData, GRedData, IbsCbsTotData,
};

use crate::calculo::{ItemCalculado, Totais, TributoCalculado};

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
