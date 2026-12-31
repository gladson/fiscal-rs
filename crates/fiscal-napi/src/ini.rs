//! Leitura de arquivos INI para o Node.js, pelo crate `fiscalbr-ini`.
//!
//! Cada função devolve o mesmo objeto que o montador do documento recebe. O erro do arquivo
//! vira um `Error` com `code: 'INI_INVALIDO'`, `secao`, `chave`, `linha` e `motivo`.

use fiscal_core::newtypes::{Cents, Rate4};
use fiscal_core::types::SefazEnvironment;
use fiscal_ini::{
    CancelamentoNfse, CreditoPresumidoRtc, DetalheEventoNfe, EventoNfe, IniError, ItemEventoRtc,
    LocalEntrega,
};
use napi_derive::napi;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::nfse_municipal::{NfseMunicipalCancelInput, NfseMunicipalEmitInput};
use crate::nfse_nacional::{
    NfseNacionalDps, NfseNacionalDpsGerada, NfseNacionalEvento, NfseNacionalSubstituicao,
};
use crate::retorno::{Falha, Retorno, camel, ler, para_json};

impl From<IniError> for Falha {
    fn from(e: IniError) -> Self {
        // `linha` é zero quando o problema é a falta de algo no arquivo.
        let linha = (e.linha > 0).then_some(e.linha);
        Falha::nova("INI_INVALIDO", e.to_string())
            .com("secao", e.secao)
            .com("chave", e.chave)
            .com("linha", linha)
            .com("motivo", e.motivo)
    }
}

/// Passa os nomes de campo do Rust para camelCase, em todos os níveis.
fn em_camel(valor: Value) -> Value {
    match valor {
        Value::Object(campos) => campos
            .into_iter()
            .map(|(nome, v)| (camel(&minuscula(&nome)), em_camel(v)))
            .collect(),
        Value::Array(itens) => itens.into_iter().map(em_camel).collect(),
        outro => outro,
    }
}

/// `Cnpj`, nome de variante, vira `cnpj`.
fn minuscula(nome: &str) -> String {
    let mut letras = nome.chars();
    letras
        .next()
        .map(|c| c.to_ascii_lowercase())
        .into_iter()
        .chain(letras)
        .collect()
}

/// Passa um tipo do crate para o objeto de mesmo formato do `index.d.ts`.
fn para_objeto<T: DeserializeOwned>(valor: impl Serialize) -> Result<T, Falha> {
    ler("", em_camel(para_json(valor)?))
}

// ── NF-e e NFC-e ────────────────────────────────────────────────────────────

/// Lê o INI de uma NF-e ou NFC-e e devolve a entrada de `buildInvoice`.
///
/// Chave ou seção desconhecida é erro, e cada valor do arquivo é comparado com o XML que
/// `buildInvoice` gera. O erro tem `code: 'INI_INVALIDO'`, `secao`, `chave` e `linha`.
#[napi(ts_return_type = "InvoiceBuildData")]
pub fn parse_nfe_ini(ini: String) -> Retorno<Value> {
    let executar = || para_json(fiscal_ini::parse_nfe_ini(&ini)?);
    Retorno(executar())
}

/// Lê o INI de uma NF-e ou NFC-e e devolve o XML, sem assinatura, e a chave de acesso.
#[napi(ts_return_type = "InvoiceXmlResult")]
pub fn nfe_ini_to_xml(ini: String) -> Retorno<Value> {
    let executar = || para_json(fiscal_ini::nfe_ini_to_xml(&ini)?);
    Retorno(executar())
}

/// Eventos lidos de um arquivo INI.
#[napi(object)]
pub struct NfeIniLoteEventos {
    /// Número do lote, se informado.
    pub id_lote: Option<String>,
    /// Um por seção `[EVENTO001]`, na ordem do arquivo.
    pub eventos: Vec<NfeIniEvento>,
}

