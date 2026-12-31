//! Geração e inserção do QR Code do MDF-e 3.00 (`<infMDFeSupl><qrCodMDFe>`).
//!
//! Conforme NT 2019.001 e o schema `mdfeTiposBasico_v3.00.xsd`:
//! - URL oficial: `https://dfe-portal.svrs.rs.gov.br/mdfe/qrCode?chMDFe={chave}&tpAmb={tpAmb}`
//! - Em contingência (`tpEmis = "2"`): anexa `&sign={base64(RSA-SHA1(chave))}`
//! - O elemento `<infMDFeSupl>` deve ser inserido entre `</infMDFe>` e `<Signature>`
//!   (ou antes de `</MDFe>` quando o documento ainda não foi assinado).

use fiscal_core::FiscalError;
use fiscal_core::xml_utils::{TagContent, extract_xml_tag_value, tag};

/// URL base oficial do portal SVRS para consulta do QR Code do MDF-e 3.00.
pub const MDFE_QRCODE_URL: &str = "https://dfe-portal.svrs.rs.gov.br/mdfe/qrCode";

/// Monta a URL do QR Code do MDF-e 3.00.
///
/// Em emissão normal (`tp_emis != "2"`), `private_key_pem` não é utilizado.
/// Em emissão em contingência (`tp_emis == "2"`), a chave privada PEM é
/// obrigatória para assinar a chave de acesso com RSA-SHA1 em Base64 (`&sign=...`).
///
/// # Errors
///
/// Retorna [`FiscalError::XmlGeneration`] se `ch_mdfe` não tiver 44 dígitos,
/// `tp_amb` não for `"1"` ou `"2"`, ou se `tp_emis == "2"` sem chave privada.
/// Propaga erros de assinatura de [`fiscal_crypto::certificate::rsa_sha1_base64`].
pub fn build_mdfe_qr_code_url(
    ch_mdfe: &str,
    tp_amb: &str,
    tp_emis: &str,
    private_key_pem: Option<&str>,
) -> Result<String, FiscalError> {
    if ch_mdfe.len() != 44 || !ch_mdfe.bytes().all(|b| b.is_ascii_digit()) {
        return Err(FiscalError::XmlGeneration(format!(
            "Chave do MDF-e para QR Code deve ter 44 dígitos numéricos, recebido \"{ch_mdfe}\""
        )));
    }
    if tp_amb != "1" && tp_amb != "2" {
        return Err(FiscalError::XmlGeneration(format!(
            "Ambiente tpAmb inválido para QR Code do MDF-e: esperado \"1\" ou \"2\", recebido \"{tp_amb}\""
        )));
    }

    let mut url = format!("{MDFE_QRCODE_URL}?chMDFe={ch_mdfe}&tpAmb={tp_amb}");

    if tp_emis == "2" {
        let pem = private_key_pem.ok_or_else(|| {
            FiscalError::XmlGeneration(
                "Chave privada PEM obrigatória para gerar &sign no QR Code de MDF-e em contingência (tpEmis=2)"
                    .to_string(),
            )
        })?;
        let sig = fiscal_crypto::certificate::rsa_sha1_base64(ch_mdfe.as_bytes(), pem)?;
        url.push_str("&sign=");
        url.push_str(&sig);
    }

    Ok(url)
}

/// Gera e injeta `<infMDFeSupl><qrCodMDFe>...</qrCodMDFe></infMDFeSupl>` no XML
/// do MDF-e, posicionado exatamente entre `</infMDFe>` e `<Signature>` (ou
/// antes de `</MDFe>` se ainda não assinado).
///
/// A operação é idempotente: caso `<infMDFeSupl>` já exista no XML, o bloco
/// anterior é substituído pelo novo.
///
/// # Errors
///
/// Retorna [`FiscalError::XmlParsing`] se `Id="MDFe..."`, `<tpAmb>` ou
/// `</infMDFe>` estiverem ausentes, ou erros de [`build_mdfe_qr_code_url`].
pub fn put_mdfe_qr_code(xml: &str, private_key_pem: Option<&str>) -> Result<String, FiscalError> {
    let ch_mdfe = extract_inf_mdfe_key(xml).ok_or_else(|| {
        FiscalError::XmlParsing(
            "Atributo Id=\"MDFe...\" não encontrado em <infMDFe> para geração do QR Code"
                .to_string(),
        )
    })?;
    let tp_amb = extract_xml_tag_value(xml, "tpAmb").ok_or_else(|| {
        FiscalError::XmlParsing("Tag <tpAmb> ausente no XML do MDF-e".to_string())
    })?;
    let tp_emis = extract_xml_tag_value(xml, "tpEmis").unwrap_or_else(|| "1".to_string());

    let url = build_mdfe_qr_code_url(&ch_mdfe, &tp_amb, &tp_emis, private_key_pem)?;

    let supl = tag(
        "infMDFeSupl",
        &[],
        TagContent::Children(vec![tag("qrCodMDFe", &[], TagContent::Text(&url))]),
    );

    // Remove eventual <infMDFeSupl> preexistente para manter idempotência.
    let cleaned = strip_tag_block(xml, "infMDFeSupl");

    // Insere imediatamente após </infMDFe> (que fica sempre antes de <Signature> ou </MDFe>).
    let marker = "</infMDFe>";
    let pos = cleaned.find(marker).ok_or_else(|| {
        FiscalError::XmlParsing("Tag de fechamento </infMDFe> ausente no XML do MDF-e".to_string())
    })?;
    let insert_at = pos + marker.len();

    let mut out = String::with_capacity(cleaned.len() + supl.len());
    out.push_str(&cleaned[..insert_at]);
    out.push_str(&supl);
    out.push_str(&cleaned[insert_at..]);
    Ok(out)
}

