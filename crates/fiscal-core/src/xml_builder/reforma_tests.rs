//! Campos da reforma na NF-e e na NFC-e, conferidos no XSD do pacote PL_010.

use super::det::tests::validate_pl010_lote as conferir;
use super::{add_inf_paa, build_from_data};
use crate::newtypes::{Cents, IbgeCode, Rate};
use crate::tax_ibs_cbs::{
    GAjusteCompetData, GTribSnData, GTributoSnData, IbsCbsData, IbsCbsTotData,
};
use crate::types::*;

const CHAVE: &str = "41260304123456000190550010000001231123456780";
const CHAVE_ALFA: &str = "4126031A2B3C4D5E6F55001000000123112345678055";

fn item(numero: u32) -> InvoiceItemData {
    InvoiceItemData::new(
        numero,
        "001",
        "Produto",
        "84713012",
        "5102",
        "UN",
        1.0,
        Cents(100_000),
        Cents(100_000),
        "41",
        Rate(0),
        Cents(0),
        "07",
        "07",
    )
}

fn nota() -> InvoiceBuildData {
    let emitente = IssuerData::new(
        "12345678000199",
        "123456789",
        "Empresa de Teste",
        TaxRegime::Normal,
        "AM",
        IbgeCode("1302603".into()),
        "Manaus",
        "Rua Um",
        "1",
        "Centro",
        "69000000",
    );
    let mut nota: InvoiceBuildData = serde_json::from_value(serde_json::json!({
        "schemaVersion": SchemaVersion::PL010,
        "model": InvoiceModel::Nfe,
        "environment": SefazEnvironment::Production,
        "issuedAt": "2027-03-01T10:00:00-03:00",
        "issuer": emitente,
        "recipient": RecipientData::new("98765432000198", "Cliente de Teste"),
        "items": [item(1)],
    }))
    .unwrap();
    nota.payments.push(PaymentData::new("01", Cents(100_000)));
    nota
}

fn gerar(nota: &InvoiceBuildData) -> String {
    build_from_data(nota).unwrap().xml
}

fn validar(xml: &str) {
    conferir(xml).unwrap_or_else(|erros| panic!("{erros:?}\n{xml}"));
}

type Definir = fn(&mut InvoiceBuildData, &str);

/// Um campo de texto livre na API, com valores que o leiaute aceita e recusa.
struct Campo {
    tag: &'static str,
    definir: Definir,
    aceitos: &'static [&'static str],
    recusados: &'static [&'static str],
}

fn referenciado(chave: &str) -> DFeReferenciadoData {
    DFeReferenciadoData::new(chave)
}

fn pagamento() -> PgtoVincData {
    PgtoVincData::new("E123", "17", "12345678000199", "12345678")
}

