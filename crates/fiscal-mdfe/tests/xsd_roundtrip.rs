//! Validação ponta a ponta (build + QR Code + assinatura + XSD oficial MDF-e 3.00).
//!
//! Como `mdfeTiposBasico_v3.00.xsd` declara `<infModal>` com `<xs:any processContents="skip">`,
//! cada teste valida tanto o envelope `<MDFe>` completo contra `mdfe_v3.00.xsd`
//! quanto o elemento interno do modal (`<rodo>`, `<aereo>`, `<aquav>`, `<ferrov>`)
//! contra o respectivo schema oficial do modal.

use fiscal_core::FiscalError;
use fiscal_core::newtypes::Cents;
use fiscal_core::{FiscalDate, FiscalDateTime, FiscalOffset};
use fiscal_crypto::certificate::load_certificate;
use fiscal_mdfe::types::*;
use fiscal_mdfe::{
    MDFE_NAMESPACE, attach_mdfe_protocol, build_mdfe_xml, parse_mdfe_xml, put_mdfe_qr_code,
    sign_mdfe_xml,
};

fn test_pfx() -> Vec<u8> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../..",
        "/tests/fixtures/certs/novo_cert_cnpj_06157250000116_senha_minhasenha.pfx"
    );
    std::fs::read(path).expect("certificado PFX de teste não encontrado")
}

fn dh_padrao() -> FiscalDateTime {
    FiscalDateTime::from_local(
        FiscalDate::new(2026, 6, 4).unwrap(),
        9,
        30,
        0,
        0,
        FiscalOffset::west(3).unwrap(),
    )
    .unwrap()
}

fn base_rodo() -> MdfeBuildData {
    let dh = dh_padrao();
    MdfeBuildData {
        ide: Ide {
            c_uf: "43".to_string(),
            tp_amb: "2".to_string(),
            tp_emit: "1".to_string(),
            tp_transp: None,
            serie: 1,
            n_mdf: 123,
            modal: "1".to_string(),
            dh_emi: dh,
            tp_emis: "1".to_string(),
            proc_emi: None,
            ver_proc: Some("fiscal-mdfe-test".to_string()),
            uf_ini: "RS".to_string(),
            uf_fim: "SC".to_string(),
            inf_mun_carrega: vec![MunCarrega {
                c_mun: "4314902".to_string(),
                x_mun: "Porto Alegre".to_string(),
            }],
            inf_percurso: vec!["SC".to_string()],
            dh_ini_viagem: Some(dh),
            ind_canal_verde: None,
            ind_carrega_posterior: None,
        },
        emit: Emit {
            tax_id: "12345678000190".to_string(),
            ie: Some("1234567890".to_string()),
            x_nome: "Transportadora Exemplo LTDA".to_string(),
            x_fant: Some("Exemplo Log".to_string()),
            ender_emit: EnderEmit {
                x_lgr: "Av. Brasil".to_string(),
                nro: "1000".to_string(),
                x_cpl: None,
                x_bairro: "Centro".to_string(),
                c_mun: "4314902".to_string(),
                x_mun: "Porto Alegre".to_string(),
                cep: "90000000".to_string(),
                uf: "RS".to_string(),
                fone: None,
                email: None,
            },
        },
        modal: Modal::Rodo(Rodo {
            inf_antt: Some(InfAntt {
                rntrc: Some("12345678".to_string()),
                inf_ciot: vec![InfCiot {
                    ciot: "123456789012".to_string(),
                    tax_id: "12345678000190".to_string(),
                }],
                vale_ped: None,
                inf_contratante: vec![],
                inf_pag: vec![],
            }),
            veic_tracao: VeicTracao {
                c_int: None,
                placa: "ABC1D23".to_string(),
                renavam: Some("12345678901".to_string()),
                tara: 8000,
                cap_kg: Some(25000),
                cap_m3: None,
                prop: None,
                condutor: vec![Condutor {
                    x_nome: "Joao da Silva".to_string(),
                    cpf: "12345678909".to_string(),
                }],
                tp_rod: "06".to_string(),
                tp_car: "02".to_string(),
                uf: Some("RS".to_string()),
            },
            veic_reboque: vec![],
            cod_ag_porto: None,
            lac_rodo: vec![],
        }),
        inf_doc: InfDoc {
            inf_mun_descarga: vec![MunDescarga::with_nfe_keys(
                "4205407",
                "Florianopolis",
                ["43260312345678000190550010000001231123456780"],
            )],
        },
        seg: vec![],
        prod_pred: None,
        tot: Tot {
            q_cte: None,
            q_nfe: Some(1),
            q_mdfe: None,
            v_carga: 15000.0,
            c_unid: "01".to_string(),
            q_carga: 1200.5,
        },
        lacres: vec![],
        aut_xml: vec![],
        inf_adic: Some(InfAdic {
            inf_ad_fisco: None,
            inf_cpl: Some("Carga fragil".to_string()),
        }),
        inf_resp_tec: None,
        inf_solic_nff: None,
        inf_paa: None,
        numeric_code: Some("00000001".to_string()),
    }
}

