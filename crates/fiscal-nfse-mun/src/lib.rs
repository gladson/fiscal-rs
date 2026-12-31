//! # fiscal-nfse-mun
//!
//! NFS-e **municipal** — municípios que operam via padrão ABRASF (`1.00` a `2.04`),
//! sistemas próprios (São Paulo PMSP) ou leiaute DPS Nacional em endpoint
//! municipal próprio (Simpliss).
//!
//! Arquitetura:
//! - [`model`]: modelo comum sem ponto flutuante (`i64` centavos)
//! - [`capabilities`]: capacidades e autenticação suportadas por provedor
//! - [`provider`]: trait [`MunicipalProvider`] e contexto [`ProviderCtx`]
//! - [`catalog`]: catálogo declarativo IBGE → [`catalog::DestinoNfse`]
//! - [`abrasf`]: motor ABRASF parametrizável por [`abrasf::AbrasfProfile`]
//! - [`abrasf::elotech`]: dialeto da EloTech sobre o mesmo motor
//! - [`saopaulo`]: provedor PMSP v1/v2

pub mod abrasf;
pub mod capabilities;
pub mod catalog;
pub mod error;
pub mod model;
pub mod provider;
pub mod saopaulo;

#[cfg(feature = "client")]
pub mod providers;
#[cfg(feature = "client")]
pub mod registry;

pub use capabilities::{AutenticacaoSuportada, ProviderCapabilities};
pub use catalog::{
    DestinoNfse, InfoMunicipio, MunicipalBinding, NacionalMunicipalBinding,
    listar_municipios_mapeados, obter_info_municipio, resolve_municipio,
};
pub use error::{MunError, Result};
pub use model::*;
pub use provider::{CredenciaisProvedor, ProviderCtx};

#[cfg(feature = "client")]
pub use provider::MunicipalProvider;
#[cfg(feature = "client")]
pub use registry::{is_municipal, national_layout_endpoint, resolve, resolve_por_nome};