const CAMPOS: &[Campo] = &[
    Campo {
        tag: "tpNFDebito",
        definir: |n, v| {
            n.purpose_code = Some(6);
            n.tp_nf_debito = Some(v.into());
        },
        aceitos: &["01", "06", "07", "09"],
        recusados: &["", "1", "00", "10"],
    },
    Campo {
        tag: "tpNFCredito",
        definir: |n, v| {
            n.purpose_code = Some(5);
            n.tp_nf_credito = Some(v.into());
        },
        aceitos: &["01", "03", "06"],
        recusados: &["", "6", "00", "07"],
    },
    Campo {
        tag: "cIndOp",
        definir: |n, v| n.c_ind_op = Some(v.into()),
        aceitos: &["010101", "100301"],
        recusados: &["", "10101", "0101010", "01010A"],
    },
    Campo {
        tag: "tpRegimeIBSCBS",
        definir: |n, v| n.issuer.tp_regime_ibs_cbs = Some(v.into()),
        aceitos: &["1", "2", "3", "4"],
        recusados: &["", "0", "5", "01"],
    },
    Campo {
        tag: "ISUFEmit",
        definir: |n, v| n.issuer.isuf_emit = Some(v.into()),
        aceitos: &["12345678", "123456789"],
        recusados: &["", "1234567", "1234567890", "12345678A"],
    },
    Campo {
        tag: "CPFAdicional",
        definir: |n, v| n.issuer.id_adicional = Some(v.into()),
        aceitos: &["12345678909"],
        recusados: &["1234567890A"],
    },
    Campo {
        tag: "CNPJAdicional",
        definir: |n, v| n.issuer.id_adicional = Some(v.into()),
        aceitos: &["12345678000199", "12ABC34501DE35"],
        recusados: &["", "1234567800019", "12.345.678/0001-99", "12abc34501de35"],
    },
    Campo {
        tag: "cIndOpCN",
        definir: |n, v| n.issuer.c_ind_op_cn = Some(v.into()),
        aceitos: &["1", "5"],
        recusados: &["", "0", "6"],
    },
    Campo {
        tag: "cCIBObra",
        definir: |n, v| destino(n).c_cib_obra = Some(v.into()),
        aceitos: &["123456789012", "ABCDEFGHIJKL"],
        recusados: &["", "12345678901", "1234567890123", " 23456789012"],
    },
    Campo {
        tag: "nDPI",
        definir: |n, v| n.items[0].n_dpi = Some(v.into()),
        aceitos: &["202700000000017"],
        recusados: &["", "20270000000001", "192700000000017", "20270000000001A"],
    },
    Campo {
        tag: "vUnComLiq",
        definir: |n, v| {
            n.items[0].valor_liquido = Some(ValorLiquidoData::new(v, Cents(90_000)));
        },
        aceitos: &["900", "900.1234567891", "0.5", "0", "12345678901"],
        recusados: &[
            "",
            "900.",
            "0900",
            "9,00",
            "-1",
            "1.12345678901",
            "123456789012",
        ],
    },
    Campo {
        tag: "cAtivSN",
        definir: |n, v| n.items[0].c_ativ_sn = Some(v.into()),
        aceitos: &["01", "02", "03", "04", "90"],
        recusados: &["", "1", "05", "99"],
    },
    Campo {
        tag: "tpIdentProd",
        definir: |n, v| n.items[0].ident_prod = Some(IdentProdData::new(v, vec!["AB12".into()])),
        aceitos: &["01", "02", "03", "04", "05", "90", "91", "99"],
        recusados: &["", "4", "06"],
    },
    Campo {
        tag: "cIdentProd",
        definir: |n, v| n.items[0].ident_prod = Some(IdentProdData::new("04", vec![v.into()])),
        aceitos: &["AB", "350000000000006"],
        recusados: &[
            "",
            "A",
            "AB ",
            "123456789012345678901234567890123456789012345678901",
        ],
    },
    Campo {
        tag: "indRefPerda",
        definir: |n, v| {
            n.items[0].dfe_referenciados = vec![referenciado(CHAVE).ind_ref_perda(v)];
        },
        aceitos: &["1", "2", "3"],
        recusados: &["", "0", "4"],
    },
    Campo {
        tag: "refNFe",
        definir: |n, v| n.items[0].pag_antecipado = Some(PagAntecipadoData::new(vec![v.into()])),
        aceitos: &[CHAVE, CHAVE_ALFA],
        recusados: &[
            "",
            "4126030412345600019055001000000123112345678",
            "4126031a2b3c4d5e6f55001000000123112345678055",
        ],
    },
    Campo {
        tag: "tpMeioPgto",
        definir: |n, v| {
            n.pgto_vinc = vec![pagamento()];
            n.pgto_vinc[0].tp_meio_pgto = v.into();
        },
        aceitos: &["17", "20"],
        recusados: &["", "1", "170", "1A"],
    },
    Campo {
        tag: "CNPJReceb",
        definir: |n, v| {
            n.pgto_vinc = vec![pagamento()];
            n.pgto_vinc[0].cnpj_receb = v.into();
        },
        aceitos: &["12345678000199", "12ABC34501DE35"],
        recusados: &["", "12345678909", "123456780001A9"],
    },
    Campo {
        tag: "CNPJBasePSP",
        definir: |n, v| {
            n.pgto_vinc = vec![pagamento()];
            n.pgto_vinc[0].cnpj_base_psp = v.into();
        },
        aceitos: &["12345678", "12ABC345"],
        recusados: &["", "1234567", "12345678000199", "12abc345"],
    },
];

fn destino(nota: &mut InvoiceBuildData) -> &mut RecipientData {
    nota.recipient.as_mut().unwrap()
}

/// O que o gerador aceita passa no XSD, e o que ele recusa o XSD também recusa.
#[test]
fn cada_campo_segue_o_leiaute() {
    for c in CAMPOS {
        let com = |valor| {
            let mut nota = nota();
            (c.definir)(&mut nota, valor);
            nota
        };
        let elemento = |valor: &str| format!("<{0}>{valor}</{0}>", c.tag);
        for valor in c.aceitos {
            let xml = gerar(&com(valor));
            assert!(xml.contains(&elemento(valor)), "{}: {valor}", c.tag);
            validar(&xml);
        }
        let xml = gerar(&com(c.aceitos[0]));
        for valor in c.recusados {
            let trocado = xml.replace(&elemento(c.aceitos[0]), &elemento(valor));
            assert_ne!(trocado, xml);
            assert!(conferir(&trocado).is_err(), "XSD, {}: {valor:?}", c.tag);
            let erro = build_from_data(&com(valor)).unwrap_err().to_string();
            assert!(erro.contains("não vale"), "{}: {erro}", c.tag);
        }
    }
}

