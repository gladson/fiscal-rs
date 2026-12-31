//! Ida e volta: emite, lê e emite de novo. As notas somam todos os campos do modelo.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use super::*;
use crate::newtypes::{Cents, IbgeCode, Rate, Rate4};
use crate::tax_ibs_cbs::*;
use crate::tax_is::IsData;
use crate::tax_issqn::IssqnData;
use crate::tax_pis_cofins_ipi::{CofinsStData, PisStData};
use crate::types::*;
use crate::xml_builder::build_from_data;

const CHAVE: &str = "41260304123456000190550010000001231123456780";

fn emitir(nota: &InvoiceBuildData) -> InvoiceXmlResult {
    build_from_data(nota).unwrap()
}

/// A chave, o `cNF`, o `cDV` e o `hashCSRT` mudam a cada emissão.
fn sem_sorteio(emitida: &InvoiceXmlResult) -> String {
    let mut xml = emitida.xml.replace(&emitida.access_key, "CHAVE");
    for tag in ["cNF", "cDV", "hashCSRT", "idCSRT"] {
        if let Some(inicio) = xml.find(&format!("<{tag}>")) {
            let fim = xml.find(&format!("</{tag}>")).unwrap();
            xml.replace_range(inicio..fim + tag.len() + 3, "");
        }
    }
    xml
}

