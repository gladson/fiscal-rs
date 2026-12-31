//! Provedor **Ginfes** (`ServiceGinfesImpl`) — ABRASF `1.00` / leiaute V3 (`*_v03.xsd`).
//!
//! Implementado conforme a especificação Ginfes V3 (baseada no modelo ABRASF 1.00):
//! - Endpoints oficiais: `https://producao.ginfes.com.br/ServiceGinfesImpl` e
//!   `https://homologacao.ginfes.com.br/ServiceGinfesImpl` (mTLS ICP-Brasil A1).
//! - Envelope SOAP 1.1 com parâmetros `<arg0>` (cabeçalho `cabecalho_v03.xsd`,
//!   versão `3`) e `<arg1>` (XML assinado da operação).
//! - Operações V3 suportadas:
//!   - `RecepcionarLoteRpsV3` (emissão de lote assíncrono; `emitir` envia lote de 1 RPS)
//!   - `ConsultarSituacaoLoteRpsV3`
//!   - `ConsultarLoteRpsV3`
//!   - `ConsultarNfsePorRpsV3`
//!   - `CancelarNfseV3`
//! - Alíquota em fração decimal (`aliquota_dividir_100 = true`, ex.: `2%` = `0.0200`)
//!   e datas em `AAAA-MM-DDTHH:MM:SS`, sem ponto flutuante.
//!
//! Municípios mapeados no catálogo (confirmados via portais oficiais):
//! - São Bernardo do Campo/SP (`3548708`, portais `saobernardo.ginfes.com.br` e `nfse.isssbc.com.br`)
//!
//! Outros municípios Ginfes podem operar via `ProviderCtx::endpoint_override`.
//! Municípios Tier 1 já migrados para Giss (como Guarulhos `3518800`) permanecem
//! mapeados em [`crate::providers::GISS`].

#![cfg(feature = "client")]

use fiscal_core::xml_utils::{TagContent, tag};
use fiscal_crypto::certificate::{SignatureAlgorithm, sign_abrasf_element_with_algorithm};

use crate::abrasf::transport::escape_xml;
use crate::abrasf::{
    AbrasfProfile, formatar_mensagens, parse_cancelamento_output, parse_consulta_lote_output,
    parse_emit_output, parse_lote_output, parse_resposta_abrasf, parse_situacao_lote_output,
};
use crate::capabilities::{AutenticacaoSuportada, ProviderCapabilities};
use crate::catalog::{DestinoNfse, resolve_municipio};
use crate::error::{MunError, Result};
use crate::model::{
    Ambiente, CancelInput, ConsultaLoteOutput, ConsultaRpsInput, EmitInput, EmitOutput, Emitente,
    Endereco, LoteInput, LoteOutput, Rps, SituacaoLoteOutput, Status, Tomador,
};
use crate::provider::{MunicipalProvider, ProviderCtx};
use crate::providers::Endpoints;

const SOAP11_NS: &str = "http://schemas.xmlsoap.org/soap/envelope/";
const GINFES_TIPOS_NS: &str = "http://www.ginfes.com.br/tipos_v03.xsd";
const GINFES_CABEC_NS: &str = "http://www.ginfes.com.br/cabecalho_v03.xsd";

const NS_ENVIAR_LOTE: &str = "http://www.ginfes.com.br/servico_enviar_lote_rps_envio_v03.xsd";
const NS_CONSULTAR_SITUACAO: &str =
    "http://www.ginfes.com.br/servico_consultar_situacao_lote_rps_envio_v03.xsd";
const NS_CONSULTAR_LOTE: &str = "http://www.ginfes.com.br/servico_consultar_lote_rps_envio_v03.xsd";
const NS_CONSULTAR_RPS: &str = "http://www.ginfes.com.br/servico_consultar_nfse_rps_envio_v03.xsd";
const NS_CANCELAR: &str = "http://www.ginfes.com.br/servico_cancelar_nfse_envio_v03.xsd";

/// **GINFES** — ABRASF 1.00 / V3 (`ServiceGinfesImpl`).
pub struct Ginfes;

/// Instância estática do provedor Ginfes.
pub static GINFES: Ginfes = Ginfes;

