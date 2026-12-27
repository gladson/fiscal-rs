use fiscal_nfse::nfse_102::*;

fn sample() -> DpsBuildData {
    DpsBuildData {
        ide: IdeDps {
            tp_amb: "2".into(),
            dh_emi: "2026-12-20T10:00:00-03:00".parse().unwrap(),
            ver_aplic: "test-1.02".into(),
            serie: "1".into(),
            n_dps: 1,
            d_compet: "2026-12-20".into(),
            tp_emit: "1".into(),
            fin_nfse: "0".into(),
            c_loc_emi: "3550308".into(),
            c_motivo_emis_ti: None,
        },
        prest: Prestador {
            doc: Documento::Cnpj("12345678000190".into()),
            im: None,
            x_nome: Some("PRESTADOR TESTE".into()),
            end: None,
            fone: None,
            email: None,
            reg_trib: RegTrib {
                op_simp_nac: "1".into(),
                reg_ap_trib_sn: None,
                reg_esp_trib: "0".into(),
            },
        },
        toma: None,
        ind_dest: "0".into(),
        dest: None,
        interm: None,
        serv: Servico {
            c_loc_prestacao: Some("3550308".into()),
            c_pais_prestacao: None,
            c_trib_nac: "010101".into(),
            c_trib_mun: None,
            c_nbs: None,
            c_int_contrib: None,
            x_desc_serv: "Servico de teste & validacao".into(),
        },
        valores: Valores {
            v_serv: "100.00".into(),
            trib: Some(Tributacao {
                trib_mun: TribMun {
                    trib_issqn: "1".into(),
                    tp_ret_issqn: "1".into(),
                    p_aliq: Some("5.00".into()),
                },
                trib_fed: None,
                ind_tot_trib: "0".into(),
            }),
        },
        ibscbs: Some(Ibscbs {
            ind_final: Some("1".into()),
            c_ind_op: Some("100101".into()),
            cst: "000".into(),
            c_class_trib: "000001".into(),
            g_ibscbs: None,
        }),
    }
}

#[test]
fn dps_102_serializes_order_and_validates() {
    let xml = build_dps_xml(&sample()).unwrap();
    assert!(xml.contains("<indDest>0</indDest>"));
    assert!(xml.find("<indDest>").unwrap() < xml.find("<serv>").unwrap());
    fiscal_xsd::schemas::dps_102()
        .validate(&xml)
        .unwrap_or_else(|e| panic!("{}\n{}", xml, e.join("\n")));
}

#[test]
fn dps_102_rejects_invalid_enum() {
    let mut data = sample();
    data.ind_dest = "9".into();
    let error = build_dps_xml(&data).unwrap_err();
    assert_eq!(error.field, "ind_dest");
}

#[test]
fn ibscbs_regime_and_diferimento_are_siblings_in_gibscbs() {
    let mut data = sample();
    data.ibscbs.as_mut().unwrap().g_ibscbs = Some(IbscbsSituacao {
        c_cred_pres: Some("01".into()),
        cst_reg: Some("000".into()),
        c_class_trib_reg: Some("000001".into()),
        p_dif_uf: Some("2.00".into()),
        p_dif_mun: Some("2.00".into()),
        p_dif_cbs: Some("2.00".into()),
    });
    let xml = build_dps_xml(&data).unwrap();
    assert_eq!(xml.matches("<gIBSCBS>").count(), 1);
    assert!(xml.contains(
        "<gTribRegular><CSTReg>000</CSTReg><cClassTribReg>000001</cClassTribReg></gTribRegular>"
    ));
    assert!(xml.contains(
        "<gDif><pDifUF>2.00</pDifUF><pDifMun>2.00</pDifMun><pDifCBS>2.00</pDifCBS></gDif>"
    ));
    fiscal_xsd::schemas::dps_102().validate(&xml).unwrap();
}

#[test]
fn prior_nested_gibscbs_fixture_fails_and_fixed_fixture_passes() {
    let mut data = sample();
    data.ibscbs.as_mut().unwrap().g_ibscbs = Some(IbscbsSituacao {
        c_cred_pres: None,
        cst_reg: Some("000".into()),
        c_class_trib_reg: Some("000001".into()),
        p_dif_uf: Some("2.00".into()),
        p_dif_mun: Some("2.00".into()),
        p_dif_cbs: Some("2.00".into()),
    });
    let fixed = build_dps_xml(&data).unwrap();
    let broken = fixed
        .replace("<gIBSCBS><gTribRegular", "<gIBSCBS><gIBSCBS><gTribRegular")
        .replace("</gDif></gIBSCBS>", "</gDif></gIBSCBS></gIBSCBS>");
    assert!(fiscal_xsd::schemas::dps_102().validate(&broken).is_err());
    assert!(fiscal_xsd::schemas::dps_102().validate(&fixed).is_ok());
}

#[test]
fn incomplete_address_is_rejected_before_xml_generation() {
    let mut data = sample();
    data.prest.end = Some(Endereco {
        nacional: None,
        exterior: None,
        x_lgr: "RUA A".into(),
        nro: "1".into(),
        x_cpl: None,
        x_bairro: "CENTRO".into(),
    });
    let error = build_dps_xml(&data).unwrap_err();
    assert_eq!(error.field, "prest.end");
    assert!(error.rule.contains("choice"));
}

#[test]
fn prior_empty_endnac_fixture_fails_and_fixed_fixture_passes() {
    let mut data = sample();
    data.prest.end = Some(Endereco {
        nacional: Some(EnderecoNacional {
            c_mun: "3550308".into(),
            cep: "01001000".into(),
        }),
        exterior: None,
        x_lgr: "RUA A".into(),
        nro: "1".into(),
        x_cpl: None,
        x_bairro: "CENTRO".into(),
    });
    let fixed = build_dps_xml(&data).unwrap();
    let broken = fixed.replace(
        "<endNac><cMun>3550308</cMun><CEP>01001000</CEP></endNac>",
        "<endNac/>",
    );
    assert!(fiscal_xsd::schemas::dps_102().validate(&broken).is_err());
    assert!(fiscal_xsd::schemas::dps_102().validate(&fixed).is_ok());
}

#[test]
fn escaping_stays_xml_safe_and_invalid_decimal_is_rejected() {
    let mut data = sample();
    data.serv.x_desc_serv = "A & B < C".into();
    assert!(build_dps_xml(&data).unwrap().contains("A &amp; B &lt; C"));
    data.valores.v_serv = "1.000".into();
    assert_eq!(build_dps_xml(&data).unwrap_err().field, "valores.v_serv");
}
