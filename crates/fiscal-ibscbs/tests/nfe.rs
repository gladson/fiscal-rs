//! Adaptador e conferência da NF-e e da NFC-e. Os valores esperados foram
//! calculados à mão pelas fórmulas da NT 2025.002-RTC v1.62.

mod comum;

use comum::{nota, produto};
use fiscal_core::newtypes::{Cents, IbgeCode, Rate, Rate4};
use fiscal_core::tax_ibs_cbs::*;
use fiscal_core::types::*;
use fiscal_ibscbs::adaptadores::nfe;
use fiscal_ibscbs::classificacao::{CCLASSTRIB, Documento, Grupo, Regra};
use fiscal_ibscbs::{
    Aliquotas, Erro, Item, ItemCalculado, conferir_nfe, conferir_valor_total_nfe, totalizar,
};

/// Nota com itens calculados pelo crate, montada pelo adaptador.
fn nota_calculada(
    data: &str,
    c_class_trib: &str,
    itens: usize,
    alterar: fn(&mut Item),
) -> InvoiceBuildData {
    let mut nota = nota(data);
    let aliquotas = Aliquotas::vigentes(data.parse().unwrap()).unwrap();
    let mut item = Item::new(Cents(100_000), aliquotas);
    alterar(&mut item);
    let calculados: Vec<ItemCalculado> = vec![item.calcular().unwrap(); itens];
    for (numero, calculado) in (1..).zip(&calculados) {
        let ibs_cbs = IbsCbsData::new(&c_class_trib[..3], c_class_trib);
        nota.items
            .push(produto(numero, ibs_cbs.g_ibs_cbs(nfe::grupo(calculado))));
    }
    nota.ibs_cbs_tot = Some(nfe::total(&totalizar(&calculados).unwrap()));
    nota
}

fn nota_de_2027() -> InvoiceBuildData {
    nota_calculada("2027-03-01", "000001", 1, |_| {})
}

/// CST 515: redução de 60% e diferimento.
fn nota_diferida() -> InvoiceBuildData {
    nota_calculada("2027-03-01", "515001", 2, |i| {
        for p in [&mut i.ibs_uf, &mut i.ibs_mun, &mut i.cbs] {
            p.reducao = Some(Rate4(600_000));
            p.diferimento = Some(Rate4(250_000));
        }
    })
}

/// Compra da União: os três tributos vão para a CBS, com o redutor do art. 472.
fn nota_da_uniao() -> InvoiceBuildData {
    let mut nota = nota_calculada("2027-03-01", "000001", 1, |i| {
        i.ibs_uf.aliquota = Rate4(0);
        i.ibs_mun.aliquota = Rate4(0);
        i.cbs.aliquota = Rate4(105_000);
        for p in [&mut i.ibs_uf, &mut i.ibs_mun, &mut i.cbs] {
            p.redutor = Some(Rate4(397_000));
        }
    });
    nota.compra_gov = Some(CompraGovData::new("1", "39.7000", "1"));
    // 10,5% x (1 - 0,397) = 6,3315%; sobre R$ 1.000,00, R$ 63,32.
    let composicao =
        GTribCompraGovData::new("0.0500", "0.30", "0.0500", "0.30", "10.4000", "62.72");
    ibs_cbs(&mut nota).g_trib_compra_gov = Some(composicao);
    nota
}

fn ibs_cbs(nota: &mut InvoiceBuildData) -> &mut IbsCbsData {
    nota.items[0].ibs_cbs.as_mut().unwrap()
}

fn grupo(nota: &mut InvoiceBuildData) -> &mut GIbsCbsData {
    ibs_cbs(nota).g_ibs_cbs.as_mut().unwrap()
}

fn total(nota: &mut InvoiceBuildData) -> &mut IbsCbsTotData {
    nota.ibs_cbs_tot.as_mut().unwrap()
}

/// `(regra, rejeição)` de cada divergência.
fn regras(nota: &InvoiceBuildData) -> Vec<(&'static str, u16)> {
    let divergencias = conferir_nfe(nota).unwrap();
    divergencias
        .iter()
        .map(|d| (d.regra, d.rejeicao.unwrap()))
        .collect()
}

/// Aplica a alteração a uma nota correta e confere só as regras dos itens. Os totais
/// têm testes próprios.
fn regras_do_item(
    mut nota: InvoiceBuildData,
    alterar: impl Fn(&mut InvoiceBuildData),
) -> Vec<&'static str> {
    assert_eq!(regras(&nota), []);
    alterar(&mut nota);
    let divergencias = conferir_nfe(&nota).unwrap();
    let do_item = divergencias.iter().filter(|d| d.item.is_some());
    do_item.map(|d| d.regra).collect()
}

fn xml(nota: &InvoiceBuildData) -> String {
    fiscal_core::xml_builder::build_from_data(nota).unwrap().xml
}

/// O adaptador preenche os campos como o XSD oficial pede, e a conferência aceita.
#[test]
fn adaptador_gera_grupos_aceitos_pelo_xsd_e_pela_conferencia() {
    for nota in [
        nota_calculada("2026-12-31", "000001", 1, |_| {}),
        nota_calculada("2027-01-01", "000001", 3, |_| {}),
        nota_de_2027(),
        nota_diferida(),
        nota_da_uniao(),
    ] {
        assert_eq!(conferir_nfe(&nota), Ok(vec![]));
        let xml = xml(&nota);
        let nfe = xml.split_once("?>").map_or(xml.as_str(), |(_, nfe)| nfe);
        let lote = format!(
            "<enviNFe xmlns=\"http://www.portalfiscal.inf.br/nfe\" versao=\"4.00\">\
             <idLote>1</idLote><indSinc>1</indSinc>{nfe}</enviNFe>"
        );
        // A nota só não tem assinatura.
        let erros = fiscal_xsd::schemas::nfe_lote().validate(&lote).unwrap_err();
        assert!(
            erros.len() == 1 && erros[0].contains("Signature"),
            "{erros:?}"
        );
    }
}

