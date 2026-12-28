//! Prévia e conferência da NFS-e nacional 1.02. Os valores esperados foram calculados à
//! mão pelas fórmulas do Anexo I v1.02.

use fiscal_core::FiscalDate;
use fiscal_core::newtypes::{Cents, Rate4};
use fiscal_ibscbs::nfse::*;
use fiscal_ibscbs::{Aliquotas, Divergencia, Erro};

type Alteracao = fn(&mut IbsCbs);

fn data(texto: &str) -> FiscalDate {
    texto.parse().unwrap()
}

/// Operação de R$ 10.000,00 com `gIBSCBS` vazio.
fn operacao(competencia: &str, cst: &str, c_class_trib: &str) -> Operacao {
    let mut op = Operacao::new(data(competencia), Cents(1_000_000), cst, c_class_trib);
    op.c_trib_nac = "010101".into();
    op.g_ibs_cbs = Some(GrupoDps::default());
    op
}

/// Serviço de R$ 1.000,00 com desconto de R$ 50,00, ISSQN de 5%, PIS e COFINS.
fn com_descontos(competencia: &str) -> Operacao {
    let mut op = operacao(competencia, "000", "000001");
    op.v_serv = Cents(100_000);
    op.v_desc_incond = Cents(5_000);
    op.v_issqn = Cents(4_750);
    op.v_pis = Cents(618);
    op.v_cofins = Cents(2_850);
    op.v_liq = Cents(95_000);
    op
}

fn diferida() -> Operacao {
    let mut op = operacao("2027-03-01", "515", "515001");
    let p_dif = Rate4(400_000);
    op.g_ibs_cbs.as_mut().unwrap().diferimento = Some(PorTributo {
        ibs_uf: p_dif,
        ibs_mun: p_dif,
        cbs: p_dif,
    });
    op
}

fn previa(op: &Operacao) -> IbsCbs {
    let aliquotas = Aliquotas::vigentes(op.competencia).unwrap();
    prever(op, aliquotas).unwrap().unwrap()
}

fn codigos(divergencias: &[Divergencia]) -> Vec<&'static str> {
    for d in divergencias {
        match d.rejeicao {
            Some(rejeicao) => assert_eq!(d.regra, format!("E{rejeicao:04}"), "{d}"),
            None => assert!([GRUPO_AUSENTE, CREDITO_PRESUMIDO].contains(&d.regra), "{d}"),
        }
    }
    divergencias.iter().map(|d| d.regra).collect()
}

/// Altera a prévia e devolve os códigos apontados.
fn conferir(op: &Operacao, alterar: impl FnOnce(&mut IbsCbs)) -> Vec<&'static str> {
    let mut g = previa(op);
    alterar(&mut g);
    codigos(&conferir_nfse(op, Some(&g)).unwrap())
}

fn aliquotas(g: &mut IbsCbs) -> &mut PorTributo<Aliquota> {
    &mut g.valores.as_mut().unwrap().aliquotas
}

fn ibs(g: &mut IbsCbs) -> &mut TotalIbs {
    g.g_ibs.as_mut().unwrap()
}

fn cbs(g: &mut IbsCbs) -> &mut Total {
    g.g_cbs.as_mut().unwrap()
}

#[test]
fn pis_e_cofins_saem_da_base_so_em_2026() {
    // 1000 - 50 - 47,50 - 6,18 - 28,50
    let g = previa(&com_descontos("2026-12-31"));
    assert_eq!(g.valores.as_ref().unwrap().v_bc, Some(Cents(86_782)));
    let ibs = g.g_ibs.unwrap();
    assert_eq!(ibs.uf.valor, Cents(87));
    assert_eq!(ibs.mun.valor, Cents(0));
    assert_eq!(ibs.v_ibs_tot, Cents(87));
    assert_eq!(g.g_cbs.unwrap().valor, Cents(781));
    // Em 2026, o total é o valor líquido.
    assert_eq!(g.v_tot_nf, Cents(95_000));

    // 1000 - 50 - 47,50
    let g = previa(&com_descontos("2027-01-01"));
    assert_eq!(g.valores.as_ref().unwrap().v_bc, Some(Cents(90_250)));
    let ibs = g.g_ibs.unwrap();
    assert_eq!(ibs.uf.valor, Cents(45));
    assert_eq!(ibs.mun.valor, Cents(45));
    assert_eq!(ibs.v_ibs_tot, Cents(90));
    assert_eq!(g.g_cbs.unwrap().valor, Cents(9_386));
    assert_eq!(g.v_tot_nf, Cents(95_000 + 90 + 9_386));
}

