//! Testes de integração: geração de XML MDF-e 3.00 e chave de acesso.

use fiscal_core::xml_builder::access_key::calculate_mod11;
use fiscal_core::{FiscalDate, FiscalDateTime, FiscalOffset};
use fiscal_mdfe::build_mdfe_xml;
use fiscal_mdfe::types::*;

/// MDF-e rodoviário representativo com duas NF-e, um reboque, um condutor,
/// bloco ANTT e informações adicionais. `numeric_code` fixo para determinismo.
fn sample() -> MdfeBuildData {
    let dh = FiscalDateTime::from_local(
        FiscalDate::new(2026, 6, 4).unwrap(),
        9,
        30,
        0,
        0,
        FiscalOffset::west(3).unwrap(),
    )
    .unwrap();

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
            ver_proc: None,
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
                inf_ciot: vec![],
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
                    x_nome: "João da Silva".to_string(),
                    cpf: "12345678909".to_string(),
                }],
                tp_rod: "06".to_string(),
                tp_car: "02".to_string(),
                uf: Some("RS".to_string()),
            },
            veic_reboque: vec![VeicReboque {
                c_int: None,
                placa: "XYZ4E56".to_string(),
                renavam: Some("98765432109".to_string()),
                tara: 5000,
                cap_kg: 30000,
                cap_m3: None,
                prop: None,
                tp_car: "02".to_string(),
                uf: Some("RS".to_string()),
            }],
            cod_ag_porto: None,
            lac_rodo: vec![],
        }),
        inf_doc: InfDoc {
            inf_mun_descarga: vec![MunDescarga::with_nfe_keys(
                "4205407",
                "Florianopolis",
                [
                    "43260312345678000190550010000001231123456780",
                    "43260312345678000190550010000001241123456781",
                ],
            )],
        },
        seg: vec![],
        prod_pred: None,
        tot: Tot {
            q_cte: None,
            q_nfe: Some(2),
            q_mdfe: None,
            v_carga: 15000.0,
            c_unid: "01".to_string(),
            q_carga: 1200.5,
        },
        lacres: vec![],
        aut_xml: vec![],
        inf_adic: Some(InfAdic {
            inf_ad_fisco: None,
            inf_cpl: Some("Carga frágil".to_string()),
        }),
        inf_resp_tec: None,
        inf_solic_nff: None,
        inf_paa: None,
        numeric_code: Some("00000001".to_string()),
    }
}

#[test]
fn builds_well_formed_road_mdfe() {
    let xml = build_mdfe_xml(&sample()).unwrap();

    assert!(xml.starts_with("<MDFe xmlns=\"http://www.portalfiscal.inf.br/mdfe\">"));
    assert!(xml.contains("<infMDFe versao=\"3.00\" Id=\"MDFe"));
    assert!(xml.ends_with("</MDFe>"));

    let pos = |needle: &str| {
        xml.find(needle)
            .unwrap_or_else(|| panic!("missing {needle}"))
    };
    assert!(pos("<ide>") < pos("<emit>"));
    assert!(pos("<emit>") < pos("<infModal"));
    assert!(pos("<infModal") < pos("<infDoc>"));
    assert!(pos("<infDoc>") < pos("<tot>"));
    assert!(pos("<tot>") < pos("<infAdic>"));

    assert!(xml.contains("<mod>58</mod>"));
    assert!(xml.contains("<cMDF>00000001</cMDF>"));
    assert!(xml.contains("<modal>1</modal>"));
    assert!(pos("<cMDF>") < pos("<cDV>"));
    assert!(pos("<cDV>") < pos("<modal>"));

    assert!(xml.contains("<infModal versaoModal=\"3.00\">"));
    assert!(xml.contains("<rodo>"));
    assert!(xml.contains("<RNTRC>12345678</RNTRC>"));
    assert!(xml.contains("<veicTracao>"));
    assert!(xml.contains("<placa>ABC1D23</placa>"));
    assert!(
        xml.contains("<condutor><xNome>João da Silva</xNome><CPF>12345678909</CPF></condutor>")
    );
    assert!(xml.contains("<veicReboque>"));
    assert!(xml.contains("<placa>XYZ4E56</placa>"));

    assert!(xml.contains("<chNFe>43260312345678000190550010000001231123456780</chNFe>"));
    assert!(xml.contains("<chNFe>43260312345678000190550010000001241123456781</chNFe>"));
    assert!(xml.contains("<qNFe>2</qNFe>"));
    assert!(xml.contains("<vCarga>15000.00</vCarga>"));
    assert!(xml.contains("<cUnid>01</cUnid>"));
    assert!(xml.contains("<qCarga>1200.5000</qCarga>"));

    assert!(xml.contains("<infCpl>Carga frágil</infCpl>"));
}

