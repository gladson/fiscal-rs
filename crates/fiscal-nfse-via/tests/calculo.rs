mod comum;

use comum::*;
use fiscal_core::FiscalDateTime;
use fiscal_core::newtypes::{Cents, Rate};
use fiscal_nfse_via::ViaError;
use fiscal_nfse_via::calculo::{AliquotasIbsCbs, EntradaCalculo};
use fiscal_nfse_via::nota::*;
use fiscal_nfse_via::regras::conferir_nota;
use fiscal_xsd::schemas::nfse_via;

fn data(s: &str) -> FiscalDateTime {
    s.parse().unwrap()
}

/// R$ 100,00, com descontos de R$ 5,00 e R$ 1,00, ISSQN de 2%, PIS de R$ 0,62
/// e COFINS de R$ 2,85.
fn entrada() -> EntradaCalculo {
    EntradaCalculo {
        v_serv: Cents(10_000),
        mod_pagamento: ModalidadePagamento::Debito,
        v_desc_incond: Some(Cents(500)),
        v_desc_cond: Some(Cents(100)),
        p_aliq_issqn: Rate(200),
        piscofins: Some(PisCofins {
            cst: CstPisCofins::AliquotaBasica,
            v_bc_pis_cofins: Some(Cents(9_500)),
            p_aliq_pis: Some(Rate(65)),
            p_aliq_cofins: Some(Rate(300)),
            v_pis: Some(Cents(62)),
            v_cofins: Some(Cents(285)),
        }),
        aliquotas_ibscbs: Some(AliquotasIbsCbs {
            p_aliq_efet_uf: Rate(10),
            p_aliq_efet_mun: Rate(5),
            p_aliq_cbs: Rate(90),
        }),
    }
}

/// `[vBC, vLiq, vIBSUF, vIBSMun, vIBSTot, vCBS, vTotNF]`.
fn ibscbs(dh_compet: &str) -> [i64; 7] {
    let i = entrada().calcular(data(dh_compet)).unwrap().ibscbs.unwrap();
    [
        i.v_bc,
        i.v_liq,
        i.v_ibs_uf,
        i.v_ibs_mun,
        i.v_ibs_tot,
        i.v_cbs,
        i.v_tot_nf,
    ]
    .map(|v| v.0)
}

fn campo_recusado(alterar: impl FnOnce(&mut EntradaCalculo)) -> &'static str {
    let mut e = entrada();
    alterar(&mut e);
    match e.calcular(data("2026-12-27T10:00:00-03:00")) {
        Err(ViaError::EntradaInvalida { campo, .. }) => campo,
        outro => panic!("esperada recusa, veio {outro:?}"),
    }
}

/// Valores esperados calculados à mão a partir das fórmulas do Anexo IV.
#[test]
fn base_do_ibs_e_da_cbs_muda_na_virada_para_2027() {
    let ate_2026 = [8963, 8863, 9, 4, 13, 81, 8957];
    let de_2027 = [9310, 8863, 9, 5, 14, 84, 8961];
    assert_eq!(ibscbs("2026-12-31T23:59:59-03:00"), ate_2026);
    assert_eq!(ibscbs("2027-01-01T00:00:00-03:00"), de_2027);
    assert_eq!(ibscbs("2032-12-31T23:59:59-03:00"), de_2027);
    // Já é 2027 em UTC, mas a data local da competência é 2026.
    assert_eq!(ibscbs("2026-12-31T22:00:00-03:00"), ate_2026);
}

#[test]
fn sem_formula_publicada_o_calculo_e_recusado() {
    let mut e = entrada();
    let em_2033 = data("2033-01-01T00:00:00-03:00");
    let erro = e.calcular(em_2033).unwrap_err().to_string();
    assert!(erro.contains("dhCompet"), "{erro}");
    e.aliquotas_ibscbs = None;
    assert!(e.calcular(em_2033).is_ok());
}

