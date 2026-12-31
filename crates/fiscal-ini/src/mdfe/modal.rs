//! Modais rodoviário, aéreo, aquaviário e ferroviário.

use fiscal_mdfe::types::{
    Aereo, Aquav, CompPag, Condutor, DocParticipante, EmbComb, Ferrov, InfAntt, InfBanc, InfCiot,
    InfContratante, InfContrato, InfPag, InfPrazo, Modal, Prop, Rodo, TermCarreg, TermDescarreg,
    Trem, UnidCargaVazia, UnidTranspVazia, Vag, ValePed, ValePedDisp, VeicReboque, VeicTracao,
};

use super::{exige_valor, lista, valor};
use crate::IniError;
use crate::parser::{Documento, Secao, eh_cpf};

pub(super) fn ler(doc: &Documento, ide: &Secao, modal: &str) -> Result<Modal, IniError> {
    match modal {
        "1" => ler_rodoviario(doc).map(Modal::Rodo),
        "2" => ler_aereo(doc.exige_secao("aereo")?).map(Modal::Aereo),
        "3" => ler_aquaviario(doc).map(Modal::Aquav),
        "4" => ler_ferroviario(doc).map(Modal::Ferrov),
        _ => Err(ide.erro_em("modal", "modal deve ser 1, 2, 3 ou 4")),
    }
}

fn ler_rodoviario(doc: &Documento) -> Result<Rodo, IniError> {
    let mut veic_reboque = Vec::new();
    for (_, s) in doc.indexadas("reboque", &[])? {
        if veic_reboque.len() == 3 {
            return Err(s.erro("o leiaute aceita no máximo 3 reboques"));
        }
        veic_reboque.push(VeicReboque {
            c_int: s.texto("cInt"),
            placa: s.exigir("placa", s.compacto("placa"))?,
            renavam: s.texto("RENAVAM"),
            tara: s.exigir("tara", s.inteiro("tara")?)?,
            cap_kg: s.exigir("capKG", s.inteiro("capKG")?)?,
            cap_m3: s.inteiro("capM3")?,
            prop: ler_proprietario(s)?,
            tp_car: s.exige_texto("tpCar")?,
            uf: s.texto("UF"),
        });
    }
    Ok(Rodo {
        inf_antt: ler_antt(doc)?,
        veic_tracao: ler_tracao(doc)?,
        veic_reboque,
        cod_ag_porto: doc.secao("Rodo").and_then(|s| s.texto("codAgPorto")),
        lac_rodo: lista(doc, "lacRodo", &[], "nLacre")?,
    })
}

fn ler_tracao(doc: &Documento) -> Result<VeicTracao, IniError> {
    let s = doc.exige_secao("veicTracao")?;
    let mut condutor = Vec::new();
    for (_, m) in doc.indexadas("moto", &[])? {
        condutor.push(Condutor {
            x_nome: m.exige_texto("xNome")?,
            cpf: m.exigir("CPF", m.cpf("CPF")?)?,
        });
    }
    if !(1..=10).contains(&condutor.len()) {
        return Err(s.erro("o veículo de tração precisa de 1 a 10 condutores ([moto001])"));
    }
    Ok(VeicTracao {
        c_int: s.texto("cInt"),
        placa: s.exigir("placa", s.compacto("placa"))?,
        renavam: s.texto("RENAVAM"),
        tara: s.exigir("tara", s.inteiro("tara")?)?,
        cap_kg: s.inteiro("capKG")?,
        cap_m3: s.inteiro("capM3")?,
        prop: ler_proprietario(s)?,
        condutor,
        tp_rod: s.exige_texto("tpRod")?,
        tp_car: s.exige_texto("tpCar")?,
        uf: s.texto("UF"),
    })
}