#[test]
fn adaptador_escreve_reducao_diferimento_e_totais() {
    let xml = xml(&nota_diferida());
    // 10,4% x 0,4 = 4,16%: R$ 41,60, com R$ 10,40 diferidos.
    for trecho in [
        "<gCBS><pCBS>10.4000</pCBS><gDif><pDif>25.0000</pDif><vDif>10.40</vDif></gDif>\
         <gRed><pRedAliq>60.0000</pRedAliq><pAliqEfet>4.1600</pAliqEfet></gRed>\
         <vCBS>31.20</vCBS></gCBS>",
        "<vBCIBSCBS>2000.00</vBCIBSCBS>",
        "<gCBS><vDif>20.80</vDif><vDevTrib>0.00</vDevTrib><vCBS>62.40</vCBS>",
    ] {
        assert!(xml.contains(trecho), "falta {trecho} em {xml}");
    }
    // Só com o redutor, o percentual de redução é zero.
    let mut nota = nota_da_uniao();
    let red = grupo(&mut nota).g_cbs.g_red.clone().unwrap();
    assert_eq!(
        (red.p_red_aliq.as_str(), red.p_aliq_efet.as_str()),
        ("0.0000", "6.3315")
    );
}

/// Critério da fase: R$ 0,01 aceito e R$ 0,02 recusado, para mais e para menos.
#[test]
fn um_centavo_e_aceito_e_dois_sao_recusados() {
    type Campo = fn(&mut GIbsCbsData) -> &mut String;
    let casos: [(&str, Campo); 6] = [
        ("UB23-10", |g| &mut g.g_ibs_uf.g_dif.as_mut().unwrap().v_dif),
        ("UB35-10", |g| &mut g.g_ibs_uf.v_ibs_uf),
        ("UB42-10", |g| {
            &mut g.g_ibs_mun.g_dif.as_mut().unwrap().v_dif
        }),
        ("UB54-10", |g| &mut g.g_ibs_mun.v_ibs_mun),
        ("UB61-10", |g| &mut g.g_cbs.g_dif.as_mut().unwrap().v_dif),
        ("UB67-10", |g| &mut g.g_cbs.v_cbs),
    ];
    for (regra, campo) in casos {
        for (centavos, recusa) in [(-2, true), (-1, false), (1, false), (2, true)] {
            let achadas = regras_do_item(nota_diferida(), |nota| {
                let valor = campo(grupo(nota));
                let em_centavos: i64 = valor.replace('.', "").parse().unwrap();
                *valor = Cents(em_centavos + centavos).to_string();
            });
            assert_eq!(
                achadas.contains(&regra),
                recusa,
                "{regra} {centavos}: {achadas:?}"
            );
        }
    }
}

#[test]
fn divergencia_diz_o_item_a_regra_e_o_valor_esperado() {
    let mut nota = nota_de_2027();
    grupo(&mut nota).g_cbs.v_cbs = "104.02".into();
    total(&mut nota).g_cbs_v_cbs = Some("104.02".into());
    let divergencias = conferir_nfe(&nota).unwrap();
    assert_eq!(divergencias.len(), 1);
    assert_eq!(
        divergencias[0].to_string(),
        "item 1: vCBS é 104.02, mas o esperado é 104.00 (regra UB67-10, rejeição 1069)"
    );
}

