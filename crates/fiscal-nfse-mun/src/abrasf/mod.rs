//! Motor **ABRASF parametrizável** (versões `1.00`, `2.00`, `2.01`, `2.02`, `2.03` e `2.04`).
//!
//! Centraliza geração XML, assinatura XMLDSig, envelopes SOAP 1.1/1.2 e parsing
//! `quick-xml` parametrizados por [`AbrasfProfile`].

pub mod elotech;
pub mod parser;
pub mod profile;
pub mod transport;
pub mod xml_ops;
pub mod xml_rps;

pub use parser::{
    NotaAbrasf, RespostaAbrasf, extrair_payload_soap, formatar_mensagens,
    parse_cancelamento_output, parse_consulta_lote_output, parse_emit_output, parse_lista_output,
    parse_lote_output, parse_resposta_abrasf, parse_situacao_lote_output,
    parse_substituicao_output,
};
pub use profile::{
    AbrasfProfile, AssinaturaRegras, FormatoDataAbrasf, NomesOperacao, SoapStyle, SoapVersion,
    VersaoAbrasf,
};
pub use xml_ops::{
    build_cancelar_nfse, build_consultar_lote_rps, build_consultar_nfse_por_faixa,
    build_consultar_nfse_por_rps, build_consultar_nfse_servico_prestado,
    build_consultar_nfse_servico_tomado, build_consultar_situacao_lote_rps, build_substituir_nfse,
};
pub use xml_rps::{build_enviar_lote_rps, build_gerar_nfse_com_perfil};

/// Algoritmo de [`AssinaturaRegras::algoritmo`].
pub use fiscal_crypto::certificate::SignatureAlgorithm;

use fiscal_core::types::CertificateData;
use fiscal_crypto::certificate::sign_abrasf_element_with_algorithm;

use crate::error::{MunError, Result};
use crate::model::{EmitInput, LoteInput, SubstituirInput};

/// Namespace padrão dos schemas ABRASF.
pub const ABRASF_NS: &str = "http://www.abrasf.org.br/nfse.xsd";

/// Monta `<GerarNfseEnvio>` não assinado no perfil ABRASF 2.03 padrão (retrocompatível).
pub fn build_gerar_nfse(input: &EmitInput) -> Result<String> {
    build_gerar_nfse_com_perfil(input, &AbrasfProfile::v2_03())
}

/// Assina o `<GerarNfseEnvio>` conforme as regras do perfil (`InfDeclaracaoPrestacaoServico`
/// na 2.x ou `InfRps` na 1.00).
pub fn assinar_gerar_nfse(
    xml: &str,
    cert: &CertificateData,
    profile: &AbrasfProfile,
) -> Result<String> {
    if !profile.assinatura.assinar_rps {
        return Ok(xml.to_owned());
    }
    let target = if profile.versao.e_v1() {
        "InfRps"
    } else {
        "InfDeclaracaoPrestacaoServico"
    };
    sign_abrasf_element_with_algorithm(
        xml,
        &cert.private_key,
        &cert.certificate,
        target,
        "Rps",
        profile.assinatura.algoritmo,
    )
    .map_err(|e| MunError::Assinatura(format!("assinatura RPS: {e}")))
}