/// O proprietário vem na própria seção do veículo, quando não é o emitente.
fn ler_proprietario(s: &Secao) -> Result<Option<Prop>, IniError> {
    let chaves = ["CNPJCPF", "RNTRC", "xNome", "IE", "UFProp", "tpProp"];
    if chaves.iter().all(|c| s.chave(c).is_none()) {
        return Ok(None);
    }
    let ie_uf = match (s.compacto("IE"), s.texto("UFProp")) {
        (Some(ie), Some(uf)) => Some((ie, uf)),
        (None, None) => None,
        _ => return Err(s.erro("IE e UFProp do proprietário precisam vir juntos")),
    };
    Ok(Some(Prop {
        tax_id: s.exigir("CNPJCPF", s.cpf_cnpj("CNPJCPF")?)?,
        rntrc: s.exige_texto("RNTRC")?,
        x_nome: s.exige_texto("xNome")?,
        ie_uf,
        tp_prop: s.exigir("tpProp", s.codigo("tpProp", &["0", "1", "2"])?)?,
    }))
}

fn ler_antt(doc: &Documento) -> Result<Option<InfAntt>, IniError> {
    // O RNTRC aparece em [infANTT] ou em [Rodo], conforme o sistema de origem.
    let do_antt = doc.secao("infANTT").and_then(|s| s.texto("RNTRC"));
    let do_rodo = doc.secao("Rodo").filter(|s| s.chave("RNTRC").is_some());
    let rntrc = match (do_antt, do_rodo) {
        (Some(_), Some(s)) => {
            return Err(s.erro_em("RNTRC", "já informado em [infANTT]"));
        }
        (Some(rntrc), None) => Some(rntrc),
        (None, s) => s.and_then(|s| s.texto("RNTRC")),
    };
    let mut inf_ciot = Vec::new();
    for (_, s) in doc.indexadas("infCIOT", &[])? {
        inf_ciot.push(InfCiot {
            ciot: s.exige_texto("CIOT")?,
            tax_id: s.exigir("CNPJCPF", s.cpf_cnpj("CNPJCPF")?)?,
        });
    }
    let mut inf_contratante = Vec::new();
    for (_, s) in doc.indexadas("infContratante", &[])? {
        let inf_contrato = match (s.texto("NroContrato"), valor(s, "vContratoGlobal")?) {
            (Some(nro_contrato), Some(v_contrato_global)) => Some(InfContrato {
                nro_contrato,
                v_contrato_global,
            }),
            (None, None) => None,
            _ => return Err(s.erro("NroContrato e vContratoGlobal precisam vir juntos")),
        };
        inf_contratante.push(InfContratante {
            x_nome: s.texto("xNome"),
            doc: ler_participante(s)?,
            inf_contrato,
        });
    }
    let antt = InfAntt {
        rntrc,
        inf_ciot,
        vale_ped: ler_vale_pedagio(doc)?,
        inf_contratante,
        inf_pag: ler_pagamentos(doc)?,
    };
    let informado = antt.rntrc.is_some()
        || !antt.inf_ciot.is_empty()
        || antt.vale_ped.is_some()
        || !antt.inf_contratante.is_empty()
        || !antt.inf_pag.is_empty();
    Ok(informado.then_some(antt))
}

fn ler_vale_pedagio(doc: &Documento) -> Result<Option<ValePed>, IniError> {
    let mut disp = Vec::new();
    for (_, s) in doc.indexadas("disp", &[])? {
        let (unico, cnpj, cpf) = (s.cpf_cnpj("CNPJCPFPg")?, s.cnpj("CNPJPg")?, s.cpf("CPFPg")?);
        if [&unico, &cnpj, &cpf].into_iter().flatten().count() > 1 {
            return Err(s.erro("informe um só responsável entre CNPJPg e CPFPg"));
        }
        disp.push(ValePedDisp {
            cnpj_forn: s.exigir("CNPJForn", s.cnpj("CNPJForn")?)?,
            tax_id_pg: unico.or(cnpj).or(cpf),
            n_compra: s.texto("nCompra"),
            v_vale_ped: exige_valor(s, "vValePed")?,
            tp_vale_ped: s.texto("tpValePed"),
        });
    }
    let secao = doc.secao("valePed");
    let categ_comb_veic = secao.and_then(|s| s.texto("categCombVeic"));
    match (secao, disp.is_empty()) {
        (Some(s), true) if categ_comb_veic.is_some() => {
            Err(s.erro("o vale-pedágio precisa de ao menos um dispositivo ([disp001])"))
        }
        (_, true) => Ok(None),
        (_, false) => Ok(Some(ValePed {
            disp,
            categ_comb_veic,
        })),
    }
}

