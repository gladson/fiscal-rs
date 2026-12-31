//! Builders XML de requisição e envelopes SOAP 1.2 para os serviços SVRS MDF-e 3.00.

use std::io::Write;

use base64::Engine as _;
use fiscal_core::FiscalError;
use fiscal_core::state_codes::get_state_code;
use fiscal_core::types::SefazEnvironment;
use fiscal_core::xml_utils::{TagContent, tag};
use fiscal_mdfe::{MDFE_NAMESPACE, MDFE_VERSION};
use flate2::Compression;
use flate2::write::GzEncoder;
use serde::{Deserialize, Serialize};

use super::MdfeService;

const SOAP_NS: &str = "http://www.w3.org/2003/05/soap-envelope";
const MDFE_WSDL_BASE: &str = "http://www.portalfiscal.inf.br/mdfe/wsdl";

/// Tipo de consulta para o serviço `MDFeDistribuicaoDFe` (`1.00`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum MdfeDistDFeQuery {
    /// Consulta sequencial a partir do último NSU recebido (`<distNSU><ultNSU>`).
    UltNsu(String),
    /// Consulta pontual de um NSU específico (`<consNSU><NSU>`).
    SpecificNsu(String),
    /// Consulta direta por chave de acesso de 44 dígitos (`<consChMDFe><chMDFe>`).
    AccessKey(String),
}

/// Monta `<consSitMDFe versao="3.00">` para o serviço `MDFeConsulta`.
///
/// # Errors
///
/// Retorna [`FiscalError::XmlGeneration`] se `ch_mdfe` não possuir 44 dígitos.
pub fn build_mdfe_consulta_request(
    ch_mdfe: &str,
    environment: SefazEnvironment,
) -> Result<String, FiscalError> {
    if ch_mdfe.len() != 44 || !ch_mdfe.bytes().all(|b| b.is_ascii_digit()) {
        return Err(FiscalError::XmlGeneration(format!(
            "Chave chMDFe para consulta deve ter 44 dígitos, recebido \"{ch_mdfe}\""
        )));
    }
    Ok(tag(
        "consSitMDFe",
        &[("xmlns", MDFE_NAMESPACE), ("versao", MDFE_VERSION)],
        TagContent::Children(vec![
            tag("tpAmb", &[], TagContent::Text(environment.as_str())),
            tag("xServ", &[], TagContent::Text("CONSULTAR")),
            tag("chMDFe", &[], TagContent::Text(ch_mdfe)),
        ]),
    ))
}

/// Monta `<consStatServMDFe versao="3.00">` para o serviço `MDFeStatusServico`.
pub fn build_mdfe_status_request(environment: SefazEnvironment) -> String {
    tag(
        "consStatServMDFe",
        &[("xmlns", MDFE_NAMESPACE), ("versao", MDFE_VERSION)],
        TagContent::Children(vec![
            tag("tpAmb", &[], TagContent::Text(environment.as_str())),
            tag("xServ", &[], TagContent::Text("STATUS")),
        ]),
    )
}

/// Monta `<consMDFeNaoEnc versao="3.00">` para o serviço `MDFeConsNaoEnc`.
///
/// Aceita CNPJ (14 dígitos) ou CPF (11 dígitos), escolhendo automaticamente a tag.
///
/// # Errors
///
/// Retorna [`FiscalError::XmlGeneration`] se `tax_id` não possuir 11 ou 14 dígitos.
pub fn build_mdfe_cons_nao_enc_request(
    tax_id: &str,
    environment: SefazEnvironment,
) -> Result<String, FiscalError> {
    let (doc_tag, digits) = normalize_tax_id(tax_id)?;
    Ok(tag(
        "consMDFeNaoEnc",
        &[("xmlns", MDFE_NAMESPACE), ("versao", MDFE_VERSION)],
        TagContent::Children(vec![
            tag("tpAmb", &[], TagContent::Text(environment.as_str())),
            tag("xServ", &[], TagContent::Text("CONSULTAR NÃO ENCERRADOS")),
            tag(doc_tag, &[], TagContent::Text(&digits)),
        ]),
    ))
}

/// Monta `<distDFeInt versao="1.00">` para o serviço `MDFeDistribuicaoDFe`.
///
/// Aceita CNPJ (14 dígitos) ou CPF (11 dígitos) e consulta explícita via
/// [`MdfeDistDFeQuery`] (`UltNsu`, `SpecificNsu` ou `AccessKey`).
///
/// # Errors
///
/// Retorna [`FiscalError::XmlGeneration`] se `tax_id` ou o parâmetro da consulta
/// estiver fora do formato esperado.
pub fn build_mdfe_dist_dfe_request(
    tax_id: &str,
    query: &MdfeDistDFeQuery,
    environment: SefazEnvironment,
) -> Result<String, FiscalError> {
    let (doc_tag, digits) = normalize_tax_id(tax_id)?;
    let query_xml = match query {
        MdfeDistDFeQuery::UltNsu(nsu) => {
            let padded = format_nsu(nsu)?;
            tag(
                "distNSU",
                &[],
                TagContent::Children(vec![tag("ultNSU", &[], TagContent::Text(&padded))]),
            )
        }
        MdfeDistDFeQuery::SpecificNsu(nsu) => {
            let padded = format_nsu(nsu)?;
            tag(
                "consNSU",
                &[],
                TagContent::Children(vec![tag("NSU", &[], TagContent::Text(&padded))]),
            )
        }
        MdfeDistDFeQuery::AccessKey(ch_mdfe) => {
            if ch_mdfe.len() != 44 || !ch_mdfe.bytes().all(|b| b.is_ascii_digit()) {
                return Err(FiscalError::XmlGeneration(format!(
                    "Chave chMDFe para DistDFe deve ter 44 dígitos, recebido \"{ch_mdfe}\""
                )));
            }
            tag(
                "consChMDFe",
                &[],
                TagContent::Children(vec![tag("chMDFe", &[], TagContent::Text(ch_mdfe))]),
            )
        }
    };

    Ok(tag(
        "distDFeInt",
        &[("xmlns", MDFE_NAMESPACE), ("versao", "1.00")],
        TagContent::Children(vec![
            tag("tpAmb", &[], TagContent::Text(environment.as_str())),
            tag(doc_tag, &[], TagContent::Text(&digits)),
            query_xml,
        ]),
    ))
}

