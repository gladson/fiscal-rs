//! NFS-e Via — nota fiscal de serviço de exploração de via (pedágio),
//! leiaute nacional **1.01**.
//!
//! **Experimental:** nada aqui foi validado no Ambiente Nacional da NFS-e
//! Via, nem em produção nem em produção restrita. As rotas e os nomes de
//! campos da API REST (feature `client`) ainda precisam ser confirmados no
//! Swagger. Não use em produção; a API pode mudar entre versões 0.x.
//!
//! O crate cobre só a NFS-e Via; ele não trata da NFS-e Nacional. As regras
//! vêm do Anexo IV (leiautes e regras de negócio), versão 1.00.05.
//!
//! # Exemplo
//!
//! ```
//! use fiscal_nfse_via::{AnoMes, ComponentesChave};
//!
//! let chave = ComponentesChave {
//!     trecho: "0000100".into(),
//!     amb_ger: 1,
//!     cnpj: "11222333000181".parse()?,
//!     numero: 1,
//!     serie: "001".into(),
//!     ano_mes: AnoMes::new(2026, 12)?,
//!     codigo_numerico: 1_234_567,
//! }
//! .gerar()?;
//! assert_eq!(chave.as_str().len(), 50);
//! # Ok::<(), fiscal_nfse_via::ViaError>(())
//! ```

/// Cálculo dos valores da nota.
pub mod calculo;
/// Chave de acesso e identificadores da nota e dos eventos.
pub mod chave;
#[cfg(feature = "client")]
pub mod cliente;
/// CNPJ, numérico e alfanumérico, e CPF.
pub mod documento;
/// Erros do crate.
pub mod error;
/// Eventos da nota: cancelamento, substituição e manifestação do adquirente.
pub mod evento;
mod modulo11;
/// Dados da nota.
pub mod nota;
pub mod regras;
mod xml;

pub use chave::{AnoMes, ChaveAcesso, ComponentesChave, TipoEvento};
pub use documento::{Cnpj, Cpf};
pub use error::{Notificacao, Result, ViaError};
pub use evento::{EventoVia, build_evento_via_xml};
pub use nota::NfseVia;
pub use xml::build_nfse_via_xml;

#[doc = include_str!("../README.md")]
#[cfg(doctest)]
struct ReadmeDoctests;
