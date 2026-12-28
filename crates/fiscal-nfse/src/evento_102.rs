//! Pedido de registro de evento da NFS-e Nacional, leiaute 1.02.
//!
//! Cobre os eventos que o contribuinte assina, segundo o Anexo II v1.02:
//!
//! | Evento | Código | Quem pede |
//! |---|---|---|
//! | Cancelamento | 101101 | Emitente |
//! | Solicitação de análise fiscal para cancelamento | 101103 | Emitente |
//! | Confirmação da NFS-e | 202201, 203202, 204203 | Prestador, tomador, intermediário |
//! | Rejeição da NFS-e | 202205, 203206, 204207 | Prestador, tomador, intermediário |
//!
//! O **cancelamento por substituição** (105102) não é pedido pelo contribuinte: o
//! sistema o registra ao receber a DPS da nota substituta, gerada por
//! [`build_dps_substituta_xml`](crate::nfse_102::build_dps_substituta_xml). Os
//! outros eventos são do município.

use fiscal_core::FiscalDateTime;
use fiscal_core::xml_utils::{TagContent, tag};
use serde::{Deserialize, Serialize};

use crate::nfse_102::{
    BuildError, Documento, NAMESPACE, VERSION, format_xsd_datetime, text, valid_xsd_datetime,
    validate_doc,
};

/// Pedido de registro de evento.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PedidoEvento {
    /// Ambiente: 1 produção, 2 homologação.
    pub tp_amb: String,
    /// Versão do aplicativo emissor, com até 20 caracteres.
    pub ver_aplic: String,
    /// Data e hora do evento.
    pub dh_evento: FiscalDateTime,
    /// CNPJ ou CPF de quem pede o evento. É parte da nota, e não o procurador.
    pub autor: Documento,
    /// Chave da NFS-e que recebe o evento.
    pub ch_nfse: String,
    /// Parte específica do evento.
    pub detalhe: DetalheEvento,
}

/// Parte específica do evento.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DetalheEvento {
    /// Cancelamento da NFS-e (101101).
    Cancelamento {
        /// 1 erro na emissão, 2 serviço não prestado, 9 outros.
        c_motivo: String,
        /// Descrição do motivo, de 15 a 255 caracteres.
        x_motivo: String,
    },
    /// Pedido para o município analisar um cancelamento (101103), quando o
    /// cancelamento direto não é mais permitido.
    SolicitacaoAnaliseFiscal {
        /// 1 erro na emissão, 2 serviço não prestado, 9 outros.
        c_motivo: String,
        /// Descrição do motivo, de 15 a 255 caracteres.
        x_motivo: String,
    },
    /// Confirmação da NFS-e (202201, 203202 ou 204203).
    Confirmacao {
        /// Quem confirma.
        papel: Papel,
    },
    /// Rejeição da NFS-e (202205, 203206 ou 204207).
    Rejeicao {
        /// Quem rejeita.
        papel: Papel,
        /// 1 duplicidade, 2 já emitida pelo tomador, 3 fato gerador não ocorreu,
        /// 4 erro de responsabilidade tributária, 5 erro de valor ou de data, 9
        /// outros.
        c_motivo: String,
        /// Descrição do motivo, de 15 a 255 caracteres. Obrigatória no motivo 9.
        x_motivo: Option<String>,
    },
}

/// Papel na NFS-e de quem se manifesta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Papel {
    /// Prestador do serviço.
    Prestador,
    /// Tomador do serviço.
    Tomador,
    /// Intermediário do serviço.
    Intermediario,
}

impl DetalheEvento {
    /// Código do evento, com 6 dígitos.
    pub fn codigo(&self) -> &'static str {
        match self {
            Self::Cancelamento { .. } => "101101",
            Self::SolicitacaoAnaliseFiscal { .. } => "101103",
            Self::Confirmacao { papel } => match papel {
                Papel::Prestador => "202201",
                Papel::Tomador => "203202",
                Papel::Intermediario => "204203",
            },
            Self::Rejeicao { papel, .. } => match papel {
                Papel::Prestador => "202205",
                Papel::Tomador => "203206",
                Papel::Intermediario => "204207",
            },
        }
    }

    /// Texto fixo do evento (`xDesc`).
    fn descricao(&self) -> String {
        let manifestacao = |tipo: &str, papel: &Papel| {
            let papel = match papel {
                Papel::Prestador => "Prestador",
                Papel::Tomador => "Tomador",
                Papel::Intermediario => "Intermediário",
            };
            format!("Manifestação de NFS-e - {tipo} do {papel}")
        };
        match self {
            Self::Cancelamento { .. } => "Cancelamento de NFS-e".into(),
            Self::SolicitacaoAnaliseFiscal { .. } => {
                "Solicitação de Análise Fiscal para Cancelamento de NFS-e".into()
            }
            Self::Confirmacao { papel } => manifestacao("Confirmação", papel),
            Self::Rejeicao { papel, .. } => manifestacao("Rejeição", papel),
        }
    }

    fn motivo(&self) -> Result<Vec<String>, BuildError> {
        let (codigo, aceitos, descricao): (_, &[&str], _) = match self {
            Self::Cancelamento { c_motivo, x_motivo }
            | Self::SolicitacaoAnaliseFiscal { c_motivo, x_motivo } => {
                (c_motivo, &["1", "2", "9"], Some(x_motivo))
            }
            Self::Confirmacao { .. } => return Ok(vec![]),
            Self::Rejeicao {
                c_motivo, x_motivo, ..
            } => (c_motivo, &["1", "2", "3", "4", "5", "9"], x_motivo.as_ref()),
        };
        motivo(codigo, aceitos, "9", descricao.map(String::as_str))
    }
}

