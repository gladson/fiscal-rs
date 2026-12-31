//! Testes de integração determinísticos com servidor HTTP/SOAP mock local
//! cobrindo os 4 provedores proprietários Tier 3 (`IPM`, `EL`, `ISSSalvador` e
//! `GINFES`), sem chamadas a servidores externos.

#![cfg(feature = "client")]

mod common;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use fiscal_nfse_mun::error::MunError;
use fiscal_nfse_mun::model::*;
use fiscal_nfse_mun::provider::{CredenciaisProvedor, ProviderCtx};
use fiscal_nfse_mun::registry::{resolve, resolve_por_nome};

#[derive(Debug, Clone)]
struct ReqCapturada {
    metodo: String,
    headers: String,
    corpo: String,
}

struct MockHttp {
    url: String,
    reqs: Arc<Mutex<Vec<ReqCapturada>>>,
}

impl MockHttp {
    fn iniciar(status: u16, content_type: &'static str, resposta: impl Into<String>) -> Self {
        let resposta = resposta.into();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let reqs = Arc::new(Mutex::new(Vec::new()));
        let guard = reqs.clone();

        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut stream = stream;
                let mut buf = Vec::new();
                let mut chunk = [0u8; 4096];
                loop {
                    let n = match stream.read(&mut chunk) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => n,
                    };
                    buf.extend_from_slice(&chunk[..n]);
                    if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&buf[..pos]).into_owned();
                        let cl: usize = head
                            .lines()
                            .filter_map(|l| l.split_once(':'))
                            .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
                            .and_then(|(_, v)| v.trim().parse().ok())
                            .unwrap_or(0);
                        if buf.len() >= pos + 4 + cl {
                            let metodo = head
                                .lines()
                                .next()
                                .unwrap_or("")
                                .split(' ')
                                .next()
                                .unwrap_or("")
                                .to_owned();
                            let corpo =
                                String::from_utf8_lossy(&buf[pos + 4..pos + 4 + cl]).into_owned();
                            guard.lock().unwrap().push(ReqCapturada {
                                metodo,
                                headers: head,
                                corpo,
                            });
                            break;
                        }
                    }
                }
                let http_resp = format!(
                    "HTTP/1.1 {status} OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resposta}",
                    resposta.len()
                );
                let _ = stream.write_all(http_resp.as_bytes());
                let _ = stream.flush();
            }
        });

        Self { url, reqs }
    }

    /// Aceita a requisição inteira e encerra a conexão sem resposta (simula queda pós-envio).
    fn iniciar_queda_apos_envio() -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut buf = [0u8; 4096];
                let _ = stream.read(&mut buf);
                drop(stream);
            }
        });
        url
    }

    fn capturadas(&self) -> Vec<ReqCapturada> {
        self.reqs.lock().unwrap().clone()
    }
}

fn pfx_teste() -> Vec<u8> {
    std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../..",
        "/tests/fixtures/certs/novo_cert_cnpj_06157250000116_senha_minhasenha.pfx"
    ))
    .expect("certificado de teste")
}

fn ctx_para(url: &str, ibge: &str) -> ProviderCtx {
    common::inicializar_bloqueio_rede();
    let mut ctx = ProviderCtx::novo(Ambiente::Homologacao, pfx_teste(), "minhasenha");
    ctx.cnpj = Some("06157250000116".into());
    ctx.inscricao_municipal = Some("12345678".into());
    ctx.codigo_municipio = Some(ibge.into());
    ctx.endpoint_override = Some(url.into());
    ctx
}

fn emit_input(ibge: &str, uf: &str) -> EmitInput {
    EmitInput {
        emitente: Emitente {
            cnpj: "06157250000116".into(),
            im: Some("12345678".into()),
            razao_social: "PRESTADOR EXEMPLO LTDA".into(),
            c_mun: ibge.into(),
            uf: uf.into(),
            endereco: None,
            optante_simples: false,
        },
        rps: Rps {
            numero: 42,
            serie: "1".into(),
            tipo: 1,
            data_emissao: "2026-12-20T10:30:00-03:00".into(),
            tomador: Tomador {
                doc: Some("11222333000181".into()),
                razao_social: Some("TOMADOR EXEMPLO LTDA".into()),
                email: Some("tomador@exemplo.com.br".into()),
                endereco: None,
                im: None,
            },
            servico: Servico {
                valor_centavos: 150050,
                aliquota_iss: Some("2.00".into()),
                item_lista_servico: "0107".into(),
                cod_tributacao_municipio: Some("010700".into()),
                cnae: Some("6201500".into()),
                discriminacao: "Consultoria tecnica de sistemas".into(),
                ..Default::default()
            },
            ..Default::default()
        },
    }
}

// ── 1. IPM (Atende.Net / WNERestServiceNFSe) ────────────────────────────────

