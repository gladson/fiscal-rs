//! Provedor **EL** (E&L Produções de Software) — ABRASF `2.04` JAX-WS (`NfseWSService`).
//!
//! Implementado conforme o WSDL e XSD oficiais publicados pelo servidor em
//! produção de Porto Velho/RO:
//! `https://nfse-backend.portovelho.ro.gov.br/producao/NfseWSService?wsdl` e `?xsd=1`.
//!
//! Particularidades confirmadas no WSDL oficial (`NfseWSService`):
//! - Namespace SOAP: `http://nfse.abrasf.org.br`, estilo `document/literal`,
//!   `SOAPAction: http://nfse.abrasf.org.br/{Operacao}`.
//! - Corpo SOAP encapsulado em `<nfse:{Op}><nfse:{Op}Request><nfseCabecMsg>...
//!   </nfseCabecMsg><nfseDadosMsg>...</nfseDadosMsg></nfse:{Op}Request></nfse:{Op}>`.
//! - 10 operações WSDL (sem `ConsultarSituacaoLoteRps`):
//!   `GerarNfse`, `RecepcionarLoteRps`, `RecepcionarLoteRpsSincrono`,
//!   `CancelarNfse`, `SubstituirNfse`, `ConsultarLoteRps`, `ConsultarNfsePorRps`,
//!   `ConsultarNfsePorFaixa`, `ConsultarNfseServicoPrestado` e
//!   `ConsultarNfseServicoTomado`.
//! - Suporte a mTLS (e-CNPJ A1) e credenciais opcionais (`token` Bearer ou
//!   `usuario`/`senha` Basic) via `ProviderCtx::credenciais`.
//!
//! Municípios mapeados no catálogo:
//! - Porto Velho/RO (`1100205`)
//!
//! Outros municípios que utilizam E&L podem operar via `ProviderCtx::endpoint_override`.

#![cfg(feature = "client")]

use base64::Engine as _;

use crate::abrasf::transport::{build_cabecalho, escape_xml};
use crate::abrasf::{
    self, AbrasfProfile, parse_cancelamento_output, parse_consulta_lote_output, parse_emit_output,
    parse_lista_output, parse_lote_output, parse_resposta_abrasf, parse_substituicao_output,
};
use crate::capabilities::{AutenticacaoSuportada, ProviderCapabilities};
use crate::catalog::{DestinoNfse, resolve_municipio};
use crate::error::{MunError, Result};
use crate::model::{
    Ambiente, CancelInput, ConsultaFaixaInput, ConsultaListaOutput, ConsultaLoteOutput,
    ConsultaPeriodoInput, ConsultaRpsInput, EmitInput, EmitOutput, LoteInput, LoteOutput,
    SubstituirInput, TipoConsultaPeriodo,
};
use crate::provider::{MunicipalProvider, ProviderCtx};
use crate::providers::Endpoints;

const SOAP11_NS: &str = "http://schemas.xmlsoap.org/soap/envelope/";

/// **EL** — E&L Produções de Software (`NfseWSService`, ABRASF 2.04).
pub struct El;

/// Instância estática do provedor EL.
pub static EL: El = El;

impl El {
    /// Endpoints de Porto Velho/RO (produção confirmada no WSDL oficial).
    /// Não há URL pública de homologação configurada; em `Ambiente::Homologacao`,
    /// informe `ProviderCtx::endpoint_override`.
    pub const ENDPOINTS: Endpoints = Endpoints {
        homologacao: "",
        producao: "https://nfse-backend.portovelho.ro.gov.br/producao/NfseWSService",
    };

    /// Perfil ABRASF 2.04 do provedor EL.
    pub const fn profile() -> AbrasfProfile {
        AbrasfProfile::v2_04()
    }