/// Emite, lê, emite de novo e confere que nada mudou. Devolve a nota lida.
fn ida_e_volta(nota: &InvoiceBuildData) -> ParsedNFe {
    let primeira = emitir(nota);
    let lida = parse_nfe_xml(&primeira.xml).unwrap();
    assert_eq!(lida.access_key, primeira.access_key);
    // O CSRT não volta do hash, então a segunda emissão sai sem `idCSRT` e `hashCSRT`.
    let mut comparavel = lida.invoice.clone();
    if let Some(responsavel) = &mut comparavel.tech_responsible {
        responsavel.csrt_id = None;
    }
    let segunda = emitir(&lida.invoice);
    let campos = |emitida| {
        let xml = sem_sorteio(emitida);
        xml.split_inclusive('>')
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    for (i, (antes, depois)) in campos(&primeira).iter().zip(campos(&segunda)).enumerate() {
        assert_eq!(antes, &depois, "trecho {i}");
    }
    assert_eq!(sem_sorteio(&primeira), sem_sorteio(&segunda));
    let relida = parse_nfe_xml(&segunda.xml).unwrap();
    assert_eq!(em_json(&comparavel), em_json(&relida.invoice));
    lida
}

fn em_json(nota: &InvoiceBuildData) -> Value {
    serde_json::to_value(nota).unwrap()
}

fn emitente() -> IssuerData {
    IssuerData::new(
        "12345678000199",
        "123456789",
        "Padaria \"Pão & Cia\" d'Oeste",
        TaxRegime::Normal,
        "PR",
        IbgeCode("4106902".into()),
        "Curitiba",
        "Rua Um",
        "1",
        "Centro",
        "80000000",
    )
}

fn item(numero: u32) -> InvoiceItemData {
    InvoiceItemData::new(
        numero,
        "001",
        "Produto <especial>",
        "84713012",
        "5102",
        "UN",
        2.5,
        Cents(4_000),
        Cents(10_000),
        "00",
        Rate(1800),
        Cents(1_800),
        "01",
        "01",
    )
    .orig("0")
    .icms_mod_bc(3)
    .pis_v_bc(Cents(10_000))
    .pis_p_pis(Rate4(16_500))
    .pis_v_pis(Cents(165))
    .cofins_v_bc(Cents(10_000))
    .cofins_p_cofins(Rate4(76_000))
    .cofins_v_cofins(Cents(760))
}

fn nota(modelo: InvoiceModel, leiaute: SchemaVersion) -> InvoiceBuildData {
    let mut nota: InvoiceBuildData = serde_json::from_value(json!({
        "schemaVersion": leiaute,
        "model": modelo,
        "environment": SefazEnvironment::Production,
        "issuedAt": "2026-12-01T10:00:00-03:00",
        "issuer": emitente(),
        "recipient": RecipientData::new("98765432000198", "Cliente de Teste"),
        "items": [item(1)],
    }))
    .unwrap();
    nota.payments.push(PaymentData::new("01", Cents(10_000)));
    nota
}

fn local(nome: &str) -> LocationData {
    LocationData {
        tax_id: "12345678000199".into(),
        name: Some(nome.into()),
        street: "Rua Dois".into(),
        number: "S/N".into(),
        complement: Some("Fundos".into()),
        district: "Centro".into(),
        city_code: IbgeCode("4106902".into()),
        city_name: "Curitiba".into(),
        state_code: "PR".into(),
        zip_code: Some("80000001".into()),
        c_pais: Some("1058".into()),
        x_pais: Some("Brasil".into()),
        fone: Some("4133330000".into()),
        email: Some("a@b.com".into()),
        ie: Some("123".into()),
    }
}

fn veiculo(placa: &str) -> VehicleData {
    VehicleData {
        plate: placa.into(),
        state_code: "PR".into(),
        rntc: Some("12345".into()),
    }
}

/// Situações do ICMS que a emissão aceita, com todos os campos do item preenchidos.
fn item_com_icms(numero: u32, situacao: &str) -> InvoiceItemData {
    let mut i = item(numero);
    i.icms_cst = situacao.into();
    i.icms_red_bc = Some(Rate(1000));
    i.icms_mod_bc_st = Some(4);
    i.icms_p_mva_st = Some(Rate(4000));
    i.icms_red_bc_st = Some(Rate(500));
    i.icms_v_bc_st = Some(Cents(14_000));
    i.icms_p_icms_st = Some(Rate(1800));
    i.icms_v_icms_st = Some(Cents(720));
    i.icms_v_icms_deson = Some(Cents(100));
    i.icms_mot_des_icms = Some(9);
    i.icms_p_fcp = Some(Rate(200));
    i.icms_v_fcp = Some(Cents(200));
    i.icms_v_bc_fcp = Some(Cents(10_000));
    i.icms_p_fcp_st = Some(Rate(200));
    i.icms_v_fcp_st = Some(Cents(280));
    i.icms_v_bc_fcp_st = Some(Cents(14_000));
    i.icms_p_cred_sn = Some(Rate(125));
    i.icms_v_cred_icms_sn = Some(Cents(125));
    i.icms_v_icms_substituto = Some(Cents(300));
    i.icms_ind_deduz_deson = Some("1".into());
    i
}

fn veic_prod() -> VeicProdData {
    let campos: serde_json::Map<String, Value> = [
        "tpOp",
        "chassi",
        "cCor",
        "xCor",
        "pot",
        "cilin",
        "pesoL",
        "pesoB",
        "nSerie",
        "tpComb",
        "nMotor",
        "cmt",
        "dist",
        "anoMod",
        "anoFab",
        "tpPint",
        "tpVeic",
        "espVeic",
        "vin",
        "condVeic",
        "cMod",
        "cCorDenatran",
        "lota",
        "tpRest",
    ]
    .iter()
    .enumerate()
    .map(|(i, nome)| ((*nome).to_owned(), json!(format!("v{i}"))))
    .collect();
    serde_json::from_value(Value::Object(campos)).unwrap()
}

fn combustivel() -> CombData {
    let texto = |v: &str| Some(v.to_owned());
    CombData {
        c_prod_anp: "210203001".into(),
        desc_anp: "GLP".into(),
        p_glp: texto("60.0000"),
        p_gn_n: texto("20.0000"),
        p_gn_i: texto("20.0000"),
        v_part: texto("1.00"),
        codif: texto("123"),
        q_temp: texto("10.0000"),
        uf_cons: "PR".into(),
        cide: Some(CideData {
            q_bc_prod: "10.0000".into(),
            v_aliq_prod: "0.1000".into(),
            v_cide: "1.00".into(),
        }),
        encerrante: Some(EncerranteData {
            n_bico: "1".into(),
            n_bomba: texto("2"),
            n_tanque: "3".into(),
            v_enc_ini: "1.000".into(),
            v_enc_fin: "2.000".into(),
        }),
        p_bio: texto("12.0000"),
        orig_comb: Some(vec![OrigCombData {
            ind_import: "0".into(),
            c_uf_orig: "41".into(),
            p_orig: "100.0000".into(),
        }]),
    }
}

/// Um item com todos os campos de `prod` que podem ir juntos.
fn item_completo() -> InvoiceItemData {
    let mut i = item_com_icms(1, "70");
    i.c_ean = Some("7891000315507".into());
    i.c_barra = Some("ABC".into());
    i.c_ean_trib = Some("7891000315507".into());
    i.c_barra_trib = Some("DEF".into());
    i.taxable_unit = Some("KG".into());
    i.taxable_quantity = Some(1.25);
    i.taxable_unit_price = Some(Cents(8_000));
    i.nve = vec!["AA0001".into(), "AB0002".into()];
    i.cest = Some("1234567".into());
    i.cest_ind_escala = Some("N".into());
    i.cest_cnpj_fab = Some("12345678000199".into());
    i.c_benef = Some("PR123456".into());
    i.g_cred = vec![GCredData {
        c_cred_presumido: "PR000001".into(),
        p_cred_presumido: Rate4(12_345),
        v_cred_presumido: Some(Cents(123)),
    }];
    i.extipi = Some("01".into());
    i.x_ped = Some("P1".into());
    i.n_item_ped = Some("7".into());
    i.n_fci = Some("B01F70AF-10BF-4B1F-848C-65FF57F616FE".into());
    i.v_frete = Some(Cents(100));
    i.v_seg = Some(Cents(200));
    i.v_desc = Some(Cents(300));
    i.v_outro = Some(Cents(400));
    i.ind_tot = Some(1);
    i.ind_bem_movel_usado = Some(true);
    i.v_tot_trib = Some(Cents(2_000));
    i.ipi_cst = Some("50".into());
    i.ipi_c_enq = Some("999".into());
    i.ipi_v_bc = Some(Cents(10_000));
    i.ipi_p_ipi = Some(Rate(500));
    i.ipi_v_ipi = Some(Cents(500));
    i.ii_v_bc = Some(Cents(10_000));
    i.ii_v_desp_adu = Some(Cents(10));
    i.ii_v_ii = Some(Cents(1_000));
    i.ii_v_iof = Some(Cents(5));
    i.rastro = Some(vec![RastroData {
        n_lote: "L1".into(),
        q_lote: 10.5,
        d_fab: "2026-01-01".into(),
        d_val: "2027-01-01".into(),
        c_agreg: Some("1".into()),
    }]);
    i.veic_prod = Some(veic_prod());
    i.comb = Some(combustivel());
    i.di = Some(vec![DiData {
        n_di: "1".into(),
        d_di: "2026-01-01".into(),
        x_loc_desemb: "Santos".into(),
        uf_desemb: "SP".into(),
        d_desemb: "2026-01-02".into(),
        tp_via_transp: "1".into(),
        v_afrmm: Some(Cents(10)),
        tp_intermedio: "3".into(),
        cnpj: Some("12345678000199".into()),
        cpf: None,
        uf_terceiro: Some("SP".into()),
        c_exportador: "E1".into(),
        adi: vec![AdiData {
            n_adicao: Some("1".into()),
            n_seq_adic: "1".into(),
            c_fabricante: "F1".into(),
            v_desc_di: Some(Cents(1)),
            n_draw: Some("12345678901".into()),
        }],
    }]);
    i.det_export = Some(vec![DetExportData {
        n_draw: Some("12345678901".into()),
        n_re: Some("123456789012".into()),
        ch_nfe: Some(CHAVE.into()),
        q_export: Some(1.5),
    }]);
    i.imposto_devol = Some(ImpostoDevolData {
        p_devol: Rate(5000),
        v_ipi_devol: Cents(250),
    });
    i.inf_ad_prod = Some("Observação do item".into());
    let observacao = |x: &str| {
        Some(ObsField {
            x_campo: x.into(),
            x_texto: "texto".into(),
        })
    };
    i.obs_item = Some(ObsItemData {
        obs_cont: observacao("cont"),
        obs_fisco: observacao("fisco"),
    });
    i.dfe_referenciado = Some(DFeReferenciadoData {
        chave_acesso: CHAVE.into(),
        n_item: Some("1".into()),
        ind_ref_perda: None,
    });
    i
}

/// Itens que cobrem o que não cabe em [`item_completo`].
fn demais_itens() -> Vec<InvoiceItemData> {
    let mut remedio = item_com_icms(2, "20");
    remedio.bem_capital_usado = Some(BemCapitalUsado::Venda);
    remedio.med = Some(MedData {
        c_prod_anvisa: Some("ISENTO".into()),
        x_motivo_isencao: Some("RDC".into()),
        v_pmc: Cents(1_000),
    });
    let mut arma = item_com_icms(3, "60");
    arma.bem_capital_usado = Some(BemCapitalUsado::Revenda);
    arma.arma = Some(vec![ArmaData {
        tp_arma: "0".into(),
        n_serie: "1".into(),
        n_cano: "2".into(),
        descr: "Arma".into(),
    }]);
    let mut papel = item_com_icms(4, "40");
    papel.n_recopi = Some("20260101000000000001".into());
    papel.ipi_cst = Some("50".into());
    papel.ipi_q_unid = Some(15_000);
    papel.ipi_v_unid = Some(20_000);
    papel.ipi_v_ipi = Some(Cents(300));
    papel.di = Some(vec![DiData {
        n_di: "1".into(),
        d_di: "2026-01-01".into(),
        x_loc_desemb: "Santos".into(),
        uf_desemb: "SP".into(),
        d_desemb: "2026-01-02".into(),
        tp_via_transp: "1".into(),
        v_afrmm: None,
        tp_intermedio: "3".into(),
        cnpj: None,
        cpf: Some("12345678909".into()),
        uf_terceiro: None,
        c_exportador: "E1".into(),
        adi: vec![],
    }]);
    let mut por_unidade = item(5);
    for (cst, quantidade, aliquota) in [
        (
            &mut por_unidade.pis_cst,
            &mut por_unidade.pis_q_bc_prod,
            &mut por_unidade.pis_v_aliq_prod,
        ),
        (
            &mut por_unidade.cofins_cst,
            &mut por_unidade.cofins_q_bc_prod,
            &mut por_unidade.cofins_v_aliq_prod,
        ),
    ] {
        *cst = "03".into();
        *quantidade = Some(100_000);
        *aliquota = Some(1_234);
    }
    let mut servico = item(6);
    servico.issqn = Some(IssqnData {
        v_bc: 10_000,
        v_aliq: 500,
        v_issqn: 500,
        c_mun_fg: "4106902".into(),
        c_list_serv: "14.01".into(),
        v_deducao: Some(1),
        v_outro: Some(2),
        v_desc_incond: Some(3),
        v_desc_cond: Some(4),
        v_iss_ret: Some(5),
        ind_iss: Some("1".into()),
        c_servico: Some("1401".into()),
        c_mun: Some("4106902".into()),
        c_pais: Some("1058".into()),
        n_processo: Some("9".into()),
        ind_incentivo: Some("2".into()),
    });
    // Com `PISST` e `COFINSST` a emissão não escreve `PIS` e `COFINS`.
    let so_st = |numero| {
        let mut i = item(numero);
        i.pis_v_pis = None;
        i.cofins_v_cofins = None;
        i
    };
    let mut st = so_st(7);
    st.pis_st = Some(PisStData {
        v_bc: Some(Cents(10_000)),
        p_pis: Some(Rate4(16_500)),
        q_bc_prod: None,
        v_aliq_prod: None,
        v_pis: Cents(165),
        ind_soma_pis_st: Some(1),
    });
    st.cofins_st = Some(CofinsStData {
        v_bc: Some(Cents(10_000)),
        p_cofins: Some(Rate4(76_000)),
        q_bc_prod: None,
        v_aliq_prod: None,
        v_cofins: Cents(760),
        ind_soma_cofins_st: Some(1),
    });
    let mut st_por_unidade = so_st(8);
    st_por_unidade.pis_st = Some(PisStData {
        v_bc: None,
        p_pis: None,
        q_bc_prod: Some(100_000),
        v_aliq_prod: Some(1_000),
        v_pis: Cents(100),
        ind_soma_pis_st: Some(0),
    });
    st_por_unidade.cofins_st = Some(CofinsStData {
        v_bc: None,
        p_cofins: None,
        q_bc_prod: Some(100_000),
        v_aliq_prod: Some(1_000),
        v_cofins: Cents(100),
        ind_soma_cofins_st: Some(0),
    });
    vec![
        remedio,
        arma,
        papel,
        por_unidade,
        servico,
        st,
        st_por_unidade,
    ]
}

fn referencias() -> Vec<ReferenceDoc> {
    let texto = str::to_owned;
    vec![
        ReferenceDoc::Nfe {
            access_key: texto(CHAVE),
        },
        ReferenceDoc::NfeSig {
            access_key: texto(CHAVE),
        },
        ReferenceDoc::Nf {
            state_code: IbgeCode("41".into()),
            year_month: texto("2601"),
            tax_id: texto("12345678000199"),
            model: texto("01"),
            series: texto("1"),
            number: texto("2"),
        },
        ReferenceDoc::Nfp {
            state_code: IbgeCode("41".into()),
            year_month: texto("2601"),
            tax_id: texto("12345678909"),
            ie: texto("ISENTO"),
            model: texto("04"),
            series: texto("1"),
            number: texto("2"),
        },
        ReferenceDoc::Cte {
            access_key: texto(CHAVE),
        },
        ReferenceDoc::Ecf {
            model: texto("2D"),
            ecf_number: texto("1"),
            coo_number: texto("2"),
        },
    ]
}

fn transporte() -> TransportData {
    TransportData {
        freight_mode: "0".into(),
        carrier: Some(CarrierData {
            tax_id: Some("12345678000199".into()),
            name: Some("Transportes".into()),
            state_tax_id: Some("1".into()),
            state_code: Some("PR".into()),
            address: Some("Rua".into()),
            municipality: Some("Curitiba".into()),
        }),
        vehicle: Some(veiculo("ABC1D23")),
        trailers: Some(vec![veiculo("AAA0001"), veiculo("AAA0002")]),
        volumes: Some(vec![VolumeData {
            quantity: Some(3),
            species: Some("CX".into()),
            brand: Some("M".into()),
            number: Some("1".into()),
            net_weight: Some(1.125),
            gross_weight: Some(2.0),
            seals: Some(vec!["L1".into(), "L2".into()]),
        }]),
        retained_icms: Some(RetainedIcmsTransp {
            v_serv: Cents(1),
            v_bc_ret: Cents(2),
            p_icms_ret: Rate(300),
            v_icms_ret: Cents(4),
            cfop: "5351".into(),
            city_code: IbgeCode("4106902".into()),
        }),
        vagao: None,
        balsa: None,
    }
}

fn pagamentos(nota: &mut InvoiceBuildData) {
    let texto = |v: &str| Some(v.to_owned());
    nota.payments = vec![
        PaymentData::new("01", Cents(1_000)),
        PaymentData {
            method: "99".into(),
            amount: Cents(20_000),
            ind_pag: texto("0"),
            x_pag: texto("Vale"),
            d_pag: texto("2026-12-01"),
            cnpj_pag: texto("12345678000199"),
            uf_pag: texto("PR"),
        },
    ];
    nota.payment_card_details = Some(vec![
        PaymentCardDetail {
            integ_type: None,
            card_tax_id: None,
            card_brand: None,
            auth_code: None,
            cnpj_receb: None,
            id_term_pag: None,
        },
        PaymentCardDetail {
            integ_type: texto("1"),
            card_tax_id: texto("12345678000199"),
            card_brand: texto("01"),
            auth_code: texto("A1"),
            cnpj_receb: texto("12345678000199"),
            id_term_pag: texto("T1"),
        },
    ]);
    nota.change_amount = Some(Cents(550));
}

fn cobranca() -> BillingData {
    let parcela = |n: &str| Installment {
        number: n.into(),
        due_date: "2027-01-10".into(),
        value: Cents(5_000),
    };
    BillingData {
        invoice: Some(BillingInvoice {
            number: "F1".into(),
            original_value: Cents(10_100),
            discount_value: Some(Cents(100)),
            net_value: Cents(10_000),
        }),
        installments: Some(vec![parcela("001"), parcela("002")]),
    }
}

fn informacoes() -> AdditionalInfo {
    let observacao = |c: &str| {
        Some(vec![FieldText {
            field: c.into(),
            text: "a < b".into(),
        }])
    };
    AdditionalInfo {
        taxpayer_note: Some("Observação; com ponto e vírgula".into()),
        tax_authority_note: Some("Fisco".into()),
        contributor_obs: observacao("C"),
        fiscal_obs: observacao("F"),
        process_refs: Some(vec![ProcessRef {
            number: "1".into(),
            origin: "0".into(),
            tp_ato: Some("08".into()),
        }]),
    }
}

/// NF-e do leiaute PL_009 com todos os grupos clássicos.
fn nota_classica() -> InvoiceBuildData {
    let texto = |v: &str| Some(v.to_owned());
    let mut n = nota(InvoiceModel::Nfe, SchemaVersion::PL009);
    n.series = 12;
    n.number = 345;
    n.issuer.trade_name = texto("Fantasia");
    n.issuer.address_complement = texto("Loja");
    n.issuer.phone = texto("4133330000");
    n.issuer.iest = texto("1");
    n.issuer.im = texto("2");
    n.issuer.cnae = texto("4721102");
    n.recipient = Some(RecipientData {
        tax_id: "98765432000198".into(),
        name: "Cliente".into(),
        state_code: texto("SP"),
        state_tax_id: texto("110042490114"),
        street: texto("Rua Três"),
        street_number: texto("3"),
        district: texto("Sé"),
        city_code: Some(IbgeCode("3550308".into())),
        city_name: texto("São Paulo"),
        zip_code: texto("01001000"),
        complement: texto("Sala 1"),
        phone: texto("1133330000"),
        email: texto("c@d.com"),
        isuf: texto("12345678"),
        im: texto("5"),
        ind_ie_dest: texto("1"),
        country_code: texto("1058"),
        country_name: texto("Brasil"),
        c_cib_obra: None,
        id_adicional: None,
    });
    n.items = std::iter::once(item_completo())
        .chain(demais_itens())
        .collect();
    n.exit_at = Some("2026-12-01T11:00:00-03:00".parse().unwrap());
    n.operation_type = Some(0);
    n.purpose_code = Some(4);
    n.destination_indicator = texto("2");
    n.intermediary_indicator = texto("1");
    n.emission_process = texto("3");
    n.consumer_type = texto("1");
    n.buyer_presence = texto("2");
    n.print_format = texto("2");
    n.ver_proc = texto("teste 1");
    n.references = Some(referencias());
    n.transport = Some(transporte());
    n.billing = Some(cobranca());
    n.withdrawal = Some(local("Retirada"));
    n.delivery = Some(local("Entrega"));
    n.authorized_xml = Some(vec![
        AuthorizedXml::new("12345678909"),
        AuthorizedXml::new("12345678000199"),
    ]);
    n.additional_info = Some(informacoes());
    n.intermediary = Some(IntermediaryData {
        tax_id: "12345678000199".into(),
        id_cad_int_tran: texto("abc"),
    });
    n.ret_trib = Some(RetTribData {
        v_ret_pis: Some(Cents(1)),
        v_ret_cofins: Some(Cents(2)),
        v_ret_csll: Some(Cents(3)),
        v_bc_irrf: Some(Cents(4)),
        v_irrf: Some(Cents(5)),
        v_bc_ret_prev: Some(Cents(6)),
        v_ret_prev: Some(Cents(7)),
    });
    n.tech_responsible = Some(TechResponsibleData {
        tax_id: "12345678000199".into(),
        contact: "Suporte".into(),
        email: "s@t.com".into(),
        phone: texto("4133330000"),
        csrt: texto("SEGREDO"),
        csrt_id: texto("01"),
    });
    n.purchase = Some(PurchaseData {
        order_number: texto("P"),
        contract_number: texto("C"),
        purchase_note: texto("E"),
    });
    n.export = Some(ExportData {
        exit_state: "PR".into(),
        export_location: "Paranaguá".into(),
        dispatch_location: texto("Porto"),
    });
    n.issqn_tot = Some(IssqnTotData {
        v_serv: Some(Cents(1)),
        v_bc: Some(Cents(2)),
        v_iss: Some(Cents(3)),
        v_pis: Some(Cents(4)),
        v_cofins: Some(Cents(5)),
        d_compet: "2026-12-01".into(),
        v_deducao: Some(Cents(6)),
        v_outro: Some(Cents(7)),
        v_desc_incond: Some(Cents(8)),
        v_desc_cond: Some(Cents(9)),
        v_iss_ret: Some(Cents(10)),
        c_reg_trib: texto("1"),
    });
    n.cana = Some(CanaData {
        safra: "2025/2026".into(),
        referencia: "12/2026".into(),
        for_dia: vec![
            ForDiaData {
                dia: 1,
                qtde: Cents(1_050),
            },
            ForDiaData {
                dia: 2,
                qtde: Cents(2_000),
            },
        ],
        q_tot_mes: Cents(3_050),
        q_tot_ant: Cents(1),
        q_tot_ger: Cents(3_051),
        deducoes: Some(vec![DeducData {
            x_ded: "D".into(),
            v_ded: Cents(3),
        }]),
        v_for: Cents(100),
        v_tot_ded: Cents(3),
        v_liq_for: Cents(97),
    });
    pagamentos(&mut n);
    n
}

fn ibs_cbs_ad_valorem() -> IbsCbsData {
    let diferido = || {
        Some(GDifData {
            p_dif: "10.0000".into(),
            v_dif: "0.01".into(),
        })
    };
    let devolvido = || {
        Some(GDevTribData {
            p_dev_trib: Some("20.0000".into()),
            v_dev_trib: "0.02".into(),
        })
    };
    let reduzido = || {
        Some(GRedData {
            p_red_aliq: "60.0000".into(),
            p_aliq_efet: "0.0400".into(),
        })
    };
    let mut d = IbsCbsData::new("000", "000001");
    d.ind_doacao = true;
    d.g_ibs_cbs = Some(GIbsCbsData {
        v_bc: "100.00".into(),
        g_red_bc: Some(GRedBcData {
            v_red_bc_ibs: Some("1.00".into()),
            v_red_bc_cbs: Some("2.00".into()),
        }),
        g_ibs_uf: GIbsUfData {
            p_ibs_uf: "0.1000".into(),
            g_dif: diferido(),
            g_dev_trib: devolvido(),
            g_red: reduzido(),
            v_ibs_uf: "0.10".into(),
        },
        g_ibs_mun: GIbsMunData {
            p_ibs_mun: "0.0000".into(),
            g_dif: diferido(),
            g_dev_trib: devolvido(),
            g_red: reduzido(),
            v_ibs_mun: "0.00".into(),
        },
        v_ibs: Some("0.10".into()),
        g_cbs: GCbsData {
            p_cbs: "0.9000".into(),
            ind_transicao_408: true,
            g_dif: diferido(),
            g_dev_trib: devolvido(),
            g_red: reduzido(),
            g_alc_zfm_cbs: Some(GAlcZfmCbsData {
                tp_alc_zfm_cbs: "1".into(),
                n_proc_suframa: Some("12345678".into()),
                p_aliq_efet_reg_cbs: "0.9000".into(),
                v_trib_reg_cbs: "0.90".into(),
            }),
            v_cbs: "0.90".into(),
        },
    });
    d.g_trib_regular = Some(GTribRegularData {
        cst_reg: "000".into(),
        c_class_trib_reg: "000001".into(),
        p_aliq_efet_reg_ibs_uf: "0.1000".into(),
        v_trib_reg_ibs_uf: "0.10".into(),
        p_aliq_efet_reg_ibs_mun: "0.0000".into(),
        v_trib_reg_ibs_mun: "0.00".into(),
        p_aliq_efet_reg_cbs: "0.9000".into(),
        v_trib_reg_cbs: "0.90".into(),
    });
    d.g_trib_compra_gov = Some(GTribCompraGovData {
        p_aliq_ibs_uf: "0.1000".into(),
        v_trib_ibs_uf: "0.10".into(),
        p_aliq_ibs_mun: "0.0000".into(),
        v_trib_ibs_mun: "0.00".into(),
        p_aliq_cbs: "0.9000".into(),
        v_trib_cbs: "0.90".into(),
    });
    let credito = |suspenso: bool| {
        Some(GIbsCredPresData {
            p_cred_pres: "1.0000".into(),
            v_cred_pres: (!suspenso).then(|| "1.00".into()),
            v_cred_pres_cond_sus: suspenso.then(|| "1.00".into()),
        })
    };
    d.g_cred_pres_oper = Some(GCredPresOperData {
        v_bc_cred_pres: "100.00".into(),
        c_cred_pres: "01".into(),
        x_dec_pag: Some(DECLARACAO_PAGAMENTO.into()),
        g_ibs_cred_pres: credito(false),
        g_cbs_cred_pres: credito(true),
    });
    d
}

fn ibs_cbs_monofasico() -> IbsCbsData {
    let v = |t: &str| t.to_owned();
    let mut d = IbsCbsData::new("620", "620001");
    d.g_ibs_cbs_mono = Some(GIbsCbsMonoData {
        g_mono_padrao: Some(GMonoPadraoData {
            q_bc_mono: v("1.0000"),
            ad_rem_ibs: v("0.1000"),
            ad_rem_cbs: v("0.2000"),
            v_ibs_mono: v("0.10"),
            v_cbs_mono: v("0.20"),
        }),
        g_mono_reten: Some(GMonoRetenData {
            q_bc_mono_reten: v("2.0000"),
            ad_rem_ibs_reten: v("0.3000"),
            v_ibs_mono_reten: v("0.30"),
            ad_rem_cbs_reten: v("0.4000"),
            v_cbs_mono_reten: v("0.40"),
        }),
        g_mono_ret: Some(GMonoRetData {
            q_bc_mono_ret: v("3.0000"),
            ad_rem_ibs_ret: v("0.5000"),
            v_ibs_mono_ret: v("0.50"),
            ad_rem_cbs_ret: v("0.6000"),
            v_cbs_mono_ret: v("0.60"),
        }),
        g_mono_dif: Some(GMonoDifData {
            p_dif_ibs: v("1.0000"),
            v_ibs_mono_dif: v("0.01"),
            p_dif_cbs: v("2.0000"),
            v_cbs_mono_dif: v("0.02"),
        }),
        v_tot_ibs_mono_item: v("0.09"),
        v_tot_cbs_mono_item: v("0.18"),
    });
    d
}

fn ibs_cbs_especial() -> IbsCbsData {
    let v = |t: &str| t.to_owned();
    let mut d = IbsCbsData::new("800", "800001");
    d.g_transf_cred = Some(GTransfCredData {
        compet_apur: Some(v("2026-12")),
        v_ibs: v("1.00"),
        v_cbs: v("2.00"),
    });
    d.g_cred_pres_ibs_zfm = Some(GCredPresIbsZfmData {
        compet_apur: Some(v("2026-12")),
        tp_cred_pres_ibs_zfm: v("1"),
        v_cred_pres_ibs_zfm: v("3.00"),
    });
    d.g_estorno_cred = Some(GEstornoCredData {
        v_ibs_est_cred: v("6.00"),
        v_cbs_est_cred: v("7.00"),
        d_perda: Some(v("2026-12-01")),
    });
    d.g_trib_sn = Some(
        GTribSnData::new(GTributoSnData::new("0.60", "6.00"))
            .g_ibs_sn(GTributoSnData::new("0.10", "1.00")),
    );
    d
}

fn ibs_cbs_de_ajuste() -> IbsCbsData {
    let v = |t: &str| t.to_owned();
    let mut d = IbsCbsData::new("811", "811001");
    d.g_ajuste_compet = Some(GAjusteCompetData {
        compet_apur: v("2026-11"),
        v_ibs: v("4.00"),
        v_cbs: v("5.00"),
    });
    d
}

/// Todos os campos de `IBSCBSTot`, cada um com um valor próprio.
fn ibs_cbs_total() -> IbsCbsTotData {
    let vazio = serde_json::to_value(IbsCbsTotData::new("0.99")).unwrap();
    let campos = vazio.as_object().unwrap().iter().enumerate();
    let cheio: serde_json::Map<_, _> = campos
        .map(|(i, (nome, _))| (nome.clone(), json!(format!("{i}.00"))))
        .collect();
    serde_json::from_value(Value::Object(cheio)).unwrap()
}

/// NF-e do leiaute PL_010 com os grupos da reforma.
fn nota_da_reforma() -> InvoiceBuildData {
    let texto = |v: &str| Some(v.to_owned());
    let mut n = nota(InvoiceModel::Nfe, SchemaVersion::PL010);
    n.issuer = n
        .issuer
        .tp_regime_ibs_cbs("4")
        .isuf_emit("123456789")
        .id_adicional("12345678909")
        .c_ind_op_cn("4");
    let destino = n.recipient.as_mut().unwrap();
    destino.c_cib_obra = texto("123456789012");
    destino.id_adicional = texto("12345678000199");
    n.tp_nf_debito = texto("06");
    n.tp_nf_credito = texto("01");
    n.c_ind_op = texto("010101");
    n.compra_gov = Some(CompraGovData {
        tp_ente_gov: "1".into(),
        p_redutor: "10.0000".into(),
        tp_oper_gov: "1".into(),
        ref_dfe_ant: vec![CHAVE.into()],
    });
    n.pag_antecipado = Some(PagAntecipadoData::new(vec![CHAVE.into(), CHAVE.into()]));
    n.agropecuario = Some(AgropecuarioData::Guia(AgropecuarioGuiaData {
        tp_guia: "1".into(),
        uf_guia: texto("PR"),
        serie_guia: texto("A"),
        n_guia: "123".into(),
    }));
    n.pgto_vinc = vec![PgtoVincData::new("E1", "17", "12345678000199", "12345678")];
    n.is_tot = Some(IsTotData::new("1.00"));
    n.ibs_cbs_tot = Some(ibs_cbs_total());
    n.v_nf_tot_override = Some(Cents(12_345));

    let mut primeiro = item(1).ibs_cbs(ibs_cbs_ad_valorem());
    primeiro.is_data = Some(IsData {
        cst_is: "000".into(),
        c_class_trib_is: "000001".into(),
        v_bc_is: texto("100.00"),
        p_is: texto("1.0000"),
        p_is_espec: texto("0.5000"),
        u_trib: texto("UN"),
        q_trib: texto("1.0000"),
        v_is: "1.00".into(),
    });
    primeiro.tp_cred_pres_ibs_zfm = texto("1");
    primeiro.v_item = Some(Cents(10_100));
    primeiro.n_dpi = texto("202600000000017");
    primeiro.valor_liquido = Some(ValorLiquidoData::new("36.1234567891", Cents(9_000)));
    primeiro.c_ativ_sn = texto("01");
    primeiro.ident_prod =
        Some(IdentProdData::new("99", vec!["AB".into(), "CD".into()]).ind_automotor(true));
    primeiro.dfe_referenciado = Some(
        DFeReferenciadoData::new(CHAVE)
            .n_item("1")
            .ind_ref_perda("1"),
    );
    primeiro.dfe_referenciados = vec![
        DFeReferenciadoData::new(CHAVE)
            .n_item("2")
            .ind_ref_perda("3"),
    ];
    primeiro.pag_antecipado = Some(PagAntecipadoData::new(vec![CHAVE.into(), CHAVE.into()]));
    let mut segundo = item(2).ibs_cbs(ibs_cbs_monofasico());
    segundo.v_icms_previsto = Some(Cents(1_800));
    let terceiro = item(3).ibs_cbs(ibs_cbs_especial()).so_ibs_cbs(true);
    let mut ajuste = ibs_cbs_de_ajuste();
    ajuste.g_cred_pres_oper = primeiro
        .ibs_cbs
        .as_ref()
        .and_then(|d| d.g_cred_pres_oper.clone())
        .map(|mut credito| {
            std::mem::swap(&mut credito.g_ibs_cred_pres, &mut credito.g_cbs_cred_pres);
            credito
        });
    let quarto = item(4).ibs_cbs(ajuste);
    n.items = vec![primeiro, segundo, terceiro, quarto];
    n
}

/// NFC-e de homologação em contingência, sem destinatário e com aviso em `infCpl`.
fn nfce_em_contingencia() -> InvoiceBuildData {
    let mut n = nota(InvoiceModel::Nfce, SchemaVersion::PL009);
    n.environment = SefazEnvironment::Homologation;
    n.emission_type = EmissionType::Offline;
    n.contingency = Some(ContingencyData {
        contingency_type: ContingencyType::Offline,
        reason: "Sem internet no caixa".into(),
        at: "2026-12-01T09:00:00-03:00".parse().unwrap(),
    });
    n.recipient = None;
    n.issuer.tax_regime = TaxRegime::SimplesNacional;
    let com_base = item_com_icms(2, "900").icms_v_bc(Cents(8_000));
    n.items = vec![item_com_icms(1, "500"), com_base];
    n
}

#[test]
fn nfe_classica_vai_e_volta() {
    let lida = ida_e_volta(&nota_classica());
    assert_eq!(lida.invoice.items.len(), 8);
    assert_eq!(lida.invoice.schema_version, SchemaVersion::PL009);
    assert_eq!(lida.version, "4.00");
    assert_eq!(lida.c_mun_fg, "4106902");
    assert!(lida.hash_csrt.is_some());
    assert_eq!(
        lida.invoice.issuer.company_name,
        "Padaria \"Pão & Cia\" d'Oeste"
    );
    assert_eq!(lida.totals.v_ret_ausente(), None);
    let detalhe = &lida.item_details[0];
    assert_eq!(detalhe.q_com, "2.5000");
    assert_eq!(detalhe.v_un_com, "40.0000000000");
    assert_eq!(detalhe.icms_group.as_deref(), Some("ICMS70"));
    assert_eq!(detalhe.icms_field("vBC"), Some("100.00"));
}

impl ParsedTotals {
    /// Campo que a nota clássica não informa: ausência não vira zero.
    fn v_ret_ausente(&self) -> Option<Cents> {
        self.q_bc_mono_ret
    }
}

#[test]
fn nfe_da_reforma_vai_e_volta() {
    let original = nota_da_reforma();
    let lida = ida_e_volta(&original);
    assert_eq!(lida.invoice.schema_version, SchemaVersion::PL010);
    let json = |v: &Option<IbsCbsTotData>| serde_json::to_value(v).unwrap();
    assert_eq!(json(&lida.invoice.ibs_cbs_tot), json(&original.ibs_cbs_tot));
    assert_eq!(lida.invoice.v_nf_tot_override, Some(Cents(12_345)));
    assert!(lida.invoice.items[2].so_ibs_cbs);
    assert!(!lida.invoice.items[0].so_ibs_cbs);
}

#[test]
fn nfce_em_contingencia_vai_e_volta() {
    let lida = ida_e_volta(&nfce_em_contingencia());
    assert_eq!(lida.invoice.model, InvoiceModel::Nfce);
    assert!(lida.invoice.recipient.is_none());
    // O aviso que a emissão acrescenta não vira observação do contribuinte.
    assert!(lida.invoice.additional_info.is_none());
    let mut com_nota = nfce_em_contingencia();
    com_nota.additional_info = Some(AdditionalInfo::new().taxpayer_note("Obrigado"));
    let lida = ida_e_volta(&com_nota);
    let nota = lida.invoice.additional_info.unwrap().taxpayer_note;
    assert_eq!(nota.as_deref(), Some("Obrigado"));
}

#[test]
fn todas_as_situacoes_do_icms_vao_e_voltam() {
    let normal = [
        "00", "10", "20", "30", "40", "41", "50", "51", "60", "70", "90",
    ];
    let simples = [
        "101", "102", "103", "201", "202", "203", "300", "400", "500", "900",
    ];
    for (regime, situacoes) in [
        (TaxRegime::Normal, &normal[..]),
        (TaxRegime::SimplesNacional, &simples[..]),
    ] {
        for situacao in situacoes {
            let mut n = nota(InvoiceModel::Nfe, SchemaVersion::PL009);
            n.issuer.tax_regime = regime;
            n.items = vec![item_com_icms(1, situacao)];
            let lida = ida_e_volta(&n);
            assert_eq!(lida.invoice.items[0].icms_cst, *situacao);
        }
    }
}

#[test]
fn base_do_icms_so_e_preenchida_quando_difere_do_produto() {
    for situacao in ["00", "10", "20", "51", "70", "90", "900"] {
        for (base, esperada) in [
            (None, None),
            (Some(Cents(10_000)), None),
            (Some(Cents(8_000)), Some(Cents(8_000))),
            (Some(Cents(0)), Some(Cents(0))),
        ] {
            let mut n = nota(InvoiceModel::Nfe, SchemaVersion::PL009);
            if situacao == "900" {
                n.issuer.tax_regime = TaxRegime::SimplesNacional;
            }
            n.items = vec![item_com_icms(1, situacao)];
            n.items[0].icms_v_bc = base;
            let lida = ida_e_volta(&n);
            assert_eq!(lida.invoice.items[0].icms_v_bc, esperada, "{situacao}");
            assert_eq!(lida.totals.v_bc, Some(base.unwrap_or(Cents(10_000))));
        }
    }
}

#[test]
fn variantes_que_nao_cabem_na_mesma_nota() {
    let mut n = nota(InvoiceModel::Nfe, SchemaVersion::PL010);
    n.agropecuario = Some(AgropecuarioData::Defensivos(vec![
        AgropecuarioDefensivoData {
            n_receituario: "1".into(),
            cpf_resp_tec: "12345678909".into(),
        };
        2
    ]));
    let mut transporte = TransportData::new("9");
    transporte.vagao = Some("V1".into());
    n.transport = Some(transporte);
    n.recipient = Some(RecipientData::new("EX123", "Foreign Buyer"));
    let lida = ida_e_volta(&n);
    assert_eq!(lida.invoice.recipient.unwrap().tax_id, "EX123");

    let mut n = nota(InvoiceModel::Nfe, SchemaVersion::PL009);
    let mut transporte = TransportData::new("9");
    transporte.balsa = Some("B1".into());
    n.transport = Some(transporte);
    n.payments.clear();
    let lida = ida_e_volta(&n);
    assert_eq!(lida.invoice.payments[0].method, "90");

    // `IBSCBSTot` sem `vNFTot`.
    let mut n = nota(InvoiceModel::Nfe, SchemaVersion::PL010);
    n.ibs_cbs_tot = Some(IbsCbsTotData::new("1.00"));
    n.v_nf_tot_override = Some(Cents(0));
    ida_e_volta(&n);
}

/// Caminhos do JSON com valor em alguma das notas (`true`) ou em nenhuma (`false`).
fn coletar(
    valor: &Value,
    caminho: &str,
    cheios: &mut BTreeSet<String>,
    vistos: &mut BTreeSet<String>,
) {
    match valor {
        Value::Object(campos) => {
            for (nome, v) in campos {
                coletar(v, &format!("{caminho}/{nome}"), cheios, vistos);
            }
        }
        Value::Array(lista) if !lista.is_empty() => {
            for v in lista {
                coletar(v, caminho, cheios, vistos);
            }
        }
        _ => {
            vistos.insert(caminho.to_owned());
            let vazio = valor.is_null() || valor.as_array().is_some();
            if !vazio {
                cheios.insert(caminho.to_owned());
            }
        }
    }
}

/// Garante que as notas de teste preenchem o modelo inteiro. Um campo novo em
/// `InvoiceBuildData` que a leitura ignore aparece aqui.
#[test]
fn nenhum_campo_do_modelo_fica_sem_leitura() {
    let mut cheios = BTreeSet::new();
    let mut vistos = BTreeSet::new();
    for nota in [nota_classica(), nota_da_reforma(), nfce_em_contingencia()] {
        let lida = parse_nfe_xml(&emitir(&nota).xml).unwrap();
        coletar(&em_json(&lida.invoice), "", &mut cheios, &mut vistos);
    }
    let faltam: Vec<_> = vistos
        .difference(&cheios)
        .filter(|c| {
            !cheios
                .iter()
                .any(|cheio| cheio.starts_with(&format!("{c}/")))
        })
        .collect();
    // O CSRT é segredo e só o hash dele vai no XML. `vagao` e `balsa` têm teste próprio.
    let esperado = [
        "/techResponsible/csrt",
        "/transport/balsa",
        "/transport/vagao",
    ];
    assert_eq!(faltam, esperado);
}

fn com_protocolo(nfe: &str, chave: &str, extra: &str) -> String {
    let nfe = nfe.split_once("?>").unwrap().1;
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <nfeProc xmlns=\"http://www.portalfiscal.inf.br/nfe\" versao=\"4.00\">{nfe}\
         <protNFe versao=\"4.00\"><infProt><tpAmb>1</tpAmb><verAplic>PR-v4</verAplic>\
         <chNFe>{chave}</chNFe><dhRecbto>2026-12-01T10:00:05-03:00</dhRecbto>\
         <nProt>141260000000001</nProt><digVal>QUJD\n</digVal><cStat>100</cStat>\
         <xMotivo>Autorizado o uso da NF-e</xMotivo></infProt></protNFe>{extra}</nfeProc>"
    )
}

