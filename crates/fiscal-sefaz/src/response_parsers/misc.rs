//! Parsers for SEFAZ DistDFe (`retDistDFeInt`), Cadastro (`retConsCad`),
//! and NFC-e CSC administration (`retAdmCscNFCe`) responses.

use std::io::Read;

use base64::Engine as _;
use flate2::read::GzDecoder;
use quick_xml::Reader;
use quick_xml::events::Event;

use fiscal_core::FiscalError;
use fiscal_core::xml_utils::extract_xml_tag_value;

use super::helpers::{
    extract_all_raw_tags, extract_all_tag_values, extract_inner_content, strip_soap_envelope,
};
use super::types::{
    CadastroEndereco, CadastroEntry, CadastroResponse, CscResponse, CscToken, DistDFeDoc,
    DistDFeResponse,
};

/// Limite máximo de bytes descompactados por `<docZip>` (proteção contra zip-bomb).
const MAX_DOC_ZIP_UNCOMPRESSED_BYTES: usize = 16 * 1024 * 1024;

/// Decodifica um payload Base64+GZip de `<docZip>` com limite de tamanho descompactado.
fn decode_doc_zip(encoded: &str) -> Result<String, FiscalError> {
    let cleaned: String = encoded.chars().filter(|c| !c.is_whitespace()).collect();
    let compressed = base64::engine::general_purpose::STANDARD
        .decode(&cleaned)
        .map_err(|e| FiscalError::XmlParsing(format!("Base64 inválido em <docZip>: {e}")))?;

    let decoder = GzDecoder::new(compressed.as_slice());
    let mut limited = decoder.take((MAX_DOC_ZIP_UNCOMPRESSED_BYTES + 1) as u64);
    let mut out = Vec::new();
    limited.read_to_end(&mut out).map_err(|e| {
        FiscalError::XmlParsing(format!("Falha ao descompactar GZip de <docZip>: {e}"))
    })?;

    if out.len() > MAX_DOC_ZIP_UNCOMPRESSED_BYTES {
        return Err(FiscalError::XmlParsing(format!(
            "Conteúdo descompactado de <docZip> excede o limite de {MAX_DOC_ZIP_UNCOMPRESSED_BYTES} bytes"
        )));
    }

    String::from_utf8(out)
        .map_err(|e| FiscalError::XmlParsing(format!("XML UTF-8 inválido em <docZip>: {e}")))
}

/// Extrai e descompacta todos os elementos `<docZip NSU="..." schema="...">` do corpo XML.
fn parse_doc_zip_entries(xml: &str) -> Result<Vec<DistDFeDoc>, FiscalError> {
    let mut reader = Reader::from_str(xml);
    let mut docs = Vec::new();
    let mut current: Option<(String, String, String)> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(ref e)) => {
                let local = e.local_name();
                if local.as_ref() == b"docZip" {
                    let mut nsu = String::new();
                    let mut schema = String::new();
                    for attr in e.attributes().flatten() {
                        let key = attr.key.as_ref();
                        let val = std::str::from_utf8(attr.value.as_ref())
                            .unwrap_or_default()
                            .to_string();
                        if key == b"NSU" {
                            nsu = val;
                        } else if key == b"schema" {
                            schema = val;
                        }
                    }
                    current = Some((nsu, schema, String::new()));
                }
            }
            Ok(Event::Text(ref e)) => {
                if let Some((_, _, ref mut buf)) = current {
                    let text = e.decode().map_err(|err| {
                        FiscalError::XmlParsing(format!("Erro ao ler texto de <docZip>: {err}"))
                    })?;
                    buf.push_str(&text);
                }
            }
            Ok(Event::CData(ref e)) => {
                if let Some((_, _, ref mut buf)) = current {
                    let text = std::str::from_utf8(e.as_ref()).map_err(|err| {
                        FiscalError::XmlParsing(format!("CDATA UTF-8 inválido em <docZip>: {err}"))
                    })?;
                    buf.push_str(text);
                }
            }
            Ok(Event::End(ref e)) => {
                if e.local_name().as_ref() == b"docZip"
                    && let Some((nsu, schema, encoded)) = current.take()
                {
                    let xml_doc = decode_doc_zip(&encoded)?;
                    docs.push(DistDFeDoc {
                        nsu,
                        schema,
                        xml: xml_doc,
                    });
                }
            }
            Ok(Event::Eof) => break,
            Err(err) => {
                return Err(FiscalError::XmlParsing(format!(
                    "Erro ao parsear <docZip> na resposta DistDFe: {err}"
                )));
            }
            _ => {}
        }
    }

    Ok(docs)
}