#[tokio::test]
async fn ipm_emissao_consulta_cancelamento_rejeicao_e_credenciais() {
    let prov = resolve("4104808").unwrap();
    assert_eq!(prov.nome(), "IPM");
    assert_eq!(prov.versao(), "2.9");
    let caps = prov.capabilities();
    assert!(caps.emitir_unitario);
    assert!(caps.cancelar);
    assert!(caps.consultar_por_numero);
    assert!(!caps.emitir_lote_assincrono);
    assert!(caps.autenticacao.usuario_senha);
    assert!(caps.autenticacao.mtls);

    // Credenciais obrigatórias ausentes → erro tipado sem vazar nada.
    let err_cred = prov
        .emitir(
            &emit_input("4104808", "PR"),
            &ctx_para("http://127.0.0.1:9", "4104808"),
        )
        .await
        .expect_err("IPM deve exigir usuário e senha");
    assert!(matches!(err_cred, MunError::CredenciaisAusentes(_)));

    // Emissão com sucesso (retorna link, número e verificador)
    let resp_ok = "<retorno>\
        <mensagem><codigo>00001 - Sucesso</codigo></mensagem>\
        <numero_nfse>1293</numero_nfse>\
        <serie_nfse>1</serie_nfse>\
        <data_nfse>20/12/2026</data_nfse>\
        <hora_nfse>10:39:12</hora_nfse>\
        <situacao_codigo_nfse>1</situacao_codigo_nfse>\
        <link_nfse>https://cascavel.atende.net/?pg=autoatendimento&amp;id=abc</link_nfse>\
        <cod_verificador_autenticidade>8357738090</cod_verificador_autenticidade>\
    </retorno>";
    let srv_emit = MockHttp::iniciar(200, "application/xml; charset=utf-8", resp_ok);
    let mut ctx = ctx_para(&srv_emit.url, "4104808");
    ctx.credenciais = Some(CredenciaisProvedor {
        usuario: Some("06157250000116".into()),
        senha: Some("senha-ipm-teste".into()),
        ..Default::default()
    });
    let out = prov
        .emitir(&emit_input("4104808", "PR"), &ctx)
        .await
        .unwrap();
    assert_eq!(out.status, Status::Autorizado);
    assert_eq!(out.numero_nfse.as_deref(), Some("1293"));
    assert_eq!(out.codigo_verificacao.as_deref(), Some("8357738090"));
    assert!(out.link.as_deref().unwrap().contains("cascavel.atende.net"));

    let req = &srv_emit.capturadas()[0];
    assert_eq!(req.metodo, "POST");
    assert!(
        req.headers
            .to_ascii_lowercase()
            .contains("authorization: basic ")
    );
    assert!(
        req.headers
            .to_ascii_lowercase()
            .contains("multipart/form-data")
    );
    assert!(req.corpo.contains("name=\"xml\""));
    assert!(req.corpo.contains("<nfse_teste>1</nfse_teste>"));
    assert!(req.corpo.contains("<valor_total>1500,50</valor_total>"));
    assert!(
        req.corpo
            .contains("<aliquota_item_lista_servico>2,00</aliquota_item_lista_servico>")
    );
    assert!(
        req.corpo
            .contains("<data_fato_gerador>20/12/2026</data_fato_gerador>")
    );
    assert!(req.corpo.contains("<cidade>7493</cidade>"));
    assert!(req.corpo.contains("<Signature "));

    // Consulta por código de autenticidade e por número|série
    let srv_cons = MockHttp::iniciar(200, "application/xml; charset=utf-8", resp_ok);
    let mut ctx_cons = ctx.clone();
    ctx_cons.endpoint_override = Some(srv_cons.url.clone());
    let cons_cod = prov.consultar("8357738090", &ctx_cons).await.unwrap();
    assert_eq!(cons_cod.status, Status::Autorizado);
    assert!(
        srv_cons.capturadas()[0]
            .corpo
            .contains("<codigo_autenticidade>8357738090</codigo_autenticidade>")
    );

    let cons_num = prov.consultar("1293|1", &ctx_cons).await.unwrap();
    assert_eq!(cons_num.status, Status::Autorizado);
    assert!(
        srv_cons.capturadas()[1]
            .corpo
            .contains("<numero>1293</numero>")
    );
    assert!(
        srv_cons.capturadas()[1]
            .corpo
            .contains("<cadastro>12345678</cadastro>")
    );

    // Cancelamento
    let resp_canc = "<retorno><mensagem><codigo>00001 - Sucesso</codigo></mensagem><situacao_codigo_nfse>2</situacao_codigo_nfse></retorno>";
    let srv_canc = MockHttp::iniciar(200, "application/xml; charset=utf-8", resp_canc);
    let mut ctx_canc = ctx.clone();
    ctx_canc.endpoint_override = Some(srv_canc.url.clone());
    let canc_out = prov
        .cancelar(
            &CancelInput {
                numero_nfse: "1293".into(),
                codigo_verificacao: None,
                motivo: "Servico cancelado".into(),
                codigo_motivo: None,
            },
            &ctx_canc,
        )
        .await
        .unwrap();
    assert_eq!(canc_out.status, Status::Cancelado);
    assert!(
        srv_canc.capturadas()[0]
            .corpo
            .contains("<situacao>C</situacao>")
    );

    // Rejeição estruturada (código IPM)
    let resp_rej = "<retorno><mensagem><codigo>00132 - Usuário ou Senha inválidos!</codigo></mensagem></retorno>";
    let srv_rej = MockHttp::iniciar(200, "application/xml; charset=utf-8", resp_rej);
    let mut ctx_rej = ctx.clone();
    ctx_rej.endpoint_override = Some(srv_rej.url.clone());
    let rej_out = prov
        .emitir(&emit_input("4104808", "PR"), &ctx_rej)
        .await
        .unwrap();
    assert_eq!(rej_out.status, Status::Rejeitado);
    assert!(rej_out.motivo.as_deref().unwrap().contains("00132"));

    // Município não mapeado acessível via endpoint_override + codigo_tom
    let mut ctx_ov = ctx.clone();
    ctx_ov.codigo_municipio = Some("4202909".into());
    ctx_ov.codigo_tom = Some("8055".into());
    ctx_ov.endpoint_override = Some(srv_emit.url.clone());
    let out_ov = prov
        .emitir(&emit_input("4202909", "SC"), &ctx_ov)
        .await
        .unwrap();
    assert_eq!(out_ov.status, Status::Autorizado);
    assert!(
        srv_emit.capturadas()[1]
            .corpo
            .contains("<cidade>8055</cidade>")
    );

    // Operação não suportada devolve erro tipado
    let err_lote = prov
        .consultar_lote("PROT-1", &ctx)
        .await
        .expect_err("IPM não suporta consultar_lote");
    assert!(matches!(
        err_lote,
        MunError::NaoImplementado("consultar_lote")
    ));
}

// ── 2. EL (E&L Produções de Software — ABRASF 2.04 JAX-WS) ──────────────────

#[tokio::test]
async fn el_emissao_lote_consulta_cancelamento_e_rejeicao() {
    let prov = resolve("1100205").unwrap();
    assert_eq!(prov.nome(), "EL");
    assert_eq!(prov.versao(), "2.04");
    let caps = prov.capabilities();
    assert!(caps.emitir_unitario);
    assert!(caps.emitir_lote_sincrono);
    assert!(caps.emitir_lote_assincrono);
    assert!(caps.cancelar);
    assert!(caps.substituir);
    assert!(caps.consultar_lote);
    assert!(caps.consultar_por_rps);
    assert!(!caps.consultar_situacao_lote);
    assert!(caps.autenticacao.token);

    // Emissão unitária com Bearer token e wrapper JAX-WS <GerarNfse><GerarNfseRequest>
    let resp_emit = "<soap:Envelope xmlns:soap=\"http://schemas.xmlsoap.org/soap/envelope/\"><soap:Body><GerarNfseResponse xmlns=\"http://nfse.abrasf.org.br\"><outputXML>&lt;GerarNfseResposta&gt;&lt;ListaNfse&gt;&lt;CompNfse&gt;&lt;Nfse&gt;&lt;InfNfse&gt;&lt;Numero&gt;2026050&lt;/Numero&gt;&lt;CodigoVerificacao&gt;EL-50&lt;/CodigoVerificacao&gt;&lt;/InfNfse&gt;&lt;/Nfse&gt;&lt;/CompNfse&gt;&lt;/ListaNfse&gt;&lt;/GerarNfseResposta&gt;</outputXML></GerarNfseResponse></soap:Body></soap:Envelope>";
    let srv_emit = MockHttp::iniciar(200, "text/xml; charset=utf-8", resp_emit);
    let mut ctx = ctx_para(&srv_emit.url, "1100205");
    ctx.credenciais = Some(CredenciaisProvedor {
        token: Some("tok-el-secreto".into()),
        ..Default::default()
    });
    let out = prov
        .emitir(&emit_input("1100205", "RO"), &ctx)
        .await
        .unwrap();
    assert_eq!(out.status, Status::Autorizado);
    assert_eq!(out.numero_nfse.as_deref(), Some("2026050"));
    assert_eq!(out.codigo_verificacao.as_deref(), Some("EL-50"));

    let req = &srv_emit.capturadas()[0];
    assert!(
        req.headers
            .to_ascii_lowercase()
            .contains("authorization: bearer tok-el-secreto")
    );
    assert!(req.headers.contains("http://nfse.abrasf.org.br/GerarNfse"));
    assert!(
        req.corpo
            .contains("<nfse:GerarNfse><nfse:GerarNfseRequest>")
    );
    assert!(req.corpo.contains("<nfseCabecMsg>"));

    // Consulta por RPS
    let resp_rps = "<ConsultarNfseRpsResposta><CompNfse><Nfse><InfNfse><Numero>2026050</Numero><CodigoVerificacao>EL-50</CodigoVerificacao></InfNfse></Nfse></CompNfse></ConsultarNfseRpsResposta>";
    let srv_rps = MockHttp::iniciar(200, "text/xml; charset=utf-8", resp_rps);
    let mut ctx_rps = ctx.clone();
    ctx_rps.endpoint_override = Some(srv_rps.url.clone());
    let rps_out = prov
        .consultar_por_rps(
            &ConsultaRpsInput {
                numero: 42,
                serie: "1".into(),
                tipo: 1,
            },
            &ctx_rps,
        )
        .await
        .unwrap();
    assert_eq!(rps_out.numero_nfse.as_deref(), Some("2026050"));

    // Cancelamento
    let resp_canc = "<CancelarNfseResposta><RetCancelamento><NfseCancelamento versao=\"2.04\"><Confirmacao><DataHora>2026-12-20T12:00:00</DataHora></Confirmacao></NfseCancelamento></RetCancelamento></CancelarNfseResposta>";
    let srv_canc = MockHttp::iniciar(200, "text/xml; charset=utf-8", resp_canc);
    let mut ctx_canc = ctx.clone();
    ctx_canc.endpoint_override = Some(srv_canc.url.clone());
    let canc_out = prov
        .cancelar(
            &CancelInput {
                numero_nfse: "2026050".into(),
                codigo_verificacao: None,
                motivo: "Erro".into(),
                codigo_motivo: Some("1".into()),
            },
            &ctx_canc,
        )
        .await
        .unwrap();
    assert_eq!(canc_out.status, Status::Cancelado);

    // Rejeição estruturada
    let resp_rej = "<GerarNfseResposta><ListaMensagemRetorno><MensagemRetorno><Codigo>E160</Codigo><Mensagem>Arquivo fora da estrutura</Mensagem></MensagemRetorno></ListaMensagemRetorno></GerarNfseResposta>";
    let srv_rej = MockHttp::iniciar(200, "text/xml; charset=utf-8", resp_rej);
    let mut ctx_rej = ctx.clone();
    ctx_rej.endpoint_override = Some(srv_rej.url.clone());
    let rej_out = prov
        .emitir(&emit_input("1100205", "RO"), &ctx_rej)
        .await
        .unwrap();
    assert_eq!(rej_out.status, Status::Rejeitado);
    assert_eq!(
        rej_out.motivo.as_deref(),
        Some("E160: Arquivo fora da estrutura")
    );

    // ConsultarSituacaoLoteRps fora do WSDL oficial → erro tipado
    let err_sit = prov
        .consultar_situacao_lote("PROT-1", &ctx)
        .await
        .expect_err("EL não expõe ConsultarSituacaoLoteRps");
    assert!(matches!(
        err_sit,
        MunError::NaoImplementado("consultar_situacao_lote")
    ));
}

