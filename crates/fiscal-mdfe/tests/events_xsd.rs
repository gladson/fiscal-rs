//! Validação ponta a ponta contra os XSDs oficiais SVRS dos 7 eventos do MDF-e 3.00,
//! da assinatura `<eventoMDFe>` e dos envelopes `<procEventoMDFe>` e `<mdfeProc>`.

use fiscal_core::xml_utils::extract_xml_tag_value;
use fiscal_core::{FiscalDate, FiscalDateTime, FiscalOffset};
use fiscal_crypto::certificate::{SignatureAlgorithm, load_certificate};
use fiscal_mdfe::types::*;
use fiscal_mdfe::{
    EvAlteracaoPagtoServMdfe, EvCancMdfe, EvConfirmaServMdfe, EvEncMdfe, EvIncCondutorMdfe,
    EvIncDfeMdfe, EvPagtoOperMdfe, IncDfeDoc, InfViagens, MDFE_NAMESPACE, MdfeEventoHeader,
    attach_mdfe_event_protocol, attach_mdfe_protocol, build_alteracao_pagamento_mdfe_xml,
    build_cancelamento_mdfe_xml, build_confirmacao_servico_mdfe_xml, build_encerramento_mdfe_xml,
    build_inclusao_condutor_mdfe_xml, build_inclusao_dfe_mdfe_xml, build_mdfe_xml,
    build_pagamento_operacao_mdfe_xml, put_mdfe_qr_code, sign_mdfe_event_xml,
    sign_mdfe_event_xml_with_algorithm, sign_mdfe_xml,
};

const SAMPLE_KEY: &str = "43260612345678000190580010000001231000000015";
const SAMPLE_PROT: &str = "943260000000001";

fn test_pfx() -> Vec<u8> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../..",
        "/tests/fixtures/certs/novo_cert_cnpj_06157250000116_senha_minhasenha.pfx"
    );
    std::fs::read(path).expect("certificado PFX de teste não encontrado")
}

fn header_padrao() -> MdfeEventoHeader {
    MdfeEventoHeader {
        c_orgao: "43".to_string(),
        tp_amb: "2".to_string(),
        tax_id: "12345678000190".to_string(),
        ch_mdfe: SAMPLE_KEY.to_string(),
        dh_evento: "2026-06-04T10:30:00-03:00".to_string(),
        n_seq_evento: 1,
        inf_solic_nff: None,
        inf_paa: None,
    }
}

fn extrair_elemento_com_ns(xml: &str, tag_name: &str) -> String {
    let open = format!("<{tag_name}>");
    let close = format!("</{tag_name}>");
    let start = xml
        .find(&open)
        .unwrap_or_else(|| panic!("tag <{tag_name}> ausente"));
    let end = xml
        .find(&close)
        .unwrap_or_else(|| panic!("tag </{tag_name}> ausente"))
        + close.len();
    xml[start..end].replacen(
        &open,
        &format!("<{tag_name} xmlns=\"{MDFE_NAMESPACE}\">"),
        1,
    )
}

fn validar_evento_e_proc(
    unsigned_xml: &str,
    inner_tag: &str,
    inner_schema: &fiscal_xsd::XsdSchema,
    tp_evento: &str,
    ctx: &str,
) {
    let cert = load_certificate(&test_pfx(), "minhasenha").expect("carregar PFX");
    let signed = sign_mdfe_event_xml(unsigned_xml, &cert.private_key, &cert.certificate)
        .unwrap_or_else(|e| panic!("{ctx}: falha ao assinar evento: {e}"));

    // 1. Valida envelope <eventoMDFe> assinado contra eventoMDFe_v3.00.xsd
    if let Err(errs) = fiscal_xsd::schemas::mdfe_evento().validate(&signed) {
        panic!(
            "{ctx} falhou em eventoMDFe_v3.00.xsd:\n{}\nXML: {signed}",
            errs.join("\n")
        );
    }

    // 2. Valida elemento interno <ev*MDFe> contra o respectivo schema oficial
    let inner_xml = extrair_elemento_com_ns(&signed, inner_tag);
    if let Err(errs) = inner_schema.validate(&inner_xml) {
        panic!(
            "{ctx} falhou em <{inner_tag}>:\n{}\nXML interno: {inner_xml}",
            errs.join("\n")
        );
    }

    // 3. Monta <procEventoMDFe> e valida contra procEventoMDFe_v3.00.xsd
    let ret = format!(
        "<retEventoMDFe versao=\"3.00\"><infEvento><tpAmb>2</tpAmb><verAplic>SVRS2026</verAplic><cOrgao>43</cOrgao><cStat>135</cStat><xMotivo>Evento registrado e vinculado a MDF-e</xMotivo><chMDFe>{SAMPLE_KEY}</chMDFe><tpEvento>{tp_evento}</tpEvento><xEvento>Evento Teste</xEvento><nSeqEvento>1</nSeqEvento><dhRegEvento>2026-06-04T10:30:05-03:00</dhRegEvento><nProt>943260000000999</nProt></infEvento></retEventoMDFe>"
    );
    let proc_xml = attach_mdfe_event_protocol(&signed, &ret).expect("montar procEventoMDFe");
    if let Err(errs) = fiscal_xsd::schemas::mdfe_proc_evento().validate(&proc_xml) {
        panic!(
            "{ctx} falhou em procEventoMDFe_v3.00.xsd:\n{}\nXML: {proc_xml}",
            errs.join("\n")
        );
    }
}