impl Ginfes {
    /// Endpoints oficiais do webservice `ServiceGinfesImpl`.
    pub const ENDPOINTS: Endpoints = Endpoints {
        homologacao: "https://homologacao.ginfes.com.br/ServiceGinfesImpl",
        producao: "https://producao.ginfes.com.br/ServiceGinfesImpl",
    };

    /// Perfil ABRASF 1.00 do Ginfes V3 (`aliquota_dividir_100 = true`).
    pub const fn profile() -> AbrasfProfile {
        let mut p = AbrasfProfile::v1_00();
        p.aliquota_dividir_100 = true;
        p.soap_action_template = "";
        p
    }

    /// Capacidades oficiais suportadas pelo Ginfes V3 (`ServiceGinfesImpl`).
    pub const fn caps() -> ProviderCapabilities {
        ProviderCapabilities {
            emitir_unitario: true,
            emitir_lote_sincrono: false,
            emitir_lote_assincrono: true,
            cancelar: true,
            substituir: false,
            consultar_por_numero: false,
            consultar_lote: true,
            consultar_situacao_lote: true,
            consultar_por_rps: true,
            consultar_por_faixa: false,
            consultar_por_periodo: false,
            gerar_link: false,
            consultar_link: false,
            autenticacao: AutenticacaoSuportada {
                mtls: true,
                usuario_senha: false,
                token: false,
            },
        }
    }
}

fn digits(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_digit()).collect()
}

fn centavos(v: i64) -> String {
    if v < 0 {
        let abs = v.unsigned_abs();
        format!("-{}.{:02}", abs / 100, abs % 100)
    } else {
        format!("{}.{:02}", v / 100, v % 100)
    }
}

fn t(nome: &str, content: TagContent<'_>) -> String {
    tag(&format!("tipos:{nome}"), &[], content)
}

fn build_cpfcnpj_ginfes(doc: &str) -> String {
    let d = digits(doc);
    let inner = if d.len() == 11 {
        t("Cpf", TagContent::Text(&d))
    } else {
        t("Cnpj", TagContent::Text(&d))
    };
    t("CpfCnpj", TagContent::Children(vec![inner]))
}

fn build_endereco_ginfes(e: &Endereco) -> String {
    let mut c = vec![
        t("Endereco", TagContent::Text(&e.logradouro)),
        t("Numero", TagContent::Text(&e.numero)),
    ];
    if let Some(cpl) = &e.complemento {
        c.push(t("Complemento", TagContent::Text(cpl)));
    }
    c.push(t("Bairro", TagContent::Text(&e.bairro)));
    c.push(t("CodigoMunicipio", TagContent::Text(&e.c_mun)));
    c.push(t("Uf", TagContent::Text(&e.uf)));
    c.push(t("Cep", TagContent::Text(&digits(&e.cep))));
    t("Endereco", TagContent::Children(c))
}

fn build_tomador_ginfes(tom: &Tomador) -> Option<String> {
    let doc = tom.doc.as_ref()?;
    let mut ident = vec![build_cpfcnpj_ginfes(doc)];
    if let Some(im) = &tom.im {
        ident.push(t("InscricaoMunicipal", TagContent::Text(im)));
    }
    let mut c = vec![t("IdentificacaoTomador", TagContent::Children(ident))];
    if let Some(rs) = &tom.razao_social {
        c.push(t("RazaoSocial", TagContent::Text(rs)));
    }
    if let Some(end) = &tom.endereco {
        c.push(build_endereco_ginfes(end));
    }
    if let Some(em) = &tom.email {
        c.push(t(
            "Contato",
            TagContent::Children(vec![t("Email", TagContent::Text(em))]),
        ));
    }
    Some(t("Tomador", TagContent::Children(c)))
}

fn build_prestador_ginfes(cnpj: &str, im: Option<&str>) -> Result<String> {
    let cnpj_limpo = digits(cnpj);
    if cnpj_limpo.is_empty() {
        return Err(MunError::Validacao(
            "CNPJ do prestador é obrigatório para Ginfes".into(),
        ));
    }
    let mut c = vec![t("Cnpj", TagContent::Text(&cnpj_limpo))];
    if let Some(im) = im.map(str::trim).filter(|s| !s.is_empty()) {
        c.push(t("InscricaoMunicipal", TagContent::Text(im)));
    }
    Ok(tag("Prestador", &[], TagContent::Children(c)))
}