#[test]
fn base_da_virada_trocada_e_apontada() {
    for (competencia, errada) in [("2026-12-31", 90_250), ("2027-01-01", 86_782)] {
        let op = com_descontos(competencia);
        assert_eq!(conferir(&op, |_| {}), [""; 0], "{competencia}");
        let codigos = conferir(&op, |g| {
            g.valores.as_mut().unwrap().v_bc = Some(Cents(errada));
        });
        assert!(codigos.contains(&"E1530"), "{competencia}: {codigos:?}");
    }
}

#[test]
fn ajustes_da_base() {
    let mut op = com_descontos("2027-03-01");
    op.v_calc_ajuste = Cents(10_000);
    op.v_ajuste_com_ext = Cents(-250);
    assert_eq!(op.base(), Ok(Cents(80_000)));
    // Na locação de imóveis, o ajuste de comércio exterior não entra.
    op.c_trib_nac = "990301".into();
    assert_eq!(op.base(), Ok(Cents(80_250)));

    op.v_calc_ajuste = Cents(100_000);
    assert_eq!(op.base(), Err(Erro::BaseNegativa));
    for (competencia, aceita) in [
        ("2025-12-31", false),
        ("2026-01-01", true),
        ("2032-12-31", true),
        ("2033-01-01", false),
    ] {
        let base = com_descontos(competencia).base();
        assert_eq!(base.is_ok(), aceita, "{competencia}: {base:?}");
    }
}

#[test]
fn previa_passa_na_conferencia() {
    for (competencia, cst, c_class_trib) in [
        ("2026-01-01", "000", "000001"),
        ("2027-02-28", "000", "000006"),
        ("2027-03-01", "200", "200025"),
        ("2027-03-01", "200", "200027"),
        ("2027-03-01", "200", "200028"),
    ] {
        let op = operacao(competencia, cst, c_class_trib);
        assert_eq!(conferir_dps(&op), [], "{c_class_trib}");
        assert_eq!(conferir(&op, |_| {}), [""; 0], "{c_class_trib}");
    }
    let op = diferida();
    assert_eq!(conferir_dps(&op), []);
    assert_eq!(conferir(&op, |_| {}), [""; 0]);
}

#[test]
fn previa_com_reducao() {
    // Prouni: 60% no IBS e 100% na CBS.
    let g = previa(&operacao("2027-03-01", "200", "200025"));
    let a = g.valores.unwrap().aliquotas;
    assert_eq!(a.ibs_uf.efetiva, Rate4(200));
    assert_eq!(a.ibs_mun.reducao, Some(Rate4(600_000)));
    assert_eq!(a.cbs.nominal, Rate4(104_000));
    assert_eq!(a.cbs.efetiva, Rate4(0));
    assert_eq!(g.g_ibs.unwrap().v_ibs_tot, Cents(400));
    assert_eq!(g.g_cbs.unwrap().valor, Cents(0));
}

#[test]
fn um_centavo_e_aceito_e_dois_nao() {
    type Campo = fn(&mut IbsCbs) -> &mut Cents;
    let casos: [(&str, Campo); 7] = [
        ("E1568", |g| &mut ibs(g).uf.valor),
        ("E1572", |g| &mut ibs(g).mun.valor),
        ("E1582", |g| &mut cbs(g).valor),
        ("E1556", |g| &mut ibs(g).v_ibs_tot),
        ("E1567", |g| ibs(g).uf.v_dif.as_mut().unwrap()),
        ("E1571", |g| ibs(g).mun.v_dif.as_mut().unwrap()),
        ("E1581", |g| cbs(g).v_dif.as_mut().unwrap()),
    ];
    let op = diferida();
    for (codigo, campo) in casos {
        for (centavos, recusado) in [(-2, true), (-1, false), (1, false), (2, true)] {
            let codigos = conferir(&op, |g| campo(g).0 += centavos);
            assert_eq!(
                codigos.contains(&codigo),
                recusado,
                "{codigo} com {centavos}: {codigos:?}"
            );
        }
    }
}

#[test]
fn base_e_total_da_nota_sao_exatos() {
    for competencia in ["2026-12-31", "2027-01-01"] {
        let op = com_descontos(competencia);
        for centavos in [-1, 1] {
            assert_eq!(conferir(&op, |g| g.v_tot_nf.0 += centavos), ["E1555"]);
            let codigos = conferir(&op, |g| {
                g.valores.as_mut().unwrap().v_bc.as_mut().unwrap().0 += centavos;
            });
            assert_eq!(codigos, ["E1530"]);
        }
    }
    // Os tributos fora do total em 2027, ou dentro dele em 2026.
    let op = com_descontos("2027-01-01");
    assert_eq!(conferir(&op, |g| g.v_tot_nf = Cents(95_000)), ["E1555"]);
    let op = com_descontos("2026-12-31");
    let com_tributos = Cents(95_000 + 87 + 781);
    assert_eq!(conferir(&op, |g| g.v_tot_nf = com_tributos), ["E1555"]);
}

