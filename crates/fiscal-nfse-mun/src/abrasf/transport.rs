//! Transporte SOAP 1.1/1.2 parametrizado para o motor ABRASF.
//!
//! Os dois estilos mais comuns são:
//! - [`SoapStyle::CabecDadosEscapado`]: `<nfseCabecMsg>` + `<nfseDadosMsg>` escapados (ISSNet, Giss, WebISS, ABRASF 2.02/2.04).
//! - [`SoapStyle::LiteralInline`]: elemento `*Envio` inline no corpo SOAP (DSF 2.03).
//!
//! Os outros estilos de [`SoapStyle`] atendem provedores com envelope próprio: Betha, Fiorilli,
//! Pronim e EloTech.

use crate::abrasf::parser::parse_emit_output;
use crate::abrasf::profile::{AbrasfProfile, SoapStyle, SoapVersion};
use crate::error::{MunError, Result};
use crate::model::EmitOutput;
use crate::provider::CredenciaisProvedor;

const SOAP11_NS: &str = "http://schemas.xmlsoap.org/soap/envelope/";
const SOAP12_NS: &str = "http://www.w3.org/2003/05/soap-envelope";
const NFSE_SVC_NS: &str = "http://nfse.abrasf.org.br";

/// Escapa caracteres especiais XML para inserção em `<nfseCabecMsg>` / `<nfseDadosMsg>`.
pub(crate) fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Monta o XML de cabeçalho padrão ABRASF (`<cabecalho versao="...">`).
pub fn build_cabecalho(profile: &AbrasfProfile) -> String {
    let v = profile.versao.versao_cabecalho();
    format!(
        "<cabecalho xmlns=\"{}\" versao=\"{v}\"><versaoDados>{v}</versaoDados></cabecalho>",
        profile.namespace_xml
    )
}

/// Monta o envelope SOAP (1.1 ou 1.2) parametrizado pelo [`AbrasfProfile`].
///
/// `operacao` é o nome da operação SOAP no WSDL (ex.: `"GerarNfse"`,
/// `"RecepcionarLoteRps"`, `"RecepcionarLoteRpsSincrono"`, `"CancelarNfse"`,
/// `"SubstituirNfse"`, `"ConsultarLoteRps"`, `"ConsultarNfsePorRps"`, etc.).
///
/// # Errors
///
/// Devolve [`MunError::CredenciaisAusentes`] se o perfil leva usuário e senha no corpo SOAP;
/// para esses, use [`montar_envelope_soap_com_credenciais`].
pub fn montar_envelope_soap(
    operacao: &str,
    payload_xml: &str,
    profile: &AbrasfProfile,
) -> Result<String> {
    montar_envelope_soap_com_credenciais(operacao, payload_xml, profile, None)
}