/// Um evento da NF-e ou da NFC-e.
#[napi(object)]
pub struct NfeIniEvento {
    /// Chave de acesso da nota.
    pub ch_nfe: String,
    /// Código do evento, como 110111. Diz qual campo de `detalhe` está preenchido.
    pub tp_evento: u32,
    /// Sequência do evento.
    pub n_seq_evento: u32,
    /// Ambiente: 1 produção, 2 homologação.
    #[napi(ts_type = "'1' | '2'")]
    pub tp_amb: String,
    /// CPF ou CNPJ do autor.
    pub cnpj_cpf: String,
    /// Órgão de recepção, se informado.
    pub c_orgao: Option<String>,
    /// Data e hora do evento, com fuso, se informada.
    pub dh_evento: Option<String>,
    /// Dados próprios do tipo do evento.
    pub detalhe: NfeIniDetalheEvento,
}

/// Dados próprios do evento. Exatamente um campo vem preenchido.
#[napi(object)]
#[derive(Default)]
pub struct NfeIniDetalheEvento {
    /// 110111.
    pub cancelamento: Option<NfeIniEvCancelamento>,
    /// 110112.
    pub cancelamento_substituicao: Option<NfeIniEvCancelamentoSubstituicao>,
    /// 110110.
    pub carta_correcao: Option<NfeIniEvCartaCorrecao>,
    /// 210200, 210210, 210220 e 210240.
    pub manifestacao: Option<NfeIniEvManifestacao>,
    /// 110140.
    pub epec: Option<NfeIniEvEpec>,
    /// 110150.
    pub ator_interessado: Option<NfeIniEvAtorInteressado>,
    /// 110130.
    pub comprovante_entrega: Option<NfeIniEvComprovanteEntrega>,
    /// 110192.
    pub insucesso_entrega: Option<NfeIniEvInsucessoEntrega>,
    /// 110131 e 110193.
    pub cancelamento_entrega: Option<NfeIniEvCancelamentoEntrega>,
    /// 110001.
    pub cancelamento_rtc: Option<NfeIniEvCancelamentoRtc>,
    /// 112110.
    pub pagamento_integral: Option<NfeIniEvPagamentoIntegral>,
    /// 112150.
    pub previsao_entrega: Option<NfeIniEvPrevisaoEntrega>,
    /// 211128, 212110 e 212120.
    pub aceitacao: Option<NfeIniEvAceitacao>,
    /// 211110.
    pub credito_presumido: Option<NfeIniEvCreditoPresumido>,
    /// 112120, 112130, 112140, 211120, 211124, 211130, 211140 e 211150.
    pub itens: Option<NfeIniEvItens>,
}

/// Cancelamento.
#[napi(object)]
pub struct NfeIniEvCancelamento {
    /// Protocolo de autorização da nota.
    pub n_prot: String,
    /// Justificativa.
    pub x_just: String,
}

/// Cancelamento da NFC-e por substituição.
#[napi(object)]
pub struct NfeIniEvCancelamentoSubstituicao {
    /// Protocolo de autorização da nota.
    pub n_prot: String,
    /// Justificativa.
    pub x_just: String,
    /// Chave da nota substituta.
    pub ch_nfe_ref: String,
    /// Versão do aplicativo.
    pub ver_aplic: String,
}

/// Carta de correção.
#[napi(object)]
pub struct NfeIniEvCartaCorrecao {
    /// Texto da correção.
    pub x_correcao: String,
}

/// Manifestação do destinatário.
#[napi(object)]
pub struct NfeIniEvManifestacao {
    /// Justificativa, só no 210240.
    pub x_just: Option<String>,
}

/// EPEC. Dinheiro em centavos.
#[napi(object)]
pub struct NfeIniEvEpec {
    /// Código da UF do emitente.
    pub c_orgao_autor: String,
    /// Versão do aplicativo.
    pub ver_aplic: String,
    /// Emissão da nota, com fuso.
    pub dh_emi: String,
    /// Entrada (0) ou saída (1).
    #[napi(ts_type = "'0' | '1'")]
    pub tp_nf: String,
    /// Inscrição estadual do emitente.
    pub ie: String,
    /// UF do destinatário.
    pub dest_uf: String,
    /// CPF ou CNPJ do destinatário.
    pub dest_cnpj_cpf: Option<String>,
    /// Documento do destinatário estrangeiro.
    pub dest_id_estrangeiro: Option<String>,
    /// Inscrição estadual do destinatário.
    pub dest_ie: Option<String>,
    /// Total da nota, em centavos.
    pub v_nf: i64,
    /// Total do ICMS, em centavos.
    pub v_icms: i64,
    /// Total do ICMS-ST, em centavos.
    pub v_st: i64,
}

