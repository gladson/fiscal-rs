//! Parser estruturado `quick-xml` para respostas SOAP/XML ABRASF (1.00 a 2.04).
//!
//! Substitui busca textual frágil (`tag_val`), tolerando prefixos de namespace,
//! payloads escapados (`outputXML` / CDATA), múltiplas `<CompNfse>`, múltiplos
//! erros em `<ListaMensagemRetorno>` / `<ListaMensagemRetornoLote>` e alertas
//! em `<ListaMensagemAlertaRetorno>`.

use quick_xml::Reader;
use quick_xml::events::Event;

use crate::model::{
    ConsultaListaOutput, ConsultaLoteOutput, EmitOutput, LoteOutput, MensagemRetorno, SituacaoLote,
    SituacaoLoteOutput, Status,
};

/// Estrutura intermediária extraída de qualquer resposta ABRASF.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RespostaAbrasf {
    pub numero_lote: Option<String>,
    pub protocolo: Option<String>,
    pub data_recebimento: Option<String>,
    pub situacao: Option<u8>,
    pub proxima_pagina: Option<u32>,
    pub cancelamento_confirmado: bool,
    pub notas: Vec<NotaAbrasf>,
    pub mensagens: Vec<MensagemRetorno>,
    pub alertas: Vec<MensagemRetorno>,
}

/// Dados extraídos de uma `<CompNfse>` (ou `<InfNfse>`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NotaAbrasf {
    pub numero: Option<String>,
    pub codigo_verificacao: Option<String>,
    pub data_emissao: Option<String>,
    pub link: Option<String>,
}

/// Extrai o payload XML interno de um envelope SOAP (desescapando `outputXML` ou
/// `return` quando o servidor devolve o XML como texto escapado).
pub fn extrair_payload_soap(body: &str) -> String {
    let mut reader = Reader::from_str(body);
    reader.config_mut().trim_text(false);
    let mut buf = Vec::new();
    let mut em_wrapper = false;
    let mut acumulado = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                let name = local_name(e.name().as_ref());
                em_wrapper = matches!(
                    name.as_str(),
                    "outputXML" | "return" | "GerarNfseResult" | "RecepcionarLoteRpsResult"
                ) || name.ends_with("Result");
                if em_wrapper {
                    acumulado.clear();
                }
            }
            Ok(Event::Text(e)) if em_wrapper => {
                if let Ok(raw) = e.decode() {
                    acumulado.push_str(&raw);
                }
            }
            Ok(Event::GeneralRef(e)) if em_wrapper => {
                if let Ok(ent) = e.decode() {
                    acumulado.push_str(&resolver_referencia_xml(&ent));
                }
            }
            Ok(Event::CData(e)) if em_wrapper => {
                if let Ok(raw) = std::str::from_utf8(e.as_ref()) {
                    acumulado.push_str(raw);
                }
            }
            Ok(Event::End(_)) if em_wrapper => {
                let trimmed = acumulado.trim();
                if trimmed.starts_with('<') {
                    return trimmed.to_owned();
                }
                em_wrapper = false;
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    // Fallback: se o corpo inteiro contém entidades escapadas de uma resposta ABRASF
    if body.contains("&lt;") && !body.contains("<InfNfse") && !body.contains("<MensagemRetorno") {
        let unescaped = unescape_entities(body);
        if unescaped.contains("<InfNfse")
            || unescaped.contains("<MensagemRetorno")
            || unescaped.contains("<Protocolo")
            || unescaped.contains("<RetCancelamento")
        {
            return unescaped;
        }
    }

    body.to_owned()
}