/// Gera o XML do pedido de registro de evento, sem assinatura.
///
/// Assine com `sign_nfse_evento_xml`, do crate `fiscalbr-crypto`.
pub fn build_evento_xml(pedido: &PedidoEvento) -> Result<String, BuildError> {
    if !["1", "2"].contains(&pedido.tp_amb.as_str()) {
        return Err(erro("tp_amb", "enum XSD", &pedido.tp_amb));
    }
    texto_valido("ver_aplic", &pedido.ver_aplic, 1, 20)?;
    let dh_evento = format_xsd_datetime(pedido.dh_evento);
    if !valid_xsd_datetime(&dh_evento) {
        return Err(erro("dh_evento", "TSDateTimeUTC", &dh_evento));
    }
    validate_doc("autor", &pedido.autor)?;
    let autor = match &pedido.autor {
        Documento::Cnpj(v) => text("CNPJAutor", v),
        Documento::Cpf(v) => text("CPFAutor", v),
        Documento::Nif(v) | Documento::NaoInformado(v) => {
            return Err(erro("autor", "CNPJ ou CPF", v));
        }
    };
    if !chave_valida(&pedido.ch_nfse) {
        return Err(erro("ch_nfse", "padrão TSChaveNFSe", &pedido.ch_nfse));
    }
    let codigo = pedido.detalhe.codigo();
    let mut detalhe = vec![text("xDesc", &pedido.detalhe.descricao())];
    detalhe.extend(pedido.detalhe.motivo()?);
    let inf = tag(
        "infPedReg",
        &[("Id", &format!("PRE{}{codigo}", pedido.ch_nfse))],
        TagContent::Children(vec![
            text("tpAmb", &pedido.tp_amb),
            text("verAplic", &pedido.ver_aplic),
            text("dhEvento", &dh_evento),
            autor,
            text("chNFSe", &pedido.ch_nfse),
            tag(&format!("e{codigo}"), &[], TagContent::Children(detalhe)),
        ]),
    );
    Ok(tag(
        "pedRegEvento",
        &[("xmlns", NAMESPACE), ("versao", VERSION)],
        TagContent::Children(vec![inf]),
    ))
}

/// Gera `cMotivo` e `xMotivo`. A descrição é obrigatória no motivo `outros`.
pub(crate) fn motivo(
    codigo: &str,
    aceitos: &[&str],
    outros: &str,
    descricao: Option<&str>,
) -> Result<Vec<String>, BuildError> {
    if !aceitos.contains(&codigo) {
        return Err(erro("c_motivo", "enum XSD", codigo));
    }
    let mut campos = vec![text("cMotivo", codigo)];
    if let Some(descricao) = descricao {
        texto_valido("x_motivo", descricao, 15, 255)?;
        campos.push(text("xMotivo", descricao));
    } else if codigo == outros {
        return Err(erro("x_motivo", "obrigatório neste motivo", ""));
    }
    Ok(campos)
}

/// Padrão `TSString`, com tamanho em caracteres.
fn texto_valido(
    campo: &'static str,
    valor: &str,
    min: usize,
    max: usize,
) -> Result<(), BuildError> {
    let tamanho = valor.chars().count();
    if !(min..=max).contains(&tamanho) {
        return Err(erro(campo, "tamanho fora do XSD", valor));
    }
    if valor.trim() != valor || !valor.chars().all(|c| (' '..='ÿ').contains(&c)) {
        return Err(erro(campo, "padrão TSString", valor));
    }
    Ok(())
}

/// Formato da chave de acesso (`TSChaveNFSe`). Não confere o dígito verificador.
pub(crate) fn chave_valida(chave: &str) -> bool {
    chave.len() == 50
        && chave.bytes().enumerate().all(|(i, b)| {
            // Inscrição do emitente e parte do código aleatório podem ter letra.
            let com_letra = matches!(i, 9..=22 | 45..=48);
            b.is_ascii_digit() || (com_letra && b.is_ascii_uppercase())
        })
}

fn erro(field: &'static str, rule: &'static str, value: &str) -> BuildError {
    BuildError {
        field,
        rule,
        value: value.into(),
    }
}
