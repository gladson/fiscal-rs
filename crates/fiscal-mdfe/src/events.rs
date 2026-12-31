//! Tipos e builders XML para todos os **7 eventos oficiais do MDF-e 3.00**.
//!
//! Todos os eventos compartilham o envelope `<eventoMDFe xmlns="http://www.portalfiscal.inf.br/mdfe" versao="3.00">`:
//! - `110111` — Cancelamento (`<evCancMDFe>`)
//! - `110112` — Encerramento (`<evEncMDFe>`, com opcional `indEncPorTerceiro`)
//! - `110114` — Inclusão de Condutor (`<evIncCondutorMDFe>`)
//! - `110115` — Inclusão de DF-e (`<evIncDFeMDFe>`)
//! - `110116` — Pagamento Operação de Transporte (`<evPagtoOperMDFe>`)
//! - `110117` — Confirmação do Serviço de Transporte (`<evConfirmaServMDFe>`)
//! - `110118` — Alteração do Pagamento do Serviço (`<evAlteracaoPagtoServMDFe>`)
//!
//! Conforme `eventoMDFeTiposBasico_v3.00.xsd`, o atributo `Id` de `<infEvento>`
//! segue o padrão `ID{tpEvento(6)}{chMDFe(44)}{nSeqEvento(2 ou 3 dígitos)}`:
//! usa 2 dígitos para `nSeqEvento` de `1..=99` e 3 dígitos para `100..=999`.

use fiscal_core::FiscalError;
use fiscal_core::xml_utils::{TagContent, tag};
use serde::{Deserialize, Serialize};

#[cfg(feature = "ts")]
use ts_rs::TS;

use crate::builder::build_inf_pag;
use crate::types::{InfPaa, InfPag, InfSolicNff};
use crate::{MDFE_NAMESPACE, MDFE_VERSION};

/// Código `tpEvento` do evento de Cancelamento (`110111`).
pub const TP_EVENTO_CANCELAMENTO: &str = "110111";
/// Código `tpEvento` do evento de Encerramento (`110112`).
pub const TP_EVENTO_ENCERRAMENTO: &str = "110112";
/// Código `tpEvento` do evento de Inclusão de Condutor (`110114`).
pub const TP_EVENTO_INCLUSAO_CONDUTOR: &str = "110114";
/// Código `tpEvento` do evento de Inclusão de DF-e (`110115`).
pub const TP_EVENTO_INCLUSAO_DFE: &str = "110115";
/// Código `tpEvento` do evento de Pagamento Operação de Transporte (`110116`).
pub const TP_EVENTO_PAGAMENTO_OPERACAO: &str = "110116";
/// Código `tpEvento` do evento de Confirmação do Serviço de Transporte (`110117`).
pub const TP_EVENTO_CONFIRMACAO_SERVICO: &str = "110117";
/// Código `tpEvento` do evento de Alteração do Pagamento do Serviço (`110118`).
pub const TP_EVENTO_ALTERACAO_PAGAMENTO: &str = "110118";

/// Cabeçalho comum a qualquer evento MDF-e 3.00 (`<infEvento>`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct MdfeEventoHeader {
    /// `cOrgao` — código do órgão de recepção (IBGE da UF ou 90..94).
    pub c_orgao: String,
    /// `tpAmb` — `"1"` produção, `"2"` homologação.
    pub tp_amb: String,
    /// Documento do autor do evento: CNPJ (14 dígitos) ou CPF (11 dígitos).
    pub tax_id: String,
    /// `chMDFe` — chave de acesso de 44 dígitos do MDF-e vinculado.
    pub ch_mdfe: String,
    /// `dhEvento` — data e hora do evento no formato `AAAA-MM-DDThh:mm:ss-03:00`.
    pub dh_evento: String,
    /// `nSeqEvento` — sequencial do evento (`1..=999`, padrão `1`).
    #[serde(default = "default_seq")]
    pub n_seq_evento: u16,
    /// `infSolicNFF` — opcional, pedido de registro via Nota Fiscal Fácil.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inf_solic_nff: Option<InfSolicNff>,
    /// `infPAA` — opcional, Provedor de Assinatura e Autorização.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inf_paa: Option<InfPaa>,
}

