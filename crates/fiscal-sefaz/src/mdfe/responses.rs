//! Parsers e tipos estruturados de resposta dos 6 serviços SVRS MDF-e 3.00.

use std::io::Read;

use base64::Engine as _;
use fiscal_core::FiscalError;
use fiscal_core::xml_utils::extract_xml_tag_value;
use flate2::read::GzDecoder;
use quick_xml::Reader;
use quick_xml::events::Event;
use serde::{Deserialize, Serialize};

/// Limite máximo (16 MiB) de expansão por `<docZip>` para proteção contra zip-bomb.
const MAX_DOCZIP_BYTES: u64 = 16 * 1024 * 1024;

/// Dados de protocolo extraídos de `<protMDFe><infProt>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MdfeProtocolInfo {
    /// `tpAmb` — ambiente (`1` ou `2`).
    pub tp_amb: String,
    /// `verAplic` — versão do aplicativo da SVRS.
    pub ver_aplic: String,
    /// `chMDFe` — chave de acesso de 44 dígitos.
    pub ch_mdfe: String,
    /// `dhRecbto` — data e hora do processamento.
    pub dh_recbto: String,
    /// `nProt` — número do protocolo de autorização (15 dígitos).
    pub protocol_number: Option<String>,
    /// `digVal` — digest SHA-1 do `<infMDFe>` autorizado.
    pub digest_value: Option<String>,
    /// `cStat` — código de status do protocolo.
    pub status_code: String,
    /// `xMotivo` — descrição literal do status.
    pub status_message: String,
}

/// Resposta estruturada do serviço `MDFeRecepcaoSinc` (`<retMDFe>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MdfeRecepcaoResponse {
    /// `cStat` do retorno principal (ou do protocolo quando presente).
    pub status_code: String,
    /// `xMotivo` do retorno principal.
    pub status_message: String,
    /// `tpAmb` retornado.
    pub tp_amb: String,
    /// `cUF` retornado.
    pub c_uf: String,
    /// `verAplic` retornado.
    pub ver_aplic: String,
    /// Protocolo parseado de `<protMDFe>`, quando autorizado/processado.
    pub protocol: Option<MdfeProtocolInfo>,
    /// Fragmento `<protMDFe>...</protMDFe>` bruto para montagem de `<mdfeProc>`.
    pub prot_mdfe_xml: Option<String>,
    /// XML `<MDFe>` assinado enviado na requisição (preenchido pelo `MdfeClient`).
    pub signed_mdfe_xml: Option<String>,
    /// XML completo retornado pela SVRS.
    pub raw_xml: String,
}

impl MdfeRecepcaoResponse {
    /// Monta o documento completo `<mdfeProc versao="3.00">` combinando o
    /// `<MDFe>` assinado com o `<protMDFe>` retornado pela SVRS.
    ///
    /// # Errors
    ///
    /// Retorna erro se o `<MDFe>` assinado não estiver disponível ou se o
    /// protocolo não indicar autorização válida.
    pub fn to_mdfe_proc_xml(&self) -> Result<String, FiscalError> {
        let signed = self.signed_mdfe_xml.as_deref().ok_or_else(|| {
            FiscalError::XmlParsing(
                "signed_mdfe_xml ausente na resposta; informe o XML assinado para montar mdfeProc"
                    .to_string(),
            )
        })?;
        let prot_src = self.prot_mdfe_xml.as_deref().unwrap_or(&self.raw_xml);
        fiscal_mdfe::attach_mdfe_protocol(signed, prot_src)
    }
}