#[test]
fn aliquotas_e_reducoes() {
    // Cada caso muda um campo e aponta também o que depende dele.
    let casos: [(&str, &str, Alteracao); 15] = [
        ("000001", "E1577", |g| {
            aliquotas(g).ibs_uf.efetiva = Rate4(600)
        }),
        ("000001", "E1549", |g| {
            aliquotas(g).ibs_mun.efetiva = Rate4(400)
        }),
        ("000001", "E1554", |g| {
            aliquotas(g).cbs.efetiva = Rate4(104_100)
        }),
        ("000001", "E1539", |g| {
            aliquotas(g).ibs_uf.nominal = Rate4(600)
        }),
        ("000001", "E1578", |g| {
            aliquotas(g).ibs_mun.nominal = Rate4(600)
        }),
        ("000001", "E1558", |g| {
            aliquotas(g).cbs.nominal = Rate4(105_000)
        }),
        ("000001", "E1540", |g| {
            aliquotas(g).ibs_uf.reducao = Some(Rate4(0))
        }),
        ("000001", "E1545", |g| {
            aliquotas(g).ibs_mun.reducao = Some(Rate4(0))
        }),
        ("000001", "E1550", |g| {
            aliquotas(g).cbs.reducao = Some(Rate4(0))
        }),
        ("200028", "E1541", |g| aliquotas(g).ibs_uf.reducao = None),
        ("200028", "E1546", |g| aliquotas(g).ibs_mun.reducao = None),
        ("200028", "E1551", |g| aliquotas(g).cbs.reducao = None),
        ("200028", "E1559", |g| {
            aliquotas(g).ibs_uf.reducao = Some(Rate4(700_000));
        }),
        ("200028", "E1564", |g| {
            aliquotas(g).ibs_mun.reducao = Some(Rate4(700_000));
        }),
        ("200028", "E1552", |g| {
            aliquotas(g).cbs.reducao = Some(Rate4(700_000));
        }),
    ];
    for (c_class_trib, codigo, alterar) in casos {
        let op = operacao("2027-03-01", &c_class_trib[..3], c_class_trib);
        let codigos = conferir(&op, alterar);
        assert_eq!(codigos.first(), Some(&codigo), "{codigos:?}");
    }
}

#[test]
fn aliquota_efetiva_que_nao_cabe_em_duas_casas() {
    // 0,05% com redução de 70% dá 0,015%: R$ 1,50 em R$ 10.000,00.
    let op = operacao("2027-03-01", "200", "200027");
    let g = previa(&op);
    assert_eq!(g.valores.unwrap().aliquotas.ibs_uf.efetiva, Rate4(200));
    assert_eq!(g.g_ibs.unwrap().uf.valor, Cents(150));

    for (efetiva, valor, esperados) in [
        (200, 150, vec![]),
        (200, 200, vec![]),
        (100, 100, vec![]),
        (200, 100, vec!["E1568"]),
        (200, 175, vec!["E1568"]),
        (300, 150, vec!["E1577"]),
        (300, 300, vec!["E1577", "E1568"]),
        (0, 150, vec!["E1577"]),
    ] {
        let codigos = conferir(&op, |g| {
            aliquotas(g).ibs_uf.efetiva = Rate4(efetiva);
            let t = ibs(g);
            t.uf.valor = Cents(valor);
            t.v_ibs_tot = Cents(valor + t.mun.valor.0);
            g.v_tot_nf = Cents(op.v_liq.0 + valor + 150 + g.g_cbs.unwrap().valor.0);
        });
        assert_eq!(codigos, esperados, "{efetiva} e {valor}");
    }
}

#[test]
fn aliquotas_de_2026_valem_ate_fevereiro_de_2027() {
    let de_2026 = Aliquotas::vigentes(data("2026-12-31")).unwrap();
    for (competencia, esperados) in [
        ("2027-02-28", vec![]),
        ("2027-03-01", vec!["E1539", "E1578", "E1558"]),
    ] {
        let op = operacao(competencia, "000", "000001");
        let g = prever(&op, de_2026).unwrap().unwrap();
        let divergencias = conferir_nfse(&op, Some(&g)).unwrap();
        assert_eq!(codigos(&divergencias), esperados, "{competencia}");
    }
}

