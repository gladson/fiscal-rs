mod comum;

use comum::*;
use fiscal_core::newtypes::{Cents, Rate};
use fiscal_nfse_via::nota::*;
use fiscal_nfse_via::{ViaError, build_nfse_via_xml};
use fiscal_xsd::schemas::{NFSE_VIA_ARQUIVOS, nfse_via};
use sha2::{Digest, Sha256};

type Alteracao = fn(&mut NfseVia);

fn validar(nota: &NfseVia) -> String {
    let xml = xml(nota);
    if let Err(erros) = nfse_via().validate(&com_assinatura_ficticia(&xml)) {
        panic!("o XSD recusou a nota: {erros:#?}\n{xml}");
    }
    xml
}

/// Altera a nota, gera de novo a chave e devolve o campo recusado.
fn campo_recusado(alterar: impl FnOnce(&mut NfseVia)) -> &'static str {
    let mut n = nota();
    alterar(&mut n);
    let gerado = n
        .componentes_chave(1, 1)
        .and_then(|c| c.gerar())
        .and_then(|chave| build_nfse_via_xml(&n, &chave));
    match gerado {
        Err(ViaError::EntradaInvalida { campo, .. }) => campo,
        outro => panic!("esperada recusa, veio {outro:?}"),
    }
}

#[test]
fn pacote_xsd_e_o_oficial() {
    let esperados = [
        "b0a01528459ba1a5f5942211b82d282434d575f4a995dab85d9cf7d458ea3352",
        "b6be586b131355400884382bfd93f851ca51273d301702faf27247bbbdbf85dd",
        "2bad3416fce0cbee6d21ca17e29fdde4eeec356ba55009888b6b21f561c32c81",
        "76e99b2ffe23346f7574b4c0d0afe91c54c5eba7969338c403ac62a9d2c7c98b",
        "b069b163388b1fe3e4831e5cf1dcf749155f7e30b540449862ecbb5def8f7295",
        "97b34067cb3cd2311671e90309ecd3d587d30089222b1bb5feb0dcf8a1190fa4",
        "42bf04d4b8b6876ef519df73a5ec7d832d323274912f8e3c5ad376297c6c193f",
        "d87432c5f6ebb2bd61a1de357797401c203f14daefde834b73946f25f926a216",
    ];
    assert_eq!(NFSE_VIA_ARQUIVOS.len(), esperados.len());
    for ((arquivo, bytes), esperado) in NFSE_VIA_ARQUIVOS.iter().zip(esperados) {
        assert_eq!(
            format!("{:x}", Sha256::digest(bytes)),
            esperado,
            "{arquivo}"
        );
    }
}

#[test]
fn nota_completa_passa_no_xsd() {
    let mut n = nota();
    n.valores.v_desc_incond = Some(Cents(100));
    n.valores.v_desc_cond = Some(Cents(0));
    n.valores.piscofins = Some(PisCofins {
        cst: CstPisCofins::AliquotaBasica,
        v_bc_pis_cofins: Some(Cents(2900)),
        p_aliq_pis: Some(Rate(65)),
        p_aliq_cofins: Some(Rate(300)),
        v_pis: Some(Cents(19)),
        v_cofins: Some(Cents(87)),
    });
    n.serv.expl_via.x_inf_comp = Some("linha 1 & <2>\r\nlinha \"3\" – fim".into());
    let xml = validar(&n);

    assert!(xml.starts_with(
        r#"<?xml version="1.0" encoding="UTF-8"?><NFSeVia xmlns="http://www.sped.fazenda.gov.br/nfsevia" versao="1.01"><infNFSeVia id="VIA0000100111222333000181"#
    ));
    for trecho in [
        "<nNFSeVia>0000000000001</nNFSeVia>",
        "<kmPracaEmi>10.500000</kmPracaEmi>",
        "<vDescCondIncond><vDescIncond>1.00</vDescIncond><vDescCond>0.00</vDescCond></vDescCondIncond>",
        "<tribFed><piscofins><CST>01</CST><vBCPisCofins>29.00</vBCPisCofins><pAliqPis>0.65</pAliqPis>",
        "<xInfComp>linha 1 &amp; &lt;2&gt;&#xD;\nlinha \"3\" – fim</xInfComp>",
        "<gCBS><pAliq>0.90</pAliq><vCBS>0.27</vCBS></gCBS>",
    ] {
        assert!(xml.contains(trecho), "faltou {trecho}\n{xml}");
    }
}

