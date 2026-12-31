//! INI de eventos da NF-e e da NFC-e.
//!
//! O `fiscalbr-sefaz` monta os eventos com funções que recebem valores soltos, sem um tipo
//! de entrada. Os tipos daqui levam exatamente esses valores, já conferidos, com dinheiro em
//! centavos.

use fiscal_core::newtypes::{Cents, Rate4};
use fiscal_core::state_codes::get_state_by_code;
use fiscal_core::types::SefazEnvironment;
use fiscal_core::{FiscalDateTime, FiscalOffset};

use crate::IniError;
use crate::parser::{Documento, Secao, fuso_da_uf};

/// Eventos de um arquivo, na ordem em que aparecem.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct LoteEventosNfe {
    /// `idLote` de `[EVENTO]`.
    pub id_lote: Option<String>,
    /// Um por seção `[EVENTO001]`.
    pub eventos: Vec<EventoNfe>,
}

/// Um evento e os dados comuns a todos os tipos.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct EventoNfe {
    /// Chave de acesso da nota (`chNFe`).
    pub ch_nfe: String,
    /// Código do evento (`tpEvento`).
    pub tp_evento: u32,
    /// Sequência do evento (`nSeqEvento`).
    pub n_seq_evento: u32,
    /// Ambiente (`tpAmb`).
    pub ambiente: SefazEnvironment,
    /// CPF ou CNPJ do autor (`CNPJCPF`).
    pub cnpj_cpf: String,
    /// Órgão de recepção (`cOrgao`), se informado. Os montadores oficiais escolhem o órgão
    /// pelo tipo do evento.
    pub c_orgao: Option<String>,
    /// Momento do evento (`dhEvento`), se informado. Os montadores oficiais usam a hora do
    /// envio.
    pub dh_evento: Option<FiscalDateTime>,
    /// Dados próprios do tipo do evento.
    pub detalhe: DetalheEventoNfe,
}

/// Dados próprios de cada tipo de evento.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum DetalheEventoNfe {
    /// 110111: cancelamento.
    Cancelamento {
        /// Protocolo de autorização da nota.
        n_prot: String,
        /// Justificativa.
        x_just: String,
    },
    /// 110112: cancelamento por substituição da NFC-e.
    CancelamentoSubstituicao {
        /// Protocolo de autorização da nota.
        n_prot: String,
        /// Justificativa.
        x_just: String,
        /// Chave da nota substituta (`chNFeRef`).
        ch_nfe_ref: String,
        /// Versão do aplicativo.
        ver_aplic: String,
    },
    /// 110110: carta de correção.
    CartaCorrecao {
        /// Texto da correção.
        x_correcao: String,
    },
    /// 210200, 210210, 210220 e 210240: manifestação do destinatário.
    Manifestacao {
        /// Justificativa, obrigatória no 210240.
        x_just: Option<String>,
    },
    /// 110140: EPEC.
    Epec(EpecNfe),
    /// 110150: ator interessado.
    AtorInteressado {
        /// Quem autoriza (`tpAutor`).
        tp_autor: u8,
        /// Versão do aplicativo.
        ver_aplic: String,
        /// CPF ou CNPJ autorizado.
        autorizado: String,
        /// Se o autorizado pode autorizar outros (`tpAutorizacao`).
        tp_autorizacao: u8,
    },
    /// 110130: comprovante de entrega.
    ComprovanteEntrega {
        /// Versão do aplicativo.
        ver_aplic: String,
        /// Momento da entrega.
        dh_entrega: FiscalDateTime,
        /// Documento de quem recebeu.
        n_doc: String,
        /// Nome de quem recebeu.
        x_nome: String,
        /// Coordenadas, se informadas.
        local: Option<LocalEntrega>,
        /// Hash do comprovante.
        hash_comprovante: String,
        /// Momento do hash.
        dh_hash_comprovante: FiscalDateTime,
    },
    /// 110192: insucesso na entrega.
    InsucessoEntrega {
        /// Versão do aplicativo.
        ver_aplic: String,
        /// Momento da tentativa.
        dh_tentativa_entrega: FiscalDateTime,
        /// Número da tentativa.
        n_tentativa: Option<u32>,
        /// Motivo, de 1 a 4.
        tp_motivo: u8,
        /// Justificativa, só no motivo 4.
        x_just_motivo: Option<String>,
        /// Coordenadas, se informadas.
        local: Option<LocalEntrega>,
        /// Hash da tentativa.
        hash_tentativa_entrega: String,
        /// Momento do hash.
        dh_hash_tentativa_entrega: FiscalDateTime,
    },
    /// 110131 e 110193: cancelamento do comprovante ou do insucesso.
    CancelamentoEntrega {
        /// Versão do aplicativo.
        ver_aplic: String,
        /// Protocolo do evento cancelado (`nProtEvento`).
        n_prot_evento: String,
    },
    /// 110001: cancelamento de evento da reforma tributária.
    CancelamentoRtc {
        /// Versão do aplicativo.
        ver_aplic: String,
        /// Tipo do evento cancelado (`tpEventoAut`).
        tp_evento_aut: String,
        /// Protocolo do evento cancelado.
        n_prot_evento: String,
    },
    /// 112110: pagamento integral.
    PagamentoIntegral {
        /// Versão do aplicativo.
        ver_aplic: String,
    },
    /// 112150: data prevista de entrega.
    PrevisaoEntrega {
        /// Versão do aplicativo.
        ver_aplic: String,
        /// Nova data, `AAAA-MM-DD`.
        d_prev_entrega: String,
    },
    /// 211128, 212110 e 212120: aceite de débito e de transferência de crédito.
    Aceitacao {
        /// Versão do aplicativo.
        ver_aplic: String,
        /// `1` aceita, `0` recusa.
        ind_aceitacao: u8,
    },
    /// 211110: apropriação de crédito presumido.
    CreditoPresumido {
        /// Versão do aplicativo.
        ver_aplic: String,
        /// Itens (`[gCredPres001]`).
        itens: Vec<CreditoPresumidoRtc>,
    },
    /// 112120, 112130, 112140, 211120, 211124, 211130, 211140 e 211150: eventos por item.
    Itens {
        /// Versão do aplicativo.
        ver_aplic: String,
        /// Autor, só no 211120.
        tp_autor: Option<u8>,
        /// Itens do evento.
        itens: Vec<ItemEventoRtc>,
    },
}