/// Resposta estruturada do serviço `MDFeRecepcaoEvento` (`<retEventoMDFe>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MdfeEventoResponse {
    /// `cStat` do registro do evento (`135`, `136`, etc.).
    pub status_code: String,
    /// `xMotivo` do registro do evento.
    pub status_message: String,
    /// `tpAmb` retornado.
    pub tp_amb: String,
    /// `verAplic` retornado.
    pub ver_aplic: String,
    /// `cOrgao` retornado.
    pub c_orgao: String,
    /// `chMDFe` vinculado ao evento.
    pub ch_mdfe: Option<String>,
    /// `tpEvento` (6 dígitos).
    pub tp_evento: Option<String>,
    /// `xEvento` — descrição oficial do evento.
    pub x_evento: Option<String>,
    /// `nSeqEvento` — sequencial do evento.
    pub n_seq_evento: Option<String>,
    /// `dhRegEvento` — data e hora do registro.
    pub dh_reg_evento: Option<String>,
    /// `nProt` — número do protocolo de registro do evento.
    pub protocol_number: Option<String>,
    /// XML `<eventoMDFe>` assinado enviado na requisição.
    pub signed_event_xml: String,
    /// XML completo retornado pela SVRS.
    pub raw_response: String,
}

impl MdfeEventoResponse {
    /// Monta o documento `<procEventoMDFe versao="3.00">` combinando o
    /// `<eventoMDFe>` assinado com o `<retEventoMDFe>` retornado pela SVRS.
    ///
    /// # Errors
    ///
    /// Propaga erros de [`fiscal_mdfe::attach_mdfe_event_protocol`].
    pub fn to_proc_evento_xml(&self) -> Result<String, FiscalError> {
        fiscal_mdfe::attach_mdfe_event_protocol(&self.signed_event_xml, &self.raw_response)
    }
}

/// Resumo estruturado de um `<procEventoMDFe>` retornado em `MDFeConsulta`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MdfeProcEventoResumo {
    /// `tpEvento` (6 dígitos).
    pub tp_evento: Option<String>,
    /// `nSeqEvento`.
    pub n_seq_evento: Option<String>,
    /// `cStat` do retorno do evento.
    pub status_code: Option<String>,
    /// `xMotivo` do retorno do evento.
    pub status_message: Option<String>,
    /// `nProt` do registro do evento.
    pub protocol_number: Option<String>,
    /// `dhRegEvento`.
    pub dh_reg_evento: Option<String>,
    /// Fragmento `<procEventoMDFe>...</procEventoMDFe>` completo.
    pub raw_xml: String,
}

/// Resposta estruturada do serviço `MDFeConsulta` (`<retConsSitMDFe>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MdfeConsultaResponse {
    /// `cStat` da consulta (`100`, `101`, `132`, etc.).
    pub status_code: String,
    /// `xMotivo` da consulta.
    pub status_message: String,
    /// `tpAmb`.
    pub tp_amb: String,
    /// `verAplic`.
    pub ver_aplic: String,
    /// `cUF`.
    pub c_uf: String,
    /// Protocolo de autorização do MDF-e, quando retornado.
    pub protocol: Option<MdfeProtocolInfo>,
    /// Fragmento `<protMDFe>...</protMDFe>` bruto.
    pub prot_mdfe_xml: Option<String>,
    /// Lista de eventos vinculados (`<procEventoMDFe>`).
    pub eventos: Vec<MdfeProcEventoResumo>,
    /// XML completo retornado pela SVRS.
    pub raw_xml: String,
}

/// Resposta estruturada do serviço `MDFeStatusServico` (`<retConsStatServMDFe>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MdfeStatusResponse {
    /// `cStat` (`107` = Serviço em Operação).
    pub status_code: String,
    /// `xMotivo`.
    pub status_message: String,
    /// `tpAmb`.
    pub tp_amb: String,
    /// `verAplic`.
    pub ver_aplic: String,
    /// `cUF`.
    pub c_uf: String,
    /// `dhRecbto`.
    pub dh_recbto: Option<String>,
    /// `tMed` — tempo médio de resposta em segundos.
    pub t_med: Option<String>,
    /// `dhRetorno` — previsão de retorno, quando indisponível.
    pub dh_retorno: Option<String>,
    /// `xObs` — observação adicional.
    pub x_obs: Option<String>,
    /// XML completo retornado pela SVRS.
    pub raw_xml: String,
}