// ── 3. ISSSalvador (Nota Salvador — ABRASF 1.00 customizado) ────────────────

#[tokio::test]
async fn salvador_emissao_consultas_link_rejeicao_e_cancelamento_nao_suportado() {
    let prov = resolve("2927408").unwrap();
    assert_eq!(prov.nome(), "ISSSalvador");
    assert_eq!(prov.versao(), "1.00");
    let caps = prov.capabilities();
    assert!(caps.emitir_unitario);
    assert!(caps.emitir_lote_assincrono);
    assert!(!caps.cancelar);
    assert!(caps.consultar_por_numero);
    assert!(caps.consultar_lote);
    assert!(caps.consultar_situacao_lote);
    assert!(caps.consultar_por_rps);
    assert!(caps.consultar_por_periodo);
    assert!(caps.gerar_link);

    // Link determinístico oficial (notaprintimg.aspx)
    let link = prov
        .gerar_link(&LinkParams {
            numero_nfse: "202600000000077".into(),
            codigo_verificacao: Some("ABCD12345".into()),
            cnpj_prestador: "06157250000116".into(),
            inscricao_municipal: Some("12345678".into()),
            codigo_municipio: "2927408".into(),
        })
        .unwrap();
    assert_eq!(
        link,
        "https://nfse.salvador.ba.gov.br/site/contribuinte/nota/notaprintimg.aspx?ccm=12345678&nf=202600000000077&cod=ABCD12345&imprimir=1"
    );

    // Emissão assíncrona (lote de 1 RPS) — confere namespace Salvador, id minúsculo e alíquota fracionária
    let resp_lote = "<soap:Envelope xmlns:soap=\"http://schemas.xmlsoap.org/soap/envelope/\"><soap:Body><EnviarLoteRPSResponse xmlns=\"http://tempuri.org/\"><EnviarLoteRPSResult>&lt;EnviarLoteRpsResposta&gt;&lt;NumeroLote&gt;42&lt;/NumeroLote&gt;&lt;DataRecebimento&gt;2026-12-20T10:35:00&lt;/DataRecebimento&gt;&lt;Protocolo&gt;SSA-PROT-42&lt;/Protocolo&gt;&lt;/EnviarLoteRpsResposta&gt;</EnviarLoteRPSResult></EnviarLoteRPSResponse></soap:Body></soap:Envelope>";
    let srv_emit = MockHttp::iniciar(200, "text/xml; charset=utf-8", resp_lote);
    let mut input_ssa = emit_input("2927408", "BA");
    input_ssa.rps.servico.nbs = Some("101011000".into());
    input_ssa.rps.servico.c_class_trib = Some("000001".into());
    input_ssa.rps.servico.c_ind_op = Some("030101".into());
    let out = prov
        .emitir(&input_ssa, &ctx_para(&srv_emit.url, "2927408"))
        .await
        .unwrap();
    assert_eq!(out.status, Status::Processando);
    assert_eq!(out.protocolo.as_deref(), Some("SSA-PROT-42"));

    let req = &srv_emit.capturadas()[0];
    assert!(
        req.headers
            .contains("http://tempuri.org/IEnvioLoteRPS/EnviarLoteRPS")
    );
    assert!(
        req.corpo
            .contains("http://www.abrasf.org.br/ABRASF/arquivos/nfse.xsd")
    );
    assert!(
        req.corpo
            .contains("&lt;Aliquota&gt;0.0200&lt;/Aliquota&gt;")
    );
    assert!(req.corpo.contains("id=&quot;rps421&quot;"));
    assert!(req.corpo.contains("&lt;NBS&gt;101011000&lt;/NBS&gt;"));
    assert!(req.corpo.contains("&lt;INDOP&gt;030101&lt;/INDOP&gt;"));

    // Consulta lote + situação + RPS + período
    let resp_cons = "<ConsultarLoteRpsResposta><ListaNfse><CompNfse><Nfse><InfNfse><Numero>202600000000077</Numero><CodigoVerificacao>ABCD12345</CodigoVerificacao></InfNfse></Nfse></CompNfse></ListaNfse></ConsultarLoteRpsResposta>";
    let srv_cons = MockHttp::iniciar(200, "text/xml; charset=utf-8", resp_cons);
    let lote_res = prov
        .consultar_lote("SSA-PROT-42", &ctx_para(&srv_cons.url, "2927408"))
        .await
        .unwrap();
    assert_eq!(lote_res.situacao, SituacaoLote::ProcessadoComSucesso);
    assert_eq!(
        lote_res.notas[0].numero_nfse.as_deref(),
        Some("202600000000077")
    );

    let per_res = prov
        .consultar_por_periodo(
            &ConsultaPeriodoInput {
                data_inicial: "2026-12-01".into(),
                data_final: "2026-12-31".into(),
                pagina: 1,
                tipo_servico: TipoConsultaPeriodo::Prestado,
            },
            &ctx_para(&srv_cons.url, "2927408"),
        )
        .await
        .unwrap();
    assert_eq!(per_res.notas.len(), 1);

    // Rejeição estruturada
    let resp_rej = "<ConsultarNfseRpsResposta><ListaMensagemRetorno><MensagemRetorno><Codigo>E89</Codigo><Mensagem>RPS nao encontrado</Mensagem></MensagemRetorno></ListaMensagemRetorno></ConsultarNfseRpsResposta>";
    let srv_rej = MockHttp::iniciar(200, "text/xml; charset=utf-8", resp_rej);
    let rej_out = prov
        .consultar_por_rps(
            &ConsultaRpsInput {
                numero: 99,
                serie: "1".into(),
                tipo: 1,
            },
            &ctx_para(&srv_rej.url, "2927408"),
        )
        .await
        .unwrap();
    assert_eq!(rej_out.status, Status::Rejeitado);
    assert_eq!(rej_out.motivo.as_deref(), Some("E89: RPS nao encontrado"));

    // Cancelamento via WS não existe no schema oficial de Salvador → erro tipado
    let err_canc = prov
        .cancelar(
            &CancelInput {
                numero_nfse: "202600000000077".into(),
                codigo_verificacao: None,
                motivo: "Teste".into(),
                codigo_motivo: None,
            },
            &ctx_para(&srv_cons.url, "2927408"),
        )
        .await
        .expect_err("ISSSalvador não oferece cancelamento por webservice");
    assert!(matches!(err_canc, MunError::NaoImplementado("cancelar")));
}