/// Monta o envelope SOAP como [`montar_envelope_soap`], com as credenciais que alguns
/// provedores exigem dentro do corpo SOAP.
///
/// # Errors
///
/// Devolve [`MunError::CredenciaisAusentes`] se o perfil exige usuário e senha e um deles
/// falta ou está vazio.
pub fn montar_envelope_soap_com_credenciais(
    operacao: &str,
    payload_xml: &str,
    profile: &AbrasfProfile,
    credenciais: Option<&CredenciaisProvedor>,
) -> Result<String> {
    let soap_ns = match profile.soap_version {
        SoapVersion::Soap11 => SOAP11_NS,
        SoapVersion::Soap12 => SOAP12_NS,
    };
    let svc_ns = profile.namespace_servico;
    let nome = profile.nomes_operacao.nome(operacao);
    let sem_declaracao = |xml: &str| -> String {
        xml.trim_start()
            .strip_prefix("<?xml version=\"1.0\" encoding=\"UTF-8\"?>")
            .unwrap_or(xml)
            .to_owned()
    };
    let mut header = String::new();

    let body_content = match profile.soap_style {
        SoapStyle::CabecDadosEscapado | SoapStyle::CabecDadosSemSufixo => {
            let sufixo = if profile.soap_style == SoapStyle::CabecDadosEscapado {
                "Request"
            } else {
                ""
            };
            let cabec = escape_xml(&build_cabecalho(profile));
            let dados = escape_xml(payload_xml);
            format!(
                "<nfse:{nome}{sufixo}>\
<nfseCabecMsg>{cabec}</nfseCabecMsg>\
<nfseDadosMsg>{dados}</nfseDadosMsg>\
</nfse:{nome}{sufixo}>"
            )
        }
        SoapStyle::LiteralInline => {
            let sem_decl = sem_declaracao(payload_xml);
            format!("<nfse:{nome}>{sem_decl}</nfse:{nome}>")
        }
        SoapStyle::LiteralComCredenciais => {
            let (usuario, senha) = usuario_e_senha(credenciais)?;
            format!(
                "<nfse:{nome}>{}<username>{}</username><password>{}</password></nfse:{nome}>",
                sem_declaracao(payload_xml),
                escape_xml(usuario),
                escape_xml(senha)
            )
        }
        SoapStyle::XmlEnvioComCabecalho => {
            let v = profile.versao.versao_cabecalho();
            header = format!(
                "<soapenv:Header><nfse:cabecalho versao=\"{v}\">\
<nfse:versaoDados>{v}</nfse:versaoDados></nfse:cabecalho></soapenv:Header>"
            );
            format!(
                "<nfse:{nome}><nfse:xmlEnvio>{}</nfse:xmlEnvio></nfse:{nome}>",
                escape_xml(payload_xml)
            )
        }
        SoapStyle::CorpoDireto => sem_declaracao(payload_xml),
    };

    Ok(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
<soapenv:Envelope xmlns:soapenv=\"{soap_ns}\" xmlns:nfse=\"{svc_ns}\">\
{header}<soapenv:Body>{body_content}</soapenv:Body>\
</soapenv:Envelope>"
    ))
}

/// Usuário e senha preenchidos, ou erro que diz só o que falta.
fn usuario_e_senha(credenciais: Option<&CredenciaisProvedor>) -> Result<(&str, &str)> {
    let preenchido = |v: &'_ Option<String>| v.as_deref().is_some_and(|s| !s.trim().is_empty());
    credenciais
        .filter(|c| preenchido(&c.usuario) && preenchido(&c.senha))
        .and_then(|c| Some((c.usuario.as_deref()?, c.senha.as_deref()?)))
        .ok_or(MunError::CredenciaisAusentes(
            "o provedor exige usuario e senha em credenciais",
        ))
}

/// Extrai o `<Rps>...</Rps>` (já assinado) do `GerarNfseEnvio` standalone.
fn extrai_rps(signed_envio: &str) -> Result<&str> {
    let ini = signed_envio
        .find("<Rps>")
        .or_else(|| signed_envio.find("<Rps "))
        .ok_or_else(|| MunError::Xml("<Rps> não encontrado".into()))?;
    let fim = signed_envio
        .rfind("</Rps>")
        .ok_or_else(|| MunError::Xml("</Rps> não encontrado".into()))?
        + "</Rps>".len();
    Ok(&signed_envio[ini..fim])
}

/// Monta o envelope SOAP legado do `GerarNfse` (DSF 2.03 literal inline).
pub fn soap_gerar_nfse(signed_envio: &str) -> Result<String> {
    let rps = extrai_rps(signed_envio)?;
    Ok(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
<soapenv:Envelope xmlns:soapenv=\"{SOAP11_NS}\" xmlns:nfse=\"{NFSE_SVC_NS}\">\
<soapenv:Body><nfse:GerarNfse><GerarNfseEnvio>{rps}</GerarNfseEnvio></nfse:GerarNfse></soapenv:Body>\
</soapenv:Envelope>"
    ))
}

/// Interpreta o retorno SOAP `GerarNfseResposta`/erros → [`EmitOutput`].
///
/// Usa o parser estruturado `quick-xml` de [`crate::abrasf::parser`].
pub fn parse_retorno(http_status: u16, body: &str) -> EmitOutput {
    parse_emit_output(http_status, body)
}