    /// Capacidades confirmadas no WSDL oficial `NfseWSService`.
    pub const fn caps() -> ProviderCapabilities {
        let mut c = ProviderCapabilities::abrasf_completo();
        // O WSDL oficial NfseWSService (ABRASF 2.04) não expõe ConsultarSituacaoLoteRps.
        c.consultar_situacao_lote = false;
        c.autenticacao = AutenticacaoSuportada {
            mtls: true,
            usuario_senha: true,
            token: true,
        };
        c
    }
}

/// Monta o envelope SOAP 1.1 JAX-WS exigido pelo XSD oficial da E&L
/// (`<nfse:{op}><nfse:{op}Request><nfseCabecMsg>...<nfseDadosMsg>...</nfse:{op}Request></nfse:{op}>`).
pub fn montar_envelope_el(operacao: &str, payload_xml: &str, profile: &AbrasfProfile) -> String {
    let cabec = escape_xml(&build_cabecalho(profile));
    let dados = escape_xml(payload_xml);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
<soapenv:Envelope xmlns:soapenv=\"{SOAP11_NS}\" xmlns:nfse=\"{}\">\
<soapenv:Body>\
<nfse:{operacao}>\
<nfse:{operacao}Request>\
<nfseCabecMsg>{cabec}</nfseCabecMsg>\
<nfseDadosMsg>{dados}</nfseDadosMsg>\
</nfse:{operacao}Request>\
</nfse:{operacao}>\
</soapenv:Body>\
</soapenv:Envelope>",
        profile.namespace_servico
    )
}

/// Transmite o envelope SOAP ao endpoint EL, respeitando `EnvioIncerto` nas
/// operações de escrita sem reenvio automático.
async fn post_el(
    ctx: &ProviderCtx,
    endpoint: &str,
    operacao: &str,
    envelope: &str,
    profile: &AbrasfProfile,
    identificador_envio: Option<&str>,
) -> Result<(u16, String)> {
    let http = ctx.http_client()?;
    let url = ctx.resolver_endpoint(endpoint);
    let action = profile.soap_action(operacao);

    let mut req = http
        .post(url)
        .header("Content-Type", "text/xml; charset=utf-8")
        .header("SOAPAction", action);

    if let Some(cred) = &ctx.credenciais {
        if let Some(token) = cred
            .token
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            req = req.header("Authorization", format!("Bearer {token}"));
        } else if let (Some(u), Some(s)) = (
            cred.usuario.as_deref().filter(|v| !v.is_empty()),
            cred.senha.as_deref().filter(|v| !v.is_empty()),
        ) {
            let b64 = base64::engine::general_purpose::STANDARD.encode(format!("{u}:{s}"));
            req = req.header("Authorization", format!("Basic {b64}"));
        }
    }

    let resp =
        req.body(envelope.to_owned())
            .send()
            .await
            .map_err(|e| match identificador_envio {
                Some(id) if !e.is_connect() => MunError::EnvioIncerto {
                    identificador: id.to_owned(),
                    motivo: format!("falha de rede após envio: {e}"),
                },
                _ => MunError::Transporte(format!("EL SOAP: {e}")),
            })?;

    let status = resp.status().as_u16();
    let body = resp.text().await.map_err(|e| match identificador_envio {
        Some(id) => MunError::EnvioIncerto {
            identificador: id.to_owned(),
            motivo: format!("falha ao ler resposta após envio: {e}"),
        },
        None => MunError::Transporte(format!("EL leitura resposta: {e}")),
    })?;

    if status >= 500
        && let Some(id) = identificador_envio
        && parse_resposta_abrasf(&body).mensagens.is_empty()
    {
        return Err(MunError::EnvioIncerto {
            identificador: id.to_owned(),
            motivo: format!("HTTP {status}"),
        });
    }

    Ok((status, body))
}