// ── 4. GINFES (ABRASF 1.00 / V3 — ServiceGinfesImpl) ────────────────────────

#[tokio::test]
async fn ginfes_emissao_lote_situacao_consultas_cancelamento_e_rejeicao() {
    let prov = resolve("3548708").unwrap();
    assert_eq!(prov.nome(), "GINFES");
    assert_eq!(prov.versao(), "1.00");
    let caps = prov.capabilities();
    assert!(caps.emitir_unitario);
    assert!(caps.emitir_lote_assincrono);
    assert!(caps.cancelar);
    assert!(caps.consultar_lote);
    assert!(caps.consultar_situacao_lote);
    assert!(caps.consultar_por_rps);
    assert!(!caps.substituir);

    // Emissão de lote V3 (arg0 cabeçalho v3 + arg1 EnviarLoteRpsEnvio assinado)
    let resp_lote = "<soap:Envelope xmlns:soap=\"http://schemas.xmlsoap.org/soap/envelope/\"><soap:Body><ns:RecepcionarLoteRpsV3Response xmlns:ns=\"http://homologacao.ginfes.com.br\"><return>&lt;EnviarLoteRpsResposta&gt;&lt;NumeroLote&gt;42&lt;/NumeroLote&gt;&lt;DataRecebimento&gt;2026-12-20T10:35:00&lt;/DataRecebimento&gt;&lt;Protocolo&gt;GINFES-PROT-42&lt;/Protocolo&gt;&lt;/EnviarLoteRpsResposta&gt;</return></ns:RecepcionarLoteRpsV3Response></soap:Body></soap:Envelope>";
    let srv_emit = MockHttp::iniciar(200, "text/xml; charset=utf-8", resp_lote);
    let out = prov
        .emitir(
            &emit_input("3548708", "SP"),
            &ctx_para(&srv_emit.url, "3548708"),
        )
        .await
        .unwrap();
    assert_eq!(out.status, Status::Processando);
    assert_eq!(out.protocolo.as_deref(), Some("GINFES-PROT-42"));

    let req = &srv_emit.capturadas()[0];
    assert!(req.corpo.contains("<ns:RecepcionarLoteRpsV3>"));
    assert!(req.corpo.contains("<arg0>"));
    assert!(req.corpo.contains("cabecalho_v03.xsd"));
    assert!(req.corpo.contains("servico_enviar_lote_rps_envio_v03.xsd"));
    assert!(req.corpo.contains("Aliquota&gt;0.0200&lt;"));

    // Consulta situação do lote
    let resp_sit = "<ConsultarSituacaoLoteRpsResposta><NumeroLote>42</NumeroLote><Situacao>4</Situacao></ConsultarSituacaoLoteRpsResposta>";
    let srv_sit = MockHttp::iniciar(200, "text/xml; charset=utf-8", resp_sit);
    let sit = prov
        .consultar_situacao_lote("GINFES-PROT-42", &ctx_para(&srv_sit.url, "3548708"))
        .await
        .unwrap();
    assert_eq!(sit.situacao, SituacaoLote::ProcessadoComSucesso);
    assert!(
        srv_sit.capturadas()[0]
            .corpo
            .contains("ConsultarSituacaoLoteRpsV3")
    );

    // Consulta lote e consulta por RPS
    let resp_cons = "<ConsultarLoteRpsResposta><ListaNfse><CompNfse><Nfse><InfNfse><Numero>9001</Numero><CodigoVerificacao>GIN-9001</CodigoVerificacao></InfNfse></Nfse></CompNfse></ListaNfse></ConsultarLoteRpsResposta>";
    let srv_cons = MockHttp::iniciar(200, "text/xml; charset=utf-8", resp_cons);
    let lote_out = prov
        .consultar_lote("GINFES-PROT-42", &ctx_para(&srv_cons.url, "3548708"))
        .await
        .unwrap();
    assert_eq!(lote_out.notas[0].numero_nfse.as_deref(), Some("9001"));

    let rps_out = prov
        .consultar_por_rps(
            &ConsultaRpsInput {
                numero: 42,
                serie: "1".into(),
                tipo: 1,
            },
            &ctx_para(&srv_cons.url, "3548708"),
        )
        .await
        .unwrap();
    assert_eq!(rps_out.numero_nfse.as_deref(), Some("9001"));

    // Cancelamento V3
    let resp_canc = "<CancelarNfseResposta><Cancelamento><Confirmacao><InfConfirmacaoCancelamento><Sucesso>true</Sucesso></InfConfirmacaoCancelamento></Confirmacao></Cancelamento></CancelarNfseResposta>";
    let srv_canc = MockHttp::iniciar(200, "text/xml; charset=utf-8", resp_canc);
    let canc_out = prov
        .cancelar(
            &CancelInput {
                numero_nfse: "9001".into(),
                codigo_verificacao: None,
                motivo: "Duplicidade".into(),
                codigo_motivo: Some("1".into()),
            },
            &ctx_para(&srv_canc.url, "3548708"),
        )
        .await
        .unwrap();
    assert_eq!(canc_out.status, Status::Cancelado);
    assert!(srv_canc.capturadas()[0].corpo.contains("CancelarNfseV3"));

    // Rejeição estruturada
    let resp_rej = "<EnviarLoteRpsResposta><ListaMensagemRetorno><MensagemRetorno><Codigo>E185</Codigo><Mensagem>Estrutura invalida</Mensagem></MensagemRetorno></ListaMensagemRetorno></EnviarLoteRpsResposta>";
    let srv_rej = MockHttp::iniciar(200, "text/xml; charset=utf-8", resp_rej);
    let rej_out = prov
        .emitir(
            &emit_input("3548708", "SP"),
            &ctx_para(&srv_rej.url, "3548708"),
        )
        .await
        .unwrap();
    assert_eq!(rej_out.status, Status::Rejeitado);
    assert_eq!(rej_out.motivo.as_deref(), Some("E185: Estrutura invalida"));
}

// ── 5. Envio incerto (sem reenvio automático após envio sair na rede) ───────

