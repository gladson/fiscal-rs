//! Binding Node.js (N-API) completo para o MDF-e 3.00 (`fiscal-mdfe` + `fiscal-sefaz::mdfe`).
//!
//! Segue o padrão `#[napi(object)]` + `Retorno<T>` / `Falha` com tipagem forte
//! gerada automaticamente em `index.d.ts`.

use fiscal_core::FiscalError;
use fiscal_core::types::SefazEnvironment;
use fiscal_crypto::certificate::SignatureAlgorithm;
use fiscal_mdfe::access_key::MdfeAccessKeyParams;
use fiscal_mdfe::types::{InfPag, MdfeBuildData};
use fiscal_mdfe::{
    EvAlteracaoPagtoServMdfe, EvCancMdfe, EvConfirmaServMdfe, EvEncMdfe, EvIncCondutorMdfe,
    EvIncDfeMdfe, EvPagtoOperMdfe, IncDfeDoc, InfViagens, MdfeEvento, MdfeEventoHeader,
};
use fiscal_sefaz::mdfe::{
    MdfeClient as InnerMdfeClient, MdfeConsultaResponse, MdfeDistDFeDoc, MdfeDistDFeQuery,
    MdfeDistDFeResponse, MdfeEventoResponse, MdfeNaoEncItem, MdfeNaoEncResponse,
    MdfeProcEventoResumo, MdfeProtocolInfo, MdfeRecepcaoResponse, MdfeStatusResponse,
};
use napi::Env;
use napi::bindgen_prelude::Buffer;
use napi_derive::napi;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::retorno::{Falha, Retorno, ler};

// ── Objetos de entrada / saída (N-API) ──────────────────────────────────────

/// Parâmetros para montagem da chave de acesso de 44 dígitos do MDF-e 3.00.
#[napi(object)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MdfeAccessKeyInput {
    /// `cUF` — código IBGE da UF (2 dígitos).
    pub state_code: String,
    /// `AAMM` — ano e mês da emissão (4 dígitos, ex.: `"2606"`).
    pub year_month: String,
    /// CNPJ (14 dígitos) ou CPF (11 dígitos, preenchido com zeros à esquerda na chave).
    pub tax_id: String,
    /// Série do MDF-e.
    pub series: u32,
    /// Número sequencial `nMDF`.
    pub number: u32,
    /// `tpEmis` — `"1"` normal, `"2"` contingência, `"3"` NFF.
    #[napi(ts_type = "'1' | '2' | '3'")]
    pub emission_type: String,
    /// `cMDF` — código numérico de 8 dígitos.
    pub numeric_code: String,
}

/// Resultado da geração da chave de acesso do MDF-e 3.00.
#[napi(object)]
#[derive(Debug, Clone)]
pub struct MdfeAccessKeyOutput {
    /// Chave de acesso completa (44 dígitos).
    pub key: String,
    /// Código numérico `cMDF` (8 dígitos).
    pub numeric_code: String,
    /// Dígito verificador `cDV` (módulo 11).
    pub check_digit: u32,
}

/// Cabeçalho comum a todos os 7 eventos oficiais do MDF-e 3.00.
#[napi(object)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MdfeEventoHeaderInput {
    /// `cOrgao` — código do órgão (2 dígitos IBGE ou `90`..`94`).
    pub c_orgao: String,
    /// `tpAmb` — `"1"` produção, `"2"` homologação.
    #[napi(ts_type = "'1' | '2'")]
    pub tp_amb: String,
    /// CNPJ (14 dígitos) ou CPF (11 dígitos) do autor do evento.
    pub tax_id: String,
    /// `chMDFe` — chave de acesso de 44 dígitos do MDF-e.
    pub ch_mdfe: String,
    /// `dhEvento` — data e hora ISO 8601 com fuso (ex.: `"2026-06-04T10:00:00-03:00"`).
    pub dh_evento: String,
    /// `nSeqEvento` — sequencial (`1..=999`, padrão `1`).
    pub n_seq_evento: Option<u32>,
}

/// Dados do evento `110111` (Cancelamento).
#[napi(object)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MdfeEvCancInput {
    /// Número do protocolo de autorização do MDF-e (15 dígitos).
    pub n_prot: String,
    /// Justificativa do cancelamento (15 a 255 caracteres).
    pub x_just: String,
}

/// Dados do evento `110112` (Encerramento).
#[napi(object)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MdfeEvEncInput {
    /// Número do protocolo de autorização do MDF-e (15 dígitos).
    pub n_prot: String,
    /// Data de encerramento (`AAAA-MM-DD`).
    pub dt_enc: String,
    /// Código IBGE da UF de encerramento (ou `"99"` exterior).
    pub c_uf: String,
    /// Código IBGE do município de encerramento (7 dígitos).
    pub c_mun: String,
    /// Informar `"1"` quando encerrado por transportador terceiro (opcional).
    pub ind_enc_por_terceiro: Option<String>,
}

/// Dados do evento `110114` (Inclusão de Condutor).
#[napi(object)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MdfeEvIncCondutorInput {
    /// Nome do condutor (2 a 60 caracteres).
    pub x_nome: String,
    /// CPF do condutor (11 dígitos).
    pub cpf: String,
}

/// Item `infDoc` do evento `110115` (Inclusão de DF-e).
#[napi(object)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MdfeIncDfeDocInput {
    /// Código IBGE do município de descarregamento (7 dígitos).
    pub c_mun_descarga: String,
    /// Nome do município de descarregamento.
    pub x_mun_descarga: String,
    /// Chave de acesso da NF-e (44 dígitos).
    pub ch_nfe: String,
}