fn default_seq() -> u16 {
    1
}

/// Evento completo do MDF-e 3.00 pronto para serialização em `<eventoMDFe>`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct MdfeEvento {
    /// Metadados de `<infEvento>`.
    pub header: MdfeEventoHeader,
    /// Detalhamento específico de um dos 7 eventos oficiais.
    pub detalhe: MdfeEventoDetalhe,
}

/// Detalhamento específico dos 7 eventos oficiais do MDF-e 3.00.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum MdfeEventoDetalhe {
    /// `110111` — Cancelamento (`<evCancMDFe>`).
    Cancelamento(EvCancMdfe),
    /// `110112` — Encerramento (`<evEncMDFe>`).
    Encerramento(EvEncMdfe),
    /// `110114` — Inclusão de Condutor (`<evIncCondutorMDFe>`).
    InclusaoCondutor(EvIncCondutorMdfe),
    /// `110115` — Inclusão de DF-e (`<evIncDFeMDFe>`).
    InclusaoDfe(EvIncDfeMdfe),
    /// `110116` — Pagamento Operação de Transporte (`<evPagtoOperMDFe>`).
    PagamentoOperacao(EvPagtoOperMdfe),
    /// `110117` — Confirmação do Serviço de Transporte (`<evConfirmaServMDFe>`).
    ConfirmacaoServico(EvConfirmaServMdfe),
    /// `110118` — Alteração do Pagamento do Serviço (`<evAlteracaoPagtoServMDFe>`).
    AlteracaoPagamento(EvAlteracaoPagtoServMdfe),
}

impl MdfeEventoDetalhe {
    /// Retorna o código oficial `tpEvento` (6 dígitos) do evento.
    pub fn tp_evento(&self) -> &'static str {
        match self {
            Self::Cancelamento(_) => TP_EVENTO_CANCELAMENTO,
            Self::Encerramento(_) => TP_EVENTO_ENCERRAMENTO,
            Self::InclusaoCondutor(_) => TP_EVENTO_INCLUSAO_CONDUTOR,
            Self::InclusaoDfe(_) => TP_EVENTO_INCLUSAO_DFE,
            Self::PagamentoOperacao(_) => TP_EVENTO_PAGAMENTO_OPERACAO,
            Self::ConfirmacaoServico(_) => TP_EVENTO_CONFIRMACAO_SERVICO,
            Self::AlteracaoPagamento(_) => TP_EVENTO_ALTERACAO_PAGAMENTO,
        }
    }
}

/// `110111` — `<evCancMDFe>`: cancelamento do MDF-e.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct EvCancMdfe {
    /// `nProt` — número do protocolo de autorização do MDF-e (15 dígitos).
    pub n_prot: String,
    /// `xJust` — justificativa do cancelamento (15 a 255 caracteres).
    pub x_just: String,
}

/// `110112` — `<evEncMDFe>`: encerramento do MDF-e.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct EvEncMdfe {
    /// `nProt` — número do protocolo de autorização do MDF-e (15 dígitos).
    pub n_prot: String,
    /// `dtEnc` — data do encerramento no formato `AAAA-MM-DD`.
    pub dt_enc: String,
    /// `cUF` — código IBGE da UF de encerramento (ou `"99"` para exterior).
    pub c_uf: String,
    /// `cMun` — código IBGE do município de encerramento (7 dígitos).
    pub c_mun: String,
    /// `indEncPorTerceiro` — informar `"1"` quando encerrado por transportador terceiro (opcional).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ind_enc_por_terceiro: Option<String>,
}

/// `110114` — `<evIncCondutorMDFe>`: inclusão de condutor no MDF-e.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct EvIncCondutorMdfe {
    /// `xNome` — nome do condutor (2 a 60 caracteres).
    pub x_nome: String,
    /// `CPF` — CPF do condutor (11 dígitos).
    pub cpf: String,
}