/// Monta e assina um lote (`EnviarLoteRpsEnvio` ou `EnviarLoteRpsSincronoEnvio`),
/// assinando cada `<Rps>` individualmente e o `<LoteRps>` conforme o perfil.
pub fn build_e_assinar_lote(
    input: &LoteInput,
    cert: &CertificateData,
    profile: &AbrasfProfile,
) -> Result<String> {
    if input.rps.is_empty() {
        return Err(MunError::Validacao(
            "lote RPS deve conter ao menos um RPS".into(),
        ));
    }
    let target_rps = if profile.versao.e_v1() {
        "InfRps"
    } else {
        "InfDeclaracaoPrestacaoServico"
    };
    let mut rps_list = Vec::with_capacity(input.rps.len());
    for r in &input.rps {
        let mut rps_xml = xml_rps::build_rps_declaracao(&input.emitente, r, profile)?;
        if profile.assinatura.assinar_rps {
            rps_xml = sign_abrasf_element_with_algorithm(
                &rps_xml,
                &cert.private_key,
                &cert.certificate,
                target_rps,
                "Rps",
                profile.assinatura.algoritmo,
            )
            .map_err(|e| MunError::Assinatura(format!("assinatura RPS #{}: {e}", r.numero)))?;
        }
        rps_list.push(rps_xml);
    }

    let lote_xml = xml_rps::build_lote_envelope(input, rps_list, profile);
    if !profile.assinatura.assinar_lote {
        return Ok(lote_xml);
    }
    let root_name = if input.modo_sincrono {
        "EnviarLoteRpsSincronoEnvio"
    } else {
        "EnviarLoteRpsEnvio"
    };
    let parent = xml_rps::root_tag_name(root_name, profile);
    sign_abrasf_element_with_algorithm(
        &lote_xml,
        &cert.private_key,
        &cert.certificate,
        "LoteRps",
        &parent,
        profile.assinatura.algoritmo,
    )
    .map_err(|e| MunError::Assinatura(format!("assinatura lote: {e}")))
}

/// Assina `<CancelarNfseEnvio>` (`InfPedidoCancelamento` dentro de `Pedido`).
pub fn assinar_cancelar_nfse(
    xml: &str,
    cert: &CertificateData,
    profile: &AbrasfProfile,
) -> Result<String> {
    if !profile.assinatura.assinar_cancelamento {
        return Ok(xml.to_owned());
    }
    sign_abrasf_element_with_algorithm(
        xml,
        &cert.private_key,
        &cert.certificate,
        "InfPedidoCancelamento",
        "Pedido",
        profile.assinatura.algoritmo,
    )
    .map_err(|e| MunError::Assinatura(format!("assinatura cancelamento: {e}")))
}

/// Monta e assina `<SubstituirNfseEnvio>` (assinando pedido, RPS e `SubstituicaoNfse`).
pub fn build_e_assinar_substituicao(
    input: &SubstituirInput,
    cert: &CertificateData,
    profile: &AbrasfProfile,
) -> Result<String> {
    let mut xml = build_substituir_nfse(input, profile)?;
    if profile.assinatura.assinar_cancelamento {
        xml = sign_abrasf_element_with_algorithm(
            &xml,
            &cert.private_key,
            &cert.certificate,
            "InfPedidoCancelamento",
            "Pedido",
            profile.assinatura.algoritmo,
        )
        .map_err(|e| MunError::Assinatura(format!("assinatura pedido substituição: {e}")))?;
    }
    if profile.assinatura.assinar_rps {
        let target = if profile.versao.e_v1() {
            "InfRps"
        } else {
            "InfDeclaracaoPrestacaoServico"
        };
        xml = sign_abrasf_element_with_algorithm(
            &xml,
            &cert.private_key,
            &cert.certificate,
            target,
            "Rps",
            profile.assinatura.algoritmo,
        )
        .map_err(|e| MunError::Assinatura(format!("assinatura RPS substituto: {e}")))?;
    }
    if profile.assinatura.assinar_substituicao {
        let parent = xml_rps::root_tag_name("SubstituirNfseEnvio", profile);
        xml = sign_abrasf_element_with_algorithm(
            &xml,
            &cert.private_key,
            &cert.certificate,
            "SubstituicaoNfse",
            &parent,
            profile.assinatura.algoritmo,
        )
        .map_err(|e| MunError::Assinatura(format!("assinatura substituição: {e}")))?;
    }
    Ok(xml)
}