/// Todos os campos que cabem na mesma nota, na ordem do leiaute.
#[test]
fn todos_os_campos_juntos_passam_no_xsd() {
    let mut nota = nota();
    nota.purpose_code = Some(6);
    nota.tp_nf_debito = Some("06".into());
    nota.intermediary_indicator = Some("0".into());
    nota.c_ind_op = Some("010101".into());
    nota.emission_process = Some("4".into());
    nota.issuer = nota
        .issuer
        .tp_regime_ibs_cbs("4")
        .isuf_emit("123456789")
        .id_adicional("12345678909")
        .c_ind_op_cn("4");
    destino(&mut nota).email = Some("a@b.com".into());
    destino(&mut nota).c_cib_obra = Some("123456789012".into());
    destino(&mut nota).id_adicional = Some("12345678000199".into());
    let mut segundo = item(2);
    segundo.extipi = Some("01".into());
    nota.items[0].ind_bem_movel_usado = Some(true);
    nota.items[0].x_ped = Some("1".into());
    nota.items.push(segundo);
    for i in &mut nota.items {
        let ibs_cbs = IbsCbsData::new("000", "000001").g_trib_sn(
            GTribSnData::new(GTributoSnData::new("0.60", "6.00"))
                .g_ibs_sn(GTributoSnData::new("0.10", "1.00")),
        );
        *i = i
            .clone()
            .ibs_cbs(ibs_cbs)
            .n_dpi("202700000000017")
            .valor_liquido(ValorLiquidoData::new("900.10", Cents(90_010)))
            .c_ativ_sn("01")
            .ident_prod(IdentProdData::new("99", vec![]).ind_automotor(false))
            .so_ibs_cbs(true)
            .v_icms_previsto(Cents(18_000))
            .inf_ad_prod("Observação")
            .dfe_referenciado(referenciado(CHAVE).n_item("1"))
            .dfe_referenciados(vec![
                referenciado(CHAVE_ALFA).n_item("990").ind_ref_perda("3"),
            ])
            .pag_antecipado(PagAntecipadoData::new(vec![
                CHAVE.into(),
                CHAVE_ALFA.into(),
            ]));
    }
    let mut total = IbsCbsTotData::new("");
    total.g_trib_sn_v_ibs_sn = Some("2.00".into());
    total.g_trib_sn_v_cbs_sn = Some("12.00".into());
    nota.ibs_cbs_tot = Some(total);
    nota.intermediary = Some(IntermediaryData::new("12345678000199").id_cad_int_tran("abc"));
    let mut outro = pagamento();
    outro.id_transacao = "E124".into();
    nota.pgto_vinc = vec![pagamento(), outro];
    nota.additional_info = Some(AdditionalInfo::new().taxpayer_note("Nota"));

    let xml = gerar(&nota);
    let paa = InfPaaData::new("12345678000199", "QUJD", "QUJD", "AQAB");
    let xml = add_inf_paa(&xml, &paa).unwrap();
    validar(&xml);

    let trechos = [
        "<finNFe>6</finNFe><tpNFDebito>06</tpNFDebito>",
        "</indIntermed><cIndOp>010101</cIndOp><procEmi>4</procEmi>",
        "</CRT><tpRegimeIBSCBS>4</tpRegimeIBSCBS><ISUFEmit>123456789</ISUFEmit>\
         <gIdentificacaoAdicional><CPFAdicional>12345678909</CPFAdicional>\
         </gIdentificacaoAdicional><gContranotaPR><cIndOpCN>4</cIndOpCN></gContranotaPR></emit>",
        "</email><cCIBObra>123456789012</cCIBObra><gIdentificacaoAdicional>\
         <CNPJAdicional>12345678000199</CNPJAdicional></gIdentificacaoAdicional></dest>",
        "</EXTIPI><nDPI>202700000000017</nDPI><CFOP>",
        "</vProd><vUnComLiq>900.10</vUnComLiq><vProdLiq>900.10</vProdLiq><cEANTrib>",
        "</indBemMovelUsado><cAtivSN>01</cAtivSN><xPed>",
        "<identProd><tpIdentProd>99</tpIdentProd><indAutomotor>0</indAutomotor></identProd></prod>",
        "<imposto><ICMS><ICMSPrevistoPagtoAntecip><vICMSPrevisto>180.00</vICMSPrevisto>\
         </ICMSPrevistoPagtoAntecip></ICMS><IBSCBS>",
        "<gTribSN><gIBSSN><pIBSSN>0.10</pIBSSN><vIBSSN>1.00</vIBSSN></gIBSSN>\
         <gCBSSN><pCBSSN>0.60</pCBSSN><vCBSSN>6.00</vCBSSN></gCBSSN></gTribSN></IBSCBS></imposto>",
        "<total><vProdLiqTot>1800.20</vProdLiqTot><ICMSTot>",
        "<IBSCBSTot><gTribSN><vIBSSN>2.00</vIBSSN><vCBSSN>12.00</vCBSSN></gTribSN></IBSCBSTot>",
        "</infIntermed><gPgtoVinc><gPgto nPag=\"1\" idTransacao=\"E123\">\
         <tpMeioPgto>17</tpMeioPgto><CNPJReceb>12345678000199</CNPJReceb>\
         <CNPJBasePSP>12345678</CNPJBasePSP></gPgto><gPgto nPag=\"2\" idTransacao=\"E124\">",
        "</gPgtoVinc><infAdic>",
        "<infPAA><CNPJPAA>12345678000199</CNPJPAA><PAASignature>\
         <SignatureValue>QUJD</SignatureValue><RSAKeyValue><Modulus>QUJD</Modulus>\
         <Exponent>AQAB</Exponent></RSAKeyValue></PAASignature></infPAA></infNFe>",
    ];
    for trecho in trechos {
        assert!(xml.contains(trecho), "falta {trecho}\n{xml}");
    }
    let referencias = format!(
        "<DFeReferenciado><chaveAcesso>{CHAVE}</chaveAcesso><nItem>1</nItem></DFeReferenciado>\
         <DFeReferenciado><chaveAcesso>{CHAVE_ALFA}</chaveAcesso><nItem>990</nItem>\
         <indRefPerda>3</indRefPerda></DFeReferenciado>\
         <gPagAntecipado><gRefNFe><refNFe>{CHAVE}</refNFe></gRefNFe>\
         <gRefNFe><refNFe>{CHAVE_ALFA}</refNFe></gRefNFe></gPagAntecipado></det>"
    );
    assert_eq!(xml.matches(&referencias).count(), 2, "{xml}");
}

