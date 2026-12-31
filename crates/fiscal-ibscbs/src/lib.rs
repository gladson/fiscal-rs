//! Cálculo do IBS e da CBS para documentos fiscais eletrônicos.
//!
//! **Experimental:** a API pode mudar entre versões 0.x.
//!
//! O crate só faz contas: não acessa a rede, não gera XML e não usa ponto
//! flutuante. Dinheiro vai em centavos ([`Cents`](fiscal_core::newtypes::Cents))
//! e percentual com quatro casas ([`Rate4`](fiscal_core::newtypes::Rate4)):
//! `Rate4(104_000)` é 10,4%.
//!
//! - [`vigencia`]: que alíquota vale em cada data, com a fonte oficial.
//! - [`calculo`]: alíquota efetiva, diferimento, valor do tributo e totais.
//! - [`classificacao`]: tabelas oficiais de CST, cClassTrib e cCredPres.
//! - [`adaptadores`]: converte o resultado para os campos de cada documento.
//! - [`conferencia`]: aponta as regras de validação que a nota não cumpre.
//! - [`nfse`]: prévia e conferência da NFS-e nacional 1.02.
//!
//! A base de cálculo é informada por quem chama. Só a da NFS-e nacional tem a
//! fórmula aqui, em [`nfse::Operacao::base`].

pub mod adaptadores;
pub mod calculo;
pub mod classificacao;
pub mod conferencia;
/// Erros do crate.
pub mod erro;
pub mod imposto_seletivo;
pub mod monofasia;
pub mod nfse;
pub mod vigencia;

pub use calculo::{
    CredPresCalculado, Item, ItemCalculado, Parametros, ParametrosCredPres, ParametrosTribRegular,
    ParcelaCredPres, Totais, TribCompraGovCalculado, TribRegularCalculado, TributoCalculado,
    totalizar, totalizar_com_monofasia,
};
pub use classificacao::{
    Anexo, CatalogoTributario, CompraGovernamental, ContextoOperacao, EnteGovernamental,
    IndicadorOperacao, PercentualCredPres, TipoCodigoAnexo, classificar, credito_presumido,
    indicador_operacao,
};
pub use conferencia::{
    Divergencia, conferir_campos_nfe, conferir_nfe, conferir_nfe_xml, conferir_valor_total_nfe,
};
pub use erro::{Erro, Result, Tributo};
pub use imposto_seletivo::{
    ImpostoSeletivoCalculado, ItemImpostoSeletivo, TotaisImpostoSeletivo, totalizar_is,
};
pub use monofasia::{
    DiferimentoMonofasico, DiferimentoMonofasicoCalculado, ItemMonofasico, ItemMonofasicoCalculado,
    ParcelaMonofasica, ParcelaMonofasicaCalculada, Quantidade4, TotaisMonofasia,
    totalizar_monofasia,
};
pub use vigencia::{Aliquotas, Vigencia, vigencia_em};

#[doc = include_str!("../README.md")]
#[cfg(doctest)]
struct ReadmeDoctests;
