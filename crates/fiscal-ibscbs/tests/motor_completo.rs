use fiscal_core::FiscalDate;
use fiscal_core::newtypes::{Cents, Rate, Rate4};
use fiscal_core::types::{
    BemCapitalUsado, CompraGovData, InvoiceBuildData, InvoiceItemData, TaxRegime,
};
use fiscal_ibscbs::adaptadores::nfe::{
    ComponentesBaseNfe, ItemDaNota, calcular, calcular_base, calcular_com_contexto,
};
use fiscal_ibscbs::classificacao::{
    CompraGovernamental, ContextoOperacao, Documento, EnteGovernamental, Grupo, Regra, classificar,
};
use fiscal_ibscbs::{
    Aliquotas, DiferimentoMonofasico, Erro, Item, ItemImpostoSeletivo, ItemMonofasico,
    ParametrosCredPres, ParametrosTribRegular, ParcelaMonofasica, Quantidade4, Tributo,
    conferir_nfe, totalizar_is, totalizar_monofasia,
};

mod comum;

fn dia(s: &str) -> FiscalDate {
    s.parse().unwrap()
}

fn montar_nota(
    data: &str,
    calculo: fiscal_ibscbs::adaptadores::nfe::NotaCalculada,
) -> InvoiceBuildData {
    let mut n = comum::nota(data);
    n.items = (1..)
        .zip(calculo.itens)
        .map(|(num, d)| comum::produto(num, d))
        .collect();
    n.ibs_cbs_tot = Some(calculo.total);
    n
}

#[test]
fn contexto_operacao_unifica_excecoes_ub13_30_e_ub26_20() {
    let c = classificar("000", "000001", dia("2027-03-01")).unwrap();
    let padrao = ContextoOperacao::default();
    assert_eq!(c.regra_no_contexto(Grupo::IbsCbs, &padrao), Regra::Exige);
    assert_eq!(c.regra_no_contexto(Grupo::Reducao, &padrao), Regra::Veda);

    // UB13-30: finalidade 4 (devolução) dispensa exigência de gIBSCBS (vira Permite).
    let mut devolucao = ContextoOperacao::default();
    devolucao.finalidade = 4;
    assert_eq!(
        c.regra_no_contexto(Grupo::IbsCbs, &devolucao),
        Regra::Permite
    );

    // UB13-30: Simples Nacional sem tpRegimeIBSCBS dispensa exigência de gIBSCBS.
    let mut simples = ContextoOperacao::default();
    simples.regime = TaxRegime::SimplesNacional;
    assert_eq!(c.regra_no_contexto(Grupo::IbsCbs, &simples), Regra::Permite);
    simples.tp_regime_ibs_cbs = Some("1".into());
    assert_eq!(c.regra_no_contexto(Grupo::IbsCbs, &simples), Regra::Exige);

    // UB26-20: compra governamental exige gRed mesmo em CST 000.
    let mut gov = ContextoOperacao::default();
    gov.compra_gov = Some(CompraGovernamental::new(
        EnteGovernamental::Uniao,
        Rate4(397_000),
    ));
    assert_eq!(c.regra_no_contexto(Grupo::Reducao, &gov), Regra::Exige);
}

#[test]
fn calcular_base_nfe_segue_lc_214_art_12_e_cronograma() {
    let mut comp = ComponentesBaseNfe::new(Cents(100_000)); // R$ 1000,00
    comp.v_frete = Cents(5_000); // + R$ 50,00
    comp.v_seg = Cents(1_000); // + R$ 10,00
    comp.v_outro = Cents(2_000); // + R$ 20,00
    comp.v_desc = Cents(3_000); // - R$ 30,00
    comp.v_ii = Cents(4_000); // + R$ 40,00
    comp.v_is = Cents(6_000); // + R$ 60,00 -> bruto = R$ 1150,00
    comp.v_icms = Cents(18_000); // - R$ 180,00
    comp.v_pis = Cents(1_650); // - R$ 16,50
    comp.v_cofins = Cents(7_600); // - R$ 76,00

    // Antes de 2026: sem fórmula.
    assert_eq!(
        calcular_base(&comp, dia("2025-12-31")),
        Err(Erro::BaseSemFormula(dia("2025-12-31")))
    );

    // 2026..2032: exclui ICMS, PIS, COFINS e ISSQN (1150 - 180 - 16.50 - 76 = 877.50).
    assert_eq!(
        calcular_base(&comp, dia("2026-06-01")).unwrap(),
        Cents(87_750)
    );
    assert_eq!(
        calcular_base(&comp, dia("2027-03-01")).unwrap(),
        Cents(87_750)
    );

    // A partir de 2033: tributos legados extintos, base é R$ 1150,00.
    assert_eq!(
        calcular_base(&comp, dia("2033-01-01")).unwrap(),
        Cents(115_000)
    );

    // Base negativa recusada.
    comp.v_desc = Cents(500_000);
    assert_eq!(
        calcular_base(&comp, dia("2027-03-01")),
        Err(Erro::BaseNegativa)
    );
}