fn extrair_modal_com_ns(xml: &str, tag_modal: &str) -> String {
    let open = format!("<{tag_modal}>");
    let close = format!("</{tag_modal}>");
    let start = xml
        .find(&open)
        .unwrap_or_else(|| panic!("tag <{tag_modal}> ausente no XML"));
    let end = xml
        .find(&close)
        .unwrap_or_else(|| panic!("tag </{tag_modal}> ausente no XML"))
        + close.len();
    let fragment = &xml[start..end];
    fragment.replacen(
        &open,
        &format!("<{tag_modal} xmlns=\"{MDFE_NAMESPACE}\">"),
        1,
    )
}

fn validar_completo(data: &MdfeBuildData, com_qr: bool, ctx: &str) -> String {
    let xml = build_mdfe_xml(data).unwrap_or_else(|e| panic!("{ctx}: falha ao gerar XML: {e}"));
    let cert = load_certificate(&test_pfx(), "minhasenha").expect("carregar PFX");
    let signed = sign_mdfe_xml(&xml, &cert.private_key, &cert.certificate).expect("assinar MDF-e");
    let final_xml = if com_qr {
        put_mdfe_qr_code(&signed, Some(&cert.private_key)).expect("inserir QR Code MDF-e")
    } else {
        signed
    };

    if let Err(errs) = fiscal_xsd::schemas::mdfe().validate(&final_xml) {
        panic!(
            "{ctx} falhou no XSD principal mdfe_v3.00.xsd:\n{}",
            errs.join("\n")
        );
    }

    let (tag_modal, schema_modal) = match &data.modal {
        Modal::Rodo(_) => ("rodo", fiscal_xsd::schemas::mdfe_rodo()),
        Modal::Aereo(_) => ("aereo", fiscal_xsd::schemas::mdfe_aereo()),
        Modal::Aquav(_) => ("aquav", fiscal_xsd::schemas::mdfe_aquav()),
        Modal::Ferrov(_) => ("ferrov", fiscal_xsd::schemas::mdfe_ferrov()),
    };
    let modal_xml = extrair_modal_com_ns(&final_xml, tag_modal);
    if let Err(errs) = schema_modal.validate(&modal_xml) {
        panic!(
            "{ctx} falhou no XSD do modal <{tag_modal}>:\n{}\nXML modal: {modal_xml}",
            errs.join("\n")
        );
    }

    ida_e_volta(&xml, &final_xml, com_qr, ctx);
    final_xml
}

/// Lê o documento assinado e emite de novo: o XML tem de sair igual, byte a byte.
fn ida_e_volta(sem_assinatura: &str, final_xml: &str, com_qr: bool, ctx: &str) {
    let lido = parse_mdfe_xml(final_xml).unwrap_or_else(|e| panic!("{ctx}: falha ao ler: {e}"));
    assert_eq!(build_mdfe_xml(&lido.mdfe).unwrap(), sem_assinatura, "{ctx}");
    assert!(final_xml.contains(&format!("Id=\"MDFe{}\"", lido.access_key)));
    assert_eq!(lido.qr_code.is_some(), com_qr);
    assert!(lido.signature_digest.is_some());
    assert!(lido.protocol.is_none());
}

