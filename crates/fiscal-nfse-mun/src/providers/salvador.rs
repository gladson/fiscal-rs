//! Provedor **ISSSalvador** (Nota Salvador — Salvador/BA `2927408`).
//!
//! Implementado conforme a documentação oficial da SEFAZ Salvador:
//! - `ABRASF-Manual-de-Integracao.pdf` (`nota.salvador.ba.gov.br`, atualizado em 16/07/2026)
//! - Schema oficial `nfse_salvador.xsd` (`nota.salvador.ba.gov.br/arquivos/schema/nfse_salvador.zip`,
//!   atualizado em 06/11/2026)
//! - `Manual de Dados e Serviços Complementares.pdf` (`nfse.sefaz.salvador.ba.gov.br`)
//!
//! Particularidades oficiais de Salvador confirmadas em `nfse_salvador.xsd`:
//! - Namespace XML: `http://www.abrasf.org.br/ABRASF/arquivos/nfse.xsd`.
//! - Padrão ABRASF `1.00` assíncrono em lote (`EnviarLoteRpsEnvio`), com atributo
//!   `id` minúsculo em `<InfRps>` e `<LoteRps>`, alíquota fracionária (`0.0000`,
//!   ex.: `2%` = `0.0200`) e data/hora `AAAA-MM-DDTHH:MM:SS`.
//! - Inscrição municipal obrigatória no prestador; suporte aos campos da Reforma
//!   Tributária (`<NBS>`, `<cClassTrib>`, `<INDOP>`) em `<Servico>`.
//! - Serviços WCF separados sob `https://nfse.salvador.ba.gov.br/rps/...` (prod) e
//!   `https://notahml.salvador.ba.gov.br/rps/...` (hom), com SOAP 1.1 e namespace
//!   WCF `http://tempuri.org/`.
//! - **Cancelamento via Web Service desabilitado pela SEFAZ Salvador**
//!   (`nfse_salvador.xsd`: *"Cancelamento somente por processo administrativo"*);
//!   por isso `capabilities().cancelar` é `false` e `cancelar()` devolve
//!   `MunError::NaoImplementado("cancelar")`.

#![cfg(feature = "client")]

use fiscal_core::xml_utils::{TagContent, tag};
use fiscal_crypto::certificate::{SignatureAlgorithm, sign_abrasf_element_with_algorithm};

use crate::abrasf::transport::escape_xml;
use crate::abrasf::{
    AbrasfProfile, parse_consulta_lote_output, parse_emit_output, parse_lista_output,
    parse_lote_output, parse_resposta_abrasf, parse_situacao_lote_output,
};
use crate::capabilities::{AutenticacaoSuportada, ProviderCapabilities};
use crate::catalog::{DestinoNfse, resolve_municipio};
use crate::error::{MunError, Result};
use crate::model::{
    Ambiente, ConsultaListaOutput, ConsultaLoteOutput, ConsultaPeriodoInput, ConsultaRpsInput,
    EmitInput, EmitOutput, Emitente, Endereco, Intermediario, LinkParams, LoteInput, LoteOutput,
    Rps, SituacaoLoteOutput, Status, Tomador,
};
use crate::provider::{MunicipalProvider, ProviderCtx};
use crate::providers::Endpoints;

const SOAP11_NS: &str = "http://schemas.xmlsoap.org/soap/envelope/";
const TEMPURI_NS: &str = "http://tempuri.org/";

/// Namespace oficial do schema `nfse_salvador.xsd`.
pub const SALVADOR_XML_NS: &str = "http://www.abrasf.org.br/ABRASF/arquivos/nfse.xsd";

/// **ISSSalvador** — Nota Salvador (`2927408`), ABRASF 1.00 com customizações SEFAZ Salvador.
pub struct IssSalvador;

/// Instância estática do provedor ISSSalvador.
pub static ISS_SALVADOR: IssSalvador = IssSalvador;

impl IssSalvador {
    /// Bases de URL dos serviços WCF da SEFAZ Salvador.
    pub const ENDPOINTS: Endpoints = Endpoints {
        homologacao: "https://notahml.salvador.ba.gov.br/rps",
        producao: "https://nfse.salvador.ba.gov.br/rps",
    };