/// `110115` — `<evIncDFeMDFe>`: inclusão de DF-e (NF-e) em MDF-e com `indCarregaPosterior=1`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct EvIncDfeMdfe {
    /// `nProt` — número do protocolo de autorização do MDF-e (15 dígitos).
    pub n_prot: String,
    /// `cMunCarrega` — código IBGE do município de carregamento (7 dígitos).
    pub c_mun_carrega: String,
    /// `xMunCarrega` — nome do município de carregamento (2 a 60 caracteres).
    pub x_mun_carrega: String,
    /// `infDoc` — lista de NF-e a incluir com respectivo município de descarregamento (ao menos 1).
    pub inf_doc: Vec<IncDfeDoc>,
}

/// Item `<infDoc>` do evento `110115` (`<evIncDFeMDFe>`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct IncDfeDoc {
    /// `cMunDescarga` — código IBGE do município de descarregamento (7 dígitos).
    pub c_mun_descarga: String,
    /// `xMunDescarga` — nome do município de descarregamento (2 a 60 caracteres).
    pub x_mun_descarga: String,
    /// `chNFe` — chave de acesso da NF-e (44 dígitos).
    pub ch_nfe: String,
}

/// `110116` — `<evPagtoOperMDFe>`: pagamento da operação de transporte.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct EvPagtoOperMdfe {
    /// `nProt` — número do protocolo de autorização do MDF-e (15 dígitos).
    pub n_prot: String,
    /// `infViagens` — total de viagens e número de referência desta viagem.
    pub inf_viagens: InfViagens,
    /// `infPag` — informações do pagamento do frete (ao menos 1).
    pub inf_pag: Vec<InfPag>,
}

/// `infViagens` do evento `110116` (`<evPagtoOperMDFe>`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct InfViagens {
    /// `qtdViagens` — quantidade total de viagens (1..=99999, serializada com 5 dígitos).
    pub qtd_viagens: u32,
    /// `nroViagem` — número da viagem referenciada (1..=99999, serializada com 5 dígitos).
    pub nro_viagem: u32,
}

/// `110117` — `<evConfirmaServMDFe>`: confirmação do serviço de transporte.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct EvConfirmaServMdfe {
    /// `nProt` — número do protocolo de autorização do MDF-e (15 dígitos).
    pub n_prot: String,
}

/// `110118` — `<evAlteracaoPagtoServMDFe>`: alteração do pagamento do serviço de transporte.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(TS), ts(export))]
pub struct EvAlteracaoPagtoServMdfe {
    /// `nProt` — número do protocolo de autorização do MDF-e (15 dígitos).
    pub n_prot: String,
    /// `infPag` — informações atualizadas do pagamento do frete (ao menos 1).
    pub inf_pag: Vec<InfPag>,
}

