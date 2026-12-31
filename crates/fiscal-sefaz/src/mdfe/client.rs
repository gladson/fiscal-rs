//! Cliente assíncrono mTLS/SOAP 1.2 para os 6 serviços SVRS do MDF-e 3.00.

use std::fmt;
use std::time::Duration;

use fiscal_core::FiscalError;
use fiscal_core::types::SefazEnvironment;
use fiscal_mdfe::{
    EvAlteracaoPagtoServMdfe, EvCancMdfe, EvConfirmaServMdfe, EvEncMdfe, EvIncCondutorMdfe,
    EvIncDfeMdfe, EvPagtoOperMdfe, MdfeEventoHeader, build_alteracao_pagamento_mdfe_xml,
    build_cancelamento_mdfe_xml, build_confirmacao_servico_mdfe_xml, build_encerramento_mdfe_xml,
    build_inclusao_condutor_mdfe_xml, build_inclusao_dfe_mdfe_xml,
    build_pagamento_operacao_mdfe_xml, sign_mdfe_event_xml,
};
use reqwest::{Client, Identity};

use super::MdfeService;
use super::requests::{
    MdfeDistDFeQuery, build_mdfe_cons_nao_enc_request, build_mdfe_consulta_request,
    build_mdfe_dist_dfe_request, build_mdfe_soap_envelope, build_mdfe_soap_recepcao_sinc_envelope,
    build_mdfe_status_request, build_soap_action,
};
use super::responses::{
    MdfeConsultaResponse, MdfeDistDFeResponse, MdfeEventoResponse, MdfeNaoEncResponse,
    MdfeRecepcaoResponse, MdfeStatusResponse, parse_mdfe_cons_nao_enc_response,
    parse_mdfe_consulta_response, parse_mdfe_dist_dfe_response, parse_mdfe_evento_response,
    parse_mdfe_recepcao_response, parse_mdfe_status_response,
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(90);

/// Cliente assíncrono mTLS para os Web Services SVRS do MDF-e 3.00.
///
/// Reutiliza a mesma infraestrutura `reqwest` + `rustls` (provider `ring`) e
/// carregamento PFX de [`crate::client::SefazClient`], com suporte opcional a
/// `endpoint_override` para testes com servidor HTTP/SOAP mock local.
pub struct MdfeClient {
    http: Client,
    private_key: String,
    certificate: String,
    endpoint_override: Option<String>,
}

impl fmt::Debug for MdfeClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MdfeClient")
            .field("endpoint_override", &self.endpoint_override)
            .finish()
    }
}

impl MdfeClient {
    /// Cria um novo cliente MDF-e a partir de um certificado digital A1 (PFX/PKCS#12).
    ///
    /// # Errors
    ///
    /// Retorna [`FiscalError::Certificate`] se o PFX ou a senha forem inválidos,
    /// ou [`FiscalError::Network`] se o cliente HTTP não puder ser inicializado.
    pub fn new(pfx_buffer: &[u8], passphrase: &str) -> Result<Self, FiscalError> {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();

        let cert_data = fiscal_crypto::certificate::load_certificate(pfx_buffer, passphrase)?;
        let identity = Identity::from_pem(
            format!("{}\n{}", cert_data.private_key, cert_data.certificate).as_bytes(),
        )
        .map_err(|e| FiscalError::Certificate(format!("Falha ao montar identidade PFX: {e}")))?;

        let http = Client::builder()
            .use_rustls_tls()
            .identity(identity)
            .danger_accept_invalid_certs(true)
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .build()
            .map_err(|e| FiscalError::Network(format!("Falha ao criar cliente HTTP: {e}")))?;

        Ok(Self {
            http,
            private_key: cert_data.private_key,
            certificate: cert_data.certificate,
            endpoint_override: None,
        })
    }

    /// Define uma URL base (ou endpoint completo `.asmx`) para substituir os
    /// endpoints oficiais da SVRS — útil em testes determinísticos com servidor mock.
    pub fn with_endpoint_override(mut self, endpoint: impl Into<String>) -> Self {
        self.endpoint_override = Some(endpoint.into());
        self
    }

