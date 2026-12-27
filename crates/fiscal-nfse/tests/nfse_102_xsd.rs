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
            c_cred_pres: None,
            g_ibscbs: None,
        }),
    }
}

#[test]
fn dps_102_serializes_order_and_validates() {
    let xml = build_dps_xml(&sample());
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
    assert!(
        fiscal_xsd::schemas::dps_102()
            .validate(&build_dps_xml(&data))
            .is_err()
    );
}