/// Dados do evento `110115` (Inclusão de DF-e).
#[napi(object)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MdfeEvIncDfeInput {
    /// Número do protocolo de autorização do MDF-e (15 dígitos).
    pub n_prot: String,
    /// Código IBGE do município de carregamento (7 dígitos).
    pub c_mun_carrega: String,
    /// Nome do município de carregamento.
    pub x_mun_carrega: String,
    /// Lista de NF-e a incluir (ao menos uma).
    pub inf_doc: Vec<MdfeIncDfeDocInput>,
}

/// Dados de viagens do evento `110116`.
#[napi(object)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MdfeInfViagensInput {
    /// Quantidade total de viagens (`1..=99999`).
    pub qtd_viagens: u32,
    /// Número da viagem referenciada (`1..=99999`).
    pub nro_viagem: u32,
}

/// Dados do evento `110116` (Pagamento Operação de Transporte).
#[napi(object)]
#[derive(Debug, Clone)]
pub struct MdfeEvPagtoOperInput {
    /// Número do protocolo de autorização do MDF-e (15 dígitos).
    pub n_prot: String,
    /// Informações das viagens.
    pub inf_viagens: MdfeInfViagensInput,
    /// Lista de objetos `InfPag` (em camelCase ou snake_case).
    pub inf_pag: Vec<Value>,
}

/// Dados do evento `110117` (Confirmação do Serviço de Transporte).
#[napi(object)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MdfeEvConfirmaServInput {
    /// Número do protocolo de autorização do MDF-e (15 dígitos).
    pub n_prot: String,
}

/// Dados do evento `110118` (Alteração do Pagamento do Serviço).
#[napi(object)]
#[derive(Debug, Clone)]
pub struct MdfeEvAlteracaoPagtoInput {
    /// Número do protocolo de autorização do MDF-e (15 dígitos).
    pub n_prot: String,
    /// Lista atualizada de objetos `InfPag` (em camelCase ou snake_case).
    pub inf_pag: Vec<Value>,
}

/// Opções de configuração do [`MdfeClient`].
#[napi(object)]
#[derive(Debug, Clone, Default)]
pub struct MdfeClientOptions {
    /// URL base alternativa (ou endpoint `.asmx`) para testes com servidor mock local.
    pub endpoint_override: Option<String>,
}

/// Consulta para o serviço `MDFeDistribuicaoDFe` (`1.00`).
#[napi(object)]
#[derive(Debug, Clone)]
pub struct MdfeDistDFeQueryInput {
    /// Tipo de consulta: `'ultNsu'`, `'specificNsu'` ou `'accessKey'`.
    #[napi(ts_type = "'ultNsu' | 'specificNsu' | 'accessKey'")]
    pub kind: String,
    /// Valor do NSU (1..15 dígitos) ou chave de acesso (44 dígitos).
    pub value: String,
}

/// Dados do protocolo `<protMDFe><infProt>`.
#[napi(object)]
#[derive(Debug, Clone)]
pub struct MdfeProtocolInfoJs {
    pub tp_amb: String,
    pub ver_aplic: String,
    pub ch_mdfe: String,
    pub dh_recbto: String,
    pub protocol_number: Option<String>,
    pub digest_value: Option<String>,
    pub status_code: String,
    pub status_message: String,
}

/// Resposta de `MDFeRecepcaoSinc`.
#[napi(object)]
#[derive(Debug, Clone)]
pub struct MdfeRecepcaoResponseJs {
    pub status_code: String,
    pub status_message: String,
    pub tp_amb: String,
    pub c_uf: String,
    pub ver_aplic: String,
    pub protocol: Option<MdfeProtocolInfoJs>,
    pub prot_mdfe_xml: Option<String>,
    pub signed_mdfe_xml: Option<String>,
    pub mdfe_proc_xml: Option<String>,
    pub raw_xml: String,
}

/// Resposta de `MDFeRecepcaoEvento`.
#[napi(object)]
#[derive(Debug, Clone)]
pub struct MdfeEventoResponseJs {
    pub status_code: String,
    pub status_message: String,
    pub tp_amb: String,
    pub ver_aplic: String,
    pub c_orgao: String,
    pub ch_mdfe: Option<String>,
    pub tp_evento: Option<String>,
    pub x_evento: Option<String>,
    pub n_seq_evento: Option<String>,
    pub dh_reg_evento: Option<String>,
    pub protocol_number: Option<String>,
    pub signed_event_xml: String,
    pub proc_evento_xml: Option<String>,
    pub raw_response: String,
}

/// Resumo de evento vinculado retornado em `MDFeConsulta`.
#[napi(object)]
#[derive(Debug, Clone)]
pub struct MdfeProcEventoResumoJs {
    pub tp_evento: Option<String>,
    pub n_seq_evento: Option<String>,
    pub status_code: Option<String>,
    pub status_message: Option<String>,
    pub protocol_number: Option<String>,
    pub dh_reg_evento: Option<String>,
    pub raw_xml: String,
}

/// Resposta de `MDFeConsulta`.
#[napi(object)]
#[derive(Debug, Clone)]
pub struct MdfeConsultaResponseJs {
    pub status_code: String,
    pub status_message: String,
    pub tp_amb: String,
    pub ver_aplic: String,
    pub c_uf: String,
    pub protocol: Option<MdfeProtocolInfoJs>,
    pub prot_mdfe_xml: Option<String>,
    pub eventos: Vec<MdfeProcEventoResumoJs>,
    pub raw_xml: String,
}

/// Resposta de `MDFeStatusServico`.
#[napi(object)]
#[derive(Debug, Clone)]
pub struct MdfeStatusResponseJs {
    pub status_code: String,
    pub status_message: String,
    pub tp_amb: String,
    pub ver_aplic: String,
    pub c_uf: String,
    pub dh_recbto: Option<String>,
    pub t_med: Option<String>,
    pub dh_retorno: Option<String>,
    pub x_obs: Option<String>,
    pub raw_xml: String,
}