#[test]
fn aliquota_uniforme_ou_fixa_e_a_de_quem_chama() {
    let op = operacao("2027-03-01", "221", "221001");
    let do_setor = Aliquotas {
        ibs_uf: Rate4(1_000),
        ibs_mun: Rate4(1_000),
        cbs: Rate4(35_000),
    };
    let g = prever(&op, do_setor).unwrap().unwrap();
    assert_eq!(g.g_cbs.unwrap().valor, Cents(35_000));
    assert_eq!(conferir_nfse(&op, Some(&g)), Ok(vec![]));
}

#[test]
fn diferimento() {
    let op = diferida();
    let g = previa(&op);
    // 4,16% de R$ 10.000,00 com 40% diferidos.
    let total = g.g_cbs.unwrap();
    assert_eq!(total.v_dif, Some(Cents(16_640)));
    assert_eq!(total.valor, Cents(24_960));
    assert_eq!(g.g_ibs.unwrap().uf.valor, Cents(120));

    // O leiaute descreve o valor sem descontar o diferimento.
    let sem_desconto = conferir(&op, |g| {
        cbs(g).valor = Cents(41_600);
        g.v_tot_nf = Cents(op.v_liq.0 + 240 + 41_600);
    });
    assert_eq!(sem_desconto, [""; 0]);

    let casos: [(&str, Alteracao); 3] = [
        ("E1566", |g| ibs(g).uf.v_dif = None),
        ("E1591", |g| ibs(g).mun.v_dif = None),
        ("E1580", |g| cbs(g).v_dif = None),
    ];
    for (codigo, alterar) in casos {
        assert_eq!(conferir(&op, alterar), [codigo]);
    }
    let casos: [(&str, Alteracao); 3] = [
        ("E1565", |g| ibs(g).uf.v_dif = Some(Cents(0))),
        ("E1569", |g| ibs(g).mun.v_dif = Some(Cents(0))),
        ("E1570", |g| cbs(g).v_dif = Some(Cents(0))),
    ];
    let sem_gdif = operacao("2027-03-01", "000", "000001");
    for (codigo, alterar) in casos {
        assert_eq!(conferir(&sem_gdif, alterar), [codigo]);
    }
}

#[test]
fn grupos_que_faltam_na_nfse() {
    let mut op = operacao("2026-12-31", "000", "000001");
    let sem_grupo = |op: &Operacao| codigos(&conferir_nfse(op, None).unwrap());
    assert_eq!(sem_grupo(&op), ["E1515"]);
    // Para o Simples Nacional, os grupos só são obrigatórios a partir de 2027.
    op.simples_nacional = true;
    assert_eq!(sem_grupo(&op), [""; 0]);
    op.competencia = data("2027-01-01");
    assert_eq!(sem_grupo(&op), ["E1515"]);

    let casos: [(&str, Alteracao); 4] = [
        ("E1525", |g| g.valores = None),
        ("E1525", |g| g.valores.as_mut().unwrap().v_bc = None),
        ("E1563", |g| g.g_ibs = None),
        ("E1574", |g| g.g_cbs = None),
    ];
    for (codigo, alterar) in casos {
        assert_eq!(conferir(&op, alterar), [codigo]);
    }
}

#[test]
fn cst_sem_tributacao_nao_tem_grupos() {
    let tributada = previa(&operacao("2027-03-01", "000", "000001"));
    for c_class_trib in ["400001", "410001", "820001"] {
        let mut op = operacao("2027-03-01", &c_class_trib[..3], c_class_trib);
        assert_eq!(codigos(&conferir_dps(&op)), ["E0961"]);
        op.g_ibs_cbs = None;
        assert_eq!(conferir_dps(&op), []);

        let aliquotas = Aliquotas::vigentes(op.competencia).unwrap();
        assert_eq!(prever(&op, aliquotas), Ok(None));
        assert_eq!(conferir_nfse(&op, None), Ok(vec![]));
        assert_eq!(
            codigos(&conferir_nfse(&op, Some(&tributada)).unwrap()),
            ["E1517", "E1524", "E1526", "E1562", "E1573"]
        );
        let vazio = conferir_nfse(&op, Some(&IbsCbs::default())).unwrap();
        assert_eq!(codigos(&vazio), ["E1517"]);
    }
}

#[test]
fn cst_com_tributacao_exige_o_grupo_na_dps() {
    for (competencia, simples, esperados) in [
        ("2026-12-31", false, vec![GRUPO_AUSENTE]),
        ("2026-12-31", true, vec![]),
        ("2027-01-01", true, vec![GRUPO_AUSENTE]),
    ] {
        let mut op = operacao(competencia, "000", "000001");
        op.g_ibs_cbs = None;
        op.simples_nacional = simples;
        assert_eq!(codigos(&conferir_dps(&op)), esperados, "{competencia}");
    }

    // Não há código oficial para a falta: nada pode parecer uma rejeição publicada.
    let mut op = operacao("2027-03-01", "000", "000001");
    op.g_ibs_cbs = None;
    let divergencias = conferir_dps(&op);
    assert_eq!(divergencias[0].rejeicao, None);
    assert_eq!(
        divergencias[0].to_string(),
        "o CST tem tributação, mas falta gIBSCBS na DPS \
         (fiscalbr:gIBSCBS-ausente, sem código oficial)"
    );
}

