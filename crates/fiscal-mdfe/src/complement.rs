//! Montagem dos envelopes de protocolação do MDF-e 3.00:
//! `<mdfeProc versao="3.00">` e `<procEventoMDFe versao="3.00">`.

use fiscal_core::FiscalError;
use fiscal_core::xml_utils::extract_xml_tag_value;

use crate::qrcode::extract_inf_mdfe_key;
use crate::{MDFE_NAMESPACE, MDFE_VERSION};

/// Códigos `cStat` aceitos em `<protMDFe>` para protocolação de autorização.
const VALID_MDFE_PROT_STATUSES: &[&str] = &["100", "150"];

/// Código do evento de cancelamento de MDF-e (`110111`).
const EVT_CANCELA_MDFE: &str = "110111";

/// Anexa o protocolo de autorização (`<protMDFe>`) ao `<MDFe>` assinado,
/// gerando o documento completo `<mdfeProc versao="3.00">`.
///
/// `response_xml` pode ser o retorno completo `<retMDFe>`, um retorno de
/// consulta `<retConsSitMDFe>`, um envelope SOAP ou o próprio `<protMDFe>`.
///
/// # Errors
///
/// Retorna [`FiscalError::XmlParsing`] se alguma entrada estiver vazia, se
/// `<MDFe>` ou `<protMDFe>` não for encontrado, ou se `chMDFe`/`digVal`
/// divergirem do documento assinado.
/// Retorna [`FiscalError::SefazRejection`] se o `cStat` do protocolo não for
/// de autorização (`100` ou `150`).
pub fn attach_mdfe_protocol(
    signed_mdfe_xml: &str,
    response_xml: &str,
) -> Result<String, FiscalError> {
    if signed_mdfe_xml.trim().is_empty() {
        return Err(FiscalError::XmlParsing(
            "XML assinado do MDF-e está vazio".to_string(),
        ));
    }
    if response_xml.trim().is_empty() {
        return Err(FiscalError::XmlParsing(
            "XML de resposta com protocolo do MDF-e está vazio".to_string(),
        ));
    }

    let mdfe = extract_tag_block(signed_mdfe_xml, "MDFe").ok_or_else(|| {
        FiscalError::XmlParsing("Elemento <MDFe> não encontrado no XML de entrada".to_string())
    })?;
    let prot = extract_tag_block(response_xml, "protMDFe").ok_or_else(|| {
        FiscalError::XmlParsing(
            "Elemento <protMDFe> não encontrado no XML de resposta da SEFAZ".to_string(),
        )
    })?;

    let c_stat = extract_xml_tag_value(&prot, "cStat").unwrap_or_default();
    if !VALID_MDFE_PROT_STATUSES.contains(&c_stat.as_str()) {
        let x_motivo = extract_xml_tag_value(&prot, "xMotivo").unwrap_or_default();
        return Err(FiscalError::SefazRejection {
            code: c_stat,
            message: x_motivo,
        });
    }

    // Confere integridade de chave de acesso e DigestValue quando presentes em ambos.
    if let (Some(key_mdfe), Some(key_prot)) = (
        extract_inf_mdfe_key(&mdfe),
        extract_xml_tag_value(&prot, "chMDFe"),
    ) && key_mdfe != key_prot
    {
        return Err(FiscalError::XmlParsing(format!(
            "Chave de acesso divergente entre <MDFe> ({key_mdfe}) e <protMDFe> ({key_prot})"
        )));
    }

    if let (Some(dig_mdfe), Some(dig_prot)) = (
        extract_xml_tag_value(&mdfe, "DigestValue"),
        extract_xml_tag_value(&prot, "digVal"),
    ) && dig_mdfe != dig_prot
    {
        return Err(FiscalError::XmlParsing(
            "DigestValue do <MDFe> assinado diverge do <digVal> retornado no <protMDFe>"
                .to_string(),
        ));
    }

    let versao =
        extract_attr(&mdfe, "infMDFe", "versao").unwrap_or_else(|| MDFE_VERSION.to_string());

    Ok(format!(
        "<mdfeProc xmlns=\"{MDFE_NAMESPACE}\" versao=\"{versao}\">{mdfe}{prot}</mdfeProc>"
    ))
}