    /// Perfil ABRASF 1.00 ajustado para Salvador (`aliquota_dividir_100 = true`).
    pub const fn profile() -> AbrasfProfile {
        let mut p = AbrasfProfile::v1_00();
        p.namespace_xml = SALVADOR_XML_NS;
        p.aliquota_dividir_100 = true;
        p
    }

    /// Capacidades oficiais confirmadas no schema `nfse_salvador.xsd` e manual SEFAZ Salvador.
    pub const fn caps() -> ProviderCapabilities {
        ProviderCapabilities {
            emitir_unitario: true,
            emitir_lote_sincrono: false,
            emitir_lote_assincrono: true,
            // Cancelamento removido no schema oficial nfse_salvador.xsd
            // ("Cancelamento somente por processo administrativo").
            cancelar: false,
            substituir: false,
            consultar_por_numero: true,
            consultar_lote: true,
            consultar_situacao_lote: true,
            consultar_por_rps: true,
            consultar_por_faixa: false,
            consultar_por_periodo: true,
            gerar_link: true,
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

fn build_cpfcnpj(doc: &str) -> String {
    let d = digits(doc);
    let inner = if d.len() == 11 {
        tag("Cpf", &[], TagContent::Text(&d))
    } else {
        tag("Cnpj", &[], TagContent::Text(&d))
    };
    tag("CpfCnpj", &[], TagContent::Children(vec![inner]))
}

fn build_endereco(e: &Endereco) -> String {
    let mut c = vec![
        tag("Endereco", &[], TagContent::Text(&e.logradouro)),
        tag("Numero", &[], TagContent::Text(&e.numero)),
    ];
    if let Some(cpl) = &e.complemento {
        c.push(tag("Complemento", &[], TagContent::Text(cpl)));
    }
    c.push(tag("Bairro", &[], TagContent::Text(&e.bairro)));
    c.push(tag("CodigoMunicipio", &[], TagContent::Text(&e.c_mun)));
    c.push(tag("Uf", &[], TagContent::Text(&e.uf)));
    c.push(tag("Cep", &[], TagContent::Text(&digits(&e.cep))));
    tag("Endereco", &[], TagContent::Children(c))
}

fn build_tomador_salvador(t: &Tomador) -> Result<String> {
    let razao = t.razao_social.as_deref().ok_or_else(|| {
        MunError::Validacao("Salvador exige RazaoSocial do tomador (nfse_salvador.xsd)".into())
    })?;
    let mut c = Vec::new();
    if let Some(doc) = &t.doc {
        let mut ident = vec![build_cpfcnpj(doc)];
        if let Some(im) = &t.im {
            ident.push(tag("InscricaoMunicipal", &[], TagContent::Text(im)));
        }
        c.push(tag(
            "IdentificacaoTomador",
            &[],
            TagContent::Children(ident),
        ));
    }
    c.push(tag("RazaoSocial", &[], TagContent::Text(razao)));
    if let Some(end) = &t.endereco {
        c.push(build_endereco(end));
    }
    if let Some(em) = &t.email {
        c.push(tag(
            "Contato",
            &[],
            TagContent::Children(vec![tag("Email", &[], TagContent::Text(em))]),
        ));
    }
    Ok(tag("Tomador", &[], TagContent::Children(c)))
}

fn build_intermediario_salvador(i: &Intermediario) -> String {
    let mut c = vec![
        tag(
            "RazaoSocial",
            &[],
            TagContent::Text(i.razao_social.as_deref().unwrap_or("")),
        ),
        build_cpfcnpj(&i.doc),
    ];
    if let Some(im) = &i.im {
        c.push(tag("InscricaoMunicipal", &[], TagContent::Text(im)));
    }
    tag("IntermediarioServico", &[], TagContent::Children(c))
}

fn build_prestador_v1(cnpj: &str, im: Option<&str>) -> Result<String> {
    let cnpj_limpo = digits(cnpj);
    if cnpj_limpo.is_empty() {
        return Err(MunError::Validacao(
            "CNPJ do prestador é obrigatório para Salvador".into(),
        ));
    }
    let im = im.map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| {
        MunError::Validacao(
            "InscricaoMunicipal do prestador é obrigatória em Salvador (nfse_salvador.xsd)".into(),
        )
    })?;
    Ok(tag(
        "Prestador",
        &[],
        TagContent::Children(vec![
            tag("Cnpj", &[], TagContent::Text(&cnpj_limpo)),
            tag("InscricaoMunicipal", &[], TagContent::Text(im)),
        ]),
    ))
}

/// Monta `<Rps><InfRps id="...">` conforme `nfse_salvador.xsd`.
fn build_rps_salvador(e: &Emitente, r: &Rps, profile: &AbrasfProfile) -> Result<String> {
    let s = &r.servico;
    let c_mun = s.c_mun_prestacao.as_deref().unwrap_or(&e.c_mun);

    let ident_rps = tag(
        "IdentificacaoRps",
        &[],
        TagContent::Children(vec![
            tag("Numero", &[], TagContent::Text(&r.numero.to_string())),
            tag("Serie", &[], TagContent::Text(&r.serie)),
            tag("Tipo", &[], TagContent::Text(&r.tipo.to_string())),
        ]),
    );

    let mut valores = vec![tag(
        "ValorServicos",
        &[],
        TagContent::Text(&centavos(s.valor_centavos)),
    )];
    if s.valor_deducoes_centavos > 0 {
        valores.push(tag(
            "ValorDeducoes",
            &[],
            TagContent::Text(&centavos(s.valor_deducoes_centavos)),
        ));
    }
    if s.valor_pis_centavos > 0 {
        valores.push(tag(
            "ValorPis",
            &[],
            TagContent::Text(&centavos(s.valor_pis_centavos)),
        ));
    }
    if s.valor_cofins_centavos > 0 {
        valores.push(tag(
            "ValorCofins",
            &[],
            TagContent::Text(&centavos(s.valor_cofins_centavos)),
        ));
    }
    if s.valor_inss_centavos > 0 {
        valores.push(tag(
            "ValorInss",
            &[],
            TagContent::Text(&centavos(s.valor_inss_centavos)),
        ));
    }
    if s.valor_ir_centavos > 0 {
        valores.push(tag(
            "ValorIr",
            &[],
            TagContent::Text(&centavos(s.valor_ir_centavos)),
        ));
    }
    if s.valor_csll_centavos > 0 {
        valores.push(tag(
            "ValorCsll",
            &[],
            TagContent::Text(&centavos(s.valor_csll_centavos)),
        ));
    }
    valores.push(tag(
        "IssRetido",
        &[],
        TagContent::Text(if s.iss_retido { "1" } else { "2" }),
    ));
    if s.outras_retencoes_centavos > 0 {
        valores.push(tag(
            "OutrasRetencoes",
            &[],
            TagContent::Text(&centavos(s.outras_retencoes_centavos)),
        ));
    }
    if let Some(a) = &s.aliquota_iss {
        let formatada = profile.formatar_aliquota(a)?;
        valores.push(tag("Aliquota", &[], TagContent::Text(&formatada)));
    }
    if s.desconto_incondicionado_centavos > 0 {
        valores.push(tag(
            "DescontoIncondicionado",
            &[],
            TagContent::Text(&centavos(s.desconto_incondicionado_centavos)),
        ));
    }
    if s.desconto_condicionado_centavos > 0 {
        valores.push(tag(
            "DescontoCondicionado",
            &[],
            TagContent::Text(&centavos(s.desconto_condicionado_centavos)),
        ));
    }

    let mut servico = vec![
        tag("Valores", &[], TagContent::Children(valores)),
        tag(
            "ItemListaServico",
            &[],
            TagContent::Text(&s.item_lista_servico),
        ),
    ];
    if let Some(cnae) = &s.cnae {
        servico.push(tag("CodigoCnae", &[], TagContent::Text(cnae)));
    }
    if let Some(ct) = &s.cod_tributacao_municipio {
        servico.push(tag("CodigoTributacaoMunicipio", &[], TagContent::Text(ct)));
    }
    servico.push(tag(
        "Discriminacao",
        &[],
        TagContent::Text(&s.discriminacao),
    ));
    servico.push(tag("CodigoMunicipio", &[], TagContent::Text(c_mun)));
    // Campos da Reforma Tributária previstos no nfse_salvador.xsd (11/2026)
    if let Some(nbs) = &s.nbs {
        servico.push(tag("NBS", &[], TagContent::Text(nbs)));
    }
    if let Some(cc) = s
        .c_class_trib
        .as_deref()
        .or_else(|| s.ibscbs.as_ref().and_then(|i| i.c_class_trib.as_deref()))
    {
        servico.push(tag("cClassTrib", &[], TagContent::Text(cc)));
    }
    if let Some(indop) = s
        .c_ind_op
        .as_deref()
        .or_else(|| s.ibscbs.as_ref().and_then(|i| i.c_ind_op.as_deref()))
    {
        servico.push(tag("INDOP", &[], TagContent::Text(indop)));
    }

    let prestador = build_prestador_v1(&e.cnpj, e.im.as_deref())?;
    let tomador = build_tomador_salvador(&r.tomador)?;

    let mut inf = vec![
        ident_rps,
        tag(
            "DataEmissao",
            &[],
            TagContent::Text(&profile.formatar_data(&r.data_emissao)),
        ),
        tag(
            "NaturezaOperacao",
            &[],
            TagContent::Text(r.natureza_operacao.as_deref().unwrap_or("1")),
        ),
    ];
    if let Some(reg) = &r.regime_especial_tributacao {
        inf.push(tag("RegimeEspecialTributacao", &[], TagContent::Text(reg)));
    }
    inf.push(tag(
        "OptanteSimplesNacional",
        &[],
        TagContent::Text(if e.optante_simples { "1" } else { "2" }),
    ));
    inf.push(tag(
        "IncentivadorCultural",
        &[],
        TagContent::Text(if r.incentivador_cultural { "1" } else { "2" }),
    ));
    inf.push(tag("Status", &[], TagContent::Text("1")));
    inf.push(tag("Servico", &[], TagContent::Children(servico)));
    inf.push(prestador);
    inf.push(tomador);
    if let Some(interm) = &r.intermediario {
        inf.push(build_intermediario_salvador(interm));
    }
    if let Some(cc) = &s.construcao_civil {
        let mut cc_children = Vec::new();
        if let Some(cod) = &cc.codigo_obra {
            cc_children.push(tag("CodigoObra", &[], TagContent::Text(cod)));
        }
        if let Some(art) = &cc.art {
            cc_children.push(tag("Art", &[], TagContent::Text(art)));
        }
        // Grafia literal do schema oficial nfse_salvador.xsd: <ContrucaoCivil>.
        inf.push(tag(
            "ContrucaoCivil",
            &[],
            TagContent::Children(cc_children),
        ));
    }

    let id = format!("rps{}{}", r.numero, r.serie);
    let inf_rps = tag("InfRps", &[("id", &id)], TagContent::Children(inf));
    Ok(tag("Rps", &[], TagContent::Children(vec![inf_rps])))
}

/// Monta e assina `<EnviarLoteRpsEnvio>` conforme `nfse_salvador.xsd`.
pub fn build_e_assinar_lote_salvador(
    input: &LoteInput,
    cert: &fiscal_core::types::CertificateData,
) -> Result<String> {
    if input.rps.is_empty() {
        return Err(MunError::Validacao(
            "lote RPS deve conter ao menos um RPS".into(),
        ));
    }
    let profile = IssSalvador::profile();
    let im = input
        .emitente
        .im
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            MunError::Validacao(
                "InscricaoMunicipal do prestador é obrigatória em Salvador (nfse_salvador.xsd)"
                    .into(),
            )
        })?;

