//! Testes de integração determinísticos para os 6 serviços SVRS MDF-e 3.00
//! usando servidor HTTP/SOAP mock local (`tokio::net::TcpListener`) + validação
//! XSD oficial das requisições de consulta e distribuição.

use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

use base64::Engine as _;
use fiscal_core::types::SefazEnvironment;
use fiscal_core::xml_utils::extract_xml_tag_value;
use fiscal_core::{FiscalDate, FiscalDateTime, FiscalOffset};
use fiscal_crypto::certificate::load_certificate;
use fiscal_mdfe::types::*;
use fiscal_mdfe::{
    EvAlteracaoPagtoServMdfe, EvCancMdfe, EvConfirmaServMdfe, EvEncMdfe, EvIncCondutorMdfe,
    EvIncDfeMdfe, EvPagtoOperMdfe, IncDfeDoc, InfViagens, MdfeEventoHeader, build_mdfe_xml,
    put_mdfe_qr_code, sign_mdfe_xml,
};
use fiscal_sefaz::mdfe::{
    MdfeClient, MdfeDistDFeQuery, MdfeService, build_mdfe_cons_nao_enc_request,
    build_mdfe_consulta_request, build_mdfe_dist_dfe_request, build_mdfe_status_request,
    parse_mdfe_dist_dfe_response,
};
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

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

#[derive(Debug, Clone)]
struct CapturedRequest {
    path: String,
    body: String,
}

async fn start_mock_server<F>(handler: F) -> (String, Arc<Mutex<Vec<CapturedRequest>>>)
where
    F: Fn(&str, &str) -> String + Send + Sync + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let captured = Arc::new(Mutex::new(Vec::new()));
    let captured_bg = Arc::clone(&captured);
    let handler = Arc::new(handler);

    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let captured_conn = Arc::clone(&captured_bg);
            let handler_conn = Arc::clone(&handler);
            tokio::spawn(async move {
                let mut buf = Vec::new();
                let mut tmp = [0u8; 4096];
                let mut header_end = None;
                let mut content_len = 0usize;

                loop {
                    let Ok(n) = stream.read(&mut tmp).await else {
                        return;
                    };
                    if n == 0 {
                        break;
                    }
                    buf.extend_from_slice(&tmp[..n]);
                    if header_end.is_none()
                        && let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n")
                    {
                        header_end = Some(pos + 4);
                        let headers = String::from_utf8_lossy(&buf[..pos]);
                        for line in headers.lines() {
                            if let Some((k, v)) = line.split_once(':')
                                && k.eq_ignore_ascii_case("content-length")
                            {
                                content_len = v.trim().parse().unwrap_or(0);
                            }
                        }
                    }
                    if let Some(he) = header_end
                        && buf.len() >= he + content_len
                    {
                        break;
                    }
                }

                let he = header_end.unwrap_or(buf.len());
                let headers = String::from_utf8_lossy(&buf[..he]);
                let path = headers
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("/")
                    .to_string();
                let body = String::from_utf8_lossy(&buf[he..]).into_owned();

                captured_conn.lock().unwrap().push(CapturedRequest {
                    path: path.clone(),
                    body: body.clone(),
                });

                let resp_body = handler_conn(&path, &body);
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/soap+xml; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    resp_body.len(),
                    resp_body
                );
                let _ = stream.write_all(resp.as_bytes()).await;
            });
        }
    });

    (format!("http://{addr}"), captured)
}

fn gzip_base64(xml: &str) -> String {
    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(xml.as_bytes()).unwrap();
    let gz = enc.finish().unwrap();
    base64::engine::general_purpose::STANDARD.encode(gz)
}

fn sample_signed_mdfe() -> (String, String, String) {
    let cert = load_certificate(&test_pfx(), "minhasenha").unwrap();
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
            ver_proc: Some("fiscal-sefaz-test".to_string()),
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
    let key = with_qr[key_start..key_start + 44].to_string();
    (with_qr, key, digest)
}