/// Um MDF-e não encerrado retornado por `MDFeConsNaoEnc`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MdfeNaoEncItem {
    /// `chMDFe` — chave de acesso de 44 dígitos.
    pub ch_mdfe: String,
    /// `nProt` — número do protocolo de autorização (15 dígitos).
    pub n_prot: String,
}

/// Resposta estruturada do serviço `MDFeConsNaoEnc` (`<retConsMDFeNaoEnc>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MdfeNaoEncResponse {
    /// `cStat` (`111` = Consulta cadastro com uma ocorrência, `112` = nenhuma ocorrência).
    pub status_code: String,
    /// `xMotivo`.
    pub status_message: String,
    /// `tpAmb`.
    pub tp_amb: String,
    /// `verAplic`.
    pub ver_aplic: String,
    /// `cUF`.
    pub c_uf: String,
    /// Lista de MDF-es ainda não encerrados.
    pub itens: Vec<MdfeNaoEncItem>,
    /// XML completo retornado pela SVRS.
    pub raw_xml: String,
}

/// Documento descompactado de um `<docZip>` em `MDFeDistribuicaoDFe`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MdfeDistDFeDoc {
    /// Atributo `NSU` (15 dígitos).
    pub nsu: String,
    /// Atributo `schema` (ex.: `procMDFe_v3.00.xsd`, `procEventoMDFe_v3.00.xsd`).
    pub schema: String,
    /// Conteúdo XML já decodificado de Base64 e descompactado de GZip.
    pub xml: String,
}

/// Resposta estruturada do serviço `MDFeDistribuicaoDFe` (`<retDistDFeInt>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MdfeDistDFeResponse {
    /// `cStat` (`137` nenhum documento, `138` documento(s) localizado(s)).
    pub status_code: String,
    /// `xMotivo`.
    pub status_message: String,
    /// `tpAmb`.
    pub tp_amb: String,
    /// `verAplic`.
    pub ver_aplic: String,
    /// `dhResp`.
    pub dh_resp: Option<String>,
    /// `ultNSU`.
    pub ult_nsu: Option<String>,
    /// `maxNSU`.
    pub max_nsu: Option<String>,
    /// Documentos descompactados de `<loteDistDFeInt><docZip>`.
    pub docs: Vec<MdfeDistDFeDoc>,
    /// XML completo retornado pela SVRS.
    pub raw_xml: String,
}

/// Faz o parsing de `<retMDFe>` retornado por `MDFeRecepcaoSinc`.
///
/// # Errors
///
/// Retorna [`FiscalError::XmlParsing`] se `<retMDFe>` ou `<cStat>` estiver ausente.
pub fn parse_mdfe_recepcao_response(
    xml: &str,
    signed_mdfe_xml: Option<String>,
) -> Result<MdfeRecepcaoResponse, FiscalError> {
    let body = extract_tag_block(xml, "retMDFe")
        .ok_or_else(|| FiscalError::XmlParsing("Tag <retMDFe> ausente na resposta SVRS".into()))?;
    let prot_xml = extract_tag_block(&body, "protMDFe");
    let protocol = prot_xml.as_deref().and_then(parse_prot_mdfe);

    // O <retMDFe> externo traz cStat/xMotivo antes de <protMDFe>.
    let outer = match prot_xml.as_deref() {
        Some(p) => body.replace(p, ""),
        None => body.clone(),
    };
    let status_code = extract_xml_tag_value(&outer, "cStat")
        .or_else(|| protocol.as_ref().map(|p| p.status_code.clone()))
        .ok_or_else(|| FiscalError::XmlParsing("Tag <cStat> ausente em <retMDFe>".into()))?;
    let status_message = extract_xml_tag_value(&outer, "xMotivo")
        .or_else(|| protocol.as_ref().map(|p| p.status_message.clone()))
        .unwrap_or_default();

    Ok(MdfeRecepcaoResponse {
        status_code,
        status_message,
        tp_amb: extract_xml_tag_value(&outer, "tpAmb").unwrap_or_default(),
        c_uf: extract_xml_tag_value(&outer, "cUF").unwrap_or_default(),
        ver_aplic: extract_xml_tag_value(&outer, "verAplic").unwrap_or_default(),
        protocol,
        prot_mdfe_xml: prot_xml,
        signed_mdfe_xml,
        raw_xml: xml.to_string(),
    })
}