/// O leiaute antigo não tem nenhum destes campos, e a nota sem eles não muda.
#[test]
fn pl009_nao_emite_os_campos_novos() {
    let mut antiga = nota();
    antiga.schema_version = SchemaVersion::PL009;
    let limpa = gerar(&antiga);
    for c in CAMPOS {
        let mut nota = nota();
        nota.schema_version = SchemaVersion::PL009;
        (c.definir)(&mut nota, c.recusados[0]);
        nota.purpose_code = None;
        let xml = gerar(&nota);
        assert!(!xml.contains(&format!("<{}>", c.tag)), "{}", c.tag);
        assert_eq!(xml.len(), limpa.len(), "{}", c.tag);
    }
}

/// `so_ibs_cbs` tira ICMS, PIS e COFINS do item e dos totais.
#[test]
fn item_so_de_ibs_e_cbs_nao_tem_os_outros_tributos() {
    let mut nota = nota();
    let item = &mut nota.items[0];
    item.icms_cst = "00".into();
    item.icms_rate = Rate(1800);
    item.icms_amount = Cents(18_000);
    item.pis_cst = "01".into();
    item.pis_v_pis = Some(Cents(1_650));
    item.cofins_cst = "01".into();
    item.cofins_v_cofins = Some(Cents(7_600));
    let com = gerar(&nota);
    assert!(com.contains("<vICMS>180.00</vICMS><vICMSDeson>"));
    assert!(com.contains("<vPIS>16.50</vPIS><vCOFINS>76.00</vCOFINS><vOutro>"));

    nota.items[0].so_ibs_cbs = true;
    nota.items[0].ibs_cbs = Some(IbsCbsData::new("000", "000001"));
    let sem = gerar(&nota);
    validar(&sem);
    for grupo in ["<ICMS>", "<PIS>", "<COFINS>"] {
        assert!(!sem.contains(grupo), "{grupo}");
    }
    assert!(sem.contains("<vICMS>0.00</vICMS>"));
    assert!(sem.contains("<vPIS>0.00</vPIS><vCOFINS>0.00</vCOFINS>"));
}

/// II e ISSQN vêm antes de PIS e COFINS no leiaute.
#[test]
fn ii_e_issqn_passam_no_xsd() {
    let mut importada = nota();
    importada.items[0].ipi_cst = Some("53".into());
    importada.items[0].ii_v_bc = Some(Cents(100_000));
    let mut servico = nota();
    let issqn = crate::tax_issqn::IssqnData::new(100_000, 500, 5_000, "1302603", "01.01");
    servico.items[0].issqn = Some(issqn.ind_iss("1").ind_incentivo("2"));
    for (nota, grupo) in [(importada, "</II><PIS>"), (servico, "</ISSQN><PIS>")] {
        let xml = gerar(&nota);
        validar(&xml);
        assert!(xml.contains(grupo), "{xml}");
    }
}

/// Na internação, o II do item fica fora do total e do `vNF` (W11-10 e W16-10).
#[test]
fn ii_da_internacao_nao_entra_no_total() {
    let mut nota = nota();
    nota.calculation_method = CalculationMethod::RtcByDate;
    nota.items.push(item(2));
    nota.items[0].ii_v_bc = Some(Cents(100_000));
    nota.items[0].ii_v_ii = Some(Cents(5_000));
    nota.items[0].ibs_cbs = Some(IbsCbsData::new("000", "000001"));
    nota.ibs_cbs_tot = Some(IbsCbsTotData::new(""));
    let vendida = gerar(&nota);
    assert!(vendida.contains("<vII>50.00</vII><vIPI>0.00</vIPI>"));
    assert!(vendida.contains("<vNF>2050.00</vNF>"));
    assert!(vendida.contains("<vNFTot>2050.00</vNFTot>"));

    // O nDPI de um item vale para a nota toda. O vItem continua com o II.
    nota.items[1].n_dpi = Some("202700000000017".into());
    let internada = gerar(&nota);
    validar(&internada);
    assert!(internada.contains("<vII>0.00</vII><vIPI>0.00</vIPI>"));
    assert!(internada.contains("<vNF>2000.00</vNF>"));
    assert!(internada.contains("<vItem>1050.00</vItem>"));
    assert!(internada.contains("<vNFTot>2050.00</vNFTot>"));
}