#[test]
fn xsd_valida_requisicoes_de_servicos_mdfe() {
    let cons_sit = build_mdfe_consulta_request(SAMPLE_KEY, SefazEnvironment::Homologation).unwrap();
    fiscal_xsd::schemas::mdfe_cons_sit()
        .validate(&cons_sit)
        .expect("consSitMDFe válido no XSD");

    let status = build_mdfe_status_request(SefazEnvironment::Homologation);
    fiscal_xsd::schemas::mdfe_cons_stat_serv()
        .validate(&status)
        .expect("consStatServMDFe válido no XSD");

    let nao_enc_cnpj =
        build_mdfe_cons_nao_enc_request("12345678000190", SefazEnvironment::Homologation).unwrap();
    fiscal_xsd::schemas::mdfe_cons_nao_enc()
        .validate(&nao_enc_cnpj)
        .expect("consMDFeNaoEnc CNPJ válido no XSD");

    let nao_enc_cpf =
        build_mdfe_cons_nao_enc_request("12345678909", SefazEnvironment::Homologation).unwrap();
    fiscal_xsd::schemas::mdfe_cons_nao_enc()
        .validate(&nao_enc_cpf)
        .expect("consMDFeNaoEnc CPF válido no XSD");

    let dist_ult = build_mdfe_dist_dfe_request(
        "12345678000190",
        &MdfeDistDFeQuery::UltNsu("0".to_string()),
        SefazEnvironment::Homologation,
    )
    .unwrap();
    fiscal_xsd::schemas::mdfe_dist_dfe()
        .validate(&dist_ult)
        .expect("distDFeInt ultNSU válido no XSD");

    let dist_nsu = build_mdfe_dist_dfe_request(
        "12345678909",
        &MdfeDistDFeQuery::SpecificNsu("42".to_string()),
        SefazEnvironment::Homologation,
    )
    .unwrap();
    fiscal_xsd::schemas::mdfe_dist_dfe()
        .validate(&dist_nsu)
        .expect("distDFeInt consNSU válido no XSD");
}

#[test]
fn endpoints_oficiais_svrs_producao_e_homologacao() {
    assert_eq!(
        MdfeService::RecepcaoSinc.url(SefazEnvironment::Production),
        "https://mdfe.svrs.rs.gov.br/ws/MDFeRecepcaoSinc/MDFeRecepcaoSinc.asmx"
    );
    assert_eq!(
        MdfeService::RecepcaoSinc.url(SefazEnvironment::Homologation),
        "https://mdfe-homologacao.svrs.rs.gov.br/ws/MDFeRecepcaoSinc/MDFeRecepcaoSinc.asmx"
    );
    assert_eq!(
        MdfeService::DistribuicaoDFe.url(SefazEnvironment::Production),
        "https://mdfe.svrs.rs.gov.br/ws/MDFeDistribuicaoDFe/MDFeDistribuicaoDFe.asmx"
    );
}