#[tokio::test]
async fn queda_de_rede_ou_http_503_apos_envio_retorna_envio_incerto() {
    // Queda abrupta após o envio chegar ao servidor
    let url_queda = MockHttp::iniciar_queda_apos_envio();
    let el = resolve_por_nome("EL").unwrap();
    let err_el = el
        .emitir(
            &emit_input("1100205", "RO"),
            &ctx_para(&url_queda, "1100205"),
        )
        .await
        .expect_err("queda após envio deve virar EnvioIncerto");
    assert!(
        matches!(err_el, MunError::EnvioIncerto { .. }),
        "esperado EnvioIncerto, veio: {err_el:?}"
    );

    // HTTP 503 sem XML estruturado no IPM
    let srv_503 = MockHttp::iniciar(503, "text/plain", "Service Unavailable");
    let ipm = resolve_por_nome("IPM").unwrap();
    let mut ctx_ipm = ctx_para(&srv_503.url, "4104808");
    ctx_ipm.credenciais = Some(CredenciaisProvedor {
        usuario: Some("06157250000116".into()),
        senha: Some("senha-teste".into()),
        ..Default::default()
    });
    let err_ipm = ipm
        .emitir(&emit_input("4104808", "PR"), &ctx_ipm)
        .await
        .expect_err("HTTP 503 sem retorno estruturado deve virar EnvioIncerto");
    assert!(
        matches!(err_ipm, MunError::EnvioIncerto { .. }),
        "esperado EnvioIncerto, veio: {err_ipm:?}"
    );
    // Garante que houve exatamente 1 envio (zero retry automático).
    assert_eq!(srv_503.capturadas().len(), 1);
}

// ── 6. Cobertura extra: IPM retenções/IBSCBS, EL lote/substituição, Salvador consulta por número, GINFES lote multi-RPS e mascaramento ─

#[tokio::test]
async fn ipm_retencoes_ibscbs_e_mascaramento_debug() {
    let prov = resolve("4214805").unwrap();
    assert_eq!(prov.nome(), "IPM");

    let resp_teste =
        "<retorno><mensagem><codigo>NFS-e válida para emissão.</codigo></mensagem></retorno>";
    let srv = MockHttp::iniciar(200, "application/xml; charset=utf-8", resp_teste);
    let mut ctx = ctx_para(&srv.url, "4214805");
    ctx.credenciais = Some(CredenciaisProvedor {
        usuario: Some("usuario-secreto-ipm".into()),
        senha: Some("senha-super-secreta".into()),
        ..Default::default()
    });
    // Confirma que Debug nunca vaza usuário, senha ou bytes do certificado
    let dbg = format!("{ctx:?}");
    assert!(!dbg.contains("usuario-secreto-ipm"));
    assert!(!dbg.contains("senha-super-secreta"));
    assert!(!dbg.contains("minhasenha"));

    let mut inp = emit_input("4214805", "SC");
    inp.rps.servico.valor_centavos = 100_000;
    inp.rps.servico.aliquota_iss = Some("2.50".into());
    inp.rps.servico.iss_retido = true;
    inp.rps.servico.valor_pis_centavos = 650;
    inp.rps.servico.valor_cofins_centavos = 3000;
    inp.rps.servico.nbs = Some("101011000".into());
    inp.rps.servico.ibscbs = Some(IbsCbsMunicipal {
        fin_nfse: Some("0".into()),
        ind_final: Some("0".into()),
        c_ind_op: Some("030101".into()),
        ind_dest: None,
        cst: Some("000".into()),
        c_class_trib: Some("000001".into()),
    });

    let out = prov.emitir(&inp, &ctx).await.unwrap();
    // Modo de teste IPM sem numero_nfse não pode devolver Status::Autorizado
    assert_eq!(out.status, Status::Rejeitado);
    assert_eq!(out.numero_nfse, None);
    assert_eq!(out.motivo.as_deref(), Some("NFS-e válida para emissão."));
    let body = &srv.capturadas()[0].corpo;
    assert!(body.contains("<cidade>8291</cidade>"));
    assert!(body.contains("<valor_issrf>25,00</valor_issrf>"));
    assert!(body.contains("<valor_pis>6,50</valor_pis>"));
    assert!(body.contains("<valor_cofins>30,00</valor_cofins>"));
    assert!(body.contains("<cLocalidadeIncid>4214805</cLocalidadeIncid>"));
    assert!(body.contains("<CST>000</CST>"));
    assert!(body.contains("<cClassTrib>000001</cClassTrib>"));
}

#[tokio::test]
async fn el_lote_substituicao_faixa_e_periodo() {
    let prov = resolve("1100205").unwrap();

    // Lote assíncrono
    let resp_lote = "<EnviarLoteRpsResposta><NumeroLote>9</NumeroLote><Protocolo>EL-PROT-9</Protocolo></EnviarLoteRpsResposta>";
    let srv_lote = MockHttp::iniciar(200, "text/xml; charset=utf-8", resp_lote);
    let base = emit_input("1100205", "RO");
    let lote_out = prov
        .emitir_lote(
            &LoteInput {
                numero_lote: 9,
                emitente: base.emitente.clone(),
                rps: vec![base.rps.clone()],
                modo_sincrono: false,
            },
            &ctx_para(&srv_lote.url, "1100205"),
        )
        .await
        .unwrap();
    assert_eq!(lote_out.status, Status::Processando);
    assert_eq!(lote_out.protocolo.as_deref(), Some("EL-PROT-9"));

    // Substituição
    let resp_subst = "<SubstituirNfseResposta><RetSubstituicao><NfseSubstituida><CompNfse><Nfse><InfNfse><Numero>10</Numero></InfNfse></Nfse></CompNfse></NfseSubstituida><NfseSubstituidora><CompNfse><Nfse><InfNfse><Numero>11</Numero><CodigoVerificacao>EL-11</CodigoVerificacao></InfNfse></Nfse></CompNfse></NfseSubstituidora></RetSubstituicao></SubstituirNfseResposta>";
    let srv_subst = MockHttp::iniciar(200, "text/xml; charset=utf-8", resp_subst);
    let subst_out = prov
        .substituir(
            &SubstituirInput {
                cancelamento: CancelInput {
                    numero_nfse: "10".into(),
                    codigo_verificacao: None,
                    motivo: "Correcao".into(),
                    codigo_motivo: Some("1".into()),
                },
                rps_substituto: base,
            },
            &ctx_para(&srv_subst.url, "1100205"),
        )
        .await
        .unwrap();
    assert_eq!(subst_out.status, Status::Autorizado);
    assert_eq!(subst_out.numero_nfse.as_deref(), Some("11"));

    // Consulta lote, faixa e período
    let resp_lista = "<ConsultarNfseFaixaResposta><ListaNfse><CompNfse><Nfse><InfNfse><Numero>11</Numero></InfNfse></Nfse></CompNfse></ListaNfse></ConsultarNfseFaixaResposta>";
    let srv_lista = MockHttp::iniciar(200, "text/xml; charset=utf-8", resp_lista);
    let ctx_l = ctx_para(&srv_lista.url, "1100205");
    assert_eq!(
        prov.consultar_lote("EL-PROT-9", &ctx_l)
            .await
            .unwrap()
            .notas
            .len(),
        1
    );
    assert_eq!(
        prov.consultar_por_faixa(
            &ConsultaFaixaInput {
                numero_inicial: 1,
                numero_final: Some(20),
                pagina: 1,
            },
            &ctx_l,
        )
        .await
        .unwrap()
        .notas
        .len(),
        1
    );
    assert_eq!(
        prov.consultar_por_periodo(
            &ConsultaPeriodoInput {
                data_inicial: "2026-12-01".into(),
                data_final: "2026-12-31".into(),
                pagina: 1,
                tipo_servico: TipoConsultaPeriodo::Tomado,
            },
            &ctx_l,
        )
        .await
        .unwrap()
        .notas
        .len(),
        1
    );
    assert!(
        srv_lista.capturadas()[2]
            .corpo
            .contains("ConsultarNfseServicoTomado")
    );
}