/// Monta o XML `<eventoMDFe versao="3.00">` (não assinado) para qualquer um dos
/// 7 eventos oficiais do MDF-e 3.00.
///
/// Valida todas as entradas estruturais (chave de 44 dígitos, CPF/CNPJ,
/// protocolo de 15 dígitos, justificativa 15..255 caracteres, data `AAAA-MM-DD`,
/// sequencial 1..=999 e listas obrigatórias).
///
/// # Errors
///
/// Retorna [`FiscalError::XmlGeneration`] se algum campo estiver fora do
/// formato exigido pelo schema oficial do MDF-e 3.00.
pub fn build_mdfe_event_xml(evento: &MdfeEvento) -> Result<String, FiscalError> {
    let h = &evento.header;

    validate_digits(&h.c_orgao, 2, "cOrgao")?;
    if h.tp_amb != "1" && h.tp_amb != "2" {
        return Err(FiscalError::XmlGeneration(format!(
            "tpAmb inválido no evento MDF-e: esperado \"1\" ou \"2\", recebido \"{}\"",
            h.tp_amb
        )));
    }
    let author_digits: String = h.tax_id.chars().filter(|c| c.is_ascii_digit()).collect();
    if author_digits.len() != 11 && author_digits.len() != 14 {
        return Err(FiscalError::XmlGeneration(format!(
            "Documento do autor do evento MDF-e deve ter 11 (CPF) ou 14 (CNPJ) dígitos, recebido \"{}\"",
            h.tax_id
        )));
    }
    validate_access_key(&h.ch_mdfe, "chMDFe")?;
    if h.dh_evento.trim().is_empty() {
        return Err(FiscalError::XmlGeneration(
            "dhEvento é obrigatório no evento MDF-e".to_string(),
        ));
    }
    if h.n_seq_evento == 0 || h.n_seq_evento > 999 {
        return Err(FiscalError::XmlGeneration(format!(
            "nSeqEvento deve estar entre 1 e 999, recebido {}",
            h.n_seq_evento
        )));
    }

    let tp_evento = evento.detalhe.tp_evento();
    let det_inner = build_det_evento_inner(&evento.detalhe)?;

    // Regra oficial do XSD eventoMDFeTiposBasico_v3.00.xsd:
    // ID + tpEvento(6) + chMDFe(44) + nSeqEvento (2 dígitos para 1..=99, 3 dígitos para 100..=999).
    let seq_pad = if h.n_seq_evento >= 100 {
        format!("{:03}", h.n_seq_evento)
    } else {
        format!("{:02}", h.n_seq_evento)
    };
    let id_attr = format!("ID{tp_evento}{}{seq_pad}", h.ch_mdfe);
    let author_tag = if author_digits.len() == 14 {
        "CNPJ"
    } else {
        "CPF"
    };
    let n_seq_str = h.n_seq_evento.to_string();

    let mut inf_children = vec![
        tag("cOrgao", &[], TagContent::Text(&h.c_orgao)),
        tag("tpAmb", &[], TagContent::Text(&h.tp_amb)),
        tag(author_tag, &[], TagContent::Text(&author_digits)),
        tag("chMDFe", &[], TagContent::Text(&h.ch_mdfe)),
        tag("dhEvento", &[], TagContent::Text(&h.dh_evento)),
        tag("tpEvento", &[], TagContent::Text(tp_evento)),
        tag("nSeqEvento", &[], TagContent::Text(&n_seq_str)),
        tag(
            "detEvento",
            &[("versaoEvento", MDFE_VERSION)],
            TagContent::Children(vec![det_inner]),
        ),
    ];

    if let Some(nff) = &h.inf_solic_nff {
        inf_children.push(tag(
            "infSolicNFF",
            &[],
            TagContent::Children(vec![tag("xSolic", &[], TagContent::Text(&nff.x_solic))]),
        ));
    }

    if let Some(paa) = &h.inf_paa {
        let rsa_key = tag(
            "RSAKeyValue",
            &[],
            TagContent::Children(vec![
                tag(
                    "Modulus",
                    &[],
                    TagContent::Text(&paa.paa_signature.rsa_key_value.modulus),
                ),
                tag(
                    "Exponent",
                    &[],
                    TagContent::Text(&paa.paa_signature.rsa_key_value.exponent),
                ),
            ]),
        );
        let sig = tag(
            "PAASignature",
            &[],
            TagContent::Children(vec![
                tag(
                    "SignatureValue",
                    &[],
                    TagContent::Text(&paa.paa_signature.signature_value),
                ),
                rsa_key,
            ]),
        );
        inf_children.push(tag(
            "infPAA",
            &[],
            TagContent::Children(vec![
                tag("CNPJPAA", &[], TagContent::Text(&paa.cnpj_paa)),
                sig,
            ]),
        ));
    }

    let inf_evento = tag(
        "infEvento",
        &[("Id", &id_attr)],
        TagContent::Children(inf_children),
    );

    Ok(tag(
        "eventoMDFe",
        &[("xmlns", MDFE_NAMESPACE), ("versao", MDFE_VERSION)],
        TagContent::Children(vec![inf_evento]),
    ))
}