#[tokio::test]
async fn mdfe_client_integra_todos_os_6_servicos_e_7_eventos_via_mock_local() {
    let (signed_mdfe, key, digest) = sample_signed_mdfe();
    let doc_inner_xml = "<mdfeProc versao=\"3.00\"><MDFe/></mdfeProc>";
    let doc_b64 = gzip_base64(doc_inner_xml);

    let key_clone = key.clone();
    let digest_clone = digest.clone();
    let doc_b64_clone = doc_b64.clone();

    let (base_url, captured) = start_mock_server(move |path, body| {
        if path.contains("MDFeRecepcaoSinc") {
            // Verifica que o payload em <mdfeDadosMsg> está compactado em GZip + Base64.
            let open = body.find("<mdfeDadosMsg").unwrap();
            let content_start = body[open..].find('>').unwrap() + open + 1;
            let content_end = body[content_start..].find("</mdfeDadosMsg>").unwrap() + content_start;
            let b64 = &body[content_start..content_end];
            let gz = base64::engine::general_purpose::STANDARD
                .decode(b64.trim())
                .unwrap();
            let mut dec = GzDecoder::new(&gz[..]);
            let mut unpacked = String::new();
            dec.read_to_string(&mut unpacked).unwrap();
            assert!(unpacked.contains("<MDFe "));
            assert!(unpacked.contains("<Signature "));

            format!(
                "<soap:Envelope xmlns:soap=\"http://www.w3.org/2003/05/soap-envelope\"><soap:Body>\
                 <mdfeRecepcaoResult><retMDFe versao=\"3.00\" xmlns=\"http://www.portalfiscal.inf.br/mdfe\">\
                 <tpAmb>2</tpAmb><cUF>43</cUF><verAplic>SVRS2026</verAplic><cStat>100</cStat>\
                 <xMotivo>Autorizado o uso do MDF-e</xMotivo>\
                 <protMDFe versao=\"3.00\"><infProt><tpAmb>2</tpAmb><verAplic>SVRS2026</verAplic>\
                 <chMDFe>{key_clone}</chMDFe><dhRecbto>2026-06-04T09:30:05-03:00</dhRecbto>\
                 <nProt>{SAMPLE_PROT}</nProt><digVal>{digest_clone}</digVal><cStat>100</cStat>\
                 <xMotivo>Autorizado o uso do MDF-e</xMotivo></infProt></protMDFe>\
                 </retMDFe></mdfeRecepcaoResult></soap:Body></soap:Envelope>"
            )
        } else if path.contains("MDFeRecepcaoEvento") {
            let tp_ev = extract_xml_tag_value(body, "tpEvento").unwrap_or_else(|| "110111".into());
            let ch = extract_xml_tag_value(body, "chMDFe").unwrap_or_else(|| SAMPLE_KEY.into());
            assert!(body.contains("<Signature "));
            format!(
                "<soap:Envelope xmlns:soap=\"http://www.w3.org/2003/05/soap-envelope\"><soap:Body>\
                 <mdfeRecepcaoEventoResult><retEventoMDFe versao=\"3.00\" xmlns=\"http://www.portalfiscal.inf.br/mdfe\">\
                 <infEvento><tpAmb>2</tpAmb><verAplic>SVRS2026</verAplic><cOrgao>43</cOrgao>\
                 <cStat>135</cStat><xMotivo>Evento registrado e vinculado a MDF-e</xMotivo>\
                 <chMDFe>{ch}</chMDFe><tpEvento>{tp_ev}</tpEvento><xEvento>Evento OK</xEvento>\
                 <nSeqEvento>1</nSeqEvento><dhRegEvento>2026-06-04T10:00:00-03:00</dhRegEvento>\
                 <nProt>943260000000999</nProt></infEvento></retEventoMDFe>\
                 </mdfeRecepcaoEventoResult></soap:Body></soap:Envelope>"
            )
        } else if path.contains("MDFeConsulta") {
            format!(
                "<soap:Envelope xmlns:soap=\"http://www.w3.org/2003/05/soap-envelope\"><soap:Body>\
                 <mdfeConsultaMDFResult><retConsSitMDFe versao=\"3.00\" xmlns=\"http://www.portalfiscal.inf.br/mdfe\">\
                 <tpAmb>2</tpAmb><verAplic>SVRS2026</verAplic><cStat>132</cStat>\
                 <xMotivo>MDF-e encerrado</xMotivo><cUF>43</cUF>\
                 <protMDFe versao=\"3.00\"><infProt><tpAmb>2</tpAmb><verAplic>SVRS2026</verAplic>\
                 <chMDFe>{key_clone}</chMDFe><dhRecbto>2026-06-04T09:30:05-03:00</dhRecbto>\
                 <nProt>{SAMPLE_PROT}</nProt><digVal>{digest_clone}</digVal><cStat>100</cStat>\
                 <xMotivo>Autorizado o uso do MDF-e</xMotivo></infProt></protMDFe>\
                 <procEventoMDFe versao=\"3.00\"><eventoMDFe versao=\"3.00\"><infEvento><tpEvento>110112</tpEvento></infEvento></eventoMDFe>\
                 <retEventoMDFe versao=\"3.00\"><infEvento><cStat>135</cStat><xMotivo>Encerrado</xMotivo>\
                 <tpEvento>110112</tpEvento><nSeqEvento>1</nSeqEvento><nProt>943260000000888</nProt>\
                 <dhRegEvento>2026-06-05T12:00:00-03:00</dhRegEvento></infEvento></retEventoMDFe></procEventoMDFe>\
                 </retConsSitMDFe></mdfeConsultaMDFResult></soap:Body></soap:Envelope>"
            )
        } else if path.contains("MDFeStatusServico") {
            "<soap:Envelope xmlns:soap=\"http://www.w3.org/2003/05/soap-envelope\"><soap:Body>\
             <mdfeStatusServicoMDFResult><retConsStatServMDFe versao=\"3.00\" xmlns=\"http://www.portalfiscal.inf.br/mdfe\">\
             <tpAmb>2</tpAmb><verAplic>SVRS2026</verAplic><cStat>107</cStat>\
             <xMotivo>Servico em Operacao</xMotivo><cUF>43</cUF>\
             <dhRecbto>2026-06-04T09:00:00-03:00</dhRecbto><tMed>1</tMed>\
             </retConsStatServMDFe></mdfeStatusServicoMDFResult></soap:Body></soap:Envelope>"
                .to_string()
        } else if path.contains("MDFeConsNaoEnc") {
            format!(
                "<soap:Envelope xmlns:soap=\"http://www.w3.org/2003/05/soap-envelope\"><soap:Body>\
                 <mdfeConsNaoEncResult><retConsMDFeNaoEnc versao=\"3.00\" xmlns=\"http://www.portalfiscal.inf.br/mdfe\">\
                 <tpAmb>2</tpAmb><verAplic>SVRS2026</verAplic><cStat>111</cStat>\
                 <xMotivo>Consulta nao encerrados com ocorrencia</xMotivo><cUF>43</cUF>\
                 <infMDFe><chMDFe>{key_clone}</chMDFe><nProt>{SAMPLE_PROT}</nProt></infMDFe>\
                 </retConsMDFeNaoEnc></mdfeConsNaoEncResult></soap:Body></soap:Envelope>"
            )
        } else if path.contains("MDFeDistribuicaoDFe") {
            format!(
                "<soap:Envelope xmlns:soap=\"http://www.w3.org/2003/05/soap-envelope\"><soap:Body>\
                 <mdfeDistDFeInteresseResult><retDistDFeInt versao=\"1.00\" xmlns=\"http://www.portalfiscal.inf.br/mdfe\">\
                 <tpAmb>2</tpAmb><verAplic>SVRS2026</verAplic><cStat>138</cStat>\
                 <xMotivo>Documento localizado</xMotivo><dhResp>2026-06-04T09:40:00</dhResp>\
                 <ultNSU>000000000000001</ultNSU><maxNSU>000000000000001</maxNSU>\
                 <loteDistDFeInt><docZip NSU=\"000000000000001\" schema=\"procMDFe_v3.00.xsd\">{doc_b64_clone}</docZip></loteDistDFeInt>\
                 </retDistDFeInt></mdfeDistDFeInteresseResult></soap:Body></soap:Envelope>"
            )
        } else {
            panic!("caminho inesperado: {path}");
        }
    })
    .await;

    let client = MdfeClient::new(&test_pfx(), "minhasenha")
        .unwrap()
        .with_endpoint_override(base_url);

    // 1. MDFeRecepcaoSinc + to_mdfe_proc_xml()
    let rec = client
        .recepcao_sinc(&signed_mdfe, SefazEnvironment::Homologation)
        .await
        .unwrap();
    assert_eq!(rec.status_code, "100");
    assert_eq!(
        rec.protocol
            .as_ref()
            .and_then(|p| p.protocol_number.as_deref()),
        Some(SAMPLE_PROT)
    );
    let mdfe_proc = rec.to_mdfe_proc_xml().unwrap();
    fiscal_xsd::schemas::mdfe_proc()
        .validate(&mdfe_proc)
        .expect("mdfeProc gerado pelo MdfeClient deve passar no XSD oficial");

    // 2. MDFeStatusServico
    let st = client
        .status_servico("RS", SefazEnvironment::Homologation)
        .await
        .unwrap();
    assert_eq!(st.status_code, "107");
    assert_eq!(st.t_med.as_deref(), Some("1"));

    // 3. MDFeConsulta
    let cons = client
        .consultar(&key, "RS", SefazEnvironment::Homologation)
        .await
        .unwrap();
    assert_eq!(cons.status_code, "132");
    assert_eq!(cons.eventos.len(), 1);
    assert_eq!(cons.eventos[0].tp_evento.as_deref(), Some("110112"));

    // 4. MDFeConsNaoEnc
    let nao_enc = client
        .consultar_nao_encerrados("12345678000190", "RS", SefazEnvironment::Homologation)
        .await
        .unwrap();
    assert_eq!(nao_enc.status_code, "111");
    assert_eq!(nao_enc.itens.len(), 1);
    assert_eq!(nao_enc.itens[0].ch_mdfe, key);

    // 5. MDFeDistribuicaoDFe
    let dist = client
        .distribuicao_dfe(
            "12345678000190",
            &MdfeDistDFeQuery::UltNsu("0".to_string()),
            "RS",
            SefazEnvironment::Homologation,
        )
        .await
        .unwrap();
    assert_eq!(dist.status_code, "138");
    assert_eq!(dist.docs.len(), 1);
    assert_eq!(dist.docs[0].nsu, "000000000000001");
    assert_eq!(dist.docs[0].schema, "procMDFe_v3.00.xsd");
    assert_eq!(dist.docs[0].xml, doc_inner_xml);

    // 6. MDFeRecepcaoEvento — todos os 7 eventos + to_proc_evento_xml()
    let header = || MdfeEventoHeader {
        c_orgao: "43".to_string(),
        tp_amb: "2".to_string(),
        tax_id: "12345678000190".to_string(),
        ch_mdfe: key.clone(),
        dh_evento: "2026-06-04T10:00:00-03:00".to_string(),
        n_seq_evento: 1,
        inf_solic_nff: None,
        inf_paa: None,
    };
    let sample_pag = || InfPag {
        x_nome: Some("Pagador SA".to_string()),
        doc: DocParticipante::cnpj("11222333000181"),
        comp: vec![CompPag {
            tp_comp: "04".to_string(),
            v_comp: "500.00".to_string(),
            x_comp: None,
        }],
        v_contrato: "500.00".to_string(),
        ind_alto_desemp: None,
        ind_pag: "0".to_string(),
        v_adiant: None,
        ind_antecipa_adiant: None,
        inf_prazo: vec![],
        tp_antecip: None,
        inf_banc: InfBanc::Pix {
            pix: "pix@exemplo.com.br".to_string(),
        },
    };

    let ev1 = client
        .cancelar(
            header(),
            EvCancMdfe {
                n_prot: SAMPLE_PROT.to_string(),
                x_just: "Cancelamento de teste deterministico via mock".to_string(),
            },
            "RS",
            SefazEnvironment::Homologation,
        )
        .await
        .unwrap();
    assert_eq!(ev1.status_code, "135");
    assert!(
        ev1.to_proc_evento_xml()
            .unwrap()
            .contains("<procEventoMDFe ")
    );

    let ev2 = client
        .encerrar(
            header(),
            EvEncMdfe {
                n_prot: SAMPLE_PROT.to_string(),
                dt_enc: "2026-06-05".to_string(),
                c_uf: "42".to_string(),
                c_mun: "4205407".to_string(),
                ind_enc_por_terceiro: None,
            },
            "RS",
            SefazEnvironment::Homologation,
        )
        .await
        .unwrap();
    assert_eq!(ev2.tp_evento.as_deref(), Some("110112"));

    let ev3 = client
        .incluir_condutor(
            header(),
            EvIncCondutorMdfe {
                x_nome: "Motorista Reserva".to_string(),
                cpf: "12345678909".to_string(),
            },
            "RS",
            SefazEnvironment::Homologation,
        )
        .await
        .unwrap();
    assert_eq!(ev3.tp_evento.as_deref(), Some("110114"));

    let ev4 = client
        .incluir_dfe(
            header(),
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
            "RS",
            SefazEnvironment::Homologation,
        )
        .await
        .unwrap();
    assert_eq!(ev4.tp_evento.as_deref(), Some("110115"));

    let ev5 = client
        .pagamento_operacao(
            header(),
            EvPagtoOperMdfe {
                n_prot: SAMPLE_PROT.to_string(),
                inf_viagens: InfViagens {
                    qtd_viagens: 1,
                    nro_viagem: 1,
                },
                inf_pag: vec![sample_pag()],
            },
            "RS",
            SefazEnvironment::Homologation,
        )
        .await
        .unwrap();
    assert_eq!(ev5.tp_evento.as_deref(), Some("110116"));

    let ev6 = client
        .confirmacao_servico(
            header(),
            EvConfirmaServMdfe {
                n_prot: SAMPLE_PROT.to_string(),
            },
            "RS",
            SefazEnvironment::Homologation,
        )
        .await
        .unwrap();
    assert_eq!(ev6.tp_evento.as_deref(), Some("110117"));

    let ev7 = client
        .alteracao_pagamento(
            header(),
            EvAlteracaoPagtoServMdfe {
                n_prot: SAMPLE_PROT.to_string(),
                inf_pag: vec![sample_pag()],
            },
            "RS",
            SefazEnvironment::Homologation,
        )
        .await
        .unwrap();
    assert_eq!(ev7.tp_evento.as_deref(), Some("110118"));

    // 5 serviços + 7 eventos = 12 requisições capturadas no mock
    let reqs = captured.lock().unwrap();
    assert_eq!(reqs.len(), 12);
    assert!(reqs.iter().any(|r| r.path.contains("MDFeRecepcaoSinc")));
    assert!(reqs.iter().any(|r| r.body.contains("<consStatServMDFe ")));
}

#[test]
fn dist_dfe_bloqueia_zip_bomb_acima_do_limite() {
    // Cria payload > 16 MiB altamente compressível (zeros) em GZip + Base64.
    let mut enc = GzEncoder::new(Vec::new(), Compression::best());
    let chunk = vec![b'A'; 1024 * 1024];
    for _ in 0..17 {
        enc.write_all(&chunk).unwrap();
    }
    let b64 = base64::engine::general_purpose::STANDARD.encode(enc.finish().unwrap());
    let xml = format!(
        "<retDistDFeInt versao=\"1.00\"><tpAmb>2</tpAmb><verAplic>SVRS</verAplic><cStat>138</cStat>\
         <xMotivo>OK</xMotivo><loteDistDFeInt><docZip NSU=\"000000000000001\" schema=\"procMDFe_v3.00.xsd\">{b64}</docZip></loteDistDFeInt></retDistDFeInt>"
    );
    let err = parse_mdfe_dist_dfe_response(&xml).unwrap_err();
    assert!(err.to_string().contains("zip-bomb"));
}