/// Um caso por regra, sempre a partir de uma nota aceita.
#[test]
fn cada_regra_do_item_recusa_o_seu_erro() {
    type Caso = (
        &'static str,
        fn() -> InvoiceBuildData,
        fn(&mut InvoiceBuildData),
    );
    let casos: &[Caso] = &[
        ("UB13-10", nota_de_2027, |n| ibs_cbs(n).cst = "999".into()),
        ("UB14-10", nota_de_2027, |n| {
            ibs_cbs(n).c_class_trib = "000999".into()
        }),
        ("UB14-20", nota_de_2027, |n| {
            ibs_cbs(n).c_class_trib = "200003".into()
        }),
        ("UB13-20", nota_de_2027, |n| {
            ibs_cbs(n).cst = "410".into();
            ibs_cbs(n).c_class_trib = "410999".into();
        }),
        ("UB13-30", nota_de_2027, |n| ibs_cbs(n).g_ibs_cbs = None),
        ("UB13-39", nota_de_2027, |n| {
            ibs_cbs(n).g_ibs_cbs = None;
            ibs_cbs(n).g_ibs_cbs_mono = Some(GIbsCbsMonoData::new("1.00", "1.00"));
        }),
        ("UB13-44", nota_de_2027, |n| {
            ibs_cbs(n).g_transf_cred = Some(GTransfCredData::new("1.00", "1.00"))
        }),
        ("UB13-45", nota_de_2027, |n| {
            ibs_cbs(n).cst = "800".into();
            ibs_cbs(n).c_class_trib = "800001".into();
        }),
        ("UB16a-10", nota_de_2027, |n| {
            grupo(n).g_red_bc = Some(GRedBcData::new().v_red_bc_ibs("0.00"))
        }),
        ("UB16a-20", nota_de_2027, |n| {
            n.items[0].bem_capital_usado = Some(BemCapitalUsado::Venda)
        }),
        ("UB16a-30", nota_de_2027, |n| {
            grupo(n).g_red_bc = Some(GRedBcData::new())
        }),
        ("UB16b-10", nota_de_2027, |n| {
            grupo(n).g_red_bc = Some(GRedBcData::new().v_red_bc_ibs("1000.01"))
        }),
        ("UB16c-10", nota_de_2027, |n| {
            grupo(n).g_red_bc = Some(GRedBcData::new().v_red_bc_cbs("1000.01"))
        }),
        ("UB18-10", nota_de_2027, |n| {
            grupo(n).g_ibs_uf.p_ibs_uf = "0.10".into()
        }),
        ("UB37-10", nota_de_2027, |n| {
            grupo(n).g_ibs_mun.p_ibs_mun = "0.00".into()
        }),
        ("UB56-20", nota_de_2027, |n| {
            grupo(n).g_cbs.p_cbs = "0.90".into()
        }),
        ("UB18-20", nota_da_uniao, |n| {
            grupo(n).g_ibs_uf.p_ibs_uf = "0.05".into()
        }),
        ("UB37-20", nota_da_uniao, |n| {
            grupo(n).g_ibs_mun.p_ibs_mun = "0.05".into()
        }),
        ("UB56-20", nota_da_uniao, |n| {
            grupo(n).g_cbs.p_cbs = "10.40".into()
        }),
        ("UB22-10", nota_de_2027, |n| {
            grupo(n).g_ibs_uf.g_dif = Some(GDifData::new("0.00", "0.00"))
        }),
        ("UB22-20", nota_diferida, |n| grupo(n).g_ibs_uf.g_dif = None),
        ("UB40-20", nota_de_2027, |n| {
            grupo(n).g_ibs_mun.g_dif = Some(GDifData::new("0.00", "0.00"))
        }),
        ("UB40-10", nota_diferida, |n| {
            grupo(n).g_ibs_mun.g_dif = None
        }),
        ("UB59-20", nota_de_2027, |n| {
            grupo(n).g_cbs.g_dif = Some(GDifData::new("0.00", "0.00"))
        }),
        ("UB59-10", nota_diferida, |n| grupo(n).g_cbs.g_dif = None),
        ("UB26-10", nota_de_2027, |n| {
            grupo(n).g_ibs_uf.g_red = Some(GRedData::new("0.00", "0.05"))
        }),
        ("UB26-20", nota_diferida, |n| grupo(n).g_ibs_uf.g_red = None),
        ("UB26-20", nota_da_uniao, |n| grupo(n).g_ibs_uf.g_red = None),
        ("UB45-10", nota_de_2027, |n| {
            grupo(n).g_ibs_mun.g_red = Some(GRedData::new("0.00", "0.05"))
        }),
        ("UB45-20", nota_diferida, |n| {
            grupo(n).g_ibs_mun.g_red = None
        }),
        ("UB64-10", nota_de_2027, |n| {
            grupo(n).g_cbs.g_red = Some(GRedData::new("0.00", "10.40"))
        }),
        ("UB64-20", nota_diferida, |n| grupo(n).g_cbs.g_red = None),
        ("UB27-10", nota_diferida, |n| {
            grupo(n).g_ibs_uf.g_red = Some(GRedData::new("50.00", "0.025"))
        }),
        ("UB46-10", nota_diferida, |n| {
            grupo(n).g_ibs_mun.g_red = Some(GRedData::new("50.00", "0.025"))
        }),
        ("UB65-10", nota_da_uniao, |n| {
            grupo(n).g_cbs.g_red.as_mut().unwrap().p_red_aliq = "10.00".into()
        }),
        ("UB28-10", nota_diferida, |n| {
            grupo(n).g_ibs_uf.g_red.as_mut().unwrap().p_aliq_efet = "0.0201".into()
        }),
        ("UB47-10", nota_diferida, |n| {
            grupo(n).g_ibs_mun.g_red.as_mut().unwrap().p_aliq_efet = "0.0199".into()
        }),
        ("UB66-10", nota_da_uniao, |n| {
            grupo(n).g_cbs.g_red.as_mut().unwrap().p_aliq_efet = "6.3314".into()
        }),
        ("UB24-10", nota_de_2027, |n| {
            grupo(n).g_ibs_uf.g_dev_trib = Some(GDevTribData::new("0.00"))
        }),
        ("UB43-10", nota_de_2027, |n| {
            grupo(n).g_ibs_mun.g_dev_trib = Some(GDevTribData::new("0.00"))
        }),
        // Um centavo no vIBS já é recusado: a regra não dá tolerância.
        ("UB54a-10", nota_de_2027, |n| {
            grupo(n).v_ibs = Some("1.01".into())
        }),
        ("UB54a-10", nota_de_2027, |n| grupo(n).v_ibs = None),
        ("UB56a-20", nota_de_2027, |n| {
            n.purpose_code = Some(4);
            grupo(n).g_cbs.ind_transicao_408 = true;
        }),
        ("UB82a-10", nota_da_uniao, |n| {
            ibs_cbs(n).g_trib_compra_gov = None
        }),
        ("UB82a-30", nota_de_2027, |n| {
            ibs_cbs(n).g_trib_compra_gov = Some(GTribCompraGovData::new(
                "0.05", "0.50", "0.05", "0.50", "10.40", "104.00",
            ))
        }),
    ];
    for (regra, partida, alterar) in casos {
        let achadas = regras_do_item(partida(), alterar);
        assert!(achadas.contains(regra), "{regra}: {achadas:?}");
    }
}