#[test]
fn classificacao_da_dps() {
    for (competencia, cst, c_class_trib, codigo) in [
        ("2025-12-31", "000", "000001", "E0850"),
        ("2027-03-01", "000", "000002", "E0958"), // só na NFS-e Via
        ("2027-03-01", "000", "999999", "E0958"),
        ("2027-03-01", "999", "000001", "E0958"),
        ("2027-03-01", "200", "000001", "E0959"),
    ] {
        let op = operacao(competencia, cst, c_class_trib);
        assert_eq!(codigos(&conferir_dps(&op)), [codigo], "{c_class_trib}");
    }
    let op = operacao("2027-03-01", "200", "000001");
    assert!(matches!(
        conferir_nfse(&op, None),
        Err(Erro::ClassificacaoIncompativel { .. })
    ));
}

#[test]
fn diferimento_na_dps() {
    let mut op = diferida();
    op.g_ibs_cbs = Some(GrupoDps::default());
    assert_eq!(codigos(&conferir_dps(&op)), ["E0972"]);
    let mut op = operacao("2027-03-01", "000", "000001");
    op.g_ibs_cbs = diferida().g_ibs_cbs;
    assert_eq!(codigos(&conferir_dps(&op)), ["E0971"]);
}

#[test]
fn tributacao_regular() {
    let regular = |cst: &str, c_class_trib: &str| {
        Some(ClassificacaoRegular {
            cst: cst.into(),
            c_class_trib: c_class_trib.into(),
        })
    };
    let mut op = operacao("2027-03-01", "550", "550016");
    assert_eq!(codigos(&conferir_dps(&op)), ["E0965"]);
    for (cst, c_class_trib, esperados) in [
        ("000", "000001", vec![]),
        ("000", "000002", vec!["E0969"]),
        ("200", "000001", vec!["E0970"]),
    ] {
        op.g_ibs_cbs.as_mut().unwrap().regular = regular(cst, c_class_trib);
        assert_eq!(codigos(&conferir_dps(&op)), esperados, "{c_class_trib}");
    }
    let mut outra = operacao("2027-03-01", "000", "000001");
    outra.g_ibs_cbs.as_mut().unwrap().regular = regular("000", "000001");
    assert_eq!(codigos(&conferir_dps(&outra)), ["E0964"]);

    let vigentes = Aliquotas::vigentes(op.competencia).unwrap();
    let mut sem_regular = op.clone();
    sem_regular.g_ibs_cbs = Some(GrupoDps::default());
    assert_eq!(
        prever(&sem_regular, vigentes),
        Err(Erro::TributacaoRegularAusente("550016"))
    );
    op.g_ibs_cbs.as_mut().unwrap().regular = regular("000", "000001");

    // Suspensão: tributos zerados e o valor que seria devido em gTribRegular.
    let parcela = |aliquota, valor| Parcela {
        aliquota: Rate4(aliquota),
        valor: Cents(valor),
    };
    let suspensa = |cbs: i64| IbsCbs {
        valores: Some(Valores {
            v_bc: Some(Cents(1_000_000)),
            ..Default::default()
        }),
        v_tot_nf: Cents(1_000_000),
        g_ibs: Some(TotalIbs::default()),
        g_cbs: Some(Total::default()),
        g_trib_regular: Some(PorTributo {
            ibs_uf: parcela(500, 500),
            ibs_mun: parcela(500, 500),
            cbs: parcela(104_000, cbs),
        }),
        ..Default::default()
    };
    for (cbs, esperados) in [
        (104_000, vec![]),
        (104_001, vec![]),
        (104_002, vec!["E1590"]),
    ] {
        let divergencias = conferir_nfse(&op, Some(&suspensa(cbs))).unwrap();
        assert_eq!(codigos(&divergencias), esperados, "{cbs}");
    }
    let mut g = suspensa(104_000);
    let r = g.g_trib_regular.as_mut().unwrap();
    r.ibs_uf.valor = Cents(502);
    r.ibs_mun.valor = Cents(498);
    assert_eq!(
        codigos(&conferir_nfse(&op, Some(&g)).unwrap()),
        ["E1586", "E1588"]
    );
    g.g_trib_regular = None;
    assert_eq!(codigos(&conferir_nfse(&op, Some(&g)).unwrap()), ["E1584"]);
    assert_eq!(
        conferir(&outra, |g| g.g_trib_regular = Some(Default::default())),
        ["E1583"]
    );
}

