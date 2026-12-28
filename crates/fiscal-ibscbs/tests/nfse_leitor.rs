//! Leitura do XML da NFS-e nacional 1.02 para a conferência.

use fiscal_core::newtypes::{Cents, Rate4};
use fiscal_ibscbs::nfse::{
    EnteGov, IbsCbs, Operacao, PorTributo, conferir_dps, conferir_nfse, ler_nfse, prever,
};
use fiscal_ibscbs::{Aliquotas, Erro};

/// Serviço de R$ 1.000,00 em 01/03/2027, com desconto de R$ 50,00 e ISSQN de 5%.
/// Os valores do IBS e da CBS foram calculados à mão: base de R$ 902,50.
const NOTA: &str = include_str!("dados/nfse_102.xml");

fn trocar(pares: &[(&str, &str)]) -> String {
    let mut xml = NOTA.to_string();
    for (de, para) in pares {
        assert_eq!(xml.matches(de).count(), 1, "{de}");
        xml = xml.replace(de, para);
    }
    xml
}

fn ler(xml: &str) -> (Operacao, Option<IbsCbs>) {
    let nota = ler_nfse(xml).unwrap().unwrap();
    (nota.operacao, nota.ibs_cbs)
}

fn no_xsd(xml: &str) {
    if let Err(erros) = fiscal_xsd::schemas::nfse().validate(xml) {
        panic!("{}", erros.join("\n"));
    }
}

#[test]
fn nota_lida_passa_na_conferencia() {
    no_xsd(NOTA);
    let (op, ibs_cbs) = ler(NOTA);
    assert_eq!(op.competencia.to_string(), "2027-03-01");
    assert!(!op.simples_nacional);
    assert_eq!(op.c_trib_nac, "010101");
    assert_eq!(op.v_serv, Cents(100_000));
    assert_eq!(op.v_desc_incond, Cents(5_000));
    assert_eq!(op.v_issqn, Cents(4_750));
    assert_eq!((op.v_pis, op.v_cofins), (Cents(618), Cents(2_850)));
    assert_eq!(op.v_liq, Cents(95_000));
    assert_eq!(
        (op.cst.as_str(), op.c_class_trib.as_str()),
        ("000", "000001")
    );
    assert_eq!(op.ente_gov, None);
    assert!(op.g_ibs_cbs.is_some());

    // O que foi lido é igual à prévia, campo a campo.
    let previa = prever(&op, Aliquotas::vigentes(op.competencia).unwrap()).unwrap();
    assert_eq!(ibs_cbs, previa);
    assert_eq!(conferir_dps(&op), []);
    assert_eq!(conferir_nfse(&op, ibs_cbs.as_ref()), Ok(vec![]));
    // Texto e bytes, com prefixo no namespace ou sem ele.
    assert_eq!(ler_nfse(NOTA.as_bytes()), ler_nfse(NOTA));
    let com_prefixo = NOTA
        .replace("xmlns=\"http://www.sped", "xmlns:n=\"http://www.sped")
        .replace("</", "</n:")
        .replace('<', "<n:")
        .replace("<n:/n:", "</n:")
        .replace("<n:?", "<?");
    assert_eq!(ler_nfse(com_prefixo), ler_nfse(NOTA));
}

#[test]
fn diferenca_na_nota_e_apontada() {
    let (op, ibs_cbs) = ler(&trocar(&[("<vCBS>93.86</vCBS>", "<vCBS>93.88</vCBS>")]));
    let divergencias = conferir_nfse(&op, ibs_cbs.as_ref()).unwrap();
    let regras: Vec<_> = divergencias.iter().map(|d| d.regra).collect();
    assert_eq!(regras, ["E1582", "E1555"]);
}