fn veiculo_faturamento_direto() -> VeicProdData {
    serde_json::from_value(serde_json::json!({
        "tpOp": "2", "chassi": "9BWZZZ377VT004251", "cCor": "1", "xCor": "Azul",
        "pot": "1", "cilin": "1", "pesoL": "1", "pesoB": "1", "nSerie": "1",
        "tpComb": "01", "nMotor": "1", "cmt": "1", "dist": "1", "anoMod": "2027",
        "anoFab": "2027", "tpPint": "1", "tpVeic": "01", "espVeic": "1", "vin": "N",
        "condVeic": "1", "cMod": "1", "cCorDenatran": "01", "lota": "1", "tpRest": "0",
    }))
    .unwrap()
}

/// A opção pode faltar no JSON, e o padrão soma a ST. Com ela, o XML continua válido.
#[test]
fn faturamento_direto_sem_st_no_json() {
    let mut nota = nota();
    let carro = &mut nota.items[0];
    carro.icms_cst = "10".into();
    carro.icms_mod_bc = Some(3);
    carro.icms_mod_bc_st = Some(4);
    carro.icms_v_bc_st = Some(Cents(100_000));
    carro.icms_p_icms_st = Some(Rate(1_200));
    carro.icms_v_icms_st = Some(Cents(12_000));
    carro.icms_v_bc_fcp_st = Some(Cents(100_000));
    carro.icms_p_fcp_st = Some(Rate(200));
    carro.icms_v_fcp_st = Some(Cents(2_000));
    carro.veic_prod = Some(veiculo_faturamento_direto());
    let mut json = serde_json::to_value(&nota).unwrap();
    let campos = json.as_object_mut().unwrap();
    assert_eq!(
        campos.remove("faturamentoDiretoSemSt"),
        Some(serde_json::Value::Bool(false))
    );
    let padrao: InvoiceBuildData = serde_json::from_value(json.clone()).unwrap();
    let padrao = gerar(&padrao);
    validar(&padrao);
    assert!(padrao.contains("<vNF>1140.00</vNF>"));

    json["faturamentoDiretoSemSt"] = true.into();
    let com_opcao: InvoiceBuildData = serde_json::from_value(json).unwrap();
    let com_opcao = gerar(&com_opcao);
    validar(&com_opcao);
    assert!(com_opcao.contains("<vST>120.00</vST><vFCPST>20.00</vFCPST>"));
    assert!(com_opcao.contains("<vNF>1000.00</vNF>"));
}

/// Nota com um item de R$ 1.000,00, R$ 120,00 de ICMS-ST e R$ 20,00 de FCP-ST.
fn nota_com_fcp_st(regime: TaxRegime, situacao: &str) -> InvoiceBuildData {
    let mut nota = nota();
    nota.issuer.tax_regime = regime;
    let item = &mut nota.items[0];
    item.icms_cst = situacao.into();
    item.icms_mod_bc = Some(3);
    item.icms_mod_bc_st = Some(4);
    item.icms_v_bc_st = Some(Cents(100_000));
    item.icms_p_icms_st = Some(Rate(1_200));
    item.icms_v_icms_st = Some(Cents(12_000));
    item.icms_v_bc_fcp_st = Some(Cents(100_000));
    item.icms_p_fcp_st = Some(Rate(200));
    item.icms_v_fcp_st = Some(Cents(2_000));
    item.icms_p_cred_sn = Some(Rate(0));
    item.icms_v_cred_icms_sn = Some(Cents(0));
    nota
}

/// O FCP-ST entra em `vFCPST`, `vNF`, `vItem` e `vNFTot` com CSOSN, como já entrava com CST.
#[test]
fn fcp_st_entra_nos_totais_com_csosn_e_com_cst() {
    use CalculationMethod::{RtcByDate, V1, V2};
    for (regime, situacao) in [
        (TaxRegime::SimplesNacional, "201"),
        (TaxRegime::SimplesNacional, "202"),
        (TaxRegime::SimplesNacional, "203"),
        (TaxRegime::SimplesNacional, "900"),
        (TaxRegime::Normal, "10"),
    ] {
        for metodo in [V1, V2, RtcByDate] {
            let mut nota = nota_com_fcp_st(regime, situacao);
            nota.calculation_method = metodo;
            nota.items[0].ibs_cbs = Some(IbsCbsData::new("410", "410999"));
            // Dois itens: o total é a soma, e não o valor do último.
            let mut segundo = nota.items[0].clone();
            segundo.item_number = 2;
            nota.items.push(segundo);
            nota.ibs_cbs_tot = Some(IbsCbsTotData::new("0.00"));
            let xml = gerar(&nota);
            validar(&xml);
            let caso = format!("{situacao} {metodo:?}\n{xml}");
            assert!(xml.contains("<vST>240.00</vST>"), "{caso}");
            assert!(xml.contains("<vFCPST>40.00</vFCPST>"), "{caso}");
            assert!(xml.contains("<vNF>2280.00</vNF>"), "{caso}");
            assert_eq!(xml.matches("<vItem>1140.00</vItem>").count(), 2, "{caso}");
            assert!(xml.contains("<vNFTot>2280.00</vNFTot>"), "{caso}");
        }
    }
}