    let mut rps_list = Vec::with_capacity(input.rps.len());
    for r in &input.rps {
        let rps_xml = build_rps_salvador(&input.emitente, r, &profile)?;
        let rps_signed = sign_abrasf_element_with_algorithm(
            &rps_xml,
            &cert.private_key,
            &cert.certificate,
            "InfRps",
            "Rps",
            SignatureAlgorithm::Sha1,
        )
        .map_err(|e| MunError::Assinatura(format!("assinatura RPS Salvador #{}: {e}", r.numero)))?;
        rps_list.push(rps_signed);
    }

    let lote_id = format!("lote{}", input.numero_lote);
    let lote_rps = tag(
        "LoteRps",
        &[("id", &lote_id)],
        TagContent::Children(vec![
            tag(
                "NumeroLote",
                &[],
                TagContent::Text(&input.numero_lote.to_string()),
            ),
            tag("Cnpj", &[], TagContent::Text(&digits(&input.emitente.cnpj))),
            tag("InscricaoMunicipal", &[], TagContent::Text(im)),
            tag(
                "QuantidadeRps",
                &[],
                TagContent::Text(&rps_list.len().to_string()),
            ),
            tag("ListaRps", &[], TagContent::Children(rps_list)),
        ]),
    );
    let envio = tag(
        "EnviarLoteRpsEnvio",
        &[("xmlns", SALVADOR_XML_NS)],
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
    .map_err(|e| MunError::Assinatura(format!("assinatura lote Salvador: {e}")))
}

/// Monta `<ConsultarSituacaoLoteRpsEnvio>` para Salvador.
pub fn build_consultar_situacao_lote_salvador(
    cnpj: &str,
    im: Option<&str>,
    protocolo: &str,
) -> Result<String> {
    if protocolo.trim().is_empty() {
        return Err(MunError::Validacao("protocolo não pode ser vazio".into()));
    }
    let prestador = build_prestador_v1(cnpj, im)?;
    Ok(tag(
        "ConsultarSituacaoLoteRpsEnvio",
        &[("xmlns", SALVADOR_XML_NS)],
        TagContent::Children(vec![
            prestador,
            tag("Protocolo", &[], TagContent::Text(protocolo.trim())),
        ]),
    ))
}

/// Monta `<ConsultarLoteRpsEnvio>` para Salvador.
pub fn build_consultar_lote_salvador(
    cnpj: &str,
    im: Option<&str>,
    protocolo: &str,
) -> Result<String> {
    if protocolo.trim().is_empty() {
        return Err(MunError::Validacao("protocolo não pode ser vazio".into()));
    }
    let prestador = build_prestador_v1(cnpj, im)?;
    Ok(tag(
        "ConsultarLoteRpsEnvio",
        &[("xmlns", SALVADOR_XML_NS)],
        TagContent::Children(vec![
            prestador,
            tag("Protocolo", &[], TagContent::Text(protocolo.trim())),
        ]),
    ))
}

/// Monta `<ConsultarNfseRpsEnvio>` para Salvador.
pub fn build_consultar_por_rps_salvador(
    input: &ConsultaRpsInput,
    cnpj: &str,
    im: Option<&str>,
) -> Result<String> {
    let ident_rps = tag(
        "IdentificacaoRps",
        &[],
        TagContent::Children(vec![
            tag("Numero", &[], TagContent::Text(&input.numero.to_string())),
            tag("Serie", &[], TagContent::Text(&input.serie)),
            tag("Tipo", &[], TagContent::Text(&input.tipo.to_string())),
        ]),
    );
    let prestador = build_prestador_v1(cnpj, im)?;
    Ok(tag(
        "ConsultarNfseRpsEnvio",
        &[("xmlns", SALVADOR_XML_NS)],
        TagContent::Children(vec![ident_rps, prestador]),
    ))
}

/// Monta `<ConsultarNfseEnvio>` para consulta por número ou por período em Salvador.
pub fn build_consultar_nfse_salvador(
    cnpj: &str,
    im: Option<&str>,
    numero_nfse: Option<&str>,
    periodo: Option<(&str, &str)>,
) -> Result<String> {
    let prestador = build_prestador_v1(cnpj, im)?;
    let mut children = vec![prestador];
    if let Some(num) = numero_nfse {
        let limpo = digits(num);
        if limpo.is_empty() {
            return Err(MunError::Validacao(
                "numero_nfse inválido para consulta em Salvador".into(),
            ));
        }
        children.push(tag("NumeroNfse", &[], TagContent::Text(&limpo)));
    }
    if let Some((ini, fim)) = periodo {
        let d_ini = ini.split('T').next().unwrap_or(ini).trim();
        let d_fim = fim.split('T').next().unwrap_or(fim).trim();
        children.push(tag(
            "PeriodoEmissao",
            &[],
            TagContent::Children(vec![
                tag("DataInicial", &[], TagContent::Text(d_ini)),
                tag("DataFinal", &[], TagContent::Text(d_fim)),
            ]),
        ));
    }
    Ok(tag(
        "ConsultarNfseEnvio",
        &[("xmlns", SALVADOR_XML_NS)],
        TagContent::Children(children),
    ))
}

/// Monta envelope SOAP 1.1 WCF (`http://tempuri.org/`) para os serviços de Salvador.
pub fn montar_envelope_salvador(operacao: &str, parametro: &str, payload_xml: &str) -> String {
    let escapado = escape_xml(payload_xml);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
<soapenv:Envelope xmlns:soapenv=\"{SOAP11_NS}\" xmlns:tem=\"{TEMPURI_NS}\">\
<soapenv:Body>\
<tem:{operacao}>\
<tem:{parametro}>{escapado}</tem:{parametro}>\
</tem:{operacao}>\
</soapenv:Body>\
</soapenv:Envelope>"
    )
}