#[test]
fn valores_extremos_nao_estouram() {
    let mut op = operacao("2027-03-01", "000", "000001");
    op.v_serv = Cents(i64::MAX);
    op.v_ajuste_com_ext = Cents(i64::MAX);
    assert!(matches!(op.base(), Err(Erro::ValorExcedido(_))));

    let op = operacao("2027-03-01", "000", "000001");
    let codigos = conferir(&op, |g| {
        g.v_tot_nf = Cents(i64::MIN);
        ibs(g).uf.valor = Cents(i64::MAX);
        ibs(g).mun.valor = Cents(i64::MAX);
        cbs(g).valor = Cents(i64::MIN);
    });
    assert_eq!(codigos, ["E1568", "E1572", "E1582", "E1556", "E1555"]);

    let mut g = previa(&op);
    g.valores.as_mut().unwrap().v_bc = Some(Cents(-1));
    assert_eq!(conferir_nfse(&op, Some(&g)), Err(Erro::BaseNegativa));
    let mut g = previa(&op);
    aliquotas(&mut g).ibs_uf.reducao = Some(Rate4(2_000_000));
    assert!(matches!(
        conferir_nfse(&op, Some(&g)),
        Err(Erro::PercentualInvalido { .. })
    ));
}

#[test]
fn mensagem_traz_o_codigo_e_o_valor_esperado() {
    let op = operacao("2027-03-01", "000", "000001");
    let mut g = previa(&op);
    cbs(&mut g).valor.0 += 2;
    g.v_tot_nf.0 += 2;
    let divergencias = conferir_nfse(&op, Some(&g)).unwrap();
    assert_eq!(
        divergencias[0].to_string(),
        "o valor de CBS é 1040.02, mas o esperado é 1040.00 (rejeição E1582)"
    );
}

/// Suspensão com a classificação que valeria sem o regime.
fn suspensa(cst: &str, c_class_trib: &str) -> Operacao {
    let mut op = operacao("2027-03-01", "550", "550016");
    op.g_ibs_cbs.as_mut().unwrap().regular = Some(ClassificacaoRegular {
        cst: cst.into(),
        c_class_trib: c_class_trib.into(),
    });
    op
}

fn compra(competencia: &str, ente: EnteGov) -> Operacao {
    let mut op = operacao(competencia, "000", "000001");
    op.ente_gov = Some(ente);
    op
}

fn parcela(aliquota: i64, valor: i64) -> Parcela {
    Parcela {
        aliquota: Rate4(aliquota),
        valor: Cents(valor),
    }
}

#[test]
fn previa_da_tributacao_regular() {
    let op = suspensa("000", "000001");
    let g = previa(&op);
    assert_eq!(g.g_ibs.unwrap().v_ibs_tot, Cents(0));
    assert_eq!(g.g_cbs.unwrap().valor, Cents(0));
    assert_eq!(g.v_tot_nf, Cents(1_000_000));
    let regular = g.g_trib_regular.unwrap();
    assert_eq!(regular.ibs_uf, parcela(500, 500));
    assert_eq!(regular.ibs_mun, parcela(500, 500));
    assert_eq!(regular.cbs, parcela(104_000, 104_000));
    assert_eq!(conferir_dps(&op), []);
    assert_eq!(conferir(&op, |_| {}), [""; 0]);

    // 60% de redução na classificação regular: 0,02%, 0,02% e 4,16%.
    let op = suspensa("200", "200028");
    let regular = previa(&op).g_trib_regular.unwrap();
    assert_eq!(regular.ibs_uf, parcela(200, 200));
    assert_eq!(regular.cbs, parcela(41_600, 41_600));
    assert_eq!(conferir(&op, |_| {}), [""; 0]);
    // 0,05% com 70% de redução é 0,015%: o campo arredonda, o valor não.
    let op = suspensa("200", "200027");
    assert_eq!(
        previa(&op).g_trib_regular.unwrap().ibs_uf,
        parcela(200, 150)
    );
    assert_eq!(conferir(&op, |_| {}), [""; 0]);
}