#[test]
fn xsd_rodo_com_vale_ped_multiplos_disp_e_reboque_com_prop() {
    let mut data = base_rodo();
    data.modal = Modal::Rodo(Rodo {
        inf_antt: Some(InfAntt {
            rntrc: Some("12345678".to_string()),
            inf_ciot: vec![],
            vale_ped: Some(ValePed {
                disp: vec![
                    ValePedDisp {
                        cnpj_forn: "11222333000181".to_string(),
                        tax_id_pg: Some("99888777000166".to_string()),
                        n_compra: Some("1234567890".to_string()),
                        v_vale_ped: "45.50".to_string(),
                        tp_vale_ped: Some("01".to_string()),
                    },
                    ValePedDisp {
                        cnpj_forn: "11222333000181".to_string(),
                        tax_id_pg: Some("12345678909".to_string()),
                        n_compra: None,
                        v_vale_ped: "18.00".to_string(),
                        tp_vale_ped: Some("04".to_string()),
                    },
                ],
                categ_comb_veic: Some("06".to_string()),
            }),
            inf_contratante: vec![],
            inf_pag: vec![],
        }),
        veic_tracao: VeicTracao {
            c_int: Some("TRAC01".to_string()),
            placa: "ABC1D23".to_string(),
            renavam: Some("12345678901".to_string()),
            tara: 8000,
            cap_kg: Some(25000),
            cap_m3: Some(80),
            prop: Some(Prop {
                tax_id: "12345678909".to_string(),
                rntrc: "87654321".to_string(),
                x_nome: "Proprietario Tracao".to_string(),
                ie_uf: None,
                tp_prop: "1".to_string(),
            }),
            condutor: vec![Condutor {
                x_nome: "Joao da Silva".to_string(),
                cpf: "12345678909".to_string(),
            }],
            tp_rod: "03".to_string(),
            tp_car: "00".to_string(),
            uf: Some("RS".to_string()),
        },
        veic_reboque: vec![VeicReboque {
            c_int: Some("REB01".to_string()),
            placa: "XYZ4E56".to_string(),
            renavam: Some("98765432109".to_string()),
            tara: 5000,
            cap_kg: 30000,
            cap_m3: Some(90),
            prop: Some(Prop {
                tax_id: "99888777000166".to_string(),
                rntrc: "11223344".to_string(),
                x_nome: "Proprietario Reboque LTDA".to_string(),
                ie_uf: Some(("1234567890".to_string(), "SC".to_string())),
                tp_prop: "2".to_string(),
            }),
            tp_car: "02".to_string(),
            uf: Some("SC".to_string()),
        }],
        cod_ag_porto: Some("AGP123456".to_string()),
        lac_rodo: vec!["LACRE-RODO-01".to_string()],
    });

    let signed = validar_completo(
        &data,
        true,
        "MDF-e Rodoviário com valePed, veicReboque+prop, codAgPorto e lacRodo",
    );

    assert_eq!(signed.matches("<valePed>").count(), 1);
    assert_eq!(signed.matches("<disp>").count(), 2);
    assert!(signed.contains("<CNPJPg>99888777000166</CNPJPg>"));
    assert!(signed.contains("<CPFPg>12345678909</CPFPg>"));
    assert!(signed.contains("</disp><categCombVeic>06</categCombVeic></valePed>"));
    assert!(signed.contains("<codAgPorto>AGP123456</codAgPorto>"));
    assert!(signed.contains("<lacRodo><nLacre>LACRE-RODO-01</nLacre></lacRodo>"));

    let reb_start = signed.find("<veicReboque>").unwrap();
    let reb = &signed[reb_start..];
    assert!(reb.find("<prop>").unwrap() < reb.find("<tpCar>").unwrap());
}

