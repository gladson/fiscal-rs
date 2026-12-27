use std::fmt;

use fiscal_core::FiscalDate;
use fiscal_core::newtypes::Rate4;
use thiserror::Error;

/// Cada parcela calculada em separado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tributo {
    /// IBS da unidade federada.
    IbsUf,
    /// IBS do município.
    IbsMun,
    /// CBS.
    Cbs,
}

impl fmt::Display for Tributo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::IbsUf => "IBS da UF",
            Self::IbsMun => "IBS do município",
            Self::Cbs => "CBS",
        })
    }
}

/// Por que o cálculo foi recusado.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum Erro {
    /// A data está fora da tabela de vigência.
    #[error("não há alíquotas cadastradas para {0}")]
    DataSemVigencia(FiscalDate),

    /// A data está na tabela, mas falta a norma que fixa a alíquota.
    #[error("a alíquota de {tributo} para {data} ainda não foi publicada")]
    AliquotaNaoPublicada {
        /// Tributo sem alíquota.
        tributo: Tributo,
        /// Data pedida.
        data: FiscalDate,
    },

    /// Não há redutor de compras governamentais publicado para a data.
    #[error("não há redutor da CBS publicado para {0}")]
    RedutorNaoPublicado(FiscalDate),

    /// O percentual não está entre 0% e 100%.
    #[error("{campo} de {tributo} deve ficar entre 0% e 100%, veio {valor}%")]
    PercentualInvalido {
        /// Tributo do percentual.
        tributo: Tributo,
        /// Nome do parâmetro.
        campo: &'static str,
        /// Valor recebido.
        valor: Rate4,
    },

    /// A base de cálculo é negativa.
    #[error("a base de cálculo não pode ser negativa")]
    BaseNegativa,

    /// O valor não cabe no leiaute dos documentos.
    #[error("{0} passa do maior valor aceito nos documentos")]
    ValorExcedido(&'static str),
}

/// Resultado das operações deste crate.
pub type Result<T> = std::result::Result<T, Erro>;