/// Emissão ABRASF completa retrocompatível (perfil ABRASF 2.03 literal inline).
#[cfg(feature = "client")]
pub async fn emit(
    input: &EmitInput,
    ctx: &crate::provider::ProviderCtx,
    endpoint: &str,
    soap_action: &str,
) -> Result<crate::model::EmitOutput> {
    let cert = fiscal_crypto::certificate::load_certificate(&ctx.pfx_der, &ctx.senha)
        .map_err(|e| MunError::Assinatura(format!("certificado: {e}")))?;
    let xml = build_gerar_nfse(input)?;
    let signed =
        fiscal_crypto::certificate::sign_abrasf_xml(&xml, &cert.private_key, &cert.certificate)
            .map_err(|e| MunError::Assinatura(format!("{e}")))?;
    let envelope = transport::soap_gerar_nfse(&signed)?;
    let http = ctx.http_client()?;
    let url = ctx.resolver_endpoint(endpoint);
    let (status, body) = transport::post_gerar_nfse(&http, url, soap_action, &envelope).await?;
    Ok(transport::parse_retorno(status, &body))
}

/// Executa emissão unitária (`GerarNfse`) parametrizada por [`AbrasfProfile`].
#[cfg(feature = "client")]
pub async fn executar_gerar_nfse(
    input: &EmitInput,
    ctx: &crate::provider::ProviderCtx,
    endpoint: &str,
    profile: &AbrasfProfile,
) -> Result<crate::model::EmitOutput> {
    let cert = carregar_cert(ctx)?;
    let xml = build_gerar_nfse_com_perfil(input, profile)?;
    let signed = assinar_gerar_nfse(&xml, &cert, profile)?;
    let envelope = if profile.soap_style == SoapStyle::LiteralInline
        && profile.versao == VersaoAbrasf::V2_03
    {
        transport::soap_gerar_nfse(&signed)?
    } else {
        montar_envelope(ctx, "GerarNfse", &signed, profile)?
    };
    let (status, body) =
        transport::post_soap(ctx, endpoint, "GerarNfse", &envelope, profile).await?;
    let mut out = parse_emit_output(status, &body);
    if out.link.is_none()
        && let Some(num) = &out.numero_nfse
    {
        out.link = profile.gerar_link(&crate::model::LinkParams {
            numero_nfse: num.clone(),
            codigo_verificacao: out.codigo_verificacao.clone(),
            cnpj_prestador: input.emitente.cnpj.clone(),
            inscricao_municipal: input.emitente.im.clone(),
            codigo_municipio: input.emitente.c_mun.clone(),
        });
    }
    Ok(out)
}

/// Executa envio de lote (`RecepcionarLoteRps` ou `RecepcionarLoteRpsSincrono`).
#[cfg(feature = "client")]
pub async fn executar_enviar_lote(
    input: &LoteInput,
    ctx: &crate::provider::ProviderCtx,
    endpoint: &str,
    profile: &AbrasfProfile,
) -> Result<crate::model::LoteOutput> {
    let cert = carregar_cert(ctx)?;
    let signed = build_e_assinar_lote(input, &cert, profile)?;
    let op = if input.modo_sincrono {
        "RecepcionarLoteRpsSincrono"
    } else {
        "RecepcionarLoteRps"
    };
    let envelope = montar_envelope(ctx, op, &signed, profile)?;
    let (status, body) = transport::post_soap(ctx, endpoint, op, &envelope, profile).await?;
    Ok(parse_lote_output(status, &body, input.modo_sincrono))
}