/// Faz o parsing de `<retEventoMDFe>` retornado por `MDFeRecepcaoEvento`.
///
/// # Errors
///
/// Retorna [`FiscalError::XmlParsing`] se `<retEventoMDFe>` ou `<cStat>` estiver ausente.
pub fn parse_mdfe_evento_response(
    xml: &str,
    signed_event_xml: String,
) -> Result<MdfeEventoResponse, FiscalError> {
    let body = extract_tag_block(xml, "retEventoMDFe").ok_or_else(|| {
        FiscalError::XmlParsing("Tag <retEventoMDFe> ausente na resposta SVRS".into())
    })?;
    let inf = extract_tag_block(&body, "infEvento").unwrap_or_else(|| body.clone());
    let status_code = extract_xml_tag_value(&inf, "cStat")
        .ok_or_else(|| FiscalError::XmlParsing("Tag <cStat> ausente em <retEventoMDFe>".into()))?;

    Ok(MdfeEventoResponse {
        status_code,
        status_message: extract_xml_tag_value(&inf, "xMotivo").unwrap_or_default(),
        tp_amb: extract_xml_tag_value(&inf, "tpAmb").unwrap_or_default(),
        ver_aplic: extract_xml_tag_value(&inf, "verAplic").unwrap_or_default(),
        c_orgao: extract_xml_tag_value(&inf, "cOrgao").unwrap_or_default(),
        ch_mdfe: extract_xml_tag_value(&inf, "chMDFe"),
        tp_evento: extract_xml_tag_value(&inf, "tpEvento"),
        x_evento: extract_xml_tag_value(&inf, "xEvento"),
        n_seq_evento: extract_xml_tag_value(&inf, "nSeqEvento"),
        dh_reg_evento: extract_xml_tag_value(&inf, "dhRegEvento"),
        protocol_number: extract_xml_tag_value(&inf, "nProt"),
        signed_event_xml,
        raw_response: xml.to_string(),
    })
}