/// Parse a SEFAZ DistDFe response (`retDistDFeInt`).
///
/// The response may be wrapped in a SOAP envelope. The parser strips SOAP
/// wrappers and namespace prefixes, extracts `cStat`, `xMotivo`, `ultNSU`
/// and `maxNSU`, and decodes/decompresses every `<docZip>` entry into
/// [`DistDFeResponse::docs`].
///
/// # Errors
///
/// Returns `FiscalError::XmlParsing` if the XML is malformed, does not
/// contain the expected `<cStat>` element, or contains an invalid `<docZip>`.
pub fn parse_dist_dfe_response(xml: &str) -> Result<DistDFeResponse, FiscalError> {
    let body = strip_soap_envelope(xml);

    let status_code = extract_xml_tag_value(&body, "cStat")
        .ok_or_else(|| FiscalError::XmlParsing("missing <cStat> in DistDFe response".into()))?;
    let status_message =
        extract_xml_tag_value(&body, "xMotivo").unwrap_or_else(|| "Unknown".into());
    let ult_nsu = extract_xml_tag_value(&body, "ultNSU");
    let max_nsu = extract_xml_tag_value(&body, "maxNSU");
    let docs = parse_doc_zip_entries(&body)?;

    Ok(DistDFeResponse {
        status_code,
        status_message,
        ult_nsu,
        max_nsu,
        docs,
        raw_xml: body,
    })
}

/// Parse a SEFAZ Cadastro response (`retConsCad`).
///
/// The response may be wrapped in a SOAP envelope. The parser strips SOAP
/// wrappers and namespace prefixes, extracts `cStat` and `xMotivo`, and
/// parses every `<infCad>` block into [`CadastroResponse::entries`].
///
/// # Errors
///
/// Returns `FiscalError::XmlParsing` if the XML is malformed or does not
/// contain the expected `<cStat>` element.
pub fn parse_cadastro_response(xml: &str) -> Result<CadastroResponse, FiscalError> {
    let body = strip_soap_envelope(xml);

    // Try to narrow into <infCons> first
    let scope = extract_inner_content(&body, "infCons").unwrap_or(&body);

    let status_code = extract_xml_tag_value(scope, "cStat")
        .ok_or_else(|| FiscalError::XmlParsing("missing <cStat> in Cadastro response".into()))?;
    let status_message =
        extract_xml_tag_value(scope, "xMotivo").unwrap_or_else(|| "Unknown".into());

    let entries = extract_all_raw_tags(scope, "infCad")
        .into_iter()
        .map(|raw_cad| {
            let cad = extract_inner_content(&raw_cad, "infCad").unwrap_or(&raw_cad);
            let ender = extract_inner_content(cad, "ender").map(|e| CadastroEndereco {
                x_lgr: extract_xml_tag_value(e, "xLgr"),
                nro: extract_xml_tag_value(e, "nro"),
                x_cpl: extract_xml_tag_value(e, "xCpl"),
                x_bairro: extract_xml_tag_value(e, "xBairro"),
                c_mun: extract_xml_tag_value(e, "cMun"),
                x_mun: extract_xml_tag_value(e, "xMun"),
                cep: extract_xml_tag_value(e, "CEP"),
            });
            CadastroEntry {
                ie: extract_xml_tag_value(cad, "IE"),
                cnpj: extract_xml_tag_value(cad, "CNPJ"),
                cpf: extract_xml_tag_value(cad, "CPF"),
                uf: extract_xml_tag_value(cad, "UF"),
                c_sit: extract_xml_tag_value(cad, "cSit"),
                ind_cred_nfe: extract_xml_tag_value(cad, "indCredNFe"),
                ind_cred_cte: extract_xml_tag_value(cad, "indCredCTe"),
                x_nome: extract_xml_tag_value(cad, "xNome"),
                x_fant: extract_xml_tag_value(cad, "xFant"),
                x_reg_apur: extract_xml_tag_value(cad, "xRegApur"),
                cnae: extract_xml_tag_value(cad, "CNAE"),
                d_ini_ativ: extract_xml_tag_value(cad, "dIniAtiv"),
                d_ult_sit: extract_xml_tag_value(cad, "dUltSit"),
                d_baixa: extract_xml_tag_value(cad, "dBaixa"),
                ie_unica: extract_xml_tag_value(cad, "IEUnica"),
                ie_atual: extract_xml_tag_value(cad, "IEAtual"),
                ender,
            }
        })
        .collect();

    Ok(CadastroResponse {
        status_code,
        status_message,
        entries,
        raw_xml: body,
    })
}