#[test]
fn xsd_leiaute_300_completo_todos_os_grupos_e_qrcode_normal() {
    let mut data = base_rodo();
    data.ide.tp_transp = Some("1".to_string());
    data.ide.ind_canal_verde = Some("1".to_string());
    data.ide.ind_carrega_posterior = Some("1".to_string());

    if let Modal::Rodo(ref mut rodo) = data.modal {
        let antt = rodo.inf_antt.as_mut().unwrap();
        antt.inf_contratante = vec![
            InfContratante {
                x_nome: Some("Embarcador Brasil S/A".to_string()),
                doc: DocParticipante::cnpj("11222333000181"),
                inf_contrato: Some(InfContrato {
                    nro_contrato: "CTR-2026-001".to_string(),
                    v_contrato_global: "120000.00".to_string(),
                }),
            },
            InfContratante {
                x_nome: Some("Foreign Logistics Corp".to_string()),
                doc: DocParticipante::id_estrangeiro("US99887766"),
                inf_contrato: None,
            },
        ];
        antt.inf_pag = vec![
            InfPag {
                x_nome: Some("Embarcador Brasil S/A".to_string()),
                doc: DocParticipante::cnpj("11222333000181"),
                comp: vec![
                    CompPag {
                        tp_comp: "04".to_string(),
                        v_comp: "2000.00".to_string(),
                        x_comp: None,
                    },
                    CompPag {
                        tp_comp: "99".to_string(),
                        v_comp: "150.00".to_string(),
                        x_comp: Some("Taxa de estadia".to_string()),
                    },
                ],
                v_contrato: "2150.00".to_string(),
                ind_alto_desemp: Some("1".to_string()),
                ind_pag: "1".to_string(),
                v_adiant: Some("500.00".to_string()),
                ind_antecipa_adiant: Some("1".to_string()),
                inf_prazo: vec![
                    InfPrazo {
                        n_parcela: "001".to_string(),
                        d_venc: "2026-07-04".to_string(),
                        v_parcela: "825.00".to_string(),
                    },
                    InfPrazo {
                        n_parcela: "002".to_string(),
                        d_venc: "2026-08-04".to_string(),
                        v_parcela: "825.00".to_string(),
                    },
                ],
                tp_antecip: Some("2".to_string()),
                inf_banc: InfBanc::Banco {
                    cod_banco: "001".to_string(),
                    cod_agencia: "1234".to_string(),
                },
            },
            InfPag {
                x_nome: None,
                doc: DocParticipante::cpf("12345678909"),
                comp: vec![CompPag {
                    tp_comp: "04".to_string(),
                    v_comp: "800.00".to_string(),
                    x_comp: None,
                }],
                v_contrato: "800.00".to_string(),
                ind_alto_desemp: None,
                ind_pag: "0".to_string(),
                v_adiant: None,
                ind_antecipa_adiant: None,
                inf_prazo: vec![],
                tp_antecip: None,
                inf_banc: InfBanc::Pix {
                    pix: "financeiro@exemplo.com.br".to_string(),
                },
            },
            InfPag {
                x_nome: Some("IPEF Frete SA".to_string()),
                doc: DocParticipante::cnpj("22333444000155"),
                comp: vec![CompPag {
                    tp_comp: "01".to_string(),
                    v_comp: "120.00".to_string(),
                    x_comp: None,
                }],
                v_contrato: "120.00".to_string(),
                ind_alto_desemp: None,
                ind_pag: "0".to_string(),
                v_adiant: None,
                ind_antecipa_adiant: None,
                inf_prazo: vec![],
                tp_antecip: None,
                inf_banc: InfBanc::Ipef {
                    cnpj_ipef: "22333444000155".to_string(),
                },
            },
        ];
    }

    let unid_transp = UnidTransp {
        tp_unid_transp: "1".to_string(),
        id_unid_transp: "ABC1D23".to_string(),
        lac_unid_transp: vec!["LACUT01".to_string()],
        inf_unid_carga: vec![UnidCarga {
            tp_unid_carga: "1".to_string(),
            id_unid_carga: "MSKU1234567".to_string(),
            lac_unid_carga: vec!["LACUC01".to_string()],
            qtd_rat: Some("12.50".to_string()),
        }],
        qtd_rat: Some("25.000".to_string()),
    };
    let peri = Peri {
        n_onu: "1203".to_string(),
        x_nome_ae: Some("GASOLINA".to_string()),
        x_cla_risco: Some("3".to_string()),
        gr_emb: Some("II".to_string()),
        q_tot_prod: "500 L".to_string(),
        q_vol_tipo: Some("2 TAMBORES".to_string()),
    };

    data.inf_doc = InfDoc {
        inf_mun_descarga: vec![MunDescarga {
            c_mun: "4205407".to_string(),
            x_mun: "Florianopolis".to_string(),
            inf_cte: vec![InfCte {
                ch_cte: "43260312345678000190570010000001231123456780".to_string(),
                seg_cod_barra: Some("123456789012345678901234567890123456".to_string()),
                ind_reentrega: Some("1".to_string()),
                inf_unid_transp: vec![unid_transp.clone()],
                peri: vec![peri.clone()],
                inf_entrega_parcial: Some(InfEntregaParcial {
                    qtd_total: "10.0000".to_string(),
                    qtd_parcial: "4.0000".to_string(),
                }),
                prestacao_parcial: Some(PrestacaoParcial {
                    ind_prestacao_parcial: "1".to_string(),
                    ch_nfe: vec!["43260312345678000190550010000001231123456780".to_string()],
                }),
            }],
            inf_nfe: vec![InfNfe {
                ch_nfe: "43260312345678000190550010000001231123456780".to_string(),
                seg_cod_barra: Some("654321098765432109876543210987654321".to_string()),
                ind_reentrega: Some("1".to_string()),
                inf_unid_transp: vec![unid_transp.clone()],
                peri: vec![peri.clone()],
            }],
            inf_mdfe: vec![InfMdfeTransp {
                ch_mdfe: "43260312345678000190580010000001231123456780".to_string(),
                ind_reentrega: Some("1".to_string()),
                inf_unid_transp: vec![unid_transp],
                peri: vec![peri],
            }],
        }],
    };

    data.seg = vec![Seg {
        inf_resp: SegInfResp {
            resp_seg: "2".to_string(),
            tax_id: Some("11222333000181".to_string()),
        },
        inf_seg: Some(SegInfSeg {
            x_seg: "Seguradora Nacional SA".to_string(),
            cnpj: "33444555000122".to_string(),
        }),
        n_apol: Some("APOL-2026-9988".to_string()),
        n_aver: vec!["AVERB-0001".to_string(), "AVERB-0002".to_string()],
    }];

    data.prod_pred = Some(ProdPred {
        tp_carga: "05".to_string(),
        x_prod: "Equipamentos industriais".to_string(),
        c_ean: Some("SEM GTIN".to_string()),
        ncm: Some("84798999".to_string()),
        inf_lotacao: Some(InfLotacao {
            inf_local_carrega: LocalLotacao::Cep {
                cep: "90010150".to_string(),
            },
            inf_local_descarrega: LocalLotacao::Coordenadas {
                latitude: "-27.594870".to_string(),
                longitude: "-48.548222".to_string(),
            },
        }),
    });

    data.tot.q_cte = Some(1);
    data.tot.q_nfe = Some(1);
    data.tot.q_mdfe = Some(1);

    data.lacres = vec!["LACRE-MDFE-01".to_string(), "LACRE-MDFE-02".to_string()];
    data.aut_xml = vec!["11222333000181".to_string(), "12345678909".to_string()];
    data.inf_resp_tec = Some(InfRespTec {
        cnpj: "44555666000177".to_string(),
        x_contato: "Suporte Tecnico".to_string(),
        email: "suporte@exemplo.com.br".to_string(),
        fone: "5133334444".to_string(),
        // 20 bytes exatos em Base64 (hash SHA-1 de CSRT + chave)
        id_csrt: Some("001".to_string()),
        hash_csrt: Some("AAAAAAAAAAAAAAAAAAAAAAAAAAA=".to_string()),
    });
    data.inf_solic_nff = Some(InfSolicNff {
        x_solic: "SOLICITACAO-NFF-TESTE".to_string(),
    });
    data.inf_paa = Some(InfPaa {
        cnpj_paa: "55666777000188".to_string(),
        paa_signature: PaaSignature {
            signature_value: "AQIDBA==".to_string(),
            rsa_key_value: RsaKeyValue {
                modulus: "AQIDBA==".to_string(),
                exponent: "AQAB".to_string(),
            },
        },
    });

    let signed = validar_completo(
        &data,
        true,
        "MDF-e 3.00 completo com todos os grupos e QR Code normal",
    );

    assert!(
        signed.contains(
            "<infMDFeSupl><qrCodMDFe>https://dfe-portal.svrs.rs.gov.br/mdfe/qrCode?chMDFe="
        )
    );
    assert!(signed.contains("&amp;tpAmb=2</qrCodMDFe></infMDFeSupl><Signature "));
    assert!(!signed.contains("&amp;sign="));
    assert!(signed.find("<infCTe>").unwrap() < signed.find("<infNFe>").unwrap());
    assert!(signed.find("<infNFe>").unwrap() < signed.find("<infMDFeTransp>").unwrap());
    assert!(signed.find("<seg>").unwrap() < signed.find("<prodPred>").unwrap());
    assert!(signed.find("<prodPred>").unwrap() < signed.find("<tot>").unwrap());
    assert!(signed.find("<tot>").unwrap() < signed.find("<lacres>").unwrap());
    assert!(signed.find("<lacres>").unwrap() < signed.find("<autXML>").unwrap());
    assert!(signed.find("<infAdic>").unwrap() < signed.find("<infRespTec>").unwrap());
    assert!(signed.find("<infRespTec>").unwrap() < signed.find("<infSolicNFF>").unwrap());
    assert!(signed.find("<infSolicNFF>").unwrap() < signed.find("<infPAA>").unwrap());
}