fn sample_inf_pag() -> InfPag {
    InfPag {
        x_nome: Some("Embarcador Exemplo SA".to_string()),
        doc: DocParticipante::cnpj("11222333000181"),
        comp: vec![
            CompPag {
                tp_comp: "04".to_string(),
                v_comp: "1500.00".to_string(),
                x_comp: None,
            },
            CompPag {
                tp_comp: "01".to_string(),
                v_comp: "120.50".to_string(),
                x_comp: None,
            },
        ],
        v_contrato: "1620.50".to_string(),
        ind_alto_desemp: None,
        ind_pag: "1".to_string(),
        v_adiant: Some("500.00".to_string()),
        ind_antecipa_adiant: Some("1".to_string()),
        inf_prazo: vec![InfPrazo {
            n_parcela: "001".to_string(),
            d_venc: "2026-07-04".to_string(),
            v_parcela: "1120.50".to_string(),
        }],
        tp_antecip: Some("1".to_string()),
        inf_banc: InfBanc::Pix {
            pix: "pagamentos@exemplo.com.br".to_string(),
        },
    }
}

#[test]
fn xsd_todos_os_7_eventos_mdfe_300() {
    // 1. 110111 — Cancelamento
    let xml = build_cancelamento_mdfe_xml(
        header_padrao(),
        EvCancMdfe {
            n_prot: SAMPLE_PROT.to_string(),
            x_just: "Cancelamento por erro nos dados do manifesto emitido".to_string(),
        },
    )
    .unwrap();
    validar_evento_e_proc(
        &xml,
        "evCancMDFe",
        fiscal_xsd::schemas::mdfe_ev_canc(),
        "110111",
        "Evento 110111 Cancelamento",
    );

    // 2. 110112 — Encerramento (com indEncPorTerceiro)
    let xml = build_encerramento_mdfe_xml(
        header_padrao(),
        EvEncMdfe {
            n_prot: SAMPLE_PROT.to_string(),
            dt_enc: "2026-06-05".to_string(),
            c_uf: "42".to_string(),
            c_mun: "4205407".to_string(),
            ind_enc_por_terceiro: Some("1".to_string()),
        },
    )
    .unwrap();
    validar_evento_e_proc(
        &xml,
        "evEncMDFe",
        fiscal_xsd::schemas::mdfe_ev_enc(),
        "110112",
        "Evento 110112 Encerramento",
    );

    // 3. 110114 — Inclusão de Condutor
    let xml = build_inclusao_condutor_mdfe_xml(
        header_padrao(),
        EvIncCondutorMdfe {
            x_nome: "Carlos Eduardo Motorista".to_string(),
            cpf: "12345678909".to_string(),
        },
    )
    .unwrap();
    validar_evento_e_proc(
        &xml,
        "evIncCondutorMDFe",
        fiscal_xsd::schemas::mdfe_ev_inc_condutor(),
        "110114",
        "Evento 110114 Inclusão de Condutor",
    );

    // 4. 110115 — Inclusão de DF-e
    let xml = build_inclusao_dfe_mdfe_xml(
        header_padrao(),
        EvIncDfeMdfe {
            n_prot: SAMPLE_PROT.to_string(),
            c_mun_carrega: "4314902".to_string(),
            x_mun_carrega: "Porto Alegre".to_string(),
            inf_doc: vec![IncDfeDoc {
                c_mun_descarga: "4205407".to_string(),
                x_mun_descarga: "Florianopolis".to_string(),
                ch_nfe: "43260312345678000190550010000001231123456780".to_string(),
            }],
        },
    )
    .unwrap();
    validar_evento_e_proc(
        &xml,
        "evIncDFeMDFe",
        fiscal_xsd::schemas::mdfe_ev_inc_dfe(),
        "110115",
        "Evento 110115 Inclusão de DF-e",
    );

    // 5. 110116 — Pagamento Operação de Transporte
    let xml = build_pagamento_operacao_mdfe_xml(
        header_padrao(),
        EvPagtoOperMdfe {
            n_prot: SAMPLE_PROT.to_string(),
            inf_viagens: InfViagens {
                qtd_viagens: 3,
                nro_viagem: 1,
            },
            inf_pag: vec![sample_inf_pag()],
        },
    )
    .unwrap();
    validar_evento_e_proc(
        &xml,
        "evPagtoOperMDFe",
        fiscal_xsd::schemas::mdfe_ev_pagto_oper(),
        "110116",
        "Evento 110116 Pagamento Operação",
    );

    // 6. 110117 — Confirmação do Serviço de Transporte
    let xml = build_confirmacao_servico_mdfe_xml(
        header_padrao(),
        EvConfirmaServMdfe {
            n_prot: SAMPLE_PROT.to_string(),
        },
    )
    .unwrap();
    validar_evento_e_proc(
        &xml,
        "evConfirmaServMDFe",
        fiscal_xsd::schemas::mdfe_ev_confirma_serv(),
        "110117",
        "Evento 110117 Confirmação do Serviço",
    );

    // 7. 110118 — Alteração do Pagamento do Serviço
    let xml = build_alteracao_pagamento_mdfe_xml(
        header_padrao(),
        EvAlteracaoPagtoServMdfe {
            n_prot: SAMPLE_PROT.to_string(),
            inf_pag: vec![sample_inf_pag()],
        },
    )
    .unwrap();
    validar_evento_e_proc(
        &xml,
        "evAlteracaoPagtoServMDFe",
        fiscal_xsd::schemas::mdfe_ev_alteracao_pagto(),
        "110118",
        "Evento 110118 Alteração do Pagamento",
    );
}