    /// Serviço `MDFeRecepcaoSinc` (`3.00`) — envia `<MDFe>` assinado compactado em
    /// GZip + Base64 dentro de `<mdfeDadosMsg>` e retorna `<retMDFe>` + `<protMDFe>`.
    ///
    /// # Errors
    ///
    /// Retorna erro em caso de falha na compactação, rede ou parsing da resposta.
    pub async fn recepcao_sinc(
        &self,
        signed_mdfe_xml: &str,
        environment: SefazEnvironment,
    ) -> Result<MdfeRecepcaoResponse, FiscalError> {
        let envelope = build_mdfe_soap_recepcao_sinc_envelope(signed_mdfe_xml)?;
        let raw = self
            .post_soap(MdfeService::RecepcaoSinc, environment, envelope)
            .await?;
        parse_mdfe_recepcao_response(&raw, Some(signed_mdfe_xml.to_string()))
    }

    /// Serviço `MDFeRecepcaoEvento` (`3.00`) — envia `<eventoMDFe>` para a SVRS.
    ///
    /// Se `event_xml` ainda não contiver `<Signature`, assina automaticamente
    /// com RSA-SHA1 usando o certificado configurado no cliente.
    ///
    /// # Errors
    ///
    /// Retorna erro em caso de falha de assinatura, UF inválida, rede ou parsing.
    pub async fn recepcao_evento(
        &self,
        event_xml: &str,
        uf: &str,
        environment: SefazEnvironment,
    ) -> Result<MdfeEventoResponse, FiscalError> {
        let signed = if event_xml.contains("<Signature") {
            event_xml.to_string()
        } else {
            sign_mdfe_event_xml(event_xml, &self.private_key, &self.certificate)?
        };
        let envelope = build_mdfe_soap_envelope(MdfeService::RecepcaoEvento, uf, &signed)?;
        let raw = self
            .post_soap(MdfeService::RecepcaoEvento, environment, envelope)
            .await?;
        parse_mdfe_evento_response(&raw, signed)
    }

    /// Evento `110111` — Cancelamento do MDF-e.
    pub async fn cancelar(
        &self,
        header: MdfeEventoHeader,
        ev: EvCancMdfe,
        uf: &str,
        environment: SefazEnvironment,
    ) -> Result<MdfeEventoResponse, FiscalError> {
        let xml = build_cancelamento_mdfe_xml(header, ev)?;
        self.recepcao_evento(&xml, uf, environment).await
    }

    /// Evento `110112` — Encerramento do MDF-e.
    pub async fn encerrar(
        &self,
        header: MdfeEventoHeader,
        ev: EvEncMdfe,
        uf: &str,
        environment: SefazEnvironment,
    ) -> Result<MdfeEventoResponse, FiscalError> {
        let xml = build_encerramento_mdfe_xml(header, ev)?;
        self.recepcao_evento(&xml, uf, environment).await
    }

    /// Evento `110114` — Inclusão de Condutor.
    pub async fn incluir_condutor(
        &self,
        header: MdfeEventoHeader,
        ev: EvIncCondutorMdfe,
        uf: &str,
        environment: SefazEnvironment,
    ) -> Result<MdfeEventoResponse, FiscalError> {
        let xml = build_inclusao_condutor_mdfe_xml(header, ev)?;
        self.recepcao_evento(&xml, uf, environment).await
    }

    /// Evento `110115` — Inclusão de DF-e.
    pub async fn incluir_dfe(
        &self,
        header: MdfeEventoHeader,
        ev: EvIncDfeMdfe,
        uf: &str,
        environment: SefazEnvironment,
    ) -> Result<MdfeEventoResponse, FiscalError> {
        let xml = build_inclusao_dfe_mdfe_xml(header, ev)?;
        self.recepcao_evento(&xml, uf, environment).await
    }

    /// Evento `110116` — Pagamento Operação de Transporte.
    pub async fn pagamento_operacao(
        &self,
        header: MdfeEventoHeader,
        ev: EvPagtoOperMdfe,
        uf: &str,
        environment: SefazEnvironment,
    ) -> Result<MdfeEventoResponse, FiscalError> {
        let xml = build_pagamento_operacao_mdfe_xml(header, ev)?;
        self.recepcao_evento(&xml, uf, environment).await
    }

    /// Evento `110117` — Confirmação do Serviço de Transporte.
    pub async fn confirmacao_servico(
        &self,
        header: MdfeEventoHeader,
        ev: EvConfirmaServMdfe,
        uf: &str,
        environment: SefazEnvironment,
    ) -> Result<MdfeEventoResponse, FiscalError> {
        let xml = build_confirmacao_servico_mdfe_xml(header, ev)?;
        self.recepcao_evento(&xml, uf, environment).await
    }