/// Um MDF-e não encerrado em `MDFeConsNaoEnc`.
#[napi(object)]
#[derive(Debug, Clone)]
pub struct MdfeNaoEncItemJs {
    pub ch_mdfe: String,
    pub n_prot: String,
}

/// Resposta de `MDFeConsNaoEnc`.
#[napi(object)]
#[derive(Debug, Clone)]
pub struct MdfeNaoEncResponseJs {
    pub status_code: String,
    pub status_message: String,
    pub tp_amb: String,
    pub ver_aplic: String,
    pub c_uf: String,
    pub itens: Vec<MdfeNaoEncItemJs>,
    pub raw_xml: String,
}

/// Documento descompactado de `<docZip>` em `MDFeDistribuicaoDFe`.
#[napi(object)]
#[derive(Debug, Clone)]
pub struct MdfeDistDFeDocJs {
    pub nsu: String,
    pub schema: String,
    pub xml: String,
}

/// Resposta de `MDFeDistribuicaoDFe`.
#[napi(object)]
#[derive(Debug, Clone)]
pub struct MdfeDistDFeResponseJs {
    pub status_code: String,
    pub status_message: String,
    pub tp_amb: String,
    pub ver_aplic: String,
    pub dh_resp: Option<String>,
    pub ult_nsu: Option<String>,
    pub max_nsu: Option<String>,
    pub docs: Vec<MdfeDistDFeDocJs>,
    pub raw_xml: String,
}

// ── Funções livres MDF-e ────────────────────────────────────────────────────

/// Gera o XML `<MDFe>` (leiaute 3.00, não assinado) a partir de um objeto JSON
/// (aceita chaves em `camelCase` ou `snake_case`).
#[napi(ts_return_type = "string")]
pub fn build_mdfe_xml(data: Value) -> Retorno<String> {
    let executar = || -> Result<String, Falha> {
        let normalized = keys_camel_to_snake(data);
        let parsed: MdfeBuildData = ler("", normalized)?;
        fiscal_mdfe::build_mdfe_xml(&parsed).map_err(fiscal_err)
    };
    Retorno(executar())
}

/// Monta a chave de acesso de 44 dígitos do MDF-e 3.00.
#[napi(ts_return_type = "MdfeAccessKeyOutput")]
pub fn build_mdfe_access_key(params: MdfeAccessKeyInput) -> Retorno<MdfeAccessKeyOutput> {
    let executar = || -> Result<MdfeAccessKeyOutput, Falha> {
        let ak = fiscal_mdfe::build_mdfe_access_key(&MdfeAccessKeyParams {
            state_code: &params.state_code,
            year_month: params.year_month,
            tax_id: &params.tax_id,
            series: params.series,
            number: params.number,
            emission_type: &params.emission_type,
            numeric_code: &params.numeric_code,
        })
        .map_err(fiscal_err)?;
        Ok(MdfeAccessKeyOutput {
            key: ak.key,
            numeric_code: ak.numeric_code,
            check_digit: u32::from(ak.check_digit),
        })
    };
    Retorno(executar())
}

/// Assina o `<infMDFe>` de um XML `<MDFe>` com o algoritmo especificado (`'sha1'` ou `'sha256'`).
#[napi(ts_return_type = "string")]
pub fn sign_mdfe_xml_with_algorithm(
    xml: String,
    private_key: String,
    certificate: String,
    #[napi(ts_arg_type = "'sha1' | 'sha256'")] algorithm: String,
) -> Retorno<String> {
    let executar = || -> Result<String, Falha> {
        let alg = parse_algorithm(&algorithm)?;
        fiscal_mdfe::sign_mdfe_xml_with_algorithm(&xml, &private_key, &certificate, alg)
            .map_err(fiscal_err)
    };
    Retorno(executar())
}

/// Assina o `<infEvento>` de um XML `<eventoMDFe>` com o algoritmo especificado (`'sha1'` ou `'sha256'`).
#[napi(ts_return_type = "string")]
pub fn sign_mdfe_event_xml_with_algorithm(
    xml: String,
    private_key: String,
    certificate: String,
    #[napi(ts_arg_type = "'sha1' | 'sha256'")] algorithm: String,
) -> Retorno<String> {
    let executar = || -> Result<String, Falha> {
        let alg = parse_algorithm(&algorithm)?;
        fiscal_mdfe::sign_mdfe_event_xml_with_algorithm(&xml, &private_key, &certificate, alg)
            .map_err(fiscal_err)
    };
    Retorno(executar())
}

/// Gera e insere `<infMDFeSupl><qrCodMDFe>` no XML do MDF-e.
///
/// Em emissão normal (`tpEmis = 1`), `privateKeyPem` é opcional.
/// Em contingência (`tpEmis = 2`), `privateKeyPem` é obrigatório para assinar `&sign=`.
#[napi(ts_return_type = "string")]
pub fn put_mdfe_qr_code(xml: String, private_key_pem: Option<String>) -> Retorno<String> {
    Retorno(fiscal_mdfe::put_mdfe_qr_code(&xml, private_key_pem.as_deref()).map_err(fiscal_err))
}

/// Anexa `<protMDFe>` ao `<MDFe>` assinado gerando `<mdfeProc versao="3.00">`.
#[napi(ts_return_type = "string")]
pub fn attach_mdfe_protocol(signed_mdfe_xml: String, response_xml: String) -> Retorno<String> {
    Retorno(fiscal_mdfe::attach_mdfe_protocol(&signed_mdfe_xml, &response_xml).map_err(fiscal_err))
}

