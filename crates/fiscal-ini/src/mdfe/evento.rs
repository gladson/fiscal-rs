//! INI de eventos do MDF-e, de 110111 a 110118.

use fiscal_core::state_codes::get_state_by_code;
use fiscal_mdfe::{
    EvAlteracaoPagtoServMdfe, EvCancMdfe, EvConfirmaServMdfe, EvEncMdfe, EvIncCondutorMdfe,
    EvIncDfeMdfe, EvPagtoOperMdfe, IncDfeDoc, InfViagens, MdfeEvento, MdfeEventoDetalhe,
    MdfeEventoHeader, build_mdfe_event_xml,
};

use super::modal::ler_pagamentos;
use crate::IniError;
use crate::parser::{Documento, Secao, fuso_da_uf};

/// Lê o INI de um evento do MDF-e: `[EVENTO001]`, com o lote opcional em `[EVENTO]`.
///
/// O MDF-e recebe um evento por vez, então o arquivo tem uma só seção `[EVENTO001]`.
///
/// | Evento | Chaves próprias | Seções |
/// |---|---|---|
/// | 110111 | `nProt`, `xJust` | |
/// | 110112 | `nProt`, `dtEnc`, `cUF`, `cMun`, `indEncPorTerceiro` | |
/// | 110114 | `xNome`, `CPF` | |
/// | 110115 | `nProt`, `cMunCarrega`, `xMunCarrega` | `infDoc0001` |
/// | 110116 | `nProt` | `infViagens`, `infPag001`, `Comp001001`, `infPrazo001001`, `infBanc001` |
/// | 110117 | `nProt` | |
/// | 110118 | `nProt` | `infPag001`, `Comp001001`, `infPrazo001001`, `infBanc001` |
///
/// # Errors
///
/// Devolve [`IniError`] para erro de sintaxe, tipo de evento sem suporte, seção ou chave não
/// reconhecida, valor inválido ou ausente e recusa do montador oficial.
pub fn parse_mdfe_evento_ini(texto: &str) -> Result<MdfeEvento, IniError> {
    let doc = Documento::ler(texto)?;
    let lote = doc.secao("EVENTO");
    let secoes = doc.indexadas("EVENTO", &[])?;
    if let Some((_, s)) = secoes.get(1) {
        return Err(s.erro("o MDF-e aceita um evento por arquivo"));
    }
    let Some((_, s)) = secoes.first().copied() else {
        return Err(IniError::da_secao(
            "EVENTO001",
            0,
            "seção obrigatória ausente",
        ));
    };
    if let Some(l) = lote
        && let Some(c) = l.chave("idLote")
    {
        let motivo = "o evento do MDF-e não tem lote; deixe este campo vazio";
        return Err(l.erro_na(c, motivo));
    }
    s.codigo("versaoEvento", &["3.00"])?;
    let ch_mdfe = s.exigir("chMDFe", s.chave_acesso("chMDFe")?)?;
    let uf = get_state_by_code(&ch_mdfe[..2])
        .map_err(|_| s.erro_em("chMDFe", "a chave de acesso não começa com código de UF"))?;
    let ambiente = |s: &Secao| s.codigo("tpAmb", &["1", "2"]);
    let do_lote = lote.map(ambiente).transpose()?.flatten();
    let evento = MdfeEvento {
        header: MdfeEventoHeader {
            c_orgao: s.exige_texto("cOrgao")?,
            tp_amb: s.exigir("tpAmb", ambiente(s)?.or(do_lote))?,
            tax_id: s.exigir("CNPJCPF", s.cpf_cnpj("CNPJCPF")?)?,
            ch_mdfe,
            dh_evento: s
                .exige_data_hora("dhEvento", fuso_da_uf(uf))?
                .format_seconds(),
            n_seq_evento: s.exigir("nSeqEvento", s.inteiro("nSeqEvento")?)?,
            inf_solic_nff: None,
            inf_paa: None,
        },
        detalhe: ler_detalhe(&doc, s)?,
    };
    doc.conferir_uso()?;
    build_mdfe_event_xml(&evento)
        .map_err(|e| s.erro(format!("o montador oficial recusou: {e}")))?;
    Ok(evento)
}

fn ler_detalhe(doc: &Documento, s: &Secao) -> Result<MdfeEventoDetalhe, IniError> {
    let tipo = s.exige_texto("tpEvento")?;
    let protocolo = || s.exige_texto("nProt");
    let pagamentos = || {
        let achados = ler_pagamentos(doc)?;
        if achados.is_empty() {
            return Err(s.erro("o evento precisa de ao menos um pagamento ([infPag001])"));
        }
        Ok(achados)
    };
    Ok(match tipo.as_str() {
        "110111" => MdfeEventoDetalhe::Cancelamento(EvCancMdfe {
            n_prot: protocolo()?,
            x_just: s.exige_texto("xJust")?,
        }),
        "110112" => MdfeEventoDetalhe::Encerramento(EvEncMdfe {
            n_prot: protocolo()?,
            dt_enc: s.exige_data("dtEnc")?,
            c_uf: s.exige_texto("cUF")?,
            c_mun: s.exige_texto("cMun")?,
            ind_enc_por_terceiro: s.codigo("indEncPorTerceiro", &["1"])?,
        }),
        "110114" => MdfeEventoDetalhe::InclusaoCondutor(EvIncCondutorMdfe {
            x_nome: s.exige_texto("xNome")?,
            cpf: s.exigir("CPF", s.cpf("CPF")?)?,
        }),
        "110115" => MdfeEventoDetalhe::InclusaoDfe(EvIncDfeMdfe {
            n_prot: protocolo()?,
            c_mun_carrega: s.exige_texto("cMunCarrega")?,
            x_mun_carrega: s.exige_texto("xMunCarrega")?,
            inf_doc: doc
                .indexadas("infDoc", &[])?
                .into_iter()
                .map(|(_, d)| {
                    Ok(IncDfeDoc {
                        c_mun_descarga: d.exige_texto("cMunDescarga")?,
                        x_mun_descarga: d.exige_texto("xMunDescarga")?,
                        ch_nfe: d.exigir("chNFe", d.chave_acesso("chNFe")?)?,
                    })
                })
                .collect::<Result<_, IniError>>()?,
        }),
        "110116" => {
            let v = doc.exige_secao("infViagens")?;
            MdfeEventoDetalhe::PagamentoOperacao(EvPagtoOperMdfe {
                n_prot: protocolo()?,
                inf_viagens: InfViagens {
                    qtd_viagens: v.exigir("qtdViagens", v.inteiro("qtdViagens")?)?,
                    nro_viagem: v.exigir("nroViagem", v.inteiro("nroViagem")?)?,
                },
                inf_pag: pagamentos()?,
            })
        }
        "110117" => MdfeEventoDetalhe::ConfirmacaoServico(EvConfirmaServMdfe {
            n_prot: protocolo()?,
        }),
        "110118" => MdfeEventoDetalhe::AlteracaoPagamento(EvAlteracaoPagtoServMdfe {
            n_prot: protocolo()?,
            inf_pag: pagamentos()?,
        }),
        _ => return Err(s.erro_em("tpEvento", "tipo de evento sem suporte")),
    })
}