fn cancelamento(chave: &str, situacao: &str) -> String {
    format!(
        "<retEvento versao=\"1.00\"><infEvento><cStat>{situacao}</cStat>\
         <xMotivo>Evento registrado</xMotivo><chNFe>{chave}</chNFe><tpEvento>110111</tpEvento>\
         <xEvento>Cancelamento</xEvento><nSeqEvento>1</nSeqEvento>\
         <dhRegEvento>2026-12-02T08:00:00-03:00</dhRegEvento><nProt>141260000000002</nProt>\
         </infEvento></retEvento>"
    )
}

#[test]
fn le_protocolo_cancelamento_assinatura_e_qr_code() {
    let nota = emitir(&nfce_em_contingencia());
    let chave = &nota.access_key;
    let suplemento = "<infNFeSupl><qrCode><![CDATA[https://x.gov.br/qr?p=1|2&a=b]]></qrCode>\
                      <urlChave>https://x.gov.br/consulta</urlChave></infNFeSupl>\
                      <Signature xmlns=\"http://www.w3.org/2000/09/xmldsig#\"><SignedInfo>\
                      <Reference URI=\"#x\"><DigestValue>YWJj</DigestValue></Reference>\
                      </SignedInfo></Signature></NFe>";
    let nfe = nota.xml.replace("</NFe>", suplemento);
    let xml = com_protocolo(&nfe, chave, &cancelamento(chave, "135"));
    let lida = parse_nfe_xml(&xml).unwrap();
    assert_eq!(
        lida.qr_code.as_deref(),
        Some("https://x.gov.br/qr?p=1|2&a=b")
    );
    assert_eq!(lida.url_chave.as_deref(), Some("https://x.gov.br/consulta"));
    assert_eq!(lida.signature_digest.as_deref(), Some("YWJj"));
    let protocolo = lida.protocol.unwrap();
    assert_eq!(protocolo.n_prot.as_deref(), Some("141260000000001"));
    assert_eq!(protocolo.c_stat, "100");
    assert_eq!(protocolo.x_motivo, "Autorizado o uso da NF-e");
    assert_eq!(protocolo.dig_val.as_deref(), Some("QUJD"));
    assert_eq!(protocolo.ver_aplic.as_deref(), Some("PR-v4"));
    let recebida = protocolo.dh_recbto.format_seconds();
    assert_eq!(recebida, "2026-12-01T10:00:05-03:00");
    let cancelada = lida.cancel_event.unwrap();
    assert_eq!(cancelada.c_stat, "135");
    assert_eq!(cancelada.n_prot.as_deref(), Some("141260000000002"));

    // Evento recusado ou de outra nota não cancela.
    for extra in [cancelamento(chave, "573"), cancelamento(CHAVE, "135")] {
        let lida = parse_nfe_xml(&com_protocolo(&nota.xml, chave, &extra)).unwrap();
        assert!(lida.cancel_event.is_none());
    }
    // Com o pedido junto, em `procEventoNFe`, vem também a justificativa.
    let completo = format!(
        "<procEventoNFe versao=\"1.00\"><evento><infEvento><detEvento><xJust>Erro de \
         digitação</xJust></detEvento></infEvento></evento>{}</procEventoNFe>",
        cancelamento(chave, "155")
    );
    let lida = parse_nfe_xml(&com_protocolo(&nota.xml, chave, &completo)).unwrap();
    let evento = lida.cancel_event.unwrap();
    assert_eq!(evento.x_just.as_deref(), Some("Erro de digitação"));
}