/// Executa cancelamento (`CancelarNfse`).
#[cfg(feature = "client")]
pub async fn executar_cancelar_nfse(
    input: &crate::model::CancelInput,
    ctx: &crate::provider::ProviderCtx,
    endpoint: &str,
    c_mun_padrao: &str,
    profile: &AbrasfProfile,
) -> Result<crate::model::EmitOutput> {
    let cert = carregar_cert(ctx)?;
    let cnpj = ctx
        .cnpj
        .as_deref()
        .ok_or_else(|| MunError::Validacao("ctx.cnpj é obrigatório para cancelar NFS-e".into()))?;
    let c_mun = ctx.codigo_municipio.as_deref().unwrap_or(c_mun_padrao);
    let xml = build_cancelar_nfse(
        input,
        cnpj,
        ctx.inscricao_municipal.as_deref(),
        c_mun,
        profile,
    )?;
    let signed = assinar_cancelar_nfse(&xml, &cert, profile)?;
    let envelope = montar_envelope(ctx, "CancelarNfse", &signed, profile)?;
    let (status, body) =
        transport::post_soap(ctx, endpoint, "CancelarNfse", &envelope, profile).await?;
    Ok(parse_cancelamento_output(status, &body, &input.numero_nfse))
}

/// Executa substituição (`SubstituirNfse`).
#[cfg(feature = "client")]
pub async fn executar_substituir_nfse(
    input: &SubstituirInput,
    ctx: &crate::provider::ProviderCtx,
    endpoint: &str,
    profile: &AbrasfProfile,
) -> Result<crate::model::EmitOutput> {
    let cert = carregar_cert(ctx)?;
    let signed = build_e_assinar_substituicao(input, &cert, profile)?;
    let envelope = montar_envelope(ctx, "SubstituirNfse", &signed, profile)?;
    let (status, body) =
        transport::post_soap(ctx, endpoint, "SubstituirNfse", &envelope, profile).await?;
    Ok(parse_substituicao_output(status, &body))
}

/// Executa consulta de lote por protocolo (`ConsultarLoteRps`).
#[cfg(feature = "client")]
pub async fn executar_consultar_lote(
    protocolo: &str,
    ctx: &crate::provider::ProviderCtx,
    endpoint: &str,
    profile: &AbrasfProfile,
) -> Result<crate::model::ConsultaLoteOutput> {
    let cnpj = ctx.cnpj.as_deref().ok_or_else(|| {
        MunError::Validacao("ctx.cnpj é obrigatório para consultar lote RPS".into())
    })?;
    let xml =
        build_consultar_lote_rps(cnpj, ctx.inscricao_municipal.as_deref(), protocolo, profile)?;
    let envelope = montar_envelope(ctx, "ConsultarLoteRps", &xml, profile)?;
    let (_status, body) =
        transport::post_soap(ctx, endpoint, "ConsultarLoteRps", &envelope, profile).await?;
    Ok(parse_consulta_lote_output(&body))
}

/// Executa consulta da situação de lote (`ConsultarSituacaoLoteRps`).
#[cfg(feature = "client")]
pub async fn executar_consultar_situacao_lote(
    protocolo: &str,
    ctx: &crate::provider::ProviderCtx,
    endpoint: &str,
    profile: &AbrasfProfile,
) -> Result<crate::model::SituacaoLoteOutput> {
    let cnpj = ctx.cnpj.as_deref().ok_or_else(|| {
        MunError::Validacao("ctx.cnpj é obrigatório para consultar situação do lote".into())
    })?;
    let xml = build_consultar_situacao_lote_rps(
        cnpj,
        ctx.inscricao_municipal.as_deref(),
        protocolo,
        profile,
    )?;
    let envelope = montar_envelope(ctx, "ConsultarSituacaoLoteRps", &xml, profile)?;
    let (_status, body) = transport::post_soap(
        ctx,
        endpoint,
        "ConsultarSituacaoLoteRps",
        &envelope,
        profile,
    )
    .await?;
    Ok(parse_situacao_lote_output(&body))
}