#[tokio::test]
async fn salvador_consulta_por_numero_situacao_lote_e_ginfes_lote_multi_rps() {
    // Salvador: consulta por número preenche link automaticamente e situação lote
    let ssa = resolve("2927408").unwrap();
    let resp_num = "<ConsultarNfseResposta><ListaNfse><CompNfse><Nfse><InfNfse><Numero>202600001</Numero><CodigoVerificacao>SSA-VER1</CodigoVerificacao></InfNfse></Nfse></CompNfse></ListaNfse></ConsultarNfseResposta>";
    let srv_num = MockHttp::iniciar(200, "text/xml; charset=utf-8", resp_num);
    let num_out = ssa
        .consultar("202600001", &ctx_para(&srv_num.url, "2927408"))
        .await
        .unwrap();
    assert_eq!(num_out.status, Status::Autorizado);
    assert!(
        num_out
            .link
            .as_deref()
            .unwrap()
            .contains("notaprintimg.aspx?ccm=12345678&nf=202600001&cod=SSA-VER1")
    );

    let resp_sit = "<ConsultarSituacaoLoteRpsResposta><NumeroLote>42</NumeroLote><Situacao>2</Situacao></ConsultarSituacaoLoteRpsResposta>";
    let srv_sit = MockHttp::iniciar(200, "text/xml; charset=utf-8", resp_sit);
    let sit = ssa
        .consultar_situacao_lote("SSA-PROT-42", &ctx_para(&srv_sit.url, "2927408"))
        .await
        .unwrap();
    assert_eq!(sit.situacao, SituacaoLote::NaoProcessado);

    // Ginfes: lote com 2 RPS assinados
    let ginfes = resolve("3548708").unwrap();
    let resp_lote = "<EnviarLoteRpsResposta><NumeroLote>55</NumeroLote><Protocolo>GIN-55</Protocolo></EnviarLoteRpsResposta>";
    let srv_gin = MockHttp::iniciar(200, "text/xml; charset=utf-8", resp_lote);
    let base = emit_input("3548708", "SP");
    let mut rps2 = base.rps.clone();
    rps2.numero = 43;
    let out_lote = ginfes
        .emitir_lote(
            &LoteInput {
                numero_lote: 55,
                emitente: base.emitente,
                rps: vec![base.rps, rps2],
                modo_sincrono: false,
            },
            &ctx_para(&srv_gin.url, "3548708"),
        )
        .await
        .unwrap();
    assert_eq!(out_lote.status, Status::Processando);
    assert_eq!(out_lote.protocolo.as_deref(), Some("GIN-55"));
    let corpo = &srv_gin.capturadas()[0].corpo;
    assert!(corpo.contains("QuantidadeRps&gt;2&lt;"));
    assert!(corpo.contains("#rps421"));
    assert!(corpo.contains("#rps431"));
    assert!(corpo.contains("#lote55"));
}

// ── 7. Regressão dos 5 pontos de segurança e integridade ────────────────────

#[tokio::test]
async fn isolamento_rede_intercepta_host_invalid_sem_saida_externa() {
    let escopo = common::escopo_rede_bloqueada().await;
    let prov = resolve("4104808").unwrap();
    let mut ctx = ctx_para("https://isolamento-teste.invalid/ws", "4104808");
    ctx.credenciais = Some(CredenciaisProvedor {
        usuario: Some("06157250000116".into()),
        senha: Some("senha-teste".into()),
        ..Default::default()
    });
    let err = prov
        .consultar("VER-INVALID", &ctx)
        .await
        .expect_err("host .invalid deve ser bloqueado pelo proxy local");
    assert!(
        matches!(err, MunError::Transporte(_)),
        "esperado MunError::Transporte no bloqueio do proxy, veio {err:?}"
    );
    let tentativas = escopo.tentativas();
    assert!(
        tentativas
            .iter()
            .any(|t| t.contains("isolamento-teste.invalid")),
        "proxy de bloqueio deveria registrar tentativa para isolamento-teste.invalid, veio: {tentativas:?}"
    );
}

#[tokio::test]
async fn item1_el_homologacao_sem_override_recusa_antes_da_rede_e_catalogo_nao_aponta_producao() {
    use fiscal_nfse_mun::catalog::{DestinoNfse, resolve_municipio};
    use fiscal_nfse_mun::providers::El;

    let escopo = common::escopo_rede_bloqueada().await;

    // Nenhum endereço de produção pode constar no campo de homologação.
    assert!(
        !El::ENDPOINTS.homologacao.contains("producao"),
        "El::ENDPOINTS.homologacao não pode apontar para produção: {:?}",
        El::ENDPOINTS.homologacao
    );
    match resolve_municipio("1100205") {
        Some(DestinoNfse::Municipal(b)) => {
            assert!(
                !b.endpoint_homologacao.contains("producao"),
                "catálogo de Porto Velho não pode ter URL de produção em homologação: {:?}",
                b.endpoint_homologacao
            );
        }
        outro => panic!("esperado Municipal(EL) para 1100205, veio {outro:?}"),
    }

    let prov = resolve("1100205").unwrap();
    let mut ctx_hom = ProviderCtx::novo(Ambiente::Homologacao, pfx_teste(), "minhasenha");
    ctx_hom.cnpj = Some("06157250000116".into());
    ctx_hom.inscricao_municipal = Some("12345678".into());
    ctx_hom.codigo_municipio = Some("1100205".into());
    // Sem endpoint_override: todas as operações em homologação devem falhar com Validacao antes da rede.
    let err_emit = prov
        .emitir(&emit_input("1100205", "RO"), &ctx_hom)
        .await
        .expect_err("EL em homologação sem endpoint_override deve recusar emissão");
    escopo.assert_nenhuma_tentativa_externa();
    assert!(
        matches!(err_emit, MunError::Validacao(_)),
        "esperado MunError::Validacao, veio {err_emit:?}"
    );

    let err_canc = prov
        .cancelar(
            &CancelInput {
                numero_nfse: "1".into(),
                codigo_verificacao: None,
                motivo: "Teste".into(),
                codigo_motivo: Some("1".into()),
            },
            &ctx_hom,
        )
        .await
        .expect_err("EL em homologação sem endpoint_override deve recusar cancelamento");
    escopo.assert_nenhuma_tentativa_externa();
    assert!(
        matches!(err_canc, MunError::Validacao(_)),
        "esperado MunError::Validacao, veio {err_canc:?}"
    );

    let err_cons = prov
        .consultar_lote("PROT-1", &ctx_hom)
        .await
        .expect_err("EL em homologação sem endpoint_override deve recusar consulta");
    escopo.assert_nenhuma_tentativa_externa();
    assert!(
        matches!(err_cons, MunError::Validacao(_)),
        "esperado MunError::Validacao, veio {err_cons:?}"
    );
}