#[test]
fn aliquotas_da_tributacao_regular() {
    fn regular(g: &mut IbsCbs) -> &mut PorTributo<Parcela> {
        g.g_trib_regular.as_mut().unwrap()
    }
    // Sem a redução do cClassTribReg, com o valor coerente com a alíquota errada.
    let casos: [(Alteracao, [&str; 2]); 3] = [
        (
            |g| regular(g).ibs_uf = parcela(500, 500),
            ["E1585", "E1586"],
        ),
        (
            |g| regular(g).ibs_mun = parcela(500, 500),
            ["E1587", "E1588"],
        ),
        (
            |g| regular(g).cbs = parcela(104_000, 104_000),
            ["E1589", "E1590"],
        ),
    ];
    let op = suspensa("200", "200028");
    for (alterar, esperados) in casos {
        assert_eq!(conferir(&op, alterar), esperados);
    }
    // Os tributos da própria nota têm de ser zero.
    let codigos = conferir(&suspensa("000", "000001"), |g| {
        aliquotas(g).cbs.nominal = Rate4(104_000);
        aliquotas(g).cbs.efetiva = Rate4(104_000);
    });
    assert_eq!(codigos, ["E1558", "E1582"]);
    // As alíquotas de 2026 valem até fevereiro.
    let mut op = suspensa("000", "000001");
    let de_2026 = Aliquotas::vigentes(data("2026-12-31")).unwrap();
    let g = prever(&op, de_2026).unwrap().unwrap();
    assert_eq!(
        codigos_de(&op, &g),
        ["E1585", "E1586", "E1587", "E1588", "E1589", "E1590"]
    );
    op.competencia = data("2027-02-28");
    assert_eq!(codigos_de(&op, &g), [""; 0]);
}

fn codigos_de(op: &Operacao, g: &IbsCbs) -> Vec<&'static str> {
    codigos(&conferir_nfse(op, Some(g)).unwrap())
}

#[test]
fn compra_governamental_soma_no_ente_comprador() {
    // Alíquotas nominais, e valor de R$ 10.000,00 com o redutor de 39,7%.
    let casos = [
        (EnteGov::Uniao, [0, 0, 105_000], [0, 0, 63_315]),
        (EnteGov::Estado, [1_000, 0, 104_000], [603, 0, 62_712]),
        (
            EnteGov::DistritoFederal,
            [1_000, 0, 104_000],
            [603, 0, 62_712],
        ),
        (EnteGov::Municipio, [0, 1_000, 104_000], [0, 603, 62_712]),
    ];
    for (ente, nominais, valores) in casos {
        let op = compra("2027-03-01", ente);
        let g = previa(&op);
        assert_eq!(g.p_redutor, Some(Rate4(397_000)));
        let a = g.valores.as_ref().unwrap().aliquotas;
        assert_eq!([a.ibs_uf, a.ibs_mun, a.cbs].map(|a| a.nominal.0), nominais);
        let ibs = g.g_ibs.unwrap();
        let informados = [ibs.uf.valor.0, ibs.mun.valor.0, g.g_cbs.unwrap().valor.0];
        assert_eq!(informados, valores, "{ente:?}");
        // O que cada ente receberia sem a soma: 0,0302%, 0,0302% e 6,2712%.
        let sem_soma = g.g_trib_compra_gov.unwrap();
        assert_eq!(sem_soma.ibs_uf, parcela(300, 302));
        assert_eq!(sem_soma.ibs_mun, parcela(300, 302));
        assert_eq!(sem_soma.cbs, parcela(62_700, 62_712));
        assert_eq!(codigos_de(&op, &g), [""; 0], "{ente:?}");
    }

    // Quem soma em outro ente, ou não soma, é apontado a partir de março.
    let mut do_estado = previa(&compra("2027-03-01", EnteGov::Estado));
    let uniao = compra("2027-03-01", EnteGov::Uniao);
    assert_eq!(codigos_de(&uniao, &do_estado), ["E1539", "E1558"]);
    let sem_soma = Aliquotas::vigentes(uniao.competencia).unwrap();
    let a = aliquotas(&mut do_estado);
    a.ibs_uf.nominal = sem_soma.ibs_uf;
    a.ibs_uf.efetiva = Rate4(300);
    a.ibs_mun.nominal = sem_soma.ibs_mun;
    a.ibs_mun.efetiva = Rate4(300);
    ibs(&mut do_estado).uf.valor = Cents(302);
    ibs(&mut do_estado).mun.valor = Cents(302);
    do_estado.g_ibs.as_mut().unwrap().v_ibs_tot = Cents(604);
    do_estado.v_tot_nf = Cents(1_000_000 + 604 + 62_712);
    assert_eq!(codigos_de(&uniao, &do_estado), ["E1539", "E1578", "E1558"]);
    // Até fevereiro as duas formas são aceitas.
    let em_fevereiro = compra("2027-02-28", EnteGov::Uniao);
    assert_eq!(codigos_de(&em_fevereiro, &do_estado), [""; 0]);
    assert_eq!(conferir(&em_fevereiro, |_| {}), [""; 0]);
}

