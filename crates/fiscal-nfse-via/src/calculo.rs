use fiscal_core::FiscalDateTime;
use fiscal_core::newtypes::{Cents, Rate, Rate4};
use fiscal_ibscbs::{Aliquotas, Tributo};
use serde::{Deserialize, Serialize};

use crate::error::{Result, ViaError};
use crate::nota::{IbsCbs, Issqn, ModalidadePagamento, PisCofins, Valores};

/// Maior valor do leiaute: 15 dígitos inteiros e 2 decimais, em centavos.
const VALOR_MAXIMO: i128 = 99_999_999_999_999_999;

/// O que o emitente informa para calcular os valores da nota.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntradaCalculo {
    /// Valor do serviço.
    pub v_serv: Cents,
    /// Modalidade de pagamento.
    pub mod_pagamento: ModalidadePagamento,
    /// Desconto incondicionado.
    pub v_desc_incond: Option<Cents>,
    /// Desconto condicionado.
    pub v_desc_cond: Option<Cents>,
    /// Alíquota efetiva do ISSQN, do cadastro do trecho.
    pub p_aliq_issqn: Rate,
    /// PIS e COFINS já apurados. O Anexo IV não publica fórmula para eles.
    pub piscofins: Option<PisCofins>,
    /// Alíquotas do IBS e da CBS. Sem elas, o grupo fica fora da nota.
    pub aliquotas_ibscbs: Option<AliquotasIbsCbs>,
}

/// Alíquotas do IBS e da CBS: as do cadastro do trecho ou as
/// [padrão da data](Self::vigentes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AliquotasIbsCbs {
    /// IBS estadual.
    pub p_aliq_efet_uf: Rate,
    /// IBS municipal.
    pub p_aliq_efet_mun: Rate,
    /// CBS.
    pub p_aliq_cbs: Rate,
}

impl AliquotasIbsCbs {
    /// Alíquotas padrão da data de competência, sem redução.
    ///
    /// Em janeiro e fevereiro de 2027, são as de 2027. Se a alíquota da data
    /// ainda não foi publicada, devolve um erro.
    ///
    /// ```
    /// use fiscal_core::newtypes::Rate;
    /// use fiscal_nfse_via::calculo::AliquotasIbsCbs;
    ///
    /// let a = AliquotasIbsCbs::vigentes("2027-03-01T08:00:00-03:00".parse().unwrap())?;
    /// assert_eq!(a.p_aliq_cbs, Rate(1040)); // 10,4%
    /// # Ok::<(), fiscal_nfse_via::ViaError>(())
    /// ```
    pub fn vigentes(dh_compet: FiscalDateTime) -> Result<Self> {
        let a = Aliquotas::vigentes(dh_compet.date()).map_err(sem_aliquota)?;
        Ok(Self {
            p_aliq_efet_uf: duas_casas("pAliqEfetUF", a.ibs_uf)?,
            p_aliq_efet_mun: duas_casas("pAliqEfetMun", a.ibs_mun)?,
            p_aliq_cbs: duas_casas("gCBS/pAliq", a.cbs)?,
        })
    }
}

/// Se a alíquota da nota é a padrão da data de competência.
pub(crate) fn aliquota_aceita(
    dh_compet: FiscalDateTime,
    tributo: Tributo,
    aliquota: Rate,
) -> Result<bool> {
    // Com saturação, um valor absurdo continua diferente de qualquer alíquota.
    let aliquota = Rate4(aliquota.0.saturating_mul(100));
    fiscal_ibscbs::vigencia::aliquota_aceita(dh_compet.date(), tributo, aliquota)
        .map_err(sem_aliquota)
}

fn sem_aliquota(erro: fiscal_ibscbs::Erro) -> ViaError {
    ViaError::entrada("dhCompet", erro.to_string())
}