fn build_rps_ginfes(e: &Emitente, r: &Rps, profile: &AbrasfProfile) -> Result<String> {
    let s = &r.servico;
    let c_mun = s.c_mun_prestacao.as_deref().unwrap_or(&e.c_mun);

    let ident_rps = t(
        "IdentificacaoRps",
        TagContent::Children(vec![
            t("Numero", TagContent::Text(&r.numero.to_string())),
            t("Serie", TagContent::Text(&r.serie)),
            t("Tipo", TagContent::Text(&r.tipo.to_string())),
        ]),
    );

    let mut valores = vec![t(
        "ValorServicos",
        TagContent::Text(&centavos(s.valor_centavos)),
    )];
    if s.valor_deducoes_centavos > 0 {
        valores.push(t(
            "ValorDeducoes",
            TagContent::Text(&centavos(s.valor_deducoes_centavos)),
        ));
    }
    if s.valor_pis_centavos > 0 {
        valores.push(t(
            "ValorPis",
            TagContent::Text(&centavos(s.valor_pis_centavos)),
        ));
    }
    if s.valor_cofins_centavos > 0 {
        valores.push(t(
            "ValorCofins",
            TagContent::Text(&centavos(s.valor_cofins_centavos)),
        ));
    }
    if s.valor_inss_centavos > 0 {
        valores.push(t(
            "ValorInss",
            TagContent::Text(&centavos(s.valor_inss_centavos)),
        ));
    }
    if s.valor_ir_centavos > 0 {
        valores.push(t(
            "ValorIr",
            TagContent::Text(&centavos(s.valor_ir_centavos)),
        ));
    }
    if s.valor_csll_centavos > 0 {
        valores.push(t(
            "ValorCsll",
            TagContent::Text(&centavos(s.valor_csll_centavos)),
        ));
    }
    valores.push(t(
        "IssRetido",
        TagContent::Text(if s.iss_retido { "1" } else { "2" }),
    ));
    if s.outras_retencoes_centavos > 0 {
        valores.push(t(
            "OutrasRetencoes",
            TagContent::Text(&centavos(s.outras_retencoes_centavos)),
        ));
    }
    if let Some(a) = &s.aliquota_iss {
        let formatada = profile.formatar_aliquota(a)?;
        valores.push(t("Aliquota", TagContent::Text(&formatada)));
    }
    if s.desconto_incondicionado_centavos > 0 {
        valores.push(t(
            "DescontoIncondicionado",
            TagContent::Text(&centavos(s.desconto_incondicionado_centavos)),
        ));
    }
    if s.desconto_condicionado_centavos > 0 {
        valores.push(t(
            "DescontoCondicionado",
            TagContent::Text(&centavos(s.desconto_condicionado_centavos)),
        ));
    }

    let mut servico = vec![
        t("Valores", TagContent::Children(valores)),
        t("ItemListaServico", TagContent::Text(&s.item_lista_servico)),
    ];
    if let Some(cnae) = &s.cnae {
        servico.push(t("CodigoCnae", TagContent::Text(cnae)));
    }
    if let Some(ct) = &s.cod_tributacao_municipio {
        servico.push(t("CodigoTributacaoMunicipio", TagContent::Text(ct)));
    }
    servico.push(t("Discriminacao", TagContent::Text(&s.discriminacao)));
    servico.push(t("CodigoMunicipio", TagContent::Text(c_mun)));

    let mut prest_children = vec![t("Cnpj", TagContent::Text(&digits(&e.cnpj)))];
    if let Some(im) = &e.im {
        prest_children.push(t("InscricaoMunicipal", TagContent::Text(im)));
    }

    let mut inf = vec![
        ident_rps,
        t(
            "DataEmissao",
            TagContent::Text(&profile.formatar_data(&r.data_emissao)),
        ),
        t(
            "NaturezaOperacao",
            TagContent::Text(r.natureza_operacao.as_deref().unwrap_or("1")),
        ),
    ];
    if let Some(reg) = &r.regime_especial_tributacao {
        inf.push(t("RegimeEspecialTributacao", TagContent::Text(reg)));
    }
    inf.push(t(
        "OptanteSimplesNacional",
        TagContent::Text(if e.optante_simples { "1" } else { "2" }),
    ));
    inf.push(t(
        "IncentivadorCultural",
        TagContent::Text(if r.incentivador_cultural { "1" } else { "2" }),
    ));
    inf.push(t("Status", TagContent::Text("1")));
    inf.push(t("Servico", TagContent::Children(servico)));
    inf.push(t("Prestador", TagContent::Children(prest_children)));
    if let Some(tom) = build_tomador_ginfes(&r.tomador) {
        inf.push(tom);
    }
    if let Some(cc) = &s.construcao_civil {
        let mut cc_children = Vec::new();
        if let Some(cod) = &cc.codigo_obra {
            cc_children.push(t("CodigoObra", TagContent::Text(cod)));
        }
        if let Some(art) = &cc.art {
            cc_children.push(t("Art", TagContent::Text(art)));
        }
        inf.push(t("ConstrucaoCivil", TagContent::Children(cc_children)));
    }

    let id = format!("rps{}{}", r.numero, r.serie);
    let inf_rps = tag("tipos:InfRps", &[("Id", &id)], TagContent::Children(inf));
    Ok(tag("tipos:Rps", &[], TagContent::Children(vec![inf_rps])))
}