#[test]
fn grupos_da_compra_governamental() {
    fn compra_gov(g: &mut IbsCbs) -> &mut PorTributo<Parcela> {
        g.g_trib_compra_gov.as_mut().unwrap()
    }
    let op = compra("2027-03-01", EnteGov::Uniao);
    let casos: [(Alteracao, &[&str]); 8] = [
        (|g| g.g_trib_compra_gov = None, &["E1601"]),
        (|g| compra_gov(g).ibs_uf.aliquota = Rate4(500), &["E1602"]),
        (|g| compra_gov(g).ibs_uf.valor = Cents(305), &["E1603"]),
        (|g| compra_gov(g).ibs_mun.aliquota = Rate4(500), &["E1604"]),
        (|g| compra_gov(g).ibs_mun.valor = Cents(305), &["E1605"]),
        (|g| compra_gov(g).cbs.aliquota = Rate4(104_000), &["E1606"]),
        (|g| compra_gov(g).cbs.valor = Cents(62_715), &["E1607"]),
        // Um centavo é aceito.
        (|g| compra_gov(g).cbs.valor = Cents(62_713), &[]),
    ];
    for (alterar, esperados) in casos {
        assert_eq!(conferir(&op, alterar), esperados);
    }
    assert_eq!(conferir(&op, |g| g.p_redutor = None)[0], "E1523");

    let comum = operacao("2027-03-01", "000", "000001");
    assert_eq!(
        conferir(&comum, |g| g.p_redutor = Some(Rate4(0))),
        ["E1522"]
    );
    let indevido = conferir(&comum, |g| g.g_trib_compra_gov = Some(Default::default()));
    assert_eq!(indevido, ["E1600"]);

    // Não há redutor publicado para 2026, então não há prévia.
    let de_2026 = compra("2026-12-31", EnteGov::Uniao);
    let vigentes = Aliquotas::vigentes(de_2026.competencia).unwrap();
    assert_eq!(
        prever(&de_2026, vigentes),
        Err(Erro::RedutorNaoPublicado(de_2026.competencia))
    );
}

/// A redução e o diferimento entram na conta de cada ente.
#[test]
fn compra_governamental_com_reducao_e_diferimento() {
    let mut op = diferida();
    op.ente_gov = Some(EnteGov::Municipio);
    let g = previa(&op);
    // 10,4% x 40% x 60,3% = 2,5085%, com 40% diferidos.
    let cbs = g.g_cbs.unwrap();
    assert_eq!(cbs.v_dif, Some(Cents(10_034)));
    assert_eq!(cbs.valor, Cents(15_051));
    assert_eq!(g.g_trib_compra_gov.unwrap().cbs, parcela(25_100, 15_051));
    assert_eq!(codigos_de(&op, &g), [""; 0]);
}

#[test]
fn credito_presumido() {
    let com_credito = |codigo: &str| {
        let mut op = operacao("2027-03-01", "000", "000001");
        op.g_ibs_cbs.as_mut().unwrap().c_cred_pres = Some(codigo.into());
        op
    };
    // O 02 vale para a NFS-e, mas nenhum cClassTrib dela aceita crédito presumido. O 04 é
    // só da NF-e e da NFC-e, e o 99 não existe.
    for (codigo, esperados) in [
        ("02", vec!["E0962"]),
        ("04", vec!["E0962"]),
        ("99", vec!["E0962"]),
    ] {
        assert_eq!(
            codigos(&conferir_dps(&com_credito(codigo))),
            esperados,
            "{codigo}"
        );
    }

    let op = com_credito("02");
    assert_eq!(conferir(&op, |_| {}), ["E1561", "E1576"]);
    let casos: [(Alteracao, &[&str]); 3] = [
        (|_| {}, &[]),
        (
            |g| g.cred_pres_ibs = Some(parcela(1_300, 1_302)),
            &[CREDITO_PRESUMIDO],
        ),
        (
            |g| g.cred_pres_cbs = Some(parcela(70_000, 69_998)),
            &[CREDITO_PRESUMIDO],
        ),
    ];
    for (alterar, esperados) in casos {
        let achados = conferir(&op, |g| {
            // Um centavo de diferença é aceito.
            g.cred_pres_ibs = Some(parcela(1_300, 1_301));
            g.cred_pres_cbs = Some(parcela(70_000, 69_999));
            alterar(g);
        });
        assert_eq!(achados, esperados);
    }
    let sem_codigo = operacao("2027-03-01", "000", "000001");
    let achados = conferir(&sem_codigo, |g| {
        g.cred_pres_ibs = Some(Parcela::default());
        g.cred_pres_cbs = Some(Parcela::default());
    });
    assert_eq!(achados, ["E1560", "E1575"]);
}