/// Dados do EPEC (110140).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct EpecNfe {
    /// Código da UF do emitente (`cOrgaoAutor`).
    pub c_orgao_autor: String,
    /// Versão do aplicativo.
    pub ver_aplic: String,
    /// Emissão da nota.
    pub dh_emi: FiscalDateTime,
    /// Entrada (`0`) ou saída (`1`).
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
    /// Total da nota.
    pub v_nf: Cents,
    /// Total do ICMS.
    pub v_icms: Cents,
    /// Total do ICMS-ST.
    pub v_st: Cents,
}

/// Coordenadas da entrega.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct LocalEntrega {
    /// `latGPS`.
    pub lat_gps: String,
    /// `longGPS`.
    pub long_gps: String,
}

/// Item de um evento da reforma tributária.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ItemEventoRtc {
    /// Número do item na nota (`nItem`). Sem a chave, vale o índice da seção.
    pub n_item: u32,
    /// IBS do item. No 211150, o crédito (`vCredIBS`).
    pub v_ibs: Cents,
    /// CBS do item. No 211150, o crédito (`vCredCBS`).
    pub v_cbs: Cents,
    /// Quantidade do controle de estoque, com quatro casas.
    pub quantidade: Option<String>,
    /// Unidade do controle de estoque.
    pub unidade: Option<String>,
    /// IBS do controle de estoque, só no 112130.
    pub v_ibs_estoque: Option<Cents>,
    /// CBS do controle de estoque, só no 112130.
    pub v_cbs_estoque: Option<Cents>,
    /// Chave do documento referenciado, só no 211120.
    pub chave_acesso: Option<String>,
    /// Item do documento referenciado, só no 211120.
    pub n_item_referenciado: Option<u32>,
}

/// Item do evento 211110.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CreditoPresumidoRtc {
    /// Número do item na nota.
    pub n_item: u32,
    /// Base de cálculo.
    pub v_bc: Cents,
    /// Crédito do IBS: código, percentual e valor.
    pub ibs: Option<(String, Rate4, Cents)>,
    /// Crédito da CBS: código, percentual e valor.
    pub cbs: Option<(String, Rate4, Cents)>,
}

