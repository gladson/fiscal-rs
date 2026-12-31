//! INI de eventos da NF-e -> tipos -> argumentos dos montadores do `fiscalbr-sefaz`.
#![cfg(feature = "nfe")]

use fiscal_core::newtypes::Cents;
use fiscal_core::types::SefazEnvironment;
use fiscal_ini::{DetalheEventoNfe, EventoNfe, ItemEventoRtc, parse_nfe_evento_ini};
use fiscal_sefaz::request_builders as sefaz;
use fiscal_sefaz::request_builders::{EpecData, RtcCredPresItem, RtcCredPresSub, RtcItem};

const CHAVE: &str = "35270312345678000195550010000040211123456780";

fn ler(tipo: u32, resto: &str) -> EventoNfe {
    let ini = format!(
        "[EVENTO]\nidLote=15\ntpAmb=2\n[EVENTO001]\ncOrgao=35\nCNPJCPF=12.345.678/0001-95\n\
         chNFe={CHAVE}\ndhEvento=11/03/2027 08:00:00\nnSeqEvento=1\nversaoEvento=1.00\n\
         tpEvento={tipo}\n{resto}"
    );
    let mut lote = parse_nfe_evento_ini(&ini).unwrap_or_else(|e| panic!("{tipo}: {e}"));
    assert_eq!(lote.id_lote.as_deref(), Some("15"));
    assert_eq!(lote.eventos.len(), 1);
    lote.eventos.remove(0)
}

fn reais(v: Cents) -> f64 {
    v.to_string().parse().unwrap()
}

fn item(i: &ItemEventoRtc) -> RtcItem {
    let mut r = RtcItem::new(i.n_item, reais(i.v_ibs), reais(i.v_cbs));
    r.quantidade = i.quantidade.as_ref().map(|q| q.parse().unwrap());
    r.unidade = i.unidade.clone();
    r.chave = i.chave_acesso.clone();
    r.n_item = i.n_item_referenciado;
    r.g_controle_estoque_v_ibs = i.v_ibs_estoque.map(reais);
    r.g_controle_estoque_v_cbs = i.v_cbs_estoque.map(reais);
    r.v_cred_ibs = Some(reais(i.v_ibs));
    r.v_cred_cbs = Some(reais(i.v_cbs));
    r
}