/// Anexa `<retEventoMDFe>` ao `<eventoMDFe>` assinado gerando `<procEventoMDFe versao="3.00">`.
#[napi(ts_return_type = "string")]
pub fn attach_mdfe_event_protocol(
    signed_event_xml: String,
    response_xml: String,
) -> Retorno<String> {
    Retorno(
        fiscal_mdfe::attach_mdfe_event_protocol(&signed_event_xml, &response_xml)
            .map_err(fiscal_err),
    )
}

/// Executa validação estrutural pré-transmissão de um XML `<MDFe>` assinado.
#[napi(ts_return_type = "void")]
pub fn validate_mdfe_xml(xml: String) -> Retorno<()> {
    Retorno(fiscal_mdfe::validate_mdfe_xml(&xml).map_err(fiscal_err))
}

// ── Builders dos 7 eventos MDF-e 3.00 ───────────────────────────────────────

/// Monta qualquer um dos 7 eventos MDF-e 3.00 a partir de um objeto `MdfeEvento`.
#[napi(ts_return_type = "string")]
pub fn build_mdfe_event_xml(evento: Value) -> Retorno<String> {
    let executar = || -> Result<String, Falha> {
        let normalized = keys_camel_to_snake(evento);
        let parsed: MdfeEvento = ler("", normalized)?;
        fiscal_mdfe::build_mdfe_event_xml(&parsed).map_err(fiscal_err)
    };
    Retorno(executar())
}

/// Evento `110111` — Cancelamento (`<evCancMDFe>`).
#[napi(ts_return_type = "string")]
pub fn build_mdfe_cancelamento_xml(
    header: MdfeEventoHeaderInput,
    ev: MdfeEvCancInput,
) -> Retorno<String> {
    let executar = || -> Result<String, Falha> {
        fiscal_mdfe::build_cancelamento_mdfe_xml(header.try_into()?, ev.into()).map_err(fiscal_err)
    };
    Retorno(executar())
}

/// Evento `110112` — Encerramento (`<evEncMDFe>`).
#[napi(ts_return_type = "string")]
pub fn build_mdfe_encerramento_xml(
    header: MdfeEventoHeaderInput,
    ev: MdfeEvEncInput,
) -> Retorno<String> {
    let executar = || -> Result<String, Falha> {
        fiscal_mdfe::build_encerramento_mdfe_xml(header.try_into()?, ev.into()).map_err(fiscal_err)
    };
    Retorno(executar())
}

/// Evento `110114` — Inclusão de Condutor (`<evIncCondutorMDFe>`).
#[napi(ts_return_type = "string")]
pub fn build_mdfe_inclusao_condutor_xml(
    header: MdfeEventoHeaderInput,
    ev: MdfeEvIncCondutorInput,
) -> Retorno<String> {
    let executar = || -> Result<String, Falha> {
        fiscal_mdfe::build_inclusao_condutor_mdfe_xml(header.try_into()?, ev.into())
            .map_err(fiscal_err)
    };
    Retorno(executar())
}

/// Evento `110115` — Inclusão de DF-e (`<evIncDFeMDFe>`).
#[napi(ts_return_type = "string")]
pub fn build_mdfe_inclusao_dfe_xml(
    header: MdfeEventoHeaderInput,
    ev: MdfeEvIncDfeInput,
) -> Retorno<String> {
    let executar = || -> Result<String, Falha> {
        fiscal_mdfe::build_inclusao_dfe_mdfe_xml(header.try_into()?, ev.into()).map_err(fiscal_err)
    };
    Retorno(executar())
}

/// Evento `110116` — Pagamento Operação de Transporte (`<evPagtoOperMDFe>`).
#[napi(ts_return_type = "string")]
pub fn build_mdfe_pagamento_operacao_xml(
    header: MdfeEventoHeaderInput,
    ev: MdfeEvPagtoOperInput,
) -> Retorno<String> {
    let executar = || -> Result<String, Falha> {
        fiscal_mdfe::build_pagamento_operacao_mdfe_xml(header.try_into()?, ev.try_into()?)
            .map_err(fiscal_err)
    };
    Retorno(executar())
}

/// Evento `110117` — Confirmação do Serviço de Transporte (`<evConfirmaServMDFe>`).
#[napi(ts_return_type = "string")]
pub fn build_mdfe_confirmacao_servico_xml(
    header: MdfeEventoHeaderInput,
    ev: MdfeEvConfirmaServInput,
) -> Retorno<String> {
    let executar = || -> Result<String, Falha> {
        fiscal_mdfe::build_confirmacao_servico_mdfe_xml(header.try_into()?, ev.into())
            .map_err(fiscal_err)
    };
    Retorno(executar())
}

/// Evento `110118` — Alteração do Pagamento do Serviço (`<evAlteracaoPagtoServMDFe>`).
#[napi(ts_return_type = "string")]
pub fn build_mdfe_alteracao_pagamento_xml(
    header: MdfeEventoHeaderInput,
    ev: MdfeEvAlteracaoPagtoInput,
) -> Retorno<String> {
    let executar = || -> Result<String, Falha> {
        fiscal_mdfe::build_alteracao_pagamento_mdfe_xml(header.try_into()?, ev.try_into()?)
            .map_err(fiscal_err)
    };
    Retorno(executar())
}

// ── Cliente SVRS MDF-e 3.00 ─────────────────────────────────────────────────

/// Cliente assíncrono mTLS para os 6 serviços SVRS do MDF-e 3.00 + 7 eventos.
#[napi]
pub struct MdfeClient {
    inner: InnerMdfeClient,
}