/// CSOSN sem ST ignora o FCP-ST informado, e com ST mas sem FCP-ST o total é zero.
#[test]
fn csosn_sem_fcp_st_nao_muda_os_totais() {
    let gerar_com = |situacao: &str, com_fcp: bool| {
        let mut nota = nota_com_fcp_st(TaxRegime::SimplesNacional, situacao);
        if !com_fcp {
            let item = &mut nota.items[0];
            (item.icms_v_bc_fcp_st, item.icms_p_fcp_st) = (None, None);
            item.icms_v_fcp_st = None;
        }
        let xml = gerar(&nota);
        validar(&xml);
        xml
    };
    for (situacao, com_fcp, v_nf) in [
        ("102", true, "1000.00"),
        ("500", true, "1000.00"),
        ("202", false, "1120.00"),
        ("900", false, "1120.00"),
    ] {
        let xml = gerar_com(situacao, com_fcp);
        assert!(xml.contains("<vFCPST>0.00</vFCPST>"), "{situacao}\n{xml}");
        assert!(
            xml.contains(&format!("<vNF>{v_nf}</vNF>")),
            "{situacao}\n{xml}"
        );
    }
}

/// `faturamento_direto_sem_st` também tira do `vNF` o FCP-ST do item com CSOSN.
#[test]
fn faturamento_direto_sem_st_tira_o_fcp_st_do_csosn() {
    let mut nota = nota_com_fcp_st(TaxRegime::SimplesNacional, "202");
    nota.items[0].veic_prod = Some(veiculo_faturamento_direto());
    assert!(gerar(&nota).contains("<vNF>1140.00</vNF>"));
    nota.faturamento_direto_sem_st = true;
    let xml = gerar(&nota);
    validar(&xml);
    assert!(xml.contains("<vST>120.00</vST><vFCPST>20.00</vFCPST>"));
    assert!(xml.contains("<vNF>1000.00</vNF>"));
}

#[test]
fn grupos_que_nao_podem_ir_juntos_ou_vazios() {
    let erro = |alterar: fn(&mut InvoiceBuildData)| {
        let mut nota = nota();
        alterar(&mut nota);
        build_from_data(&nota).unwrap_err().to_string()
    };
    let recopi = erro(|n| {
        n.items[0].n_recopi = Some("20270000000000000001".into());
        n.items[0].ident_prod = Some(IdentProdData::default());
    });
    assert!(recopi.contains("identProd não pode ir com"), "{recopi}");
    let servico = erro(|n| {
        n.items[0].issqn = Some(crate::tax_issqn::IssqnData::new(
            100_000, 500, 5_000, "1302603", "01.01",
        ));
        n.items[0].v_icms_previsto = Some(Cents(1));
    });
    assert!(servico.contains("não podem ir juntos"), "{servico}");
    let vazio = erro(|n| n.items[0].pag_antecipado = Some(PagAntecipadoData::new(vec![])));
    assert!(vazio.contains("gRefNFe"), "{vazio}");
    let repetido = erro(|n| n.pgto_vinc = vec![pagamento(), pagamento()]);
    assert!(repetido.contains("está repetido"), "{repetido}");
    let curto = erro(|n| {
        n.pgto_vinc = vec![pagamento()];
        n.pgto_vinc[0].id_transacao = "E".into();
    });
    assert!(curto.contains("idTransacao"), "{curto}");
    let negativo = erro(|n| n.items[0].v_icms_previsto = Some(Cents(-1)));
    assert!(negativo.contains("vICMSPrevisto"), "{negativo}");
}