/// Atalho para montar evento `110111` (Cancelamento).
pub fn build_cancelamento_mdfe_xml(
    header: MdfeEventoHeader,
    ev: EvCancMdfe,
) -> Result<String, FiscalError> {
    build_mdfe_event_xml(&MdfeEvento {
        header,
        detalhe: MdfeEventoDetalhe::Cancelamento(ev),
    })
}

/// Atalho para montar evento `110112` (Encerramento).
pub fn build_encerramento_mdfe_xml(
    header: MdfeEventoHeader,
    ev: EvEncMdfe,
) -> Result<String, FiscalError> {
    build_mdfe_event_xml(&MdfeEvento {
        header,
        detalhe: MdfeEventoDetalhe::Encerramento(ev),
    })
}

/// Atalho para montar evento `110114` (Inclusão de Condutor).
pub fn build_inclusao_condutor_mdfe_xml(
    header: MdfeEventoHeader,
    ev: EvIncCondutorMdfe,
) -> Result<String, FiscalError> {
    build_mdfe_event_xml(&MdfeEvento {
        header,
        detalhe: MdfeEventoDetalhe::InclusaoCondutor(ev),
    })
}

/// Atalho para montar evento `110115` (Inclusão de DF-e).
pub fn build_inclusao_dfe_mdfe_xml(
    header: MdfeEventoHeader,
    ev: EvIncDfeMdfe,
) -> Result<String, FiscalError> {
    build_mdfe_event_xml(&MdfeEvento {
        header,
        detalhe: MdfeEventoDetalhe::InclusaoDfe(ev),
    })
}

/// Atalho para montar evento `110116` (Pagamento Operação de Transporte).
pub fn build_pagamento_operacao_mdfe_xml(
    header: MdfeEventoHeader,
    ev: EvPagtoOperMdfe,
) -> Result<String, FiscalError> {
    build_mdfe_event_xml(&MdfeEvento {
        header,
        detalhe: MdfeEventoDetalhe::PagamentoOperacao(ev),
    })
}

/// Atalho para montar evento `110117` (Confirmação do Serviço de Transporte).
pub fn build_confirmacao_servico_mdfe_xml(
    header: MdfeEventoHeader,
    ev: EvConfirmaServMdfe,
) -> Result<String, FiscalError> {
    build_mdfe_event_xml(&MdfeEvento {
        header,
        detalhe: MdfeEventoDetalhe::ConfirmacaoServico(ev),
    })
}

/// Atalho para montar evento `110118` (Alteração do Pagamento do Serviço).
pub fn build_alteracao_pagamento_mdfe_xml(
    header: MdfeEventoHeader,
    ev: EvAlteracaoPagtoServMdfe,
) -> Result<String, FiscalError> {
    build_mdfe_event_xml(&MdfeEvento {
        header,
        detalhe: MdfeEventoDetalhe::AlteracaoPagamento(ev),
    })
}

