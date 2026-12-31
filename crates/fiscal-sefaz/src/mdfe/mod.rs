//! Integração com os 6 Web Services oficiais da SVRS para o **MDF-e 3.00**
//! (autorizador único nacional para todas as 27 UFs).
//!
//! Serviços suportados:
//! 1. `MDFeRecepcaoSinc` (`3.00`) — envio síncrono GZip + Base64
//! 2. `MDFeRecepcaoEvento` (`3.00`) — recepção dos 7 eventos oficiais
//! 3. `MDFeConsulta` (`3.00`) — consulta de situação (`<consSitMDFe>`)
//! 4. `MDFeStatusServico` (`3.00`) — status do serviço (`<consStatServMDFe>`)
//! 5. `MDFeConsNaoEnc` (`3.00`) — consulta de MDF-es não encerrados (`<consMDFeNaoEnc>`)
//! 6. `MDFeDistribuicaoDFe` (`1.00`) — distribuição de DF-e (`<distDFeInt>`)

#[cfg(feature = "client")]
mod client;
mod requests;
mod responses;

use fiscal_core::types::SefazEnvironment;

#[cfg(feature = "client")]
pub use client::MdfeClient;
pub use requests::{
    MdfeDistDFeQuery, build_mdfe_cons_nao_enc_request, build_mdfe_consulta_request,
    build_mdfe_dist_dfe_request, build_mdfe_soap_envelope, build_mdfe_soap_recepcao_sinc_envelope,
    build_mdfe_status_request,
};
pub use responses::{
    MdfeConsultaResponse, MdfeDistDFeDoc, MdfeDistDFeResponse, MdfeEventoResponse, MdfeNaoEncItem,
    MdfeNaoEncResponse, MdfeProcEventoResumo, MdfeProtocolInfo, MdfeRecepcaoResponse,
    MdfeStatusResponse, parse_mdfe_cons_nao_enc_response, parse_mdfe_consulta_response,
    parse_mdfe_dist_dfe_response, parse_mdfe_evento_response, parse_mdfe_recepcao_response,
    parse_mdfe_status_response,
};

/// Serviços ativos do MDF-e 3.00 no autorizador único SVRS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MdfeService {
    /// `MDFeRecepcaoSinc` (`3.00`).
    RecepcaoSinc,
    /// `MDFeRecepcaoEvento` (`3.00`).
    RecepcaoEvento,
    /// `MDFeConsulta` (`3.00`).
    Consulta,
    /// `MDFeStatusServico` (`3.00`).
    StatusServico,
    /// `MDFeConsNaoEnc` (`3.00`).
    ConsNaoEnc,
    /// `MDFeDistribuicaoDFe` (`1.00`).
    DistribuicaoDFe,
}

/// Metadados SOAP/WSDL de um serviço MDF-e na SVRS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MdfeServiceMeta {
    /// Nome do serviço WSDL (usado no namespace e caminho).
    pub service: &'static str,
    /// Operação SOAP (`action`).
    pub action: &'static str,
    /// Versão do serviço (`3.00` ou `1.00`).
    pub version: &'static str,
    /// Indica se o envelope SOAP 1.2 inclui `<mdfeCabecMsg>` no cabeçalho.
    pub include_header: bool,
}