/// Extrai os 44 dígitos da chave de acesso a partir de `Id="MDFe{44}"`.
pub(crate) fn extract_inf_mdfe_key(xml: &str) -> Option<String> {
    let start = xml.find("<infMDFe")?;
    let tag_end = xml[start..].find('>')? + start;
    let header = &xml[start..tag_end];
    let id_marker = "Id=\"";
    let id_start = header.find(id_marker)? + id_marker.len();
    let id_end = header[id_start..].find('"')? + id_start;
    let raw = &header[id_start..id_end];
    Some(raw.strip_prefix("MDFe").unwrap_or(raw).to_string())
}

fn strip_tag_block(xml: &str, tag_name: &str) -> String {
    let open = format!("<{tag_name}");
    let close = format!("</{tag_name}>");
    if let Some(start) = xml.find(&open)
        && let Some(rel_end) = xml[start..].find(&close)
    {
        let end = start + rel_end + close.len();
        let mut out = String::with_capacity(xml.len() - (end - start));
        out.push_str(&xml[..start]);
        out.push_str(&xml[end..]);
        return out;
    }
    xml.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_KEY: &str = "43260612345678000190580010000001231000000015";

    #[test]
    fn gera_url_qrcode_emissao_normal() {
        let url = build_mdfe_qr_code_url(SAMPLE_KEY, "2", "1", None).unwrap();
        assert_eq!(
            url,
            format!("https://dfe-portal.svrs.rs.gov.br/mdfe/qrCode?chMDFe={SAMPLE_KEY}&tpAmb=2")
        );
    }

    #[test]
    fn rejeita_contingencia_sem_chave_privada() {
        let err = build_mdfe_qr_code_url(SAMPLE_KEY, "1", "2", None).unwrap_err();
        assert!(err.to_string().contains("contingência"));
    }

    #[test]
    fn rejeita_chave_invalida() {
        assert!(build_mdfe_qr_code_url("123", "2", "1", None).is_err());
        assert!(build_mdfe_qr_code_url(SAMPLE_KEY, "3", "1", None).is_err());
    }

    #[test]
    fn insere_inf_mdfe_supl_entre_inf_mdfe_e_signature_com_idempotencia() {
        let xml = format!(
            "<MDFe xmlns=\"http://www.portalfiscal.inf.br/mdfe\"><infMDFe versao=\"3.00\" Id=\"MDFe{SAMPLE_KEY}\"><ide><tpAmb>2</tpAmb><tpEmis>1</tpEmis></ide></infMDFe><Signature/></MDFe>"
        );
        let com_qr = put_mdfe_qr_code(&xml, None).unwrap();
        let pos_inf = com_qr.find("</infMDFe>").unwrap();
        let pos_supl = com_qr.find("<infMDFeSupl>").unwrap();
        let pos_sig = com_qr.find("<Signature").unwrap();
        assert!(pos_inf < pos_supl && pos_supl < pos_sig);
        assert!(com_qr.contains("&amp;tpAmb=2</qrCodMDFe>"));

        // Segunda chamada substitui sem duplicar.
        let idempotente = put_mdfe_qr_code(&com_qr, None).unwrap();
        assert_eq!(idempotente.matches("<infMDFeSupl>").count(), 1);
        assert_eq!(idempotente, com_qr);
    }
}