#[test]
fn calcula_o_issqn_e_deixa_grupos_opcionais_de_fora() {
    let mut e = entrada();
    e.aliquotas_ibscbs = None;
    e.piscofins = None;
    let v = e.calcular(data("2026-12-27T10:00:00-03:00")).unwrap();
    assert_eq!(
        v.issqn,
        Issqn {
            v_bc: Cents(9_500),
            p_aliq: Rate(200),
            v_issqn: Cents(190),
        }
    );
    assert!(v.ibscbs.is_none() && v.piscofins.is_none());
}

#[test]
fn entradas_incoerentes_sao_recusadas() {
    type Alteracao = fn(&mut EntradaCalculo);
    let casos: &[(&str, Alteracao)] = &[
        ("vServ", |e| e.v_serv = Cents(-1)),
        ("vDescIncond", |e| e.v_desc_incond = Some(Cents(-1))),
        ("vDescCond", |e| e.v_desc_cond = Some(Cents(-1))),
        ("vPis", |e| {
            e.piscofins.as_mut().unwrap().v_pis = Some(Cents(-1))
        }),
        ("issqn/pAliq", |e| e.p_aliq_issqn = Rate(-1)),
        ("gCBS/pAliq", |e| {
            e.aliquotas_ibscbs.as_mut().unwrap().p_aliq_cbs = Rate(-1)
        }),
        ("issqn/vBC", |e| e.v_desc_incond = Some(Cents(10_001))),
        ("vLiq", |e| e.v_desc_cond = Some(Cents(9_500))),
        ("issqn/vBC", |e| e.v_serv = Cents(i64::MAX)),
    ];
    for (campo, alterar) in casos {
        assert_eq!(campo_recusado(alterar), *campo);
    }
}

/// O que o cálculo produz passa nas regras e no XSD, dos dois lados da virada.
#[test]
fn nota_calculada_passa_nas_regras_e_no_xsd() {
    let mut n = nota();
    for quando in ["2026-12-31T23:00:00-03:00", "2027-01-01T01:00:00-03:00"] {
        n.dh_compet = data(quando);
        n.dh_emi = data(quando);
        for v_serv in (1_000..=20_000).step_by(97) {
            let mut e = entrada();
            e.v_serv = Cents(v_serv);
            n.valores = e.calcular(n.dh_compet).unwrap();
            assert_eq!(conferir_nota(&n, n.dh_emi), [], "vServ {v_serv}");
        }
        let xml = com_assinatura_ficticia(&xml(&n));
        assert_eq!(nfse_via().validate(&xml), Ok(()));
    }
}

/// Fontes na tabela do `fiscalbr-ibscbs`.
#[test]
fn aliquotas_padrao_seguem_a_data_de_competencia() {
    let vigentes = |s: &str| {
        let a = AliquotasIbsCbs::vigentes(data(s)).unwrap();
        [a.p_aliq_efet_uf, a.p_aliq_efet_mun, a.p_aliq_cbs].map(|r| r.0)
    };
    assert_eq!(vigentes("2026-12-31T23:59:59-03:00"), [10, 0, 90]);
    for dia in ["2027-01-01", "2027-02-28", "2027-03-01", "2027-12-31"] {
        let inicio = format!("{dia}T00:00:00-03:00");
        assert_eq!(vigentes(&inicio), [5, 5, 1040], "{dia}");
    }
    // Já é 2027 em UTC, mas a data local da competência é 2026.
    assert_eq!(vigentes("2026-12-31T22:00:00-03:00"), [10, 0, 90]);
}

#[test]
fn aliquota_nao_publicada_vira_erro() {
    for dia in ["2025-12-31", "2028-01-01", "2029-01-01"] {
        let compet = data(&format!("{dia}T12:00:00-03:00"));
        match AliquotasIbsCbs::vigentes(compet) {
            Err(ViaError::EntradaInvalida { campo, .. }) => assert_eq!(campo, "dhCompet"),
            outro => panic!("esperada recusa em {dia}, veio {outro:?}"),
        }
    }
}