#[test]
fn regras_so_da_nfce() {
    let nfce = || {
        let mut nota = nota_de_2027();
        nota.model = InvoiceModel::Nfce;
        nota
    };
    assert_eq!(regras_do_item(nfce(), |_| {}), [""; 0]);
    type Caso = (&'static str, fn(&mut InvoiceBuildData));
    let casos: [Caso; 3] = [
        ("UB14-25", |n| ibs_cbs(n).c_class_trib = "000003".into()),
        ("UB56a-10", |n| grupo(n).g_cbs.ind_transicao_408 = true),
        ("UB62-10", |n| {
            grupo(n).g_cbs.g_dev_trib = Some(GDevTribData::new("0.00"))
        }),
    ];
    for (regra, alterar) in casos {
        assert_eq!(regras_do_item(nfce(), alterar), [regra]);
    }
}

/// A redução da base entra no valor, mas não no diferimento, e a devolução é
/// descontada (UB35-10 e UB67-10).
#[test]
fn reducao_da_base_e_devolucao_entram_no_valor() {
    let mut nota = nota_diferida();
    nota.items.truncate(1);
    nota.items[0].bem_capital_usado = Some(BemCapitalUsado::Revenda);
    let g = grupo(&mut nota);
    g.g_red_bc = Some(GRedBcData::new().v_red_bc_cbs("400.00"));
    g.g_cbs.g_dev_trib = Some(GDevTribData::new("1.00"));
    // (1000 - 400) x 4,16% - 10,40 - 1,00 = 13,56
    g.g_cbs.v_cbs = "13.56".into();
    let divergencias = conferir_nfe(&nota).unwrap();
    assert!(
        divergencias.iter().all(|d| d.item.is_none()),
        "{divergencias:?}"
    );
    grupo(&mut nota).g_cbs.v_cbs = "13.58".into();
    assert!(regras(&nota).contains(&("UB67-10", 1069)));
}

#[test]
fn aliquotas_de_2026_valem_ate_o_fim_de_fevereiro_de_2027() {
    let com_data = |data: &str, homologacao: bool, uf: &str, mun: &str, cbs: &str| {
        let mut nota = nota(data);
        if homologacao {
            nota.environment = SefazEnvironment::Homologation;
        }
        // Base zero: só a alíquota está em conferência.
        let g = GIbsCbsData::new(
            "0.00",
            GIbsUfData::new(uf, "0.00"),
            GIbsMunData::new(mun, "0.00"),
            GCbsData::new(cbs, "0.00"),
        );
        nota.items
            .push(produto(1, IbsCbsData::new("000", "000001").g_ibs_cbs(g)));
        nota.ibs_cbs_tot = Some(IbsCbsTotData::new("0.00"));
        regras(&nota)
            .into_iter()
            .map(|(r, _)| r)
            .collect::<Vec<_>>()
    };
    let de_2026 = ["0.10", "0", "0.90"];
    let de_2027 = ["0.05", "0.0500", "10.40"];
    let conferir =
        |data, homologacao, [uf, mun, cbs]: [&str; 3]| com_data(data, homologacao, uf, mun, cbs);
    let recusadas_em_2027 = ["UB18-10", "UB37-10", "UB56-20"];
    let nenhuma: [&str; 0] = [];
    assert_eq!(conferir("2026-12-31", false, de_2026), nenhuma);
    assert_eq!(
        conferir("2026-12-31", false, de_2027),
        ["UB18-10", "UB37-10", "UB56-10"]
    );
    assert_eq!(conferir("2026-12-31", true, de_2027), nenhuma);
    assert_eq!(conferir("2027-02-28", false, de_2026), nenhuma);
    assert_eq!(conferir("2027-02-28", false, de_2027), nenhuma);
    assert_eq!(conferir("2027-03-01", false, de_2026), recusadas_em_2027);
    assert_eq!(conferir("2027-03-01", true, de_2026), recusadas_em_2027);
    assert_eq!(conferir("2027-03-01", false, de_2027), nenhuma);
}

#[test]
fn excecoes_da_aliquota() {
    let com_aliquotas_zero = |nota: &mut InvoiceBuildData| {
        let g = grupo(nota);
        g.g_ibs_uf = GIbsUfData::new("0.00", "0.00");
        g.g_ibs_mun = GIbsMunData::new("0.00", "0.00");
        g.g_cbs = GCbsData::new("0.00", "0.00");
        g.v_ibs = Some("0.00".into());
    };
    let nenhuma: [&str; 0] = [];

    let todas = ["UB18-10", "UB37-10", "UB56-20"];
    let com_tipo = |nota: InvoiceBuildData, finalidade, tipo: &str| {
        regras_do_item(nota, |n| {
            com_aliquotas_zero(n);
            n.purpose_code = Some(finalidade);
            n.recipient = None;
            match finalidade {
                5 => n.tp_nf_credito = Some(tipo.into()),
                6 => n.tp_nf_debito = Some(tipo.into()),
                _ => {}
            }
        })
    };

    // Devolução, complementar e alguns tipos de crédito e de débito dispensam a regra.
    let dispensadas = [(2, ""), (4, ""), (5, "01"), (5, "03"), (5, "04"), (5, "06")];
    for (finalidade, tipo) in dispensadas.into_iter().chain([(6, "04"), (6, "09")]) {
        let achadas = com_tipo(nota_de_2027(), finalidade, tipo);
        assert_eq!(achadas, nenhuma, "{finalidade} {tipo}");
    }
    for (finalidade, tipo) in [(5, "02"), (5, "05"), (6, "01"), (6, "06"), (6, "07")] {
        let achadas = com_tipo(nota_de_2027(), finalidade, tipo);
        assert_eq!(achadas, todas, "{finalidade} {tipo}");
    }
    // Em 2026 a CBS só é dispensada na redução de valores.
    let de_2026 = || nota_calculada("2026-12-31", "000001", 1, |_| {});
    for (finalidade, tipo) in [(4, ""), (5, "01"), (6, "04")] {
        let achadas = com_tipo(de_2026(), finalidade, tipo);
        assert_eq!(achadas, ["UB56-10"], "{finalidade} {tipo}");
    }
    assert_eq!(com_tipo(de_2026(), 5, "04"), nenhuma);
    // O Simples com excesso dispensa só a CBS, e só sem tpRegimeIBSCBS.
    let excesso = |regime: Option<&str>| {
        regras_do_item(nota_de_2027(), |n| {
            com_aliquotas_zero(n);
            n.issuer.tax_regime = TaxRegime::SimplesExcess;
            n.issuer.tp_regime_ibs_cbs = regime.map(Into::into);
        })
    };
    assert_eq!(excesso(None), ["UB18-10", "UB37-10"]);
    assert_eq!(excesso(Some("1")), todas);
    // A transição do art. 408 permite a CBS zerada.
    let achadas = regras_do_item(nota_de_2027(), |n| {
        com_aliquotas_zero(n);
        grupo(n).g_cbs.ind_transicao_408 = true;
    });
    assert_eq!(achadas, ["UB18-10", "UB37-10"]);
    // Com tributação regular, as três têm de ser zero.
    let suspensao = |n: &mut InvoiceBuildData| {
        ibs_cbs(n).cst = "550".into();
        ibs_cbs(n).c_class_trib = "550001".into();
        ibs_cbs(n).g_trib_regular = Some(GTribRegularData::new(
            "000", "000001", "0.05", "0.50", "0.05", "0.50", "10.40", "104.00",
        ));
    };
    assert_eq!(
        regras_do_item(nota_de_2027(), suspensao),
        ["UB18-10", "UB37-10", "UB56-20"]
    );
    let achadas = regras_do_item(nota_de_2027(), |n| {
        suspensao(n);
        com_aliquotas_zero(n);
    });
    assert_eq!(achadas, nenhuma);
}

#[test]
fn tributacao_regular() {
    let suspensao = || {
        let mut nota = nota_calculada("2027-03-01", "550001", 1, |i| {
            for p in [&mut i.ibs_uf, &mut i.ibs_mun, &mut i.cbs] {
                p.aliquota = Rate4(0);
            }
        });
        ibs_cbs(&mut nota).g_trib_regular = Some(GTribRegularData::new(
            "000", "000001", "0.05", "0.50", "0.05", "0.50", "10.40", "104.00",
        ));
        nota
    };
    type Alteracao = fn(&mut GTribRegularData);
    let casos: [(&[&str], Alteracao); 7] = [
        (&["UB69-10"], |g| g.cst_reg = "999".into()),
        (&["UB70-10"], |g| g.c_class_trib_reg = "000999".into()),
        (&["UB72-10"], |g| g.v_trib_reg_ibs_uf = "0.52".into()),
        (&["UB72b-10"], |g| g.v_trib_reg_ibs_mun = "0.48".into()),
        (&["UB72d-10"], |g| g.v_trib_reg_cbs = "104.02".into()),
        (&[], |g| g.v_trib_reg_cbs = "103.99".into()),
        (&[], |_| {}),
    ];
    for (esperadas, alterar) in casos {
        let achadas = regras_do_item(suspensao(), |n| {
            alterar(ibs_cbs(n).g_trib_regular.as_mut().unwrap())
        });
        assert_eq!(achadas, esperadas);
    }
    let sem_grupo = regras_do_item(suspensao(), |n| ibs_cbs(n).g_trib_regular = None);
    assert_eq!(sem_grupo, ["UB68-10"]);
    let indevido = regras_do_item(nota_de_2027(), |n| {
        ibs_cbs(n).g_trib_regular = Some(GTribRegularData::new(
            "000", "000001", "0.05", "0.50", "0.05", "0.50", "10.40", "104.00",
        ));
    });
    assert_eq!(indevido, ["UB68-11"]);
}

#[test]
fn compra_governamental() {
    // Quatro centavos de diferença na soma ainda são aceitos.
    for (v_trib_cbs, esperadas) in [("62.76", vec![]), ("62.77", vec!["UB82a-20"])] {
        let achadas = regras_do_item(nota_da_uniao(), |n| {
            ibs_cbs(n).g_trib_compra_gov.as_mut().unwrap().v_trib_cbs = v_trib_cbs.into()
        });
        assert_eq!(achadas, esperadas, "{v_trib_cbs}");
    }
    // Até 28/02/2027, a CBS da União ainda é a padrão (UB56-20, exceção 6).
    for (data, esperadas) in [("2027-02-28", vec![]), ("2027-03-01", vec!["UB56-20"])] {
        let mut nota = nota_da_uniao();
        nota.issued_at = format!("{data}T10:00:00-03:00").parse().unwrap();
        grupo(&mut nota).g_cbs.p_cbs = "10.40".into();
        // 10,4% x (1 - 0,397) = 6,2712%
        grupo(&mut nota).g_cbs.g_red = Some(GRedData::new("0.00", "6.2712"));
        grupo(&mut nota).g_cbs.v_cbs = "62.71".into();
        total(&mut nota).g_cbs_v_cbs = Some("62.71".into());
        ibs_cbs(&mut nota)
            .g_trib_compra_gov
            .as_mut()
            .unwrap()
            .v_trib_cbs = "62.11".into();
        let achadas: Vec<_> = regras(&nota).into_iter().map(|(r, _)| r).collect();
        assert_eq!(achadas, esperadas, "{data}");
    }
    // Estados e DF recebem o IBS inteiro na parcela da UF; municípios, na deles.
    for (ente, [uf, mun]) in [("2", [1_000, 0]), ("3", [1_000, 0]), ("4", [0, 1_000])] {
        let mut nota = nota_da_uniao();
        nota.compra_gov.as_mut().unwrap().tp_ente_gov = ente.into();
        let aliquotas = Aliquotas {
            ibs_uf: Rate4(uf),
            ibs_mun: Rate4(mun),
            cbs: Rate4(104_000),
        };
        let mut item = Item::new(Cents(100_000), aliquotas);
        for p in [&mut item.ibs_uf, &mut item.ibs_mun, &mut item.cbs] {
            p.redutor = Some(Rate4(397_000));
        }
        let calculado = item.calcular().unwrap();
        *grupo(&mut nota) = nfe::grupo(&calculado);
        nota.ibs_cbs_tot = Some(nfe::total(&totalizar(&[calculado]).unwrap()));
        assert_eq!(regras(&nota), [], "ente {ente}");
        // Com as alíquotas da União, as três são recusadas.
        *grupo(&mut nota) = grupo(&mut nota_da_uniao()).clone();
        let achadas = regras(&nota);
        let da_parcela = if ente == "4" { "UB37-20" } else { "UB18-20" };
        for regra in [da_parcela, "UB56-20"] {
            assert!(
                achadas.iter().any(|(r, _)| *r == regra),
                "{ente}: {achadas:?}"
            );
        }
    }
}

#[test]
fn area_incentivada() {
    let incentivada = || {
        let mut nota = nota_calculada("2027-03-01", "000001", 1, |i| i.cbs.aliquota = Rate4(0));
        nota.issuer.isuf_emit = Some("100000001".into());
        grupo(&mut nota).g_cbs.g_alc_zfm_cbs = Some(GAlcZfmCbsData::new("1", "10.40", "104.00"));
        nota
    };
    fn zfm(n: &mut InvoiceBuildData) -> &mut GAlcZfmCbsData {
        grupo(n).g_cbs.g_alc_zfm_cbs.as_mut().unwrap()
    }
    let nenhuma: &[&str] = &[];
    type Caso = (&'static [&'static str], fn(&mut InvoiceBuildData));
    let casos: [Caso; 10] = [
        (nenhuma, |_| {}),
        (&["UB66a-10"], |n| n.issuer.isuf_emit = None),
        (&["UB66a-20"], |n| {
            n.issuer.city_code = IbgeCode("1400100".into())
        }),
        (&["UB66a-20"], |n| n.recipient = None),
        (&["UB66a-20"], |n| n.items[0].ncm = "22030000".into()),
        (&["UB66a-20"], |n| n.items[0].ncm = "33011990".into()),
        (nenhuma, |n| n.items[0].ncm = "33030010".into()),
        (&["UB66c-10"], |n| zfm(n).tp_alc_zfm_cbs = "2".into()),
        (&["UB66e-10"], |n| zfm(n).v_trib_reg_cbs = "104.02".into()),
        (&["UB56-20", "UB67-10"], |n| {
            grupo(n).g_cbs.p_cbs = "10.40".into()
        }),
    ];
    for (esperadas, alterar) in casos {
        assert_eq!(regras_do_item(incentivada(), alterar), esperadas);
    }
    // Em 2026 a alíquota zero depende só do lugar e do produto.
    let mut nota = nota_calculada("2026-12-31", "000001", 1, |i| i.cbs.aliquota = Rate4(0));
    assert_eq!(regras(&nota), []);
    nota.items[0].ncm = "87032100".into();
    assert_eq!(regras(&nota), [("UB56-10", 1037)]);
    // Em 2026, gALCZFMCBS não obriga a alíquota zero.
    let mut nota = nota_calculada("2026-12-31", "000001", 1, |_| {});
    nota.issuer.isuf_emit = Some("100000001".into());
    grupo(&mut nota).g_cbs.g_alc_zfm_cbs = Some(GAlcZfmCbsData::new("1", "0.90", "9.00"));
    assert_eq!(regras(&nota), []);
}