/// Monta e assina `<EnviarLoteRpsEnvio>` no leiaute Ginfes V3 (`servico_enviar_lote_rps_envio_v03.xsd`).
pub fn build_e_assinar_lote_ginfes(
    input: &LoteInput,
    cert: &fiscal_core::types::CertificateData,
) -> Result<String> {
    if input.rps.is_empty() {
        return Err(MunError::Validacao(
            "lote RPS deve conter ao menos um RPS".into(),
        ));
    }
    let profile = Ginfes::profile();
    let mut rps_list = Vec::with_capacity(input.rps.len());
    for r in &input.rps {
        let rps_xml = build_rps_ginfes(&input.emitente, r, &profile)?;
        let rps_signed = sign_abrasf_element_with_algorithm(
            &rps_xml,
            &cert.private_key,
            &cert.certificate,
            "tipos:InfRps",
            "tipos:Rps",
            SignatureAlgorithm::Sha1,
        )
        .map_err(|e| MunError::Assinatura(format!("assinatura RPS Ginfes #{}: {e}", r.numero)))?;
        rps_list.push(rps_signed);
    }

    let mut lote_children = vec![
        t(
            "NumeroLote",
            TagContent::Text(&input.numero_lote.to_string()),
        ),
        t("Cnpj", TagContent::Text(&digits(&input.emitente.cnpj))),
    ];
    if let Some(im) = &input.emitente.im {
        lote_children.push(t("InscricaoMunicipal", TagContent::Text(im)));
    }
    lote_children.push(t(
        "QuantidadeRps",
        TagContent::Text(&rps_list.len().to_string()),
    ));
    lote_children.push(t("ListaRps", TagContent::Children(rps_list)));

    let lote_id = format!("lote{}", input.numero_lote);
    let lote_rps = tag(
        "LoteRps",
        &[("Id", &lote_id)],
        TagContent::Children(lote_children),
    );
    let envio = tag(
        "EnviarLoteRpsEnvio",
        &[("xmlns", NS_ENVIAR_LOTE), ("xmlns:tipos", GINFES_TIPOS_NS)],
        TagContent::Children(vec![lote_rps]),
    );
    sign_abrasf_element_with_algorithm(
        &envio,
        &cert.private_key,
        &cert.certificate,
        "LoteRps",
        "EnviarLoteRpsEnvio",
        SignatureAlgorithm::Sha1,
    )
    .map_err(|e| MunError::Assinatura(format!("assinatura lote Ginfes: {e}")))
}