    /// Evento `110118` — Alteração do Pagamento do Serviço.
    pub async fn alteracao_pagamento(
        &self,
        header: MdfeEventoHeader,
        ev: EvAlteracaoPagtoServMdfe,
        uf: &str,
        environment: SefazEnvironment,
    ) -> Result<MdfeEventoResponse, FiscalError> {
        let xml = build_alteracao_pagamento_mdfe_xml(header, ev)?;
        self.recepcao_evento(&xml, uf, environment).await
    }

    /// Serviço `MDFeConsulta` (`3.00`) — consulta a situação atual do MDF-e por chave.
    pub async fn consultar(
        &self,
        ch_mdfe: &str,
        uf: &str,
        environment: SefazEnvironment,
    ) -> Result<MdfeConsultaResponse, FiscalError> {
        let req = build_mdfe_consulta_request(ch_mdfe, environment)?;
        let envelope = build_mdfe_soap_envelope(MdfeService::Consulta, uf, &req)?;
        let raw = self
            .post_soap(MdfeService::Consulta, environment, envelope)
            .await?;
        parse_mdfe_consulta_response(&raw)
    }

    /// Serviço `MDFeStatusServico` (`3.00`) — consulta o status do serviço SVRS.
    pub async fn status_servico(
        &self,
        uf: &str,
        environment: SefazEnvironment,
    ) -> Result<MdfeStatusResponse, FiscalError> {
        let req = build_mdfe_status_request(environment);
        let envelope = build_mdfe_soap_envelope(MdfeService::StatusServico, uf, &req)?;
        let raw = self
            .post_soap(MdfeService::StatusServico, environment, envelope)
            .await?;
        parse_mdfe_status_response(&raw)
    }

    /// Serviço `MDFeConsNaoEnc` (`3.00`) — consulta MDF-es não encerrados para um CNPJ ou CPF.
    pub async fn consultar_nao_encerrados(
        &self,
        tax_id: &str,
        uf: &str,
        environment: SefazEnvironment,
    ) -> Result<MdfeNaoEncResponse, FiscalError> {
        let req = build_mdfe_cons_nao_enc_request(tax_id, environment)?;
        let envelope = build_mdfe_soap_envelope(MdfeService::ConsNaoEnc, uf, &req)?;
        let raw = self
            .post_soap(MdfeService::ConsNaoEnc, environment, envelope)
            .await?;
        parse_mdfe_cons_nao_enc_response(&raw)
    }

    /// Serviço `MDFeDistribuicaoDFe` (`1.00`) — consulta documentos destinados por
    /// `ultNSU`, `NSU` específico ou chave de acesso, já descompactando `<docZip>`.
    pub async fn distribuicao_dfe(
        &self,
        tax_id: &str,
        query: &MdfeDistDFeQuery,
        uf: &str,
        environment: SefazEnvironment,
    ) -> Result<MdfeDistDFeResponse, FiscalError> {
        let req = build_mdfe_dist_dfe_request(tax_id, query, environment)?;
        let envelope = build_mdfe_soap_envelope(MdfeService::DistribuicaoDFe, uf, &req)?;
        let raw = self
            .post_soap(MdfeService::DistribuicaoDFe, environment, envelope)
            .await?;
        parse_mdfe_dist_dfe_response(&raw)
    }

    async fn post_soap(
        &self,
        service: MdfeService,
        environment: SefazEnvironment,
        envelope: String,
    ) -> Result<String, FiscalError> {
        let url = service.resolve_url(environment, self.endpoint_override.as_deref());
        let action = build_soap_action(service);
        let content_type = format!("application/soap+xml;charset=utf-8;action=\"{action}\"");

        let response = self
            .http
            .post(&url)
            .header("Content-Type", &content_type)
            .body(envelope)
            .send()
            .await
            .map_err(|e| FiscalError::Network(format!("{e}")))?;

        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|e| FiscalError::Network(format!("Falha ao ler resposta SVRS: {e}")))?;

        if !status.is_success() {
            return Err(FiscalError::Network(format!(
                "SVRS MDF-e retornou HTTP {status}: {body}"
            )));
        }

        Ok(body)
    }
}