/// Crédito presumido que a tabela manda deduzir sai do `vIBS` (UB54a-10).
#[test]
fn credito_presumido_deduzido_do_ibs() {
    let mut nota = nota_de_2027();
    let credito = |codigo| {
        GCredPresOperData::new("1000.00", codigo)
            .g_ibs_cred_pres(GIbsCredPresData::with_cred_pres("0.04", "0.40"))
    };
    ibs_cbs(&mut nota).g_cred_pres_oper = Some(credito("04"));
    grupo(&mut nota).v_ibs = Some("0.60".into());
    total(&mut nota).g_ibs_v_ibs = Some("0.60".into());
    total(&mut nota).g_ibs_v_cred_pres = Some("0.40".into());
    assert_eq!(regras(&nota), []);
    // O código 01 não deduz.
    ibs_cbs(&mut nota).g_cred_pres_oper = Some(credito("01"));
    assert_eq!(regras(&nota), [("UB54a-10", 1150)]);
}

/// Os totais são exatos: um centavo já é recusado.
#[test]
fn cada_total_e_a_soma_dos_itens() {
    let mut nota = nota_diferida();
    ibs_cbs(&mut nota).g_estorno_cred = Some(GEstornoCredData::new("1.00", "2.00"));
    total(&mut nota).g_estorno_cred_v_ibs_est_cred = Some("1.00".into());
    total(&mut nota).g_estorno_cred_v_cbs_est_cred = Some("2.00".into());
    assert_eq!(regras(&nota), []);

    type Campo = fn(&mut IbsCbsTotData) -> &mut Option<String>;
    let casos: [(&str, u16, Campo); 14] = [
        ("W38-10", 1077, |t| &mut t.g_ibs_uf_v_dif),
        ("W39-10", 1078, |t| &mut t.g_ibs_uf_v_dev_trib),
        ("W41-10", 1080, |t| &mut t.g_ibs_uf_v_ibs_uf),
        ("W43-10", 1081, |t| &mut t.g_ibs_mun_v_dif),
        ("W44-10", 1082, |t| &mut t.g_ibs_mun_v_dev_trib),
        ("W46-10", 1084, |t| &mut t.g_ibs_mun_v_ibs_mun),
        ("W47-10", 1085, |t| &mut t.g_ibs_v_ibs),
        ("W48-10", 1086, |t| &mut t.g_ibs_v_cred_pres),
        ("W53-10", 1088, |t| &mut t.g_cbs_v_dif),
        ("W54-10", 1089, |t| &mut t.g_cbs_v_dev_trib),
        ("W56-10", 1091, |t| &mut t.g_cbs_v_cbs),
        ("W56a-10", 1087, |t| &mut t.g_cbs_v_cred_pres),
        ("W59f-10", 1176, |t| &mut t.g_estorno_cred_v_ibs_est_cred),
        ("W59g-10", 1177, |t| &mut t.g_estorno_cred_v_cbs_est_cred),
    ];
    for (regra, rejeicao, campo) in casos {
        let mut nota = nota.clone();
        let valor = campo(total(&mut nota));
        let em_centavos: i64 = valor
            .as_deref()
            .unwrap_or("0")
            .replace('.', "")
            .parse()
            .unwrap();
        *valor = Some(Cents(em_centavos + 1).to_string());
        assert_eq!(regras(&nota), [(regra, rejeicao)]);
    }

    let mut sem_total = nota.clone();
    sem_total.ibs_cbs_tot = None;
    assert_eq!(regras(&sem_total), [("W34-20", 1119)]);
    nota.items.iter_mut().for_each(|i| i.ibs_cbs = None);
    assert_eq!(regras(&nota)[0], ("W34-10", 1118));
}