/// Anexa o retorno de registro de evento (`<retEventoMDFe>`) ao `<eventoMDFe>`
/// assinado, gerando o documento `<procEventoMDFe versao="3.00">`.
///
/// Diferente da NF-e, os eventos do MDF-e são transmitidos individualmente sem
/// envelope `<envEvento>` nem `<idLote>`.
///
/// # Errors
///
/// Retorna [`FiscalError::XmlParsing`] se alguma entrada estiver vazia, se
/// `<eventoMDFe>` ou `<retEventoMDFe>` estiver ausente, ou se `chMDFe`
/// divergir entre o pedido e o retorno.
/// Retorna [`FiscalError::SefazRejection`] se o `cStat` do evento não indicar
/// homologação (`135`, `136`, ou `155` para cancelamento `110111`).
pub fn attach_mdfe_event_protocol(
    signed_event_xml: &str,
    response_xml: &str,
) -> Result<String, FiscalError> {
    if signed_event_xml.trim().is_empty() {
        return Err(FiscalError::XmlParsing(
            "XML assinado do evento MDF-e está vazio".to_string(),
        ));
    }
    if response_xml.trim().is_empty() {
        return Err(FiscalError::XmlParsing(
            "XML de resposta do evento MDF-e está vazio".to_string(),
        ));
    }

    let evento = extract_tag_block(signed_event_xml, "eventoMDFe").ok_or_else(|| {
        FiscalError::XmlParsing("Elemento <eventoMDFe> não encontrado no XML do evento".to_string())
    })?;
    let ret_evento = extract_tag_block(response_xml, "retEventoMDFe").ok_or_else(|| {
        FiscalError::XmlParsing(
            "Elemento <retEventoMDFe> não encontrado no XML de resposta da SEFAZ".to_string(),
        )
    })?;

    let c_stat = extract_xml_tag_value(&ret_evento, "cStat").unwrap_or_default();
    let tp_evento = extract_xml_tag_value(&ret_evento, "tpEvento")
        .or_else(|| extract_xml_tag_value(&evento, "tpEvento"))
        .unwrap_or_default();

    let status_valido = matches!(c_stat.as_str(), "135" | "136")
        || (tp_evento == EVT_CANCELA_MDFE && c_stat == "155");
    if !status_valido {
        let x_motivo = extract_xml_tag_value(&ret_evento, "xMotivo").unwrap_or_default();
        return Err(FiscalError::SefazRejection {
            code: c_stat,
            message: x_motivo,
        });
    }

    if let (Some(ch_req), Some(ch_ret)) = (
        extract_xml_tag_value(&evento, "chMDFe"),
        extract_xml_tag_value(&ret_evento, "chMDFe"),
    ) && ch_req != ch_ret
    {
        return Err(FiscalError::XmlParsing(format!(
            "Chave de acesso divergente entre <eventoMDFe> ({ch_req}) e <retEventoMDFe> ({ch_ret})"
        )));
    }

    let versao =
        extract_attr(&evento, "eventoMDFe", "versao").unwrap_or_else(|| MDFE_VERSION.to_string());

    Ok(format!(
        "<procEventoMDFe xmlns=\"{MDFE_NAMESPACE}\" versao=\"{versao}\">{evento}{ret_evento}</procEventoMDFe>"
    ))
}

/// Extrai o primeiro bloco `<tag ...>...</tag>` respeitando limites de nome de tag.
pub(crate) fn extract_tag_block(xml: &str, tag_name: &str) -> Option<String> {
    let open = format!("<{tag_name}");
    let close = format!("</{tag_name}>");

    let mut search_from = 0;
    while let Some(rel) = xml[search_from..].find(&open) {
        let start = search_from + rel;
        let after = start + open.len();
        if after < xml.len() {
            let next = xml.as_bytes()[after];
            if !matches!(next, b'>' | b' ' | b'\t' | b'\r' | b'\n' | b'/') {
                search_from = after;
                continue;
            }
        }
        let end_rel = xml[start..].find(&close)?;
        let end = start + end_rel + close.len();
        return Some(xml[start..end].to_string());
    }
    None
}