/// Executa consulta de NFS-e por RPS (`ConsultarNfsePorRps`).
#[cfg(feature = "client")]
pub async fn executar_consultar_por_rps(
    input: &crate::model::ConsultaRpsInput,
    ctx: &crate::provider::ProviderCtx,
    endpoint: &str,
    profile: &AbrasfProfile,
) -> Result<crate::model::EmitOutput> {
    let cnpj = ctx.cnpj.as_deref().ok_or_else(|| {
        MunError::Validacao("ctx.cnpj é obrigatório para consultar NFS-e por RPS".into())
    })?;
    let xml =
        build_consultar_nfse_por_rps(input, cnpj, ctx.inscricao_municipal.as_deref(), profile)?;
    let envelope = montar_envelope(ctx, "ConsultarNfsePorRps", &xml, profile)?;
    let (status, body) =
        transport::post_soap(ctx, endpoint, "ConsultarNfsePorRps", &envelope, profile).await?;
    Ok(parse_emit_output(status, &body))
}

/// Executa consulta de NFS-e por faixa (`ConsultarNfsePorFaixa`).
#[cfg(feature = "client")]
pub async fn executar_consultar_por_faixa(
    input: &crate::model::ConsultaFaixaInput,
    ctx: &crate::provider::ProviderCtx,
    endpoint: &str,
    profile: &AbrasfProfile,
) -> Result<crate::model::ConsultaListaOutput> {
    let cnpj = ctx.cnpj.as_deref().ok_or_else(|| {
        MunError::Validacao("ctx.cnpj é obrigatório para consultar NFS-e por faixa".into())
    })?;
    let xml =
        build_consultar_nfse_por_faixa(input, cnpj, ctx.inscricao_municipal.as_deref(), profile)?;
    let envelope = montar_envelope(ctx, "ConsultarNfsePorFaixa", &xml, profile)?;
    let (_status, body) =
        transport::post_soap(ctx, endpoint, "ConsultarNfsePorFaixa", &envelope, profile).await?;
    Ok(parse_lista_output(&body))
}

/// Executa consulta de NFS-e por período (serviços prestados ou tomados).
#[cfg(feature = "client")]
pub async fn executar_consultar_por_periodo(
    input: &crate::model::ConsultaPeriodoInput,
    ctx: &crate::provider::ProviderCtx,
    endpoint: &str,
    profile: &AbrasfProfile,
) -> Result<crate::model::ConsultaListaOutput> {
    let cnpj = ctx.cnpj.as_deref().ok_or_else(|| {
        MunError::Validacao("ctx.cnpj é obrigatório para consultar NFS-e por período".into())
    })?;
    let (op, xml) = match input.tipo_servico {
        crate::model::TipoConsultaPeriodo::Prestado => (
            "ConsultarNfseServicoPrestado",
            build_consultar_nfse_servico_prestado(
                input,
                cnpj,
                ctx.inscricao_municipal.as_deref(),
                profile,
            )?,
        ),
        crate::model::TipoConsultaPeriodo::Tomado => (
            "ConsultarNfseServicoTomado",
            build_consultar_nfse_servico_tomado(
                input,
                cnpj,
                ctx.inscricao_municipal.as_deref(),
                profile,
            )?,
        ),
    };
    let envelope = montar_envelope(ctx, op, &xml, profile)?;
    let (_status, body) = transport::post_soap(ctx, endpoint, op, &envelope, profile).await?;
    Ok(parse_lista_output(&body))
}

/// Monta o envelope com as credenciais do contexto, para os perfis que as levam no corpo SOAP.
#[cfg(feature = "client")]
fn montar_envelope(
    ctx: &crate::provider::ProviderCtx,
    operacao: &str,
    payload_xml: &str,
    profile: &AbrasfProfile,
) -> Result<String> {
    transport::montar_envelope_soap_com_credenciais(
        operacao,
        payload_xml,
        profile,
        ctx.credenciais.as_ref(),
    )
}

#[cfg(feature = "client")]
fn carregar_cert(ctx: &crate::provider::ProviderCtx) -> Result<CertificateData> {
    fiscal_crypto::certificate::load_certificate(&ctx.pfx_der, &ctx.senha)
        .map_err(|e| MunError::Assinatura(format!("certificado: {e}")))
}