#[test]
fn v_item_e_v_nf_tot() {
    let regras = |nota: &InvoiceBuildData| -> Vec<_> {
        let divergencias = conferir_valor_total_nfe(nota).unwrap();
        divergencias.iter().map(|d| (d.item, d.regra)).collect()
    };
    let (item, da_nota) = ((Some(1), "VB01-10"), (None, "W60-10"));

    // O método padrão soma os tributos só no vNFTot.
    let mut nota = nota_de_2027();
    assert_eq!(regras(&nota), [item, da_nota]);
    let antes = nota_calculada("2027-02-28", "000001", 1, |_| {});
    assert_eq!(regras(&antes), [da_nota]);

    nota.calculation_method = CalculationMethod::RtcByDate;
    assert_eq!(regras(&nota), []);
    nota.v_nf_tot_override = Some(Cents(110_501));
    assert_eq!(regras(&nota), [da_nota]);
    nota.v_nf_tot_override = None;
    nota.items[0].v_item = Some(Cents(100_000));
    assert_eq!(regras(&nota), [item]);
    // A importação não segue a regra, e o faturamento direto de veículos segue outra.
    let mut importacao = nota.clone();
    importacao.items[0].cfop = "3102".into();
    assert_eq!(regras(&importacao), []);
    for (tp_op, esperadas) in [("1", vec![item]), ("2", vec![(Some(1), "VB01-20")])] {
        let mut veiculo = nota.clone();
        veiculo.items[0].veic_prod = Some(veic_prod(tp_op));
        assert_eq!(regras(&veiculo), esperadas, "tpOp {tp_op}");
    }

    // A opção que tira a ST do vNF não mexe em vItem nem em vNFTot.
    let mut direto = nota_de_2027();
    direto.calculation_method = CalculationMethod::RtcByDate;
    direto.faturamento_direto_sem_st = true;
    direto.items[0].icms_cst = "10".into();
    direto.items[0].icms_mod_bc = Some(3);
    direto.items[0].icms_mod_bc_st = Some(4);
    direto.items[0].icms_v_bc_st = Some(Cents(100_000));
    direto.items[0].icms_p_icms_st = Some(Rate(1_200));
    direto.items[0].icms_v_icms_st = Some(Cents(12_000));
    direto.items[0].veic_prod = Some(veic_prod("2"));
    assert_eq!(regras(&direto), []);

    // O item com indTot 0 não entra no vNFTot.
    let mut nota = nota_calculada("2027-03-01", "000001", 2, |_| {});
    nota.calculation_method = CalculationMethod::RtcByDate;
    nota.items[1].ind_tot = Some(0);
    assert_eq!(regras(&nota), []);
}

