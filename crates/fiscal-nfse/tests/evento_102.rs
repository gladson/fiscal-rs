mod comum;

use comum::*;
use fiscal_crypto::certificate::{SignatureAlgorithm, sign_nfse_evento_xml_with_algorithm};
use fiscal_nfse::evento_102::{DetalheEvento, Papel, build_evento_xml};
use fiscal_nfse::nfse_102::{
    Documento, Substituicao, build_dps_substituta_xml, build_dps_xml, id_dps,
};
use fiscal_xsd::schemas;

const MOTIVO: &str = "Descrição do motivo & detalhes";

/// Todos os eventos que o contribuinte assina, com o código esperado.
fn todos() -> Vec<(DetalheEvento, &'static str)> {
    let mut todos = vec![
        (cancelamento(), "101101"),
        (
            DetalheEvento::SolicitacaoAnaliseFiscal {
                c_motivo: "1".into(),
                x_motivo: MOTIVO.into(),
            },
            "101103",
        ),
    ];
    for (papel, confirmacao, rejeicao) in [
        (Papel::Prestador, "202201", "202205"),
        (Papel::Tomador, "203202", "203206"),
        (Papel::Intermediario, "204203", "204207"),
    ] {
        todos.push((DetalheEvento::Confirmacao { papel }, confirmacao));
        for (c_motivo, x_motivo) in [("1", None), ("9", Some(MOTIVO.into()))] {
            let c_motivo = c_motivo.into();
            todos.push((
                DetalheEvento::Rejeicao {
                    papel,
                    c_motivo,
                    x_motivo,
                },
                rejeicao,
            ));
        }
    }
    todos
}

#[test]
fn eventos_assinados_passam_no_xsd_oficial() {
    for (detalhe, codigo) in todos() {
        assert_eq!(detalhe.codigo(), codigo);
        let xml = evento_assinado(&pedido(detalhe));
        assert_eq!(schemas::evento().validate(&xml), Ok(()), "{codigo}");
        assert!(xml.contains(&format!("Id=\"PRE{CHAVE}{codigo}\"")));
        assert!(xml.contains(&format!("<e{codigo}><xDesc>")));
    }
}

#[test]
fn autor_cpf_e_chave_com_letras_passam_no_xsd() {
    let mut com_cpf = pedido(cancelamento());
    com_cpf.autor = Documento::Cpf("12345678909".into());
    com_cpf.ch_nfse = CHAVE_COM_LETRAS.into();
    let xml = evento_assinado(&com_cpf);
    assert!(xml.contains("<CPFAutor>12345678909</CPFAutor>"));
    assert_eq!(schemas::evento().validate(&xml), Ok(()));
}

#[test]
fn evento_pode_ser_assinado_com_sha256() {
    let c = assinante();
    let xml = sign_nfse_evento_xml_with_algorithm(
        &build_evento_xml(&pedido(cancelamento())).unwrap(),
        &c.private_key,
        &c.certificate,
        SignatureAlgorithm::Sha256,
    )
    .unwrap();
    assert!(xml.contains("rsa-sha256"));
    assert_eq!(schemas::evento().validate(&xml), Ok(()));
}

#[test]
fn evento_fora_do_leiaute_e_recusado() {
    let com = |mudar: fn(&mut fiscal_nfse::evento_102::PedidoEvento)| {
        let mut p = pedido(cancelamento());
        mudar(&mut p);
        build_evento_xml(&p).unwrap_err().field
    };
    assert_eq!(com(|p| p.tp_amb = "3".into()), "tp_amb");
    assert_eq!(com(|p| p.ver_aplic = String::new()), "ver_aplic");
    assert_eq!(com(|p| p.ver_aplic = "x".repeat(21)), "ver_aplic");
    assert_eq!(com(|p| p.ch_nfse.truncate(49)), "ch_nfse");
    assert_eq!(
        com(|p| p.ch_nfse.replace_range(0..1, "A")),
        "ch_nfse",
        "o município só tem dígitos"
    );
    assert_eq!(com(|p| p.autor = Documento::Cnpj("1".into())), "autor");
    assert_eq!(com(|p| p.autor = Documento::Nif("1".into())), "autor");
}

#[test]
fn motivo_e_conferido() {
    let cancelar = |c: &str, x: &str| DetalheEvento::Cancelamento {
        c_motivo: c.into(),
        x_motivo: x.into(),
    };
    let rejeitar = |c: &str, x: Option<&str>| DetalheEvento::Rejeicao {
        papel: Papel::Tomador,
        c_motivo: c.into(),
        x_motivo: x.map(Into::into),
    };
    for (detalhe, campo) in [
        (cancelar("3", MOTIVO), "c_motivo"),
        (cancelar("1", "curto demais"), "x_motivo"),
        (cancelar("1", &"x".repeat(256)), "x_motivo"),
        (cancelar("1", " começa com espaço"), "x_motivo"),
        (cancelar("1", "emoji fora do padrão 🚫"), "x_motivo"),
        (rejeitar("6", None), "c_motivo"),
        // Erro E1949 do Anexo II.
        (rejeitar("9", None), "x_motivo"),
    ] {
        assert_eq!(build_evento_xml(&pedido(detalhe)).unwrap_err().field, campo);
    }
    // O tamanho é em caracteres, não em bytes.
    let xml = build_evento_xml(&pedido(cancelar("1", &"ã".repeat(255)))).unwrap();
    assert!(xml.contains(&"ã".repeat(255)));
}

#[test]
fn dps_substituta_passa_no_xsd_oficial() {
    let dados = dps();
    let mut subst = Substituicao {
        ch_substda: CHAVE.into(),
        c_motivo: "01".into(),
        x_motivo: None,
    };
    let xml = build_dps_substituta_xml(&dados, &subst).unwrap();
    assert!(xml.contains(&format!(
        "</cLocEmi><subst><chSubstda>{CHAVE}</chSubstda><cMotivo>01</cMotivo></subst><prest>"
    )));
    assert_eq!(schemas::dps_102().validate(&xml), Ok(()));

    subst.c_motivo = "99".into();
    let sem_descricao = build_dps_substituta_xml(&dados, &subst).unwrap_err();
    assert_eq!(sem_descricao.field, "x_motivo");
    subst.x_motivo = Some(MOTIVO.into());
    let xml = build_dps_substituta_xml(&dados, &subst).unwrap();
    assert_eq!(schemas::dps_102().validate(&xml), Ok(()));

    subst.c_motivo = "1".into();
    assert_eq!(
        build_dps_substituta_xml(&dados, &subst).unwrap_err().field,
        "c_motivo"
    );
    subst.ch_substda = "1".into();
    assert_eq!(
        build_dps_substituta_xml(&dados, &subst).unwrap_err().field,
        "subst.ch_substda"
    );
    // A DPS comum não muda, e o Id é o mesmo.
    let xml = build_dps_xml(&dados).unwrap();
    assert!(!xml.contains("<subst>"));
    assert_eq!(id_dps(&dados).unwrap(), ID_DPS);
    assert!(xml.contains(&format!("Id=\"{ID_DPS}\"")));
}