#[test]
fn grupos_opcionais_ausentes_passam_no_xsd() {
    let mut n = nota();
    n.valores.ibscbs = None;
    n.fornec.x_nome = None;
    let xml = validar(&n);
    for ausente in [
        "ibscbs",
        "tribFed",
        "vDescCondIncond",
        "subst",
        "xNome",
        "xInfComp",
    ] {
        assert!(!xml.contains(ausente), "não deveria ter {ausente}");
    }
}

#[test]
fn nota_de_substituicao_passa_no_xsd() {
    let mut n = nota();
    n.subst = Some(Substituicao {
        ch_substda: chave(&n),
        c_motivo: MotivoSubstituicao::Outros,
        x_motivo: Some("Correção pedida pelo usuário".into()),
    });
    n.c_stat = Situacao::Substituicao;
    n.serv.n_nfse_via = 2;
    assert!(validar(&n).contains("<cMotivo>99</cMotivo><xMotivo>Correção"));
}

#[test]
fn limites_do_leiaute_passam_no_xsd() {
    let mut n = nota();
    n.valores.v_serv = Cents(99_999_999_999_999_999);
    n.valores.issqn.p_aliq = Rate(9999);
    n.valores.mod_pagamento = ModalidadePagamento::SemCobranca;
    n.serv.km_praca_emi = Quilometro(9_999_999_999_999);
    n.serv.n_nfse_via = 9_999_999_999_999;
    n.serv.expl_via.sentido = 359;
    n.serv.expl_via.placa = "A".into();
    n.fornec.cnpj = "12ABC34501DE35".parse().unwrap();
    let xml = validar(&n);
    assert!(xml.contains("<vServ>999999999999999.99</vServ>"));
    assert!(xml.contains("<kmPracaEmi>9999999.999999</kmPracaEmi>"));

    for fuso in ["+00:00", "-11:00", "+12:00"] {
        n.dh_emi = format!("2026-12-27T10:05:00{fuso}").parse().unwrap();
        validar(&n);
    }
    n.serv.km_praca_emi = Quilometro(0);
    n.serv.expl_via.sentido = 0;
    validar(&n);
}