/// Monta `<ConsultarSituacaoLoteRpsEnvio>` no leiaute Ginfes V3.
pub fn build_consultar_situacao_lote_ginfes(
    cnpj: &str,
    im: Option<&str>,
    protocolo: &str,
) -> Result<String> {
    if protocolo.trim().is_empty() {
        return Err(MunError::Validacao("protocolo não pode ser vazio".into()));
    }
    let prestador = build_prestador_ginfes(cnpj, im)?;
    Ok(tag(
        "ConsultarSituacaoLoteRpsEnvio",
        &[
            ("xmlns", NS_CONSULTAR_SITUACAO),
            ("xmlns:tipos", GINFES_TIPOS_NS),
        ],
        TagContent::Children(vec![
            prestador,
            tag("Protocolo", &[], TagContent::Text(protocolo.trim())),
        ]),
    ))
}

/// Monta `<ConsultarLoteRpsEnvio>` no leiaute Ginfes V3.
pub fn build_consultar_lote_ginfes(
    cnpj: &str,
    im: Option<&str>,
    protocolo: &str,
) -> Result<String> {
    if protocolo.trim().is_empty() {
        return Err(MunError::Validacao("protocolo não pode ser vazio".into()));
    }
    let prestador = build_prestador_ginfes(cnpj, im)?;
    Ok(tag(
        "ConsultarLoteRpsEnvio",
        &[
            ("xmlns", NS_CONSULTAR_LOTE),
            ("xmlns:tipos", GINFES_TIPOS_NS),
        ],
        TagContent::Children(vec![
            prestador,
            tag("Protocolo", &[], TagContent::Text(protocolo.trim())),
        ]),
    ))
}

/// Monta `<ConsultarNfseRpsEnvio>` no leiaute Ginfes V3.
pub fn build_consultar_por_rps_ginfes(
    input: &ConsultaRpsInput,
    cnpj: &str,
    im: Option<&str>,
) -> Result<String> {
    let ident_rps = tag(
        "IdentificacaoRps",
        &[],
        TagContent::Children(vec![
            t("Numero", TagContent::Text(&input.numero.to_string())),
            t("Serie", TagContent::Text(&input.serie)),
            t("Tipo", TagContent::Text(&input.tipo.to_string())),
        ]),
    );
    let prestador = build_prestador_ginfes(cnpj, im)?;
    Ok(tag(
        "ConsultarNfseRpsEnvio",
        &[
            ("xmlns", NS_CONSULTAR_RPS),
            ("xmlns:tipos", GINFES_TIPOS_NS),
        ],
        TagContent::Children(vec![ident_rps, prestador]),
    ))
}

/// Monta e assina `<CancelarNfseEnvio>` no leiaute Ginfes V3 (`servico_cancelar_nfse_envio_v03.xsd`).
pub fn build_e_assinar_cancelamento_ginfes(
    input: &CancelInput,
    cnpj: &str,
    im: Option<&str>,
    c_mun: &str,
    cert: &fiscal_core::types::CertificateData,
) -> Result<String> {
    let num = digits(&input.numero_nfse);
    if num.is_empty() {
        return Err(MunError::Validacao(
            "numero_nfse é obrigatório para cancelamento Ginfes".into(),
        ));
    }
    let cnpj_limpo = digits(cnpj);
    if cnpj_limpo.is_empty() {
        return Err(MunError::Validacao(
            "ctx.cnpj é obrigatório para cancelamento Ginfes".into(),
        ));
    }
    let mut ident = vec![
        t("Numero", TagContent::Text(&num)),
        t("Cnpj", TagContent::Text(&cnpj_limpo)),
    ];
    if let Some(im) = im.map(str::trim).filter(|s| !s.is_empty()) {
        ident.push(t("InscricaoMunicipal", TagContent::Text(im)));
    }
    ident.push(t("CodigoMunicipio", TagContent::Text(c_mun)));

    let cod_canc = input.codigo_motivo.as_deref().unwrap_or("1");
    let id = format!("canc{num}");
    let inf_pedido = tag(
        "tipos:InfPedidoCancelamento",
        &[("Id", &id)],
        TagContent::Children(vec![
            t("IdentificacaoNfse", TagContent::Children(ident)),
            t("CodigoCancelamento", TagContent::Text(cod_canc)),
        ]),
    );
    let pedido = tag("Pedido", &[], TagContent::Children(vec![inf_pedido]));
    let envio = tag(
        "CancelarNfseEnvio",
        &[("xmlns", NS_CANCELAR), ("xmlns:tipos", GINFES_TIPOS_NS)],
        TagContent::Children(vec![pedido]),
    );
    sign_abrasf_element_with_algorithm(
        &envio,
        &cert.private_key,
        &cert.certificate,
        "tipos:InfPedidoCancelamento",
        "Pedido",
        SignatureAlgorithm::Sha1,
    )
    .map_err(|e| MunError::Assinatura(format!("assinatura cancelamento Ginfes: {e}")))
}