/// Faz o parsing estruturado completo de uma resposta ABRASF.
pub fn parse_resposta_abrasf(body: &str) -> RespostaAbrasf {
    let xml = extrair_payload_soap(body);
    let mut reader = Reader::from_str(&xml);
    reader.config_mut().trim_text(false);

    let mut path: Vec<String> = Vec::new();
    let mut resp = RespostaAbrasf::default();
    let mut nota_atual: Option<NotaAbrasf> = None;
    let mut msg_atual: Option<MensagemRetorno> = None;
    let mut msg_eh_alerta = false;
    let mut texto_atual = String::new();
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) => {
                texto_atual.clear();
                let name = local_name(e.name().as_ref());
                match name.as_str() {
                    "CompNfse" => {
                        nota_atual = Some(NotaAbrasf::default());
                    }
                    "InfNfse" if nota_atual.is_none() => {
                        nota_atual = Some(NotaAbrasf::default());
                    }
                    // A EloTech nomeia o elemento `ConfirmacaoCancelamento`.
                    "Confirmacao" | "ConfirmacaoCancelamento"
                        if path
                            .iter()
                            .any(|p| p == "RetCancelamento" || p == "NfseCancelamento") =>
                    {
                        resp.cancelamento_confirmado = true;
                    }
                    "MensagemRetorno" => {
                        msg_eh_alerta = path.iter().any(|p| p == "ListaMensagemAlertaRetorno");
                        msg_atual = Some(MensagemRetorno::default());
                    }
                    _ => {}
                }
                path.push(name);
            }
            Ok(Event::Text(e)) => {
                if let Ok(decoded) = e.decode() {
                    texto_atual.push_str(&decoded);
                }
            }
            Ok(Event::GeneralRef(e)) => {
                if let Ok(ent) = e.decode() {
                    texto_atual.push_str(&resolver_referencia_xml(&ent));
                }
            }
            Ok(Event::CData(e)) => {
                if let Ok(raw) = std::str::from_utf8(e.as_ref()) {
                    texto_atual.push_str(raw);
                }
            }
            Ok(Event::End(ref e)) => {
                let val = texto_atual.trim();
                if !val.is_empty() {
                    let current = path.last().map(String::as_str).unwrap_or("");
                    let parent = path
                        .len()
                        .checked_sub(2)
                        .and_then(|i| path.get(i))
                        .map(String::as_str)
                        .unwrap_or("");

                    if let Some(msg) = msg_atual.as_mut() {
                        match current {
                            "Codigo" => msg.codigo = val.to_owned(),
                            "Mensagem" => msg.mensagem = val.to_owned(),
                            "Correcao" => msg.correcao = Some(val.to_owned()),
                            _ => {}
                        }
                    } else if let Some(nota) = nota_atual.as_mut() {
                        match (parent, current) {
                            ("InfNfse", "Numero") => nota.numero = Some(val.to_owned()),
                            ("InfNfse", "CodigoVerificacao") => {
                                nota.codigo_verificacao = Some(val.to_owned());
                            }
                            ("InfNfse", "DataEmissao") => nota.data_emissao = Some(val.to_owned()),
                            (_, "Url") if val.starts_with("http") => {
                                nota.link = Some(val.to_owned());
                            }
                            _ => {}
                        }
                    } else {
                        match current {
                            "NumeroLote" => resp.numero_lote = Some(val.to_owned()),
                            "Protocolo" => resp.protocolo = Some(val.to_owned()),
                            "DataRecebimento" => resp.data_recebimento = Some(val.to_owned()),
                            "Situacao" => resp.situacao = val.parse().ok(),
                            "ProximaPagina" => resp.proxima_pagina = val.parse().ok(),
                            "Numero" if resp.notas.is_empty() && parent == "GerarNfseResposta" => {
                                let n = NotaAbrasf {
                                    numero: Some(val.to_owned()),
                                    ..Default::default()
                                };
                                resp.notas.push(n);
                            }
                            "CodigoVerificacao" if parent == "GerarNfseResposta" => {
                                if let Some(n) = resp.notas.last_mut() {
                                    n.codigo_verificacao = Some(val.to_owned());
                                }
                            }
                            "DataEmissao" if parent == "GerarNfseResposta" => {
                                if let Some(n) = resp.notas.last_mut() {
                                    n.data_emissao = Some(val.to_owned());
                                }
                            }
                            "Url" if val.starts_with("http") && parent == "GerarNfseResposta" => {
                                if let Some(n) = resp.notas.last_mut() {
                                    n.link = Some(val.to_owned());
                                }
                            }
                            "faultstring" => {
                                resp.mensagens.push(MensagemRetorno {
                                    codigo: "SOAP_FAULT".into(),
                                    mensagem: val.to_owned(),
                                    correcao: None,
                                });
                            }
                            _ => {}
                        }
                    }
                }
                texto_atual.clear();

                let name = local_name(e.name().as_ref());
                match name.as_str() {
                    "CompNfse" => {
                        if let Some(n) = nota_atual.take()
                            && n.numero.is_some()
                        {
                            resp.notas.push(n);
                        }
                    }
                    "InfNfse" if !path.iter().any(|p| p == "CompNfse") => {
                        if let Some(n) = nota_atual.take()
                            && n.numero.is_some()
                        {
                            resp.notas.push(n);
                        }
                    }
                    "MensagemRetorno" => {
                        if let Some(m) = msg_atual.take()
                            && (!m.codigo.is_empty() || !m.mensagem.is_empty())
                        {
                            if msg_eh_alerta {
                                resp.alertas.push(m);
                            } else {
                                resp.mensagens.push(m);
                            }
                        }
                    }
                    _ => {}
                }
                path.pop();
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }

    resp
}