#[napi]
impl MdfeClient {
    /// Cria um cliente MDF-e a partir do buffer PFX (certificado A1) e senha.
    #[napi(constructor)]
    pub fn new(
        env: Env,
        pfx_buffer: Buffer,
        passphrase: String,
        options: Option<MdfeClientOptions>,
    ) -> napi::Result<Self> {
        let criar = || -> Result<Self, Falha> {
            let mut inner =
                InnerMdfeClient::new(pfx_buffer.as_ref(), &passphrase).map_err(fiscal_err)?;
            if let Some(url) = options.and_then(|o| o.endpoint_override) {
                inner = inner.with_endpoint_override(url);
            }
            Ok(Self { inner })
        };
        criar().map_err(|e| e.para_js(env.raw()))
    }

    /// 1. `MDFeRecepcaoSinc` (`3.00`) — envia `<MDFe>` assinado (compactado em GZip + Base64).
    #[napi(ts_return_type = "Promise<MdfeRecepcaoResponseJs>")]
    pub async fn recepcao_sinc(
        &self,
        signed_mdfe_xml: String,
        #[napi(ts_arg_type = "'1' | '2' | 'production' | 'homologation'")] environment: String,
    ) -> Retorno<MdfeRecepcaoResponseJs> {
        let executar = async || -> Result<MdfeRecepcaoResponseJs, Falha> {
            let env = parse_env(&environment)?;
            let resp = self
                .inner
                .recepcao_sinc(&signed_mdfe_xml, env)
                .await
                .map_err(fiscal_err)?;
            Ok(resp.into())
        };
        Retorno(executar().await)
    }

    /// 2. `MDFeRecepcaoEvento` (`3.00`) — envia `<eventoMDFe>` (assina automaticamente se necessário).
    #[napi(ts_return_type = "Promise<MdfeEventoResponseJs>")]
    pub async fn recepcao_evento(
        &self,
        event_xml: String,
        uf: String,
        #[napi(ts_arg_type = "'1' | '2' | 'production' | 'homologation'")] environment: String,
    ) -> Retorno<MdfeEventoResponseJs> {
        let executar = async || -> Result<MdfeEventoResponseJs, Falha> {
            let env = parse_env(&environment)?;
            let resp = self
                .inner
                .recepcao_evento(&event_xml, &uf, env)
                .await
                .map_err(fiscal_err)?;
            Ok(resp.into())
        };
        Retorno(executar().await)
    }

    /// Evento `110111` — Cancelamento.
    #[napi(ts_return_type = "Promise<MdfeEventoResponseJs>")]
    pub async fn cancelar(
        &self,
        header: MdfeEventoHeaderInput,
        ev: MdfeEvCancInput,
        uf: String,
        #[napi(ts_arg_type = "'1' | '2' | 'production' | 'homologation'")] environment: String,
    ) -> Retorno<MdfeEventoResponseJs> {
        let executar = async || -> Result<MdfeEventoResponseJs, Falha> {
            let env = parse_env(&environment)?;
            let resp = self
                .inner
                .cancelar(header.try_into()?, ev.into(), &uf, env)
                .await
                .map_err(fiscal_err)?;
            Ok(resp.into())
        };
        Retorno(executar().await)
    }

    /// Evento `110112` — Encerramento.
    #[napi(ts_return_type = "Promise<MdfeEventoResponseJs>")]
    pub async fn encerrar(
        &self,
        header: MdfeEventoHeaderInput,
        ev: MdfeEvEncInput,
        uf: String,
        #[napi(ts_arg_type = "'1' | '2' | 'production' | 'homologation'")] environment: String,
    ) -> Retorno<MdfeEventoResponseJs> {
        let executar = async || -> Result<MdfeEventoResponseJs, Falha> {
            let env = parse_env(&environment)?;
            let resp = self
                .inner
                .encerrar(header.try_into()?, ev.into(), &uf, env)
                .await
                .map_err(fiscal_err)?;
            Ok(resp.into())
        };
        Retorno(executar().await)
    }

    /// Evento `110114` — Inclusão de Condutor.
    #[napi(ts_return_type = "Promise<MdfeEventoResponseJs>")]
    pub async fn incluir_condutor(
        &self,
        header: MdfeEventoHeaderInput,
        ev: MdfeEvIncCondutorInput,
        uf: String,
        #[napi(ts_arg_type = "'1' | '2' | 'production' | 'homologation'")] environment: String,
    ) -> Retorno<MdfeEventoResponseJs> {
        let executar = async || -> Result<MdfeEventoResponseJs, Falha> {
            let env = parse_env(&environment)?;
            let resp = self
                .inner
                .incluir_condutor(header.try_into()?, ev.into(), &uf, env)
                .await
                .map_err(fiscal_err)?;
            Ok(resp.into())
        };
        Retorno(executar().await)
    }

    /// Evento `110115` — Inclusão de DF-e.
    #[napi(ts_return_type = "Promise<MdfeEventoResponseJs>")]
    pub async fn incluir_dfe(
        &self,
        header: MdfeEventoHeaderInput,
        ev: MdfeEvIncDfeInput,
        uf: String,
        #[napi(ts_arg_type = "'1' | '2' | 'production' | 'homologation'")] environment: String,
    ) -> Retorno<MdfeEventoResponseJs> {
        let executar = async || -> Result<MdfeEventoResponseJs, Falha> {
            let env = parse_env(&environment)?;
            let resp = self
                .inner
                .incluir_dfe(header.try_into()?, ev.into(), &uf, env)
                .await
                .map_err(fiscal_err)?;
            Ok(resp.into())
        };
        Retorno(executar().await)
    }

    /// Evento `110116` — Pagamento Operação de Transporte.
    #[napi(ts_return_type = "Promise<MdfeEventoResponseJs>")]
    pub async fn pagamento_operacao(
        &self,
        header: MdfeEventoHeaderInput,
        ev: MdfeEvPagtoOperInput,
        uf: String,
        #[napi(ts_arg_type = "'1' | '2' | 'production' | 'homologation'")] environment: String,
    ) -> Retorno<MdfeEventoResponseJs> {
        let executar = async || -> Result<MdfeEventoResponseJs, Falha> {
            let env = parse_env(&environment)?;
            let resp = self
                .inner
                .pagamento_operacao(header.try_into()?, ev.try_into()?, &uf, env)
                .await
                .map_err(fiscal_err)?;
            Ok(resp.into())
        };
        Retorno(executar().await)
    }