/// Parse a SEFAZ NFC-e CSC administration response (`retAdmCscNFCe`).
///
/// The response may be wrapped in a SOAP envelope. The parser strips SOAP
/// wrappers and namespace prefixes, then extracts `tpAmb`, `indOp`, `cStat`,
/// `xMotivo`, and any `idCsc`/`CSC` token pairs from `<retInfCsc>`.
///
/// # Errors
///
/// Returns `FiscalError::XmlParsing` if the XML is malformed or does not
/// contain the expected `<cStat>` element.
pub fn parse_csc_response(xml: &str) -> Result<CscResponse, FiscalError> {
    let body = strip_soap_envelope(xml);

    // Try to narrow into <retInfCsc> first
    let scope = extract_inner_content(&body, "retInfCsc").unwrap_or(&body);

    let c_stat = extract_xml_tag_value(scope, "cStat")
        .ok_or_else(|| FiscalError::XmlParsing("missing <cStat> in CSC response".into()))?;
    let x_motivo = extract_xml_tag_value(scope, "xMotivo").unwrap_or_default();
    let tp_amb = extract_xml_tag_value(scope, "tpAmb").unwrap_or_default();
    let ind_op = extract_xml_tag_value(scope, "indOp").unwrap_or_default();

    // Collect all <idCsc>/<CSC> pairs
    let ids = extract_all_tag_values(scope, "idCsc");
    let cscs = extract_all_tag_values(scope, "CSC");

    let tokens: Vec<CscToken> = ids
        .into_iter()
        .zip(cscs)
        .map(|(id_csc, csc)| CscToken { id_csc, csc })
        .collect();

    Ok(CscResponse {
        tp_amb,
        ind_op,
        c_stat,
        x_motivo,
        tokens,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── parse_dist_dfe_response ───────────────────────────────────────

    #[test]
    fn parses_dist_dfe_response() {
        let xml = concat!(
            "<retDistDFeInt><cStat>137</cStat>",
            "<xMotivo>Nenhum documento localizado</xMotivo>",
            "<ultNSU>000000000000000</ultNSU>",
            "<maxNSU>000000000012345</maxNSU>",
            "</retDistDFeInt>"
        );
        let resp = parse_dist_dfe_response(xml).unwrap();
        assert_eq!(resp.status_code, "137");
        assert_eq!(resp.status_message, "Nenhum documento localizado");
        assert_eq!(resp.ult_nsu.as_deref(), Some("000000000000000"));
        assert_eq!(resp.max_nsu.as_deref(), Some("000000000012345"));
    }

    #[test]
    fn dist_dfe_response_rejects_malformed_xml() {
        let err = parse_dist_dfe_response("<garbage>nothing</garbage>").unwrap_err();
        assert!(matches!(err, FiscalError::XmlParsing(_)));
    }

    #[test]
    fn parses_dist_dfe_doc_zip_base64_gzip() {
        use flate2::Compression;
        use flate2::write::GzEncoder;
        use std::io::Write;

        let gzip_b64 = |xml_inner: &str| {
            let mut enc = GzEncoder::new(Vec::new(), Compression::default());
            enc.write_all(xml_inner.as_bytes()).unwrap();
            let compressed = enc.finish().unwrap();
            base64::engine::general_purpose::STANDARD.encode(compressed)
        };

        let doc1 = "<resNFe><chNFe>35260112345678000195550010000000011000000010</chNFe></resNFe>";
        let doc2 = "<procEventoNFe versao=\"1.00\"><evento/></procEventoNFe>";
        let b64_1 = gzip_b64(doc1);
        let b64_2 = gzip_b64(doc2);

        let xml = format!(
            "<retDistDFeInt><cStat>138</cStat><xMotivo>Documento localizado</xMotivo>\
             <ultNSU>000000000000002</ultNSU><maxNSU>000000000000002</maxNSU>\
             <loteDistDFeInt>\
             <docZip NSU=\"000000000000001\" schema=\"resNFe_v1.01.xsd\">{b64_1}</docZip>\
             <docZip schema=\"procEventoNFe_v1.00.xsd\" NSU=\"000000000000002\">\n  {b64_2}\n</docZip>\
             </loteDistDFeInt></retDistDFeInt>"
        );

        let resp = parse_dist_dfe_response(&xml).unwrap();
        assert_eq!(resp.status_code, "138");
        assert_eq!(resp.docs.len(), 2);
        assert_eq!(resp.docs[0].nsu, "000000000000001");
        assert_eq!(resp.docs[0].schema, "resNFe_v1.01.xsd");
        assert_eq!(resp.docs[0].xml, doc1);
        assert_eq!(resp.docs[1].nsu, "000000000000002");
        assert_eq!(resp.docs[1].schema, "procEventoNFe_v1.00.xsd");
        assert_eq!(resp.docs[1].xml, doc2);
    }

    #[test]
    fn dist_dfe_rejects_invalid_doc_zip() {
        let xml = "<retDistDFeInt><cStat>138</cStat><xMotivo>OK</xMotivo>\
            <loteDistDFeInt><docZip NSU=\"000000000000001\" schema=\"resNFe_v1.01.xsd\">@@@invalido@@@</docZip></loteDistDFeInt>\
            </retDistDFeInt>";
        let err = parse_dist_dfe_response(xml).unwrap_err();
        assert!(matches!(err, FiscalError::XmlParsing(_)));
    }

    // ── parse_cadastro_response ───────────────────────────────────────

    #[test]
    fn parses_cadastro_response() {
        let xml = concat!(
            "<retConsCad><infCons>",
            "<cStat>111</cStat>",
            "<xMotivo>Consulta cadastro com uma ocorrencia</xMotivo>",
            "</infCons></retConsCad>"
        );
        let resp = parse_cadastro_response(xml).unwrap();
        assert_eq!(resp.status_code, "111");
        assert_eq!(resp.status_message, "Consulta cadastro com uma ocorrencia");
        assert!(resp.entries.is_empty());
    }

    #[test]
    fn parses_cadastro_response_with_multiple_inf_cad() {
        let xml = concat!(
            "<retConsCad><infCons>",
            "<cStat>112</cStat>",
            "<xMotivo>Consulta cadastro com mais de uma ocorrencia</xMotivo>",
            "<infCad>",
            "<IE>123456789012</IE>",
            "<CNPJ>12345678000195</CNPJ>",
            "<UF>SP</UF>",
            "<cSit>1</cSit>",
            "<indCredNFe>1</indCredNFe>",
            "<indCredCTe>0</indCredCTe>",
            "<xNome>Empresa Matriz LTDA</xNome>",
            "<xFant>Matriz</xFant>",
            "<xRegApur>NORMAL</xRegApur>",
            "<CNAE>4711302</CNAE>",
            "<dIniAtiv>2015-01-10</dIniAtiv>",
            "<dUltSit>2024-05-01</dUltSit>",
            "<IEUnica>123456789012</IEUnica>",
            "<ender>",
            "<xLgr>Av Paulista</xLgr>",
            "<nro>1000</nro>",
            "<xCpl>Sala 10</xCpl>",
            "<xBairro>Bela Vista</xBairro>",
            "<cMun>3550308</cMun>",
            "<xMun>Sao Paulo</xMun>",
            "<CEP>01310100</CEP>",
            "</ender>",
            "</infCad>",
            "<infCad>",
            "<IE>987654321000</IE>",
            "<CPF>12345678909</CPF>",
            "<UF>SP</UF>",
            "<cSit>0</cSit>",
            "<xNome>Produtor Rural</xNome>",
            "<dBaixa>2025-12-31</dBaixa>",
            "<IEAtual>987654321001</IEAtual>",
            "</infCad>",
            "</infCons></retConsCad>"
        );

        let resp = parse_cadastro_response(xml).unwrap();
        assert_eq!(resp.status_code, "112");
        assert_eq!(resp.entries.len(), 2);

        let first = &resp.entries[0];
        assert_eq!(first.ie.as_deref(), Some("123456789012"));
        assert_eq!(first.cnpj.as_deref(), Some("12345678000195"));
        assert_eq!(first.cpf, None);
        assert_eq!(first.uf.as_deref(), Some("SP"));
        assert_eq!(first.c_sit.as_deref(), Some("1"));
        assert_eq!(first.ind_cred_nfe.as_deref(), Some("1"));
        assert_eq!(first.ind_cred_cte.as_deref(), Some("0"));
        assert_eq!(first.x_nome.as_deref(), Some("Empresa Matriz LTDA"));
        assert_eq!(first.x_fant.as_deref(), Some("Matriz"));
        assert_eq!(first.x_reg_apur.as_deref(), Some("NORMAL"));
        assert_eq!(first.cnae.as_deref(), Some("4711302"));
        assert_eq!(first.d_ini_ativ.as_deref(), Some("2015-01-10"));
        assert_eq!(first.d_ult_sit.as_deref(), Some("2024-05-01"));
        assert_eq!(first.d_baixa, None);
        assert_eq!(first.ie_unica.as_deref(), Some("123456789012"));
        let ender = first.ender.as_ref().expect("ender presente");
        assert_eq!(ender.x_lgr.as_deref(), Some("Av Paulista"));
        assert_eq!(ender.nro.as_deref(), Some("1000"));
        assert_eq!(ender.x_cpl.as_deref(), Some("Sala 10"));
        assert_eq!(ender.x_bairro.as_deref(), Some("Bela Vista"));
        assert_eq!(ender.c_mun.as_deref(), Some("3550308"));
        assert_eq!(ender.x_mun.as_deref(), Some("Sao Paulo"));
        assert_eq!(ender.cep.as_deref(), Some("01310100"));

        let second = &resp.entries[1];
        assert_eq!(second.cpf.as_deref(), Some("12345678909"));
        assert_eq!(second.c_sit.as_deref(), Some("0"));
        assert_eq!(second.d_baixa.as_deref(), Some("2025-12-31"));
        assert_eq!(second.ie_atual.as_deref(), Some("987654321001"));
        assert_eq!(second.ender, None);
    }

    #[test]
    fn cadastro_response_rejects_malformed_xml() {
        let err = parse_cadastro_response("<garbage>nothing</garbage>").unwrap_err();
        assert!(matches!(err, FiscalError::XmlParsing(_)));
    }

    // ── parse_csc_response ──────────────────────────────────────────

    #[test]
    fn parses_csc_response_consulta_ind_op_1() {
        let xml = concat!(
            r#"<retAdmCscNFCe versao="1.00">"#,
            "<retInfCsc>",
            "<tpAmb>2</tpAmb>",
            "<indOp>1</indOp>",
            "<cStat>150</cStat>",
            "<xMotivo>Consulta CSC efetivada</xMotivo>",
            "<idCsc>000001</idCsc>",
            "<CSC>AAAA-BBBB-CCCC-DDDD-1111</CSC>",
            "<idCsc>000002</idCsc>",
            "<CSC>EEEE-FFFF-GGGG-HHHH-2222</CSC>",
            "</retInfCsc>",
            "</retAdmCscNFCe>"
        );
        let resp = parse_csc_response(xml).unwrap();
        assert_eq!(resp.tp_amb, "2");
        assert_eq!(resp.ind_op, "1");
        assert_eq!(resp.c_stat, "150");
        assert_eq!(resp.x_motivo, "Consulta CSC efetivada");
        assert_eq!(resp.tokens.len(), 2);
        assert_eq!(resp.tokens[0].id_csc, "000001");
        assert_eq!(resp.tokens[0].csc, "AAAA-BBBB-CCCC-DDDD-1111");
        assert_eq!(resp.tokens[1].id_csc, "000002");
        assert_eq!(resp.tokens[1].csc, "EEEE-FFFF-GGGG-HHHH-2222");
    }

    #[test]
    fn parses_csc_response_novo_ind_op_2() {
        let xml = concat!(
            r#"<retAdmCscNFCe versao="1.00">"#,
            "<retInfCsc>",
            "<tpAmb>1</tpAmb>",
            "<indOp>2</indOp>",
            "<cStat>151</cStat>",
            "<xMotivo>Novo CSC gerado com sucesso</xMotivo>",
            "<idCsc>000003</idCsc>",
            "<CSC>ZZZZ-YYYY-XXXX-WWWW-3333</CSC>",
            "</retInfCsc>",
            "</retAdmCscNFCe>"
        );
        let resp = parse_csc_response(xml).unwrap();
        assert_eq!(resp.tp_amb, "1");
        assert_eq!(resp.ind_op, "2");
        assert_eq!(resp.c_stat, "151");
        assert_eq!(resp.x_motivo, "Novo CSC gerado com sucesso");
        assert_eq!(resp.tokens.len(), 1);
        assert_eq!(resp.tokens[0].id_csc, "000003");
        assert_eq!(resp.tokens[0].csc, "ZZZZ-YYYY-XXXX-WWWW-3333");
    }

    #[test]
    fn parses_csc_response_revogar_ind_op_3() {
        let xml = concat!(
            r#"<retAdmCscNFCe versao="1.00">"#,
            "<retInfCsc>",
            "<tpAmb>2</tpAmb>",
            "<indOp>3</indOp>",
            "<cStat>152</cStat>",
            "<xMotivo>CSC revogado com sucesso</xMotivo>",
            "</retInfCsc>",
            "</retAdmCscNFCe>"
        );
        let resp = parse_csc_response(xml).unwrap();
        assert_eq!(resp.tp_amb, "2");
        assert_eq!(resp.ind_op, "3");
        assert_eq!(resp.c_stat, "152");
        assert_eq!(resp.x_motivo, "CSC revogado com sucesso");
        assert_eq!(resp.tokens.len(), 0);
    }

    #[test]
    fn parses_soap_wrapped_csc_response() {
        let xml = r#"<soap:Envelope xmlns:soap="http://www.w3.org/2003/05/soap-envelope">
            <soap:Body>
                <nfe:retAdmCscNFCe xmlns:nfe="http://www.portalfiscal.inf.br/nfe" versao="1.00">
                    <nfe:retInfCsc>
                        <nfe:tpAmb>2</nfe:tpAmb>
                        <nfe:indOp>1</nfe:indOp>
                        <nfe:cStat>150</nfe:cStat>
                        <nfe:xMotivo>Consulta CSC efetivada</nfe:xMotivo>
                        <nfe:idCsc>000001</nfe:idCsc>
                        <nfe:CSC>SOAP-TOKEN-1111</nfe:CSC>
                    </nfe:retInfCsc>
                </nfe:retAdmCscNFCe>
            </soap:Body>
        </soap:Envelope>"#;
        let resp = parse_csc_response(xml).unwrap();
        assert_eq!(resp.c_stat, "150");
        assert_eq!(resp.ind_op, "1");
        assert_eq!(resp.tokens.len(), 1);
        assert_eq!(resp.tokens[0].id_csc, "000001");
        assert_eq!(resp.tokens[0].csc, "SOAP-TOKEN-1111");
    }

    #[test]
    fn csc_response_rejects_malformed_xml() {
        let err = parse_csc_response("<garbage>nothing</garbage>").unwrap_err();
        assert!(matches!(err, FiscalError::XmlParsing(_)));
    }
}