/// Monta o envelope SOAP 1.2 do `MDFeRecepcaoSinc`: compacta `<MDFe>` assinado
/// com GZip e codifica em Base64 dentro de `<mdfeDadosMsg>`.
///
/// # Errors
///
/// Retorna [`FiscalError::XmlParsing`] se a compactação GZip falhar.
pub fn build_mdfe_soap_recepcao_sinc_envelope(
    signed_mdfe_xml: &str,
) -> Result<String, FiscalError> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
    encoder
        .write_all(signed_mdfe_xml.as_bytes())
        .map_err(|e| FiscalError::XmlParsing(format!("Falha ao compactar MDF-e em GZip: {e}")))?;
    let compressed = encoder
        .finish()
        .map_err(|e| FiscalError::XmlParsing(format!("Falha ao finalizar GZip do MDF-e: {e}")))?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(compressed);

    let ns = format!("{MDFE_WSDL_BASE}/MDFeRecepcaoSinc");
    Ok(format!(
        "<soap:Envelope xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" \
         xmlns:xsd=\"http://www.w3.org/2001/XMLSchema\" xmlns:soap=\"{SOAP_NS}\">\
         <soap:Body><mdfeDadosMsg xmlns=\"{ns}\">{b64}</mdfeDadosMsg></soap:Body></soap:Envelope>"
    ))
}

/// Monta o envelope SOAP 1.2 padrão dos serviços MDF-e (com `<mdfeCabecMsg>` no
/// `<soap:Header>` quando requerido pelo WSDL e `<mdfeDadosMsg>` no corpo).
///
/// # Errors
///
/// Retorna [`FiscalError::InvalidStateCode`] se `uf` não for válida.
pub fn build_mdfe_soap_envelope(
    service: MdfeService,
    uf: &str,
    request_xml: &str,
) -> Result<String, FiscalError> {
    let meta = service.meta();
    let ns = format!("{MDFE_WSDL_BASE}/{}", meta.service);
    let mut s = String::with_capacity(request_xml.len() + 512);
    s.push_str(
        "<soap:Envelope xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" \
         xmlns:xsd=\"http://www.w3.org/2001/XMLSchema\" xmlns:soap=\"",
    );
    s.push_str(SOAP_NS);
    s.push_str("\">");

    if meta.include_header {
        let cuf = get_state_code(uf)?;
        s.push_str("<soap:Header><mdfeCabecMsg xmlns=\"");
        s.push_str(&ns);
        s.push_str("\"><cUF>");
        s.push_str(cuf);
        s.push_str("</cUF><versaoDados>");
        s.push_str(meta.version);
        s.push_str("</versaoDados></mdfeCabecMsg></soap:Header>");
    }

    s.push_str("<soap:Body><mdfeDadosMsg xmlns=\"");
    s.push_str(&ns);
    s.push_str("\">");
    s.push_str(request_xml);
    s.push_str("</mdfeDadosMsg></soap:Body></soap:Envelope>");
    Ok(s)
}

/// Monta o valor de `action` no cabeçalho HTTP `Content-Type` para SOAP 1.2.
pub(crate) fn build_soap_action(service: MdfeService) -> String {
    let meta = service.meta();
    format!("{MDFE_WSDL_BASE}/{}/{}", meta.service, meta.action)
}

fn normalize_tax_id(tax_id: &str) -> Result<(&'static str, String), FiscalError> {
    let digits: String = tax_id.chars().filter(|c| c.is_ascii_digit()).collect();
    match digits.len() {
        14 => Ok(("CNPJ", digits)),
        11 => Ok(("CPF", digits)),
        _ => Err(FiscalError::XmlGeneration(format!(
            "Documento deve conter 11 (CPF) ou 14 (CNPJ) dígitos, recebido \"{tax_id}\""
        ))),
    }
}

fn format_nsu(nsu: &str) -> Result<String, FiscalError> {
    let trimmed = nsu.trim();
    if trimmed.is_empty() || trimmed.len() > 15 || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return Err(FiscalError::XmlGeneration(format!(
            "NSU inválido (esperado 1 a 15 dígitos numéricos), recebido \"{nsu}\""
        )));
    }
    Ok(format!("{trimmed:0>15}"))
}