    /// Evento `110117` — Confirmação do Serviço de Transporte.
    #[napi(ts_return_type = "Promise<MdfeEventoResponseJs>")]
    pub async fn confirmacao_servico(
        &self,
        header: MdfeEventoHeaderInput,
        ev: MdfeEvConfirmaServInput,
        uf: String,
        #[napi(ts_arg_type = "'1' | '2' | 'production' | 'homologation'")] environment: String,
    ) -> Retorno<MdfeEventoResponseJs> {
        let executar = async || -> Result<MdfeEventoResponseJs, Falha> {
            let env = parse_env(&environment)?;
            let resp = self
                .inner
                .confirmacao_servico(header.try_into()?, ev.into(), &uf, env)
                .await
                .map_err(fiscal_err)?;
            Ok(resp.into())
        };
        Retorno(executar().await)
    }

    /// Evento `110118` — Alteração do Pagamento do Serviço.
    #[napi(ts_return_type = "Promise<MdfeEventoResponseJs>")]
    pub async fn alteracao_pagamento(
        &self,
        header: MdfeEventoHeaderInput,
        ev: MdfeEvAlteracaoPagtoInput,
        uf: String,
        #[napi(ts_arg_type = "'1' | '2' | 'production' | 'homologation'")] environment: String,
    ) -> Retorno<MdfeEventoResponseJs> {
        let executar = async || -> Result<MdfeEventoResponseJs, Falha> {
            let env = parse_env(&environment)?;
            let resp = self
                .inner
                .alteracao_pagamento(header.try_into()?, ev.try_into()?, &uf, env)
                .await
                .map_err(fiscal_err)?;
            Ok(resp.into())
        };
        Retorno(executar().await)
    }

    /// 3. `MDFeConsulta` (`3.00`) — consulta situação do MDF-e por chave.
    #[napi(ts_return_type = "Promise<MdfeConsultaResponseJs>")]
    pub async fn consultar(
        &self,
        ch_mdfe: String,
        uf: String,
        #[napi(ts_arg_type = "'1' | '2' | 'production' | 'homologation'")] environment: String,
    ) -> Retorno<MdfeConsultaResponseJs> {
        let executar = async || -> Result<MdfeConsultaResponseJs, Falha> {
            let env = parse_env(&environment)?;
            let resp = self
                .inner
                .consultar(&ch_mdfe, &uf, env)
                .await
                .map_err(fiscal_err)?;
            Ok(resp.into())
        };
        Retorno(executar().await)
    }

    /// 4. `MDFeStatusServico` (`3.00`) — consulta status do serviço SVRS.
    #[napi(ts_return_type = "Promise<MdfeStatusResponseJs>")]
    pub async fn status_servico(
        &self,
        uf: String,
        #[napi(ts_arg_type = "'1' | '2' | 'production' | 'homologation'")] environment: String,
    ) -> Retorno<MdfeStatusResponseJs> {
        let executar = async || -> Result<MdfeStatusResponseJs, Falha> {
            let env = parse_env(&environment)?;
            let resp = self
                .inner
                .status_servico(&uf, env)
                .await
                .map_err(fiscal_err)?;
            Ok(resp.into())
        };
        Retorno(executar().await)
    }

    /// 5. `MDFeConsNaoEnc` (`3.00`) — consulta MDF-es não encerrados de um CNPJ ou CPF.
    #[napi(ts_return_type = "Promise<MdfeNaoEncResponseJs>")]
    pub async fn consultar_nao_encerrados(
        &self,
        tax_id: String,
        uf: String,
        #[napi(ts_arg_type = "'1' | '2' | 'production' | 'homologation'")] environment: String,
    ) -> Retorno<MdfeNaoEncResponseJs> {
        let executar = async || -> Result<MdfeNaoEncResponseJs, Falha> {
            let env = parse_env(&environment)?;
            let resp = self
                .inner
                .consultar_nao_encerrados(&tax_id, &uf, env)
                .await
                .map_err(fiscal_err)?;
            Ok(resp.into())
        };
        Retorno(executar().await)
    }

    /// 6. `MDFeDistribuicaoDFe` (`1.00`) — consulta documentos destinados.
    #[napi(ts_return_type = "Promise<MdfeDistDFeResponseJs>")]
    pub async fn distribuicao_dfe(
        &self,
        tax_id: String,
        query: MdfeDistDFeQueryInput,
        uf: String,
        #[napi(ts_arg_type = "'1' | '2' | 'production' | 'homologation'")] environment: String,
    ) -> Retorno<MdfeDistDFeResponseJs> {
        let executar = async || -> Result<MdfeDistDFeResponseJs, Falha> {
            let env = parse_env(&environment)?;
            let q = match query.kind.as_str() {
                "ultNsu" | "ult_nsu" => MdfeDistDFeQuery::UltNsu(query.value),
                "specificNsu" | "specific_nsu" => MdfeDistDFeQuery::SpecificNsu(query.value),
                "accessKey" | "access_key" => MdfeDistDFeQuery::AccessKey(query.value),
                other => {
                    return Err(Falha::entrada(
                        "query.kind",
                        format!(
                            "esperado 'ultNsu', 'specificNsu' ou 'accessKey', recebido '{other}'"
                        ),
                    ));
                }
            };
            let resp = self
                .inner
                .distribuicao_dfe(&tax_id, &q, &uf, env)
                .await
                .map_err(fiscal_err)?;
            Ok(resp.into())
        };
        Retorno(executar().await)
    }
}