/// Ator interessado.
#[napi(object)]
pub struct NfeIniEvAtorInteressado {
    /// Quem autoriza.
    pub tp_autor: u32,
    /// Versão do aplicativo.
    pub ver_aplic: String,
    /// CPF ou CNPJ autorizado.
    pub autorizado: String,
    /// Se o autorizado pode autorizar outros: 1 sim, 0 não.
    pub tp_autorizacao: u32,
}

/// Coordenadas da entrega.
#[napi(object)]
pub struct NfeIniLocalEntrega {
    /// Latitude.
    pub lat_gps: String,
    /// Longitude.
    pub long_gps: String,
}

/// Comprovante de entrega.
#[napi(object)]
pub struct NfeIniEvComprovanteEntrega {
    /// Versão do aplicativo.
    pub ver_aplic: String,
    /// Momento da entrega, com fuso.
    pub dh_entrega: String,
    /// Documento de quem recebeu.
    pub n_doc: String,
    /// Nome de quem recebeu.
    pub x_nome: String,
    /// Coordenadas, se informadas.
    pub local: Option<NfeIniLocalEntrega>,
    /// Hash do comprovante.
    pub hash_comprovante: String,
    /// Momento do hash, com fuso.
    pub dh_hash_comprovante: String,
}

/// Insucesso na entrega.
#[napi(object)]
pub struct NfeIniEvInsucessoEntrega {
    /// Versão do aplicativo.
    pub ver_aplic: String,
    /// Momento da tentativa, com fuso.
    pub dh_tentativa_entrega: String,
    /// Número da tentativa.
    pub n_tentativa: Option<u32>,
    /// Motivo, de 1 a 4.
    pub tp_motivo: u32,
    /// Justificativa, só no motivo 4.
    pub x_just_motivo: Option<String>,
    /// Coordenadas, se informadas.
    pub local: Option<NfeIniLocalEntrega>,
    /// Hash da tentativa.
    pub hash_tentativa_entrega: String,
    /// Momento do hash, com fuso.
    pub dh_hash_tentativa_entrega: String,
}

/// Cancelamento do comprovante ou do insucesso na entrega.
#[napi(object)]
pub struct NfeIniEvCancelamentoEntrega {
    /// Versão do aplicativo.
    pub ver_aplic: String,
    /// Protocolo do evento cancelado.
    pub n_prot_evento: String,
}

/// Cancelamento de evento da reforma tributária.
#[napi(object)]
pub struct NfeIniEvCancelamentoRtc {
    /// Versão do aplicativo.
    pub ver_aplic: String,
    /// Tipo do evento cancelado.
    pub tp_evento_aut: String,
    /// Protocolo do evento cancelado.
    pub n_prot_evento: String,
}

/// Pagamento integral.
#[napi(object)]
pub struct NfeIniEvPagamentoIntegral {
    /// Versão do aplicativo.
    pub ver_aplic: String,
}

/// Data prevista de entrega.
#[napi(object)]
pub struct NfeIniEvPrevisaoEntrega {
    /// Versão do aplicativo.
    pub ver_aplic: String,
    /// Nova data, AAAA-MM-DD.
    pub d_prev_entrega: String,
}

/// Aceite de débito ou de transferência de crédito.
#[napi(object)]
pub struct NfeIniEvAceitacao {
    /// Versão do aplicativo.
    pub ver_aplic: String,
    /// 1 aceita, 0 recusa.
    pub ind_aceitacao: u32,
}

