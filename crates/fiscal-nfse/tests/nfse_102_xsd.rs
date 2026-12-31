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
            ..Default::default()
        },
        valores: Valores {
            v_serv: "100.00".into(),
            trib: Some(Tributacao {
                trib_mun: TribMun {
                    trib_issqn: "1".into(),
                    tp_ret_issqn: "1".into(),
                    p_aliq: Some("5.00".into()),
                    ..Default::default()
                },
                trib_fed: None,
                ind_tot_trib: "0".into(),
                tot_trib: None,
            }),
            ..Default::default()
        },
        ibscbs: Some(Ibscbs {
            ind_final: Some("1".into()),
            c_ind_op: Some("100101".into()),
            cst: "000".into(),
            c_class_trib: "000001".into(),
            g_ibscbs: None,
            ..Default::default()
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
fn ibscbs_without_detail_omits_gibscbs_and_keeps_required_outer_group() {
    let xml = build_dps_xml(&sample()).unwrap();
    fiscal_xsd::schemas::dps_102()
        .validate(&xml)
        .unwrap_or_else(|e| panic!("{}\n{}", xml, e.join("\n")));
    assert!(xml.contains("<IBSCBS>"));
    assert_eq!(xml.matches("<gIBSCBS>").count(), 0);
    assert!(xml.contains("<CST>000</CST><cClassTrib>000001</cClassTrib>"));
}

#[test]
fn ibscbs_detail_emits_one_gibscbs_and_validates_complete_document() {
    let mut data = sample();
    data.ibscbs.as_mut().unwrap().g_ibscbs = Some(IbscbsSituacao {
        c_cred_pres: Some("01".into()),
        cst_reg: Some("000".into()),
        c_class_trib_reg: Some("000001".into()),
        p_dif_uf: None,
        p_dif_mun: None,
        p_dif_cbs: None,
    });
    let xml = build_dps_xml(&data).unwrap();
    fiscal_xsd::schemas::dps_102()
        .validate(&xml)
        .unwrap_or_else(|e| panic!("{}\n{}", xml, e.join("\n")));
    assert_eq!(xml.matches("<gIBSCBS>").count(), 1);
}

#[test]
fn ibscbs_sem_tributacao_mantem_apenas_cst_e_classificacao() {
    for cst in ["400", "410", "820"] {
        let mut data = sample();
        let ibscbs = data.ibscbs.as_mut().unwrap();
        ibscbs.cst = cst.into();
        ibscbs.g_ibscbs = None;
        let xml = build_dps_xml(&data).unwrap();
        fiscal_xsd::schemas::dps_102()
            .validate(&xml)
            .unwrap_or_else(|e| panic!("CST {cst}: {}\n{}", xml, e.join("\n")));
        assert_eq!(xml.matches("<gIBSCBS>").count(), 0, "CST {cst}");
        assert!(xml.contains(&format!("<CST>{cst}</CST>")));
    }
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

#[test]
fn lexical_decimal_and_ibs_patterns_match_xsd() {
    let mut data = sample();
    data.valores.v_serv = "100".into();
    assert!(
        fiscal_xsd::schemas::dps_102()
            .validate(&build_dps_xml(&data).unwrap())
            .is_ok()
    );

    data.ibscbs.as_mut().unwrap().g_ibscbs = Some(IbscbsSituacao {
        c_cred_pres: Some("ABC".into()),
        cst_reg: Some("XX0".into()),
        c_class_trib_reg: Some("BAD".into()),
        p_dif_uf: None,
        p_dif_mun: None,
        p_dif_cbs: None,
    });
    let error = build_dps_xml(&data).unwrap_err();
    assert_eq!(error.field, "ibscbs.g_ibscbs.c_cred_pres");

    for (field, value) in [("cst_reg", "XX0"), ("c_class_trib_reg", "BAD")] {
        let mut invalid = sample();
        invalid.ibscbs.as_mut().unwrap().g_ibscbs = Some(IbscbsSituacao {
            c_cred_pres: None,
            cst_reg: Some(if field == "cst_reg" {
                value.into()
            } else {
                "000".into()
            }),
            c_class_trib_reg: Some(if field == "c_class_trib_reg" {
                value.into()
            } else {
                "000001".into()
            }),
            p_dif_uf: None,
            p_dif_mun: None,
            p_dif_cbs: None,
        });
        assert_eq!(
            build_dps_xml(&invalid).unwrap_err().field,
            if field == "cst_reg" {
                "ibscbs.g_ibscbs.cst_reg"
            } else {
                "ibscbs.g_ibscbs.c_class_trib_reg"
            }
        );
    }
}

#[test]
fn invalid_calendar_date_is_rejected_before_xml_generation() {
    let mut data = sample();
    data.ide.d_compet = "2026-02-30".into();
    let error = build_dps_xml(&data).unwrap_err();
    assert_eq!(error.field, "d_compet");
    assert!(error.rule.contains("calendário"));
}

#[test]
fn zero_decimals_and_numeric_boundaries_match_xsd() {
    let mut data = sample();
    data.valores.v_serv = "0.00".into();
    assert!(
        fiscal_xsd::schemas::dps_102()
            .validate(&build_dps_xml(&data).unwrap())
            .is_ok()
    );

    let ibs = data.ibscbs.as_mut().unwrap();
    ibs.g_ibscbs = Some(IbscbsSituacao {
        c_cred_pres: None,
        cst_reg: None,
        c_class_trib_reg: None,
        p_dif_uf: Some("0.00".into()),
        p_dif_mun: Some("0.00".into()),
        p_dif_cbs: Some("0.00".into()),
    });
    assert!(
        fiscal_xsd::schemas::dps_102()
            .validate(&build_dps_xml(&data).unwrap())
            .is_ok()
    );

    data.ide.n_dps = 0;
    let error = build_dps_xml(&data).unwrap_err();
    assert_eq!(error.field, "n_dps");
}

#[test]
fn id_accepts_uppercase_alphanumeric_cnpj_lexically() {
    let mut data = sample();
    data.prest.doc = Documento::Cnpj("AB12CD34EF56GH".into());
    let xml = build_dps_xml(&data).unwrap();
    assert!(xml.contains("Id=\"DPS35503082AB12CD34EF56GH"));
    assert!(fiscal_xsd::schemas::dps_102().validate(&xml).is_ok());
}

#[test]
fn datetime_offset_frontiers_follow_tsdatetimeutc_branches() {
    for offset in ["+11:00", "-11:00", "+12:00"] {
        let mut data = sample();
        data.ide.dh_emi = format!("2026-12-20T10:00:00{offset}").parse().unwrap();
        let xml = build_dps_xml(&data).unwrap();
        assert!(
            fiscal_xsd::schemas::dps_102().validate(&xml).is_ok(),
            "offset {offset}"
        );
    }
    for zero in ["+00:00", "-00:00"] {
        let mut data = sample();
        data.ide.dh_emi = format!("2026-12-20T10:00:00{zero}").parse().unwrap();
        let xml = build_dps_xml(&data).unwrap();
        assert!(xml.contains("2026-12-20T10:00:00+00:00"));
        assert!(
            fiscal_xsd::schemas::dps_102().validate(&xml).is_ok(),
            "zero offset {zero}"
        );
    }

    for invalid in ["-12:00", "+13:00", "+12:30", "-11:30", "+00:01"] {
        let mut xml = build_dps_xml(&sample()).unwrap();
        xml = xml.replace(
            "2026-12-20T10:00:00-03:00",
            &format!("2026-12-20T10:00:00{invalid}"),
        );
        assert!(
            fiscal_xsd::schemas::dps_102().validate(&xml).is_err(),
            "offset {invalid}"
        );
    }
    let mut data = sample();
    data.ide.dh_emi = "2026-12-20T10:00:00-12:00".parse().unwrap();
    assert_eq!(build_dps_xml(&data).unwrap_err().field, "dh_emi");
}

#[test]
fn datetime_clock_frontiers_are_checked_by_xsd_and_preflight() {
    let valid = build_dps_xml(&sample()).unwrap();
    for invalid in [
        "2026-12-20T10:00:60-03:00",
        "2026-12-20T10:60:00-03:00",
        "2026-12-20T24:00:00-03:00",
    ] {
        let xml = valid.replace("2026-12-20T10:00:00-03:00", invalid);
        assert!(
            fiscal_xsd::schemas::dps_102().validate(&xml).is_err(),
            "datetime {invalid}"
        );
    }
}

#[test]
fn novos_blocos_102_validam_contra_xsd_oficial() {
    let mut data = sample();
    data.serv.com_ext = Some(ComercioExterior {
        md_prestacao: "1".into(),
        vinc_prest: "0".into(),
        tp_moeda: "220".into(),
        n_fatura: Some("20260001".into()),
        v_fatura: Some("1500.00".into()),
        mec_af_comex_p: "00".into(),
        mec_af_comex_t: "00".into(),
        mov_temp_bens: "0".into(),
        n_duimp: None,
        n_due: None,
        mdic: "0".into(),
        n_cont_cambio: None,
    });
    data.serv.obra = Some(Obra {
        insc_imob_fisc: Some("123456".into()),
        c_obra: Some("OBRA-001".into()),
        ..Default::default()
    });
    data.serv.atv_evento = Some(AtividadeEvento {
        x_nome: "Congresso Tecnico".into(),
        dt_ini: "2026-12-20".into(),
        dt_fim: "2026-12-22".into(),
        c_mun: Some("3550308".into()),
        id_atv_evt: Some("EVT-2026".into()),
        end: None,
    });
    data.serv.info_compl = Some(InfoComplementar {
        id_doc_tec: Some("ART123456".into()),
        doc_ref: Some("CONTRATO-99".into()),
        x_ped: Some("PED-10".into()),
        g_item_ped: vec!["1".into(), "2".into()],
        x_inf_comp: Some("Observacoes adicionais da prestacao".into()),
    });
    data.valores.v_receb = Some("100.00".into());
    data.valores.v_desc_cond_incond = Some(Descontos {
        v_desc_incond: Some("5.00".into()),
        v_desc_cond: Some("2.00".into()),
    });
    data.valores.v_ajuste_bc = Some(AjusteBc {
        p_ajuste_bc_issqn: None,
        v_ajuste_bc_issqn: Some("10.00".into()),
        documentos: vec![DocAjusteBc {
            tp_ajuste_bc: "2".into(),
            x_tp_ajuste_bc: None,
            v_tot_doc: "10.00".into(),
            v_ajuste_aplic: "10.00".into(),
            dt_emi_doc: Some("2026-12-19".into()),
            dt_comp_doc: Some("2026-12-19".into()),
            dfe_nacional: Some(DocDfeNacional {
                tipo_chave_dfe: "1".into(),
                x_tipo_chave_dfe: None,
                chave_dfe: "35503082212345678000190000000000000126121234567890".into(),
            }),
            doc_fiscal_outro: None,
            doc_outro: None,
            fornec: None,
        }],
        v_ajuste_bc_ibscbs_com_ext: Some("-5.00".into()),
    });
    let trib = data.valores.trib.as_mut().unwrap();
    trib.trib_mun.c_pais_result = Some("BR".into());
    trib.trib_mun.tp_imunidade = Some("0".into());
    trib.trib_mun.exig_susp = Some(ExigibilidadeSuspensa {
        tp_susp: "1".into(),
        n_processo: "123456789012345678901234567890".into(),
    });
    trib.trib_mun.bm = Some(BeneficioMunicipal {
        n_bm: "12345678901234".into(),
        v_red_bc_bm: None,
        p_red_bc_bm: Some("10.00".into()),
    });
    trib.tot_trib = Some(TotTrib::Valores {
        v_tot_trib_fed: "12.00".into(),
        v_tot_trib_est: "0.00".into(),
        v_tot_trib_mun: "5.00".into(),
    });
    let ibs = data.ibscbs.as_mut().unwrap();
    ibs.tp_oper = Some("1".into());
    ibs.g_ref_nfse = vec!["35503082212345678000190000000000000126121234567890".into()];
    ibs.tp_ente_gov = Some("3".into());
    ibs.imovel = Some(ImovelIbscbs {
        c_mun: "3550308".into(),
        g_locacao: Some(LocacaoImovelIbscbs {
            p_copropriedade: "100.00".into(),
            v_tot_oper: "100.00".into(),
            v_desc_incond_tot: Some("5.00".into()),
            v_desc_cond_tot: None,
            d_venc_orig: Some("2026-12-30".into()),
        }),
        g_unid_imob: vec![UnidadeImobiliariaIbscbs {
            insc_imob_fisc: Some("SQL-123".into()),
            c_cib: Some("12345678".into()),
            end: None,
        }],
    });

    let xml = build_dps_xml(&data).unwrap();
    fiscal_xsd::schemas::nfse_102::dps()
        .validate(&xml)
        .unwrap_or_else(|e| panic!("{xml}\n{}", e.join("\n")));

    // Valida também as outras opções de totTrib (percentuais e Simples Nacional).
    for tot in [
        TotTrib::Percentuais {
            p_tot_trib_fed: "12.00".into(),
            p_tot_trib_est: "0.00".into(),
            p_tot_trib_mun: "5.00".into(),
        },
        TotTrib::SimplesNacional("6.00".into()),
        TotTrib::Indicador("0".into()),
    ] {
        data.valores.trib.as_mut().unwrap().tot_trib = Some(tot);
        let xml = build_dps_xml(&data).unwrap();
        fiscal_xsd::schemas::nfse_102::dps()
            .validate(&xml)
            .unwrap_or_else(|e| panic!("{xml}\n{}", e.join("\n")));
    }
}

#[test]
fn obra_e_evento_com_endereco_e_deserializacao_retrocompativel() {
    let mut data = sample();
    data.serv.obra = Some(Obra {
        insc_imob_fisc: None,
        c_obra: None,
        c_cib: None,
        end: Some(EnderecoObraEvento {
            cep: Some("01310100".into()),
            end_ext: None,
            x_lgr: "Av Paulista".into(),
            nro: "1000".into(),
            x_cpl: Some("Conj 10".into()),
            x_bairro: "Bela Vista".into(),
        }),
    });
    let xml = build_dps_xml(&data).unwrap();
    fiscal_xsd::schemas::nfse_102::dps()
        .validate(&xml)
        .unwrap_or_else(|e| panic!("{xml}\n{}", e.join("\n")));

    // JSON legado sem os novos campos deve deserializar normalmente.
    let json = serde_json::to_value(sample()).unwrap();
    let roundtrip: DpsBuildData = serde_json::from_value(json).unwrap();
    assert!(roundtrip.serv.com_ext.is_none());
    assert!(roundtrip.valores.v_desc_cond_incond.is_none());
}

fn validar(xml: &str) {
    fiscal_xsd::schemas::dps_102()
        .validate(xml)
        .unwrap_or_else(|e| panic!("{xml}\n{}", e.join("\n")));
}

#[test]
fn decimais_seguem_o_padrao_do_xsd() {
    // Percentual (`TSDec3V2`) e valor (`TSDec15V2`) entre 0 e 1.
    for valor in ["0", "0.00", "0.01", "0.50", "0.99", "1.00", "1", "100.00"] {
        let mut data = sample();
        data.valores.v_serv = valor.into();
        data.valores.trib.as_mut().unwrap().tot_trib = Some(TotTrib::Percentuais {
            p_tot_trib_fed: valor.into(),
            p_tot_trib_est: valor.into(),
            p_tot_trib_mun: valor.into(),
        });
        let xml = build_dps_xml(&data).unwrap_or_else(|e| panic!("{valor}: {e:?}"));
        assert!(xml.contains(&format!("<vServ>{valor}</vServ>")));
        validar(&xml);
    }
    for valor in [
        "", ".50", "00.50", "01.00", "0.5", "0.500", "0.", "00", "01", "-0.50", "0,50", "0.5a",
    ] {
        let mut data = sample();
        data.valores.v_serv = valor.into();
        let erro = build_dps_xml(&data).unwrap_err();
        assert_eq!(erro.field, "valores.v_serv", "{valor:?}");
    }
}

fn no_exterior(c_end: Option<&str>, x_est: Option<&str>) -> DpsBuildData {
    let mut data = sample();
    data.toma = Some(Pessoa {
        doc: Documento::Nif("PT501442600".into()),
        x_nome: Some("Cliente do Exterior".into()),
        end: Some(Endereco {
            nacional: None,
            exterior: Some(EnderecoExterior {
                c_pais: "PT".into(),
                c_end: c_end.map(Into::into),
                x_cidade: "Lisboa".into(),
                x_est: x_est.map(Into::into),
            }),
            x_lgr: "Rua do Carmo".into(),
            nro: "8".into(),
            x_cpl: None,
            x_bairro: "Chiado".into(),
        }),
        fone: None,
        email: None,
    });
    data
}

#[test]
fn endereco_no_exterior_passa_no_xsd() {
    let xml = build_dps_xml(&no_exterior(Some("1200-093"), Some("Lisboa"))).unwrap();
    assert!(xml.contains(
        "<endExt><cPais>PT</cPais><cEndPost>1200-093</cEndPost><xCidade>Lisboa</xCidade>\
         <xEstProvReg>Lisboa</xEstProvReg></endExt>"
    ));
    validar(&xml);
}

#[test]
fn endereco_no_exterior_exige_os_campos_do_leiaute() {
    for (c_end, x_est) in [
        (None, Some("Lisboa")),
        (Some("1200-093"), None),
        (Some(""), Some("Lisboa")),
        (Some("1200-093"), Some("")),
    ] {
        let erro = build_dps_xml(&no_exterior(c_end, x_est)).unwrap_err();
        assert_eq!(erro.field, "toma.end");
        assert_eq!(erro.rule, "endExt exige cPais/cEndPost/xCidade/xEstProvReg");
    }
}
