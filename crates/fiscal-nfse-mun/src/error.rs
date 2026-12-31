//! Erros do crate de NFS-e municipal.

use std::fmt;

use crate::model::MensagemRetorno;

/// Erros estruturados das operações de NFS-e municipal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MunError {
    /// Município não suportado (sem provedor registrado).
    MunicipioNaoSuportado(String),
    /// Operação ainda não implementada para o provedor.
    NaoImplementado(&'static str),
    /// Credenciais obrigatórias para o provedor não foram fornecidas.
    CredenciaisAusentes(&'static str),
    /// Dado de entrada inválido antes do envio.
    Validacao(String),
    /// Falha ao montar, serializar ou interpretar XML.
    Xml(String),
    /// Falha de assinatura digital ou leitura do certificado.
    Assinatura(String),
    /// Falha de transporte (rede/TLS/HTTP/SOAP/REST).
    Transporte(String),
    /// O envio saiu, mas a resposta não permite confirmar se a nota foi gravada.
    EnvioIncerto {
        /// Identificador do RPS, lote ou protocolo para consulta posterior.
        identificador: String,
        /// Motivo da incerteza.
        motivo: String,
    },
    /// Rejeição estruturada devolvida pelo webservice municipal.
    Rejeicao {
        /// Status HTTP recebido.
        http: u16,
        /// Lista de mensagens de erro devolvidas pelo provedor.
        mensagens: Vec<MensagemRetorno>,
        /// Corpo bruto da resposta.
        raw: String,
    },
}

impl fmt::Display for MunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MunError::MunicipioNaoSuportado(m) => write!(f, "município não suportado: {m}"),
            MunError::NaoImplementado(o) => write!(f, "não implementado: {o}"),
            MunError::CredenciaisAusentes(c) => write!(f, "credenciais ausentes: {c}"),
            MunError::Validacao(m) => write!(f, "validação: {m}"),
            MunError::Xml(m) => write!(f, "xml: {m}"),
            MunError::Assinatura(m) => write!(f, "assinatura: {m}"),
            MunError::Transporte(m) => write!(f, "transporte: {m}"),
            MunError::EnvioIncerto {
                identificador,
                motivo,
            } => write!(
                f,
                "envio incerto ({motivo}); consulte {identificador} antes de reenviar"
            ),
            MunError::Rejeicao {
                http, mensagens, ..
            } => {
                let resumo: Vec<String> = mensagens
                    .iter()
                    .map(|m| {
                        if m.codigo.is_empty() {
                            m.mensagem.clone()
                        } else {
                            format!("{}: {}", m.codigo, m.mensagem)
                        }
                    })
                    .collect();
                write!(f, "rejeitado (HTTP {http}): {}", resumo.join("; "))
            }
        }
    }
}

impl std::error::Error for MunError {}

/// Tipo de resultado padrão do crate `fiscal-nfse-mun`.
pub type Result<T> = std::result::Result<T, MunError>;