/// Cabeçalho XML padrão Ginfes V3 (`cabecalho_v03.xsd`).
pub fn cabecalho_ginfes_v3() -> String {
    format!(
        "<ns2:cabecalho versao=\"3\" xmlns:ns2=\"{GINFES_CABEC_NS}\"><versaoDados>3</versaoDados></ns2:cabecalho>"
    )
}

/// Monta o envelope SOAP 1.1 Ginfes V3 (`arg0` cabeçalho + `arg1` dados).
pub fn montar_envelope_ginfes(operacao: &str, payload_xml: &str, ambiente: Ambiente) -> String {
    let svc_ns = match ambiente {
        Ambiente::Producao => "http://producao.ginfes.com.br",
        Ambiente::Homologacao => "http://homologacao.ginfes.com.br",
    };
    let arg0 = escape_xml(&cabecalho_ginfes_v3());
    let arg1 = escape_xml(payload_xml);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
<soapenv:Envelope xmlns:soapenv=\"{SOAP11_NS}\" xmlns:ns=\"{svc_ns}\">\
<soapenv:Body>\
<ns:{operacao}>\
<arg0>{arg0}</arg0>\
<arg1>{arg1}</arg1>\
</ns:{operacao}>\
</soapenv:Body>\
</soapenv:Envelope>"
    )
}