/// Envia um envelope SOAP ABRASF respeitando SOAP 1.1/1.2 e credenciais opcionais do contexto.
#[cfg(feature = "client")]
pub async fn post_soap(
    ctx: &crate::provider::ProviderCtx,
    endpoint: &str,
    operacao: &str,
    envelope: &str,
    profile: &AbrasfProfile,
) -> Result<(u16, String)> {
    use base64::Engine as _;
    let http = ctx.http_client()?;
    let url = ctx.resolver_endpoint(endpoint);
    let action = profile.soap_action(operacao);

    let mut req = http.post(url);
    req = match profile.soap_version {
        SoapVersion::Soap11 => req
            .header("Content-Type", "text/xml; charset=utf-8")
            .header("SOAPAction", action),
        SoapVersion::Soap12 => {
            let ct = if action.is_empty() {
                "application/soap+xml; charset=utf-8".to_owned()
            } else {
                format!("application/soap+xml; charset=utf-8; action=\"{action}\"")
            };
            req.header("Content-Type", ct)
        }
    };

    if let Some(cred) = &ctx.credenciais
        && !profile.soap_style.credenciais_no_corpo()
    {
        if let Some(token) = &cred.token {
            req = req.header("Authorization", format!("Bearer {token}"));
        } else if let (Some(u), Some(s)) = (&cred.usuario, &cred.senha) {
            let b64 = base64::engine::general_purpose::STANDARD.encode(format!("{u}:{s}"));
            req = req.header("Authorization", format!("Basic {b64}"));
        }
    }

    let resp = req
        .body(envelope.to_owned())
        .send()
        .await
        .map_err(|e| MunError::Transporte(format!("{e}")))?;
    let status = resp.status().as_u16();
    let body = resp
        .text()
        .await
        .map_err(|e| MunError::Transporte(format!("falha ao ler resposta: {e}")))?;
    Ok((status, body))
}

/// POST SOAP direto (retrocompatível com a assinatura anterior).
#[cfg(feature = "client")]
pub async fn post_gerar_nfse(
    http: &reqwest::Client,
    endpoint: &str,
    soap_action: &str,
    envelope: &str,
) -> Result<(u16, String)> {
    let resp = http
        .post(endpoint)
        .header("Content-Type", "text/xml; charset=utf-8")
        .header("SOAPAction", soap_action)
        .body(envelope.to_string())
        .send()
        .await
        .map_err(|e| MunError::Transporte(format!("{e}")))?;
    let status = resp.status().as_u16();
    let body = resp
        .text()
        .await
        .map_err(|e| MunError::Transporte(format!("read body: {e}")))?;
    Ok((status, body))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Status;

    #[test]
    fn parse_retorno_autorizado_extrai_numero_e_link() {
        let body = "<GerarNfseResposta><Numero>123</Numero>\
            <CodigoVerificacao>AB12-CD34</CodigoVerificacao>\
            <Url>https://nfse.exemplo.gov.br/nota/123</Url></GerarNfseResposta>";
        let out = parse_retorno(200, body);
        assert_eq!(out.status, Status::Autorizado);
        assert_eq!(out.numero_nfse.as_deref(), Some("123"));
        assert_eq!(
            out.link.as_deref(),
            Some("https://nfse.exemplo.gov.br/nota/123")
        );
    }

    #[test]
    fn parse_retorno_sem_url_deixa_link_none() {
        let body = "<GerarNfseResposta><Numero>9</Numero></GerarNfseResposta>";
        assert_eq!(parse_retorno(200, body).link, None);
    }

    #[test]
    fn parse_retorno_ignora_url_nao_http() {
        let body = "<GerarNfseResposta><Numero>9</Numero><Url>n/a</Url></GerarNfseResposta>";
        assert_eq!(parse_retorno(200, body).link, None);
    }

    #[test]
    fn parse_retorno_rejeitado_traz_motivo() {
        let body = "<MensagemRetorno><Codigo>E101</Codigo>\
            <Mensagem>IM inválida</Mensagem></MensagemRetorno>";
        let out = parse_retorno(400, body);
        assert_eq!(out.status, Status::Rejeitado);
        assert_eq!(out.link, None);
        assert_eq!(out.motivo.as_deref(), Some("E101: IM inválida"));
    }
}