/// Concatena mensagens de retorno em uma string legível para `EmitOutput::motivo`.
pub fn formatar_mensagens(mensagens: &[MensagemRetorno]) -> Option<String> {
    if mensagens.is_empty() {
        return None;
    }
    let texto: Vec<String> = mensagens
        .iter()
        .map(|m| {
            let base = if m.codigo.is_empty() {
                m.mensagem.clone()
            } else {
                format!("{}: {}", m.codigo, m.mensagem)
            };
            match &m.correcao {
                Some(c) if !c.is_empty() => format!("{base} ({c})"),
                _ => base,
            }
        })
        .collect();
    Some(texto.join("; "))
}

fn nota_para_emit_output(nota: &NotaAbrasf, protocolo: Option<&str>, raw: &str) -> EmitOutput {
    EmitOutput {
        status: Status::Autorizado,
        numero_nfse: nota.numero.clone(),
        codigo_verificacao: nota.codigo_verificacao.clone(),
        protocolo: protocolo.map(str::to_owned),
        data_emissao: nota.data_emissao.clone(),
        xml: Some(raw.to_owned()),
        motivo: None,
        link: nota.link.clone(),
        raw: raw.to_owned(),
    }
}

/// Converte retorno de emissão/consulta unitária ABRASF em [`EmitOutput`].
pub fn parse_emit_output(http_status: u16, body: &str) -> EmitOutput {
    let parsed = parse_resposta_abrasf(body);
    let ok_http = (200..300).contains(&http_status);

    if ok_http && let Some(nota) = parsed.notas.first() {
        return nota_para_emit_output(nota, parsed.protocolo.as_deref(), body);
    }

    let motivo =
        formatar_mensagens(&parsed.mensagens).or_else(|| Some(body.chars().take(500).collect()));
    EmitOutput {
        status: Status::Rejeitado,
        numero_nfse: None,
        codigo_verificacao: None,
        protocolo: parsed.protocolo,
        data_emissao: None,
        xml: None,
        motivo,
        link: None,
        raw: body.to_owned(),
    }
}

/// Converte retorno de `CancelarNfse` em [`EmitOutput`].
pub fn parse_cancelamento_output(http_status: u16, body: &str, numero_nfse: &str) -> EmitOutput {
    let parsed = parse_resposta_abrasf(body);
    let ok = (200..300).contains(&http_status)
        && parsed.cancelamento_confirmado
        && parsed.mensagens.is_empty();

    if ok {
        return EmitOutput {
            status: Status::Cancelado,
            numero_nfse: Some(numero_nfse.to_owned()),
            codigo_verificacao: None,
            protocolo: None,
            data_emissao: None,
            xml: Some(body.to_owned()),
            motivo: None,
            link: None,
            raw: body.to_owned(),
        };
    }

    let motivo =
        formatar_mensagens(&parsed.mensagens).or_else(|| Some(body.chars().take(500).collect()));
    EmitOutput {
        status: Status::Rejeitado,
        numero_nfse: Some(numero_nfse.to_owned()),
        codigo_verificacao: None,
        protocolo: None,
        data_emissao: None,
        xml: None,
        motivo,
        link: None,
        raw: body.to_owned(),
    }
}

/// Converte retorno de `SubstituirNfse` em [`EmitOutput`] (prioriza a nota substituidora).
pub fn parse_substituicao_output(http_status: u16, body: &str) -> EmitOutput {
    let parsed = parse_resposta_abrasf(body);
    let ok = (200..300).contains(&http_status) && parsed.mensagens.is_empty();
    // Em SubstituirNfseResposta, a 1ª CompNfse é a substituída e a última é a substituidora.
    if ok && let Some(nota) = parsed.notas.last() {
        return nota_para_emit_output(nota, parsed.protocolo.as_deref(), body);
    }
    parse_emit_output(http_status, body)
}

