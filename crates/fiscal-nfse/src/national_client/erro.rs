use serde_json::Value;
use thiserror::Error;

/// Erros do cliente das APIs nacionais.
#[derive(Debug, Clone, PartialEq, Error)]
#[non_exhaustive]
pub enum Erro {
    /// Um dado não atende ao formato esperado. Nada foi enviado.
    #[error("{campo} inválido: {motivo}")]
    Entrada {
        /// Nome do campo ou do parâmetro.
        campo: &'static str,
        /// O que está errado, sem repetir o valor recebido.
        motivo: String,
    },

    /// O certificado, a CA adicional ou o cliente HTTPS não pôde ser preparado.
    #[error("não foi possível preparar a conexão segura: {0}")]
    Certificado(String),

    /// Não houve conexão, e nada foi enviado. Pode tentar de novo.
    #[error("sem conexão com o Sistema Nacional: {0}")]
    SemConexao(String),

    /// O documento pode ter chegado, mas a resposta não permite saber. **Não
    /// reenvie** antes de consultar pelo identificador.
    #[error("envio sem resposta conclusiva ({motivo}); consulte {identificador} antes de reenviar")]
    EnvioIncerto {
        /// `Id` da DPS ou do pedido de registro do evento, para a consulta.
        identificador: String,
        /// O que aconteceu.
        motivo: String,
    },

    /// O Sistema Nacional recusou o documento ou a consulta.
    #[error("recusado pelo Sistema Nacional (HTTP {http}): {}", juntar(mensagens))]
    Rejeicao {
        /// Status HTTP da resposta.
        http: u16,
        /// Motivos informados.
        mensagens: Vec<Mensagem>,
        /// Resposta completa.
        resposta: Value,
    },

    /// A consulta foi enviada, mas não teve resposta. Pode ser repetida.
    #[error("consulta sem resposta: {0}")]
    SemResposta(String),

    /// A resposta da consulta passou do limite de bytes configurado.
    #[error("a resposta excede o limite de {0} bytes")]
    LimiteResposta(usize),

    /// A resposta da consulta não segue o contrato configurado.
    #[error("resposta ilegível: {0}")]
    RespostaIlegivel(String),

    /// Resposta HTTP sem o corpo esperado.
    #[error("resposta HTTP {} inesperada", .0.status)]
    Http(super::Resposta),
}

/// Erro ou aviso informado pelo Sistema Nacional.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mensagem {
    /// Código, como `E0714`. Vazio quando não foi informado.
    pub codigo: String,
    /// Texto da mensagem.
    pub descricao: String,
    /// Detalhe do caso, quando há.
    pub complemento: Option<String>,
}

pub(super) fn juntar(mensagens: &[Mensagem]) -> String {
    let textos: Vec<_> = mensagens
        .iter()
        .map(|m| {
            let texto = format!("{} {}", m.codigo, m.descricao);
            match &m.complemento {
                Some(c) => format!("{} ({c})", texto.trim()),
                None => texto.trim().to_owned(),
            }
        })
        .collect();
    textos.join("; ")
}

impl Erro {
    pub(super) fn entrada(campo: &'static str, motivo: impl Into<String>) -> Self {
        Self::Entrada {
            campo,
            motivo: motivo.into(),
        }
    }
}

/// Resultado das operações do cliente.
pub type Result<T> = std::result::Result<T, Erro>;