/// O limite de ocorrências do leiaute: o último aceito e o primeiro recusado.
#[test]
fn limite_de_ocorrencias() {
    type Caso = (&'static str, usize, fn(&mut InvoiceBuildData, usize));
    let casos: [Caso; 4] = [
        ("DFeReferenciado", 99, |n, q| {
            n.items[0].dfe_referenciado = Some(referenciado(CHAVE));
            n.items[0].dfe_referenciados = vec![referenciado(CHAVE); q - 1];
        }),
        ("gRefNFe", 99, |n, q| {
            n.items[0].pag_antecipado = Some(PagAntecipadoData::new(vec![CHAVE.into(); q]));
        }),
        ("cIdentProd", 500, |n, q| {
            n.items[0].ident_prod = Some(IdentProdData::new("05", vec!["AB".into(); q]));
        }),
        ("gPgto", 99, |n, q| {
            n.pgto_vinc = vec![pagamento(); q];
            for (i, p) in n.pgto_vinc.iter_mut().enumerate() {
                p.id_transacao = format!("E{i}");
            }
        }),
    ];
    for (nome, maximo, definir) in casos {
        let mut nota = nota();
        definir(&mut nota, maximo);
        validar(&gerar(&nota));
        definir(&mut nota, maximo + 1);
        let erro = build_from_data(&nota).unwrap_err().to_string();
        assert!(
            erro.contains(&format!("{nome}: no máximo {maximo}")),
            "{erro}"
        );
    }
}

/// O ajuste de competência vem antes de `gTribSN` no leiaute.
#[test]
fn g_trib_sn_segue_o_leiaute() {
    let simples = GTribSnData::new(GTributoSnData::new("0.60", "6.00"));
    let ibs_cbs = IbsCbsData::new("811", "811001")
        .g_ajuste_compet(GAjusteCompetData::new("2027-01", "1.00", "1.00"));
    let mut nota = nota();
    nota.items[0].ibs_cbs = Some(ibs_cbs.clone().g_trib_sn(simples.clone()));
    validar(&gerar(&nota));

    let invalidos: [fn(&mut GTribSnData); 3] = [
        |g| g.g_cbs_sn.aliquota = "0,6".into(),
        |g| g.g_cbs_sn.valor = "6.0".into(),
        |g| g.g_ibs_sn = Some(GTributoSnData::new("0.10", "")),
    ];
    for invalidar in invalidos {
        let mut simples = simples.clone();
        invalidar(&mut simples);
        nota.items[0].ibs_cbs = Some(ibs_cbs.clone().g_trib_sn(simples));
        let erro = build_from_data(&nota).unwrap_err().to_string();
        assert!(erro.contains("gTribSN"), "{erro}");
    }
}

#[test]
fn inf_paa_entra_uma_vez_e_antes_da_assinatura() {
    let mut nota = nota();
    nota.emission_process = Some("4".into());
    let xml = gerar(&nota);
    let paa = InfPaaData::new("12345678000199", "QUJD", "QUJD", "AQAB");
    let com = add_inf_paa(&xml, &paa).unwrap();
    validar(&com);
    assert!(add_inf_paa(&com, &paa).is_err());
    assert!(add_inf_paa(&xml.replace("</NFe>", "<Signature/></NFe>"), &paa).is_err());
    assert!(add_inf_paa("<NFe></NFe>", &paa).is_err());

    type Caso = (&'static str, fn(&mut InfPaaData));
    let invalidos: [Caso; 5] = [
        ("CNPJPAA", |p| p.cnpj_paa = "123".into()),
        ("SignatureValue", |p| p.signature_value = String::new()),
        ("SignatureValue", |p| {
            p.signature_value = "não é base64".into()
        }),
        ("Modulus", |p| p.modulus = String::new()),
        ("Exponent", |p| p.exponent = "=".into()),
    ];
    for (campo, invalidar) in invalidos {
        let mut paa = paa.clone();
        invalidar(&mut paa);
        let erro = add_inf_paa(&xml, &paa).unwrap_err().to_string();
        assert!(erro.contains(campo), "{erro}");
    }
}

/// Os mesmos campos pela interface encadeada.
#[test]
fn builder_leva_os_campos_ate_o_xml() {
    let base = nota();
    let paa = InfPaaData::new("12345678000199", "QUJD", "QUJD", "AQAB");
    let montar = || {
        super::InvoiceBuilder::new(base.issuer.clone(), base.environment, base.model)
            .schema_version(SchemaVersion::PL010)
            .items(base.items.clone())
            .payments(base.payments.clone())
            .recipient(base.recipient.clone().unwrap())
    };
    let nota = montar()
        .purpose_code(6)
        .tp_nf_debito("06")
        .c_ind_op("010101")
        .pgto_vinc(vec![pagamento()])
        .build()
        .and_then(|n| n.inf_paa(&paa))
        .unwrap();
    validar(nota.xml());
    for tag in ["tpNFDebito", "cIndOp", "gPgtoVinc", "infPAA"] {
        assert!(nota.xml().contains(&format!("<{tag}>")), "{tag}");
    }
    let assinada = nota.sign_with(|xml| Ok(xml.to_string())).unwrap();
    assert!(assinada.signed_xml().contains("<infPAA>"));
    let credito = montar()
        .purpose_code(5)
        .tp_nf_credito("01")
        .build()
        .unwrap();
    assert!(credito.xml().contains("<tpNFCredito>01</tpNFCredito>"));
}

/// Nota de MEI, no Amazonas, com um item no CSOSN informado.
fn nota_de_mei(modelo: InvoiceModel, csosn: &str, cfop: &str) -> InvoiceBuildData {
    let mut nota = nota();
    nota.issuer.tax_regime = TaxRegime::Mei;
    nota.model = modelo;
    nota.items[0].icms_cst = csosn.into();
    nota.items[0].cfop = cfop.into();
    nota
}

/// O MEI sai com `CRT` 4 e CSOSN, sem os grupos do IBS e da CBS, e passa no XSD.
#[test]
fn mei_sai_com_crt_4_e_csosn() {
    use InvoiceModel::{Nfce, Nfe};
    for (modelo, csosn, cfop, grupo) in [
        (Nfe, "102", "5102", "ICMSSN102"),
        (Nfe, "", "5102", "ICMSSN102"),
        (Nfe, "300", "5102", "ICMSSN102"),
        (Nfe, "400", "5102", "ICMSSN102"),
        (Nfe, "900", "5202", "ICMSSN900"),
        (Nfce, "102", "5102", "ICMSSN102"),
        (Nfce, "300", "5102", "ICMSSN102"),
    ] {
        let mut nota = nota_de_mei(modelo, csosn, cfop);
        // Na operação interna, o MEI pode deixar o NCM zerado (I05-10).
        nota.items[0].ncm = "00000000".into();
        nota.items[0].icms_mod_bc = Some(3);
        let xml = gerar(&nota);
        validar(&xml);
        assert!(xml.contains("<CRT>4</CRT></emit>"), "{xml}");
        assert!(xml.contains(&format!("<{grupo}><orig>0</orig>")), "{xml}");
        for vedado in ["IBSCBS", "vItem", "vNFTot", "tpRegimeIBSCBS", "cAtivSN"] {
            assert!(!xml.contains(vedado), "{vedado}\n{xml}");
        }
    }
}

/// CST não vale para o MEI, e o grupo `IBSCBS` só entra nas notas que espelham outra.
#[test]
fn mei_recusa_cst_e_ibs_cbs() {
    let mei = || nota_de_mei(InvoiceModel::Nfe, "102", "5102");
    let erro = |nota: &InvoiceBuildData| build_from_data(nota).unwrap_err().to_string();

    let com_cst = nota_de_mei(InvoiceModel::Nfe, "41", "5102");
    assert!(erro(&com_cst).contains("41"), "{}", erro(&com_cst));

    let mut com_grupo = mei();
    com_grupo.items.push(item(2));
    com_grupo.items[1].icms_cst = "102".into();
    com_grupo.items[1].ibs_cbs = Some(IbsCbsData::new("410", "410999"));
    let texto = erro(&com_grupo);
    assert!(texto.contains("Item 2: o MEI (CRT 4) não informa o grupo IBSCBS"));

    let mut com_total = mei();
    com_total.ibs_cbs_tot = Some(IbsCbsTotData::new("0.00"));
    let texto = erro(&com_total);
    assert!(texto.contains("o MEI (CRT 4) não informa o grupo IBSCBSTot"));

    // Os outros regimes continuam aceitando o grupo.
    for regime in [TaxRegime::SimplesNacional, TaxRegime::SimplesExcess] {
        com_grupo.issuer.tax_regime = regime;
        validar(&gerar(&com_grupo));
    }

    // O leiaute anterior não tem o grupo e ignora o campo, como nos outros regimes.
    com_grupo.issuer.tax_regime = TaxRegime::Mei;
    com_grupo.schema_version = SchemaVersion::PL009;
    assert!(!gerar(&com_grupo).contains("IBSCBS"));
    com_grupo.schema_version = SchemaVersion::PL010;

    type Espelho = fn(&mut InvoiceBuildData);
    let espelhos: [Espelho; 4] = [
        |n| n.purpose_code = Some(4),
        |n| (n.purpose_code, n.tp_nf_credito) = (Some(5), Some("03".into())),
        |n| (n.purpose_code, n.tp_nf_credito) = (Some(5), Some("06".into())),
        |n| (n.purpose_code, n.tp_nf_debito) = (Some(6), Some("09".into())),
    ];
    for espelhar in espelhos {
        let mut nota = com_grupo.clone();
        espelhar(&mut nota);
        let xml = gerar(&nota);
        validar(&xml);
        assert!(xml.contains("<IBSCBS>"), "{xml}");
    }
    let mut outro_credito = com_grupo;
    (outro_credito.purpose_code, outro_credito.tp_nf_credito) = (Some(5), Some("01".into()));
    assert!(erro(&outro_credito).contains("não informa o grupo IBSCBS"));
}

/// Os nomes do regime no JSON e o `CRT` de cada um.
#[test]
fn nomes_do_regime_no_json() {
    for (nome, crt) in [
        ("simplesNacional", 1),
        ("simplesExcess", 2),
        ("normal", 3),
        ("mei", 4),
    ] {
        let regime: TaxRegime = serde_json::from_value(nome.into()).unwrap();
        assert_eq!(regime as u8, crt);
        assert_eq!(serde_json::to_value(regime).unwrap(), nome);
    }
    assert!(serde_json::from_value::<TaxRegime>("MEI".into()).is_err());
}