#[tokio::test]
async fn item2_ipm_cancelamento_em_homologacao_sem_override_recusa_sem_rede() {
    let escopo = common::escopo_rede_bloqueada().await;
    let prov = resolve("4104808").unwrap();
    let mut ctx_hom = ProviderCtx::novo(Ambiente::Homologacao, pfx_teste(), "minhasenha");
    ctx_hom.cnpj = Some("06157250000116".into());
    ctx_hom.inscricao_municipal = Some("12345678".into());
    ctx_hom.codigo_municipio = Some("4104808".into());
    ctx_hom.credenciais = Some(CredenciaisProvedor {
        usuario: Some("06157250000116".into()),
        senha: Some("senha-teste".into()),
        ..Default::default()
    });

    let err = prov
        .cancelar(
            &CancelInput {
                numero_nfse: "1293".into(),
                codigo_verificacao: None,
                motivo: "Teste homologacao".into(),
                codigo_motivo: None,
            },
            &ctx_hom,
        )
        .await
        .expect_err("IPM cancelar em homologação sem endpoint_override deve ser recusado");
    escopo.assert_nenhuma_tentativa_externa();
    assert!(
        matches!(err, MunError::Validacao(_)),
        "esperado MunError::Validacao antes da rede, veio {err:?}"
    );
}

#[tokio::test]
async fn item3_municipio_sem_mapeamento_ou_de_outro_provedor_recusado_sem_envio() {
    let escopo = common::escopo_rede_bloqueada().await;
    let mock = MockHttp::iniciar(200, "text/xml; charset=utf-8", "<ok/>");

    // 1. IPM: município não mapeado sem endpoint_override deve falhar antes da rede
    let ipm = resolve_por_nome("IPM").unwrap();
    let mut ctx_ipm_unmapped = ProviderCtx::novo(Ambiente::Producao, pfx_teste(), "minhasenha");
    ctx_ipm_unmapped.cnpj = Some("06157250000116".into());
    ctx_ipm_unmapped.codigo_municipio = Some("4202909".into());
    ctx_ipm_unmapped.codigo_tom = Some("8055".into());
    ctx_ipm_unmapped.credenciais = Some(CredenciaisProvedor {
        usuario: Some("06157250000116".into()),
        senha: Some("senha-teste".into()),
        ..Default::default()
    });
    let err_ipm_unmapped = ipm
        .emitir(&emit_input("4202909", "SC"), &ctx_ipm_unmapped)
        .await
        .expect_err("IPM não deve cair no endereço de Cascavel para cidade não mapeada");
    assert!(
        matches!(
            err_ipm_unmapped,
            MunError::MunicipioNaoSuportado(_) | MunError::Validacao(_)
        ),
        "esperado erro tipado pré-rede, veio {err_ipm_unmapped:?}"
    );

    // 2. IPM: município mapeado para outro provedor (3550308 SAOPAULO) recusado mesmo com override
    let mut ctx_ipm_outro = ctx_para(&mock.url, "3550308");
    ctx_ipm_outro.codigo_tom = Some("7107".into());
    ctx_ipm_outro.credenciais = ctx_ipm_unmapped.credenciais.clone();
    let err_ipm_outro = ipm
        .emitir(&emit_input("3550308", "SP"), &ctx_ipm_outro)
        .await
        .expect_err("IPM deve recusar município de outro provedor");
    assert!(matches!(err_ipm_outro, MunError::MunicipioNaoSuportado(_)));

    // 3. IPM cancelar sem codigo_municipio não pode assumir Cascavel
    let mut ctx_ipm_sem_mun = ctx_para(&mock.url, "4104808");
    ctx_ipm_sem_mun.codigo_municipio = None;
    ctx_ipm_sem_mun.endpoint_override = None;
    ctx_ipm_sem_mun.ambiente = Ambiente::Producao;
    ctx_ipm_sem_mun.credenciais = ctx_ipm_unmapped.credenciais.clone();
    let err_ipm_sem_mun = ipm
        .cancelar(
            &CancelInput {
                numero_nfse: "10".into(),
                codigo_verificacao: None,
                motivo: "Teste".into(),
                codigo_motivo: None,
            },
            &ctx_ipm_sem_mun,
        )
        .await
        .expect_err("IPM cancelar sem codigo_municipio não deve assumir 4104808");
    assert!(matches!(
        err_ipm_sem_mun,
        MunError::Validacao(_) | MunError::MunicipioNaoSuportado(_)
    ));

    // 4. EL: município não mapeado sem override e município de outro provedor com override
    let el = resolve_por_nome("EL").unwrap();
    let mut ctx_el_unmapped = ProviderCtx::novo(Ambiente::Producao, pfx_teste(), "minhasenha");
    ctx_el_unmapped.cnpj = Some("06157250000116".into());
    ctx_el_unmapped.codigo_municipio = Some("4202909".into());
    let err_el_unmapped = el
        .emitir(&emit_input("4202909", "SC"), &ctx_el_unmapped)
        .await
        .expect_err("EL não deve cair no endereço de Porto Velho para cidade não mapeada");
    assert!(matches!(
        err_el_unmapped,
        MunError::MunicipioNaoSuportado(_) | MunError::Validacao(_)
    ));

    let err_el_outro = el
        .emitir(
            &emit_input("3550308", "SP"),
            &ctx_para(&mock.url, "3550308"),
        )
        .await
        .expect_err("EL deve recusar município mapeado para outro provedor");
    assert!(matches!(err_el_outro, MunError::MunicipioNaoSuportado(_)));

    let mut ctx_el_sem_mun = ctx_para(&mock.url, "1100205");
    ctx_el_sem_mun.codigo_municipio = None;
    let err_el_sem_mun = el
        .cancelar(
            &CancelInput {
                numero_nfse: "10".into(),
                codigo_verificacao: None,
                motivo: "Teste".into(),
                codigo_motivo: Some("1".into()),
            },
            &ctx_el_sem_mun,
        )
        .await
        .expect_err("EL cancelar sem codigo_municipio não deve assumir 1100205");
    assert!(matches!(err_el_sem_mun, MunError::Validacao(_)));

    // 5. ISSSalvador: município de outro provedor recusado sem envio
    let ssa = resolve_por_nome("ISSSalvador").unwrap();
    let err_ssa = ssa
        .emitir(
            &emit_input("3550308", "SP"),
            &ctx_para(&mock.url, "3550308"),
        )
        .await
        .expect_err("ISSSalvador deve recusar município de outro provedor");
    assert!(matches!(err_ssa, MunError::MunicipioNaoSuportado(_)));

    // 6. GINFES: município de outro provedor (3518800 Guarulhos -> Giss) e cancelar sem codigo_municipio
    let ginfes = resolve_por_nome("GINFES").unwrap();
    let err_gin_outro = ginfes
        .emitir(
            &emit_input("3518800", "SP"),
            &ctx_para(&mock.url, "3518800"),
        )
        .await
        .expect_err("GINFES deve recusar município mapeado para Giss");
    assert!(matches!(err_gin_outro, MunError::MunicipioNaoSuportado(_)));

    let mut ctx_gin_sem_mun = ctx_para(&mock.url, "3548708");
    ctx_gin_sem_mun.codigo_municipio = None;
    let err_gin_sem_mun = ginfes
        .cancelar(
            &CancelInput {
                numero_nfse: "10".into(),
                codigo_verificacao: None,
                motivo: "Teste".into(),
                codigo_motivo: Some("1".into()),
            },
            &ctx_gin_sem_mun,
        )
        .await
        .expect_err("GINFES cancelar sem codigo_municipio não deve assumir 3548708");
    assert!(matches!(err_gin_sem_mun, MunError::Validacao(_)));

    // Prova que nenhuma requisição chegou ao servidor mock nem saiu ao proxy externo.
    assert!(
        mock.capturadas().is_empty(),
        "nenhuma requisição podia ser enviada, mas foram enviadas: {:?}",
        mock.capturadas()
    );
    escopo.assert_nenhuma_tentativa_externa();
}