/// Leva o evento lido ao montador oficial dele. Nenhum argumento vem de fora do INI.
fn montar(e: &EventoNfe) -> String {
    use DetalheEventoNfe as D;
    let (ch, seq, amb, doc) = (
        e.ch_nfe.as_str(),
        e.n_seq_evento,
        e.ambiente,
        e.cnpj_cpf.as_str(),
    );
    match &e.detalhe {
        D::Cancelamento { n_prot, x_just } => {
            sefaz::build_cancela_request(ch, n_prot, x_just, seq, amb, doc)
        }
        D::CancelamentoSubstituicao {
            n_prot,
            x_just,
            ch_nfe_ref,
            ver_aplic,
        } => sefaz::build_cancel_substituicao_request(
            ch, ch_nfe_ref, n_prot, x_just, ver_aplic, seq, amb, doc,
        ),
        D::CartaCorrecao { x_correcao } => sefaz::build_cce_request(ch, x_correcao, seq, amb, doc),
        D::Manifestacao { x_just } => {
            let tipo = e.tp_evento.to_string();
            sefaz::build_manifesta_request(ch, &tipo, x_just.as_deref(), seq, amb, doc)
        }
        D::Epec(d) => {
            let documento = d.dest_cnpj_cpf.as_deref().unwrap();
            let dados = EpecData {
                access_key: ch.to_owned(),
                c_orgao_autor: d.c_orgao_autor.clone(),
                ver_aplic: d.ver_aplic.clone(),
                dh_emi: d.dh_emi.format_seconds(),
                tp_nf: d.tp_nf.clone(),
                emit_ie: d.ie.clone(),
                dest_uf: d.dest_uf.clone(),
                dest_id_tag: format!("<CNPJ>{documento}</CNPJ>"),
                dest_ie: d.dest_ie.clone(),
                v_nf: d.v_nf.to_string(),
                v_icms: d.v_icms.to_string(),
                v_st: d.v_st.to_string(),
                tax_id: doc.to_owned(),
            };
            sefaz::build_epec_request(&dados, amb)
        }
        D::AtorInteressado {
            tp_autor,
            ver_aplic,
            autorizado,
            tp_autorizacao,
        } => sefaz::build_ator_interessado_request(
            ch,
            *tp_autor,
            ver_aplic,
            Some(autorizado),
            None,
            *tp_autorizacao,
            "SP",
            seq,
            amb,
            doc,
        ),
        D::ComprovanteEntrega {
            ver_aplic,
            dh_entrega,
            n_doc,
            x_nome,
            local,
            hash_comprovante,
            dh_hash_comprovante,
        } => sefaz::build_comprovante_entrega_request(
            ch,
            ver_aplic,
            &dh_entrega.format_seconds(),
            n_doc,
            x_nome,
            local.as_ref().map(|l| l.lat_gps.as_str()),
            local.as_ref().map(|l| l.long_gps.as_str()),
            hash_comprovante,
            &dh_hash_comprovante.format_seconds(),
            "SP",
            seq,
            amb,
            doc,
        ),
        D::InsucessoEntrega {
            ver_aplic,
            dh_tentativa_entrega,
            n_tentativa,
            tp_motivo,
            x_just_motivo,
            local,
            hash_tentativa_entrega,
            dh_hash_tentativa_entrega,
        } => sefaz::build_insucesso_entrega_request(
            ch,
            ver_aplic,
            &dh_tentativa_entrega.format_seconds(),
            *n_tentativa,
            *tp_motivo,
            x_just_motivo.as_deref(),
            local.as_ref().map(|l| l.lat_gps.as_str()),
            local.as_ref().map(|l| l.long_gps.as_str()),
            hash_tentativa_entrega,
            &dh_hash_tentativa_entrega.format_seconds(),
            "SP",
            seq,
            amb,
            doc,
        ),
        D::CancelamentoEntrega {
            ver_aplic,
            n_prot_evento,
        } => {
            let montador = match e.tp_evento {
                110_131 => sefaz::build_cancel_comprovante_entrega_request,
                _ => sefaz::build_cancel_insucesso_entrega_request,
            };
            montador(ch, ver_aplic, n_prot_evento, "SP", seq, amb, doc)
        }
        D::CancelamentoRtc {
            ver_aplic,
            tp_evento_aut,
            n_prot_evento,
        } => sefaz::build_rtc_cancela_evento(
            ch,
            seq,
            amb,
            doc,
            "SP",
            ver_aplic,
            tp_evento_aut,
            n_prot_evento,
            None,
        ),
        D::PagamentoIntegral { ver_aplic } => {
            sefaz::build_rtc_info_pagto_integral(ch, seq, amb, doc, "SP", ver_aplic, None)
        }
        D::PrevisaoEntrega {
            ver_aplic,
            d_prev_entrega,
        } => sefaz::build_rtc_atualizacao_data_entrega(
            ch,
            seq,
            amb,
            doc,
            "SP",
            ver_aplic,
            d_prev_entrega,
            None,
        ),
        D::Aceitacao {
            ver_aplic,
            ind_aceitacao,
        } => {
            let montador = match e.tp_evento {
                211_128 => sefaz::build_rtc_aceite_debito,
                212_110 => sefaz::build_rtc_manif_transf_cred_ibs,
                _ => sefaz::build_rtc_manif_transf_cred_cbs,
            };
            montador(ch, seq, amb, doc, "SP", ver_aplic, *ind_aceitacao, None)
        }
        D::CreditoPresumido { ver_aplic, itens } => {
            let credito = |c: &Option<(String, fiscal_core::newtypes::Rate4, Cents)>| {
                c.as_ref().map(|(codigo, taxa, valor)| RtcCredPresSub {
                    c_cred_pres: codigo.clone(),
                    p_cred_pres: taxa.to_string().parse().unwrap(),
                    v_cred_pres: reais(*valor),
                })
            };
            let itens: Vec<_> = itens
                .iter()
                .map(|i| RtcCredPresItem {
                    item: i.n_item,
                    v_bc: reais(i.v_bc),
                    g_ibs: credito(&i.ibs),
                    g_cbs: credito(&i.cbs),
                })
                .collect();
            sefaz::build_rtc_sol_aprop_cred_presumido(
                ch, seq, amb, doc, "SP", ver_aplic, &itens, None,
            )
        }
        D::Itens {
            ver_aplic,
            tp_autor,
            itens,
        } => {
            let itens: Vec<_> = itens.iter().map(item).collect();
            if let Some(autor) = tp_autor {
                return sefaz::build_rtc_destino_consumo_pessoal(
                    ch, seq, amb, doc, "SP", *autor, ver_aplic, &itens, None,
                );
            }
            let montador = match e.tp_evento {
                112_120 => sefaz::build_rtc_importacao_zfm,
                112_130 => sefaz::build_rtc_roubo_perda_fornecedor,
                112_140 => sefaz::build_rtc_fornecimento_nao_realizado,
                211_124 => sefaz::build_rtc_roubo_perda_adquirente,
                211_130 => sefaz::build_rtc_imobilizacao_item,
                211_140 => sefaz::build_rtc_apropriacao_credito_comb,
                _ => sefaz::build_rtc_apropriacao_credito_bens,
            };
            montador(ch, seq, amb, doc, "SP", ver_aplic, &itens, None)
        }
        outro => panic!("detalhe sem montador: {outro:?}"),
    }
}