/// Uma seção `[EVENTO001]` e como achar as seções que a completam.
struct Evento<'d> {
    doc: &'d Documento,
    secao: &'d Secao,
    indice: u32,
    unico: bool,
    fuso: FiscalOffset,
}

/// Lê o INI de eventos da NF-e: `[EVENTO]` com o lote e uma seção `[EVENTO001]` por evento.
///
/// As seções de item levam o índice do evento e o do item (`[gConsumo001002]`). Com um só
/// evento no arquivo, o índice do evento pode ficar de fora (`[gConsumo002]`).
///
/// # Errors
///
/// Devolve [`IniError`] para erro de sintaxe, tipo de evento sem suporte, seção ou chave não
/// reconhecida e valor inválido ou ausente.
pub fn parse_nfe_evento_ini(texto: &str) -> Result<LoteEventosNfe, IniError> {
    let doc = Documento::ler(texto)?;
    let lote = doc.secao("EVENTO");
    let secoes = doc.indexadas("EVENTO", &[])?;
    if secoes.is_empty() {
        return Err(IniError::da_secao(
            "EVENTO001",
            0,
            "seção obrigatória ausente",
        ));
    }
    if let Some((_, s)) = secoes.get(20) {
        return Err(s.erro("o lote aceita no máximo 20 eventos"));
    }
    let unico = secoes.len() == 1;
    let mut eventos = Vec::with_capacity(secoes.len());
    for (indice, secao) in secoes {
        eventos.push(ler_evento(&doc, lote, secao, indice, unico)?);
    }
    let id_lote = lote.and_then(|s| s.texto("idLote"));
    doc.conferir_uso()?;
    Ok(LoteEventosNfe { id_lote, eventos })
}

fn ler_evento(
    doc: &Documento,
    lote: Option<&Secao>,
    s: &Secao,
    indice: u32,
    unico: bool,
) -> Result<EventoNfe, IniError> {
    s.codigo("versaoEvento", &["1.00"])?;
    let ch_nfe = s.exigir("chNFe", s.chave_acesso("chNFe")?)?;
    let uf = get_state_by_code(&ch_nfe[..2])
        .map_err(|_| s.erro_em("chNFe", "a chave de acesso não começa com código de UF"))?;
    let e = Evento {
        doc,
        secao: s,
        indice,
        unico,
        fuso: fuso_da_uf(uf),
    };
    let tp_evento: u32 = s.exigir("tpEvento", s.inteiro("tpEvento")?)?;
    let ambiente = |s: &Secao| s.codigo("tpAmb", &["1", "2"]);
    let do_lote = lote.map(ambiente).transpose()?.flatten();
    let ambiente = match s.exigir("tpAmb", ambiente(s)?.or(do_lote))?.as_str() {
        "1" => SefazEnvironment::Production,
        _ => SefazEnvironment::Homologation,
    };
    let n_seq_evento = s.inteiro("nSeqEvento")?.unwrap_or(1);
    if tp_evento == 110_140 && n_seq_evento != 1 {
        return Err(s.erro_em("nSeqEvento", "o EPEC só aceita a sequência 1"));
    }
    Ok(EventoNfe {
        tp_evento,
        n_seq_evento,
        ambiente,
        cnpj_cpf: s.exigir("CNPJCPF", s.cpf_cnpj("CNPJCPF")?)?,
        c_orgao: s.texto("cOrgao"),
        dh_evento: s.data_hora("dhEvento", e.fuso)?,
        detalhe: ler_detalhe(&e, tp_evento, &ch_nfe[..2])?,
        ch_nfe,
    })
}

/// Texto com o tamanho que o leiaute aceita.
fn com_tamanho(s: &Secao, chave: &str, maximo: usize) -> Result<Option<String>, IniError> {
    s.ler(chave, |v| {
        if (15..=maximo).contains(&v.chars().count()) {
            Ok(v.to_owned())
        } else {
            Err(format!("o texto deve ter de 15 a {maximo} caracteres"))
        }
    })
}