#[test]
fn aceita_prefixo_de_namespace_indentacao_e_falta_de_declaracao() {
    let nota = emitir(&nota_classica());
    let sem_declaracao = nota.xml.split_once("?>").unwrap().1;
    let com_prefixo = sem_declaracao
        .replace("xmlns=", "xmlns:nfe=")
        .replace("</", "\u{1}")
        .replace('<', "<nfe:")
        .replace('\u{1}', "</nfe:");
    let indentado = sem_declaracao.replace("><", ">\n  <");
    let esperado = em_json(&parse_nfe_xml(&nota.xml).unwrap().invoice);
    for xml in [sem_declaracao, &com_prefixo, &indentado] {
        let lida = parse_nfe_xml(xml).unwrap();
        assert_eq!(em_json(&lida.invoice), esperado);
    }
}

#[test]
fn erros_dizem_o_campo() {
    let xml = emitir(&nota(InvoiceModel::Nfe, SchemaVersion::PL009)).xml;
    let erro = |de: &str, para: &str| {
        let trocado = xml.replace(de, para);
        assert_ne!(trocado, xml, "{de}");
        parse_nfe_xml(&trocado).unwrap_err()
    };
    assert_eq!(
        erro("<natOp>VENDA</natOp>", ""),
        FiscalError::MissingRequiredField {
            field: "ide/natOp".into()
        }
    );
    for (de, para, campo) in [
        ("<vProd>100.00</vProd>", "<vProd>100.001</vProd>", "vProd"),
        ("<vProd>100.00</vProd>", "<vProd>1e2</vProd>", "vProd"),
        ("<mod>55</mod>", "<mod>57</mod>", "ide/mod"),
        ("<CRT>3</CRT>", "<CRT>9</CRT>", "emit/CRT"),
        ("nItem=\"1\"", "nItem=\"x\"", "det/@nItem"),
        ("Id=\"NFe", "Id=\"", "infNFe/@Id"),
        ("<qCom>2.5000</qCom>", "<qCom>NaN</qCom>", "prod/qCom"),
    ] {
        let mensagem = erro(de, para).to_string();
        assert!(mensagem.contains(campo), "{campo}: {mensagem}");
    }
    assert!(matches!(
        parse_nfe_xml("<CTe/>").unwrap_err(),
        FiscalError::WrongDocument(_)
    ));
}