fn veic_prod(tp_op: &str) -> VeicProdData {
    serde_json::from_value(serde_json::json!({
        "tpOp": tp_op, "chassi": "", "cCor": "", "xCor": "", "pot": "", "cilin": "",
        "pesoL": "", "pesoB": "", "nSerie": "", "tpComb": "", "nMotor": "", "cmt": "",
        "dist": "", "anoMod": "", "anoFab": "", "tpPint": "", "tpVeic": "", "espVeic": "",
        "vin": "", "condVeic": "", "cMod": "", "cCorDenatran": "", "lota": "", "tpRest": "",
    }))
    .unwrap()
}

#[test]
fn o_que_nao_da_para_conferir_vira_erro() {
    let mut antiga = nota_de_2027();
    antiga.schema_version = SchemaVersion::PL009;
    assert_eq!(conferir_nfe(&antiga), Err(Erro::LeiauteSemIbsCbs));
    assert_eq!(
        conferir_valor_total_nfe(&antiga),
        Err(Erro::LeiauteSemIbsCbs)
    );

    for texto in [
        "",
        "1,00",
        "-1.00",
        "1.",
        ".5",
        "1.000",
        "12345678901234.00",
        "abc",
    ] {
        let mut nota = nota_de_2027();
        grupo(&mut nota).g_cbs.v_cbs = texto.into();
        let esperado = Erro::NumeroInvalido {
            campo: "vCBS",
            valor: texto.into(),
        };
        assert_eq!(conferir_nfe(&nota), Err(esperado));
    }

    let mut nota = nota_de_2027();
    nota.issued_at = "2028-01-01T10:00:00-03:00".parse().unwrap();
    assert!(matches!(
        conferir_nfe(&nota),
        Err(Erro::AliquotaNaoPublicada { .. })
    ));
}