fn ler_detalhe(e: &Evento<'_>, tipo: u32, c_uf: &str) -> Result<DetalheEventoNfe, IniError> {
    let s = e.secao;
    let justificativa = || s.exigir("xJust", com_tamanho(s, "xJust", 255)?);
    let ver_aplic = || s.exige_texto("verAplic");
    let detalhe = match tipo {
        110_110 => DetalheEventoNfe::CartaCorrecao {
            x_correcao: s.exigir("xCorrecao", com_tamanho(s, "xCorrecao", 1000)?)?,
        },
        110_111 => DetalheEventoNfe::Cancelamento {
            n_prot: s.exige_texto("nProt")?,
            x_just: justificativa()?,
        },
        110_112 => DetalheEventoNfe::CancelamentoSubstituicao {
            n_prot: s.exige_texto("nProt")?,
            x_just: justificativa()?,
            ch_nfe_ref: s.exigir("chNFeRef", s.chave_acesso("chNFeRef")?)?,
            ver_aplic: ver_aplic()?,
        },
        210_200 | 210_210 | 210_220 => DetalheEventoNfe::Manifestacao { x_just: None },
        210_240 => DetalheEventoNfe::Manifestacao {
            x_just: Some(justificativa()?),
        },
        110_140 => DetalheEventoNfe::Epec(ler_epec(e, c_uf)?),
        110_150 => DetalheEventoNfe::AtorInteressado {
            tp_autor: s.exigir("tpAutor", s.inteiro("tpAutor")?)?,
            ver_aplic: ver_aplic()?,
            autorizado: match e.complemento("autXML")? {
                Some(a) => a.exigir("CNPJCPF", a.cpf_cnpj("CNPJCPF")?)?,
                None => return Err(s.erro("falta a seção [autXML] com o CNPJCPF autorizado")),
            },
            tp_autorizacao: s
                .exigir("tpAutorizacao", s.codigo("tpAutorizacao", &["0", "1"])?)
                .map(|v| u8::from(v == "1"))?,
        },
        110_130 => DetalheEventoNfe::ComprovanteEntrega {
            ver_aplic: ver_aplic()?,
            dh_entrega: s.exige_data_hora("dhEntrega", e.fuso)?,
            n_doc: s.exige_texto("nDoc")?,
            x_nome: s.exige_texto("xNome")?,
            local: ler_local(s)?,
            hash_comprovante: s.exige_texto("hashComprovante")?,
            dh_hash_comprovante: s.exige_data_hora("dhHashComprovante", e.fuso)?,
        },
        110_192 => ler_insucesso(e)?,
        110_131 | 110_193 => DetalheEventoNfe::CancelamentoEntrega {
            ver_aplic: ver_aplic()?,
            n_prot_evento: s.exige_texto("nProtEvento")?,
        },
        110_001 => DetalheEventoNfe::CancelamentoRtc {
            ver_aplic: ver_aplic()?,
            tp_evento_aut: s.exige_texto("tpEventoAut")?,
            n_prot_evento: s.exige_texto("nProtEvento")?,
        },
        112_110 => {
            // O leiaute só tem o valor 1.
            s.exigir("indQuitacao", s.codigo("indQuitacao", &["1"])?)?;
            DetalheEventoNfe::PagamentoIntegral {
                ver_aplic: ver_aplic()?,
            }
        }
        112_150 => DetalheEventoNfe::PrevisaoEntrega {
            ver_aplic: ver_aplic()?,
            d_prev_entrega: s.exige_data("dPrevEntrega")?,
        },
        211_128 | 212_110 | 212_120 => DetalheEventoNfe::Aceitacao {
            ver_aplic: ver_aplic()?,
            ind_aceitacao: s
                .exigir("indAceitacao", s.codigo("indAceitacao", &["0", "1"])?)
                .map(|v| u8::from(v == "1"))?,
        },
        211_110 => DetalheEventoNfe::CreditoPresumido {
            ver_aplic: ver_aplic()?,
            itens: ler_creditos(e)?,
        },
        _ => ler_itens(e, tipo)?,
    };
    Ok(detalhe)
}

fn ler_local(s: &Secao) -> Result<Option<LocalEntrega>, IniError> {
    match (s.texto("latGPS"), s.texto("longGPS")) {
        (Some(lat_gps), Some(long_gps)) => Ok(Some(LocalEntrega { lat_gps, long_gps })),
        (None, None) => Ok(None),
        _ => Err(s.erro("latGPS e longGPS precisam vir juntos")),
    }
}