#[test]
fn xsd_qrcode_contingencia_com_assinatura_rsa_sha1() {
    let mut data = base_rodo();
    data.ide.tp_emis = "2".to_string();

    let signed = validar_completo(&data, true, "MDF-e em contingência com QR Code + &sign=");
    assert!(signed.contains("&amp;tpAmb=2&amp;sign="));
    assert!(signed.find("</infMDFe>").unwrap() < signed.find("<infMDFeSupl>").unwrap());
    assert!(signed.find("</infMDFeSupl>").unwrap() < signed.find("<Signature ").unwrap());
}

#[test]
fn xsd_aereo() {
    let mut data = base_rodo();
    data.ide.modal = "2".to_string();
    data.modal = Modal::Aereo(Aereo {
        nac: "PR".to_string(),
        matr: "ABC123".to_string(),
        n_voo: "AB1234".to_string(),
        c_aer_emb: "POA".to_string(),
        c_aer_des: "GRU".to_string(),
        d_voo: "2026-06-04".to_string(),
    });
    validar_completo(&data, true, "MDF-e Aéreo");
}

#[test]
fn xsd_aquav() {
    let mut data = base_rodo();
    data.ide.modal = "3".to_string();
    data.modal = Modal::Aquav(Aquav {
        irin: "1234567890".to_string(),
        tp_emb: "06".to_string(),
        c_embar: "EMB001".to_string(),
        x_embar: "Navio Exemplo".to_string(),
        n_viag: "1".to_string(),
        c_prt_emb: "BRRIG".to_string(),
        c_prt_dest: "BRSSZ".to_string(),
        prt_trans: Some("BRPNG".to_string()),
        tp_nav: Some("1".to_string()),
        inf_term_carreg: vec![TermCarreg {
            c_term_carreg: "12345678".to_string(),
            x_term_carreg: "Terminal A".to_string(),
        }],
        inf_term_descarreg: vec![TermDescarreg {
            c_term_descarreg: "87654321".to_string(),
            x_term_descarreg: "Terminal B".to_string(),
        }],
        inf_emb_comb: vec![EmbComb {
            c_emb_comb: "COMB01".to_string(),
            x_balsa: "Balsa 1".to_string(),
        }],
        inf_unid_carga_vazia: vec![UnidCargaVazia {
            id_unid_carga_vazia: "MSKU1234567".to_string(),
            tp_unid_carga_vazia: "1".to_string(),
        }],
        inf_unid_transp_vazia: vec![UnidTranspVazia {
            id_unid_transp_vazia: "ABC1D23".to_string(),
            tp_unid_transp_vazia: "1".to_string(),
        }],
        mmsi: Some("123456789".to_string()),
    });
    validar_completo(&data, true, "MDF-e Aquaviário");
}