fn build_det_evento_inner(det: &MdfeEventoDetalhe) -> Result<String, FiscalError> {
    match det {
        MdfeEventoDetalhe::Cancelamento(ev) => {
            validate_digits(&ev.n_prot, 15, "nProt")?;
            let just = ev.x_just.trim();
            let len = just.chars().count();
            if !(15..=255).contains(&len) {
                return Err(FiscalError::XmlGeneration(format!(
                    "xJust no cancelamento do MDF-e deve ter entre 15 e 255 caracteres, recebido {len}"
                )));
            }
            Ok(tag(
                "evCancMDFe",
                &[],
                TagContent::Children(vec![
                    tag("descEvento", &[], TagContent::Text("Cancelamento")),
                    tag("nProt", &[], TagContent::Text(&ev.n_prot)),
                    tag("xJust", &[], TagContent::Text(just)),
                ]),
            ))
        }
        MdfeEventoDetalhe::Encerramento(ev) => {
            validate_digits(&ev.n_prot, 15, "nProt")?;
            validate_iso_date(&ev.dt_enc, "dtEnc")?;
            validate_digits(&ev.c_uf, 2, "cUF")?;
            validate_digits(&ev.c_mun, 7, "cMun")?;
            let mut kids = vec![
                tag("descEvento", &[], TagContent::Text("Encerramento")),
                tag("nProt", &[], TagContent::Text(&ev.n_prot)),
                tag("dtEnc", &[], TagContent::Text(&ev.dt_enc)),
                tag("cUF", &[], TagContent::Text(&ev.c_uf)),
                tag("cMun", &[], TagContent::Text(&ev.c_mun)),
            ];
            if let Some(ind) = &ev.ind_enc_por_terceiro {
                if ind != "1" {
                    return Err(FiscalError::XmlGeneration(format!(
                        "indEncPorTerceiro aceita apenas \"1\", recebido \"{ind}\""
                    )));
                }
                kids.push(tag("indEncPorTerceiro", &[], TagContent::Text(ind)));
            }
            Ok(tag("evEncMDFe", &[], TagContent::Children(kids)))
        }
        MdfeEventoDetalhe::InclusaoCondutor(ev) => {
            let nome = ev.x_nome.trim();
            let len = nome.chars().count();
            if !(2..=60).contains(&len) {
                return Err(FiscalError::XmlGeneration(format!(
                    "xNome do condutor deve ter entre 2 e 60 caracteres, recebido {len}"
                )));
            }
            let cpf: String = ev.cpf.chars().filter(|c| c.is_ascii_digit()).collect();
            validate_digits(&cpf, 11, "CPF")?;
            Ok(tag(
                "evIncCondutorMDFe",
                &[],
                TagContent::Children(vec![
                    tag("descEvento", &[], TagContent::Text("Inclusao Condutor")),
                    tag(
                        "condutor",
                        &[],
                        TagContent::Children(vec![
                            tag("xNome", &[], TagContent::Text(nome)),
                            tag("CPF", &[], TagContent::Text(&cpf)),
                        ]),
                    ),
                ]),
            ))
        }
        MdfeEventoDetalhe::InclusaoDfe(ev) => {
            validate_digits(&ev.n_prot, 15, "nProt")?;
            validate_digits(&ev.c_mun_carrega, 7, "cMunCarrega")?;
            if ev.inf_doc.is_empty() {
                return Err(FiscalError::XmlGeneration(
                    "Evento 110115 (Inclusão DF-e) exige ao menos um item em infDoc".to_string(),
                ));
            }
            let mut kids = vec![
                tag("descEvento", &[], TagContent::Text("Inclusao DF-e")),
                tag("nProt", &[], TagContent::Text(&ev.n_prot)),
                tag("cMunCarrega", &[], TagContent::Text(&ev.c_mun_carrega)),
                tag("xMunCarrega", &[], TagContent::Text(&ev.x_mun_carrega)),
            ];
            for doc in &ev.inf_doc {
                validate_digits(&doc.c_mun_descarga, 7, "cMunDescarga")?;
                validate_access_key(&doc.ch_nfe, "chNFe")?;
                kids.push(tag(
                    "infDoc",
                    &[],
                    TagContent::Children(vec![
                        tag("cMunDescarga", &[], TagContent::Text(&doc.c_mun_descarga)),
                        tag("xMunDescarga", &[], TagContent::Text(&doc.x_mun_descarga)),
                        tag("chNFe", &[], TagContent::Text(&doc.ch_nfe)),
                    ]),
                ));
            }
            Ok(tag("evIncDFeMDFe", &[], TagContent::Children(kids)))
        }
        MdfeEventoDetalhe::PagamentoOperacao(ev) => {
            validate_digits(&ev.n_prot, 15, "nProt")?;
            if ev.inf_viagens.qtd_viagens == 0 || ev.inf_viagens.qtd_viagens > 99999 {
                return Err(FiscalError::XmlGeneration(format!(
                    "qtdViagens deve estar entre 1 e 99999, recebido {}",
                    ev.inf_viagens.qtd_viagens
                )));
            }
            if ev.inf_viagens.nro_viagem == 0 || ev.inf_viagens.nro_viagem > 99999 {
                return Err(FiscalError::XmlGeneration(format!(
                    "nroViagem deve estar entre 1 e 99999, recebido {}",
                    ev.inf_viagens.nro_viagem
                )));
            }
            if ev.inf_pag.is_empty() {
                return Err(FiscalError::XmlGeneration(
                    "Evento 110116 exige ao menos um grupo infPag".to_string(),
                ));
            }
            let qtd = format!("{:05}", ev.inf_viagens.qtd_viagens);
            let nro = format!("{:05}", ev.inf_viagens.nro_viagem);
            let mut kids = vec![
                tag(
                    "descEvento",
                    &[],
                    TagContent::Text("Pagamento Operacao MDF-e"),
                ),
                tag("nProt", &[], TagContent::Text(&ev.n_prot)),
                tag(
                    "infViagens",
                    &[],
                    TagContent::Children(vec![
                        tag("qtdViagens", &[], TagContent::Text(&qtd)),
                        tag("nroViagem", &[], TagContent::Text(&nro)),
                    ]),
                ),
            ];
            for pag in &ev.inf_pag {
                if pag.comp.is_empty() {
                    return Err(FiscalError::XmlGeneration(
                        "infPag exige ao menos um componente <Comp>".to_string(),
                    ));
                }
                kids.push(build_inf_pag(pag, false));
            }
            Ok(tag("evPagtoOperMDFe", &[], TagContent::Children(kids)))
        }
        MdfeEventoDetalhe::ConfirmacaoServico(ev) => {
            validate_digits(&ev.n_prot, 15, "nProt")?;
            Ok(tag(
                "evConfirmaServMDFe",
                &[],
                TagContent::Children(vec![
                    tag(
                        "descEvento",
                        &[],
                        TagContent::Text("Confirmacao Servico Transporte"),
                    ),
                    tag("nProt", &[], TagContent::Text(&ev.n_prot)),
                ]),
            ))
        }
        MdfeEventoDetalhe::AlteracaoPagamento(ev) => {
            validate_digits(&ev.n_prot, 15, "nProt")?;
            if ev.inf_pag.is_empty() {
                return Err(FiscalError::XmlGeneration(
                    "Evento 110118 exige ao menos um grupo infPag".to_string(),
                ));
            }
            let mut kids = vec![
                tag(
                    "descEvento",
                    &[],
                    TagContent::Text("Alteracao Pagamento Servico MDFe"),
                ),
                tag("nProt", &[], TagContent::Text(&ev.n_prot)),
            ];
            for pag in &ev.inf_pag {
                if pag.comp.is_empty() {
                    return Err(FiscalError::XmlGeneration(
                        "infPag exige ao menos um componente <Comp>".to_string(),
                    ));
                }
                kids.push(build_inf_pag(pag, false));
            }
            Ok(tag(
                "evAlteracaoPagtoServMDFe",
                &[],
                TagContent::Children(kids),
            ))
        }
    }
}