fn ler_insucesso(e: &Evento<'_>) -> Result<DetalheEventoNfe, IniError> {
    let s = e.secao;
    let motivo = s.exigir("tpMotivo", s.codigo("tpMotivo", &["1", "2", "3", "4"])?)?;
    let x_just_motivo = s.texto("xJustMotivo");
    if (motivo == "4") != x_just_motivo.is_some() {
        let texto = "a justificativa é obrigatória no motivo 4 e não existe nos demais";
        return Err(s.erro_em("xJustMotivo", texto));
    }
    Ok(DetalheEventoNfe::InsucessoEntrega {
        ver_aplic: s.exige_texto("verAplic")?,
        dh_tentativa_entrega: s.exige_data_hora("dhTentativaEntrega", e.fuso)?,
        n_tentativa: s.inteiro("nTentativa")?,
        tp_motivo: motivo.as_bytes()[0] - b'0',
        x_just_motivo,
        local: ler_local(s)?,
        hash_tentativa_entrega: s.exige_texto("hashTentativaEntrega")?,
        dh_hash_tentativa_entrega: s.exige_data_hora("dhHashTentativaEntrega", e.fuso)?,
    })
}

fn ler_epec(e: &Evento<'_>, c_uf: &str) -> Result<EpecNfe, IniError> {
    let s = e.secao;
    let Some(dest) = e.complemento("DEST")? else {
        return Err(s.erro("falta a seção [DEST] com o destinatário do EPEC"));
    };
    let dest_cnpj_cpf = dest.cpf_cnpj("CNPJCPF")?;
    let dest_id_estrangeiro = dest.texto("idEstrangeiro");
    if dest_cnpj_cpf.is_some() == dest_id_estrangeiro.is_some() {
        return Err(dest.erro("informe um só entre CNPJCPF e idEstrangeiro"));
    }
    if s.texto("tpAutor").is_some_and(|t| t != "1") {
        return Err(s.erro_em("tpAutor", "o autor do EPEC é sempre 1"));
    }
    Ok(EpecNfe {
        c_orgao_autor: s.texto("cOrgaoAutor").unwrap_or_else(|| c_uf.to_owned()),
        ver_aplic: s.exige_texto("verAplic")?,
        dh_emi: s.exige_data_hora("dhEmi", e.fuso)?,
        tp_nf: s.exigir("tpNF", s.codigo("tpNF", &["0", "1"])?)?,
        ie: s.exigir("IE", s.compacto("IE"))?,
        dest_uf: dest.exige_texto("UF")?,
        dest_cnpj_cpf,
        dest_id_estrangeiro,
        dest_ie: dest.compacto("IE"),
        v_nf: dest.exige_centavos("vNF")?,
        v_icms: dest.exige_centavos("vICMS")?,
        v_st: dest.exige_centavos("vST")?,
    })
}

impl<'d> Evento<'d> {
    /// Seção única do evento: `[DEST001]`, ou `[DEST]` com um só evento no arquivo.
    fn complemento(&self, nome: &str) -> Result<Option<&'d Secao>, IniError> {
        let indexada = self.doc.do_indice(nome, &[self.indice])?;
        Ok(indexada.or_else(|| self.unico.then(|| self.doc.secao(nome)).flatten()))
    }

    /// Itens do evento, cada um com os índices usados no nome da seção.
    fn itens(&self, nome: &str) -> Result<Vec<(Vec<u32>, &'d Secao)>, IniError> {
        let mut achados: Vec<_> = self
            .doc
            .indexadas(nome, &[self.indice])?
            .into_iter()
            .map(|(i, s)| (vec![self.indice, i], s))
            .collect();
        if achados.is_empty() && self.unico {
            let simples = self.doc.indexadas(nome, &[])?;
            achados = simples.into_iter().map(|(i, s)| (vec![i], s)).collect();
        }
        if achados.is_empty() {
            let motivo = format!("o evento precisa de ao menos uma seção [{nome}001]");
            return Err(self.secao.erro(motivo));
        }
        if let Some((_, s)) = achados.get(990) {
            return Err(s.erro("o evento aceita no máximo 990 itens"));
        }
        Ok(achados)
    }
}

/// Número do item na nota: a chave `nItem` ou, sem ela, o índice da seção.
fn numero_do_item(s: &Secao, indices: &[u32]) -> Result<u32, IniError> {
    let n = match s.inteiro("nItem")? {
        Some(n) => n,
        None => indices.last().copied().unwrap_or_default(),
    };
    if (1..=990).contains(&n) {
        Ok(n)
    } else {
        Err(s.erro_em("nItem", "o número do item vai de 1 a 990"))
    }
}