/// Apropriação de crédito presumido.
#[napi(object)]
pub struct NfeIniEvCreditoPresumido {
    /// Versão do aplicativo.
    pub ver_aplic: String,
    /// Itens da nota.
    pub itens: Vec<NfeIniItemCreditoPresumido>,
}

/// Item do crédito presumido.
#[napi(object)]
pub struct NfeIniItemCreditoPresumido {
    /// Número do item na nota.
    pub n_item: u32,
    /// Base de cálculo, em centavos.
    pub v_bc: i64,
    /// Crédito do IBS.
    pub g_ibs: Option<NfeIniCreditoPresumido>,
    /// Crédito da CBS.
    pub g_cbs: Option<NfeIniCreditoPresumido>,
}

/// Crédito presumido do IBS ou da CBS.
#[napi(object)]
pub struct NfeIniCreditoPresumido {
    /// Código do crédito.
    pub c_cred_pres: String,
    /// Percentual com quatro casas: `'1.2500'` é 1,25%.
    pub p_cred_pres: String,
    /// Valor, em centavos.
    pub v_cred_pres: i64,
}

/// Evento da reforma tributária com itens da nota.
#[napi(object)]
pub struct NfeIniEvItens {
    /// Versão do aplicativo.
    pub ver_aplic: String,
    /// Autor, só no 211120.
    pub tp_autor: Option<u32>,
    /// Itens da nota.
    pub itens: Vec<NfeIniItemRtc>,
}

/// Item de um evento da reforma tributária. Dinheiro em centavos.
#[napi(object)]
pub struct NfeIniItemRtc {
    /// Número do item na nota.
    pub n_item: u32,
    /// IBS do item. No 211150, o crédito.
    pub v_ibs: i64,
    /// CBS do item. No 211150, o crédito.
    pub v_cbs: i64,
    /// Quantidade do controle de estoque, com quatro casas.
    pub quantidade: Option<String>,
    /// Unidade do controle de estoque.
    pub unidade: Option<String>,
    /// IBS do controle de estoque, só no 112130.
    pub v_ibs_estoque: Option<i64>,
    /// CBS do controle de estoque, só no 112130.
    pub v_cbs_estoque: Option<i64>,
    /// Chave do documento referenciado, só no 211120.
    pub chave_acesso: Option<String>,
    /// Item do documento referenciado, só no 211120.
    pub n_item_referenciado: Option<u32>,
}

/// Lê o INI de eventos da NF-e: cancelamento, carta de correção, manifestação, EPEC, entrega e
/// os da reforma tributária.
#[napi(ts_return_type = "NfeIniLoteEventos")]
pub fn parse_nfe_evento_ini(ini: String) -> Retorno<NfeIniLoteEventos> {
    let executar = || {
        let lote = fiscal_ini::parse_nfe_evento_ini(&ini)?;
        Ok(NfeIniLoteEventos {
            id_lote: lote.id_lote,
            eventos: lote
                .eventos
                .into_iter()
                .map(evento_da_nfe)
                .collect::<Result<_, Falha>>()?,
        })
    };
    Retorno(executar())
}

fn evento_da_nfe(e: EventoNfe) -> Result<NfeIniEvento, Falha> {
    let producao = e.ambiente == SefazEnvironment::Production;
    Ok(NfeIniEvento {
        ch_nfe: e.ch_nfe,
        tp_evento: e.tp_evento,
        n_seq_evento: e.n_seq_evento,
        tp_amb: if producao { "1" } else { "2" }.to_owned(),
        cnpj_cpf: e.cnpj_cpf,
        c_orgao: e.c_orgao,
        dh_evento: e.dh_evento.map(|d| d.format_seconds()),
        detalhe: detalhe_da_nfe(e.detalhe)?,
    })
}

