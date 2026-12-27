use fiscal_core::FiscalDateTime;
use serde::{Deserialize, Serialize};

use crate::chave::{ChaveAcesso, TipoEvento};
use crate::documento::{Cnpj, Cpf};
use crate::error::{Result, ViaError};
use crate::nota::{Ambiente, codigos};
use crate::xml::{Escritor, documento};

/// O Anexo IV exige a sequência 001 nos quatro eventos (erros 1168 e 1191).
const SEQUENCIA: u16 = 1;

/// Evento vinculado a uma NFS-e Via, leiaute 1.01.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventoVia {
    /// Ambiente.
    pub tp_amb: Ambiente,
    /// Versão do aplicativo emissor, com até 20 caracteres.
    pub ver_aplic: String,
    /// Data e hora do evento.
    pub dh_evento: FiscalDateTime,
    /// Chave da nota que recebe o evento.
    pub ch_nfse_via: ChaveAcesso,
    /// Parte específica de cada evento.
    pub detalhe: DetalheEvento,
}

/// Parte específica de cada evento.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DetalheEvento {
    /// Cancelamento por serviço não prestado (101101).
    Cancelamento {
        /// Descrição do motivo, de 15 a 255 caracteres.
        x_motivo: String,
    },
    /// Cancelamento por substituição, por erro na emissão (105102).
    CancelamentoPorSubstituicao {
        /// Descrição do motivo, de 15 a 255 caracteres.
        x_motivo: Option<String>,
        /// Chave da nota substituta.
        ch_substituta: ChaveAcesso,
    },
    /// Manifestação do adquirente com aceite (203202).
    ManifestacaoAceite {
        /// Quem se manifesta.
        adquirente: Adquirente,
    },
    /// Manifestação do adquirente com rejeição (203204).
    ManifestacaoRejeicao {
        /// Quem se manifesta.
        adquirente: Adquirente,
        /// Motivo da rejeição.
        c_cod_motivo_rejeicao: MotivoRejeicao,
        /// Descrição, de 15 a 55 caracteres. Só é aceita com o motivo 99.
        x_motivo_rejeita: Option<String>,
    },
}

impl DetalheEvento {
    /// Tipo do evento.
    pub fn tipo(&self) -> TipoEvento {
        match self {
            Self::Cancelamento { .. } => TipoEvento::Cancelamento,
            Self::CancelamentoPorSubstituicao { .. } => TipoEvento::CancelamentoPorSubstituicao,
            Self::ManifestacaoAceite { .. } => TipoEvento::ManifestacaoAceite,
            Self::ManifestacaoRejeicao { .. } => TipoEvento::ManifestacaoRejeicao,
        }
    }
}

/// Adquirente do serviço.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Adquirente {
    /// CPF ou CNPJ.
    pub documento: DocumentoAdquirente,
    /// Nome ou razão social, de 2 a 60 caracteres, sem `<`, `>`, `&` e aspas.
    pub x_razao_social: String,
}

/// CPF ou CNPJ do adquirente.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentoAdquirente {
    /// Pessoa física.
    Cpf(Cpf),
    /// Pessoa jurídica.
    Cnpj(Cnpj),
}

codigos! {
    /// Motivo da rejeição pelo adquirente (`cCodMotivoRejeicao`).
    MotivoRejeicao {
        /// NFS-e Via em duplicidade.
        Duplicidade = "1",
        /// O veículo não passou.
        PassagemNaoOcorreu = "2",
        /// Data da passagem.
        DataPassagem = "3",
        /// Categoria do veículo.
        Categoria = "4",
        /// Placa do veículo.
        Placa = "5",
        /// Valor do serviço.
        ValorServico = "6",
        /// Modo de pagamento.
        ModoPagamento = "7",
        /// Valor das deduções.
        ValorDeducoes = "8",
        /// Outros.
        Outros = "99",
    }
}