#[test]
fn reducao_de_base_e_devolucao_passam_na_conferencia_nfe() {
    // Base R$ 1000,00; redução BC IBS R$ 200,00; redução BC CBS R$ 200,00; devolução CBS R$ 10,00; diferimento 25%.
    let mut item = ItemDaNota::new("515", "515001", Cents(100_000));
    item.diferimento = Some(Rate4(250_000));
    item.reducao_base_ibs = Some(Cents(20_000));
    item.reducao_base_cbs = Some(Cents(20_000));
    item.devolucao_cbs = Some(Cents(1_000));

    let calc = calcular(dia("2027-03-01"), &[item]).unwrap();
    let mut n = montar_nota("2027-03-01", calc);
    // Marca bem de capital usado conforme regra UB16a-10.
    n.items[0].bem_capital_usado = Some(BemCapitalUsado::Venda);

    // CBS: alíquota efetiva 10,4% * 0,4 = 4,16%.
    // Diferimento usa base cheia: 1000 * 4,16% * 25% = 10,40.
    // Valor final: (1000 - 200) * 4,16% - 10,40 - 10,00 = 33,28 - 10,40 - 10,00 = 12,88.
    let g_cbs = &n.items[0]
        .ibs_cbs
        .as_ref()
        .unwrap()
        .g_ibs_cbs
        .as_ref()
        .unwrap()
        .g_cbs;
    assert_eq!(g_cbs.g_dif.as_ref().unwrap().v_dif, "10.40");
    assert_eq!(g_cbs.g_dev_trib.as_ref().unwrap().v_dev_trib, "10.00");
    assert_eq!(g_cbs.v_cbs, "12.88");
    assert_eq!(
        n.ibs_cbs_tot.as_ref().unwrap().g_cbs_v_dev_trib.as_deref(),
        Some("10.00")
    );
    assert_eq!(conferir_nfe(&n).unwrap(), vec![]);

    // gDevTrib vedado na NFC-e (UB62-10).
    let mut item_nfce = ItemDaNota::new("000", "000001", Cents(100_000));
    item_nfce.devolucao_cbs = Some(Cents(100));
    let ctx_nfce = ContextoOperacao::para_documento(Documento::Nfce);
    assert!(matches!(
        calcular_com_contexto(dia("2027-03-01"), &ctx_nfce, &[item_nfce]),
        Err(Erro::DevolucaoInvalida(_))
    ));

    // Redução de base > base recusada.
    let mut it = Item::new(
        Cents(10_000),
        Aliquotas::vigentes(dia("2027-03-01")).unwrap(),
    );
    it.reducao_base_ibs = Some(Cents(10_001));
    assert_eq!(
        it.calcular(),
        Err(Erro::ReducaoBaseInvalida {
            tributo: Tributo::IbsUf,
            campo: "vRedBCIBS",
        })
    );
}

#[test]
fn credito_presumido_deduz_do_v_ibs_e_acumula_totais() {
    // cClassTrib 000003 permite gCredPresOper; cCredPres 11 deduz do tributo (UB54a-10).
    let mut cred = ParametrosCredPres::new("11");
    cred.percentual_ibs = Some(Rate4(500)); // 0,05% sobre R$ 1000,00 = R$ 0,50
    let mut item = ItemDaNota::new("000", "000003", Cents(100_000));
    item.credito_presumido = Some(cred);

    let calc = calcular(dia("2027-03-01"), &[item]).unwrap();
    let n = montar_nota("2027-03-01", calc);

    let ibs_cbs = n.items[0].ibs_cbs.as_ref().unwrap();
    // vIBSUF = 0.50, vIBSMun = 0.50, vCredPres = 0.50 (deduz!) -> vIBS = 0.50.
    assert_eq!(
        ibs_cbs.g_ibs_cbs.as_ref().unwrap().v_ibs.as_deref(),
        Some("0.50")
    );
    assert_eq!(
        n.ibs_cbs_tot.as_ref().unwrap().g_ibs_v_cred_pres.as_deref(),
        Some("0.50")
    );
    assert_eq!(conferir_nfe(&n).unwrap(), vec![]);

    // Crédito presumido CBS com percentual fixo da tabela (cCredPres 13 = 7%) e condição suspensiva.
    let mut cred_susp = ParametrosCredPres::new("13");
    cred_susp.condicao_suspensiva_cbs = true;
    let mut item2 = ItemDaNota::new("000", "000003", Cents(100_000));
    item2.credito_presumido = Some(cred_susp);
    let calc2 = calcular(dia("2027-03-01"), &[item2]).unwrap();
    assert_eq!(calc2.total.g_cbs_v_cred_pres.as_deref(), Some("0.00"));
    assert_eq!(
        calc2.total.g_cbs_v_cred_pres_cond_sus.as_deref(),
        Some("70.00")
    );
}