#[test]
fn xsd_ferrov() {
    let mut data = base_rodo();
    data.ide.modal = "4".to_string();
    data.modal = Modal::Ferrov(Ferrov {
        trem: Trem {
            x_pref: "TREM01".to_string(),
            dh_trem: Some("2026-06-04T09:30:00-03:00".to_string()),
            x_ori: "POA".to_string(),
            x_dest: "SPO".to_string(),
            q_vag: "2".to_string(),
        },
        vag: vec![
            Vag {
                peso_bc: "50.000".to_string(),
                peso_r: "48.500".to_string(),
                tp_vag: Some("HFE".to_string()),
                serie: "001".to_string(),
                n_vag: "12345".to_string(),
                n_seq: Some("1".to_string()),
                tu: "45.000".to_string(),
            },
            Vag {
                peso_bc: "60.000".to_string(),
                peso_r: "59.000".to_string(),
                tp_vag: None,
                serie: "002".to_string(),
                n_vag: "12346".to_string(),
                n_seq: None,
                tu: "55.000".to_string(),
            },
        ],
    });
    validar_completo(&data, true, "MDF-e Ferroviário");
}

#[test]
fn xsd_emitente_cpf_serie_920_e_validacao_faixa() {
    let mut data = base_rodo();
    data.emit.tax_id = "12345678909".to_string();
    data.ide.serie = 920;

    let signed = validar_completo(&data, true, "MDF-e emitente CPF série 920");
    assert!(signed.contains("<emit><CPF>12345678909</CPF>"));
    assert!(!signed.contains("<emit><CNPJ>"));

    let id_start = signed.find("Id=\"MDFe").unwrap() + "Id=\"MDFe".len();
    let key = &signed[id_start..id_start + 44];
    assert_eq!(&key[6..20], "00012345678909");

    data.ide.serie = 1;
    let err = build_mdfe_xml(&data).unwrap_err();
    assert!(err.to_string().contains("920..=969"));

    data.ide.tp_emis = "3".to_string();
    validar_completo(
        &data,
        true,
        "MDF-e emitente CPF Regime Especial NFF (tpEmis=3)",
    );
}