// ── Conversões auxiliares ───────────────────────────────────────────────────

impl TryFrom<MdfeEventoHeaderInput> for MdfeEventoHeader {
    type Error = Falha;

    fn try_from(h: MdfeEventoHeaderInput) -> Result<Self, Self::Error> {
        let seq = h.n_seq_evento.unwrap_or(1);
        let seq_u16 = u16::try_from(seq)
            .map_err(|_| Falha::entrada("nSeqEvento", format!("valor fora da faixa: {seq}")))?;
        Ok(Self {
            c_orgao: h.c_orgao,
            tp_amb: h.tp_amb,
            tax_id: h.tax_id,
            ch_mdfe: h.ch_mdfe,
            dh_evento: h.dh_evento,
            n_seq_evento: seq_u16,
            inf_solic_nff: None,
            inf_paa: None,
        })
    }
}

impl From<MdfeEvCancInput> for EvCancMdfe {
    fn from(v: MdfeEvCancInput) -> Self {
        Self {
            n_prot: v.n_prot,
            x_just: v.x_just,
        }
    }
}

impl From<MdfeEvEncInput> for EvEncMdfe {
    fn from(v: MdfeEvEncInput) -> Self {
        Self {
            n_prot: v.n_prot,
            dt_enc: v.dt_enc,
            c_uf: v.c_uf,
            c_mun: v.c_mun,
            ind_enc_por_terceiro: v.ind_enc_por_terceiro,
        }
    }
}

impl From<MdfeEvIncCondutorInput> for EvIncCondutorMdfe {
    fn from(v: MdfeEvIncCondutorInput) -> Self {
        Self {
            x_nome: v.x_nome,
            cpf: v.cpf,
        }
    }
}

impl From<MdfeEvIncDfeInput> for EvIncDfeMdfe {
    fn from(v: MdfeEvIncDfeInput) -> Self {
        Self {
            n_prot: v.n_prot,
            c_mun_carrega: v.c_mun_carrega,
            x_mun_carrega: v.x_mun_carrega,
            inf_doc: v
                .inf_doc
                .into_iter()
                .map(|d| IncDfeDoc {
                    c_mun_descarga: d.c_mun_descarga,
                    x_mun_descarga: d.x_mun_descarga,
                    ch_nfe: d.ch_nfe,
                })
                .collect(),
        }
    }
}

impl TryFrom<MdfeEvPagtoOperInput> for EvPagtoOperMdfe {
    type Error = Falha;

    fn try_from(v: MdfeEvPagtoOperInput) -> Result<Self, Self::Error> {
        let inf_pag: Vec<InfPag> = v
            .inf_pag
            .into_iter()
            .map(|item| ler("infPag", keys_camel_to_snake(item)))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            n_prot: v.n_prot,
            inf_viagens: InfViagens {
                qtd_viagens: v.inf_viagens.qtd_viagens,
                nro_viagem: v.inf_viagens.nro_viagem,
            },
            inf_pag,
        })
    }
}

impl From<MdfeEvConfirmaServInput> for EvConfirmaServMdfe {
    fn from(v: MdfeEvConfirmaServInput) -> Self {
        Self { n_prot: v.n_prot }
    }
}

impl TryFrom<MdfeEvAlteracaoPagtoInput> for EvAlteracaoPagtoServMdfe {
    type Error = Falha;

    fn try_from(v: MdfeEvAlteracaoPagtoInput) -> Result<Self, Self::Error> {
        let inf_pag: Vec<InfPag> = v
            .inf_pag
            .into_iter()
            .map(|item| ler("infPag", keys_camel_to_snake(item)))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            n_prot: v.n_prot,
            inf_pag,
        })
    }
}

impl From<MdfeProtocolInfo> for MdfeProtocolInfoJs {
    fn from(p: MdfeProtocolInfo) -> Self {
        Self {
            tp_amb: p.tp_amb,
            ver_aplic: p.ver_aplic,
            ch_mdfe: p.ch_mdfe,
            dh_recbto: p.dh_recbto,
            protocol_number: p.protocol_number,
            digest_value: p.digest_value,
            status_code: p.status_code,
            status_message: p.status_message,
        }
    }
}

impl From<MdfeRecepcaoResponse> for MdfeRecepcaoResponseJs {
    fn from(r: MdfeRecepcaoResponse) -> Self {
        let mdfe_proc_xml = r.to_mdfe_proc_xml().ok();
        Self {
            status_code: r.status_code,
            status_message: r.status_message,
            tp_amb: r.tp_amb,
            c_uf: r.c_uf,
            ver_aplic: r.ver_aplic,
            protocol: r.protocol.map(Into::into),
            prot_mdfe_xml: r.prot_mdfe_xml,
            signed_mdfe_xml: r.signed_mdfe_xml,
            mdfe_proc_xml,
            raw_xml: r.raw_xml,
        }
    }
}

impl From<MdfeEventoResponse> for MdfeEventoResponseJs {
    fn from(r: MdfeEventoResponse) -> Self {
        let proc_evento_xml = r.to_proc_evento_xml().ok();
        Self {
            status_code: r.status_code,
            status_message: r.status_message,
            tp_amb: r.tp_amb,
            ver_aplic: r.ver_aplic,
            c_orgao: r.c_orgao,
            ch_mdfe: r.ch_mdfe,
            tp_evento: r.tp_evento,
            x_evento: r.x_evento,
            n_seq_evento: r.n_seq_evento,
            dh_reg_evento: r.dh_reg_evento,
            protocol_number: r.protocol_number,
            signed_event_xml: r.signed_event_xml,
            proc_evento_xml,
            raw_response: r.raw_response,
        }
    }
}