/// Faz o parsing de `<retConsSitMDFe>` retornado por `MDFeConsulta`.
///
/// # Errors
///
/// Retorna [`FiscalError::XmlParsing`] se `<retConsSitMDFe>` ou `<cStat>` estiver ausente.
pub fn parse_mdfe_consulta_response(xml: &str) -> Result<MdfeConsultaResponse, FiscalError> {
    let body = extract_tag_block(xml, "retConsSitMDFe").ok_or_else(|| {
        FiscalError::XmlParsing("Tag <retConsSitMDFe> ausente na resposta SVRS".into())
    })?;
    let prot_xml = extract_tag_block(&body, "protMDFe");
    let protocol = prot_xml.as_deref().and_then(parse_prot_mdfe);

    let proc_eventos = extract_all_tag_blocks(&body, "procEventoMDFe");
    let mut outer = body.clone();
    if let Some(p) = &prot_xml {
        outer = outer.replace(p, "");
    }
    for pe in &proc_eventos {
        outer = outer.replace(pe, "");
    }

    let status_code = extract_xml_tag_value(&outer, "cStat")
        .ok_or_else(|| FiscalError::XmlParsing("Tag <cStat> ausente em <retConsSitMDFe>".into()))?;

    let eventos = proc_eventos
        .into_iter()
        .map(|raw| {
            let ret = extract_tag_block(&raw, "retEventoMDFe").unwrap_or_else(|| raw.clone());
            MdfeProcEventoResumo {
                tp_evento: extract_xml_tag_value(&ret, "tpEvento")
                    .or_else(|| extract_xml_tag_value(&raw, "tpEvento")),
                n_seq_evento: extract_xml_tag_value(&ret, "nSeqEvento")
                    .or_else(|| extract_xml_tag_value(&raw, "nSeqEvento")),
                status_code: extract_xml_tag_value(&ret, "cStat"),
                status_message: extract_xml_tag_value(&ret, "xMotivo"),
                protocol_number: extract_xml_tag_value(&ret, "nProt"),
                dh_reg_evento: extract_xml_tag_value(&ret, "dhRegEvento"),
                raw_xml: raw,
            }
        })
        .collect();

    Ok(MdfeConsultaResponse {
        status_code,
        status_message: extract_xml_tag_value(&outer, "xMotivo").unwrap_or_default(),
        tp_amb: extract_xml_tag_value(&outer, "tpAmb").unwrap_or_default(),
        ver_aplic: extract_xml_tag_value(&outer, "verAplic").unwrap_or_default(),
        c_uf: extract_xml_tag_value(&outer, "cUF").unwrap_or_default(),
        protocol,
        prot_mdfe_xml: prot_xml,
        eventos,
        raw_xml: xml.to_string(),
    })
}

/// Faz o parsing de `<retConsStatServMDFe>` retornado por `MDFeStatusServico`.
///
/// # Errors
///
/// Retorna [`FiscalError::XmlParsing`] se `<retConsStatServMDFe>` ou `<cStat>` estiver ausente.
pub fn parse_mdfe_status_response(xml: &str) -> Result<MdfeStatusResponse, FiscalError> {
    let body = extract_tag_block(xml, "retConsStatServMDFe").ok_or_else(|| {
        FiscalError::XmlParsing("Tag <retConsStatServMDFe> ausente na resposta SVRS".into())
    })?;
    let status_code = extract_xml_tag_value(&body, "cStat").ok_or_else(|| {
        FiscalError::XmlParsing("Tag <cStat> ausente em <retConsStatServMDFe>".into())
    })?;

    Ok(MdfeStatusResponse {
        status_code,
        status_message: extract_xml_tag_value(&body, "xMotivo").unwrap_or_default(),
        tp_amb: extract_xml_tag_value(&body, "tpAmb").unwrap_or_default(),
        ver_aplic: extract_xml_tag_value(&body, "verAplic").unwrap_or_default(),
        c_uf: extract_xml_tag_value(&body, "cUF").unwrap_or_default(),
        dh_recbto: extract_xml_tag_value(&body, "dhRecbto"),
        t_med: extract_xml_tag_value(&body, "tMed"),
        dh_retorno: extract_xml_tag_value(&body, "dhRetorno"),
        x_obs: extract_xml_tag_value(&body, "xObs"),
        raw_xml: xml.to_string(),
    })
}