fn ler_creditos(e: &Evento<'_>) -> Result<Vec<CreditoPresumidoRtc>, IniError> {
    let credito = |nome, indices: &[u32]| -> Result<_, IniError> {
        let Some(s) = e.doc.do_indice(nome, indices)?.filter(|s| !s.vazia()) else {
            return Ok(None);
        };
        Ok(Some((
            s.exige_texto("cCredPres")?,
            s.exigir("pCredPres", s.taxa4("pCredPres")?)?,
            s.exige_centavos("vCredPres")?,
        )))
    };
    e.itens("gCredPres")?
        .into_iter()
        .map(|(indices, s)| {
            let item = CreditoPresumidoRtc {
                n_item: numero_do_item(s, &indices)?,
                v_bc: s.exige_centavos("vBC")?,
                ibs: credito("gIBS", &indices)?,
                cbs: credito("gCBS", &indices)?,
            };
            if item.ibs.is_none() && item.cbs.is_none() {
                return Err(s.erro("falta o crédito em [gIBS001] ou [gCBS001]"));
            }
            Ok(item)
        })
        .collect()
}

fn ler_itens(e: &Evento<'_>, tipo: u32) -> Result<DetalheEventoNfe, IniError> {
    let s = e.secao;
    // Seção do item, quantidade e unidade do controle de estoque.
    let (grupo, quantidade, unidade) = match tipo {
        112_120 => ("gConsumo", "qtde", "unidade"),
        112_130 | 211_124 => ("gPerecimento", "qPerecimento", "uPerecimento"),
        112_140 => ("gItemNaoFornecido", "qNaoFornecida", "uNaoFornecida"),
        211_120 => ("gConsumo", "qConsumo", "uConsumo"),
        211_130 => ("gImobilizacao", "qImobilizado", "uImobilizado"),
        211_140 => ("gConsumoComb", "qComb", "uComb"),
        211_150 => ("gCredito", "", ""),
        _ => return Err(s.erro_em("tpEvento", "tipo de evento sem suporte")),
    };
    let (v_ibs, v_cbs) = match tipo {
        211_150 => ("vCredIBS", "vCredCBS"),
        _ => ("vIBS", "vCBS"),
    };
    let itens = e
        .itens(grupo)?
        .into_iter()
        .map(|(indices, s)| {
            let mut item = ItemEventoRtc {
                n_item: numero_do_item(s, &indices)?,
                v_ibs: s.exige_centavos(v_ibs)?,
                v_cbs: s.exige_centavos(v_cbs)?,
                quantidade: None,
                unidade: None,
                v_ibs_estoque: None,
                v_cbs_estoque: None,
                chave_acesso: None,
                n_item_referenciado: None,
            };
            if tipo != 211_150 {
                let estoque = e.doc.do_indice("gControleEstoque", &indices)?;
                let origem = estoque.unwrap_or(s);
                item.quantidade = origem.decimal(quantidade, 4, 4)?;
                item.unidade = origem.texto(unidade);
                if item.quantidade.is_some() != item.unidade.is_some() {
                    let motivo = format!("{quantidade} e {unidade} precisam vir juntas");
                    return Err(origem.erro(motivo));
                }
                if let Some(estoque) = estoque.filter(|_| tipo == 112_130) {
                    item.v_ibs_estoque = estoque.centavos("vIBS")?;
                    item.v_cbs_estoque = estoque.centavos("vCBS")?;
                }
            }
            if tipo == 211_120
                && let Some(r) = e.doc.do_indice("DFeReferenciado", &indices)?
            {
                item.chave_acesso = r.chave_acesso("chaveAcesso")?;
                item.n_item_referenciado = r.inteiro("nItem")?;
            }
            Ok(item)
        })
        .collect::<Result<Vec<_>, IniError>>()?;
    Ok(DetalheEventoNfe::Itens {
        ver_aplic: s.exige_texto("verAplic")?,
        tp_autor: match tipo {
            211_120 => Some(s.exigir("tpAutor", s.inteiro("tpAutor")?)?),
            _ => None,
        },
        itens,
    })
}
