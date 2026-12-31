use fiscal_core::newtypes::{Cents, Rate4};
use fiscal_ibscbs::{Aliquotas, Erro, Item, ItemCalculado, Parametros, Totais, Tributo, totalizar};

const CEM: Rate4 = Rate4(1_000_000);

fn item(base: i64, data: &str) -> Item {
    let aliquotas = Aliquotas::vigentes(data.parse().unwrap()).unwrap();
    Item::new(Cents(base), aliquotas)
}

/// `[IBS da UF, IBS do município, IBS, CBS]`, em centavos.
fn valores(i: &ItemCalculado) -> [i64; 4] {
    [i.ibs_uf.valor, i.ibs_mun.valor, i.v_ibs, i.cbs.valor].map(|v| v.0)
}

/// Exemplo oficial da regra UB28-10 da NT 2025.002-RTC v1.62:
/// `E = 10 * (1 - 0,4) * (1 - 0,05) = 5,7`.
#[test]
fn aliquota_efetiva_do_exemplo_oficial_ub28_10() {
    let mut p = Parametros::new(Rate4(100_000));
    p.reducao = Some(Rate4(400_000));
    p.redutor = Some(Rate4(50_000));
    assert_eq!(p.aliquota_efetiva(Tributo::IbsUf), Ok(Rate4(57_000)));
}

/// Os casos abaixo foram calculados à mão pelas fórmulas da NT, sobre uma base
/// de R$ 1.000,00.
#[test]
fn aliquotas_nominais_de_2026_e_de_2027() {
    let de_2026 = item(100_000, "2026-12-31").calcular().unwrap();
    assert_eq!(valores(&de_2026), [100, 0, 100, 900]);
    let de_2027 = item(100_000, "2027-01-01").calcular().unwrap();
    assert_eq!(valores(&de_2027), [50, 50, 100, 10_400]);
    // Sem redução nem redutor, o grupo da alíquota efetiva não é preenchido.
    assert_eq!(de_2027.cbs.aliquota_efetiva, None);
}

#[test]
fn reducao_de_60_por_cento() {
    let mut i = item(100_000, "2027-03-01");
    for p in [&mut i.ibs_uf, &mut i.ibs_mun, &mut i.cbs] {
        p.reducao = Some(Rate4(600_000));
    }
    let r = i.calcular().unwrap();
    assert_eq!(valores(&r), [20, 20, 40, 4_160]);
    assert_eq!(r.ibs_uf.aliquota_efetiva, Some(Rate4(200)));
    assert_eq!(r.cbs.aliquota_efetiva, Some(Rate4(41_600)));
    assert_eq!(r.cbs.aliquota, Rate4(104_000));
}

#[test]
fn redutor_de_compras_governamentais_na_cbs() {
    let mut i = item(100_000, "2027-03-01");
    i.cbs.redutor = Some(Rate4(397_000));
    let r = i.calcular().unwrap();
    // 10,4 x (1 - 0,397) = 6,2712; R$ 62,712 vira R$ 62,71.
    assert_eq!(r.cbs.aliquota_efetiva, Some(Rate4(62_712)));
    assert_eq!(valores(&r), [50, 50, 100, 6_271]);
}

#[test]
fn diferimento_total_e_parcial() {
    let mut i = item(100_000, "2027-03-01");
    i.cbs.diferimento = Some(CEM);
    let r = i.calcular().unwrap();
    assert_eq!((r.cbs.v_dif, r.cbs.valor), (Cents(10_400), Cents(0)));

    // Com redução, o diferimento usa a alíquota efetiva (observação 2 de UB23-10).
    i.cbs.reducao = Some(Rate4(600_000));
    i.cbs.diferimento = Some(Rate4(250_000));
    let r = i.calcular().unwrap();
    assert_eq!((r.cbs.v_dif, r.cbs.valor), (Cents(1_040), Cents(3_120)));
}

#[test]
fn aliquota_efetiva_arredonda_so_uma_vez_e_a_metade_sobe() {
    let efetiva = |aliquota, reducao, redutor| {
        let mut p = Parametros::new(Rate4(aliquota));
        p.reducao = Some(Rate4(reducao));
        p.redutor = Some(Rate4(redutor));
        p.aliquota_efetiva(Tributo::Cbs).unwrap().0
    };
    assert_eq!(efetiva(1, 500_000, 0), 1); // 0,00005%
    assert_eq!(efetiva(1, 500_001, 0), 0);
    // 0,0003 x 0,5 x 0,9 = 0,000135. Arredondando também no meio, daria 0,0002.
    assert_eq!(efetiva(3, 500_000, 100_000), 1);
}

