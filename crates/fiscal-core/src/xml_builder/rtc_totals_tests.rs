//! `vItem` e `vNFTot` com IBS, CBS e IS, antes e depois do início da cobrança.

use crate::FiscalError;
use crate::newtypes::{Cents, IbgeCode, Rate};
use crate::tax_ibs_cbs::{
    GCbsData, GIbsCbsData, GIbsCbsMonoData, GIbsMunData, GIbsUfData, IbsCbsData, IbsCbsTotData,
    IsTotData,
};
use crate::tax_is::IsData;
use crate::tax_issqn::IssqnData;
use crate::types::{
    CalculationMethod, ImpostoDevolData, InvoiceItemData, InvoiceModel, IssqnTotData, IssuerData,
    PaymentData, SchemaVersion, SefazEnvironment, TaxRegime,
};
use crate::xml_builder::InvoiceBuilder;

use CalculationMethod::{RtcByDate, V1, V2};

/// Os dois lados da virada do ano e do início da cobrança.
const ANTES: [&str; 3] = ["2026-12-31", "2027-01-01", "2027-02-28"];
const DEPOIS: &str = "2027-03-01";

fn item(numero: u32, total: i64) -> InvoiceItemData {
    let total = Cents(total);
    InvoiceItemData::new(
        numero,
        "001",
        "Produto",
        "27101259",
        "5102",
        "UN",
        1.0,
        total,
        total,
        "102",
        Rate(0),
        Cents(0),
        "99",
        "99",
    )
}

fn ibs_cbs(v_ibs: &str, v_cbs: &str) -> IbsCbsData {
    let g = GIbsCbsData::new(
        "100.00",
        GIbsUfData::new("0.05", v_ibs),
        GIbsMunData::new("0.05", "0.00"),
        GCbsData::new("10.40", v_cbs),
    );
    IbsCbsData::new("000", "000001").g_ibs_cbs(g.v_ibs(v_ibs))
}

fn totais(v_ibs: &str, v_cbs: &str) -> IbsCbsTotData {
    let mut t = IbsCbsTotData::new("200.00");
    t.g_ibs_v_ibs = Some(v_ibs.into());
    t.g_cbs_v_cbs = Some(v_cbs.into());
    t
}

/// Dois itens de R$ 100,00 com R$ 0,10 de IBS e R$ 10,40 de CBS cada um. O
/// primeiro também tem R$ 5,00 de IS.
fn nota(dia: &str, metodo: CalculationMethod) -> InvoiceBuilder {
    let issuer = IssuerData::new(
        "12345678000199",
        "123456789",
        "Test Company",
        TaxRegime::SimplesNacional,
        "SP",
        IbgeCode("3550308".to_string()),
        "Sao Paulo",
        "Av Paulista",
        "1000",
        "Bela Vista",
        "01310100",
    );
    let is = IsData::new("000", "000001", "5.00")
        .v_bc_is("100.00")
        .p_is("5.00");
    InvoiceBuilder::new(issuer, SefazEnvironment::Homologation, InvoiceModel::Nfe)
        .schema_version(SchemaVersion::PL010)
        .issued_at(format!("{dia}T23:30:00-03:00").parse().unwrap())
        .add_item(
            item(1, 10_000)
                .ibs_cbs(ibs_cbs("0.10", "10.40"))
                .is_data(is),
        )
        .add_item(item(2, 10_000).ibs_cbs(ibs_cbs("0.10", "10.40")))
        .ibs_cbs_tot(totais("0.20", "20.80"))
        .is_tot(IsTotData::new("5.00"))
        .payments(vec![PaymentData::new("01", Cents(20_000))])
        .calculation_method(metodo)
}

fn valores<'a>(xml: &'a str, nome: &str) -> Vec<&'a str> {
    let (abre, fecha) = (format!("<{nome}>"), format!("</{nome}>"));
    xml.split(&abre)
        .skip(1)
        .map(|resto| resto.split(&fecha).next().unwrap())
        .collect()
}

/// `(vItem de cada item, vNF, vNFTot)`.
fn totais_do_xml(nota: InvoiceBuilder) -> (Vec<String>, String, String) {
    let nota = nota.build().unwrap();
    let ler = |nome| -> Vec<String> {
        let achados = valores(nota.xml(), nome);
        achados.into_iter().map(String::from).collect()
    };
    (ler("vItem"), ler("vNF").concat(), ler("vNFTot").concat())
}

fn esperado(v_item: [&str; 2], v_nf_tot: &str) -> (Vec<String>, String, String) {
    (
        v_item.map(String::from).to_vec(),
        "200.00".into(),
        v_nf_tot.into(),
    )
}