#[tokio::test]
async fn item4_entidades_xml_e_cdata_preservados_em_ipm_e_abrasf() {
    // 1. IPM: link com &amp; e mensagem com entidades nomeadas e numéricas
    let resp_ipm_ok = "<retorno>\
        <mensagem><codigo>00001 - Sucesso</codigo></mensagem>\
        <numero_nfse>1293</numero_nfse>\
        <link_nfse>https://cascavel.atende.net/?pg=autoatendimento&amp;id=abc&amp;v=1</link_nfse>\
        <cod_verificador_autenticidade>VER123</cod_verificador_autenticidade>\
    </retorno>";
    let srv_ipm_ok = MockHttp::iniciar(200, "application/xml; charset=utf-8", resp_ipm_ok);
    let ipm = resolve("4104808").unwrap();
    let mut ctx = ctx_para(&srv_ipm_ok.url, "4104808");
    ctx.credenciais = Some(CredenciaisProvedor {
        usuario: Some("06157250000116".into()),
        senha: Some("senha-teste".into()),
        ..Default::default()
    });
    let out = ipm
        .emitir(&emit_input("4104808", "PR"), &ctx)
        .await
        .unwrap();
    assert_eq!(
        out.link.as_deref(),
        Some("https://cascavel.atende.net/?pg=autoatendimento&id=abc&v=1")
    );

    let resp_ipm_rej = "<retorno><mensagem><codigo>00132 - Usu&#225;rio &amp; Senha inv&#xE1;lidos</codigo></mensagem></retorno>";
    let srv_ipm_rej = MockHttp::iniciar(200, "application/xml; charset=utf-8", resp_ipm_rej);
    ctx.endpoint_override = Some(srv_ipm_rej.url.clone());
    let rej = ipm
        .emitir(&emit_input("4104808", "PR"), &ctx)
        .await
        .unwrap();
    assert_eq!(rej.status, Status::Rejeitado);
    assert_eq!(
        rej.motivo.as_deref(),
        Some("00132: Usuário & Senha inválidos")
    );

    // 2. ABRASF (usado por EL, Salvador e Ginfes): entidades nomeadas/numéricas e CDATA
    let resp_abrasf_ok = "<GerarNfseResposta><ListaNfse><CompNfse><Nfse><InfNfse><Numero>50</Numero><Url>https://nfse.exemplo.gov.br/nota?n=50&amp;cod=XY</Url></InfNfse></Nfse></CompNfse></ListaNfse></GerarNfseResposta>";
    let srv_el_ok = MockHttp::iniciar(200, "text/xml; charset=utf-8", resp_abrasf_ok);
    let el = resolve("1100205").unwrap();
    let el_out = el
        .emitir(
            &emit_input("1100205", "RO"),
            &ctx_para(&srv_el_ok.url, "1100205"),
        )
        .await
        .unwrap();
    assert_eq!(
        el_out.link.as_deref(),
        Some("https://nfse.exemplo.gov.br/nota?n=50&cod=XY")
    );

    let resp_abrasf_rej = "<GerarNfseResposta><ListaMensagemRetorno><MensagemRetorno><Codigo>E160</Codigo><Mensagem><![CDATA[Erro em A & B]]> &#40;detalhe&#41;</Mensagem></MensagemRetorno></ListaMensagemRetorno></GerarNfseResposta>";
    let srv_el_rej = MockHttp::iniciar(200, "text/xml; charset=utf-8", resp_abrasf_rej);
    let el_rej = el
        .emitir(
            &emit_input("1100205", "RO"),
            &ctx_para(&srv_el_rej.url, "1100205"),
        )
        .await
        .unwrap();
    assert_eq!(
        el_rej.motivo.as_deref(),
        Some("E160: Erro em A & B (detalhe)")
    );
}

#[tokio::test]
async fn item5_ipm_xml_truncado_ou_malformado_e_modo_teste_sem_numero() {
    let ipm = resolve("4104808").unwrap();
    let cred = Some(CredenciaisProvedor {
        usuario: Some("06157250000116".into()),
        senha: Some("senha-teste".into()),
        ..Default::default()
    });

    // 1. XML truncado na emissão -> EnvioIncerto (jamais Autorizado)
    let srv_trunc = MockHttp::iniciar(
        200,
        "application/xml; charset=utf-8",
        "<retorno><numero_nfse>1293</numero_nfse><link_nfse>https://cortado",
    );
    let mut ctx = ctx_para(&srv_trunc.url, "4104808");
    ctx.credenciais = cred.clone();
    let err_emit = ipm
        .emitir(&emit_input("4104808", "PR"), &ctx)
        .await
        .expect_err("XML truncado em emitir deve virar EnvioIncerto");
    assert!(
        matches!(err_emit, MunError::EnvioIncerto { .. }),
        "esperado EnvioIncerto, veio {err_emit:?}"
    );

    // 2. XML truncado no cancelamento -> EnvioIncerto (jamais Cancelado)
    let srv_trunc_canc = MockHttp::iniciar(
        200,
        "application/xml; charset=utf-8",
        "<retorno><mensagem><codigo>00001 - Sucesso</codigo>",
    );
    let mut ctx_canc = ctx_para(&srv_trunc_canc.url, "4104808");
    ctx_canc.credenciais = cred.clone();
    let err_canc = ipm
        .cancelar(
            &CancelInput {
                numero_nfse: "1293".into(),
                codigo_verificacao: None,
                motivo: "Teste".into(),
                codigo_motivo: None,
            },
            &ctx_canc,
        )
        .await
        .expect_err("XML truncado em cancelar deve virar EnvioIncerto");
    assert!(
        matches!(err_canc, MunError::EnvioIncerto { .. }),
        "esperado EnvioIncerto, veio {err_canc:?}"
    );

    // 3. XML truncado na consulta -> MunError::Xml
    let err_cons = ipm
        .consultar("VER123", &ctx)
        .await
        .expect_err("XML truncado em consultar deve retornar erro de leitura XML");
    assert!(
        matches!(err_cons, MunError::Xml(_)),
        "esperado MunError::Xml, veio {err_cons:?}"
    );

    // 4. Modo de teste IPM sem número de nota NÃO pode parecer Status::Autorizado
    let srv_teste = MockHttp::iniciar(
        200,
        "application/xml; charset=utf-8",
        "<retorno><mensagem><codigo>NFS-e válida para emissão.</codigo></mensagem></retorno>",
    );
    let mut ctx_teste = ctx_para(&srv_teste.url, "4104808");
    ctx_teste.credenciais = cred;
    let out_teste = ipm
        .emitir(&emit_input("4104808", "PR"), &ctx_teste)
        .await
        .unwrap();
    assert_ne!(
        out_teste.status,
        Status::Autorizado,
        "modo de teste sem número de nota não pode devolver Status::Autorizado"
    );
    assert_eq!(out_teste.numero_nfse, None);
    assert_eq!(
        out_teste.motivo.as_deref(),
        Some("NFS-e válida para emissão.")
    );
}