#[test]
fn tributacao_regular_calculada_passa_na_conferencia() {
    let data = dia("2027-03-01");
    let reg = ParametrosTribRegular::de_classificacao("200", "200034", data).unwrap();
    let mut item = ItemDaNota::new("550", "550001", Cents(100_000));
    item.tributacao_regular = Some(reg);

    let calc = calcular(data, &[item]).unwrap();
    let n = montar_nota("2027-03-01", calc);

    let g_reg = n.items[0]
        .ibs_cbs
        .as_ref()
        .unwrap()
        .g_trib_regular
        .as_ref()
        .unwrap();
    assert_eq!(g_reg.cst_reg, "200");
    assert_eq!(g_reg.c_class_trib_reg, "200034");
    assert_eq!(g_reg.p_aliq_efet_reg_cbs, "4.1600");
    assert_eq!(g_reg.v_trib_reg_cbs, "41.60");
    assert_eq!(conferir_nfe(&n).unwrap(), vec![]);
}

#[test]
fn compra_governamental_aloca_por_ente_e_passa_na_conferencia() {
    for (ente, tp_str) in [
        (EnteGovernamental::Uniao, "1"),
        (EnteGovernamental::Estado, "2"),
        (EnteGovernamental::DistritoFederal, "3"),
        (EnteGovernamental::Municipio, "4"),
    ] {
        let mut ctx = ContextoOperacao::default();
        ctx.compra_gov = Some(CompraGovernamental::new(ente, Rate4(397_000)));

        let calc = calcular_com_contexto(
            dia("2027-03-01"),
            &ctx,
            &[ItemDaNota::new("000", "000001", Cents(100_000))],
        )
        .unwrap();
        let mut n = montar_nota("2027-03-01", calc);
        n.compra_gov = Some(CompraGovData::new(tp_str, "39.7000", "1"));

        let g = n.items[0]
            .ibs_cbs
            .as_ref()
            .unwrap()
            .g_ibs_cbs
            .as_ref()
            .unwrap();
        // Sem redução própria, pRedAliq = 0.0000 (regra UB27-10).
        assert_eq!(g.g_cbs.g_red.as_ref().unwrap().p_red_aliq, "0.0000");
        assert!(
            n.items[0]
                .ibs_cbs
                .as_ref()
                .unwrap()
                .g_trib_compra_gov
                .is_some()
        );
        assert_eq!(conferir_nfe(&n).unwrap(), vec![], "ente {tp_str}");
    }
}