/// A saída existente: `vNFTot` soma em qualquer data e `vItem` nunca soma.
#[test]
fn padrao_nao_muda_em_nenhuma_data() {
    assert_eq!(CalculationMethod::default(), V2);
    for dia in ANTES.into_iter().chain([DEPOIS]) {
        for metodo in [V1, V2] {
            assert_eq!(
                totais_do_xml(nota(dia, metodo)),
                esperado(["100.00", "100.00"], "226.00"),
                "{dia} {metodo:?}"
            );
        }
    }
}

#[test]
fn por_data_nao_soma_antes_da_cobranca() {
    for dia in ANTES {
        assert_eq!(
            totais_do_xml(nota(dia, RtcByDate)),
            esperado(["100.00", "100.00"], "200.00"),
            "{dia}"
        );
    }
}

#[test]
fn por_data_soma_nos_dois_a_partir_da_cobranca() {
    assert_eq!(
        totais_do_xml(nota(DEPOIS, RtcByDate)),
        esperado(["115.50", "110.50"], "226.00")
    );
}

/// 28/02/2027 às 23h30 em Brasília já é 01/03/2027 em UTC. Vale a data local.
#[test]
fn por_data_usa_a_data_local_da_emissao() {
    let em_utc = nota("2027-02-28", RtcByDate);
    assert_eq!(totais_do_xml(em_utc).2, "200.00");
    let nota = nota(DEPOIS, RtcByDate).issued_at("2027-03-01T00:00:00-03:00".parse().unwrap());
    assert_eq!(totais_do_xml(nota).2, "226.00");
}

#[test]
fn por_data_soma_os_monofasicos() {
    let mono =
        IbsCbsData::new("620", "620001").g_ibs_cbs_mono(GIbsCbsMonoData::new("1.00", "2.00"));
    let com_mono = |dia| nota(dia, RtcByDate).add_item(item(3, 1_000).ibs_cbs(mono.clone()));
    let (v_item, _, v_nf_tot) = totais_do_xml(com_mono(DEPOIS));
    assert_eq!((v_item[2].as_str(), v_nf_tot.as_str()), ("13.00", "239.00"));
    let (v_item, _, v_nf_tot) = totais_do_xml(com_mono("2027-02-28"));
    assert_eq!((v_item[2].as_str(), v_nf_tot.as_str()), ("10.00", "210.00"));
}

#[test]
fn valor_informado_prevalece_em_qualquer_metodo_e_data() {
    for dia in ANTES.into_iter().chain([DEPOIS]) {
        for metodo in [V1, V2, RtcByDate] {
            let informado = nota(dia, metodo).v_nf_tot_override(Cents(12_345));
            assert_eq!(totais_do_xml(informado).2, "123.45", "{dia} {metodo:?}");
        }
    }
    // Com `vItem` informado, `vNFTot` continua igual à soma dos itens (W60-10).
    for (dia, v_nf_tot) in [("2027-02-28", "250.00"), (DEPOIS, "276.00")] {
        let extra = item(3, 1_000).v_item(Cents(5_000));
        let (v_item, v_nf, total) = totais_do_xml(nota(dia, RtcByDate).add_item(extra));
        assert_eq!((v_item[2].as_str(), v_nf.as_str()), ("50.00", "210.00"));
        assert_eq!(total, v_nf_tot, "{dia}");
    }
}

/// Um item fora do total da nota (`indTot = 0`) também fica fora do `vNFTot`.
#[test]
fn item_fora_do_total_nao_entra_no_v_nf_tot() {
    let brinde = item(3, 1_000).ibs_cbs(ibs_cbs("0.01", "1.04")).ind_tot(0);
    let (_, v_nf, v_nf_tot) = totais_do_xml(nota(DEPOIS, RtcByDate).add_item(brinde));
    assert_eq!((v_nf.as_str(), v_nf_tot.as_str()), ("200.00", "226.00"));
}

/// Serviço entra no `vNF` pelo `vServ` e leva os seus tributos ao `vNFTot`.
#[test]
fn servico_com_issqn_soma_os_tributos() {
    let servico = item(3, 1_000)
        .issqn(IssqnData::new(1_000, 500, 50, "3550308", "14.01"))
        .ibs_cbs(ibs_cbs("0.01", "1.04"))
        .ind_tot(0);
    let mut issqn_tot = IssqnTotData::new("2027-03-01");
    issqn_tot.v_serv = Some(Cents(1_000));
    let nota = nota(DEPOIS, RtcByDate)
        .add_item(servico)
        .issqn_tot(issqn_tot);
    let (v_item, v_nf, v_nf_tot) = totais_do_xml(nota);
    assert_eq!(v_item[2], "11.05");
    assert_eq!((v_nf.as_str(), v_nf_tot.as_str()), ("210.00", "237.05"));
}