/// Valida se o município é compatível com `ISSSalvador` (`2927408`) e resolve a URL efetiva.
fn endpoint_servico_salvador(
    ibge: Option<&str>,
    ctx: &ProviderCtx,
    sufixo_svc: &str,
) -> Result<String> {
    let cod = ibge.map(str::trim).filter(|s| !s.is_empty());
    if let Some(c) = cod {
        match resolve_municipio(c) {
            Some(DestinoNfse::Municipal(b)) if b.provedor == "ISSSalvador" => {}
            Some(_) => {
                return Err(MunError::MunicipioNaoSuportado(format!(
                    "município {c} está mapeado para outro provedor/destino, não para ISSSalvador"
                )));
            }
            None if ctx
                .endpoint_override
                .as_deref()
                .map(str::trim)
                .is_none_or(str::is_empty) =>
            {
                return Err(MunError::MunicipioNaoSuportado(format!(
                    "município {c} não é atendido por ISSSalvador (somente 2927408)"
                )));
            }
            None => {}
        }
    } else if ctx
        .endpoint_override
        .as_deref()
        .map(str::trim)
        .is_none_or(str::is_empty)
    {
        return Err(MunError::Validacao(
            "ctx.codigo_municipio é obrigatório para ISSSalvador sem endpoint_override".into(),
        ));
    }

    if let Some(ov) = ctx
        .endpoint_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Ok(ov.to_owned());
    }
    let base = match ctx.ambiente {
        Ambiente::Producao => IssSalvador::ENDPOINTS.producao,
        Ambiente::Homologacao => IssSalvador::ENDPOINTS.homologacao,
    };
    Ok(format!("{base}/{sufixo_svc}"))
}