#[test]
fn todos_os_grupos() {
    let parcela = |g: &str, p: [&str; 3], v: [&str; 3], valor: i64| {
        let mut xml = format!("<{g}>");
        for i in 0..3 {
            let (p, v) = (p[i], v[i]);
            let n = valor + i as i64;
            xml += &format!("<{p}>0.0{n}</{p}><{v}>{n}.00</{v}>");
        }
        xml + &format!("</{g}>")
    };
    let regular = parcela(
        "gTribRegular",
        ["pAliqEfeRegIBSUF", "pAliqEfeRegIBSMun", "pAliqEfeRegCBS"],
        ["vTribRegIBSUF", "vTribRegIBSMun", "vTribRegCBS"],
        1,
    );
    let compra = parcela(
        "gTribCompraGov",
        ["pIBSUF", "pIBSMun", "pCBS"],
        ["vIBSUF", "vIBSMun", "vCBS"],
        4,
    );
    let xml = trocar(&[
        (
            "<IBSCBS><valores><vBC>902.50</vBC>",
            concat!(
                "<IBSCBS><pRedutor>39.70</pRedutor><valores><vBC>902.50</vBC>",
                "<vCalcAjusteBCIBSCBS>10.00</vCalcAjusteBCIBSCBS>"
            ),
        ),
        (
            "<pIBSUF>0.05</pIBSUF>",
            "<pIBSUF>0.05</pIBSUF><pRedAliqUF>60.00</pRedAliqUF>",
        ),
        (
            "<pIBSMun>0.05</pIBSMun>",
            "<pIBSMun>0.05</pIBSMun><pRedAliqMun>100</pRedAliqMun>",
        ),
        (
            "<pCBS>10.40</pCBS>",
            "<pCBS>10.40</pCBS><pRedAliqCBS>30.00</pRedAliqCBS>",
        ),
        (
            "<gIBSUFTot>",
            concat!(
                "<gIBSCredPres><pCredPresIBS>1.30</pCredPresIBS><vCredPresIBS>11.73</vCredPresIBS>",
                "</gIBSCredPres><gIBSUFTot><vDifUF>0.01</vDifUF>"
            ),
        ),
        ("<gIBSMunTot>", "<gIBSMunTot><vDifMun>0.02</vDifMun>"),
        (
            "<gCBS>",
            concat!(
                "<gCBS><gCBSCredPres><pCredPresCBS>7</pCredPresCBS><vCredPresCBS>63.18</vCredPresCBS>",
                "</gCBSCredPres><vDifCBS>0.03</vDifCBS>"
            ),
        ),
        ("</gCBS>", &format!("</gCBS>{regular}{compra}")),
        ("<opSimpNac>1<", "<opSimpNac>3<"),
        (
            "<trib><tribMun>",
            concat!(
                "<vAjusteBC><pAjusteBCISSQN>0</pAjusteBCISSQN>",
                "<vAjusteBCIBSCBSComExt>-2.50</vAjusteBCIBSCBSComExt></vAjusteBC><trib><tribMun>"
            ),
        ),
        (
            "<cIndOp>100301</cIndOp>",
            "<cIndOp>100301</cIndOp><tpOper>1</tpOper><tpEnteGov>4</tpEnteGov>",
        ),
        (
            "<gIBSCBS/>",
            concat!(
                "<gIBSCBS><cCredPres>02</cCredPres><gTribRegular><CSTReg>200</CSTReg>",
                "<cClassTribReg>200028</cClassTribReg></gTribRegular><gDif><pDifUF>10.00</pDifUF>",
                "<pDifMun>20.00</pDifMun><pDifCBS>100</pDifCBS></gDif></gIBSCBS>"
            ),
        ),
    ]);
    no_xsd(&xml);
    let (op, g) = ler(&xml);
    assert!(op.simples_nacional);
    assert_eq!(op.ente_gov, Some(EnteGov::Municipio));
    assert_eq!(op.v_calc_ajuste, Cents(1_000));
    assert_eq!(op.v_ajuste_com_ext, Cents(-250));
    let dps = op.g_ibs_cbs.unwrap();
    assert_eq!(dps.c_cred_pres.as_deref(), Some("02"));
    assert_eq!(dps.regular.unwrap().c_class_trib, "200028");
    let dif = PorTributo {
        ibs_uf: Rate4(100_000),
        ibs_mun: Rate4(200_000),
        cbs: Rate4(1_000_000),
    };
    assert_eq!(dps.diferimento, Some(dif));

    let g = g.unwrap();
    assert_eq!(g.p_redutor, Some(Rate4(397_000)));
    let a = g.valores.unwrap().aliquotas;
    let reducoes = [a.ibs_uf, a.ibs_mun, a.cbs].map(|a| a.reducao.unwrap().0);
    assert_eq!(reducoes, [600_000, 1_000_000, 300_000]);
    let ibs = g.g_ibs.unwrap();
    assert_eq!(
        (ibs.uf.v_dif, ibs.mun.v_dif),
        (Some(Cents(1)), Some(Cents(2)))
    );
    assert_eq!(g.g_cbs.unwrap().v_dif, Some(Cents(3)));
    assert_eq!(g.cred_pres_ibs.unwrap().aliquota, Rate4(13_000));
    assert_eq!(g.cred_pres_cbs.unwrap().valor, Cents(6_318));
    let valores = |p: PorTributo<fiscal_ibscbs::nfse::Parcela>| {
        [p.ibs_uf, p.ibs_mun, p.cbs].map(|p| (p.aliquota.0, p.valor.0))
    };
    assert_eq!(
        valores(g.g_trib_regular.unwrap()),
        [(100, 100), (200, 200), (300, 300)]
    );
    assert_eq!(
        valores(g.g_trib_compra_gov.unwrap()),
        [(400, 400), (500, 500), (600, 600)]
    );
}

/// Na locação de imóveis, o ajuste da base vem de outro campo.
#[test]
fn locacao_de_imoveis_usa_o_ajuste_dela() {
    let xml = trocar(&[
        ("<cTribNac>010101<", "<cTribNac>990301<"),
        (
            "<vBC>902.50</vBC><uf>",
            "<vBC>902.50</vBC><vCalcAjusteBCLocImoveis>7.00</vCalcAjusteBCLocImoveis><uf>",
        ),
    ]);
    assert_eq!(ler(&xml).0.v_calc_ajuste, Cents(700));
}