#[test]
fn cada_tipo_de_evento_chega_inteiro_ao_montador_oficial() {
    let just = "xJust=Nota emitida com valor errado\n";
    let casos: Vec<(u32, String, &[&str])> = vec![
        (
            110_111,
            format!("nProt=135270000000001\n{just}"),
            &["<nProt>135270000000001</nProt>", "valor errado</xJust>"],
        ),
        (
            110_112,
            format!("nProt=135270000000001\n{just}chNFeRef={CHAVE}\nverAplic=PDV-1\n"),
            &["<chNFeRef>3527", "<verAplic>PDV-1</verAplic>"],
        ),
        (
            110_110,
            "xCorrecao=O endereco correto e Rua B, 20; casa 2\n".into(),
            &["<xCorrecao>O endereco correto e Rua B, 20; casa 2</xCorrecao>"],
        ),
        (210_200, String::new(), &["<tpEvento>210200</tpEvento>"]),
        (210_210, String::new(), &["<tpEvento>210210</tpEvento>"]),
        (210_220, String::new(), &["<tpEvento>210220</tpEvento>"]),
        (210_240, just.into(), &["valor errado</xJust>"]),
        (
            110_140,
            "cOrgaoAutor=35\ntpAutor=1\nverAplic=ERP\ndhEmi=10/03/2027 09:15:00\ntpNF=1\n\
             IE=110042490114\n[DEST]\nCNPJCPF=98765432000198\nUF=SP\nIE=123456789012\n\
             vNF=1202,61\nvICMS=189,9\nvST=72,36\n"
                .into(),
            &[
                "<dhEmi>2027-03-10T09:15:00-03:00</dhEmi>",
                "<vNF>1202.61</vNF>",
                "<vICMS>189.90</vICMS>",
                "<vST>72.36</vST>",
            ],
        ),
        (
            110_150,
            "tpAutor=1\nverAplic=ERP\ntpAutorizacao=1\n[autXML]\nCNPJCPF=11222333000181\n".into(),
            &["11222333000181", "<tpAutorizacao>1</tpAutorizacao>"],
        ),
        (
            110_130,
            "verAplic=ERP\ndhEntrega=12/03/2027 10:00:00\nnDoc=123456\nxNome=Rui Prado\n\
             latGPS=-23.550000\nlongGPS=-46.630000\nhashComprovante=YWJj\n\
             dhHashComprovante=12/03/2027 10:01:00\n"
                .into(),
            &[
                "<dhEntrega>2027-03-12T10:00:00-03:00</dhEntrega>",
                "<latGPS>-23.550000</latGPS>",
                "<hashComprovante>YWJj</hashComprovante>",
            ],
        ),
        (
            110_131,
            "verAplic=ERP\nnProtEvento=135270000000009\n".into(),
            &["135270000000009"],
        ),
        (
            110_192,
            "verAplic=ERP\ndhTentativaEntrega=12/03/2027 10:00:00\nnTentativa=2\ntpMotivo=4\n\
             xJustMotivo=Rua interditada por obra\nhashTentativaEntrega=YWJj\n\
             dhHashTentativaEntrega=12/03/2027 10:01:00\n"
                .into(),
            &["<nTentativa>2</nTentativa>", "Rua interditada por obra"],
        ),
        (
            110_193,
            "verAplic=ERP\nnProtEvento=135270000000009\n".into(),
            &["135270000000009"],
        ),
        (
            110_001,
            "verAplic=ERP\ntpEventoAut=112110\nnProtEvento=135270000000009\n".into(),
            &["<tpEventoAut>112110</tpEventoAut>", "135270000000009"],
        ),
        (
            112_110,
            "verAplic=ERP\nindQuitacao=1\n".into(),
            &["<indQuitacao>1</indQuitacao>"],
        ),
        (
            112_150,
            "verAplic=ERP\ndPrevEntrega=20/03/2027\n".into(),
            &["<dPrevEntrega>2027-03-20</dPrevEntrega>"],
        ),
        (
            211_128,
            "verAplic=ERP\nindAceitacao=0\n".into(),
            &["<indAceitacao>0</indAceitacao>"],
        ),
        (
            212_110,
            "verAplic=ERP\nindAceitacao=1\n".into(),
            &[
                "<tpEvento>212110</tpEvento>",
                "<indAceitacao>1</indAceitacao>",
            ],
        ),
        (
            212_120,
            "verAplic=ERP\nindAceitacao=1\n".into(),
            &[
                "<tpEvento>212120</tpEvento>",
                "<indAceitacao>1</indAceitacao>",
            ],
        ),
        (
            211_110,
            "verAplic=ERP\n[gCredPres001]\nvBC=100,00\n[gIBS001]\ncCredPres=01\n\
             pCredPres=1,25\nvCredPres=1,25\n[gCBS001]\ncCredPres=01\npCredPres=2\n\
             vCredPres=2,00\n"
                .into(),
            &[
                "<pCredPres>1.2500</pCredPres>",
                "<vCredPres>2.00</vCredPres>",
            ],
        ),
        (
            112_120,
            "verAplic=ERP\n[gConsumo001]\nvIBS=0,29\nvCBS=8,80\n[gControleEstoque001]\n\
             qtde=2,5\nunidade=KG\n"
                .into(),
            &[
                "<vIBS>0.29</vIBS>",
                "<qtde>2.5000</qtde>",
                "<unidade>KG</unidade>",
            ],
        ),
        (
            112_130,
            "verAplic=ERP\n[gPerecimento001001]\nvIBS=0,10\nvCBS=8,80\n\
             [gControleEstoque001001]\nqPerecimento=1\nuPerecimento=UN\nvIBS=0,05\nvCBS=4,40\n\
             [gPerecimento001003]\nvIBS=0,20\nvCBS=1,00\n"
                .into(),
            &[
                "nItem=\"3\"",
                "<vCBS>4.40</vCBS>",
                "<uPerecimento>UN</uPerecimento>",
            ],
        ),
        (
            112_140,
            "verAplic=ERP\n[gItemNaoFornecido001]\nnItem=7\nvIBS=0,10\nvCBS=8,80\n\
             qNaoFornecida=1\nuNaoFornecida=UN\n"
                .into(),
            &["nItem=\"7\"", "<qNaoFornecida>1.0000</qNaoFornecida>"],
        ),
        (
            211_120,
            format!(
                "verAplic=ERP\ntpAutor=2\n[gConsumo001]\nvIBS=0,10\nvCBS=8,80\n\
                 [gControleEstoque001]\nqConsumo=1\nuConsumo=UN\n[DFeReferenciado001]\n\
                 chaveAcesso={CHAVE}\nnItem=4\n"
            ),
            &[
                "<tpAutor>2</tpAutor>",
                "<uConsumo>UN</uConsumo>",
                "<nItem>4</nItem>",
            ],
        ),
        (
            211_124,
            "verAplic=ERP\n[gPerecimento001]\nvIBS=0,10\nvCBS=8,80\nqPerecimento=1\n\
             uPerecimento=UN\n"
                .into(),
            &[
                "<tpEvento>211124</tpEvento>",
                "<qPerecimento>1.0000</qPerecimento>",
            ],
        ),
        (
            211_130,
            "verAplic=ERP\n[gImobilizacao001]\nvIBS=0,10\nvCBS=8,80\n[gControleEstoque001]\n\
             qImobilizado=1\nuImobilizado=UN\n"
                .into(),
            &["<qImobilizado>1.0000</qImobilizado>"],
        ),
        (
            211_140,
            "verAplic=ERP\n[gConsumoComb001]\nvIBS=0,10\nvCBS=8,80\n[gControleEstoque001]\n\
             qComb=40\nuComb=LT\n"
                .into(),
            &["<qComb>40.0000</qComb>", "<uComb>LT</uComb>"],
        ),
        (
            211_150,
            "verAplic=ERP\n[gCredito001]\nvCredIBS=0,10\nvCredCBS=8,80\n".into(),
            &["<vCredIBS>0.10</vCredIBS>", "<vCredCBS>8.80</vCredCBS>"],
        ),
    ];
    for (tipo, resto, trechos) in casos {
        let evento = ler(tipo, &resto);
        assert_eq!(evento.ambiente, SefazEnvironment::Homologation);
        let xml = montar(&evento);
        assert!(
            xml.contains(&format!("<tpEvento>{tipo}</tpEvento>")),
            "{xml}"
        );
        assert!(
            xml.contains("12345678000195") && xml.contains(CHAVE),
            "{xml}"
        );
        for trecho in trechos {
            assert!(xml.contains(trecho), "{tipo}: falta {trecho}\n{xml}");
        }
    }
}