async fn post_salvador(
    ibge: Option<&str>,
    ctx: &ProviderCtx,
    sufixo_svc: &str,
    soap_action: &str,
    envelope: &str,
    identificador_envio: Option<&str>,
) -> Result<(u16, String)> {
    let url = endpoint_servico_salvador(ibge, ctx, sufixo_svc)?;
    let http = ctx.http_client()?;

    let resp = http
        .post(&url)
        .header("Content-Type", "text/xml; charset=utf-8")
        .header("SOAPAction", soap_action)
        .body(envelope.to_owned())
        .send()
        .await
        .map_err(|e| match identificador_envio {
            Some(id) if !e.is_connect() => MunError::EnvioIncerto {
                identificador: id.to_owned(),
                motivo: format!("falha de rede após envio: {e}"),
            },
            _ => MunError::Transporte(format!("ISSSalvador SOAP: {e}")),
        })?;

    let status = resp.status().as_u16();
    let body = resp.text().await.map_err(|e| match identificador_envio {
        Some(id) => MunError::EnvioIncerto {
            identificador: id.to_owned(),
            motivo: format!("falha ao ler resposta após envio: {e}"),
        },
        None => MunError::Transporte(format!("ISSSalvador leitura resposta: {e}")),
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

fn carregar_cert(ctx: &ProviderCtx) -> Result<fiscal_core::types::CertificateData> {
    fiscal_crypto::certificate::load_certificate(&ctx.pfx_der, &ctx.senha)
        .map_err(|e| MunError::Assinatura(format!("certificado ISSSalvador: {e}")))
}

/// Monta a URL pública de visualização/impressão da Nota Salvador (`notaprintimg.aspx`).
pub fn gerar_link_salvador(params: &LinkParams) -> Option<String> {
    let numero = params.numero_nfse.trim();
    let im = params
        .inscricao_municipal
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    let codigo = params
        .codigo_verificacao
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    if numero.is_empty() {
        return None;
    }
    Some(format!(
        "https://nfse.salvador.ba.gov.br/site/contribuinte/nota/notaprintimg.aspx?ccm={im}&nf={numero}&cod={codigo}&imprimir=1"
    ))
}

#[async_trait::async_trait]
impl MunicipalProvider for IssSalvador {
    fn nome(&self) -> &'static str {
        "ISSSalvador"
    }

    fn versao(&self) -> &'static str {
        "1.00"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        Self::caps()
    }

    fn municipios(&self) -> &'static [&'static str] {
        &["2927408"]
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
        if let Some(mut nota) = res.notas.into_iter().next() {
            if nota.link.is_none()
                && let Some(num) = &nota.numero_nfse
            {
                nota.link = gerar_link_salvador(&LinkParams {
                    numero_nfse: num.clone(),
                    codigo_verificacao: nota.codigo_verificacao.clone(),
                    cnpj_prestador: input.emitente.cnpj.clone(),
                    inscricao_municipal: input.emitente.im.clone(),
                    codigo_municipio: input.emitente.c_mun.clone(),
                });
            }
            return Ok(nota);
        }
        let motivo = crate::abrasf::formatar_mensagens(&res.mensagens);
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
            motivo,
            link: None,
            raw: res.raw,
        })
    }

    async fn emitir_lote(&self, input: &LoteInput, ctx: &ProviderCtx) -> Result<LoteOutput> {
        let _ = endpoint_servico_salvador(
            Some(&input.emitente.c_mun),
            ctx,
            "ENVIOLOTERPS/EnvioLoteRPS.svc",
        )?;
        let cert = carregar_cert(ctx)?;
        let signed = build_e_assinar_lote_salvador(input, &cert)?;
        let envelope = montar_envelope_salvador("EnviarLoteRPS", "loteXML", &signed);
        let id_envio = format!("LOTE-{}", input.numero_lote);
        let (status, body) = post_salvador(
            Some(&input.emitente.c_mun),
            ctx,
            "ENVIOLOTERPS/EnvioLoteRPS.svc",
            "http://tempuri.org/IEnvioLoteRPS/EnviarLoteRPS",
            &envelope,
            Some(&id_envio),
        )
        .await?;
        Ok(parse_lote_output(status, &body, false))
    }

    async fn consultar(&self, numero_nfse: &str, ctx: &ProviderCtx) -> Result<EmitOutput> {
        let _ = endpoint_servico_salvador(
            ctx.codigo_municipio.as_deref(),
            ctx,
            "CONSULTANFSE/ConsultaNfse.svc",
        )?;
        let cnpj = ctx.cnpj.as_deref().ok_or_else(|| {
            MunError::Validacao("ctx.cnpj é obrigatório para consultar NFS-e em Salvador".into())
        })?;
        let xml = build_consultar_nfse_salvador(
            cnpj,
            ctx.inscricao_municipal.as_deref(),
            Some(numero_nfse),
            None,
        )?;
        let envelope = montar_envelope_salvador("ConsultarNfse", "consultaxml", &xml);
        let (status, body) = post_salvador(
            ctx.codigo_municipio.as_deref(),
            ctx,
            "CONSULTANFSE/ConsultaNfse.svc",
            "http://tempuri.org/IConsultaNfse/ConsultarNfse",
            &envelope,
            None,
        )
        .await?;
        let mut out = parse_emit_output(status, &body);
        if out.link.is_none()
            && let Some(num) = &out.numero_nfse
        {
            out.link = gerar_link_salvador(&LinkParams {
                numero_nfse: num.clone(),
                codigo_verificacao: out.codigo_verificacao.clone(),
                cnpj_prestador: cnpj.to_owned(),
                inscricao_municipal: ctx.inscricao_municipal.clone(),
                codigo_municipio: ctx
                    .codigo_municipio
                    .clone()
                    .unwrap_or_else(|| "2927408".into()),
            });
        }
        Ok(out)
    }

    async fn consultar_lote(
        &self,
        protocolo: &str,
        ctx: &ProviderCtx,
    ) -> Result<ConsultaLoteOutput> {
        let _ = endpoint_servico_salvador(
            ctx.codigo_municipio.as_deref(),
            ctx,
            "CONSULTALOTERPS/ConsultaLoteRPS.svc",
        )?;
        let cnpj = ctx.cnpj.as_deref().ok_or_else(|| {
            MunError::Validacao("ctx.cnpj é obrigatório para consultar lote em Salvador".into())
        })?;
        let xml =
            build_consultar_lote_salvador(cnpj, ctx.inscricao_municipal.as_deref(), protocolo)?;
        let envelope = montar_envelope_salvador("ConsultarLoteRPS", "loteXML", &xml);
        let (_status, body) = post_salvador(
            ctx.codigo_municipio.as_deref(),
            ctx,
            "CONSULTALOTERPS/ConsultaLoteRPS.svc",
            "http://tempuri.org/IConsultaLoteRPS/ConsultarLoteRPS",
            &envelope,
            None,
        )
        .await?;
        Ok(parse_consulta_lote_output(&body))
    }

    async fn consultar_situacao_lote(
        &self,
        protocolo: &str,
        ctx: &ProviderCtx,
    ) -> Result<SituacaoLoteOutput> {
        let _ = endpoint_servico_salvador(
            ctx.codigo_municipio.as_deref(),
            ctx,
            "CONSULTASITUACAOLOTERPS/ConsultaSituacaoLoteRPS.svc",
        )?;
        let cnpj = ctx.cnpj.as_deref().ok_or_else(|| {
            MunError::Validacao(
                "ctx.cnpj é obrigatório para consultar situação do lote em Salvador".into(),
            )
        })?;
        let xml = build_consultar_situacao_lote_salvador(
            cnpj,
            ctx.inscricao_municipal.as_deref(),
            protocolo,
        )?;
        let envelope = montar_envelope_salvador("ConsultarSituacaoLoteRPS", "loteXML", &xml);
        let (_status, body) = post_salvador(
            ctx.codigo_municipio.as_deref(),
            ctx,
            "CONSULTASITUACAOLOTERPS/ConsultaSituacaoLoteRPS.svc",
            "http://tempuri.org/IConsultaSituacaoLoteRPS/ConsultarSituacaoLoteRPS",
            &envelope,
            None,
        )
        .await?;
        Ok(parse_situacao_lote_output(&body))
    }

    async fn consultar_por_rps(
        &self,
        input: &ConsultaRpsInput,
        ctx: &ProviderCtx,
    ) -> Result<EmitOutput> {
        let _ = endpoint_servico_salvador(
            ctx.codigo_municipio.as_deref(),
            ctx,
            "CONSULTANFSERPS/ConsultaNfseRPS.svc",
        )?;
        let cnpj = ctx.cnpj.as_deref().ok_or_else(|| {
            MunError::Validacao("ctx.cnpj é obrigatório para consultar RPS em Salvador".into())
        })?;
        let xml =
            build_consultar_por_rps_salvador(input, cnpj, ctx.inscricao_municipal.as_deref())?;
        let envelope = montar_envelope_salvador("ConsultarNfseRPS", "consultaxml", &xml);
        let (status, body) = post_salvador(
            ctx.codigo_municipio.as_deref(),
            ctx,
            "CONSULTANFSERPS/ConsultaNfseRPS.svc",
            "http://tempuri.org/IConsultaNfseRPS/ConsultarNfseRPS",
            &envelope,
            None,
        )
        .await?;
        Ok(parse_emit_output(status, &body))
    }

    async fn consultar_por_periodo(
        &self,
        input: &ConsultaPeriodoInput,
        ctx: &ProviderCtx,
    ) -> Result<ConsultaListaOutput> {
        let _ = endpoint_servico_salvador(
            ctx.codigo_municipio.as_deref(),
            ctx,
            "CONSULTANFSE/ConsultaNfse.svc",
        )?;
        let cnpj = ctx.cnpj.as_deref().ok_or_else(|| {
            MunError::Validacao("ctx.cnpj é obrigatório para consultar período em Salvador".into())
        })?;
        let xml = build_consultar_nfse_salvador(
            cnpj,
            ctx.inscricao_municipal.as_deref(),
            None,
            Some((&input.data_inicial, &input.data_final)),
        )?;
        let envelope = montar_envelope_salvador("ConsultarNfse", "consultaxml", &xml);
        let (_status, body) = post_salvador(
            ctx.codigo_municipio.as_deref(),
            ctx,
            "CONSULTANFSE/ConsultaNfse.svc",
            "http://tempuri.org/IConsultaNfse/ConsultarNfse",
            &envelope,
            None,
        )
        .await?;
        Ok(parse_lista_output(&body))
    }

    fn gerar_link(&self, params: &LinkParams) -> Option<String> {
        gerar_link_salvador(params)
    }
}