impl MdfeService {
    /// Retorna os metadados SOAP/WSDL oficiais do serviço.
    pub const fn meta(self) -> MdfeServiceMeta {
        match self {
            Self::RecepcaoSinc => MdfeServiceMeta {
                service: "MDFeRecepcaoSinc",
                action: "mdfeRecepcao",
                version: "3.00",
                include_header: false,
            },
            Self::RecepcaoEvento => MdfeServiceMeta {
                service: "MDFeRecepcaoEvento",
                action: "mdfeRecepcaoEvento",
                version: "3.00",
                include_header: true,
            },
            Self::Consulta => MdfeServiceMeta {
                service: "MDFeConsulta",
                action: "mdfeConsultaMDF",
                version: "3.00",
                include_header: true,
            },
            Self::StatusServico => MdfeServiceMeta {
                service: "MDFeStatusServico",
                action: "mdfeStatusServicoMDF",
                version: "3.00",
                include_header: true,
            },
            Self::ConsNaoEnc => MdfeServiceMeta {
                service: "MDFeConsNaoEnc",
                action: "mdfeConsNaoEnc",
                version: "3.00",
                include_header: true,
            },
            Self::DistribuicaoDFe => MdfeServiceMeta {
                service: "MDFeDistribuicaoDFe",
                action: "mdfeDistDFeInteresse",
                version: "1.00",
                include_header: true,
            },
        }
    }

    /// Retorna o endpoint oficial SVRS para o ambiente informado.
    pub const fn url(self, environment: SefazEnvironment) -> &'static str {
        let is_prod = matches!(environment, SefazEnvironment::Production);
        match (self, is_prod) {
            (Self::RecepcaoSinc, true) => {
                "https://mdfe.svrs.rs.gov.br/ws/MDFeRecepcaoSinc/MDFeRecepcaoSinc.asmx"
            }
            (Self::RecepcaoSinc, false) => {
                "https://mdfe-homologacao.svrs.rs.gov.br/ws/MDFeRecepcaoSinc/MDFeRecepcaoSinc.asmx"
            }
            (Self::RecepcaoEvento, true) => {
                "https://mdfe.svrs.rs.gov.br/ws/MDFeRecepcaoEvento/MDFeRecepcaoEvento.asmx"
            }
            (Self::RecepcaoEvento, false) => {
                "https://mdfe-homologacao.svrs.rs.gov.br/ws/MDFeRecepcaoEvento/MDFeRecepcaoEvento.asmx"
            }
            (Self::Consulta, true) => {
                "https://mdfe.svrs.rs.gov.br/ws/MDFeConsulta/MDFeConsulta.asmx"
            }
            (Self::Consulta, false) => {
                "https://mdfe-homologacao.svrs.rs.gov.br/ws/MDFeConsulta/MDFeConsulta.asmx"
            }
            (Self::StatusServico, true) => {
                "https://mdfe.svrs.rs.gov.br/ws/MDFeStatusServico/MDFeStatusServico.asmx"
            }
            (Self::StatusServico, false) => {
                "https://mdfe-homologacao.svrs.rs.gov.br/ws/MDFeStatusServico/MDFeStatusServico.asmx"
            }
            (Self::ConsNaoEnc, true) => {
                "https://mdfe.svrs.rs.gov.br/ws/MDFeConsNaoEnc/MDFeConsNaoEnc.asmx"
            }
            (Self::ConsNaoEnc, false) => {
                "https://mdfe-homologacao.svrs.rs.gov.br/ws/MDFeConsNaoEnc/MDFeConsNaoEnc.asmx"
            }
            (Self::DistribuicaoDFe, true) => {
                "https://mdfe.svrs.rs.gov.br/ws/MDFeDistribuicaoDFe/MDFeDistribuicaoDFe.asmx"
            }
            (Self::DistribuicaoDFe, false) => {
                "https://mdfe-homologacao.svrs.rs.gov.br/ws/MDFeDistribuicaoDFe/MDFeDistribuicaoDFe.asmx"
            }
        }
    }

    /// Resolve a URL final considerando eventual `endpoint_override` (útil em testes mock).
    pub fn resolve_url(self, environment: SefazEnvironment, override_base: Option<&str>) -> String {
        match override_base {
            Some(base) => {
                let trimmed = base.trim_end_matches('/');
                if trimmed.ends_with(".asmx") {
                    trimmed.to_string()
                } else {
                    let svc = self.meta().service;
                    format!("{trimmed}/ws/{svc}/{svc}.asmx")
                }
            }
            None => self.url(environment).to_string(),
        }
    }
}