#[test]
fn texto_invalido_no_total_vira_erro() {
    let campo_do_erro = |nota: InvoiceBuilder| match nota.build() {
        Err(FiscalError::InvalidTaxData(m)) => m.split(':').next().unwrap().to_string(),
        Err(outro) => panic!("erro inesperado: {outro:?}"),
        Ok(_) => panic!("valor inválido aceito"),
    };
    for metodo in [V1, V2, RtcByDate] {
        for ruim in [
            "",
            "abc",
            "1,00",
            "1e2",
            "-1.00",
            "1.5",
            "1.005",
            "12345678901234.00",
        ] {
            let nota = || nota(DEPOIS, metodo);
            let erro = campo_do_erro(nota().ibs_cbs_tot(totais(ruim, "1.00")));
            assert_eq!(erro, "IBSCBSTot.vIBS", "{ruim:?}");
            let erro = campo_do_erro(nota().ibs_cbs_tot(totais("1.00", ruim)));
            assert_eq!(erro, "IBSCBSTot.vCBS", "{ruim:?}");
            let erro = campo_do_erro(nota().is_tot(IsTotData::new(ruim)));
            assert_eq!(erro, "ISTot.vIS", "{ruim:?}");
        }
    }
    // O IS do item só é somado, e por isso só é conferido, com a cobrança iniciada.
    let is = IsData::new("000", "000001", "abc")
        .v_bc_is("1.00")
        .p_is("5.00");
    let com_is = |dia| nota(dia, RtcByDate).add_item(item(3, 1_000).is_data(is.clone()));
    assert_eq!(campo_do_erro(com_is(DEPOIS)), "vIS");
    assert!(com_is("2027-02-28").build().is_ok());
}

/// No PL_009 os totais da reforma não são emitidos, então nada muda.
#[test]
fn leiaute_anterior_ignora_a_opcao() {
    let nota = nota(DEPOIS, RtcByDate)
        .schema_version(SchemaVersion::PL009)
        .ibs_cbs_tot(totais("abc", "abc"));
    let nota = nota.build().unwrap();
    assert!(valores(nota.xml(), "vItem").is_empty());
    assert!(valores(nota.xml(), "vNFTot").is_empty());
}

#[test]
fn opcao_tem_nome_estavel_no_json() {
    let json = serde_json::to_string(&RtcByDate).unwrap();
    assert_eq!(json, "\"rtcByDate\"");
}

/// Item de R$ 10,00 com `veicProd`, R$ 3,00 de ICMS-ST e R$ 0,50 de IPI devolvido.
fn veiculo(tp_op: &str) -> InvoiceItemData {
    let campos = serde_json::json!({
        "tpOp": tp_op, "chassi": "9BWZZZ377VT004251", "cCor": "1", "xCor": "Azul",
        "pot": "1", "cilin": "1", "pesoL": "1", "pesoB": "1", "nSerie": "1", "tpComb": "1",
        "nMotor": "1", "cmt": "1", "dist": "1", "anoMod": "2027", "anoFab": "2027",
        "tpPint": "1", "tpVeic": "1", "espVeic": "1", "vin": "N", "condVeic": "1",
        "cMod": "1", "cCorDenatran": "1", "lota": "1", "tpRest": "0",
    });
    let mut veiculo = com_st(item(3, 1_000)).ibs_cbs(ibs_cbs("0.01", "1.04"));
    veiculo.veic_prod = Some(serde_json::from_value(campos).unwrap());
    veiculo.imposto_devol = Some(ImpostoDevolData::new(Rate(10_000), Cents(50)));
    veiculo
}

/// Põe R$ 3,00 de ICMS-ST no item.
fn com_st(mut item: InvoiceItemData) -> InvoiceItemData {
    item.icms_cst = "202".into();
    item.icms_mod_bc_st = Some(4);
    item.icms_v_bc_st = Some(Cents(1_000));
    item.icms_p_icms_st = Some(Rate(1_000));
    item.icms_v_icms_st = Some(Cents(300));
    item
}