#[test]
fn access_key_embedded_in_id_is_valid() {
    let xml = build_mdfe_xml(&sample()).unwrap();

    let start = xml.find("Id=\"MDFe").unwrap() + "Id=\"MDFe".len();
    let key = &xml[start..start + 44];

    assert_eq!(key.len(), 44);
    assert!(key.bytes().all(|b| b.is_ascii_digit()));

    assert_eq!(&key[0..2], "43");
    assert_eq!(&key[2..6], "2606");
    assert_eq!(&key[6..20], "12345678000190");
    assert_eq!(&key[20..22], "58");
    assert_eq!(&key[22..25], "001");
    assert_eq!(&key[25..34], "000000123");
    assert_eq!(&key[34..35], "1");
    assert_eq!(&key[35..43], "00000001");

    let dv = calculate_mod11(&key[..43]);
    assert_eq!(key.as_bytes()[43] - b'0', dv);
}

#[test]
fn aereo_modal_builds_schema_ordered_block() {
    let mut data = sample();
    data.ide.modal = "2".to_string();
    data.modal = Modal::Aereo(Aereo {
        nac: "PR".to_string(),
        matr: "ABC123".to_string(),
        n_voo: "AB1234".to_string(),
        c_aer_emb: "POA".to_string(),
        c_aer_des: "GRU".to_string(),
        d_voo: "2026-06-04".to_string(),
    });
    let xml = build_mdfe_xml(&data).unwrap();
    assert!(xml.contains("<infModal versaoModal=\"3.00\"><aereo>"));
    assert!(xml.contains(
        "<aereo><nac>PR</nac><matr>ABC123</matr><nVoo>AB1234</nVoo><cAerEmb>POA</cAerEmb><cAerDes>GRU</cAerDes><dVoo>2026-06-04</dVoo></aereo>"
    ));
    assert!(!xml.contains("<rodo>"));
}

#[test]
fn aquav_modal_builds_required_fields_and_optional_groups() {
    let mut data = sample();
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
    let xml = build_mdfe_xml(&data).unwrap();
    assert!(xml.contains("<infModal versaoModal=\"3.00\"><aquav>"));
    assert!(xml.contains(
        "<aquav><irin>1234567890</irin><tpEmb>06</tpEmb><cEmbar>EMB001</cEmbar><xEmbar>Navio Exemplo</xEmbar><nViag>1</nViag><cPrtEmb>BRRIG</cPrtEmb><cPrtDest>BRSSZ</cPrtDest><tpNav>1</tpNav><infTermCarreg><cTermCarreg>12345678</cTermCarreg><xTermCarreg>Terminal A</xTermCarreg></infTermCarreg><MMSI>123456789</MMSI></aquav>"
    ));
}

#[test]
fn ferrov_modal_builds_trem_and_wagons() {
    let mut data = sample();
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
    let xml = build_mdfe_xml(&data).unwrap();
    assert!(xml.contains("<infModal versaoModal=\"3.00\"><ferrov>"));
    assert!(xml.contains(
        "<ferrov><trem><xPref>TREM01</xPref><xOri>POA</xOri><xDest>SPO</xDest><qVag>2</qVag></trem>"
    ));
    assert!(xml.contains(
        "<vag><pesoBC>50.000</pesoBC><pesoR>48.500</pesoR><tpVag>HFE</tpVag><serie>001</serie><nVag>12345</nVag><nSeq>1</nSeq><TU>45.000</TU></vag>"
    ));
    assert!(xml.contains(
        "<vag><pesoBC>60.000</pesoBC><pesoR>59.000</pesoR><serie>002</serie><nVag>12346</nVag><TU>55.000</TU></vag>"
    ));
}

#[test]
fn desserializacao_json_aceita_chaves_simples_e_objetos_completos() {
    let json = serde_json::json!({
        "c_mun": "4205407",
        "x_mun": "Florianopolis",
        "inf_nfe": [
            "43260312345678000190550010000001231123456780",
            {
                "ch_nfe": "43260312345678000190550010000001241123456781",
                "ind_reentrega": "1"
            }
        ],
        "inf_cte": ["43260312345678000190570010000000011000000010"]
    });
    let mun: MunDescarga = serde_json::from_value(json).unwrap();
    assert_eq!(mun.inf_nfe.len(), 2);
    assert_eq!(mun.inf_nfe[0].ind_reentrega, None);
    assert_eq!(mun.inf_nfe[1].ind_reentrega.as_deref(), Some("1"));
    assert_eq!(mun.inf_cte.len(), 1);
}