/// Gera o XML do evento, sem assinatura, na ordem do XSD 1.01.
///
/// O pacote XSD oficial recusa toda manifestação do adquirente, porque os
/// padrões de `CNPJCPF` e `xRazaoSocial` exigem os caracteres `^` e `$` no
/// próprio valor. O XML gerado aqui leva os valores sem esses caracteres.
pub fn build_evento_via_xml(evento: &EventoVia) -> Result<String> {
    let tipo = evento.detalhe.tipo();
    let id = evento.ch_nfse_via.id_evento(tipo, SEQUENCIA)?;
    documento("evento", "infEventoVia", &id, |x| {
        x.campo("tpAmb", evento.tp_amb.codigo());
        x.texto("verAplic", &evento.ver_aplic, 1, 20)?;
        x.data("dhEvento", evento.dh_evento)?;
        x.campo("chNFSeVia", evento.ch_nfse_via.as_str());
        x.campo("nSeqEvento", &format!("{SEQUENCIA:03}"));
        x.grupo(&format!("e{}", tipo.codigo()), |x| detalhe(x, evento))
    })
}

fn detalhe(x: &mut Escritor, evento: &EventoVia) -> Result<()> {
    match &evento.detalhe {
        DetalheEvento::Cancelamento { x_motivo } => {
            x.campo("xDesc", "Cancelamento de NFS-e Via");
            x.campo("cMotivo", "2");
            x.texto("xMotivo", x_motivo, 15, 255)
        }
        DetalheEvento::CancelamentoPorSubstituicao {
            x_motivo,
            ch_substituta,
        } => {
            if *ch_substituta == evento.ch_nfse_via {
                return Err(ViaError::entrada(
                    "chSubstituta",
                    "a nota substituta não pode ser a própria nota cancelada",
                ));
            }
            x.campo("xDesc", "Cancelamento de NFS-e Via por Substituicao");
            x.campo("cMotivo", "1");
            x.opcional(x_motivo, |x, v| x.texto("xMotivo", v, 15, 255))?;
            x.campo("chSubstituta", ch_substituta.as_str());
            Ok(())
        }
        DetalheEvento::ManifestacaoAceite { adquirente } => {
            manifestacao(x, "Com Aceite", adquirente)
        }
        DetalheEvento::ManifestacaoRejeicao {
            adquirente,
            c_cod_motivo_rejeicao,
            x_motivo_rejeita,
        } => {
            if x_motivo_rejeita.is_some() && *c_cod_motivo_rejeicao != MotivoRejeicao::Outros {
                return Err(ViaError::entrada(
                    "xMotivoRejeita",
                    "só pode ser informado com o motivo 99 (erro 1186 do Anexo IV)",
                ));
            }
            manifestacao(x, "Com Rejeição", adquirente)?;
            x.campo("cCodMotivoRejeicao", c_cod_motivo_rejeicao.codigo());
            x.opcional(x_motivo_rejeita, |x, v| {
                x.texto("xMotivoRejeita", v, 15, 55)
            })
        }
    }
}

fn manifestacao(x: &mut Escritor, resultado: &str, adquirente: &Adquirente) -> Result<()> {
    let (tp_ni, numero) = match &adquirente.documento {
        DocumentoAdquirente::Cpf(cpf) => ("1", cpf.as_str()),
        DocumentoAdquirente::Cnpj(cnpj) => ("2", cnpj.as_str()),
    };
    if adquirente
        .x_razao_social
        .contains(['<', '>', '&', '"', '\''])
    {
        return Err(ViaError::entrada(
            "xRazaoSocial",
            "o leiaute não aceita <, >, & nem aspas",
        ));
    }
    x.campo(
        "xDesc",
        &format!("Manifestação de Informação do Adquirente da NFS-e Via - {resultado}"),
    );
    x.campo("tpNi", tp_ni);
    x.campo("CNPJCPF", numero);
    x.texto("xRazaoSocial", &adquirente.x_razao_social, 2, 60)
}