/// Valida município/ambiente e resolve o endpoint EL antes de qualquer acesso à rede.
///
/// - Municípios mapeados para outro provedor ou Padrão Nacional são recusados
///   mesmo com `endpoint_override`.
/// - Em `Ambiente::Homologacao` sem `endpoint_override`, recusa com erro tipado
///   quando o município não possui URL de homologação dedicada (jamais envia
///   para produção).
/// - Sem município mapeado para EL e sem `endpoint_override`, recusa antes da rede.
fn validar_e_resolver_endpoint_el(ibge: Option<&str>, ctx: &ProviderCtx) -> Result<String> {
    let override_url = ctx
        .endpoint_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let cod = ibge.map(str::trim).filter(|s| !s.is_empty());

    if let Some(c) = cod {
        match resolve_municipio(c) {
            Some(DestinoNfse::Municipal(b)) if b.provedor == "EL" => {
                if let Some(ov) = override_url {
                    return Ok(ov.to_owned());
                }
                return match ctx.ambiente {
                    Ambiente::Producao => Ok(b.endpoint_producao),
                    Ambiente::Homologacao => {
                        let hom = b.endpoint_homologacao.trim();
                        if hom.is_empty() {
                            Err(MunError::Validacao(
                                "EL não possui URL pública de homologação configurada; informe ProviderCtx::endpoint_override"
                                    .into(),
                            ))
                        } else {
                            Ok(hom.to_owned())
                        }
                    }
                };
            }
            Some(_) => {
                return Err(MunError::MunicipioNaoSuportado(format!(
                    "município {c} está mapeado para outro provedor/destino, não para EL"
                )));
            }
            None => {
                if let Some(ov) = override_url {
                    return Ok(ov.to_owned());
                }
                if ctx.ambiente == Ambiente::Homologacao {
                    return Err(MunError::Validacao(
                        "EL em homologação exige ProviderCtx::endpoint_override".into(),
                    ));
                }
                return Err(MunError::MunicipioNaoSuportado(format!(
                    "município {c} não está mapeado no catálogo para EL; informe ProviderCtx::endpoint_override"
                )));
            }
        }
    }

    if let Some(ov) = override_url {
        return Ok(ov.to_owned());
    }
    if ctx.ambiente == Ambiente::Homologacao {
        return Err(MunError::Validacao(
            "EL em homologação exige ProviderCtx::endpoint_override".into(),
        ));
    }
    Err(MunError::Validacao(
        "ctx.codigo_municipio ou ProviderCtx::endpoint_override é obrigatório para EL".into(),
    ))
}

fn carregar_cert(ctx: &ProviderCtx) -> Result<fiscal_core::types::CertificateData> {
    fiscal_crypto::certificate::load_certificate(&ctx.pfx_der, &ctx.senha)
        .map_err(|e| MunError::Assinatura(format!("certificado EL: {e}")))
}