fn ler_participante(s: &Secao) -> Result<DocParticipante, IniError> {
    match (s.cpf_cnpj("CNPJCPF")?, s.texto("idEstrangeiro")) {
        (Some(d), None) if eh_cpf(&d) => Ok(DocParticipante::Cpf(d)),
        (Some(d), None) => Ok(DocParticipante::Cnpj(d)),
        (None, Some(id)) => Ok(DocParticipante::IdEstrangeiro(id)),
        _ => Err(s.erro("informe um só entre CNPJCPF e idEstrangeiro")),
    }
}

/// `[infPag001]` com componentes, parcelas e conta.
pub(super) fn ler_pagamentos(doc: &Documento) -> Result<Vec<InfPag>, IniError> {
    let mut pagamentos = Vec::new();
    for (n, s) in doc.indexadas("infPag", &[])? {
        let mut comp = Vec::new();
        for (_, c) in doc.indexadas("Comp", &[n])? {
            comp.push(CompPag {
                tp_comp: c.exige_texto("tpComp")?,
                v_comp: exige_valor(c, "vComp")?,
                x_comp: c.texto("xComp"),
            });
        }
        if comp.is_empty() {
            return Err(s.erro("o pagamento precisa de ao menos um componente ([Comp001001])"));
        }
        let mut inf_prazo = Vec::new();
        for (_, p) in doc.indexadas("infPrazo", &[n])? {
            inf_prazo.push(InfPrazo {
                n_parcela: p.exige_texto("nParcela")?,
                d_venc: p.exige_data("dVenc")?,
                v_parcela: exige_valor(p, "vParcela")?,
            });
        }
        let banco = doc
            .do_indice("infBanc", &[n])?
            .ok_or_else(|| s.erro("falta a conta do pagamento ([infBanc001])"))?;
        pagamentos.push(InfPag {
            x_nome: s.texto("xNome"),
            doc: ler_participante(s)?,
            comp,
            v_contrato: exige_valor(s, "vContrato")?,
            ind_alto_desemp: s.codigo("indAltoDesemp", &["1"])?,
            ind_pag: s.exigir("indPag", s.codigo("indPag", &["0", "1"])?)?,
            v_adiant: valor(s, "vAdiant")?,
            ind_antecipa_adiant: s.codigo("indAntecipaAdiant", &["1"])?,
            inf_prazo,
            tp_antecip: s.codigo("tpAntecip", &["0", "1", "2"])?,
            inf_banc: ler_banco(banco)?,
        });
    }
    Ok(pagamentos)
}

fn ler_banco(s: &Secao) -> Result<InfBanc, IniError> {
    let (banco, agencia) = (s.texto("codBanco"), s.texto("codAgencia"));
    match (banco, agencia, s.cnpj("CNPJIPEF")?, s.texto("PIX")) {
        (Some(cod_banco), Some(cod_agencia), None, None) => Ok(InfBanc::Banco {
            cod_banco,
            cod_agencia,
        }),
        (None, None, Some(cnpj_ipef), None) => Ok(InfBanc::Ipef { cnpj_ipef }),
        (None, None, None, Some(pix)) => Ok(InfBanc::Pix { pix }),
        _ => Err(s.erro("informe um só entre codBanco com codAgencia, CNPJIPEF e PIX")),
    }
}

fn ler_aereo(s: &Secao) -> Result<Aereo, IniError> {
    Ok(Aereo {
        nac: s.exige_texto("nac")?,
        matr: s.exige_texto("matr")?,
        n_voo: s.exige_texto("nVoo")?,
        c_aer_emb: s.exige_texto("cAerEmb")?,
        c_aer_des: s.exige_texto("cAerDes")?,
        d_voo: s.exige_data("dVoo")?,
    })
}

