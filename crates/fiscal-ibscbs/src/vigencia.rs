//! Alíquotas padrão do IBS e da CBS por data.
//!
//! Toda data e toda alíquota do crate ficam em [`TABELA`]. Quando sair uma norma
//! nova, só ela muda.
//!
//! # O que ainda pode mudar
//!
//! - A cobrança passou para 01/03/2027 por um acordo que ainda depende de
//!   referendo do STF. O Comunicado Conjunto RFB/CGIBS de 24/12/2026 promete
//!   novos ajustes.
//! - A CBS de 2028 e todas as alíquotas a partir de 2029 ainda não foram
//!   publicadas. O crate recusa o cálculo em vez de repetir a última alíquota.
//!
//! # PIS e COFINS na base
//!
//! O PIS e a COFINS continuam até 28/02/2027, e a LC 214/2025 (art. 12, § 2º)
//! os exclui da base até 2032. Já os anexos da NFS-e nacional e da NFS-e Via só
//! os descontam até 31/12/2026. Enquanto não sair um ajuste oficial, siga o anexo
//! do documento ao montar a base informada a este crate.

use fiscal_core::FiscalDate;
use fiscal_core::newtypes::Rate4;

use crate::erro::{Erro, Result, Tributo};

/// Alíquotas nominais, sem redução nem redutor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aliquotas {
    /// IBS da unidade federada.
    pub ibs_uf: Rate4,
    /// IBS do município.
    pub ibs_mun: Rate4,
    /// CBS.
    pub cbs: Rate4,
}

/// Uma linha de [`TABELA`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Vigencia {
    /// Primeiro dia, como (ano, mês, dia).
    pub inicio: (i16, i8, i8),
    /// Último dia, incluído.
    pub fim: (i16, i8, i8),
    /// IBS da unidade federada.
    pub ibs_uf: Rate4,
    /// IBS do município.
    pub ibs_mun: Rate4,
    /// CBS, ou `None` enquanto não houver norma.
    pub cbs: Option<Rate4>,
    /// Redutor da CBS em compras governamentais, quando publicado.
    pub redutor_cbs: Option<Rate4>,
    /// Se os tributos já são cobrados. Antes disso, o destaque é só um teste e
    /// não entra no valor a pagar.
    pub cobranca: bool,
    /// Se a conferência também aceita as alíquotas de 2026.
    pub aceita_2026: bool,
    /// Normas de onde vêm os valores.
    pub fonte: &'static str,
}

/// Alíquotas de 2026, também aceitas na conferência até 28/02/2027.
pub(crate) const DE_2026: Aliquotas = Aliquotas {
    ibs_uf: Rate4(1_000),
    ibs_mun: Rate4(0),
    cbs: Rate4(9_000),
};

/// Vigências em ordem de data, sem intervalo nem sobreposição.
///
/// A CBS de 2027 é a alíquota de referência (10,5%) menos 0,1 ponto percentual.
/// A redução de 0,1 ponto não vale para os combustíveis dos arts. 172 a 180 da
/// LC 214/2025, que esta tabela não cobre.
pub const TABELA: &[Vigencia] = &[
    Vigencia {
        inicio: (2026, 1, 1),
        fim: (2026, 12, 31),
        ibs_uf: DE_2026.ibs_uf,
        ibs_mun: DE_2026.ibs_mun,
        cbs: Some(DE_2026.cbs),
        redutor_cbs: None,
        cobranca: false,
        aceita_2026: true,
        fonte: "LC 214/2025, arts. 343 e 346; IT 2025.002 v1.80, item 05",
    },
    Vigencia {
        inicio: (2027, 1, 1),
        fim: (2027, 2, 28),
        ibs_uf: Rate4(500),
        ibs_mun: Rate4(500),
        cbs: Some(Rate4(104_000)),
        redutor_cbs: Some(Rate4(397_000)),
        cobranca: false,
        aceita_2026: true,
        fonte: "LC 214/2025, arts. 344 e 347; Resolução do Senado 61/2026; IT 2026.002 v2.00; \
                IT 2026.005 v1.00; NT 2025.002 v1.62, regras UB18-10, UB37-10 e UB56-20; \
                Comunicado Conjunto RFB/CGIBS de 24/12/2026",
    },
    Vigencia {
        inicio: (2027, 3, 1),
        fim: (2027, 12, 31),
        ibs_uf: Rate4(500),
        ibs_mun: Rate4(500),
        cbs: Some(Rate4(104_000)),
        redutor_cbs: Some(Rate4(397_000)),
        cobranca: true,
        aceita_2026: false,
        fonte: "LC 214/2025, arts. 344 e 347; Resolução do Senado 61/2026; IT 2026.002 v2.00; \
                IT 2026.005 v1.00; Comunicado Conjunto RFB/CGIBS de 24/12/2026",
    },
    Vigencia {
        inicio: (2028, 1, 1),
        fim: (2028, 12, 31),
        ibs_uf: Rate4(500),
        ibs_mun: Rate4(500),
        cbs: None,
        redutor_cbs: None,
        cobranca: true,
        aceita_2026: false,
        fonte: "LC 214/2025, art. 344; IT 2025.002 v1.80, item 05",
    },
];

