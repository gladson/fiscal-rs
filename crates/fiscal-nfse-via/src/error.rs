use thiserror::Error;

/// Erros da NFS-e Via.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum ViaError {
    /// Um campo não atende ao formato do leiaute.
    #[error("campo {campo} inválido: {motivo}")]
    EntradaInvalida {
        /// Nome do campo, como no leiaute.
        campo: &'static str,
        /// O que está errado, sem repetir o valor recebido.
        motivo: String,
    },

    /// O certificado, a CA adicional ou o cliente HTTPS não pôde ser preparado.
    #[error("não foi possível preparar a conexão segura: {0}")]
    Certificado(String),

    /// Não houve conexão, e nada foi enviado. Pode tentar de novo.
    #[error("sem conexão com o Ambiente Nacional: {0}")]
    SemConexao(String),

    /// O documento pode ter chegado, mas a resposta não permite saber. **Não
    /// reenvie** antes de consultar pelo identificador.
    #[error("envio sem resposta conclusiva ({motivo}); consulte {identificador} antes de reenviar")]
    EnvioIncerto {
        /// Chave da nota ou identificador do evento, para a consulta.
        identificador: String,
        /// O que aconteceu.
        motivo: String,
    },

    /// O Ambiente Nacional recusou o documento.
    #[error(
        "recusado pelo Ambiente Nacional (HTTP {http}): {}",
        juntar(notificacoes)
    )]
    Rejeicao {
        /// Status HTTP da resposta.
        http: u16,
        /// Motivos informados.
        notificacoes: Vec<Notificacao>,
    },

    /// A consulta foi enviada, mas não teve resposta. Pode ser repetida.
    #[error("consulta sem resposta: {0}")]
    SemResposta(String),

    /// A resposta da consulta não segue o contrato configurado.
    #[error("resposta ilegível: {0}")]
    RespostaIlegivel(&'static str),

    /// Resposta HTTP sem o corpo esperado.
    #[error("resposta HTTP {0} inesperada")]
    HttpInesperado(u16),
}

/// Mensagem do Ambiente Nacional (`notificacoes`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notificacao {
    /// Código do erro ou do aviso.
    pub codigo: String,
    /// Texto da mensagem.
    pub mensagem: String,
}

fn juntar(notificacoes: &[Notificacao]) -> String {
    if notificacoes.is_empty() {
        return "sem motivo informado".into();
    }
    let textos: Vec<_> = notificacoes
        .iter()
        .map(|n| format!("{} {}", n.codigo, n.mensagem))
        .collect();
    textos.join("; ")
}

impl ViaError {
    pub(crate) fn entrada(campo: &'static str, motivo: impl Into<String>) -> Self {
        Self::EntradaInvalida {
            campo,
            motivo: motivo.into(),
        }
    }
}

/// Resultado das operações deste crate.
pub type Result<T> = std::result::Result<T, ViaError>;