/// Converte retorno de `EnviarLoteRps` / `EnviarLoteRpsSincrono` em [`LoteOutput`].
pub fn parse_lote_output(http_status: u16, body: &str, sincrono: bool) -> LoteOutput {
    let parsed = parse_resposta_abrasf(body);
    let ok_http = (200..300).contains(&http_status);
    let notas: Vec<EmitOutput> = parsed
        .notas
        .iter()
        .map(|n| nota_para_emit_output(n, parsed.protocolo.as_deref(), body))
        .collect();

    let status = if !ok_http || !parsed.mensagens.is_empty() {
        Status::Rejeitado
    } else if !notas.is_empty() {
        Status::Autorizado
    } else if !sincrono && parsed.protocolo.is_some() {
        Status::Processando
    } else {
        Status::Rejeitado
    };

    LoteOutput {
        status,
        numero_lote: parsed.numero_lote,
        protocolo: parsed.protocolo,
        data_recebimento: parsed.data_recebimento,
        notas,
        mensagens: parsed.mensagens,
        alertas: parsed.alertas,
        raw: body.to_owned(),
    }
}

/// Converte retorno de `ConsultarLoteRps` em [`ConsultaLoteOutput`].
pub fn parse_consulta_lote_output(body: &str) -> ConsultaLoteOutput {
    let parsed = parse_resposta_abrasf(body);
    let notas: Vec<EmitOutput> = parsed
        .notas
        .iter()
        .map(|n| nota_para_emit_output(n, parsed.protocolo.as_deref(), body))
        .collect();
    let situacao = match parsed.situacao {
        Some(c) => SituacaoLote::from_codigo(c),
        None if !notas.is_empty() => SituacaoLote::ProcessadoComSucesso,
        None if !parsed.mensagens.is_empty() => SituacaoLote::ProcessadoComErro,
        None => SituacaoLote::Desconhecida(0),
    };
    ConsultaLoteOutput {
        situacao,
        notas,
        mensagens: parsed.mensagens,
        alertas: parsed.alertas,
        raw: body.to_owned(),
    }
}

/// Converte retorno de `ConsultarSituacaoLoteRps` em [`SituacaoLoteOutput`].
pub fn parse_situacao_lote_output(body: &str) -> SituacaoLoteOutput {
    let parsed = parse_resposta_abrasf(body);
    let situacao = parsed
        .situacao
        .map(SituacaoLote::from_codigo)
        .unwrap_or(SituacaoLote::Desconhecida(0));
    SituacaoLoteOutput {
        situacao,
        mensagens: parsed.mensagens,
        raw: body.to_owned(),
    }
}

/// Converte retorno de consultas paginadas (faixa/período) em [`ConsultaListaOutput`].
pub fn parse_lista_output(body: &str) -> ConsultaListaOutput {
    let parsed = parse_resposta_abrasf(body);
    let notas: Vec<EmitOutput> = parsed
        .notas
        .iter()
        .map(|n| nota_para_emit_output(n, parsed.protocolo.as_deref(), body))
        .collect();
    ConsultaListaOutput {
        notas,
        proxima_pagina: parsed.proxima_pagina,
        mensagens: parsed.mensagens,
        raw: body.to_owned(),
    }
}

fn local_name(raw: &[u8]) -> String {
    let s = std::str::from_utf8(raw).unwrap_or_default();
    match s.rsplit_once(':') {
        Some((_, local)) => local.to_owned(),
        None => s.to_owned(),
    }
}

fn unescape_entities(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Resolve referências de entidade XML nomeadas (`amp`, `lt`, ...) e numéricas (`#225`, `#xE1`).
pub(crate) fn resolver_referencia_xml(ent: &str) -> String {
    match ent {
        "lt" => "<".to_owned(),
        "gt" => ">".to_owned(),
        "amp" => "&".to_owned(),
        "quot" => "\"".to_owned(),
        "apos" => "'".to_owned(),
        outra => {
            if let Some(hex) = outra
                .strip_prefix("#x")
                .or_else(|| outra.strip_prefix("#X"))
                && let Ok(code) = u32::from_str_radix(hex, 16)
                && let Some(ch) = char::from_u32(code)
            {
                return ch.to_string();
            }
            if let Some(dec) = outra.strip_prefix('#')
                && let Ok(code) = dec.parse::<u32>()
                && let Some(ch) = char::from_u32(code)
            {
                return ch.to_string();
            }
            format!("&{outra};")
        }
    }
}