/// Linha de [`TABELA`] que vale na data.
///
/// Use a data local do documento, sem converter para UTC.
pub fn vigencia_em(data: FiscalDate) -> Result<&'static Vigencia> {
    let dia = dia(data);
    TABELA
        .iter()
        .find(|v| v.inicio <= dia && dia <= v.fim)
        .ok_or(Erro::DataSemVigencia(data))
}

/// A data como as tabelas a escrevem: (ano, mês, dia).
pub(crate) fn dia(data: FiscalDate) -> (i16, i8, i8) {
    (data.year(), data.month(), data.day())
}

impl Aliquotas {
    /// Alíquotas padrão da data. Em janeiro e fevereiro de 2027, são as de 2027.
    ///
    /// ```
    /// use fiscal_core::{FiscalDate, newtypes::Rate4};
    /// use fiscal_ibscbs::Aliquotas;
    ///
    /// let a = Aliquotas::vigentes(FiscalDate::new(2027, 1, 1).unwrap())?;
    /// assert_eq!(a.cbs, Rate4(104_000)); // 10,4%
    /// # Ok::<(), fiscal_ibscbs::Erro>(())
    /// ```
    pub fn vigentes(data: FiscalDate) -> Result<Self> {
        let v = vigencia_em(data)?;
        Ok(Self {
            ibs_uf: v.ibs_uf,
            ibs_mun: v.ibs_mun,
            cbs: v.cbs.ok_or(Erro::AliquotaNaoPublicada {
                tributo: Tributo::Cbs,
                data,
            })?,
        })
    }

    /// Alíquota de um dos tributos.
    pub fn de(&self, tributo: Tributo) -> Rate4 {
        match tributo {
            Tributo::IbsUf => self.ibs_uf,
            Tributo::IbsMun => self.ibs_mun,
            Tributo::Cbs => self.cbs,
        }
    }
}

/// Se a alíquota nominal é aceita na data.
///
/// Até 28/02/2027 valem tanto as de 2026 quanto as de 2027. Cada tributo é
/// conferido sozinho, como nas regras UB18-10, UB37-10 e UB56-20 da
/// NT 2025.002 v1.62: elas não exigem que os três sejam do mesmo ano.
///
/// As exceções dessas regras (devolução, tributação regular, compra
/// governamental e outras) não são tratadas aqui.
pub fn aliquota_aceita(data: FiscalDate, tributo: Tributo, aliquota: Rate4) -> Result<bool> {
    let vigencia = vigencia_em(data)?;
    if vigencia.aceita_2026 && aliquota == DE_2026.de(tributo) {
        return Ok(true);
    }
    let vigente = match tributo {
        Tributo::IbsUf => Some(vigencia.ibs_uf),
        Tributo::IbsMun => Some(vigencia.ibs_mun),
        Tributo::Cbs => vigencia.cbs,
    };
    vigente
        .map(|v| v == aliquota)
        .ok_or(Erro::AliquotaNaoPublicada { tributo, data })
}

/// Redutor da CBS em compras governamentais (LC 214/2025, art. 472).
///
/// O percentual publicado é só da CBS. Não foi encontrado o equivalente do IBS.
pub fn redutor_cbs(data: FiscalDate) -> Result<Rate4> {
    vigencia_em(data)?
        .redutor_cbs
        .ok_or(Erro::RedutorNaoPublicado(data))
}