impl From<MdfeProcEventoResumo> for MdfeProcEventoResumoJs {
    fn from(e: MdfeProcEventoResumo) -> Self {
        Self {
            tp_evento: e.tp_evento,
            n_seq_evento: e.n_seq_evento,
            status_code: e.status_code,
            status_message: e.status_message,
            protocol_number: e.protocol_number,
            dh_reg_evento: e.dh_reg_evento,
            raw_xml: e.raw_xml,
        }
    }
}

impl From<MdfeConsultaResponse> for MdfeConsultaResponseJs {
    fn from(r: MdfeConsultaResponse) -> Self {
        Self {
            status_code: r.status_code,
            status_message: r.status_message,
            tp_amb: r.tp_amb,
            ver_aplic: r.ver_aplic,
            c_uf: r.c_uf,
            protocol: r.protocol.map(Into::into),
            prot_mdfe_xml: r.prot_mdfe_xml,
            eventos: r.eventos.into_iter().map(Into::into).collect(),
            raw_xml: r.raw_xml,
        }
    }
}

impl From<MdfeStatusResponse> for MdfeStatusResponseJs {
    fn from(r: MdfeStatusResponse) -> Self {
        Self {
            status_code: r.status_code,
            status_message: r.status_message,
            tp_amb: r.tp_amb,
            ver_aplic: r.ver_aplic,
            c_uf: r.c_uf,
            dh_recbto: r.dh_recbto,
            t_med: r.t_med,
            dh_retorno: r.dh_retorno,
            x_obs: r.x_obs,
            raw_xml: r.raw_xml,
        }
    }
}

impl From<MdfeNaoEncItem> for MdfeNaoEncItemJs {
    fn from(i: MdfeNaoEncItem) -> Self {
        Self {
            ch_mdfe: i.ch_mdfe,
            n_prot: i.n_prot,
        }
    }
}

impl From<MdfeNaoEncResponse> for MdfeNaoEncResponseJs {
    fn from(r: MdfeNaoEncResponse) -> Self {
        Self {
            status_code: r.status_code,
            status_message: r.status_message,
            tp_amb: r.tp_amb,
            ver_aplic: r.ver_aplic,
            c_uf: r.c_uf,
            itens: r.itens.into_iter().map(Into::into).collect(),
            raw_xml: r.raw_xml,
        }
    }
}

impl From<MdfeDistDFeDoc> for MdfeDistDFeDocJs {
    fn from(d: MdfeDistDFeDoc) -> Self {
        Self {
            nsu: d.nsu,
            schema: d.schema,
            xml: d.xml,
        }
    }
}

impl From<MdfeDistDFeResponse> for MdfeDistDFeResponseJs {
    fn from(r: MdfeDistDFeResponse) -> Self {
        Self {
            status_code: r.status_code,
            status_message: r.status_message,
            tp_amb: r.tp_amb,
            ver_aplic: r.ver_aplic,
            dh_resp: r.dh_resp,
            ult_nsu: r.ult_nsu,
            max_nsu: r.max_nsu,
            docs: r.docs.into_iter().map(Into::into).collect(),
            raw_xml: r.raw_xml,
        }
    }
}

fn parse_algorithm(s: &str) -> Result<SignatureAlgorithm, Falha> {
    match s.to_ascii_lowercase().as_str() {
        "sha1" | "sha-1" => Ok(SignatureAlgorithm::Sha1),
        "sha256" | "sha-256" => Ok(SignatureAlgorithm::Sha256),
        _ => Err(Falha::entrada(
            "algorithm",
            format!("esperado 'sha1' ou 'sha256', recebido '{s}'"),
        )),
    }
}

fn parse_env(s: &str) -> Result<SefazEnvironment, Falha> {
    match s.to_ascii_lowercase().as_str() {
        "1" | "production" | "producao" => Ok(SefazEnvironment::Production),
        "2" | "homologation" | "homologacao" => Ok(SefazEnvironment::Homologation),
        _ => Err(Falha::entrada(
            "environment",
            format!("esperado '1', '2', 'production' ou 'homologation', recebido '{s}'"),
        )),
    }
}

fn fiscal_err(err: FiscalError) -> Falha {
    match &err {
        FiscalError::SefazRejection { code, message } => {
            Falha::nova("REJEICAO_SEFAZ", format!("[{code}] {message}"))
                .com("cStat", code.as_str())
                .com("xMotivo", message.as_str())
        }
        FiscalError::Certificate(_) => Falha::nova("CERTIFICADO", err.to_string()),
        FiscalError::Network(_) => Falha::nova("REDE", err.to_string()),
        FiscalError::InvalidStateCode(_) => Falha::nova("UF_INVALIDA", err.to_string()),
        FiscalError::XmlGeneration(_) => Falha::nova("XML_GERACAO", err.to_string()),
        FiscalError::XmlParsing(_) => Falha::nova("XML_INVALIDO", err.to_string()),
        _ => Falha::nova("ERRO_FISCAL", err.to_string()),
    }
}

/// Converte recursivamente chaves `camelCase` de objetos JSON para `snake_case`
/// (chaves já em `snake_case` permanecem inalteradas).
fn keys_camel_to_snake(val: Value) -> Value {
    match val {
        Value::Object(map) => {
            let mut out = Map::with_capacity(map.len());
            for (k, v) in map {
                out.insert(to_snake(&k), keys_camel_to_snake(v));
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.into_iter().map(keys_camel_to_snake).collect()),
        other => other,
    }
}

fn to_snake(key: &str) -> String {
    let mut out = String::with_capacity(key.len() + 4);
    for (i, ch) in key.chars().enumerate() {
        if ch.is_ascii_uppercase() {
            if i > 0 && !out.ends_with('_') {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}