#[test]
fn xsd_mdfe_proc_protocolado_e_assinatura_sha256_evento() {
    let cert = load_certificate(&test_pfx(), "minhasenha").expect("carregar PFX");
    let dh = FiscalDateTime::from_local(
        FiscalDate::new(2026, 6, 4).unwrap(),
        9,
        30,
        0,
        0,
        FiscalOffset::west(3).unwrap(),
    )
    .unwrap();

    let data = MdfeBuildData {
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
            ver_proc: Some("fiscal-mdfe".to_string()),
            uf_ini: "RS".to_string(),
            uf_fim: "SC".to_string(),
            inf_mun_carrega: vec![MunCarrega {
                c_mun: "4314902".to_string(),
                x_mun: "Porto Alegre".to_string(),
            }],
            inf_percurso: vec![],
            dh_ini_viagem: None,
            ind_canal_verde: None,
            ind_carrega_posterior: None,
        },
        emit: Emit {
            tax_id: "12345678000190".to_string(),
            ie: Some("1234567890".to_string()),
            x_nome: "Transportadora Exemplo LTDA".to_string(),
            x_fant: None,
            ender_emit: EnderEmit {
                x_lgr: "Av. Brasil".to_string(),
                nro: "100".to_string(),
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
            inf_antt: None,
            veic_tracao: VeicTracao {
                c_int: None,
                placa: "ABC1D23".to_string(),
                renavam: None,
                tara: 7000,
                cap_kg: None,
                cap_m3: None,
                prop: None,
                condutor: vec![Condutor {
                    x_nome: "Joao Silva".to_string(),
                    cpf: "12345678909".to_string(),
                }],
                tp_rod: "01".to_string(),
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
            v_carga: 1000.0,
            c_unid: "01".to_string(),
            q_carga: 500.0,
        },
        lacres: vec![],
        aut_xml: vec![],
        inf_adic: None,
        inf_resp_tec: None,
        inf_solic_nff: None,
        inf_paa: None,
        numeric_code: Some("00000001".to_string()),
    };

    let xml = build_mdfe_xml(&data).unwrap();
    let signed = sign_mdfe_xml(&xml, &cert.private_key, &cert.certificate).unwrap();
    let with_qr = put_mdfe_qr_code(&signed, None).unwrap();

    let digest = extract_xml_tag_value(&with_qr, "DigestValue").unwrap();
    let key_start = with_qr.find("Id=\"MDFe").unwrap() + "Id=\"MDFe".len();
    let ch_mdfe = &with_qr[key_start..key_start + 44];

    let ret = format!(
        "<retMDFe versao=\"3.00\"><protMDFe versao=\"3.00\"><infProt><tpAmb>2</tpAmb><verAplic>SVRS2026</verAplic><chMDFe>{ch_mdfe}</chMDFe><dhRecbto>2026-06-04T09:30:05-03:00</dhRecbto><nProt>943260000000001</nProt><digVal>{digest}</digVal><cStat>100</cStat><xMotivo>Autorizado o uso do MDF-e</xMotivo></infProt></protMDFe></retMDFe>"
    );
    let mdfe_proc = attach_mdfe_protocol(&with_qr, &ret).unwrap();
    if let Err(errs) = fiscal_xsd::schemas::mdfe_proc().validate(&mdfe_proc) {
        panic!(
            "mdfeProc falhou em procMDFe_v3.00.xsd:\n{}",
            errs.join("\n")
        );
    }

    // Também verifica sign_mdfe_event_xml_with_algorithm com SHA-256
    let ev = build_confirmacao_servico_mdfe_xml(
        header_padrao(),
        EvConfirmaServMdfe {
            n_prot: SAMPLE_PROT.to_string(),
        },
    )
    .unwrap();
    let signed_sha256 = sign_mdfe_event_xml_with_algorithm(
        &ev,
        &cert.private_key,
        &cert.certificate,
        SignatureAlgorithm::Sha256,
    )
    .unwrap();
    assert!(signed_sha256.contains("xmldsig-more#rsa-sha256"));
    assert!(signed_sha256.ends_with("</Signature></eventoMDFe>"));
}