fn ler_aquaviario(doc: &Documento) -> Result<Aquav, IniError> {
    let s = doc.exige_secao("aquav")?;
    // Pares código e descrição, uma seção por ocorrência.
    let pares = |nome, a, b| -> Result<Vec<(String, String)>, IniError> {
        doc.indexadas(nome, &[])?
            .into_iter()
            .map(|(_, s)| Ok((s.exige_texto(a)?, s.exige_texto(b)?)))
            .collect()
    };
    Ok(Aquav {
        irin: s.exige_texto("irin")?,
        tp_emb: s.exige_texto("tpEmb")?,
        c_embar: s.exige_texto("cEmbar")?,
        x_embar: s.exige_texto("xEmbar")?,
        n_viag: s.exige_texto("nViag")?,
        c_prt_emb: s.exige_texto("cPrtEmb")?,
        c_prt_dest: s.exige_texto("cPrtDest")?,
        prt_trans: s.texto("prtTrans"),
        tp_nav: s.codigo("tpNav", &["0", "1"])?,
        inf_term_carreg: pares("infTermCarreg", "cTermCarreg", "xTermCarreg")?
            .into_iter()
            .map(|(c_term_carreg, x_term_carreg)| TermCarreg {
                c_term_carreg,
                x_term_carreg,
            })
            .collect(),
        inf_term_descarreg: pares("infTermDescarreg", "cTermDescarreg", "xTermDescarreg")?
            .into_iter()
            .map(|(c_term_descarreg, x_term_descarreg)| TermDescarreg {
                c_term_descarreg,
                x_term_descarreg,
            })
            .collect(),
        inf_emb_comb: pares("infEmbComb", "cEmbComb", "xBalsa")?
            .into_iter()
            .map(|(c_emb_comb, x_balsa)| EmbComb {
                c_emb_comb,
                x_balsa,
            })
            .collect(),
        inf_unid_carga_vazia: pares("infUnidCargaVazia", "idUnidCargaVazia", "tpUnidCargaVazia")?
            .into_iter()
            .map(
                |(id_unid_carga_vazia, tp_unid_carga_vazia)| UnidCargaVazia {
                    id_unid_carga_vazia,
                    tp_unid_carga_vazia,
                },
            )
            .collect(),
        inf_unid_transp_vazia: pares(
            "infUnidTranspVazia",
            "idUnidTranspVazia",
            "tpUnidTranspVazia",
        )?
        .into_iter()
        .map(
            |(id_unid_transp_vazia, tp_unid_transp_vazia)| UnidTranspVazia {
                id_unid_transp_vazia,
                tp_unid_transp_vazia,
            },
        )
        .collect(),
        mmsi: s.texto("MMSI"),
    })
}

fn ler_ferroviario(doc: &Documento) -> Result<Ferrov, IniError> {
    let s = doc.exige_secao("ferrov")?;
    let mut vag = Vec::new();
    for (_, v) in doc.indexadas("vag", &[])? {
        vag.push(Vag {
            peso_bc: v.exige_decimal("pesoBC", 3, 3)?,
            peso_r: v.exige_decimal("pesoR", 3, 3)?,
            tp_vag: v.texto("tpVag"),
            serie: v.exige_texto("serie")?,
            n_vag: v.exige_texto("nVag")?,
            n_seq: v.texto("nSeq"),
            tu: v.exige_decimal("TU", 3, 3)?,
        });
    }
    if vag.is_empty() {
        return Err(s.erro("o trem precisa de ao menos um vagão ([vag001])"));
    }
    let q_vag: usize = s.exigir("qVag", s.inteiro("qVag")?)?;
    if q_vag != vag.len() {
        let motivo = format!("o arquivo tem {} vagões", vag.len());
        return Err(s.erro_em("qVag", motivo));
    }
    // O tipo público guarda dhTrem como texto; sem fuso no arquivo, vale o de Brasília.
    let dh_trem = s.data_hora("dhTrem", crate::parser::fuso_da_uf("SP"))?;
    Ok(Ferrov {
        trem: Trem {
            x_pref: s.exige_texto("xPref")?,
            dh_trem: dh_trem.map(|d| d.format_seconds()),
            x_ori: s.exige_texto("xOri")?,
            x_dest: s.exige_texto("xDest")?,
            q_vag: q_vag.to_string(),
        },
        vag,
    })
}