#[test]
fn lote_com_varios_eventos() {
    let evento = |n: u32, resto: &str| {
        format!(
            "[EVENTO00{n}]\ntpAmb=2\nCNPJCPF=12345678000195\nchNFe={CHAVE}\nverAplic=E\n{resto}"
        )
    };
    let itens = "tpEvento=211150\n[gCredito002001]\nvCredIBS=1\nvCredCBS=2\n";
    let ini = evento(1, "tpEvento=112110\nindQuitacao=1\n") + &evento(2, itens);
    let lote = parse_nfe_evento_ini(&ini).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(lote.eventos.len(), 2);

    // Com mais de um evento, o item precisa dizer a qual pertence.
    let sem_indice = ini.replace("[gCredito002001]", "[gCredito001]");
    let erro = parse_nfe_evento_ini(&sem_indice).unwrap_err();
    assert_eq!(erro.secao, "EVENTO002");
}

#[test]
fn erro_de_evento_aponta_a_chave() {
    let erro = |resto: &str| {
        let ini = format!("[EVENTO001]\ntpAmb=2\nCNPJCPF=12345678000195\nchNFe={CHAVE}\n{resto}");
        parse_nfe_evento_ini(&ini).unwrap_err().to_string()
    };
    assert_eq!(
        erro("tpEvento=110111\nnProt=1\nxJust=curta\n"),
        "[EVENTO001].xJust (linha 7): o texto deve ter de 15 a 255 caracteres"
    );
    assert_eq!(
        erro("tpEvento=999999\n"),
        "[EVENTO001].tpEvento (linha 5): tipo de evento sem suporte"
    );
    assert_eq!(
        erro("tpEvento=210200\nxJust=nao cabe neste evento\n"),
        "[EVENTO001].xJust (linha 6): chave não reconhecida ou sem suporte nesta seção"
    );
    let metade = "tpEvento=211140\nverAplic=E\n[gConsumoComb001]\nvIBS=1\nvCBS=1\nqComb=4\n";
    assert_eq!(
        erro(metade),
        "[gConsumoComb001] (linha 7): qComb e uComb precisam vir juntas"
    );
}