fn detalhe_da_nfe(detalhe: DetalheEventoNfe) -> Result<NfeIniDetalheEvento, Falha> {
    use DetalheEventoNfe as D;
    let mut d = NfeIniDetalheEvento::default();
    match detalhe {
        D::Cancelamento { n_prot, x_just } => {
            d.cancelamento = Some(NfeIniEvCancelamento { n_prot, x_just });
        }
        D::CancelamentoSubstituicao {
            n_prot,
            x_just,
            ch_nfe_ref,
            ver_aplic,
        } => {
            d.cancelamento_substituicao = Some(NfeIniEvCancelamentoSubstituicao {
                n_prot,
                x_just,
                ch_nfe_ref,
                ver_aplic,
            });
        }
        D::CartaCorrecao { x_correcao } => {
            d.carta_correcao = Some(NfeIniEvCartaCorrecao { x_correcao });
        }
        D::Manifestacao { x_just } => {
            d.manifestacao = Some(NfeIniEvManifestacao { x_just });
        }
        D::Epec(e) => {
            d.epec = Some(NfeIniEvEpec {
                c_orgao_autor: e.c_orgao_autor,
                ver_aplic: e.ver_aplic,
                dh_emi: e.dh_emi.format_seconds(),
                tp_nf: e.tp_nf,
                ie: e.ie,
                dest_uf: e.dest_uf,
                dest_cnpj_cpf: e.dest_cnpj_cpf,
                dest_id_estrangeiro: e.dest_id_estrangeiro,
                dest_ie: e.dest_ie,
                v_nf: e.v_nf.0,
                v_icms: e.v_icms.0,
                v_st: e.v_st.0,
            });
        }
        D::AtorInteressado {
            tp_autor,
            ver_aplic,
            autorizado,
            tp_autorizacao,
        } => {
            d.ator_interessado = Some(NfeIniEvAtorInteressado {
                tp_autor: tp_autor.into(),
                ver_aplic,
                autorizado,
                tp_autorizacao: tp_autorizacao.into(),
            });
        }
        D::ComprovanteEntrega {
            ver_aplic,
            dh_entrega,
            n_doc,
            x_nome,
            local,
            hash_comprovante,
            dh_hash_comprovante,
        } => {
            d.comprovante_entrega = Some(NfeIniEvComprovanteEntrega {
                ver_aplic,
                dh_entrega: dh_entrega.format_seconds(),
                n_doc,
                x_nome,
                local: local.map(coordenadas),
                hash_comprovante,
                dh_hash_comprovante: dh_hash_comprovante.format_seconds(),
            });
        }
        D::InsucessoEntrega {
            ver_aplic,
            dh_tentativa_entrega,
            n_tentativa,
            tp_motivo,
            x_just_motivo,
            local,
            hash_tentativa_entrega,
            dh_hash_tentativa_entrega,
        } => {
            d.insucesso_entrega = Some(NfeIniEvInsucessoEntrega {
                ver_aplic,
                dh_tentativa_entrega: dh_tentativa_entrega.format_seconds(),
                n_tentativa,
                tp_motivo: tp_motivo.into(),
                x_just_motivo,
                local: local.map(coordenadas),
                hash_tentativa_entrega,
                dh_hash_tentativa_entrega: dh_hash_tentativa_entrega.format_seconds(),
            });
        }
        D::CancelamentoEntrega {
            ver_aplic,
            n_prot_evento,
        } => {
            d.cancelamento_entrega = Some(NfeIniEvCancelamentoEntrega {
                ver_aplic,
                n_prot_evento,
            });
        }
        D::CancelamentoRtc {
            ver_aplic,
            tp_evento_aut,
            n_prot_evento,
        } => {
            d.cancelamento_rtc = Some(NfeIniEvCancelamentoRtc {
                ver_aplic,
                tp_evento_aut,
                n_prot_evento,
            });
        }
        D::PagamentoIntegral { ver_aplic } => {
            d.pagamento_integral = Some(NfeIniEvPagamentoIntegral { ver_aplic });
        }
        D::PrevisaoEntrega {
            ver_aplic,
            d_prev_entrega,
        } => {
            d.previsao_entrega = Some(NfeIniEvPrevisaoEntrega {
                ver_aplic,
                d_prev_entrega,
            });
        }
        D::Aceitacao {
            ver_aplic,
            ind_aceitacao,
        } => {
            d.aceitacao = Some(NfeIniEvAceitacao {
                ver_aplic,
                ind_aceitacao: ind_aceitacao.into(),
            });
        }
        D::CreditoPresumido { ver_aplic, itens } => {
            d.credito_presumido = Some(NfeIniEvCreditoPresumido {
                ver_aplic,
                itens: itens.into_iter().map(item_do_credito).collect(),
            });
        }
        D::Itens {
            ver_aplic,
            tp_autor,
            itens,
        } => {
            d.itens = Some(NfeIniEvItens {
                ver_aplic,
                tp_autor: tp_autor.map(Into::into),
                itens: itens.into_iter().map(item_rtc).collect(),
            });
        }
        // O enum do crate pode ganhar eventos antes deste binding.
        _ => return Err(Falha::entrada("tpEvento", "evento sem suporte no binding")),
    }
    Ok(d)
}