/// A conferência compara `pRedAliq` com a tabela mesmo quando só a compra
/// governamental exige o grupo, e aí ele tem de ser zero.
#[test]
fn cst_sem_reducao_tem_percentual_zero_na_tabela() {
    for classe in CCLASSTRIB {
        if classe.regra(Grupo::Reducao) == Regra::Veda {
            let reducoes = (classe.reducao_ibs, classe.reducao_cbs);
            assert_eq!(reducoes, (Rate4(0), Rate4(0)), "{}", classe.codigo);
        }
    }
}

/// A conferência só lê: a nota sai igual antes e depois.
#[test]
fn conferir_nao_altera_a_nota() {
    let nota = nota_diferida();
    let antes = serde_json::to_string(&nota).unwrap();
    conferir_nfe(&nota).unwrap();
    conferir_valor_total_nfe(&nota).unwrap();
    assert_eq!(serde_json::to_string(&nota).unwrap(), antes);
}

/// O total do Simples Nacional existe se algum item tem `gTribSN` (W59h a W59j).
#[test]
fn totais_do_simples_nacional() {
    let mut nota = nota_calculada("2027-03-01", "000001", 2, |_| {});
    nota.issuer.tax_regime = TaxRegime::SimplesNacional;
    for item in &mut nota.items {
        let ibs_cbs = item.ibs_cbs.as_mut().unwrap();
        let simples = GTribSnData::new(GTributoSnData::new("1.20", "12.00"));
        ibs_cbs.g_trib_sn = Some(simples.g_ibs_sn(GTributoSnData::new("0.20", "2.00")));
    }
    assert_eq!(regras(&nota), [("W59h-10", 1275)]);
    total(&mut nota).g_trib_sn_v_ibs_sn = Some("4.00".into());
    total(&mut nota).g_trib_sn_v_cbs_sn = Some("24.00".into());
    assert_eq!(regras(&nota), []);
    total(&mut nota).g_trib_sn_v_ibs_sn = Some("4.01".into());
    total(&mut nota).g_trib_sn_v_cbs_sn = Some("23.99".into());
    assert_eq!(regras(&nota), [("W59i-10", 1277), ("W59j-10", 1284)]);
    for item in &mut nota.items {
        item.ibs_cbs.as_mut().unwrap().g_trib_sn = None;
    }
    assert_eq!(regras(&nota), [("W59h-20", 1276)]);
}

fn calculada(data: &str, itens: &[nfe::ItemDaNota]) -> Result<InvoiceBuildData, Erro> {
    let calculo = nfe::calcular(data.parse().unwrap(), itens)?;
    let mut nota = nota(data);
    nota.items = (1..)
        .zip(calculo.itens)
        .map(|(n, d)| produto(n, d))
        .collect();
    nota.ibs_cbs_tot = Some(calculo.total);
    Ok(nota)
}

/// O que `calcular` devolve passa na conferência, com a redução da tabela.
#[test]
fn nota_calculada_pelos_codigos() {
    let mut diferido = nfe::ItemDaNota::new("515", "515001", Cents(100_000));
    diferido.diferimento = Some(Rate4(250_000));
    let itens = [
        nfe::ItemDaNota::new("000", "000001", Cents(100_000)),
        nfe::ItemDaNota::new("200", "200034", Cents(100_000)),
        nfe::ItemDaNota::new("410", "410001", Cents(100_000)),
        diferido,
    ];
    let nota = calculada("2027-03-01", &itens).unwrap();
    assert_eq!(regras(&nota), []);
    assert!(nota.items[2].ibs_cbs.as_ref().unwrap().g_ibs_cbs.is_none());
    let total = nota.ibs_cbs_tot.as_ref().unwrap();
    assert_eq!(total.v_bc_ibs_cbs, "3000.00");
    // 104,00 + 41,60 + 41,60 × 75%
    assert_eq!(total.g_cbs_v_cbs.as_deref(), Some("176.80"));
}

/// Todo código da NF-e ou é calculado sem divergência de valor, ou é recusado.
#[test]
fn calcular_nao_devolve_grupo_incompleto() {
    let mut calculados = 0;
    for classe in CCLASSTRIB.iter().filter(|c| c.aceita(Documento::Nfe)) {
        let cst = &classe.codigo[..3];
        let mut item = nfe::ItemDaNota::new(cst, classe.codigo, Cents(100_000));
        item.diferimento =
            (classe.regra(Grupo::Diferimento) == Regra::Exige).then_some(Rate4(250_000));
        let Ok(nota) = calculada("2027-03-01", &[item]) else {
            continue;
        };
        calculados += 1;
        assert_eq!(regras(&nota), [], "{}", classe.codigo);
    }
    assert!(calculados > 50, "só {calculados} códigos calculados");
}

#[test]
fn calcular_recusa_o_que_nao_cobre() {
    let erro = |cst, classe, diferimento| {
        let mut item = nfe::ItemDaNota::new(cst, classe, Cents(100_000));
        item.diferimento = diferimento;
        calculada("2027-03-01", &[item]).unwrap_err()
    };
    let grupo = |codigo, grupo| Erro::GrupoNaoCalculado { codigo, grupo };
    assert_eq!(
        erro("550", "550001", None),
        grupo("550001", Grupo::TributacaoRegular)
    );
    assert_eq!(
        erro("620", "620001", None),
        grupo("620001", Grupo::IbsCbsMono)
    );
    assert_eq!(
        erro("515", "515001", None),
        Erro::DiferimentoIncompativel("515001")
    );
    assert_eq!(
        erro("000", "000001", Some(Rate4(1))),
        Erro::DiferimentoIncompativel("000001")
    );
    assert_eq!(
        erro("510", "510001", Some(Rate4(250_000))),
        Erro::AliquotaForaDaTabela("510001")
    );
}
