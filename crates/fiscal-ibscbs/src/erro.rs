use std::fmt;

use fiscal_core::FiscalDate;
use fiscal_core::newtypes::Rate4;
use thiserror::Error;

use crate::classificacao::Grupo;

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

    /// O CST não está na tabela oficial.
    #[error("o CST {0:?} não existe na tabela do IBS e da CBS")]
    CstInexistente(String),

    /// O cClassTrib não está na tabela oficial.
    #[error("o cClassTrib {0:?} não existe na tabela do IBS e da CBS")]
    ClassificacaoInexistente(String),

    /// O cClassTrib pertence a outro CST.
    #[error("o cClassTrib {c_class_trib} não pertence ao CST {cst}")]
    ClassificacaoIncompativel {
        /// CST informado.
        cst: String,
        /// cClassTrib informado.
        c_class_trib: &'static str,
    },

    /// O cCredPres não está na tabela oficial.
    #[error("o cCredPres {0:?} não existe na tabela do IBS e da CBS")]
    CreditoPresumidoInexistente(String),

    /// O código existe, mas não vale na data.
    #[error("o código {codigo} não está vigente em {data}")]
    ForaDeVigencia {
        /// Código informado.
        codigo: &'static str,
        /// Data pedida.
        data: FiscalDate,
    },

    /// O código exige um grupo que o crate ainda não calcula.
    #[error("o cClassTrib {codigo} exige o grupo {grupo:?}, que o cálculo não cobre")]
    GrupoNaoCalculado {
        /// cClassTrib informado.
        codigo: &'static str,
        /// Grupo exigido.
        grupo: Grupo,
    },

    /// Falta o percentual de diferimento, ou ele veio em um código que não o aceita.
    #[error("o diferimento deve ser informado só se o cClassTrib o exige, veja o {0}")]
    DiferimentoIncompativel(&'static str),

    /// O código usa alíquota fixa, uniforme ou nenhuma, e não a padrão da tabela.
    #[error("o cClassTrib {0} não usa a alíquota padrão, e o cálculo só tem ela")]
    AliquotaForaDaTabela(&'static str),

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

    /// O anexo da NFS-e não traz a fórmula da base para a data.
    #[error("não há fórmula de base de cálculo da NFS-e para {0}")]
    BaseSemFormula(FiscalDate),

    /// O cClassTrib exige tributação regular, e a DPS não a informa.
    #[error("o cClassTrib {0} exige gTribRegular, que falta na DPS")]
    TributacaoRegularAusente(&'static str),

    /// O texto não é o XML de uma NFS-e nacional 1.02.
    #[error("não é uma NFS-e nacional 1.02: {0}")]
    XmlInvalido(String),

    /// O texto não é o XML de uma NF-e ou NFC-e, ou um campo dele não pôde ser lido.
    #[error("não é uma NF-e ou NFC-e legível: {0}")]
    XmlNfeInvalido(String),
    /// Falta no XML um campo que o leiaute exige.
    #[error("falta {0} no XML")]
    CampoAusente(&'static str),

    /// O valor não cabe no leiaute dos documentos.
    #[error("{0} passa do maior valor aceito nos documentos")]
    ValorExcedido(&'static str),

    /// Um campo da nota não é um número no formato do leiaute.
    #[error("{campo} não é um número do leiaute: {valor:?}")]
    NumeroInvalido {
        /// Nome do campo.
        campo: &'static str,
        /// Texto recebido.
        valor: String,
    },

    /// A nota usa um leiaute que não tem os grupos do IBS e da CBS.
    #[error("a nota usa o leiaute PL_009, que não tem IBS nem CBS")]
    LeiauteSemIbsCbs,

    /// O `fiscal-core` não conseguiu gerar a nota.
    #[error("a nota não pôde ser gerada: {0}")]
    NotaInvalida(String),

    /// O cClassTrib de um catálogo dinâmico pertence a outro CST.
    #[error("o cClassTrib {c_class_trib} não pertence ao CST {cst}")]
    CatalogoClassificacaoIncompativel {
        /// CST informado.
        cst: String,
        /// cClassTrib informado.
        c_class_trib: String,
    },

    /// O código de um catálogo dinâmico existe, mas não vale na data.
    #[error("o código {codigo} não está vigente em {data}")]
    CatalogoForaDeVigencia {
        /// Código informado.
        codigo: String,
        /// Data pedida.
        data: FiscalDate,
    },

    /// O indicador de local de operação (`cIndOp`) não existe na tabela.
    #[error("o cIndOp {0:?} não existe na tabela de indicadores de operação")]
    IndicadorOperacaoInexistente(String),

    /// O JSON da API SVRS Conformidade Fácil (CFF) é inválido.
    #[error("JSON CFF inválido: {0}")]
    JsonCffInvalido(String),

    /// A redução da base de cálculo é negativa ou maior que a própria base.
    #[error("redução da base de cálculo de {tributo} inválida ({campo})")]
    ReducaoBaseInvalida {
        /// Tributo afetado.
        tributo: Tributo,
        /// Campo informado (`vRedBCIBS` ou `vRedBCCBS`).
        campo: &'static str,
    },

    /// Devolução de tributo (`gDevTrib`) inválida ou não permitida no contexto.
    #[error("devolução de tributo inválida: {0}")]
    DevolucaoInvalida(String),

    /// Parâmetro de crédito presumido inválido ou incompatível com a tabela/contexto.
    #[error("crédito presumido inválido: {0}")]
    CreditoPresumidoInvalido(String),

    /// A quantidade tributável é negativa.
    #[error("a quantidade tributável não pode ser negativa")]
    QuantidadeNegativa,

    /// Alíquota ad rem negativa.
    #[error("a alíquota ad rem de {0} não pode ser negativa")]
    AliquotaAdRemNegativa(Tributo),

    /// Parâmetros inválidos para cálculo do Imposto Seletivo.
    #[error("Imposto Seletivo inválido: {0}")]
    ImpostoSeletivoInvalido(String),
}

/// Resultado das operações deste crate.
pub type Result<T> = std::result::Result<T, Erro>;
