//! Tabela de Indicadores dos Locais de Operação (`cIndOp`, LC 214/2025, art. 11).
//!
//! Embarca os códigos oficiais documentados para os documentos fiscais eletrônicos
//! (incluindo os códigos aceitos na NF-e e na NFS-e nacional) e suporta substituição
//! pela tabela integral do portal SVRS CFF via
//! [`CatalogoTributario::de_cff_json`](super::CatalogoTributario::de_cff_json).

use fiscal_core::FiscalDate;

use super::{Documento, vigente};
use crate::erro::{Erro, Result};

/// Registro da tabela de Indicadores dos Locais de Operação (`cIndOp`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct IndicadorOperacao {
    /// Código de 6 dígitos (`cIndOp`).
    pub codigo: String,
    /// Descrição oficial da operação.
    pub nome: String,
    /// Dispositivo da LC 214/2025 (ex.: `"Art. 11, I"`).
    pub dispositivo_legal: String,
    /// Critério legal que define o local da operação.
    pub local: String,
    /// Local do fornecedor, quando aplicável.
    pub local_fornecedor: Option<String>,
    /// Característica do fornecedor, quando aplicável.
    pub caracteristica_fornecedor: Option<String>,
    /// Data de publicação no portal CFF, como `(ano, mês, dia)`.
    pub publicacao: Option<(i16, i8, i8)>,
    /// Primeiro dia de vigência, como `(ano, mês, dia)`.
    pub inicio: (i16, i8, i8),
    /// Último dia de vigência, incluído.
    pub fim: Option<(i16, i8, i8)>,
    /// Documentos fiscais que aceitam este indicador.
    pub documentos: Vec<Documento>,
}

/// Registro estático embarcado de um `cIndOp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct IndicadorOperacaoEstatico {
    pub codigo: &'static str,
    pub nome: &'static str,
    pub dispositivo_legal: &'static str,
    pub local: &'static str,
    pub local_fornecedor: Option<&'static str>,
    pub caracteristica_fornecedor: Option<&'static str>,
    pub inicio: (i16, i8, i8),
    pub fim: Option<(i16, i8, i8)>,
    pub documentos: &'static [Documento],
}

impl From<&IndicadorOperacaoEstatico> for IndicadorOperacao {
    fn from(e: &IndicadorOperacaoEstatico) -> Self {
        Self {
            codigo: e.codigo.to_owned(),
            nome: e.nome.to_owned(),
            dispositivo_legal: e.dispositivo_legal.to_owned(),
            local: e.local.to_owned(),
            local_fornecedor: e.local_fornecedor.map(str::to_owned),
            caracteristica_fornecedor: e.caracteristica_fornecedor.map(str::to_owned),
            publicacao: None,
            inicio: e.inicio,
            fim: e.fim,
            documentos: e.documentos.to_vec(),
        }
    }
}

impl IndicadorOperacao {
    /// Cria um indicador de operação com os campos básicos.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        codigo: impl Into<String>,
        nome: impl Into<String>,
        dispositivo_legal: impl Into<String>,
        local: impl Into<String>,
        inicio: (i16, i8, i8),
        documentos: Vec<Documento>,
    ) -> Self {
        Self {
            codigo: codigo.into(),
            nome: nome.into(),
            dispositivo_legal: dispositivo_legal.into(),
            local: local.into(),
            local_fornecedor: None,
            caracteristica_fornecedor: None,
            publicacao: None,
            inicio,
            fim: None,
            documentos,
        }
    }

    /// Informa se o indicador pode ser utilizado no documento fiscal.
    pub fn aceita(&self, documento: Documento) -> bool {
        self.documentos.contains(&documento)
    }

    /// Informa se o indicador está vigente na data.
    pub fn vigente(&self, data: FiscalDate) -> bool {
        vigente(Some(self.inicio), self.fim, data)
    }
}