#[test]
fn meio_centavo_sobe() {
    // 0,05% de R$ 10,00 é meio centavo exato.
    let ibs_uf = |base| item(base, "2027-03-01").calcular().unwrap().ibs_uf.valor;
    assert_eq!(ibs_uf(1_000), Cents(1));
    assert_eq!(ibs_uf(999), Cents(0));
}

/// O diferimento nunca passa do tributo, nem por causa do arredondamento.
#[test]
fn diferimento_e_valor_somam_o_tributo_inteiro() {
    for base in (0..=20_000).step_by(37) {
        let inteiro = item(base, "2027-03-01").calcular().unwrap().cbs.valor;
        for diferimento in (0..=CEM.0).step_by(99_999) {
            let mut i = item(base, "2027-03-01");
            i.cbs.diferimento = Some(Rate4(diferimento));
            let cbs = i.calcular().unwrap().cbs;
            assert!(cbs.valor.0 >= 0);
            assert_eq!(cbs.v_dif + cbs.valor, inteiro);
        }
    }
}

/// Regras W38-10 a W56-10: o total soma os itens, não recalcula sobre a base.
#[test]
fn totais_somam_os_itens_arredondados() {
    let mut diferido = item(1_000, "2027-03-01");
    diferido.cbs.diferimento = Some(Rate4(500_000));
    let itens = [
        item(1_000, "2027-03-01").calcular().unwrap(),
        item(1_000, "2027-03-01").calcular().unwrap(),
        diferido.calcular().unwrap(),
    ];
    let t = totalizar(&itens).unwrap();
    assert_eq!(t.base, Cents(3_000));
    // 0,05% de R$ 30,00 daria R$ 0,02.
    assert_eq!(
        (t.v_ibs_uf, t.v_ibs_mun, t.v_ibs),
        (Cents(3), Cents(3), Cents(6))
    );
    assert_eq!((t.v_dif_cbs, t.v_cbs), (Cents(52), Cents(260)));
    assert_eq!((t.v_dif_ibs_uf, t.v_dif_ibs_mun), (Cents(0), Cents(0)));
    assert_eq!(totalizar(&[]), Ok(Totais::default()));
}

#[test]
fn percentual_fora_de_0_a_100_e_recusado() {
    type Alteracao = fn(&mut Item, Rate4);
    let casos: [(Tributo, &str, Alteracao); 4] = [
        (Tributo::IbsUf, "alíquota", |i, v| i.ibs_uf.aliquota = v),
        (Tributo::IbsMun, "redução", |i, v| {
            i.ibs_mun.reducao = Some(v)
        }),
        (Tributo::Cbs, "redutor", |i, v| i.cbs.redutor = Some(v)),
        (Tributo::Cbs, "diferimento", |i, v| {
            i.cbs.diferimento = Some(v)
        }),
    ];
    for (tributo, campo, alterar) in casos {
        for valor in [Rate4(-1), Rate4(1_010_000), Rate4(i64::MAX)] {
            let mut i = item(100_000, "2027-03-01");
            alterar(&mut i, valor);
            let erro = Erro::PercentualInvalido {
                tributo,
                campo,
                valor,
            };
            assert_eq!(i.calcular(), Err(erro));
        }
    }
}

#[test]
fn base_negativa_e_valor_fora_do_leiaute_sao_recusados() {
    const MAXIMO: i64 = 99_999_999_999_999_999;
    let calcular = |base| item(base, "2027-03-01").calcular();
    assert_eq!(calcular(-1), Err(Erro::BaseNegativa));
    for base in [MAXIMO + 1, i64::MAX] {
        assert!(matches!(calcular(base), Err(Erro::ValorExcedido(_))));
    }
    let maior = calcular(MAXIMO).unwrap();
    assert!(totalizar(std::slice::from_ref(&maior)).is_ok());
    assert!(matches!(
        totalizar(&[maior.clone(), maior]),
        Err(Erro::ValorExcedido(_))
    ));
}

#[test]
fn mensagens_dizem_o_que_corrigir() {
    let mut i = item(100_000, "2027-03-01");
    i.cbs.reducao = Some(Rate4(1_010_000));
    assert_eq!(
        i.calcular().unwrap_err().to_string(),
        "redução de CBS deve ficar entre 0% e 100%, veio 101.0000%"
    );
    let erro = Aliquotas::vigentes("2028-06-01".parse().unwrap()).unwrap_err();
    assert_eq!(
        erro.to_string(),
        "a alíquota de CBS para 2028-06-01 ainda não foi publicada"
    );
}