async fn post_ginfes(
    ctx: &ProviderCtx,
    endpoint: &str,
    envelope: &str,
    identificador_envio: Option<&str>,
) -> Result<(u16, String)> {
    let http = ctx.http_client()?;
    let url = ctx.resolver_endpoint(endpoint);

    let resp = http
        .post(url)
        .header("Content-Type", "text/xml; charset=utf-8")
        .header("SOAPAction", "")
        .body(envelope.to_owned())
        .send()
        .await
        .map_err(|e| match identificador_envio {
            Some(id) if !e.is_connect() => MunError::EnvioIncerto {
                identificador: id.to_owned(),
                motivo: format!("falha de rede após envio: {e}"),
            },
            _ => MunError::Transporte(format!("GINFES SOAP: {e}")),
        })?;

    let status = resp.status().as_u16();
    let body = resp.text().await.map_err(|e| match identificador_envio {
        Some(id) => MunError::EnvioIncerto {
            identificador: id.to_owned(),
            motivo: format!("falha ao ler resposta após envio: {e}"),
        },
        None => MunError::Transporte(format!("GINFES leitura resposta: {e}")),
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

/// Valida se o município é compatível com `GINFES` e resolve o endpoint do
/// gateway compartilhado `ServiceGinfesImpl` (ou `ProviderCtx::endpoint_override`).
///
/// Municípios mapeados no catálogo para outro provedor ou Padrão Nacional
/// (como Guarulhos `3518800`, atendido por `Giss`) são recusados antes da rede.
fn validar_e_resolver_endpoint_ginfes(ibge: Option<&str>, ctx: &ProviderCtx) -> Result<String> {
    let override_url = ctx
        .endpoint_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let cod = ibge.map(str::trim).filter(|s| !s.is_empty());

    if let Some(c) = cod {
        match resolve_municipio(c) {
            Some(DestinoNfse::Municipal(b)) if b.provedor == "GINFES" => {
                if let Some(ov) = override_url {
                    return Ok(ov.to_owned());
                }
                return Ok(match ctx.ambiente {
                    Ambiente::Producao => b.endpoint_producao,
                    Ambiente::Homologacao => b.endpoint_homologacao,
                });
            }
            Some(_) => {
                return Err(MunError::MunicipioNaoSuportado(format!(
                    "município {c} está mapeado para outro provedor/destino, não para GINFES"
                )));
            }
            None => {}
        }
    }

    if let Some(ov) = override_url {
        return Ok(ov.to_owned());
    }
    Ok(match ctx.ambiente {
        Ambiente::Producao => Ginfes::ENDPOINTS.producao.to_owned(),
        Ambiente::Homologacao => Ginfes::ENDPOINTS.homologacao.to_owned(),
    })
}

fn carregar_cert(ctx: &ProviderCtx) -> Result<fiscal_core::types::CertificateData> {
    fiscal_crypto::certificate::load_certificate(&ctx.pfx_der, &ctx.senha)
        .map_err(|e| MunError::Assinatura(format!("certificado GINFES: {e}")))
}

/// Interpreta retorno de `CancelarNfseV3` (suporta tanto `<Confirmacao>` quanto
/// `<Cancelamento><Confirmacao>` e `<Sucesso>true</Sucesso>`).
fn parse_cancelamento_ginfes(http_status: u16, body: &str, numero_nfse: &str) -> EmitOutput {
    let out = parse_cancelamento_output(http_status, body, numero_nfse);
    if out.status == Status::Cancelado {
        return out;
    }
    let inner = crate::abrasf::extrair_payload_soap(body);
    let parsed = parse_resposta_abrasf(body);
    let ok_sucesso = (200..300).contains(&http_status)
        && parsed.mensagens.is_empty()
        && (inner.contains("<Sucesso>true</Sucesso>")
            || inner.contains(":Sucesso>true</")
            || inner.contains("<Confirmacao")
            || inner.contains(":Confirmacao"));
    if ok_sucesso {
        EmitOutput {
            status: Status::Cancelado,
            numero_nfse: Some(numero_nfse.to_owned()),
            codigo_verificacao: None,
            protocolo: None,
            data_emissao: None,
            xml: Some(body.to_owned()),
            motivo: None,
            link: None,
            raw: body.to_owned(),
        }
    } else {
        out
    }
}

#[async_trait::async_trait]
impl MunicipalProvider for Ginfes {
    fn nome(&self) -> &'static str {
        "GINFES"
    }

    fn versao(&self) -> &'static str {
        "1.00"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        Self::caps()
    }

    fn municipios(&self) -> &'static [&'static str] {
        &["3548708"]
    }

    async fn emitir(&self, input: &EmitInput, ctx: &ProviderCtx) -> Result<EmitOutput> {
        let numero_lote = u64::try_from(input.rps.numero).unwrap_or(1).max(1);
        let lote = LoteInput {
            numero_lote,
            emitente: input.emitente.clone(),
            rps: vec![input.rps.clone()],
            modo_sincrono: false,
        };
        let res = self.emitir_lote(&lote, ctx).await?;
        if let Some(nota) = res.notas.into_iter().next() {
            return Ok(nota);
        }
        Ok(EmitOutput {
            status: res.status,
            numero_nfse: None,
            codigo_verificacao: None,
            protocolo: res.protocolo,
            data_emissao: res.data_recebimento,
            xml: if res.status == Status::Processando {
                Some(res.raw.clone())
            } else {
                None
            },
            motivo: formatar_mensagens(&res.mensagens),
            link: None,
            raw: res.raw,
        })
    }

    async fn emitir_lote(&self, input: &LoteInput, ctx: &ProviderCtx) -> Result<LoteOutput> {
        let c_mun = input.emitente.c_mun.trim();
        if c_mun.len() != 7 || !c_mun.bytes().all(|b| b.is_ascii_digit()) {
            return Err(MunError::Validacao(
                "emitente.c_mun (IBGE 7 dígitos) é obrigatório para emitir no Ginfes".into(),
            ));
        }
        let endpoint = validar_e_resolver_endpoint_ginfes(Some(c_mun), ctx)?;
        let cert = carregar_cert(ctx)?;
        let signed = build_e_assinar_lote_ginfes(input, &cert)?;
        let envelope = montar_envelope_ginfes("RecepcionarLoteRpsV3", &signed, ctx.ambiente);
        let id_envio = format!("LOTE-{}", input.numero_lote);
        let (status, body) = post_ginfes(ctx, &endpoint, &envelope, Some(&id_envio)).await?;
        Ok(parse_lote_output(status, &body, false))
    }

    async fn cancelar(&self, input: &CancelInput, ctx: &ProviderCtx) -> Result<EmitOutput> {
        let c_mun = ctx
            .codigo_municipio
            .as_deref()
            .map(str::trim)
            .filter(|s| s.len() == 7 && s.bytes().all(|b| b.is_ascii_digit()))
            .ok_or_else(|| {
                MunError::Validacao(
                    "ctx.codigo_municipio (IBGE 7 dígitos) é obrigatório para cancelar NFS-e no Ginfes"
                        .into(),
                )
            })?;
        let endpoint = validar_e_resolver_endpoint_ginfes(Some(c_mun), ctx)?;
        let cert = carregar_cert(ctx)?;
        let cnpj = ctx.cnpj.as_deref().ok_or_else(|| {
            MunError::Validacao("ctx.cnpj é obrigatório para cancelar NFS-e no Ginfes".into())
        })?;
        let signed = build_e_assinar_cancelamento_ginfes(
            input,
            cnpj,
            ctx.inscricao_municipal.as_deref(),
            c_mun,
            &cert,
        )?;
        let envelope = montar_envelope_ginfes("CancelarNfseV3", &signed, ctx.ambiente);
        let id_envio = format!("NFSE-{}", input.numero_nfse.trim());
        let (status, body) = post_ginfes(ctx, &endpoint, &envelope, Some(&id_envio)).await?;
        Ok(parse_cancelamento_ginfes(status, &body, &input.numero_nfse))
    }

    async fn consultar_lote(
        &self,
        protocolo: &str,
        ctx: &ProviderCtx,
    ) -> Result<ConsultaLoteOutput> {
        let endpoint = validar_e_resolver_endpoint_ginfes(ctx.codigo_municipio.as_deref(), ctx)?;
        let cnpj = ctx.cnpj.as_deref().ok_or_else(|| {
            MunError::Validacao("ctx.cnpj é obrigatório para consultar lote no Ginfes".into())
        })?;
        let xml = build_consultar_lote_ginfes(cnpj, ctx.inscricao_municipal.as_deref(), protocolo)?;
        let envelope = montar_envelope_ginfes("ConsultarLoteRpsV3", &xml, ctx.ambiente);
        let (_status, body) = post_ginfes(ctx, &endpoint, &envelope, None).await?;
        Ok(parse_consulta_lote_output(&body))
    }

    async fn consultar_situacao_lote(
        &self,
        protocolo: &str,
        ctx: &ProviderCtx,
    ) -> Result<SituacaoLoteOutput> {
        let endpoint = validar_e_resolver_endpoint_ginfes(ctx.codigo_municipio.as_deref(), ctx)?;
        let cnpj = ctx.cnpj.as_deref().ok_or_else(|| {
            MunError::Validacao(
                "ctx.cnpj é obrigatório para consultar situação do lote no Ginfes".into(),
            )
        })?;
        let xml = build_consultar_situacao_lote_ginfes(
            cnpj,
            ctx.inscricao_municipal.as_deref(),
            protocolo,
        )?;
        let envelope = montar_envelope_ginfes("ConsultarSituacaoLoteRpsV3", &xml, ctx.ambiente);
        let (_status, body) = post_ginfes(ctx, &endpoint, &envelope, None).await?;
        Ok(parse_situacao_lote_output(&body))
    }

    async fn consultar_por_rps(
        &self,
        input: &ConsultaRpsInput,
        ctx: &ProviderCtx,
    ) -> Result<EmitOutput> {
        let endpoint = validar_e_resolver_endpoint_ginfes(ctx.codigo_municipio.as_deref(), ctx)?;
        let cnpj = ctx.cnpj.as_deref().ok_or_else(|| {
            MunError::Validacao("ctx.cnpj é obrigatório para consultar RPS no Ginfes".into())
        })?;
        let xml = build_consultar_por_rps_ginfes(input, cnpj, ctx.inscricao_municipal.as_deref())?;
        let envelope = montar_envelope_ginfes("ConsultarNfsePorRpsV3", &xml, ctx.ambiente);
        let (status, body) = post_ginfes(ctx, &endpoint, &envelope, None).await?;
        Ok(parse_emit_output(status, &body))
    }
}