/// Códigos oficiais embarcados de `cIndOp` (Anexo VII / LC 214/2025, art. 11).
///
/// Para a tabela integral do portal SVRS CFF, carregue o JSON do endpoint `indOper`
/// em [`CatalogoTributario::de_cff_json`](super::CatalogoTributario::de_cff_json).
pub(crate) const INDICADORES_EMBARCADOS: &[IndicadorOperacaoEstatico] = &[
    // Art. 11, I — Operações com bens móveis materiais
    IndicadorOperacaoEstatico {
        codigo: "010101",
        nome: "Fornecimento presencial de bem móvel material",
        dispositivo_legal: "Art. 11, I",
        local: "Local da entrega ou disponibilização do bem ao destinatário",
        local_fornecedor: Some("Estabelecimento do fornecedor"),
        caracteristica_fornecedor: Some("Contribuinte regular"),
        inicio: (2026, 1, 1),
        fim: None,
        documentos: &[Documento::Nfce],
    },
    IndicadorOperacaoEstatico {
        codigo: "010102",
        nome: "Fornecimento não presencial de bem móvel material com entrega ao destinatário",
        dispositivo_legal: "Art. 11, I",
        local: "Local da entrega do bem ao destinatário",
        local_fornecedor: Some("Estabelecimento do fornecedor"),
        caracteristica_fornecedor: Some("Contribuinte regular"),
        inicio: (2026, 1, 1),
        fim: None,
        documentos: &[Documento::Nfce],
    },
    IndicadorOperacaoEstatico {
        codigo: "010103",
        nome: "Fornecimento de bem móvel material com retirada em ponto de coleta",
        dispositivo_legal: "Art. 11, I",
        local: "Local da retirada do bem pelo destinatário",
        local_fornecedor: Some("Estabelecimento do fornecedor"),
        caracteristica_fornecedor: Some("Contribuinte regular"),
        inicio: (2026, 1, 1),
        fim: None,
        documentos: &[Documento::Nfce],
    },
    IndicadorOperacaoEstatico {
        codigo: "010104",
        nome: "Fornecimento de bem móvel material com retirada pelo adquirente ou por transportador por ele contratado (FOB)",
        dispositivo_legal: "Art. 11, I, § 1º",
        local: "Local de retirada do bem indicado no documento fiscal",
        local_fornecedor: Some("Estabelecimento do fornecedor ou local de retirada"),
        caracteristica_fornecedor: Some("Contribuinte emitente de NF-e"),
        inicio: (2026, 1, 1),
        fim: None,
        documentos: &[Documento::Nfe],
    },
    IndicadorOperacaoEstatico {
        codigo: "010105",
        nome: "Fornecimento de bem móvel material em operação presencial ou com retirada em local diverso do estabelecimento emitente",
        dispositivo_legal: "Art. 11, I, § 1º",
        local: "Local de retirada do bem informado em retirada",
        local_fornecedor: Some("Local diverso do estabelecimento do fornecedor"),
        caracteristica_fornecedor: Some("Contribuinte emitente de NF-e"),
        inicio: (2026, 1, 1),
        fim: None,
        documentos: &[Documento::Nfe],
    },
    // Art. 11, II — Operações com bem imóvel
    IndicadorOperacaoEstatico {
        codigo: "020101",
        nome: "Operação com bem imóvel ou serviço diretamente relacionado a bem imóvel",
        dispositivo_legal: "Art. 11, II",
        local: "Local onde o imóvel estiver situado",
        local_fornecedor: None,
        caracteristica_fornecedor: None,
        inicio: (2026, 1, 1),
        fim: None,
        documentos: &[Documento::NfeAbi, Documento::Nfse],
    },
    // Art. 11, III — Serviço prestado fisicamente sobre a pessoa física ou fruído presencialmente
    IndicadorOperacaoEstatico {
        codigo: "030101",
        nome: "Serviço prestado fisicamente sobre a pessoa física ou fruído presencialmente",
        dispositivo_legal: "Art. 11, III",
        local: "Local da prestação do serviço",
        local_fornecedor: None,
        caracteristica_fornecedor: None,
        inicio: (2026, 1, 1),
        fim: None,
        documentos: &[Documento::Nfse],
    },
    // Art. 11, IV — Serviço de planejamento, organização e administração de feiras, exposições, congressos e congêneres
    IndicadorOperacaoEstatico {
        codigo: "040101",
        nome: "Serviço de planejamento, organização e administração de eventos",
        dispositivo_legal: "Art. 11, IV",
        local: "Local do evento a que se refere o serviço",
        local_fornecedor: None,
        caracteristica_fornecedor: None,
        inicio: (2026, 1, 1),
        fim: None,
        documentos: &[Documento::Nfse],
    },
    // Art. 11, V — Serviço prestado fisicamente sobre bem móvel material
    IndicadorOperacaoEstatico {
        codigo: "050101",
        nome: "Serviço prestado fisicamente sobre bem móvel material e serviços portuários",
        dispositivo_legal: "Art. 11, V",
        local: "Local da prestação do serviço",
        local_fornecedor: None,
        caracteristica_fornecedor: None,
        inicio: (2026, 1, 1),
        fim: None,
        documentos: &[Documento::Nfse],
    },
    // Art. 11, VI — Serviço de transporte de passageiros
    IndicadorOperacaoEstatico {
        codigo: "060101",
        nome: "Serviço de transporte de passageiros",
        dispositivo_legal: "Art. 11, VI",
        local: "Local onde se inicia o transporte",
        local_fornecedor: None,
        caracteristica_fornecedor: None,
        inicio: (2026, 1, 1),
        fim: None,
        documentos: &[
            Documento::Bpe,
            Documento::BpeTa,
            Documento::BpeTm,
            Documento::CteOs,
            Documento::Nfse,
        ],
    },
    // Art. 11, VII — Serviço de transporte de carga
    IndicadorOperacaoEstatico {
        codigo: "070101",
        nome: "Serviço de transporte de carga",
        dispositivo_legal: "Art. 11, VII",
        local: "Local da entrega ou disponibilização do bem ao destinatário",
        local_fornecedor: None,
        caracteristica_fornecedor: None,
        inicio: (2026, 1, 1),
        fim: None,
        documentos: &[Documento::Cte, Documento::Nfse],
    },
    // Art. 11, VIII — Serviço de exploração de via
    IndicadorOperacaoEstatico {
        codigo: "080101",
        nome: "Serviço de exploração de via (pedágio e tarifas rodoviárias)",
        dispositivo_legal: "Art. 11, VIII",
        local: "Território de cada Município e Estado proporcionalmente à extensão da via",
        local_fornecedor: None,
        caracteristica_fornecedor: None,
        inicio: (2026, 1, 1),
        fim: None,
        documentos: &[Documento::NfseVia, Documento::Nfse],
    },
    // Art. 11, IX — Telefonia fixa, comunicação e energia/água/gás
    IndicadorOperacaoEstatico {
        codigo: "090101",
        nome: "Serviço de telefonia fixa, comunicação ou fornecimento de energia elétrica, água ou gás",
        dispositivo_legal: "Art. 11, IX",
        local: "Local da instalação do terminal ou do ponto de entrega/medição",
        local_fornecedor: None,
        caracteristica_fornecedor: None,
        inicio: (2026, 1, 1),
        fim: None,
        documentos: &[
            Documento::Nf3e,
            Documento::NfCom,
            Documento::NfAg,
            Documento::NfGas,
        ],
    },
    // Art. 11, X — Demais serviços e bens móveis imateriais (regra geral: domicílio do adquirente)
    IndicadorOperacaoEstatico {
        codigo: "100101",
        nome: "Demais serviços e bens móveis imateriais — fornecimento oneroso no país",
        dispositivo_legal: "Art. 11, X",
        local: "Domicílio principal do adquirente",
        local_fornecedor: None,
        caracteristica_fornecedor: None,
        inicio: (2026, 1, 1),
        fim: None,
        documentos: &[Documento::Nfse],
    },
    IndicadorOperacaoEstatico {
        codigo: "100301",
        nome: "Prestação de serviço em geral para tomador identificado no domicílio principal (NFS-e nacional)",
        dispositivo_legal: "Art. 11, X",
        local: "Domicílio principal do adquirente ou destinatário",
        local_fornecedor: None,
        caracteristica_fornecedor: None,
        inicio: (2026, 1, 1),
        fim: None,
        documentos: &[Documento::Nfse],
    },
];

/// Consulta um indicador de local de operação (`cIndOp`) na tabela embarcada.
pub fn indicador_operacao(codigo: &str) -> Result<IndicadorOperacao> {
    INDICADORES_EMBARCADOS
        .iter()
        .find(|i| i.codigo == codigo)
        .map(IndicadorOperacao::from)
        .ok_or_else(|| Erro::IndicadorOperacaoInexistente(codigo.into()))
}