/// No faturamento direto de veículo novo (`tpOp` 2), ICMS-ST e IPI devolvido ficam fora de
/// `vItem` e de `vNFTot` (VB01-20). `V1`, `V2` e o `vNF` não mudam.
#[test]
fn faturamento_direto_de_veiculo_nao_soma_st() {
    let com_veiculo = |dia: &str, metodo, tp_op: &str| {
        let (v_item, v_nf, v_nf_tot) = totais_do_xml(nota(dia, metodo).add_item(veiculo(tp_op)));
        [v_item[2].clone(), v_nf, v_nf_tot]
    };
    for metodo in [V1, V2] {
        assert_eq!(
            com_veiculo(DEPOIS, metodo, "2"),
            ["13.50", "213.50", "239.50"]
        );
    }
    assert_eq!(
        com_veiculo(DEPOIS, RtcByDate, "1"),
        ["14.55", "213.50", "240.55"]
    );
    assert_eq!(
        com_veiculo(DEPOIS, RtcByDate, "2"),
        ["11.05", "213.50", "237.05"]
    );
    assert_eq!(
        com_veiculo("2027-02-28", RtcByDate, "2"),
        ["10.00", "213.50", "210.00"]
    );
}

/// Conteúdo de uma tag do grupo `ICMSTot`.
fn do_icms_tot<'a>(xml: &'a str, campo: &str) -> &'a str {
    let tot = xml.split_once("<ICMSTot>").unwrap().1;
    let valor = tot.split_once(&format!("<{campo}>")).unwrap().1;
    valor.split_once('<').unwrap().0
}

/// `faturamento_direto_sem_st` tira do `vNF` a ST e o IPI devolvido, e deixa frete e IPI. Os
/// totais de cada um continuam no XML.
#[test]
fn opcao_tira_a_st_do_v_nf_no_faturamento_direto() {
    let gerar = |schema, metodo, tp_op: &str, sem_st| {
        let mut carro = veiculo(tp_op);
        // Continuam na soma, com ou sem a opção.
        carro.v_frete = Some(Cents(70));
        carro.ipi_cst = Some("50".into());
        carro.ipi_c_enq = Some("999".into());
        carro.ipi_v_ipi = Some(Cents(5));
        let nota = nota(DEPOIS, metodo).schema_version(schema).add_item(carro);
        nota.faturamento_direto_sem_st(sem_st)
            .build()
            .unwrap()
            .xml()
            .to_owned()
    };
    for schema in [SchemaVersion::PL009, SchemaVersion::PL010] {
        for metodo in [V1, V2, RtcByDate] {
            for (tp_op, sem_st, v_nf) in [
                ("2", false, "214.25"),
                ("2", true, "210.75"), // menos 3,00 de ST e 0,50 de IPI devolvido
                ("1", false, "214.25"),
                ("1", true, "214.25"),
            ] {
                let xml = gerar(schema, metodo, tp_op, sem_st);
                let caso = format!("{schema:?} {metodo:?} tpOp {tp_op} sem_st {sem_st}");
                assert_eq!(do_icms_tot(&xml, "vNF"), v_nf, "{caso}");
                assert_eq!(do_icms_tot(&xml, "vST"), "3.00", "{caso}");
                assert_eq!(do_icms_tot(&xml, "vIPIDevol"), "0.50", "{caso}");
            }
        }
    }
}

/// Em `V1` e `V2`, `vNFTot` acompanha o `vNF`. Em `RtcByDate`, continua igual à soma dos
/// `vItem`, também com um item de fora do faturamento direto.
#[test]
fn opcao_mantem_v_nf_tot_coerente() {
    let totais = |metodo, sem_st, outro: Option<InvoiceItemData>| {
        let mut nota = nota(DEPOIS, metodo).add_item(veiculo("2"));
        if let Some(outro) = outro {
            nota = nota.add_item(outro);
        }
        totais_do_xml(nota.faturamento_direto_sem_st(sem_st))
    };
    for metodo in [V1, V2] {
        let (_, v_nf, v_nf_tot) = totais(metodo, true, None);
        assert_eq!([v_nf, v_nf_tot], ["210.00", "236.00"]);
    }
    let (v_item, v_nf, v_nf_tot) = totais(RtcByDate, false, None);
    assert_eq!(v_nf, "213.50");
    let com_opcao = totais(RtcByDate, true, None);
    assert_eq!(com_opcao, (v_item, "210.00".into(), v_nf_tot));

    // A exceção é da nota: a ST do outro item também sai do vNF, mas fica no vItem dele.
    let outro = com_st(item(4, 1_000));
    let (v_item, v_nf, v_nf_tot) = totais(RtcByDate, false, Some(outro.clone()));
    assert_eq!([v_item[3].as_str(), v_nf.as_str()], ["13.00", "226.50"]);
    let com_opcao = totais(RtcByDate, true, Some(outro));
    assert_eq!(com_opcao, (v_item, "220.00".into(), v_nf_tot));
}
