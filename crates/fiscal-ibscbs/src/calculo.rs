//! Aritmética do IBS e da CBS.
//!
//! As fórmulas são as da NT 2025.002-RTC v1.62 para NF-e e NFC-e:
//!
//! | Resultado | Fórmula | Regras |
//! |---|---|---|
//! | Alíquota efetiva | alíquota × (1 − redução) × (1 − redutor) | UB28-10, UB47-10, UB66-10 |
//! | Diferimento | base × alíquota × % diferido | UB23-10, UB42-10, UB61-10 |
//! | Valor | base × alíquota − diferimento | UB35-10, UB54-10, UB67-10 |
//!
//! Havendo redução ou redutor, a alíquota do diferimento e do valor é a efetiva.
//!
//! **Arredondamento pendente de confirmação oficial.** A NT manda arredondar a
//! alíquota efetiva na quarta casa, mas não diz o que fazer com a metade exata.
//! Aqui ela sobe, tanto na alíquota quanto nos centavos.
//!
//! Ainda não há redução de base, devolução, crédito presumido, tributação
//! regular nem monofasia.

use fiscal_core::newtypes::{Cents, Rate4};

use crate::erro::{Erro, Result, Tributo};
use crate::vigencia::Aliquotas;

/// 100% com quatro casas.
pub(crate) const CEM_POR_CENTO: i128 = 1_000_000;

/// Maior valor dos leiautes: 15 dígitos inteiros e 2 decimais, em centavos.
const VALOR_MAXIMO: i128 = 99_999_999_999_999_999;

/// Percentuais aplicados a um tributo.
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
}

impl Parametros {
    /// Só a alíquota nominal, sem redução, redutor nem diferimento.
    pub fn new(aliquota: Rate4) -> Self {
        Self {
            aliquota,
            reducao: None,
            redutor: None,
            diferimento: None,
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
        let efetiva = self.aliquota_efetiva(tributo)?;
        let diferimento = percentual(tributo, "diferimento", self.diferimento.unwrap_or_default())?;
        let bruto = i128::from(base.0) * i128::from(efetiva.0);
        let v_dif = dividir(bruto * diferimento, CEM_POR_CENTO * CEM_POR_CENTO);
        let valor = dividir(bruto, CEM_POR_CENTO) - v_dif;
        Ok(TributoCalculado {
            aliquota: self.aliquota,
            reducao: self.reducao,
            aliquota_efetiva: (self.reducao.is_some() || self.redutor.is_some()).then_some(efetiva),
            diferimento: self.diferimento,
            v_dif: centavos("o diferimento", v_dif)?,
            valor: centavos("o tributo", valor)?,
        })
    }
}

/// Um item do documento, com a base de cálculo já apurada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Item {
    /// Base de cálculo do IBS e da CBS.
    pub base: Cents,
    /// IBS da unidade federada.
    pub ibs_uf: Parametros,
    /// IBS do município.
    pub ibs_mun: Parametros,
    /// CBS.
    pub cbs: Parametros,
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
            ibs_uf: Parametros::new(aliquotas.ibs_uf),
            ibs_mun: Parametros::new(aliquotas.ibs_mun),
            cbs: Parametros::new(aliquotas.cbs),
        }
    }

    /// Calcula os três tributos do item.
    pub fn calcular(&self) -> Result<ItemCalculado> {
        if self.base.0 < 0 {
            return Err(Erro::BaseNegativa);
        }
        centavos("a base de cálculo", self.base.0.into())?;
        let ibs_uf = self.ibs_uf.calcular(Tributo::IbsUf, self.base)?;
        let ibs_mun = self.ibs_mun.calcular(Tributo::IbsMun, self.base)?;
        Ok(ItemCalculado {
            base: self.base,
            ibs_uf,
            ibs_mun,
            v_ibs: somar("o IBS", [ibs_uf.valor, ibs_mun.valor])?,
            cbs: self.cbs.calcular(Tributo::Cbs, self.base)?,
        })
    }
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
    /// Valor do tributo, já sem o diferimento.
    pub valor: Cents,
}

/// Resultado de um item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ItemCalculado {
    /// Base de cálculo.
    pub base: Cents,
    /// IBS da unidade federada.
    pub ibs_uf: TributoCalculado,
    /// IBS do município.
    pub ibs_mun: TributoCalculado,
    /// Soma do IBS da unidade federada e do município.
    pub v_ibs: Cents,
    /// CBS.
    pub cbs: TributoCalculado,
}

/// Totais do documento. Cada um é a soma dos itens já arredondados, como pedem
/// as regras W38-10 a W56-10 da NT 2025.002 v1.62.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Totais {
    /// Base de cálculo.
    pub base: Cents,
    /// Diferimento do IBS da unidade federada.
    pub v_dif_ibs_uf: Cents,
    /// IBS da unidade federada.
    pub v_ibs_uf: Cents,
    /// Diferimento do IBS do município.
    pub v_dif_ibs_mun: Cents,
    /// IBS do município.
    pub v_ibs_mun: Cents,
    /// IBS.
    pub v_ibs: Cents,
    /// Diferimento da CBS.
    pub v_dif_cbs: Cents,
    /// CBS.
    pub v_cbs: Cents,
}

/// Soma os itens do documento.
pub fn totalizar(itens: &[ItemCalculado]) -> Result<Totais> {
    let total = |nome, campo: fn(&ItemCalculado) -> Cents| somar(nome, itens.iter().map(campo));
    Ok(Totais {
        base: total("o total da base", |i| i.base)?,
        v_dif_ibs_uf: total("o total diferido do IBS da UF", |i| i.ibs_uf.v_dif)?,
        v_ibs_uf: total("o total do IBS da UF", |i| i.ibs_uf.valor)?,
        v_dif_ibs_mun: total("o total diferido do IBS do município", |i| i.ibs_mun.v_dif)?,
        v_ibs_mun: total("o total do IBS do município", |i| i.ibs_mun.valor)?,
        v_ibs: total("o total do IBS", |i| i.v_ibs)?,
        v_dif_cbs: total("o total diferido da CBS", |i| i.cbs.v_dif)?,
        v_cbs: total("o total da CBS", |i| i.cbs.valor)?,
    })
}

/// Divide valores não negativos; a metade exata sobe. Todo arredondamento do
/// crate passa por aqui.
pub(crate) fn dividir(numerador: i128, divisor: i128) -> i128 {
    (numerador + divisor / 2) / divisor
}

fn percentual(tributo: Tributo, campo: &'static str, valor: Rate4) -> Result<i128> {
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