/// O que a emissão não representa fica disponível, sem perda, nos detalhes do item.
#[test]
fn campos_fora_do_modelo_ficam_nos_detalhes() {
    let xml = emitir(&nota(InvoiceModel::Nfe, SchemaVersion::PL009)).xml;
    let xml = xml
        .replace(
            "<vUnCom>40.0000000000</vUnCom>",
            "<vUnCom>40.0012345678</vUnCom>",
        )
        .replace("ICMS00>", "ICMS61>")
        .replace(
            "<CST>00</CST><modBC>3</modBC><vBC>100.00</vBC><pICMS>18.0000</pICMS>\
             <vICMS>18.00</vICMS>",
            "<CST>61</CST><qBCMonoRet>2.5000</qBCMonoRet><adRemICMSRet>1.1300</adRemICMSRet>\
             <vICMSMonoRet>2.83</vICMSMonoRet>",
        );
    let lida = parse_nfe_xml(&xml).unwrap();
    assert_eq!(lida.invoice.items[0].unit_price, Cents(4_000));
    assert_eq!(lida.invoice.items[0].icms_cst, "61");
    let detalhe = &lida.item_details[0];
    assert_eq!(detalhe.v_un_com, "40.0012345678");
    assert_eq!(detalhe.icms_group.as_deref(), Some("ICMS61"));
    assert_eq!(detalhe.icms_field("vICMSMonoRet"), Some("2.83"));
}
