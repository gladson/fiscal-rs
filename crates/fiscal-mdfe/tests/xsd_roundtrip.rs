//! Validação ponta a ponta (build + assinatura + XSD oficial MDF-e 3.00).
//!
//! Como `mdfeTiposBasico_v3.00.xsd` declara `<infModal>` com `<xs:any processContents="skip">`,
//! cada teste valida tanto o envelope `<MDFe>` completo contra `mdfe_v3.00.xsd`
//! quanto o elemento interno do modal (`<rodo>`, `<aereo>`, `<aquav>`, `<ferrov>`)
//! contra o respectivo schema oficial do modal.

use fiscal_core::{FiscalDate, FiscalDateTime, FiscalOffset};
use fiscal_crypto::certificate::load_certificate;
use fiscal_mdfe::types::*;
use fiscal_mdfe::{MDFE_NAMESPACE, build_mdfe_xml, sign_mdfe_xml};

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
        }),
        inf_doc: InfDoc {
            inf_mun_descarga: vec![MunDescarga {
                c_mun: "4205407".to_string(),
                x_mun: "Florianopolis".to_string(),
                inf_nfe: vec!["43260312345678000190550010000001231123456780".to_string()],
                inf_cte: vec![],
                inf_mdfe: vec![],
            }],
        },
        tot: Tot {
            q_cte: None,
            q_nfe: Some(1),
            q_mdfe: None,
            v_carga: 15000.0,
            c_unid: "01".to_string(),
            q_carga: 1200.5,
        },
        inf_adic: Some(InfAdic {
            inf_ad_fisco: None,
            inf_cpl: Some("Carga fragil".to_string()),
        }),
        numeric_code: Some("00000001".to_string()),
    }
}

/// Extrai o elemento do modal dentro de `<infModal versaoModal="3.00">...</infModal>`
/// e injeta o namespace oficial do MDF-e para validação direta contra o XSD do modal.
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

fn validar_completo(data: &MdfeBuildData, ctx: &str) -> String {
    let xml = build_mdfe_xml(data).unwrap_or_else(|e| panic!("{ctx}: falha ao gerar XML: {e}"));
    let cert = load_certificate(&test_pfx(), "minhasenha").expect("carregar PFX");
    let signed = sign_mdfe_xml(&xml, &cert.private_key, &cert.certificate).expect("assinar MDF-e");

    if let Err(errs) = fiscal_xsd::schemas::mdfe().validate(&signed) {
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
    let modal_xml = extrair_modal_com_ns(&signed, tag_modal);
    if let Err(errs) = schema_modal.validate(&modal_xml) {
        panic!(
            "{ctx} falhou no XSD do modal <{tag_modal}>:\n{}\nXML modal: {modal_xml}",
            errs.join("\n")
        );
    }

    signed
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
    });

    let signed = validar_completo(&data, "MDF-e Rodoviário com valePed e veicReboque+prop");

    // Garante único <valePed> com dois <disp> e <categCombVeic> ao final.
    assert_eq!(signed.matches("<valePed>").count(), 1);
    assert_eq!(signed.matches("<disp>").count(), 2);
    assert!(signed.contains("<CNPJPg>99888777000166</CNPJPg>"));
    assert!(signed.contains("<CPFPg>12345678909</CPFPg>"));
    assert!(signed.contains("</disp><categCombVeic>06</categCombVeic></valePed>"));

    // Garante que em <veicReboque>, <prop> aparece antes de <tpCar>.
    let reb_start = signed.find("<veicReboque>").unwrap();
    let reb = &signed[reb_start..];
    assert!(reb.find("<prop>").unwrap() < reb.find("<tpCar>").unwrap());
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
    validar_completo(&data, "MDF-e Aéreo");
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
        prt_trans: None,
        tp_nav: Some("1".to_string()),
        inf_term_carreg: vec![TermCarreg {
            c_term_carreg: "12345678".to_string(),
            x_term_carreg: "Terminal A".to_string(),
        }],
        inf_term_descarreg: vec![],
        inf_emb_comb: vec![],
        inf_unid_carga_vazia: vec![],
        inf_unid_transp_vazia: vec![],
        mmsi: Some("123456789".to_string()),
    });
    validar_completo(&data, "MDF-e Aquaviário");
}

#[test]
fn xsd_ferrov() {
    let mut data = base_rodo();
    data.ide.modal = "4".to_string();
    data.modal = Modal::Ferrov(Ferrov {
        trem: Trem {
            x_pref: "TREM01".to_string(),
            dh_trem: None,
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
    validar_completo(&data, "MDF-e Ferroviário");
}

#[test]
fn xsd_emitente_cpf_serie_920_e_validacao_faixa() {
    let mut data = base_rodo();
    data.emit.tax_id = "12345678909".to_string();
    data.ide.serie = 920;

    let signed = validar_completo(&data, "MDF-e emitente CPF série 920");
    assert!(signed.contains("<emit><CPF>12345678909</CPF>"));
    assert!(!signed.contains("<emit><CNPJ>"));

    // Chave de acesso contém o CPF com zero-padding à esquerda para 14 dígitos.
    let id_start = signed.find("Id=\"MDFe").unwrap() + "Id=\"MDFe".len();
    let key = &signed[id_start..id_start + 44];
    assert_eq!(&key[6..20], "00012345678909");

    // Fora da faixa 920..=969 em tpEmis=1 deve falhar.
    data.ide.serie = 1;
    let err = build_mdfe_xml(&data).unwrap_err();
    assert!(err.to_string().contains("920..=969"));

    // No Regime Especial NFF (tpEmis=3), emitente CPF aceita série fora de 920..=969.
    data.ide.tp_emis = "3".to_string();
    validar_completo(&data, "MDF-e emitente CPF Regime Especial NFF (tpEmis=3)");
}