fn extract_attr(xml: &str, tag_name: &str, attr_name: &str) -> Option<String> {
    let open = format!("<{tag_name}");
    let start = xml.find(&open)?;
    let tag_end = xml[start..].find('>')? + start;
    let header = &xml[start..tag_end];
    let pat = format!("{attr_name}=\"");
    let attr_start = header.find(&pat)? + pat.len();
    let attr_end = header[attr_start..].find('"')? + attr_start;
    Some(header[attr_start..attr_end].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "43260612345678000190580010000001231000000015";

    #[test]
    fn monta_mdfe_proc_com_sucesso() {
        let signed = format!(
            "<MDFe xmlns=\"{MDFE_NAMESPACE}\"><infMDFe versao=\"3.00\" Id=\"MDFe{KEY}\"><ide/></infMDFe><Signature><SignedInfo><Reference><DigestValue>DIGEST123</DigestValue></Reference></SignedInfo></Signature></MDFe>"
        );
        let ret = format!(
            "<retMDFe versao=\"3.00\" xmlns=\"{MDFE_NAMESPACE}\"><cStat>100</cStat><protMDFe versao=\"3.00\"><infProt><tpAmb>2</tpAmb><verAplic>SVRS</verAplic><chMDFe>{KEY}</chMDFe><dhRecbto>2026-06-04T09:30:00-03:00</dhRecbto><nProt>943260000000001</nProt><digVal>DIGEST123</digVal><cStat>100</cStat><xMotivo>Autorizado o uso do MDF-e</xMotivo></infProt></protMDFe></retMDFe>"
        );
        let proc = attach_mdfe_protocol(&signed, &ret).unwrap();
        assert!(proc.starts_with(
            "<mdfeProc xmlns=\"http://www.portalfiscal.inf.br/mdfe\" versao=\"3.00\"><MDFe "
        ));
        assert!(proc.ends_with("</protMDFe></mdfeProc>"));
    }

    #[test]
    fn rejeita_mdfe_proc_com_cstat_rejeitado_ou_digest_divergente() {
        let signed = format!(
            "<MDFe xmlns=\"{MDFE_NAMESPACE}\"><infMDFe versao=\"3.00\" Id=\"MDFe{KEY}\"/><Signature><DigestValue>AAA</DigestValue></Signature></MDFe>"
        );
        let ret_rej = format!(
            "<protMDFe versao=\"3.00\"><infProt><chMDFe>{KEY}</chMDFe><digVal>AAA</digVal><cStat>215</cStat><xMotivo>Falha no schema</xMotivo></infProt></protMDFe>"
        );
        assert!(matches!(
            attach_mdfe_protocol(&signed, &ret_rej),
            Err(FiscalError::SefazRejection { code, .. }) if code == "215"
        ));

        let ret_dig = format!(
            "<protMDFe versao=\"3.00\"><infProt><chMDFe>{KEY}</chMDFe><digVal>BBB</digVal><cStat>100</cStat><xMotivo>Autorizado</xMotivo></infProt></protMDFe>"
        );
        assert!(matches!(
            attach_mdfe_protocol(&signed, &ret_dig),
            Err(FiscalError::XmlParsing(_))
        ));
    }

    #[test]
    fn monta_proc_evento_mdfe_com_sucesso_e_valida_cstat() {
        let evento = format!(
            "<eventoMDFe xmlns=\"{MDFE_NAMESPACE}\" versao=\"3.00\"><infEvento Id=\"ID110112{KEY}01\"><chMDFe>{KEY}</chMDFe><tpEvento>110112</tpEvento></infEvento><Signature/></eventoMDFe>"
        );
        let ret = format!(
            "<retEventoMDFe xmlns=\"{MDFE_NAMESPACE}\" versao=\"3.00\"><infEvento><cStat>135</cStat><xMotivo>Evento registrado e vinculado a MDF-e</xMotivo><chMDFe>{KEY}</chMDFe><tpEvento>110112</tpEvento></infEvento></retEventoMDFe>"
        );
        let proc = attach_mdfe_event_protocol(&evento, &ret).unwrap();
        assert!(proc.starts_with("<procEventoMDFe xmlns=\"http://www.portalfiscal.inf.br/mdfe\" versao=\"3.00\"><eventoMDFe "));
        assert!(proc.ends_with("</retEventoMDFe></procEventoMDFe>"));

        let ret_err = format!(
            "<retEventoMDFe versao=\"3.00\"><infEvento><cStat>573</cStat><xMotivo>Duplicidade</xMotivo><chMDFe>{KEY}</chMDFe><tpEvento>110112</tpEvento></infEvento></retEventoMDFe>"
        );
        assert!(matches!(
            attach_mdfe_event_protocol(&evento, &ret_err),
            Err(FiscalError::SefazRejection { code, .. }) if code == "573"
        ));
    }
}