/// O leiaute da Via só tem duas casas: recusa em vez de arredondar a alíquota.
fn duas_casas(campo: &'static str, aliquota: Rate4) -> Result<Rate> {
    if aliquota.0 % 100 != 0 {
        return Err(ViaError::entrada(
            campo,
            "a alíquota da data não cabe em duas casas decimais",
        ));
    }
    Ok(Rate(aliquota.0 / 100))
}

impl EntradaCalculo {
    /// Calcula ISSQN, IBS e CBS com as fórmulas do Anexo IV v1.00.05.
    ///
    /// A base do IBS e da CBS depende da data de competência: até 31/12/2026
    /// desconta PIS e COFINS; de 2027 a 2032, não. Não há fórmula publicada
    /// para depois disso, e o cálculo é recusado.
    ///
    /// **Pendente de confirmação oficial:** o Anexo IV não diz como arredondar.
    /// Aqui, meio centavo sobe.
    pub fn calcular(&self, dh_compet: FiscalDateTime) -> Result<Valores> {
        self.recusar_negativos()?;
        let mut v = Valores {
            v_serv: self.v_serv,
            mod_pagamento: self.mod_pagamento,
            v_desc_incond: self.v_desc_incond,
            v_desc_cond: self.v_desc_cond,
            issqn: Issqn {
                v_bc: Cents(0),
                p_aliq: self.p_aliq_issqn,
                v_issqn: Cents(0),
            },
            piscofins: self.piscofins.clone(),
            ibscbs: None,
        };
        v.issqn.v_bc = valor("issqn/vBC", base_issqn(&v))?;
        v.issqn.v_issqn = valor("vISSQN", aplicar_aliquota(v.issqn.v_bc, v.issqn.p_aliq))?;

        if let Some(a) = self.aliquotas_ibscbs {
            let base = base_ibscbs(&v, dh_compet).ok_or_else(|| {
                ViaError::entrada(
                    "dhCompet",
                    "não há fórmula publicada para a base do IBS e da CBS após 2032",
                )
            })?;
            let v_bc = valor("ibscbs/vBC", base)?;
            let mut i = IbsCbs {
                v_bc,
                v_liq: valor("vLiq", liquido(&v))?,
                v_tot_nf: Cents(0),
                v_ibs_tot: Cents(0),
                p_aliq_efet_uf: a.p_aliq_efet_uf,
                v_ibs_uf: valor("vIBSUF", aplicar_aliquota(v_bc, a.p_aliq_efet_uf))?,
                p_aliq_efet_mun: a.p_aliq_efet_mun,
                v_ibs_mun: valor("vIBSMun", aplicar_aliquota(v_bc, a.p_aliq_efet_mun))?,
                p_aliq_cbs: a.p_aliq_cbs,
                v_cbs: valor("vCBS", aplicar_aliquota(v_bc, a.p_aliq_cbs))?,
            };
            i.v_ibs_tot = valor("vIBSTot", ibs_total(&i))?;
            i.v_tot_nf = valor("vTotNF", total_nota(&i))?;
            v.ibscbs = Some(i);
        }
        Ok(v)
    }

    /// Um desconto ou tributo negativo aumentaria a base sem ninguém notar.
    fn recusar_negativos(&self) -> Result<()> {
        let piscofins = self.piscofins.as_ref();
        let aliquotas = self.aliquotas_ibscbs.as_ref();
        for (campo, numero) in [
            ("vServ", Some(self.v_serv.0)),
            ("vDescIncond", self.v_desc_incond.map(|v| v.0)),
            ("vDescCond", self.v_desc_cond.map(|v| v.0)),
            ("issqn/pAliq", Some(self.p_aliq_issqn.0)),
            ("vPis", piscofins.and_then(|p| p.v_pis).map(|v| v.0)),
            ("vCofins", piscofins.and_then(|p| p.v_cofins).map(|v| v.0)),
            ("pAliqEfetUF", aliquotas.map(|a| a.p_aliq_efet_uf.0)),
            ("pAliqEfetMun", aliquotas.map(|a| a.p_aliq_efet_mun.0)),
            ("gCBS/pAliq", aliquotas.map(|a| a.p_aliq_cbs.0)),
        ] {
            if numero.is_some_and(|n| n < 0) {
                return Err(ViaError::entrada(campo, "não pode ser negativo"));
            }
        }
        Ok(())
    }
}

