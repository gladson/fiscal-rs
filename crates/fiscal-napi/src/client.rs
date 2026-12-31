use napi::bindgen_prelude::Buffer;
use napi_derive::napi;

use fiscal_core::types::SefazEnvironment;

#[napi]
pub struct SefazClient {
    inner: fiscal_sefaz::client::SefazClient,
}

#[napi]
impl SefazClient {
    /// Check SEFAZ operational status (`NFeStatusServico4`).
    ///
    /// Builds the `<consStatServ>` request, sends it, and parses the
    /// `<retConsStatServ>` response.
    ///
    /// # Errors
    ///
    /// Returns `FiscalError::InvalidStateCode` if `uf` is invalid.
    /// Returns `FiscalError::Network` on transport failure.
    /// Returns `FiscalError::XmlParsing` if the response is malformed.
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn status(&self, uf: String, environment: String) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .status(&uf, sefaz_environment)
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Submit a signed NF-e for authorization (`NFeAutorizacao4`).
    ///
    /// The `signed_xml` must already be signed with `fiscal_crypto::sign_xml`.
    /// Uses synchronous processing (`indSinc=1`) for a single document.
    ///
    /// # Errors
    ///
    /// Returns `FiscalError::Network` on transport failure.
    /// Returns `FiscalError::XmlParsing` if the response is malformed.
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn authorize(
        &self,
        uf: String,
        environment: String,
        signed_xml: String,
        lot_id: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .authorize(&uf, sefaz_environment, &signed_xml, &lot_id)
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Submit a signed NF-e for authorization with gzip compression.
    ///
    /// Same as `SefazClient::authorize` but compresses the XML with gzip and uses
    /// `<nfeDadosMsgZip>` in the SOAP envelope, matching PHP sped-nfe's
    /// `$compactar = true` mode.
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn authorize_compressed(
        &self,
        uf: String,
        environment: String,
        signed_xml: String,
        lot_id: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .authorize_compressed(&uf, sefaz_environment, &signed_xml, &lot_id)
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Submit a signed NFC-e (model 65) for authorization.
    ///
    /// Same as `SefazClient::authorize` but routes to the NFC-e endpoint.
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn authorize_nfce(
        &self,
        uf: String,
        environment: String,
        signed_xml: String,
        lot_id: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .authorize_nfce(&uf, sefaz_environment, &signed_xml, &lot_id)
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Submit a signed NFC-e (model 65) for authorization with gzip compression.
    ///
    /// Same as `SefazClient::authorize_nfce` but compresses the XML with gzip.
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn authorize_nfce_compressed(
        &self,
        uf: String,
        environment: String,
        signed_xml: String,
        lot_id: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .authorize_nfce_compressed(&uf, sefaz_environment, &signed_xml, &lot_id)
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Query batch processing result by receipt number (`NFeRetAutorizacao4`).
    ///
    /// Used after asynchronous authorization (`indSinc=0`) to poll for
    /// the result.
    ///
    /// # Errors
    ///
    /// Returns `FiscalError::Network` on transport failure.
    /// Returns `FiscalError::XmlParsing` if the response is malformed.
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn consult_receipt(
        &self,
        uf: String,
        environment: String,
        receipt: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .consult_receipt(&uf, sefaz_environment, &receipt)
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Consult an NF-e by its 44-digit access key (`NFeConsultaProtocolo4`).
    ///
    /// Returns the current status, protocol number, and authorization
    /// timestamp for an existing NF-e.
    ///
    /// # Errors
    ///
    /// Returns `FiscalError::Network` on transport failure.
    /// Returns `FiscalError::XmlParsing` if the response is malformed.
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn consult(
        &self,
        uf: String,
        environment: String,
        access_key: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .consult(&uf, sefaz_environment, &access_key)
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Consulta a situação completa de uma NF-e pela chave de acesso (`NFeConsultaProtocolo4`),
    /// incluindo o protocolo e todos os eventos vinculados.
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn consult_situation(
        &self,
        uf: String,
        environment: String,
        access_key: String,
    ) -> napi::Result<serde_json::Value> {
        validate_access_key_napi(&access_key)?;
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .consult_situation(&uf, sefaz_environment, &access_key)
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Envia pedido de inutilização assinado (`NFeInutilizacao4`) e retorna a resposta
    /// estruturada (`InutilizacaoResponse`).
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn inutilize_parsed(
        &self,
        uf: String,
        environment: String,
        signed_inut_xml: String,
    ) -> napi::Result<serde_json::Value> {
        if signed_inut_xml.trim().is_empty() {
            return Err(napi::Error::from_reason(
                "signedInutXml não pode ser vazio".to_string(),
            ));
        }
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .inutilize_parsed(&uf, sefaz_environment, &signed_inut_xml)
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Envia NF-e assinada para autorização em contingência SVC-AN ou SVC-RS.
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn authorize_contingency(
        &self,
        issuer_uf: String,
        environment: String,
        signed_xml: String,
        lot_id: String,
    ) -> napi::Result<serde_json::Value> {
        if signed_xml.trim().is_empty() {
            return Err(napi::Error::from_reason(
                "signedXml não pode ser vazio".to_string(),
            ));
        }
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .authorize_contingency(&issuer_uf, sefaz_environment, &signed_xml, &lot_id)
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Envia lote assíncrono de NF-e assinadas (`NFeAutorizacao4`, `indSinc=0`, 1 a 50 notas).
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn authorize_batch(
        &self,
        uf: String,
        environment: String,
        signed_xmls: Vec<String>,
        lot_id: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .authorize_batch(&uf, sefaz_environment, &signed_xmls, &lot_id)
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Envia lote assíncrono de NF-e assinadas com compactação GZip (`<nfeDadosMsgZip>`).
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn authorize_batch_compressed(
        &self,
        uf: String,
        environment: String,
        signed_xmls: Vec<String>,
        lot_id: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .authorize_batch_compressed(&uf, sefaz_environment, &signed_xmls, &lot_id)
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Envia lote assíncrono de NFC-e (modelo 65) assinadas (`NFeAutorizacao4`, `indSinc=0`).
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn authorize_batch_nfce(
        &self,
        uf: String,
        environment: String,
        signed_xmls: Vec<String>,
        lot_id: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .authorize_batch_nfce(&uf, sefaz_environment, &signed_xmls, &lot_id)
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn ator_interessado(
        &self,
        environment: String,
        access_key: String,
        tp_autor: u32,
        ver_aplic: String,
        authorized_cnpj: Option<String>,
        authorized_cpf: Option<String>,
        tp_autorizacao: u32,
        issuer_uf: String,
        seq: u32,
        tax_id: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .ator_interessado(
                sefaz_environment,
                &access_key,
                tp_autor as u8,
                &ver_aplic,
                authorized_cnpj.as_deref(),
                authorized_cpf.as_deref(),
                tp_autorizacao as u8,
                &issuer_uf,
                seq,
                &tax_id,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn comprovante_entrega(
        &self,
        environment: String,
        access_key: String,
        ver_aplic: String,
        delivery_date: String,
        doc_number: String,
        name: String,
        lat: Option<String>,
        long: Option<String>,
        hash: String,
        hash_date: String,
        issuer_uf: String,
        seq: u32,
        tax_id: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .comprovante_entrega(
                sefaz_environment,
                &access_key,
                &ver_aplic,
                &delivery_date,
                &doc_number,
                &name,
                lat.as_deref(),
                long.as_deref(),
                &hash,
                &hash_date,
                &issuer_uf,
                seq,
                &tax_id,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn cancel_comprovante_entrega(
        &self,
        environment: String,
        access_key: String,
        ver_aplic: String,
        event_protocol: String,
        issuer_uf: String,
        seq: u32,
        tax_id: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .cancel_comprovante_entrega(
                sefaz_environment,
                &access_key,
                &ver_aplic,
                &event_protocol,
                &issuer_uf,
                seq,
                &tax_id,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn insucesso_entrega(
        &self,
        environment: String,
        access_key: String,
        ver_aplic: String,
        attempt_date: String,
        attempt_number: Option<u32>,
        reason_type: u32,
        reason_justification: Option<String>,
        lat: Option<String>,
        long: Option<String>,
        hash: String,
        hash_date: String,
        issuer_uf: String,
        seq: u32,
        tax_id: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .insucesso_entrega(
                sefaz_environment,
                &access_key,
                &ver_aplic,
                &attempt_date,
                attempt_number,
                reason_type as u8,
                reason_justification.as_deref(),
                lat.as_deref(),
                long.as_deref(),
                &hash,
                &hash_date,
                &issuer_uf,
                seq,
                &tax_id,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn cancel_insucesso_entrega(
        &self,
        environment: String,
        access_key: String,
        ver_aplic: String,
        event_protocol: String,
        issuer_uf: String,
        seq: u32,
        tax_id: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .cancel_insucesso_entrega(
                sefaz_environment,
                &access_key,
                &ver_aplic,
                &event_protocol,
                &issuer_uf,
                seq,
                &tax_id,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn cancel_prorrogacao(
        &self,
        uf: String,
        environment: String,
        access_key: String,
        protocol: String,
        second_term: bool,
        seq: u32,
        tax_id: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .cancel_prorrogacao(
                &uf,
                sefaz_environment,
                &access_key,
                &protocol,
                second_term,
                seq,
                &tax_id,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Cancel a previously authorized NF-e (`RecepcaoEvento4`, tpEvento=110111).
    ///
    /// # Arguments
    ///
    /// * `access_key` — 44-digit access key of the NF-e to cancel.
    /// * `protocol` — protocol number from the authorization response.
    /// * `justification` — reason for cancellation (min 15 characters).
    /// * `tax_id` — CNPJ or CPF of the issuer.
    ///
    /// # Errors
    ///
    /// Returns `FiscalError::Network` on transport failure.
    /// Returns `FiscalError::XmlParsing` if the response is malformed.
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn cancel(
        &self,
        uf: String,
        environment: String,
        access_key: String,
        protocol: String,
        justification: String,
        tax_id: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .cancel(
                &uf,
                sefaz_environment,
                &access_key,
                &protocol,
                &justification,
                &tax_id,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Send a Carta de Correcao / CCe (`RecepcaoEvento4`, tpEvento=110110).
    ///
    /// # Arguments
    ///
    /// * `access_key` — 44-digit access key of the NF-e to correct.
    /// * `correction` — correction text describing the change.
    /// * `seq` — event sequence number (increments per correction on same NF-e).
    /// * `tax_id` — CNPJ or CPF of the issuer.
    ///
    /// # Errors
    ///
    /// Returns `FiscalError::Network` on transport failure.
    /// Returns `FiscalError::XmlParsing` if the response is malformed.
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn cce(
        &self,
        uf: String,
        environment: String,
        access_key: String,
        correction: String,
        seq: u32,
        tax_id: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .cce(
                &uf,
                sefaz_environment,
                &access_key,
                &correction,
                seq,
                &tax_id,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Submit an inutilizacao request to void unused number ranges
    /// (`NFeInutilizacao4`).
    ///
    /// The signed `<inutNFe>` XML must be pre-built via
    /// `request_builders::build_inutilizacao_request` and signed with
    /// `fiscal_crypto::sign_xml` before calling this method.
    ///
    /// Returns the raw SEFAZ response XML. Parse it with
    /// `response_parsers` or extract fields manually.
    ///
    /// # Errors
    ///
    /// Returns `FiscalError::Network` on transport failure.
    #[napi]
    pub async fn inutilize(
        &self,
        uf: String,
        environment: String,
        signed_inut_xml: String,
    ) -> napi::Result<String> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        self.inner
            .inutilize(&uf, sefaz_environment, &signed_inut_xml)
            .await
            .map_err(to_napi)
    }

    /// Submit a manifestacao do destinatario event (`RecepcaoEvento4`).
    ///
    /// Routes to the Ambiente Nacional (AN) endpoint. Valid event types:
    /// - `"210200"` — Confirmacao da Operacao
    /// - `"210210"` — Ciencia da Operacao
    /// - `"210220"` — Desconhecimento da Operacao
    /// - `"210240"` — Operacao nao Realizada (requires justification)
    ///
    /// # Errors
    ///
    /// Returns `FiscalError::Network` on transport failure.
    /// Returns `FiscalError::XmlParsing` if the response is malformed.
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn manifest(
        &self,
        environment: String,
        access_key: String,
        event_type: String,
        justification: Option<String>,
        seq: u32,
        tax_id: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .manifest(
                sefaz_environment,
                &access_key,
                &event_type,
                justification.as_deref(),
                seq,
                &tax_id,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Query the distribution of fiscal documents (DF-e) from the national
    /// environment (`NFeDistribuicaoDFe`).
    ///
    /// # Arguments
    ///
    /// * `uf` — State abbreviation of the interested party.
    /// * `tax_id` — CNPJ or CPF of the interested party.
    /// * `nsu` — Optional specific NSU or last NSU to query.
    /// * `access_key` — Optional 44-digit access key for direct lookup.
    ///
    /// # Errors
    ///
    /// Returns `FiscalError::Network` on transport failure.
    /// Returns `FiscalError::XmlParsing` if the response is malformed.
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn dist_dfe(
        &self,
        uf: String,
        environment: String,
        tax_id: String,
        nsu: Option<String>,
        access_key: Option<String>,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .dist_dfe(
                &uf,
                sefaz_environment,
                &tax_id,
                nsu.as_deref(),
                access_key.as_deref(),
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Query the SEFAZ taxpayer registry (`CadConsultaCadastro4`).
    ///
    /// # Arguments
    ///
    /// * `uf` — State to query.
    /// * `search_type` — One of `"CNPJ"`, `"IE"`, or `"CPF"`.
    /// * `search_value` — The document number to search for.
    ///
    /// # Errors
    ///
    /// Returns `FiscalError::Network` on transport failure.
    /// Returns `FiscalError::XmlParsing` if the response is malformed.
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn cadastro(
        &self,
        uf: String,
        environment: String,
        search_type: String,
        search_value: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .cadastro(&uf, sefaz_environment, &search_type, &search_value)
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Submit an EPEC (Evento Prévio de Emissão em Contingência) event
    /// (`RecepcaoEvento4`, tpEvento=110140).
    ///
    /// The EPEC event is sent to the Ambiente Nacional (AN) endpoint.
    /// The NF-e XML data is extracted via `request_builders::extract_epec_data`
    /// and assembled into an EPEC event request.
    ///
    /// # Arguments
    ///
    /// * `epec_data` — Pre-extracted NF-e data for the EPEC event.
    /// * `environment` — SEFAZ environment (production or homologation).
    ///
    /// # Errors
    ///
    /// Returns `FiscalError::Network` on transport failure.
    /// Returns `FiscalError::XmlParsing` if the response is malformed.
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn epec(
        &self,
        epec_data: serde_json::Value,
        environment: String,
    ) -> napi::Result<serde_json::Value> {
        let __epec_data = serde_json::from_value(epec_data)
            .map_err(|e| napi::Error::from_reason(format!("Invalid epec_data: {e}")))?;
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .epec(&__epec_data, sefaz_environment)
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Check EPEC NFC-e service status (`EPECStatusServico`, SP only).
    ///
    /// Queries the operational status of the EPEC NFC-e service. This
    /// service exists only in SP (São Paulo) for model 65 (NFC-e),
    /// matching the PHP `sefazStatusEpecNfce()` method from
    /// `TraitEPECNfce`.
    ///
    /// # Arguments
    ///
    /// * `uf` — State abbreviation (must be `"SP"`).
    /// * `environment` — SEFAZ environment.
    ///
    /// # Errors
    ///
    /// Returns `FiscalError::Network` on transport failure.
    /// Returns `FiscalError::XmlParsing` if the response is malformed.
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn epec_nfce_status(
        &self,
        uf: String,
        environment: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .epec_nfce_status(&uf, sefaz_environment)
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Submit an EPEC event for NFC-e (`RecepcaoEPEC`, tpEvento=110140,
    /// SP only).
    ///
    /// The EPEC NFC-e event is sent to the state's `RecepcaoEPEC` endpoint
    /// (not Ambiente Nacional). This is only available in SP and differs
    /// from the standard EPEC: no `<vST>`, optional `<dest>`, and
    /// `cOrgao` is the state's IBGE code.
    ///
    /// Matches the PHP `sefazEpecNfce()` method from `TraitEPECNfce`.
    ///
    /// # Arguments
    ///
    /// * `uf` — State abbreviation (must be `"SP"`).
    /// * `epec_data` — Pre-extracted NFC-e data for the EPEC event.
    /// * `environment` — SEFAZ environment.
    ///
    /// # Errors
    ///
    /// Returns `FiscalError::Network` on transport failure.
    /// Returns `FiscalError::XmlParsing` if the response is malformed.
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn epec_nfce(
        &self,
        uf: String,
        epec_data: serde_json::Value,
        environment: String,
    ) -> napi::Result<serde_json::Value> {
        let __epec_data = serde_json::from_value(epec_data)
            .map_err(|e| napi::Error::from_reason(format!("Invalid epec_data: {e}")))?;
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .epec_nfce(&uf, &__epec_data, sefaz_environment)
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn cancel_substituicao(
        &self,
        uf: String,
        environment: String,
        access_key: String,
        ref_access_key: String,
        protocol: String,
        justification: String,
        ver_aplic: String,
        tax_id: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .cancel_substituicao(
                &uf,
                sefaz_environment,
                &access_key,
                &ref_access_key,
                &protocol,
                &justification,
                &ver_aplic,
                &tax_id,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Download an NF-e by its 44-digit access key (`NFeDistribuicaoDFe`).
    ///
    /// A convenience wrapper around `dist_dfe`(Self::dist_dfe) that passes
    /// the access key directly. Matches the PHP `sefazDownload()` method.
    ///
    /// # Arguments
    ///
    /// * `uf` — State abbreviation of the interested party.
    /// * `environment` — SEFAZ environment.
    /// * `tax_id` — CNPJ or CPF of the interested party.
    /// * `access_key` — 44-digit access key of the NF-e to download.
    ///
    /// # Errors
    ///
    /// Returns `FiscalError::Network` on transport failure.
    /// Returns `FiscalError::XmlParsing` if the response is malformed.
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn download(
        &self,
        uf: String,
        environment: String,
        tax_id: String,
        access_key: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .download(&uf, sefaz_environment, &tax_id, &access_key)
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Manage CSC (Código de Segurança do Contribuinte) for NFC-e
    /// (`CscNFCe`).
    ///
    /// Matches the PHP `sefazCsc()` method. Used exclusively with NFC-e
    /// (model 65).
    ///
    /// # Arguments
    ///
    /// * `uf` — State abbreviation of the issuer.
    /// * `environment` — SEFAZ environment.
    /// * `ind_op` — Operation type: 1=query, 2=request new, 3=revoke.
    /// * `cnpj` — Full CNPJ of the taxpayer (14 digits).
    /// * `csc_id` — CSC identifier (required only for `ind_op=3`).
    /// * `csc_code` — CSC code/value (required only for `ind_op=3`).
    ///
    /// # Errors
    ///
    /// Returns `FiscalError::Network` on transport failure.
    #[napi]
    pub async fn csc(
        &self,
        uf: String,
        environment: String,
        ind_op: u32,
        cnpj: String,
        csc_id: Option<String>,
        csc_code: Option<String>,
    ) -> napi::Result<String> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        self.inner
            .csc(
                &uf,
                sefaz_environment,
                ind_op as u8,
                &cnpj,
                csc_id.as_deref(),
                csc_code.as_deref(),
            )
            .await
            .map_err(to_napi)
    }

    /// Create a new client from a PKCS#12 (PFX) certificate buffer.
    ///
    /// The PFX is parsed and installed as the TLS client identity for all
    /// subsequent requests. TLS 1.2 is enforced as required by SEFAZ.
    ///
    /// # Errors
    ///
    /// Returns `FiscalError::Certificate` if:
    /// - The PFX buffer is invalid or the passphrase is wrong
    /// - The underlying TLS stack rejects the certificate
    ///
    /// Returns `FiscalError::Network` if the HTTP client cannot be built.
    #[napi(constructor)]
    pub fn new(pfx_buffer: Buffer, passphrase: String) -> napi::Result<Self> {
        let inner =
            fiscal_sefaz::client::SefazClient::new(&pfx_buffer, &passphrase).map_err(to_napi)?;
        Ok(Self { inner })
    }

    /// Send a raw request XML to a SEFAZ service and return the raw
    /// response XML.
    ///
    /// This is the escape hatch for services that do not (yet) have a
    /// typed convenience method. The SOAP envelope is built automatically.
    ///
    /// # Errors
    ///
    /// Returns `FiscalError::InvalidStateCode` if `uf` is not a valid
    /// Brazilian state abbreviation.
    ///
    /// Returns `FiscalError::Network` if the HTTP request fails
    /// (connection refused, timeout, TLS handshake failure, non-2xx
    /// status, etc.).
    #[napi]
    pub async fn send(
        &self,
        service: String,
        uf: String,
        environment: String,
        request_xml: String,
    ) -> napi::Result<String> {
        let sefaz_service = parse_sefaz_service(&service)?;
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        self.inner
            .send(sefaz_service, &uf, sefaz_environment, &request_xml)
            .await
            .map_err(to_napi)
    }

    /// Send a raw request XML to a SEFAZ service for a specific invoice model
    /// (55 = NF-e, 65 = NFC-e) and return the raw response XML.
    #[napi]
    pub async fn send_model(
        &self,
        service: String,
        uf: String,
        environment: String,
        request_xml: String,
        model: u32,
    ) -> napi::Result<String> {
        let sefaz_service = parse_sefaz_service(&service)?;
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        self.inner
            .send_model(
                sefaz_service,
                &uf,
                sefaz_environment,
                &request_xml,
                model as u8,
            )
            .await
            .map_err(to_napi)
    }

    /// Validate an authorized NF-e against SEFAZ records.
    ///
    /// Extracts the access key, protocol number, and digest value from the
    /// local authorized NF-e XML, then queries SEFAZ via
    /// `consult`(Self::consult) and compares:
    ///
    /// 1. Protocol number (`nProt`)
    /// 2. Digest value (`digVal` / `DigestValue`)
    /// 3. Access key (`chNFe`)
    ///
    /// Returns a `ValidationResult`(crate::validate::ValidationResult)
    /// with `is_valid = true` only when all three match.
    ///
    /// Mirrors the PHP `Tools::sefazValidate()` method.
    ///
    /// # Arguments
    ///
    /// * `uf` — State abbreviation.
    /// * `nfe_xml` — The complete authorized NF-e XML (with `<protNFe>` attached).
    ///
    /// # Errors
    ///
    /// Returns `FiscalError::XmlParsing` if the local XML is missing
    /// required elements.
    /// Returns `FiscalError::Network` on SEFAZ communication failure.
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn sefaz_validate(
        &self,
        uf: String,
        nfe_xml: String,
    ) -> napi::Result<serde_json::Value> {
        let resp = self
            .inner
            .sefaz_validate(&uf, &nfe_xml)
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn rtc_info_pagto_integral(
        &self,
        uf: String,
        environment: String,
        access_key: String,
        seq: u32,
        tax_id: String,
        ver_aplic: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .rtc_info_pagto_integral(
                &uf,
                sefaz_environment,
                &access_key,
                seq,
                &tax_id,
                &ver_aplic,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn rtc_aceite_debito(
        &self,
        uf: String,
        environment: String,
        access_key: String,
        seq: u32,
        tax_id: String,
        ver_aplic: String,
        ind_aceitacao: u32,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .rtc_aceite_debito(
                &uf,
                sefaz_environment,
                &access_key,
                seq,
                &tax_id,
                &ver_aplic,
                ind_aceitacao as u8,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn rtc_manif_transf_cred_ibs(
        &self,
        uf: String,
        environment: String,
        access_key: String,
        seq: u32,
        tax_id: String,
        ver_aplic: String,
        ind_aceitacao: u32,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .rtc_manif_transf_cred_ibs(
                &uf,
                sefaz_environment,
                &access_key,
                seq,
                &tax_id,
                &ver_aplic,
                ind_aceitacao as u8,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn rtc_manif_transf_cred_cbs(
        &self,
        uf: String,
        environment: String,
        access_key: String,
        seq: u32,
        tax_id: String,
        ver_aplic: String,
        ind_aceitacao: u32,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .rtc_manif_transf_cred_cbs(
                &uf,
                sefaz_environment,
                &access_key,
                seq,
                &tax_id,
                &ver_aplic,
                ind_aceitacao as u8,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn rtc_cancela_evento(
        &self,
        uf: String,
        environment: String,
        access_key: String,
        seq: u32,
        tax_id: String,
        ver_aplic: String,
        tp_evento_aut: String,
        n_prot_evento: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .rtc_cancela_evento(
                &uf,
                sefaz_environment,
                &access_key,
                seq,
                &tax_id,
                &ver_aplic,
                &tp_evento_aut,
                &n_prot_evento,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn rtc_atualizacao_data_entrega(
        &self,
        uf: String,
        environment: String,
        access_key: String,
        seq: u32,
        tax_id: String,
        ver_aplic: String,
        data_prevista: String,
    ) -> napi::Result<serde_json::Value> {
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .rtc_atualizacao_data_entrega(
                &uf,
                sefaz_environment,
                &access_key,
                seq,
                &tax_id,
                &ver_aplic,
                &data_prevista,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Envia múltiplos eventos em lote (`RecepcaoEvento4`, de 1 a 20 eventos).
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn event_batch(
        &self,
        uf: String,
        environment: String,
        events: Vec<EventItemInput>,
        lot_id: Option<String>,
    ) -> napi::Result<serde_json::Value> {
        let converted = convert_event_items(events)?;
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .event_batch(&uf, sefaz_environment, &converted, lot_id.as_deref())
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Envia lote de eventos de manifestação do destinatário no Ambiente Nacional (AN).
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    pub async fn manifest_batch(
        &self,
        environment: String,
        events: Vec<EventItemInput>,
        lot_id: Option<String>,
    ) -> napi::Result<serde_json::Value> {
        let converted = convert_event_items(events)?;
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .manifest_batch(sefaz_environment, &converted, lot_id.as_deref())
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Envia evento de conciliação financeira ECONF (`tpEvento=110750` ou `110751` para cancelamento).
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn conciliacao(
        &self,
        uf: String,
        environment: String,
        model: u32,
        access_key: String,
        ver_aplic: String,
        det_pag: Vec<ConciliacaoDetPagInput>,
        cancel: bool,
        cancel_protocol: Option<String>,
        seq: u32,
        tax_id: String,
    ) -> napi::Result<serde_json::Value> {
        if model != 55 && model != 65 {
            return Err(napi::Error::from_reason(format!(
                "Modelo inválido para conciliação financeira: esperado 55 ou 65, recebido {model}"
            )));
        }
        validate_access_key_napi(&access_key)?;
        if cancel {
            if cancel_protocol
                .as_deref()
                .is_none_or(|p| p.trim().is_empty())
            {
                return Err(napi::Error::from_reason(
                    "cancelProtocol é obrigatório quando cancel=true".to_string(),
                ));
            }
        } else if det_pag.is_empty() {
            return Err(napi::Error::from_reason(
                "detPag deve conter ao menos um pagamento quando cancel=false".to_string(),
            ));
        }

        let converted: Vec<fiscal_sefaz::request_builders::ConciliacaoDetPag> = det_pag
            .into_iter()
            .map(|p| fiscal_sefaz::request_builders::ConciliacaoDetPag {
                ind_pag: p.ind_pag,
                t_pag: p.t_pag,
                x_pag: p.x_pag,
                v_pag: p.v_pag,
                d_pag: p.d_pag,
                cnpj_pag: p.cnpj_pag,
                uf_pag: p.uf_pag,
                cnpj_if: p.cnpj_if,
                t_band: p.t_band,
                c_aut: p.c_aut,
                cnpj_receb: p.cnpj_receb,
                uf_receb: p.uf_receb,
            })
            .collect();

        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .conciliacao(
                &uf,
                sefaz_environment,
                model as u8,
                &access_key,
                &ver_aplic,
                &converted,
                cancel,
                cancel_protocol.as_deref(),
                seq,
                &tax_id,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// Envia pedido de prorrogação de ICMS (`tpEvento=111500` 1º prazo ou `111501` 2º prazo).
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn prorrogacao(
        &self,
        uf: String,
        environment: String,
        access_key: String,
        protocol: String,
        items: Vec<ProrrogacaoItemInput>,
        second_term: bool,
        seq: u32,
        tax_id: String,
    ) -> napi::Result<serde_json::Value> {
        validate_access_key_napi(&access_key)?;
        if items.is_empty() {
            return Err(napi::Error::from_reason(
                "items deve conter ao menos um item para prorrogação".to_string(),
            ));
        }
        let mut converted = Vec::with_capacity(items.len());
        for item in items {
            if item.num_item == 0 {
                return Err(napi::Error::from_reason(
                    "numItem deve ser maior ou igual a 1".to_string(),
                ));
            }
            if !item.qtde.is_finite() || item.qtde <= 0.0 {
                return Err(napi::Error::from_reason(
                    "qtde deve ser um número positivo finito".to_string(),
                ));
            }
            converted.push(fiscal_sefaz::request_builders::ProrrogacaoItem {
                num_item: item.num_item,
                qtde: item.qtde,
            });
        }
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .prorrogacao(
                &uf,
                sefaz_environment,
                &access_key,
                &protocol,
                &converted,
                second_term,
                seq,
                &tax_id,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// RTC: Importação via ZFM não convertida em isenção (`tpEvento=112120`).
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn rtc_importacao_zfm(
        &self,
        uf: String,
        environment: String,
        access_key: String,
        seq: u32,
        tax_id: String,
        ver_aplic: String,
        itens: Vec<RtcItemInput>,
    ) -> napi::Result<serde_json::Value> {
        validate_access_key_napi(&access_key)?;
        let converted = convert_rtc_items(itens)?;
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .rtc_importacao_zfm(
                &uf,
                sefaz_environment,
                &access_key,
                seq,
                &tax_id,
                &ver_aplic,
                &converted,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// RTC: Perecimento/roubo/perda em transporte pelo fornecedor (`tpEvento=112130`).
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn rtc_roubo_perda_fornecedor(
        &self,
        uf: String,
        environment: String,
        access_key: String,
        seq: u32,
        tax_id: String,
        ver_aplic: String,
        itens: Vec<RtcItemInput>,
    ) -> napi::Result<serde_json::Value> {
        validate_access_key_napi(&access_key)?;
        let converted = convert_rtc_items(itens)?;
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .rtc_roubo_perda_fornecedor(
                &uf,
                sefaz_environment,
                &access_key,
                seq,
                &tax_id,
                &ver_aplic,
                &converted,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// RTC: Fornecimento não realizado (`tpEvento=112140`).
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn rtc_fornecimento_nao_realizado(
        &self,
        uf: String,
        environment: String,
        access_key: String,
        seq: u32,
        tax_id: String,
        ver_aplic: String,
        itens: Vec<RtcItemInput>,
    ) -> napi::Result<serde_json::Value> {
        validate_access_key_napi(&access_key)?;
        let converted = convert_rtc_items(itens)?;
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .rtc_fornecimento_nao_realizado(
                &uf,
                sefaz_environment,
                &access_key,
                seq,
                &tax_id,
                &ver_aplic,
                &converted,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// RTC: Solicitação de apropriação de crédito presumido (`tpEvento=211110`).
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn rtc_sol_aprop_cred_presumido(
        &self,
        uf: String,
        environment: String,
        access_key: String,
        seq: u32,
        tax_id: String,
        ver_aplic: String,
        itens: Vec<RtcCredPresItemInput>,
    ) -> napi::Result<serde_json::Value> {
        validate_access_key_napi(&access_key)?;
        let converted = convert_rtc_cred_pres_items(itens)?;
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .rtc_sol_aprop_cred_presumido(
                &uf,
                sefaz_environment,
                &access_key,
                seq,
                &tax_id,
                &ver_aplic,
                &converted,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// RTC: Destinação de item para consumo pessoal (`tpEvento=211120`).
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn rtc_destino_consumo_pessoal(
        &self,
        uf: String,
        environment: String,
        access_key: String,
        seq: u32,
        tax_id: String,
        tp_autor: u32,
        ver_aplic: String,
        itens: Vec<RtcItemInput>,
    ) -> napi::Result<serde_json::Value> {
        validate_access_key_napi(&access_key)?;
        let converted = convert_rtc_items(itens)?;
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .rtc_destino_consumo_pessoal(
                &uf,
                sefaz_environment,
                &access_key,
                seq,
                &tax_id,
                tp_autor as u8,
                &ver_aplic,
                &converted,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// RTC: Perecimento/roubo/perda em transporte pelo adquirente (`tpEvento=211124`).
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn rtc_roubo_perda_adquirente(
        &self,
        uf: String,
        environment: String,
        access_key: String,
        seq: u32,
        tax_id: String,
        ver_aplic: String,
        itens: Vec<RtcItemInput>,
    ) -> napi::Result<serde_json::Value> {
        validate_access_key_napi(&access_key)?;
        let converted = convert_rtc_items(itens)?;
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .rtc_roubo_perda_adquirente(
                &uf,
                sefaz_environment,
                &access_key,
                seq,
                &tax_id,
                &ver_aplic,
                &converted,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// RTC: Imobilização de item (`tpEvento=211130`).
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn rtc_imobilizacao_item(
        &self,
        uf: String,
        environment: String,
        access_key: String,
        seq: u32,
        tax_id: String,
        ver_aplic: String,
        itens: Vec<RtcItemInput>,
    ) -> napi::Result<serde_json::Value> {
        validate_access_key_napi(&access_key)?;
        let converted = convert_rtc_items(itens)?;
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .rtc_imobilizacao_item(
                &uf,
                sefaz_environment,
                &access_key,
                seq,
                &tax_id,
                &ver_aplic,
                &converted,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// RTC: Apropriação de crédito de combustível (`tpEvento=211140`).
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn rtc_apropriacao_credito_comb(
        &self,
        uf: String,
        environment: String,
        access_key: String,
        seq: u32,
        tax_id: String,
        ver_aplic: String,
        itens: Vec<RtcItemInput>,
    ) -> napi::Result<serde_json::Value> {
        validate_access_key_napi(&access_key)?;
        let converted = convert_rtc_items(itens)?;
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .rtc_apropriacao_credito_comb(
                &uf,
                sefaz_environment,
                &access_key,
                seq,
                &tax_id,
                &ver_aplic,
                &converted,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }

    /// RTC: Apropriação de crédito de bens e serviços (`tpEvento=211150`).
    #[napi(ts_return_type = "Promise<Record<string, unknown>>")]
    #[allow(clippy::too_many_arguments)]
    pub async fn rtc_apropriacao_credito_bens(
        &self,
        uf: String,
        environment: String,
        access_key: String,
        seq: u32,
        tax_id: String,
        ver_aplic: String,
        itens: Vec<RtcItemInput>,
    ) -> napi::Result<serde_json::Value> {
        validate_access_key_napi(&access_key)?;
        let converted = convert_rtc_items(itens)?;
        let sefaz_environment = parse_sefaz_environment(&environment)?;
        let resp = self
            .inner
            .rtc_apropriacao_credito_bens(
                &uf,
                sefaz_environment,
                &access_key,
                seq,
                &tax_id,
                &ver_aplic,
                &converted,
            )
            .await
            .map_err(to_napi)?;
        to_json(&resp)
    }
}

// ── Tipos de entrada tipados para eventos em lote, ECONF, prorrogação e RTC ─

/// Evento individual para envio em lote (`eventBatch` e `manifestBatch`).
#[napi(object)]
#[derive(Debug, Clone)]
pub struct EventItemInput {
    /// Chave de acesso de 44 dígitos da NF-e.
    pub access_key: String,
    /// Código do tipo de evento (`tpEvento`, ex.: `210200`, `210210`, `210220`, `210240`).
    pub event_type: u32,
    /// Número sequencial do evento (`nSeqEvento`).
    pub seq: u32,
    /// CNPJ (14 dígitos) ou CPF (11 dígitos) do autor do evento.
    pub tax_id: String,
    /// Tags XML adicionais para `<detEvento>` (opcional).
    pub additional_tags: Option<String>,
}

/// Detalhe de pagamento para conciliação financeira ECONF (`conciliacao`).
#[napi(object)]
#[derive(Debug, Clone)]
pub struct ConciliacaoDetPagInput {
    /// Indicador da forma de pagamento (`0` à vista, `1` a prazo).
    pub ind_pag: Option<String>,
    /// Meio de pagamento (`tPag`, ex.: `"01"`, `"03"`, `"17"`).
    pub t_pag: String,
    /// Descrição do meio de pagamento (`xPag`).
    pub x_pag: Option<String>,
    /// Valor do pagamento (`vPag`, ex.: `"100.00"`).
    pub v_pag: String,
    /// Data do pagamento (`dPag`, formato `AAAA-MM-DD`).
    pub d_pag: String,
    /// CNPJ da instituição de pagamento (`CNPJPag`).
    pub cnpj_pag: Option<String>,
    /// UF da instituição de pagamento (`UFPag`).
    pub uf_pag: Option<String>,
    /// CNPJ da instituição financeira intermediadora (`CNPJIF`).
    pub cnpj_if: Option<String>,
    /// Bandeira do cartão (`tBand`).
    pub t_band: Option<String>,
    /// Código de autorização da transação (`cAut`).
    pub c_aut: Option<String>,
    /// CNPJ do recebedor (`CNPJReceb`).
    pub cnpj_receb: Option<String>,
    /// UF do recebedor (`UFReceb`).
    pub uf_receb: Option<String>,
}

/// Item do pedido de prorrogação de ICMS (`prorrogacao`).
#[napi(object)]
#[derive(Debug, Clone)]
pub struct ProrrogacaoItemInput {
    /// Número do item na NF-e original (a partir de 1).
    pub num_item: u32,
    /// Quantidade solicitada para prorrogação.
    pub qtde: f64,
}

/// Item para eventos RTC da Reforma Tributária com valores de IBS e CBS.
#[napi(object)]
#[derive(Debug, Clone)]
pub struct RtcItemInput {
    /// Número do item (`nItem`).
    pub item: u32,
    /// Valor de IBS (`vIBS`).
    pub v_ibs: f64,
    /// Valor de CBS (`vCBS`).
    pub v_cbs: f64,
    /// Quantidade no controle de estoque (opcional).
    pub quantidade: Option<f64>,
    /// Unidade de medida no controle de estoque (opcional).
    pub unidade: Option<String>,
    /// Chave de acesso referenciada em `<DFeReferenciado>` (opcional).
    pub chave: Option<String>,
    /// Número do item referenciado em `<DFeReferenciado>` (opcional).
    pub n_item: Option<u32>,
    /// Valor de IBS em `<gControleEstoque>` para eventos de fornecedor (opcional).
    pub g_controle_estoque_v_ibs: Option<f64>,
    /// Valor de CBS em `<gControleEstoque>` para eventos de fornecedor (opcional).
    pub g_controle_estoque_v_cbs: Option<f64>,
    /// Valor de crédito IBS (`vCredIBS`, opcional).
    pub v_cred_ibs: Option<f64>,
    /// Valor de crédito CBS (`vCredCBS`, opcional).
    pub v_cred_cbs: Option<f64>,
}

/// Subgrupo IBS ou CBS para solicitação de crédito presumido RTC.
#[napi(object)]
#[derive(Debug, Clone)]
pub struct RtcCredPresSubInput {
    /// Código do crédito presumido (`cCredPres`).
    pub c_cred_pres: String,
    /// Percentual do crédito presumido (`pCredPres`).
    pub p_cred_pres: f64,
    /// Valor do crédito presumido (`vCredPres`).
    pub v_cred_pres: f64,
}

/// Item para solicitação de apropriação de crédito presumido RTC (`tpEvento=211110`).
#[napi(object)]
#[derive(Debug, Clone)]
pub struct RtcCredPresItemInput {
    /// Número do item (`nItem`).
    pub item: u32,
    /// Base de cálculo (`vBC`).
    pub v_bc: f64,
    /// Subgrupo IBS (`gIBS`, opcional).
    pub g_ibs: Option<RtcCredPresSubInput>,
    /// Subgrupo CBS (`gCBS`, opcional).
    pub g_cbs: Option<RtcCredPresSubInput>,
}

// ── Helpers ─────────────────────────────────────────────────────────────────

fn validate_access_key_napi(access_key: &str) -> napi::Result<()> {
    if access_key.len() != 44 || !access_key.bytes().all(|b| b.is_ascii_digit()) {
        return Err(napi::Error::from_reason(format!(
            "Chave de acesso inválida: esperado 44 dígitos numéricos, recebido \"{access_key}\""
        )));
    }
    Ok(())
}

fn convert_event_items(
    events: Vec<EventItemInput>,
) -> napi::Result<Vec<fiscal_sefaz::request_builders::EventItem>> {
    if events.is_empty() {
        return Err(napi::Error::from_reason(
            "Lote de eventos deve conter ao menos um evento".to_string(),
        ));
    }
    if events.len() > 20 {
        return Err(napi::Error::from_reason(format!(
            "Lote de eventos aceita no máximo 20 eventos, recebido {}",
            events.len()
        )));
    }
    let mut out = Vec::with_capacity(events.len());
    for evt in events {
        validate_access_key_napi(&evt.access_key)?;
        out.push(fiscal_sefaz::request_builders::EventItem {
            access_key: evt.access_key,
            event_type: evt.event_type,
            seq: evt.seq,
            tax_id: evt.tax_id,
            additional_tags: evt.additional_tags.unwrap_or_default(),
        });
    }
    Ok(out)
}

fn convert_rtc_items(
    itens: Vec<RtcItemInput>,
) -> napi::Result<Vec<fiscal_sefaz::request_builders::RtcItem>> {
    if itens.is_empty() {
        return Err(napi::Error::from_reason(
            "itens deve conter ao menos um item RTC".to_string(),
        ));
    }
    Ok(itens
        .into_iter()
        .map(|i| fiscal_sefaz::request_builders::RtcItem {
            item: i.item,
            v_ibs: i.v_ibs,
            v_cbs: i.v_cbs,
            quantidade: i.quantidade,
            unidade: i.unidade,
            chave: i.chave,
            n_item: i.n_item,
            g_controle_estoque_v_ibs: i.g_controle_estoque_v_ibs,
            g_controle_estoque_v_cbs: i.g_controle_estoque_v_cbs,
            v_cred_ibs: i.v_cred_ibs,
            v_cred_cbs: i.v_cred_cbs,
        })
        .collect())
}

fn convert_rtc_cred_pres_items(
    itens: Vec<RtcCredPresItemInput>,
) -> napi::Result<Vec<fiscal_sefaz::request_builders::RtcCredPresItem>> {
    if itens.is_empty() {
        return Err(napi::Error::from_reason(
            "itens deve conter ao menos um item de crédito presumido RTC".to_string(),
        ));
    }
    Ok(itens
        .into_iter()
        .map(|i| fiscal_sefaz::request_builders::RtcCredPresItem {
            item: i.item,
            v_bc: i.v_bc,
            g_ibs: i
                .g_ibs
                .map(|g| fiscal_sefaz::request_builders::RtcCredPresSub {
                    c_cred_pres: g.c_cred_pres,
                    p_cred_pres: g.p_cred_pres,
                    v_cred_pres: g.v_cred_pres,
                }),
            g_cbs: i
                .g_cbs
                .map(|g| fiscal_sefaz::request_builders::RtcCredPresSub {
                    c_cred_pres: g.c_cred_pres,
                    p_cred_pres: g.p_cred_pres,
                    v_cred_pres: g.v_cred_pres,
                }),
        })
        .collect())
}

fn to_napi(e: fiscal_core::FiscalError) -> napi::Error {
    napi::Error::from_reason(e.to_string())
}

fn to_json(v: &impl serde::Serialize) -> napi::Result<serde_json::Value> {
    serde_json::to_value(v).map_err(|e| napi::Error::from_reason(e.to_string()))
}

fn parse_sefaz_environment(s: &str) -> napi::Result<SefazEnvironment> {
    match s.to_lowercase().as_str() {
        "production" | "1" => Ok(SefazEnvironment::Production),
        "homologation" | "2" => Ok(SefazEnvironment::Homologation),
        _ => Err(napi::Error::from_reason(format!(
            "Invalid SefazEnvironment: \"{s}\""
        ))),
    }
}

fn parse_sefaz_service(s: &str) -> napi::Result<fiscal_sefaz::services::SefazService> {
    match s.to_lowercase().as_str() {
        "statusservico" => Ok(fiscal_sefaz::services::SefazService::StatusServico),
        "autorizacao" => Ok(fiscal_sefaz::services::SefazService::Autorizacao),
        "retautorizacao" => Ok(fiscal_sefaz::services::SefazService::RetAutorizacao),
        "consultaprotocolo" => Ok(fiscal_sefaz::services::SefazService::ConsultaProtocolo),
        "inutilizacao" => Ok(fiscal_sefaz::services::SefazService::Inutilizacao),
        "recepcaoevento" => Ok(fiscal_sefaz::services::SefazService::RecepcaoEvento),
        "distribuicaodfe" => Ok(fiscal_sefaz::services::SefazService::DistribuicaoDFe),
        "consultacadastro" => Ok(fiscal_sefaz::services::SefazService::ConsultaCadastro),
        "cscnfce" => Ok(fiscal_sefaz::services::SefazService::CscNFCe),
        "recepcaoepec" => Ok(fiscal_sefaz::services::SefazService::RecepcaoEPEC),
        "epecstatusservico" => Ok(fiscal_sefaz::services::SefazService::EPECStatusServico),
        "recepcaoepecnfce" => Ok(fiscal_sefaz::services::SefazService::RecepcaoEpecNfce),
        "epecnfcestatusservico" => Ok(fiscal_sefaz::services::SefazService::EpecNfceStatusServico),
        "nfeconsultadest" => Ok(fiscal_sefaz::services::SefazService::NfeConsultaDest),
        "nfedownloadnf" => Ok(fiscal_sefaz::services::SefazService::NfeDownloadNF),
        _ => Err(napi::Error::from_reason(format!(
            "Invalid SefazService: \"{s}\""
        ))),
    }
}