#[test]
fn formatos_invalidos_sao_recusados_com_o_nome_do_campo() {
    let casos: &[(&str, Alteracao)] = &[
        ("verAplic", |n| n.ver_aplic = String::new()),
        ("verAplic", |n| n.ver_aplic = "x".repeat(21)),
        ("dhEmi", |n| {
            n.dh_emi = "2026-12-27T10:00:00-03:30".parse().unwrap()
        }),
        ("dhCompet", |n| {
            n.dh_compet = "2026-12-27T10:00:00-12:00".parse().unwrap()
        }),
        ("dhCompet", |n| {
            n.dh_compet = "1999-12-27T10:00:00-03:00".parse().unwrap()
        }),
        ("xNome", |n| n.fornec.x_nome = Some(" ESPAÇO".into())),
        ("xNome", |n| n.fornec.x_nome = Some("EMPRESA €".into())),
        ("xNome", |n| n.fornec.x_nome = Some("DUAS\nLINHAS".into())),
        ("cMun", |n| n.fornec.c_mun = "310620".into()),
        ("cPracaEmi", |n| n.serv.c_praca_emi = "000000A".into()),
        ("kmPracaEmi", |n| {
            n.serv.km_praca_emi = Quilometro(10_000_000_000_000)
        }),
        ("kmPracaEmi", |n| n.serv.km_praca_emi = Quilometro(u64::MAX)),
        ("sentido", |n| n.serv.expl_via.sentido = 360),
        ("placa", |n| n.serv.expl_via.placa = "ABCDEFGHIJK".into()),
        ("codAcessoPed", |n| {
            n.serv.expl_via.cod_acesso_ped = "acesso00000000001".into()
        }),
        ("codContrato", |n| n.serv.expl_via.cod_contrato = "1".into()),
        ("xInfComp", |n| {
            n.serv.expl_via.x_inf_comp = Some("x".repeat(2001))
        }),
        ("xInfComp", |n| {
            n.serv.expl_via.x_inf_comp = Some("\u{1}".into())
        }),
        ("vServ", |n| n.valores.v_serv = Cents(-1)),
        ("vServ", |n| {
            n.valores.v_serv = Cents(100_000_000_000_000_000)
        }),
        ("pAliq", |n| n.valores.issqn.p_aliq = Rate(10_000)),
        ("xMotivo", |n| {
            n.subst = Some(Substituicao {
                ch_substda: chave(n),
                c_motivo: MotivoSubstituicao::Outros,
                x_motivo: Some("curto".into()),
            });
        }),
    ];
    for (campo, alterar) in casos {
        assert_eq!(campo_recusado(alterar), *campo);
    }
}

#[test]
fn chave_de_outra_nota_e_recusada() {
    let original = nota();
    let chave = chave(&original);
    let alteracoes: &[Alteracao] = &[
        |n| n.serv.c_loc_oper = "0000200".into(),
        |n| n.fornec.cnpj = "12ABC34501DE35".parse().unwrap(),
        |n| n.serv.n_nfse_via = 2,
        |n| n.serv.serie = "002".into(),
        |n| n.dh_emi = "2027-01-01T00:00:00-03:00".parse().unwrap(),
    ];
    for alterar in alteracoes {
        let mut n = original.clone();
        alterar(&mut n);
        let erro = build_nfse_via_xml(&n, &chave).unwrap_err().to_string();
        assert!(erro.contains("não corresponde"), "{erro}");
    }
}

/// O XSD também precisa recusar: garante que os testes acima validam de fato.
#[test]
fn xsd_oficial_recusa_documentos_fora_do_leiaute() {
    let valido = com_assinatura_ficticia(&xml(&nota()));
    assert_eq!(nfse_via().validate(&valido), Ok(()));
    for (de, para) in [
        ("<modPagamento>1<", "<modPagamento>7<"),
        (" id=\"VIA", " Id=\"VIA"),
        ("<pAliq>1.75<", "<pAliq>1.7512<"),
        ("versao=\"1.01\"", "versao=\"1.00\""),
        // O xmldsig do pacote só aceita SHA-1.
        (
            "2000/09/xmldsig#rsa-sha1",
            "2001/04/xmldsig-more#rsa-sha256",
        ),
    ] {
        let alterado = valido.replacen(de, para, 1);
        assert_ne!(alterado, valido);
        assert!(nfse_via().validate(&alterado).is_err(), "aceitou {para}");
    }
    assert!(
        nfse_via().validate(&xml(&nota())).is_err(),
        "aceitou sem assinatura"
    );
}

#[test]
fn json_usa_os_codigos_do_leiaute() {
    let n = nota();
    let json = serde_json::to_value(&n).unwrap();
    assert_eq!(json["c_stat"], "100");
    assert_eq!(json["serv"]["expl_via"]["categ_veic"], "01");
    assert_eq!(json["valores"]["v_serv"], 3000);
    assert_eq!(serde_json::from_value::<NfseVia>(json.clone()).unwrap(), n);

    let mut invalido = json;
    invalido["valores"]["mod_pagamento"] = "7".into();
    assert!(serde_json::from_value::<NfseVia>(invalido).is_err());
}