fn coordenadas(l: LocalEntrega) -> NfeIniLocalEntrega {
    NfeIniLocalEntrega {
        lat_gps: l.lat_gps,
        long_gps: l.long_gps,
    }
}

fn item_do_credito(i: CreditoPresumidoRtc) -> NfeIniItemCreditoPresumido {
    let credito = |(c_cred_pres, taxa, valor): (String, Rate4, Cents)| NfeIniCreditoPresumido {
        c_cred_pres,
        p_cred_pres: taxa.to_string(),
        v_cred_pres: valor.0,
    };
    NfeIniItemCreditoPresumido {
        n_item: i.n_item,
        v_bc: i.v_bc.0,
        g_ibs: i.ibs.map(credito),
        g_cbs: i.cbs.map(credito),
    }
}

fn item_rtc(i: ItemEventoRtc) -> NfeIniItemRtc {
    NfeIniItemRtc {
        n_item: i.n_item,
        v_ibs: i.v_ibs.0,
        v_cbs: i.v_cbs.0,
        quantidade: i.quantidade,
        unidade: i.unidade,
        v_ibs_estoque: i.v_ibs_estoque.map(|v| v.0),
        v_cbs_estoque: i.v_cbs_estoque.map(|v| v.0),
        chave_acesso: i.chave_acesso,
        n_item_referenciado: i.n_item_referenciado,
    }
}

// ── MDF-e ───────────────────────────────────────────────────────────────────

/// Lê o INI de um MDF-e e devolve a entrada de `buildMdfeXml`, em camelCase.
#[napi(ts_return_type = "Record<string, unknown>")]
pub fn parse_mdfe_ini(ini: String) -> Retorno<Value> {
    let executar = || Ok(em_camel(para_json(fiscal_ini::parse_mdfe_ini(&ini)?)?));
    Retorno(executar())
}

/// Lê o INI de um MDF-e e devolve o XML, sem assinatura.
#[napi(ts_return_type = "string")]
pub fn mdfe_ini_to_xml(ini: String) -> Retorno<String> {
    Retorno(fiscal_ini::mdfe_ini_to_xml(&ini).map_err(Falha::from))
}

/// Lê o INI de um dos sete eventos do MDF-e e devolve a entrada de `buildMdfeEventXml`.
#[napi(
    ts_return_type = "{ header: MdfeEventoHeaderInput; detalhe: ({ tipo: 'cancelamento' } & MdfeEvCancInput) | ({ tipo: 'encerramento' } & MdfeEvEncInput) | ({ tipo: 'inclusao_condutor' } & MdfeEvIncCondutorInput) | ({ tipo: 'inclusao_dfe' } & MdfeEvIncDfeInput) | ({ tipo: 'pagamento_operacao' } & MdfeEvPagtoOperInput) | ({ tipo: 'confirmacao_servico' } & MdfeEvConfirmaServInput) | ({ tipo: 'alteracao_pagamento' } & MdfeEvAlteracaoPagtoInput) }"
)]
pub fn parse_mdfe_evento_ini(ini: String) -> Retorno<Value> {
    let executar = || {
        Ok(em_camel(para_json(fiscal_ini::parse_mdfe_evento_ini(
            &ini,
        )?)?))
    };
    Retorno(executar())
}