fn validate_digits(value: &str, expected: usize, field: &str) -> Result<(), FiscalError> {
    if value.len() != expected || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(FiscalError::XmlGeneration(format!(
            "Campo {field} deve conter exatamente {expected} dígitos numéricos, recebido \"{value}\""
        )));
    }
    Ok(())
}

fn validate_access_key(key: &str, field: &str) -> Result<(), FiscalError> {
    if key.len() != 44 || !key.bytes().all(|b| b.is_ascii_digit()) {
        return Err(FiscalError::XmlGeneration(format!(
            "Campo {field} deve conter exatamente 44 dígitos numéricos, recebido \"{key}\""
        )));
    }
    Ok(())
}

fn validate_iso_date(date: &str, field: &str) -> Result<(), FiscalError> {
    let bytes = date.as_bytes();
    let ok = bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[0..4].iter().all(u8::is_ascii_digit)
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[8..10].iter().all(u8::is_ascii_digit);
    if !ok {
        return Err(FiscalError::XmlGeneration(format!(
            "Campo {field} deve estar no formato AAAA-MM-DD, recebido \"{date}\""
        )));
    }
    let month: u32 = date[5..7].parse().unwrap_or(0);
    let day: u32 = date[8..10].parse().unwrap_or(0);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return Err(FiscalError::XmlGeneration(format!(
            "Data inválida em {field}: \"{date}\""
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{CompPag, DocParticipante, InfBanc};

    const KEY: &str = "43260612345678000190580010000001231000000015";
    const PROT: &str = "943260000000001";

    fn header(seq: u16) -> MdfeEventoHeader {
        MdfeEventoHeader {
            c_orgao: "43".to_string(),
            tp_amb: "2".to_string(),
            tax_id: "12345678000190".to_string(),
            ch_mdfe: KEY.to_string(),
            dh_evento: "2026-06-04T10:00:00-03:00".to_string(),
            n_seq_evento: seq,
            inf_solic_nff: None,
            inf_paa: None,
        }
    }

    #[test]
    fn rejeita_entradas_invalidas_nos_eventos() {
        // Justificativa curta (< 15 chars)
        let err = build_cancelamento_mdfe_xml(
            header(1),
            EvCancMdfe {
                n_prot: PROT.to_string(),
                x_just: "curta".to_string(),
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("15 e 255"));

        // Data inválida
        let err = build_encerramento_mdfe_xml(
            header(1),
            EvEncMdfe {
                n_prot: PROT.to_string(),
                dt_enc: "04/06/2026".to_string(),
                c_uf: "43".to_string(),
                c_mun: "4314902".to_string(),
                ind_enc_por_terceiro: None,
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("AAAA-MM-DD"));

        // CPF inválido
        let err = build_inclusao_condutor_mdfe_xml(
            header(1),
            EvIncCondutorMdfe {
                x_nome: "Motorista".to_string(),
                cpf: "123".to_string(),
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("CPF"));

        // Chave inválida
        let mut h = header(1);
        h.ch_mdfe = "12345".to_string();
        assert!(
            build_confirmacao_servico_mdfe_xml(
                h,
                EvConfirmaServMdfe {
                    n_prot: PROT.to_string(),
                },
            )
            .is_err()
        );
    }

    #[test]
    fn formata_id_com_2_ou_3_digitos_conforme_n_seq_evento() {
        let xml_2 = build_confirmacao_servico_mdfe_xml(
            header(1),
            EvConfirmaServMdfe {
                n_prot: PROT.to_string(),
            },
        )
        .unwrap();
        assert!(xml_2.contains(&format!("Id=\"ID110117{KEY}01\"")));
        assert!(xml_2.contains("<nSeqEvento>1</nSeqEvento>"));

        let xml_3 = build_confirmacao_servico_mdfe_xml(
            header(105),
            EvConfirmaServMdfe {
                n_prot: PROT.to_string(),
            },
        )
        .unwrap();
        assert!(xml_3.contains(&format!("Id=\"ID110117{KEY}105\"")));
        assert!(xml_3.contains("<nSeqEvento>105</nSeqEvento>"));
    }

    #[test]
    fn aceita_autor_cpf_em_evento_e_omissao_de_ind_alto_desemp() {
        let mut h = header(1);
        h.tax_id = "12345678909".to_string();
        let xml = build_alteracao_pagamento_mdfe_xml(
            h,
            EvAlteracaoPagtoServMdfe {
                n_prot: PROT.to_string(),
                inf_pag: vec![InfPag {
                    x_nome: Some("Pagador Teste".to_string()),
                    doc: DocParticipante::cpf("12345678909"),
                    comp: vec![CompPag {
                        tp_comp: "04".to_string(),
                        v_comp: "1000.00".to_string(),
                        x_comp: None,
                    }],
                    v_contrato: "1000.00".to_string(),
                    ind_alto_desemp: Some("1".to_string()),
                    ind_pag: "0".to_string(),
                    v_adiant: None,
                    ind_antecipa_adiant: None,
                    inf_prazo: vec![],
                    tp_antecip: None,
                    inf_banc: InfBanc::Pix {
                        pix: "12345678909".to_string(),
                    },
                }],
            },
        )
        .unwrap();
        assert!(xml.contains("<CPF>12345678909</CPF>"));
        assert!(!xml.contains("<indAltoDesemp>"));
    }
}