#[test]
fn nota_sem_ibs_e_cbs() {
    let cortar = |xml: &str, de: &str, ate: &str| {
        let inicio = xml.find(de).unwrap();
        let fim = inicio + xml[inicio..].find(ate).unwrap() + ate.len();
        format!("{}{}", &xml[..inicio], &xml[fim..])
    };
    // O primeiro IBSCBS é o da nota, o segundo é o da DPS.
    let so_dps = cortar(NOTA, "<IBSCBS>", "</IBSCBS>");
    let (op, ibs_cbs) = ler(&so_dps);
    assert_eq!(ibs_cbs, None);
    let divergencias = conferir_nfse(&op, None).unwrap();
    assert_eq!(divergencias[0].regra, "E1515");

    let sem_os_dois = cortar(&so_dps, "<IBSCBS>", "</IBSCBS>");
    assert_eq!(ler_nfse(&sem_os_dois), Ok(None));

    let da_nota = NOTA.rfind("<IBSCBS>").unwrap();
    let so_nota = format!(
        "{}{}",
        &NOTA[..da_nota],
        cortar(&NOTA[da_nota..], "<IBSCBS>", "</IBSCBS>")
    );
    assert_eq!(
        ler_nfse(&so_nota),
        Err(Erro::CampoAusente("DPS/infDPS/IBSCBS"))
    );
}

#[test]
fn campo_invalido_ausente_ou_repetido_e_erro() {
    let v_cbs = "IBSCBS/totCIBS/gCBS/vCBS";
    for texto in [
        "", "1,00", "-1.00", " 1.00", "1.001", "1e3", "NaN", "1&amp;", "<b>1</b>",
    ] {
        let xml = trocar(&[("<vCBS>93.86</vCBS>", &format!("<vCBS>{texto}</vCBS>"))]);
        let erro = ler_nfse(&xml).unwrap_err();
        assert!(
            matches!(erro, Erro::NumeroInvalido { campo, .. } if campo == v_cbs),
            "{texto}: {erro}"
        );
    }
    let sem = trocar(&[("<vCBS>93.86</vCBS>", "")]);
    assert_eq!(ler_nfse(&sem), Err(Erro::CampoAusente(v_cbs)));
    let outro_namespace = trocar(&[(
        "<vCBS>93.86</vCBS>",
        "<x:vCBS xmlns:x=\"urn:x\">93.86</x:vCBS>",
    )]);
    assert_eq!(ler_nfse(&outro_namespace), Err(Erro::CampoAusente(v_cbs)));

    for (de, para) in [
        ("<vCBS>93.86</vCBS>", "<vCBS>93.86</vCBS><vCBS>1.00</vCBS>"),
        ("<dCompet>2027-03-01<", "<dCompet>01/03/2027<"),
        ("<opSimpNac>1<", "<opSimpNac>9<"),
        (
            "<cIndOp>100301</cIndOp>",
            "<cIndOp>100301</cIndOp><tpEnteGov>7</tpEnteGov>",
        ),
    ] {
        let erro = ler_nfse(trocar(&[(de, para)])).unwrap_err();
        assert!(matches!(erro, Erro::XmlInvalido(_)), "{para}: {erro}");
    }
}

#[test]
fn o_que_nao_e_nfse_nacional_1_02_e_recusado() {
    let inf = NOTA.find("<infNFSe").unwrap();
    let fim = NOTA.find("</infNFSe>").unwrap() + "</infNFSe>".len();
    let duas = format!("{}{}{}", &NOTA[..fim], &NOTA[inf..fim], &NOTA[fim..]);
    let fundo = format!("{}{}", &NOTA[..inf], "<a>".repeat(100));
    let com_dtd = NOTA.replacen("<NFSe", "<!DOCTYPE NFSe [<!ENTITY a \"1\">]><NFSe", 1);
    let casos = [
        String::new(),
        "texto".into(),
        "{\"json\": true}".into(),
        "<NFSe versao=\"1.02\"/>".into(),
        NOTA[..fim].into(),
        NOTA.replace("</vLiq>", "</vLiqX>"),
        NOTA.replacen("versao=\"1.02\"", "versao=\"1.01\"", 1),
        NOTA.replacen(" versao=\"1.02\"", "", 1),
        NOTA.replace("http://www.sped.fazenda.gov.br/nfse", "urn:outro"),
        format!("{NOTA}{}", &NOTA[NOTA.find("<NFSe").unwrap()..]),
        duas,
        fundo,
        com_dtd,
    ];
    for xml in casos {
        let erro = ler_nfse(&xml).unwrap_err();
        let inicio: String = xml.chars().take(80).collect();
        assert!(matches!(erro, Erro::XmlInvalido(_)), "{inicio}: {erro}");
    }
    assert!(ler_nfse([0xff, 0xfe, 0x3c, 0x00]).is_err());
}