#[test]
fn le_mdfe_proc_com_protocolo_prefixo_e_indentacao() {
    let assinado = validar_completo(&base_rodo(), true, "MDF-e para protocolar");
    let lido = parse_mdfe_xml(&assinado).unwrap();
    let digest = lido.signature_digest.unwrap();
    let chave = &lido.access_key;
    let protocolo = format!(
        "<retConsReciMDFe xmlns=\"{MDFE_NAMESPACE}\"><protMDFe versao=\"3.00\"><infProt>\
         <tpAmb>2</tpAmb><verAplic>RS1</verAplic><chMDFe>{chave}</chMDFe>\
         <dhRecbto>2026-06-04T09:31:00-03:00</dhRecbto><nProt>943260000000001</nProt>\
         <digVal>{digest}</digVal><cStat>100</cStat><xMotivo>Autorizado o uso do MDF-e</xMotivo>\
         </infProt></protMDFe></retConsReciMDFe>"
    );
    let proc = attach_mdfe_protocol(&assinado, &protocolo).unwrap();
    let sem_declaracao = proc.split_once("?>").map_or(proc.as_str(), |(_, x)| x);
    let com_prefixo = sem_declaracao
        .replace("</", "\u{1}")
        .replace('<', "<m:")
        .replace('\u{1}', "</m:");
    for xml in [proc.as_str(), &com_prefixo, &proc.replace("><", ">\n<")] {
        let lido = parse_mdfe_xml(xml).unwrap();
        let protocolo = lido.protocol.unwrap();
        assert_eq!(protocolo.n_prot.as_deref(), Some("943260000000001"));
        assert_eq!(protocolo.c_stat, "100");
        assert_eq!(protocolo.dig_val.as_deref(), Some(digest.as_str()));
        assert_eq!(lido.version, "3.00");
        assert_eq!(lido.v_carga, Cents(1_500_000));
        assert_eq!(lido.q_carga, "1200.5000");
    }
}

#[test]
fn leitura_recusa_outro_documento_e_campo_invalido() {
    let xml = build_mdfe_xml(&base_rodo()).unwrap();
    let erro = |de: &str, para: &str| {
        let trocado = xml.replace(de, para);
        assert_ne!(trocado, xml, "{de}");
        parse_mdfe_xml(&trocado).unwrap_err()
    };
    assert!(matches!(
        parse_mdfe_xml("<NFe/>").unwrap_err(),
        FiscalError::WrongDocument(_)
    ));
    assert!(matches!(
        erro("<mod>58</mod>", "<mod>57</mod>"),
        FiscalError::WrongDocument(_)
    ));
    for (de, para, campo) in [
        ("<UFFim>SC</UFFim>", "", "ide/UFFim"),
        ("<tara>8000</tara>", "<tara>x</tara>", "veicTracao/tara"),
        ("<vCarga>15000.00<", "<vCarga>15000.001<", "tot/vCarga"),
        ("Id=\"MDFe", "Id=\"X", "infMDFe/@Id"),
    ] {
        let mensagem = erro(de, para).to_string();
        assert!(mensagem.contains(campo), "{campo}: {mensagem}");
    }
    let outro = xml.replace("rodo>", "outro>");
    let mensagem = parse_mdfe_xml(&outro).unwrap_err().to_string();
    assert!(
        mensagem.contains("modal desconhecido <outro>"),
        "{mensagem}"
    );
}