// ── NFS-e ───────────────────────────────────────────────────────────────────

/// DPS lida de um arquivo INI, com os dois argumentos de `buildNfseNacionalDpsXml`.
///
/// @experimental
#[napi(object)]
pub struct NfseNacionalIni {
    /// Dados da DPS.
    pub dps: NfseNacionalDps,
    /// Nota substituída, quando o arquivo tem `[NFSeSubstituicao]`.
    pub substituicao: Option<NfseNacionalSubstituicao>,
}

/// Lê o INI de uma DPS do padrão nacional 1.02.
///
/// @experimental Não validado no Sistema Nacional.
#[napi(ts_return_type = "NfseNacionalIni")]
pub fn parse_nfse_nacional_ini(ini: String) -> Retorno<NfseNacionalIni> {
    let executar = || {
        let lido = fiscal_ini::parse_nfse_nacional_ini(&ini)?;
        Ok(NfseNacionalIni {
            dps: para_objeto(lido.dps)?,
            substituicao: lido.substituicao.map(para_objeto).transpose()?,
        })
    };
    Retorno(executar())
}

/// Lê o INI de uma DPS e devolve o XML, sem assinatura, e o identificador dela.
///
/// @experimental Não validado no Sistema Nacional.
#[napi(ts_return_type = "NfseNacionalDpsGerada")]
pub fn nfse_nacional_ini_to_xml(ini: String) -> Retorno<NfseNacionalDpsGerada> {
    let executar = || {
        let gerado = fiscal_ini::nfse_nacional_ini_to_xml(&ini)?;
        Ok(NfseNacionalDpsGerada {
            xml: gerado.xml,
            id: gerado.id,
        })
    };
    Retorno(executar())
}

/// Lê o INI de um RPS e devolve a entrada de emissão do `NfseMunicipalClient`.
#[napi(ts_return_type = "NfseMunicipalEmitInput")]
pub fn parse_nfse_municipal_ini(ini: String) -> Retorno<NfseMunicipalEmitInput> {
    let executar = || para_objeto(fiscal_ini::parse_nfse_municipal_ini(&ini)?);
    Retorno(executar())
}

/// Cancelamento de NFS-e lido de um arquivo INI. Exatamente um campo vem preenchido.
#[napi(object)]
#[derive(Default)]
pub struct NfseCancelamentoIni {
    /// Arquivo sem `ChaveNFSe`: cancelamento no provedor do município.
    pub municipal: Option<NfseMunicipalCancelamentoIni>,
    /// Arquivo com `ChaveNFSe`: entrada de `buildNfseNacionalEventoXml`.
    pub nacional: Option<NfseNacionalEvento>,
}

/// Cancelamento municipal lido de um arquivo INI.
#[napi(object)]
pub struct NfseMunicipalCancelamentoIni {
    /// Código IBGE do município, se informado.
    pub c_mun: Option<String>,
    /// Entrada de cancelamento do `NfseMunicipalClient`.
    pub dados: NfseMunicipalCancelInput,
}

/// Lê o INI de cancelamento de NFS-e. `ChaveNFSe`, com 50 dígitos, indica o padrão nacional.
#[napi(ts_return_type = "NfseCancelamentoIni")]
pub fn parse_nfse_cancelamento_ini(ini: String) -> Retorno<NfseCancelamentoIni> {
    let executar = || {
        let mut saida = NfseCancelamentoIni::default();
        match fiscal_ini::parse_nfse_cancelamento_ini(&ini)? {
            CancelamentoNfse::Municipal { dados, c_mun } => {
                saida.municipal = Some(NfseMunicipalCancelamentoIni {
                    c_mun,
                    dados: para_objeto(dados)?,
                });
            }
            CancelamentoNfse::Nacional(evento) => saida.nacional = Some(para_objeto(evento)?),
            _ => return Err(Falha::entrada("", "cancelamento sem suporte no binding")),
        }
        Ok(saida)
    };
    Retorno(executar())
}
