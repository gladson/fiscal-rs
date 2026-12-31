//! Metadados de capacidades e métodos de autenticação suportados por cada provedor.

use serde::{Deserialize, Serialize};

/// Métodos de autenticação suportados por um provedor municipal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutenticacaoSuportada {
    /// Autenticação mútua TLS (certificado cliente ICP-Brasil A1).
    pub mtls: bool,
    /// Autenticação via usuário e senha (Basic ou no cabeçalho/payload).
    pub usuario_senha: bool,
    /// Autenticação via token ou chave de acesso.
    pub token: bool,
}

/// Conjunto de operações suportadas por um provedor municipal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderCapabilities {
    /// Emissão síncrona unitária (`GerarNfse` / `EnvioRPS`).
    pub emitir_unitario: bool,
    /// Emissão em lote síncrono (`EnviarLoteRpsSincrono` / `EnvioLoteRPS`).
    pub emitir_lote_sincrono: bool,
    /// Emissão em lote assíncrono (`EnviarLoteRps`).
    pub emitir_lote_assincrono: bool,
    /// Cancelamento de NFS-e (`CancelarNfse` / `CancelamentoNFe`).
    pub cancelar: bool,
    /// Substituição de NFS-e (`SubstituirNfse`).
    pub substituir: bool,
    /// Consulta direta por número da NFS-e.
    pub consultar_por_numero: bool,
    /// Consulta do resultado de um lote por protocolo (`ConsultarLoteRps`).
    pub consultar_lote: bool,
    /// Consulta da situação do processamento do lote (`ConsultarSituacaoLoteRps`).
    pub consultar_situacao_lote: bool,
    /// Consulta de NFS-e a partir do RPS (`ConsultarNfsePorRps`).
    pub consultar_por_rps: bool,
    /// Consulta de NFS-e por faixa de numeração (`ConsultarNfsePorFaixa`).
    pub consultar_por_faixa: bool,
    /// Consulta de NFS-e por período (serviços prestados ou tomados).
    pub consultar_por_periodo: bool,
    /// Geração determinística de link de visualização no portal da prefeitura.
    pub gerar_link: bool,
    /// Consulta de link via webservice municipal.
    pub consultar_link: bool,
    /// Métodos de autenticação suportados.
    pub autenticacao: AutenticacaoSuportada,
}

impl ProviderCapabilities {
    /// Capacidades padrão de um provedor ABRASF 2.x completo com mTLS.
    pub const fn abrasf_completo() -> Self {
        Self {
            emitir_unitario: true,
            emitir_lote_sincrono: true,
            emitir_lote_assincrono: true,
            cancelar: true,
            substituir: true,
            consultar_por_numero: false,
            consultar_lote: true,
            consultar_situacao_lote: true,
            consultar_por_rps: true,
            consultar_por_faixa: true,
            consultar_por_periodo: true,
            gerar_link: false,
            consultar_link: false,
            autenticacao: AutenticacaoSuportada {
                mtls: true,
                usuario_senha: false,
                token: false,
            },
        }
    }
}