/// Faz o parsing de `<retConsMDFeNaoEnc>` retornado por `MDFeConsNaoEnc`.
///
/// # Errors
///
/// Retorna [`FiscalError::XmlParsing`] se `<retConsMDFeNaoEnc>` ou `<cStat>` estiver ausente.
pub fn parse_mdfe_cons_nao_enc_response(xml: &str) -> Result<MdfeNaoEncResponse, FiscalError> {
    let body = extract_tag_block(xml, "retConsMDFeNaoEnc").ok_or_else(|| {
        FiscalError::XmlParsing("Tag <retConsMDFeNaoEnc> ausente na resposta SVRS".into())
    })?;
    let status_code = extract_xml_tag_value(&body, "cStat").ok_or_else(|| {
        FiscalError::XmlParsing("Tag <cStat> ausente em <retConsMDFeNaoEnc>".into())
    })?;

    let itens = extract_all_tag_blocks(&body, "infMDFe")
        .into_iter()
        .filter_map(|block| {
            let ch_mdfe = extract_xml_tag_value(&block, "chMDFe")?;
            let n_prot = extract_xml_tag_value(&block, "nProt")?;
            Some(MdfeNaoEncItem { ch_mdfe, n_prot })
        })
        .collect();

    Ok(MdfeNaoEncResponse {
        status_code,
        status_message: extract_xml_tag_value(&body, "xMotivo").unwrap_or_default(),
        tp_amb: extract_xml_tag_value(&body, "tpAmb").unwrap_or_default(),
        ver_aplic: extract_xml_tag_value(&body, "verAplic").unwrap_or_default(),
        c_uf: extract_xml_tag_value(&body, "cUF").unwrap_or_default(),
        itens,
        raw_xml: xml.to_string(),
    })
}

/// Faz o parsing de `<retDistDFeInt>` retornado por `MDFeDistribuicaoDFe`,
/// decodificando Base64 e descompactando cada `<docZip>` com limite contra zip-bomb.
///
/// # Errors
///
/// Retorna [`FiscalError::XmlParsing`] se `<retDistDFeInt>` ou `<cStat>` estiver ausente,
/// se algum `<docZip>` contiver Base64/GZip inválido ou exceder o limite de segurança.
pub fn parse_mdfe_dist_dfe_response(xml: &str) -> Result<MdfeDistDFeResponse, FiscalError> {
    let body = extract_tag_block(xml, "retDistDFeInt").ok_or_else(|| {
        FiscalError::XmlParsing("Tag <retDistDFeInt> ausente na resposta SVRS".into())
    })?;
    let status_code = extract_xml_tag_value(&body, "cStat")
        .ok_or_else(|| FiscalError::XmlParsing("Tag <cStat> ausente em <retDistDFeInt>".into()))?;

    let docs = parse_doc_zips(&body)?;

    Ok(MdfeDistDFeResponse {
        status_code,
        status_message: extract_xml_tag_value(&body, "xMotivo").unwrap_or_default(),
        tp_amb: extract_xml_tag_value(&body, "tpAmb").unwrap_or_default(),
        ver_aplic: extract_xml_tag_value(&body, "verAplic").unwrap_or_default(),
        dh_resp: extract_xml_tag_value(&body, "dhResp"),
        ult_nsu: extract_xml_tag_value(&body, "ultNSU"),
        max_nsu: extract_xml_tag_value(&body, "maxNSU"),
        docs,
        raw_xml: xml.to_string(),
    })
}

fn parse_doc_zips(xml: &str) -> Result<Vec<MdfeDistDFeDoc>, FiscalError> {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut docs = Vec::new();
    let mut current: Option<(String, String, String)> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) if e.local_name().as_ref() == b"docZip" => {
                let mut nsu = String::new();
                let mut schema = String::new();
                for attr in e.attributes().flatten() {
                    let key = attr.key.local_name();
                    let val = String::from_utf8_lossy(&attr.value).into_owned();
                    match key.as_ref() {
                        b"NSU" => nsu = val,
                        b"schema" => schema = val,
                        _ => {}
                    }
                }
                current = Some((nsu, schema, String::new()));
            }
            Ok(Event::Text(t)) => {
                if let Some((_, _, ref mut buf)) = current {
                    let text = std::str::from_utf8(t.as_ref())
                        .map_err(|e| FiscalError::XmlParsing(format!("UTF-8 inválido: {e}")))?;
                    buf.push_str(text);
                }
            }
            Ok(Event::End(e)) if e.local_name().as_ref() == b"docZip" => {
                if let Some((nsu, schema, b64)) = current.take() {
                    let xml_doc = decode_and_gunzip(&b64)?;
                    docs.push(MdfeDistDFeDoc {
                        nsu,
                        schema,
                        xml: xml_doc,
                    });
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                return Err(FiscalError::XmlParsing(format!(
                    "Erro ao ler <docZip> no retorno DistDFe: {e}"
                )));
            }
            _ => {}
        }
    }

    Ok(docs)
}