fn valor(campo: &'static str, centavos: i128) -> Result<Cents> {
    if centavos < 0 {
        return Err(ViaError::entrada(
            campo,
            "descontos e tributos passam do valor do serviço",
        ));
    }
    if centavos > VALOR_MAXIMO {
        return Err(ViaError::entrada(campo, "passa de 15 dígitos inteiros"));
    }
    Ok(Cents(centavos as i64))
}

/// `base × alíquota`, em centavos, com meio centavo arredondado para cima.
///
/// **Pendente de confirmação oficial.** O Anexo IV não diz como arredondar nem
/// se há tolerância. O único indício é o exemplo do Anexo V: R$ 30,00 a 1,75%
/// dão R$ 0,525, mostrados como R$ 0,53. Este é o único ponto que arredonda.
pub(crate) fn aplicar_aliquota(base: Cents, aliquota: Rate) -> i128 {
    // Centavos × centésimos de ponto percentual: divide por 10.000.
    (i128::from(base.0) * i128::from(aliquota.0) + 5_000).div_euclid(10_000)
}

/// Soma de valores opcionais, sem risco de estouro.
fn soma(valores: &[Option<Cents>]) -> i128 {
    valores.iter().flatten().map(|v| i128::from(v.0)).sum()
}

fn pis_cofins(v: &Valores) -> i128 {
    v.piscofins
        .as_ref()
        .map_or(0, |p| soma(&[p.v_pis, p.v_cofins]))
}

/// `vBC = vServ - vDescIncond`.
pub(crate) fn base_issqn(v: &Valores) -> i128 {
    i128::from(v.v_serv.0) - soma(&[v.v_desc_incond])
}

/// Base do IBS e da CBS, ou `None` quando não há fórmula publicada para a data.
pub(crate) fn base_ibscbs(v: &Valores, dh_compet: FiscalDateTime) -> Option<i128> {
    let base = base_issqn(v) - i128::from(v.issqn.v_issqn.0);
    match dh_compet.year() {
        ..=2026 => Some(base - pis_cofins(v)),
        2027..=2032 => Some(base),
        _ => None,
    }
}

/// `vLiq = vServ - vDescIncond - vDescCond - (vISSQN + vPIS + vCOFINS)`.
pub(crate) fn liquido(v: &Valores) -> i128 {
    base_issqn(v) - soma(&[v.v_desc_cond, Some(v.issqn.v_issqn)]) - pis_cofins(v)
}

/// `vIBSTot = vIBSUF + vIBSMun`.
pub(crate) fn ibs_total(i: &IbsCbs) -> i128 {
    soma(&[Some(i.v_ibs_uf), Some(i.v_ibs_mun)])
}

/// `vTotNF = vLiq + vCBS + vIBSTot`.
pub(crate) fn total_nota(i: &IbsCbs) -> i128 {
    soma(&[Some(i.v_liq), Some(i.v_cbs), Some(i.v_ibs_tot)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meio_centavo_sobe() {
        for (base, aliquota, esperado) in [
            (3000, 175, 53), // 0,525, exemplo do Anexo V
            (2999, 175, 52), // 0,524825
            (100, 50, 1),    // 0,005
            (99, 50, 0),     // 0,00495
            (0, 9999, 0),
            (99_999_999_999_999_999, 9999, 99_989_999_999_999_999),
        ] {
            assert_eq!(aplicar_aliquota(Cents(base), Rate(aliquota)), esperado);
        }
    }
}