#[async_trait::async_trait]
impl MunicipalProvider for El {
    fn nome(&self) -> &'static str {
        "EL"
    }

    fn versao(&self) -> &'static str {
        "2.04"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        Self::caps()
    }

    fn municipios(&self) -> &'static [&'static str] {
        &["1100205"]
    }

    async fn emitir(&self, input: &EmitInput, ctx: &ProviderCtx) -> Result<EmitOutput> {
        let endpoint = validar_e_resolver_endpoint_el(Some(&input.emitente.c_mun), ctx)?;
        let profile = Self::profile();
        let cert = carregar_cert(ctx)?;
        let xml = abrasf::build_gerar_nfse_com_perfil(input, &profile)?;
        let signed = abrasf::assinar_gerar_nfse(&xml, &cert, &profile)?;
        let envelope = montar_envelope_el("GerarNfse", &signed, &profile);
        let id_envio = format!("RPS-{}-{}", input.rps.serie.trim(), input.rps.numero);
        let (status, body) = post_el(
            ctx,
            &endpoint,
            "GerarNfse",
            &envelope,
            &profile,
            Some(&id_envio),
        )
        .await?;
        Ok(parse_emit_output(status, &body))
    }

    async fn emitir_lote(&self, input: &LoteInput, ctx: &ProviderCtx) -> Result<LoteOutput> {
        let endpoint = validar_e_resolver_endpoint_el(Some(&input.emitente.c_mun), ctx)?;
        let profile = Self::profile();
        let cert = carregar_cert(ctx)?;
        let signed = abrasf::build_e_assinar_lote(input, &cert, &profile)?;
        let op = if input.modo_sincrono {
            "RecepcionarLoteRpsSincrono"
        } else {
            "RecepcionarLoteRps"
        };
        let envelope = montar_envelope_el(op, &signed, &profile);
        let id_envio = format!("LOTE-{}", input.numero_lote);
        let (status, body) =
            post_el(ctx, &endpoint, op, &envelope, &profile, Some(&id_envio)).await?;
        Ok(parse_lote_output(status, &body, input.modo_sincrono))
    }

    async fn cancelar(&self, input: &CancelInput, ctx: &ProviderCtx) -> Result<EmitOutput> {
        let c_mun = ctx
            .codigo_municipio
            .as_deref()
            .map(str::trim)
            .filter(|s| s.len() == 7 && s.bytes().all(|b| b.is_ascii_digit()))
            .ok_or_else(|| {
                MunError::Validacao(
                    "ctx.codigo_municipio (IBGE 7 dígitos) é obrigatório para cancelar NFS-e no EL"
                        .into(),
                )
            })?;
        let endpoint = validar_e_resolver_endpoint_el(Some(c_mun), ctx)?;
        let profile = Self::profile();
        let cert = carregar_cert(ctx)?;
        let cnpj = ctx.cnpj.as_deref().ok_or_else(|| {
            MunError::Validacao("ctx.cnpj é obrigatório para cancelar NFS-e".into())
        })?;
        let xml = abrasf::build_cancelar_nfse(
            input,
            cnpj,
            ctx.inscricao_municipal.as_deref(),
            c_mun,
            &profile,
        )?;
        let signed = abrasf::assinar_cancelar_nfse(&xml, &cert, &profile)?;
        let envelope = montar_envelope_el("CancelarNfse", &signed, &profile);
        let id_envio = format!("NFSE-{}", input.numero_nfse.trim());
        let (status, body) = post_el(
            ctx,
            &endpoint,
            "CancelarNfse",
            &envelope,
            &profile,
            Some(&id_envio),
        )
        .await?;
        Ok(parse_cancelamento_output(status, &body, &input.numero_nfse))
    }

    async fn substituir(&self, input: &SubstituirInput, ctx: &ProviderCtx) -> Result<EmitOutput> {
        let endpoint =
            validar_e_resolver_endpoint_el(Some(&input.rps_substituto.emitente.c_mun), ctx)?;
        let profile = Self::profile();
        let cert = carregar_cert(ctx)?;
        let signed = abrasf::build_e_assinar_substituicao(input, &cert, &profile)?;
        let envelope = montar_envelope_el("SubstituirNfse", &signed, &profile);
        let id_envio = format!("SUBST-{}", input.cancelamento.numero_nfse.trim());
        let (status, body) = post_el(
            ctx,
            &endpoint,
            "SubstituirNfse",
            &envelope,
            &profile,
            Some(&id_envio),
        )
        .await?;
        Ok(parse_substituicao_output(status, &body))
    }

    async fn consultar_lote(
        &self,
        protocolo: &str,
        ctx: &ProviderCtx,
    ) -> Result<ConsultaLoteOutput> {
        let endpoint = validar_e_resolver_endpoint_el(ctx.codigo_municipio.as_deref(), ctx)?;
        let profile = Self::profile();
        let cnpj = ctx.cnpj.as_deref().ok_or_else(|| {
            MunError::Validacao("ctx.cnpj é obrigatório para consultar lote RPS".into())
        })?;
        let xml = abrasf::build_consultar_lote_rps(
            cnpj,
            ctx.inscricao_municipal.as_deref(),
            protocolo,
            &profile,
        )?;
        let envelope = montar_envelope_el("ConsultarLoteRps", &xml, &profile);
        let (_status, body) = post_el(
            ctx,
            &endpoint,
            "ConsultarLoteRps",
            &envelope,
            &profile,
            None,
        )
        .await?;
        Ok(parse_consulta_lote_output(&body))
    }

    async fn consultar_por_rps(
        &self,
        input: &ConsultaRpsInput,
        ctx: &ProviderCtx,
    ) -> Result<EmitOutput> {
        let endpoint = validar_e_resolver_endpoint_el(ctx.codigo_municipio.as_deref(), ctx)?;
        let profile = Self::profile();
        let cnpj = ctx.cnpj.as_deref().ok_or_else(|| {
            MunError::Validacao("ctx.cnpj é obrigatório para consultar NFS-e por RPS".into())
        })?;
        let xml = abrasf::build_consultar_nfse_por_rps(
            input,
            cnpj,
            ctx.inscricao_municipal.as_deref(),
            &profile,
        )?;
        let envelope = montar_envelope_el("ConsultarNfsePorRps", &xml, &profile);
        let (status, body) = post_el(
            ctx,
            &endpoint,
            "ConsultarNfsePorRps",
            &envelope,
            &profile,
            None,
        )
        .await?;
        Ok(parse_emit_output(status, &body))
    }

    async fn consultar_por_faixa(
        &self,
        input: &ConsultaFaixaInput,
        ctx: &ProviderCtx,
    ) -> Result<ConsultaListaOutput> {
        let endpoint = validar_e_resolver_endpoint_el(ctx.codigo_municipio.as_deref(), ctx)?;
        let profile = Self::profile();
        let cnpj = ctx.cnpj.as_deref().ok_or_else(|| {
            MunError::Validacao("ctx.cnpj é obrigatório para consultar NFS-e por faixa".into())
        })?;
        let xml = abrasf::build_consultar_nfse_por_faixa(
            input,
            cnpj,
            ctx.inscricao_municipal.as_deref(),
            &profile,
        )?;
        let envelope = montar_envelope_el("ConsultarNfsePorFaixa", &xml, &profile);
        let (_status, body) = post_el(
            ctx,
            &endpoint,
            "ConsultarNfsePorFaixa",
            &envelope,
            &profile,
            None,
        )
        .await?;
        Ok(parse_lista_output(&body))
    }

    async fn consultar_por_periodo(
        &self,
        input: &ConsultaPeriodoInput,
        ctx: &ProviderCtx,
    ) -> Result<ConsultaListaOutput> {
        let endpoint = validar_e_resolver_endpoint_el(ctx.codigo_municipio.as_deref(), ctx)?;
        let profile = Self::profile();
        let cnpj = ctx.cnpj.as_deref().ok_or_else(|| {
            MunError::Validacao("ctx.cnpj é obrigatório para consultar NFS-e por período".into())
        })?;
        let (op, xml) = match input.tipo_servico {
            TipoConsultaPeriodo::Prestado => (
                "ConsultarNfseServicoPrestado",
                abrasf::build_consultar_nfse_servico_prestado(
                    input,
                    cnpj,
                    ctx.inscricao_municipal.as_deref(),
                    &profile,
                )?,
            ),
            TipoConsultaPeriodo::Tomado => (
                "ConsultarNfseServicoTomado",
                abrasf::build_consultar_nfse_servico_tomado(
                    input,
                    cnpj,
                    ctx.inscricao_municipal.as_deref(),
                    &profile,
                )?,
            ),
        };
        let envelope = montar_envelope_el(op, &xml, &profile);
        let (_status, body) = post_el(ctx, &endpoint, op, &envelope, &profile, None).await?;
        Ok(parse_lista_output(&body))
    }
}