#[test]
fn monofasia_calcula_ad_rem_retencao_retido_diferimento_e_totais() {
    let mut mono = ItemMonofasico::padrao(
        Quantidade4(1_000_000), // 100.0000 L
        Rate4(12_500),          // R$ 1,2500 / L -> R$ 125,00
        Rate4(7_500),           // R$ 0,7500 / L -> R$ 75,00
    );
    mono.retencao = Some(ParcelaMonofasica::new(
        Quantidade4(200_000), // 20.0000 L
        Rate4(10_000),        // R$ 1,0000 -> R$ 20,00
        Rate4(5_000),         // R$ 0,5000 -> R$ 10,00
    ));
    mono.retido_anteriormente = Some(ParcelaMonofasica::new(
        Quantidade4(100_000), // 10.0000 L
        Rate4(5_000),         // R$ 5,00
        Rate4(2_500),         // R$ 2,50
    ));
    mono.diferimento = Some(DiferimentoMonofasico::new(
        Rate4(200_000), // 20% sobre 125,00 = 25,00
        Rate4(100_000), // 10% sobre 75,00 = 7,50
    ));

    let calc = mono.calcular().unwrap();
    assert_eq!(calc.padrao.unwrap().v_ibs, Cents(12_500));
    assert_eq!(calc.padrao.unwrap().v_cbs, Cents(7_500));
    assert_eq!(calc.diferimento.unwrap().v_ibs_dif, Cents(2_500));
    assert_eq!(calc.diferimento.unwrap().v_cbs_dif, Cents(750));
    // Totais item: (125 + 20 - 25 = 120,00) e (75 + 10 - 7,50 = 77,50).
    assert_eq!(calc.v_tot_ibs_mono_item, Cents(12_000));
    assert_eq!(calc.v_tot_cbs_mono_item, Cents(7_750));

    let tot = totalizar_monofasia(&[calc]).unwrap();
    assert_eq!(tot.v_ibs_mono, Cents(12_500));
    assert_eq!(tot.v_cbs_mono, Cents(7_500));
    assert_eq!(tot.v_ibs_mono_reten, Cents(2_000));
    assert_eq!(tot.v_cbs_mono_reten, Cents(1_000));
    assert_eq!(tot.v_ibs_mono_ret, Cents(500));
    assert_eq!(tot.v_cbs_mono_ret, Cents(250));

    // Integração em adaptadores::nfe::calcular (CST 620).
    let mut item = ItemDaNota::new("620", "620001", Cents(0));
    item.monofasia = Some(mono);
    let nota = calcular(dia("2027-03-01"), &[item]).unwrap();
    let g_mono = nota.itens[0].g_ibs_cbs_mono.as_ref().unwrap();
    assert_eq!(g_mono.v_tot_ibs_mono_item, "120.00");
    assert_eq!(g_mono.v_tot_cbs_mono_item, "77.50");
    assert_eq!(nota.total.g_mono_v_ibs_mono.as_deref(), Some("125.00"));
    assert_eq!(nota.total.g_mono_v_cbs_mono_ret.as_deref(), Some("2.50"));

    // Validação do XML gerado pelo fiscal-core.
    g_mono.validate().unwrap();
}

#[test]
fn imposto_seletivo_ad_valorem_especifico_e_hibrido_com_totalizacao() {
    let ad_val = ItemImpostoSeletivo::ad_valorem("000", "000001", Cents(100_000), Rate4(50_000))
        .calcular()
        .unwrap();
    assert_eq!(ad_val.v_ad_valorem, Cents(5_000));
    assert_eq!(ad_val.v_especifico, Cents(0));
    assert_eq!(ad_val.v_is, Cents(5_000));
    let is_data = ad_val.to_is_data();
    assert_eq!(is_data.v_is, "50.00");
    is_data.validate().unwrap();

    let espec = ItemImpostoSeletivo::especifico(
        "000",
        "000002",
        "LT",
        Quantidade4(100_000), // 10.0000 LT
        Rate4(15_000),        // R$ 1,5000 / LT -> R$ 15,00
    )
    .calcular()
    .unwrap();
    assert_eq!(espec.v_ad_valorem, Cents(0));
    assert_eq!(espec.v_especifico, Cents(1_500));
    assert_eq!(espec.v_is, Cents(1_500));

    let hibrido = ItemImpostoSeletivo::hibrido(
        "000",
        "000003",
        Cents(200_000), // R$ 2000,00
        Rate4(25_000),  // 2,5% -> R$ 50,00
        "LT",
        Quantidade4(200_000), // 20.0000 LT
        Rate4(10_000),        // R$ 1,0000 -> R$ 20,00
    )
    .calcular()
    .unwrap();
    assert_eq!(hibrido.v_ad_valorem, Cents(5_000));
    assert_eq!(hibrido.v_especifico, Cents(2_000));
    assert_eq!(hibrido.v_is, Cents(7_000));
    let hibrido_data = hibrido.to_is_data();
    assert_eq!(hibrido_data.v_is, "70.00");
    hibrido_data.validate().unwrap();

    let totais = totalizar_is(&[ad_val, espec, hibrido]).unwrap();
    assert_eq!(totais.v_is, Cents(13_500));
    assert_eq!(totais.to_is_tot_data().v_is, "135.00");

    // Item usado na composição de InvoiceItemData sem erro.
    let mut inv_item = InvoiceItemData::new(
        1,
        "001",
        "Bebida",
        "22030000",
        "5102",
        "LT",
        10.0,
        Cents(10_000),
        Cents(100_000),
        "00",
        Rate(1800),
        Cents(18_000),
        "01",
        "01",
    );
    inv_item.is_data = Some(hibrido_data);
    assert!(inv_item.is_data.is_some());
}