fn decode_and_gunzip(b64: &str) -> Result<String, FiscalError> {
    let cleaned: String = b64.chars().filter(|c| !c.is_whitespace()).collect();
    let gz_bytes = base64::engine::general_purpose::STANDARD
        .decode(cleaned)
        .map_err(|e| FiscalError::XmlParsing(format!("Base64 inválido em <docZip>: {e}")))?;

    let decoder = GzDecoder::new(&gz_bytes[..]);
    let mut limited = decoder.take(MAX_DOCZIP_BYTES + 1);
    let mut out = Vec::new();
    limited
        .read_to_end(&mut out)
        .map_err(|e| FiscalError::XmlParsing(format!("GZip inválido em <docZip>: {e}")))?;

    if (out.len() as u64) > MAX_DOCZIP_BYTES {
        return Err(FiscalError::XmlParsing(format!(
            "Conteúdo de <docZip> excedeu o limite máximo de {MAX_DOCZIP_BYTES} bytes (proteção contra zip-bomb)"
        )));
    }

    String::from_utf8(out)
        .map_err(|e| FiscalError::XmlParsing(format!("XML descompactado não é UTF-8 válido: {e}")))
}

fn parse_prot_mdfe(prot_xml: &str) -> Option<MdfeProtocolInfo> {
    let inf = extract_tag_block(prot_xml, "infProt").unwrap_or_else(|| prot_xml.to_string());
    Some(MdfeProtocolInfo {
        tp_amb: extract_xml_tag_value(&inf, "tpAmb").unwrap_or_default(),
        ver_aplic: extract_xml_tag_value(&inf, "verAplic").unwrap_or_default(),
        ch_mdfe: extract_xml_tag_value(&inf, "chMDFe").unwrap_or_default(),
        dh_recbto: extract_xml_tag_value(&inf, "dhRecbto").unwrap_or_default(),
        protocol_number: extract_xml_tag_value(&inf, "nProt"),
        digest_value: extract_xml_tag_value(&inf, "digVal"),
        status_code: extract_xml_tag_value(&inf, "cStat")?,
        status_message: extract_xml_tag_value(&inf, "xMotivo").unwrap_or_default(),
    })
}

fn extract_tag_block(xml: &str, tag_name: &str) -> Option<String> {
    let open = format!("<{tag_name}");
    let close = format!("</{tag_name}>");
    let mut from = 0;
    while let Some(rel) = xml[from..].find(&open) {
        let start = from + rel;
        let after = start + open.len();
        if after < xml.len() {
            let next = xml.as_bytes()[after];
            if !matches!(next, b'>' | b' ' | b'\t' | b'\r' | b'\n' | b'/') {
                from = after;
                continue;
            }
        }
        let end_rel = xml[start..].find(&close)?;
        let end = start + end_rel + close.len();
        return Some(xml[start..end].to_string());
    }
    None
}

fn extract_all_tag_blocks(xml: &str, tag_name: &str) -> Vec<String> {
    let open = format!("<{tag_name}");
    let close = format!("</{tag_name}>");
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(rel) = xml[from..].find(&open) {
        let start = from + rel;
        let after = start + open.len();
        if after < xml.len() {
            let next = xml.as_bytes()[after];
            if !matches!(next, b'>' | b' ' | b'\t' | b'\r' | b'\n' | b'/') {
                from = after;
                continue;
            }
        }
        let Some(end_rel) = xml[start..].find(&close) else {
            break;
        };
        let end = start + end_rel + close.len();
        out.push(xml[start..end].to_string());
        from = end;
    }
    out
}
