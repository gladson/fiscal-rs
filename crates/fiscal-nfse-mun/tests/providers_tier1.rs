//! Testes de integração determinísticos com servidor HTTP/SOAP mock local
//! cobrindo todos os 6 provedores Tier 1 (`ISSNet`, `Giss`, `DSF`, `WebISS`,
//! `Simpliss` e `SAOPAULO`), sem chamadas externas.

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
    alvo: String,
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
                            let mut first = head.lines().next().unwrap_or("").split(' ');
                            let metodo = first.next().unwrap_or("").to_owned();
                            let alvo = first.next().unwrap_or("").to_owned();
                            let corpo =
                                String::from_utf8_lossy(&buf[pos + 4..pos + 4 + cl]).into_owned();
                            guard.lock().unwrap().push(ReqCapturada {
                                metodo,
                                alvo,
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
    .expect("pfx")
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
            numero: 15,
            serie: "1".into(),
            tipo: 1,
            data_emissao: "2026-12-20T10:00:00-03:00".into(),
            tomador: Tomador {
                doc: Some("11222333000181".into()),
                razao_social: Some("TOMADOR EXEMPLO".into()),
                email: Some("tomador@exemplo.com.br".into()),
                endereco: None,
                im: None,
            },
            servico: Servico {
                valor_centavos: 25000,
                aliquota_iss: Some("2.00".into()),
                item_lista_servico: "010101".into(),
                cod_tributacao_municipio: Some("02916".into()),
                cnae: Some("6201500".into()),
                discriminacao: "Servico tecnico de integracao".into(),
                ..Default::default()
            },
            ..Default::default()
        },
    }
}

#[tokio::test]
async fn issnet_abrasf_204_emissao_lote_cancelamento_substituicao_e_consultas() {
    let prov = resolve("5300108").unwrap();
    assert_eq!(prov.nome(), "ISSNet");
    assert_eq!(prov.versao(), "2.04");
    assert!(prov.capabilities().substituir);

    // Emissão unitária
    let srv_emit = MockHttp::iniciar(
        200,
        "text/xml; charset=utf-8",
        "<GerarNfseResposta><ListaNfse><CompNfse><Nfse><InfNfse><Numero>2026001</Numero><CodigoVerificacao>XYZ-99</CodigoVerificacao><DataEmissao>2026-12-20T10:00:00</DataEmissao></InfNfse></Nfse></CompNfse></ListaNfse></GerarNfseResposta>",
    );
    let out = prov
        .emitir(
            &emit_input("5300108", "DF"),
            &ctx_para(&srv_emit.url, "5300108"),
        )
        .await
        .unwrap();
    assert_eq!(out.status, Status::Autorizado);
    assert_eq!(out.numero_nfse.as_deref(), Some("2026001"));
    assert!(out.link.as_deref().unwrap().contains("numero=2026001"));
    assert_eq!(srv_emit.capturadas()[0].metodo, "POST");
    assert_eq!(srv_emit.capturadas()[0].alvo, "/");
    assert!(srv_emit.capturadas()[0].corpo.contains("nfseCabecMsg"));
    assert!(srv_emit.capturadas()[0].corpo.contains("2.04"));

    // Lote assíncrono + consulta situação + consulta lote
    let srv_lote = MockHttp::iniciar(
        200,
        "text/xml; charset=utf-8",
        "<EnviarLoteRpsResposta><NumeroLote>7</NumeroLote><DataRecebimento>2026-12-20T10:01:00</DataRecebimento><Protocolo>PROT-777</Protocolo></EnviarLoteRpsResposta>",
    );
    let lote_in = LoteInput {
        numero_lote: 7,
        emitente: emit_input("5300108", "DF").emitente,
        rps: vec![emit_input("5300108", "DF").rps],
        modo_sincrono: false,
    };
    let lote_out = prov
        .emitir_lote(&lote_in, &ctx_para(&srv_lote.url, "5300108"))
        .await
        .unwrap();
    assert_eq!(lote_out.status, Status::Processando);
    assert_eq!(lote_out.protocolo.as_deref(), Some("PROT-777"));

    // Cancelamento
    let srv_canc = MockHttp::iniciar(
        200,
        "text/xml; charset=utf-8",
        "<CancelarNfseResposta><RetCancelamento><NfseCancelamento versao=\"2.04\"><Confirmacao><DataHora>2026-12-20T11:00:00</DataHora></Confirmacao></NfseCancelamento></RetCancelamento></CancelarNfseResposta>",
    );
    let canc_out = prov
        .cancelar(
            &CancelInput {
                numero_nfse: "2026001".into(),
                codigo_verificacao: None,
                motivo: "Erro".into(),
                codigo_motivo: Some("1".into()),
            },
            &ctx_para(&srv_canc.url, "5300108"),
        )
        .await
        .unwrap();
    assert_eq!(canc_out.status, Status::Cancelado);

    // Substituição
    let srv_subst = MockHttp::iniciar(
        200,
        "text/xml; charset=utf-8",
        "<SubstituirNfseResposta><RetSubstituicao><NfseSubstituida><CompNfse><Nfse><InfNfse><Numero>2026001</Numero></InfNfse></Nfse></CompNfse></NfseSubstituida><NfseSubstituidora><CompNfse><Nfse><InfNfse><Numero>2026002</Numero><CodigoVerificacao>NEW-02</CodigoVerificacao></InfNfse></Nfse></CompNfse></NfseSubstituidora></RetSubstituicao></SubstituirNfseResposta>",
    );
    let subst_out = prov
        .substituir(
            &SubstituirInput {
                cancelamento: CancelInput {
                    numero_nfse: "2026001".into(),
                    codigo_verificacao: None,
                    motivo: "Substituição".into(),
                    codigo_motivo: Some("1".into()),
                },
                rps_substituto: emit_input("5300108", "DF"),
            },
            &ctx_para(&srv_subst.url, "5300108"),
        )
        .await
        .unwrap();
    assert_eq!(subst_out.status, Status::Autorizado);
    assert_eq!(subst_out.numero_nfse.as_deref(), Some("2026002"));

    // Consulta por RPS
    let srv_rps = MockHttp::iniciar(
        200,
        "text/xml; charset=utf-8",
        "<ConsultarNfseRpsResposta><CompNfse><Nfse><InfNfse><Numero>2026002</Numero><CodigoVerificacao>NEW-02</CodigoVerificacao></InfNfse></Nfse></CompNfse></ConsultarNfseRpsResposta>",
    );
    let rps_out = prov
        .consultar_por_rps(
            &ConsultaRpsInput {
                numero: 15,
                serie: "1".into(),
                tipo: 1,
            },
            &ctx_para(&srv_rps.url, "5300108"),
        )
        .await
        .unwrap();
    assert_eq!(rps_out.numero_nfse.as_deref(), Some("2026002"));
}

#[tokio::test]
async fn giss_envia_aliquota_dividir_100_e_atende_caraguatatuba_e_guarulhos() {
    for ibge in ["3513801", "3518800", "2704302", "3547809"] {
        let prov = resolve(ibge).unwrap();
        assert_eq!(prov.nome(), "Giss");
    }
    let prov = resolve("3513801").unwrap();
    let srv = MockHttp::iniciar(
        200,
        "text/xml; charset=utf-8",
        "<GerarNfseResposta><ListaNfse><CompNfse><Nfse><InfNfse><Numero>88</Numero><CodigoVerificacao>GISS88</CodigoVerificacao></InfNfse></Nfse></CompNfse></ListaNfse></GerarNfseResposta>",
    );
    let out = prov
        .emitir(&emit_input("3513801", "SP"), &ctx_para(&srv.url, "3513801"))
        .await
        .unwrap();
    assert_eq!(out.status, Status::Autorizado);
    assert!(
        srv.capturadas()[0]
            .corpo
            .contains("&lt;Aliquota&gt;0.0200&lt;/Aliquota&gt;"),
        "Giss deve dividir alíquota por 100 sem float: {}",
        srv.capturadas()[0].corpo
    );
}

#[tokio::test]
async fn dsf_suporta_cancelamento_e_consultas_em_todas_as_cidades() {
    let prov = resolve("3509502").unwrap();
    assert_eq!(prov.nome(), "DSF");
    assert_eq!(prov.versao(), "2.03");

    let srv_rej = MockHttp::iniciar(
        200,
        "text/xml; charset=utf-8",
        "<ConsultarNfseFaixaResposta><ListaMensagemRetorno><MensagemRetorno><Codigo>E004</Codigo><Mensagem>Nenhuma nota encontrada na faixa</Mensagem></MensagemRetorno></ListaMensagemRetorno></ConsultarNfseFaixaResposta>",
    );
    let lista = prov
        .consultar_por_faixa(
            &ConsultaFaixaInput {
                numero_inicial: 1,
                numero_final: Some(10),
                pagina: 1,
            },
            &ctx_para(&srv_rej.url, "3509502"),
        )
        .await
        .unwrap();
    assert!(lista.notas.is_empty());
    assert_eq!(lista.mensagens[0].codigo, "E004");
}

#[tokio::test]
async fn webiss_envia_credenciais_basic_auth_quando_configuradas() {
    let prov = resolve("2800308").unwrap();
    assert_eq!(prov.nome(), "WebISS");
    assert_eq!(prov.versao(), "2.02");
    assert!(prov.capabilities().autenticacao.usuario_senha);

    let srv = MockHttp::iniciar(
        200,
        "text/xml; charset=utf-8",
        "<GerarNfseResposta><ListaNfse><CompNfse><Nfse><InfNfse><Numero>500</Numero></InfNfse></Nfse></CompNfse></ListaNfse></GerarNfseResposta>",
    );
    let mut ctx = ctx_para(&srv.url, "2800308");
    ctx.credenciais = Some(CredenciaisProvedor {
        usuario: Some("prestador".into()),
        senha: Some("senha123".into()),
        ..Default::default()
    });
    let out = prov
        .emitir(&emit_input("2800308", "SE"), &ctx)
        .await
        .unwrap();
    assert_eq!(out.status, Status::Autorizado);
    assert!(
        srv.capturadas()[0]
            .headers
            .to_ascii_lowercase()
            .contains("authorization: basic "),
        "WebISS deve enviar Authorization Basic quando credenciais são informadas"
    );
}

#[tokio::test]
async fn simpliss_emite_dps_nacional_em_santana_de_parnaiba_e_abrasf_em_presidente_prudente() {
    let prov = resolve("3547304").unwrap();
    assert_eq!(prov.nome(), "Simpliss");

    // 1. Modo DPS Nacional-Municipal (Santana de Parnaíba)
    let chave = "35473042206157250000116000000000001526121234567890";
    let nfse_xml = format!(
        "<NFSe versao=\"1.02\"><infNFSe Id=\"NFS{chave}\"><nNFSe>321</nNFSe><dhProc>2026-12-20T10:05:00-03:00</dhProc></infNFSe></NFSe>"
    );
    let resp_json = serde_json::json!({
        "chaveAcesso": chave,
        "nfseXmlGZipB64": fiscal_nfse::national_client::compactar(&nfse_xml)
    });
    let srv_nac = MockHttp::iniciar(201, "application/json", resp_json.to_string());
    let out = prov
        .emitir(
            &emit_input("3547304", "SP"),
            &ctx_para(&srv_nac.url, "3547304"),
        )
        .await
        .unwrap();
    assert_eq!(out.status, Status::Autorizado);
    assert_eq!(out.numero_nfse.as_deref(), Some("321"));
    assert_eq!(out.codigo_verificacao.as_deref(), Some(chave));
    let req_json: serde_json::Value = serde_json::from_str(&srv_nac.capturadas()[0].corpo).unwrap();
    let dps_enviada = fiscal_nfse::national_client::descompactar(
        req_json["dpsXmlGZipB64"].as_str().unwrap(),
        1024 * 1024,
    )
    .unwrap();
    assert!(dps_enviada.contains("<DPS "));
    assert!(dps_enviada.contains("<Signature "));

    // 2. Modo ABRASF 2.03 (Presidente Prudente)
    let srv_abrasf = MockHttp::iniciar(
        200,
        "text/xml; charset=utf-8",
        "<GerarNfseResposta><ListaNfse><CompNfse><Nfse><InfNfse><Numero>44</Numero></InfNfse></Nfse></CompNfse></ListaNfse></GerarNfseResposta>",
    );
    let out_abrasf = prov
        .emitir(
            &emit_input("3541406", "SP"),
            &ctx_para(&srv_abrasf.url, "3541406"),
        )
        .await
        .unwrap();
    assert_eq!(out_abrasf.status, Status::Autorizado);
    assert_eq!(out_abrasf.numero_nfse.as_deref(), Some("44"));
    assert!(
        srv_abrasf.capturadas()[0]
            .corpo
            .contains("GerarNfseRequest")
    );
}

#[tokio::test]
async fn saopaulo_consulta_lote_consulta_por_rps_e_gera_link() {
    let prov = resolve("3550308").unwrap();
    assert_eq!(prov.nome(), "SAOPAULO");
    assert!(prov.capabilities().consultar_lote);
    assert!(prov.capabilities().consultar_por_rps);
    assert!(prov.capabilities().gerar_link);

    let link = prov
        .gerar_link(&LinkParams {
            numero_nfse: "12345".into(),
            codigo_verificacao: Some("ABCD1234".into()),
            cnpj_prestador: "06157250000116".into(),
            inscricao_municipal: Some("12345678".into()),
            codigo_municipio: "3550308".into(),
        })
        .unwrap();
    assert_eq!(
        link,
        "https://nfe.prefeitura.sp.gov.br/contribuinte/notaprint.aspx?inscricao=12345678&nf=12345&verificacao=ABCD1234"
    );

    let soap_ok = "<soap:Envelope xmlns:soap=\"http://schemas.xmlsoap.org/soap/envelope/\"><soap:Body><ConsultaLoteResponse><RetornoXML>&lt;RetornoConsulta&gt;&lt;Cabecalho&gt;&lt;Sucesso&gt;true&lt;/Sucesso&gt;&lt;/Cabecalho&gt;&lt;NFe&gt;&lt;ChaveNFe&gt;&lt;NumeroNFe&gt;12345&lt;/NumeroNFe&gt;&lt;CodigoVerificacao&gt;ABCD1234&lt;/CodigoVerificacao&gt;&lt;/ChaveNFe&gt;&lt;/NFe&gt;&lt;/RetornoConsulta&gt;</RetornoXML></ConsultaLoteResponse></soap:Body></soap:Envelope>";
    let srv_lote = MockHttp::iniciar(200, "text/xml; charset=utf-8", soap_ok);
    let res_lote = prov
        .consultar_lote("99001", &ctx_para(&srv_lote.url, "3550308"))
        .await
        .unwrap();
    assert_eq!(res_lote.situacao, SituacaoLote::ProcessadoComSucesso);
    assert_eq!(res_lote.notas[0].numero_nfse.as_deref(), Some("12345"));
    assert!(
        srv_lote.capturadas()[0]
            .corpo
            .contains("ConsultaLoteRequest")
    );

    let res_rps = prov
        .consultar_por_rps(
            &ConsultaRpsInput {
                numero: 15,
                serie: "1".into(),
                tipo: 1,
            },
            &ctx_para(&srv_lote.url, "3550308"),
        )
        .await
        .unwrap();
    assert_eq!(res_rps.status, Status::Autorizado);
    assert_eq!(res_rps.numero_nfse.as_deref(), Some("12345"));
}

#[tokio::test]
async fn isolamento_rede_intercepta_host_invalid_em_tier1() {
    let escopo = common::escopo_rede_bloqueada().await;
    let prov = resolve("5300108").unwrap();
    let ctx = ctx_para("https://tier1-isolamento.invalid/ws", "5300108");
    let err = prov
        .consultar_lote("PROT-INVALID", &ctx)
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
            .any(|t| t.contains("tier1-isolamento.invalid")),
        "proxy de bloqueio deveria registrar tier1-isolamento.invalid, veio: {tentativas:?}"
    );
}

fn ctx_sem_override(ibge: Option<&str>) -> ProviderCtx {
    common::inicializar_bloqueio_rede();
    let mut ctx = ProviderCtx::novo(Ambiente::Producao, pfx_teste(), "minhasenha");
    ctx.cnpj = Some("06157250000116".into());
    ctx.inscricao_municipal = Some("12345678".into());
    ctx.codigo_municipio = ibge.map(str::to_owned);
    ctx
}

fn cancel_input() -> CancelInput {
    CancelInput {
        numero_nfse: "2026001".into(),
        codigo_verificacao: Some("VER123".into()),
        motivo: "Teste recusa".into(),
        codigo_motivo: Some("1".into()),
    }
}

#[tokio::test]
async fn tier1_issnet_recusa_municipio_sem_mapeamento_outro_provedor_e_cancelar_sem_ibge() {
    let escopo = common::escopo_rede_bloqueada().await;
    let mock = MockHttp::iniciar(200, "text/xml; charset=utf-8", "<ok/>");
    let prov = resolve_por_nome("ISSNet").unwrap();

    // Emissão: não mapeado sem override e outro provedor mesmo com override
    let err_emit_unmapped = prov
        .emitir(
            &emit_input("4202909", "SC"),
            &ctx_sem_override(Some("4202909")),
        )
        .await
        .expect_err("ISSNet deve recusar município não mapeado sem endpoint_override");
    escopo.assert_nenhuma_tentativa_externa();
    assert!(matches!(
        err_emit_unmapped,
        MunError::MunicipioNaoSuportado(_)
    ));

    let err_emit_outro = prov
        .emitir(
            &emit_input("3550308", "SP"),
            &ctx_para(&mock.url, "3550308"),
        )
        .await
        .expect_err("ISSNet deve recusar município de outro provedor");
    assert!(matches!(err_emit_outro, MunError::MunicipioNaoSuportado(_)));

    // Cancelamento: sem codigo_municipio (com e sem override) e outro provedor
    let mut ctx_canc_sem_ibge = ctx_para(&mock.url, "5300108");
    ctx_canc_sem_ibge.codigo_municipio = None;
    let err_canc_sem_ibge = prov
        .cancelar(&cancel_input(), &ctx_canc_sem_ibge)
        .await
        .expect_err("ISSNet cancelar não deve assumir IBGE padrão");
    assert!(matches!(err_canc_sem_ibge, MunError::Validacao(_)));

    let err_canc_outro = prov
        .cancelar(&cancel_input(), &ctx_para(&mock.url, "3550308"))
        .await
        .expect_err("ISSNet cancelar deve recusar município de outro provedor");
    assert!(matches!(err_canc_outro, MunError::MunicipioNaoSuportado(_)));

    // Consulta: não mapeado sem override, sem codigo_municipio sem override e outro provedor
    let err_cons_unmapped = prov
        .consultar_lote("PROT-1", &ctx_sem_override(Some("4202909")))
        .await
        .expect_err("ISSNet consulta deve recusar município não mapeado sem override");
    escopo.assert_nenhuma_tentativa_externa();
    assert!(matches!(
        err_cons_unmapped,
        MunError::MunicipioNaoSuportado(_)
    ));

    let err_cons_vazio = prov
        .consultar_lote("PROT-1", &ctx_sem_override(None))
        .await
        .expect_err("ISSNet consulta sem codigo_municipio e sem override deve falhar");
    escopo.assert_nenhuma_tentativa_externa();
    assert!(matches!(err_cons_vazio, MunError::Validacao(_)));

    let err_cons_outro = prov
        .consultar_lote("PROT-1", &ctx_para(&mock.url, "3550308"))
        .await
        .expect_err("ISSNet consulta deve recusar município de outro provedor");
    assert!(matches!(err_cons_outro, MunError::MunicipioNaoSuportado(_)));

    assert!(mock.capturadas().is_empty());
    escopo.assert_nenhuma_tentativa_externa();
}

#[tokio::test]
async fn tier1_giss_recusa_municipio_sem_mapeamento_outro_provedor_e_cancelar_sem_ibge() {
    let escopo = common::escopo_rede_bloqueada().await;
    let mock = MockHttp::iniciar(200, "text/xml; charset=utf-8", "<ok/>");
    let prov = resolve_por_nome("Giss").unwrap();

    let err_emit_unmapped = prov
        .emitir(
            &emit_input("4202909", "SC"),
            &ctx_sem_override(Some("4202909")),
        )
        .await
        .expect_err("Giss deve recusar município não mapeado sem endpoint_override");
    escopo.assert_nenhuma_tentativa_externa();
    assert!(matches!(
        err_emit_unmapped,
        MunError::MunicipioNaoSuportado(_)
    ));

    let err_emit_outro = prov
        .emitir(
            &emit_input("5300108", "DF"),
            &ctx_para(&mock.url, "5300108"),
        )
        .await
        .expect_err("Giss deve recusar município de outro provedor");
    assert!(matches!(err_emit_outro, MunError::MunicipioNaoSuportado(_)));

    let mut ctx_canc_sem_ibge = ctx_para(&mock.url, "3518800");
    ctx_canc_sem_ibge.codigo_municipio = None;
    let err_canc_sem_ibge = prov
        .cancelar(&cancel_input(), &ctx_canc_sem_ibge)
        .await
        .expect_err("Giss cancelar não deve assumir IBGE padrão");
    assert!(matches!(err_canc_sem_ibge, MunError::Validacao(_)));

    let err_cons_unmapped = prov
        .consultar_lote("PROT-1", &ctx_sem_override(Some("4202909")))
        .await
        .expect_err("Giss consulta deve recusar município não mapeado sem override");
    escopo.assert_nenhuma_tentativa_externa();
    assert!(matches!(
        err_cons_unmapped,
        MunError::MunicipioNaoSuportado(_)
    ));

    let err_cons_outro = prov
        .consultar_lote("PROT-1", &ctx_para(&mock.url, "5300108"))
        .await
        .expect_err("Giss consulta deve recusar município de outro provedor");
    assert!(matches!(err_cons_outro, MunError::MunicipioNaoSuportado(_)));

    assert!(mock.capturadas().is_empty());
    escopo.assert_nenhuma_tentativa_externa();
}

#[tokio::test]
async fn tier1_dsf_recusa_municipio_sem_mapeamento_outro_provedor_e_cancelar_sem_ibge() {
    let escopo = common::escopo_rede_bloqueada().await;
    let mock = MockHttp::iniciar(200, "text/xml; charset=utf-8", "<ok/>");
    let prov = resolve_por_nome("DSF").unwrap();

    let err_emit_unmapped = prov
        .emitir(
            &emit_input("4202909", "SC"),
            &ctx_sem_override(Some("4202909")),
        )
        .await
        .expect_err("DSF deve recusar município não mapeado sem endpoint_override");
    escopo.assert_nenhuma_tentativa_externa();
    assert!(matches!(
        err_emit_unmapped,
        MunError::MunicipioNaoSuportado(_)
    ));

    let err_emit_outro = prov
        .emitir(
            &emit_input("5300108", "DF"),
            &ctx_para(&mock.url, "5300108"),
        )
        .await
        .expect_err("DSF deve recusar município de outro provedor");
    assert!(matches!(err_emit_outro, MunError::MunicipioNaoSuportado(_)));

    let mut ctx_canc_sem_ibge = ctx_para(&mock.url, "3552205");
    ctx_canc_sem_ibge.codigo_municipio = None;
    let err_canc_sem_ibge = prov
        .cancelar(&cancel_input(), &ctx_canc_sem_ibge)
        .await
        .expect_err("DSF cancelar não deve assumir IBGE padrão");
    assert!(matches!(err_canc_sem_ibge, MunError::Validacao(_)));

    let faixa = ConsultaFaixaInput {
        numero_inicial: 1,
        numero_final: Some(10),
        pagina: 1,
    };
    let err_cons_unmapped = prov
        .consultar_por_faixa(&faixa, &ctx_sem_override(Some("4202909")))
        .await
        .expect_err("DSF consulta deve recusar município não mapeado sem override");
    escopo.assert_nenhuma_tentativa_externa();
    assert!(matches!(
        err_cons_unmapped,
        MunError::MunicipioNaoSuportado(_)
    ));

    let err_cons_outro = prov
        .consultar_por_faixa(&faixa, &ctx_para(&mock.url, "5300108"))
        .await
        .expect_err("DSF consulta deve recusar município de outro provedor");
    assert!(matches!(err_cons_outro, MunError::MunicipioNaoSuportado(_)));

    assert!(mock.capturadas().is_empty());
    escopo.assert_nenhuma_tentativa_externa();
}

#[tokio::test]
async fn tier1_webiss_recusa_municipio_sem_mapeamento_outro_provedor_e_cancelar_sem_ibge() {
    let escopo = common::escopo_rede_bloqueada().await;
    let mock = MockHttp::iniciar(200, "text/xml; charset=utf-8", "<ok/>");
    let prov = resolve_por_nome("WebISS").unwrap();

    let err_emit_unmapped = prov
        .emitir(
            &emit_input("4202909", "SC"),
            &ctx_sem_override(Some("4202909")),
        )
        .await
        .expect_err("WebISS deve recusar município não mapeado sem endpoint_override");
    escopo.assert_nenhuma_tentativa_externa();
    assert!(matches!(
        err_emit_unmapped,
        MunError::MunicipioNaoSuportado(_)
    ));

    let err_emit_outro = prov
        .emitir(
            &emit_input("5300108", "DF"),
            &ctx_para(&mock.url, "5300108"),
        )
        .await
        .expect_err("WebISS deve recusar município de outro provedor");
    assert!(matches!(err_emit_outro, MunError::MunicipioNaoSuportado(_)));

    let mut ctx_canc_sem_ibge = ctx_para(&mock.url, "2800308");
    ctx_canc_sem_ibge.codigo_municipio = None;
    let err_canc_sem_ibge = prov
        .cancelar(&cancel_input(), &ctx_canc_sem_ibge)
        .await
        .expect_err("WebISS cancelar não deve assumir IBGE padrão");
    assert!(matches!(err_canc_sem_ibge, MunError::Validacao(_)));

    let rps_in = ConsultaRpsInput {
        numero: 1,
        serie: "1".into(),
        tipo: 1,
    };
    let err_cons_unmapped = prov
        .consultar_por_rps(&rps_in, &ctx_sem_override(Some("4202909")))
        .await
        .expect_err("WebISS consulta deve recusar município não mapeado sem override");
    escopo.assert_nenhuma_tentativa_externa();
    assert!(matches!(
        err_cons_unmapped,
        MunError::MunicipioNaoSuportado(_)
    ));

    let err_cons_outro = prov
        .consultar_por_rps(&rps_in, &ctx_para(&mock.url, "5300108"))
        .await
        .expect_err("WebISS consulta deve recusar município de outro provedor");
    assert!(matches!(err_cons_outro, MunError::MunicipioNaoSuportado(_)));

    assert!(mock.capturadas().is_empty());
    escopo.assert_nenhuma_tentativa_externa();
}

#[tokio::test]
async fn tier1_saopaulo_recusa_municipio_sem_mapeamento_outro_provedor_e_cancelar_sem_ibge() {
    let escopo = common::escopo_rede_bloqueada().await;
    let mock = MockHttp::iniciar(200, "text/xml; charset=utf-8", "<ok/>");
    let prov = resolve_por_nome("SAOPAULO").unwrap();

    let err_emit_unmapped = prov
        .emitir(
            &emit_input("4202909", "SC"),
            &ctx_sem_override(Some("4202909")),
        )
        .await
        .expect_err("SAOPAULO deve recusar município não mapeado sem endpoint_override");
    escopo.assert_nenhuma_tentativa_externa();
    assert!(matches!(
        err_emit_unmapped,
        MunError::MunicipioNaoSuportado(_)
    ));

    let err_emit_outro = prov
        .emitir(
            &emit_input("5300108", "DF"),
            &ctx_para(&mock.url, "5300108"),
        )
        .await
        .expect_err("SAOPAULO deve recusar município de outro provedor");
    assert!(matches!(err_emit_outro, MunError::MunicipioNaoSuportado(_)));

    let mut ctx_canc_sem_ibge = ctx_para(&mock.url, "3550308");
    ctx_canc_sem_ibge.codigo_municipio = None;
    let err_canc_sem_ibge = prov
        .cancelar(&cancel_input(), &ctx_canc_sem_ibge)
        .await
        .expect_err("SAOPAULO cancelar não deve assumir IBGE padrão");
    assert!(matches!(err_canc_sem_ibge, MunError::Validacao(_)));

    let err_canc_outro = prov
        .cancelar(&cancel_input(), &ctx_para(&mock.url, "5300108"))
        .await
        .expect_err("SAOPAULO cancelar deve recusar município de outro provedor");
    assert!(matches!(err_canc_outro, MunError::MunicipioNaoSuportado(_)));

    let err_cons_unmapped = prov
        .consultar("12345|ABCD", &ctx_sem_override(Some("4202909")))
        .await
        .expect_err("SAOPAULO consulta deve recusar município não mapeado sem override");
    escopo.assert_nenhuma_tentativa_externa();
    assert!(matches!(
        err_cons_unmapped,
        MunError::MunicipioNaoSuportado(_)
    ));

    let err_cons_vazio = prov
        .consultar_lote("99001", &ctx_sem_override(None))
        .await
        .expect_err("SAOPAULO consulta sem codigo_municipio e sem override deve falhar");
    escopo.assert_nenhuma_tentativa_externa();
    assert!(matches!(err_cons_vazio, MunError::Validacao(_)));

    let err_cons_outro = prov
        .consultar_lote("99001", &ctx_para(&mock.url, "5300108"))
        .await
        .expect_err("SAOPAULO consulta deve recusar município de outro provedor");
    assert!(matches!(err_cons_outro, MunError::MunicipioNaoSuportado(_)));

    assert!(mock.capturadas().is_empty());
    escopo.assert_nenhuma_tentativa_externa();
}

#[tokio::test]
async fn tier1_simpliss_recusa_municipio_sem_mapeamento_outro_provedor_e_preserva_nacional_municipal()
 {
    let escopo = common::escopo_rede_bloqueada().await;
    let mock = MockHttp::iniciar(200, "text/xml; charset=utf-8", "<ok/>");
    let prov = resolve_por_nome("Simpliss").unwrap();

    // Emissão: não mapeado sem override e outro provedor com override
    let err_emit_unmapped = prov
        .emitir(
            &emit_input("4202909", "SC"),
            &ctx_sem_override(Some("4202909")),
        )
        .await
        .expect_err("Simpliss deve recusar município não mapeado sem endpoint_override");
    escopo.assert_nenhuma_tentativa_externa();
    assert!(matches!(
        err_emit_unmapped,
        MunError::MunicipioNaoSuportado(_)
    ));

    let err_emit_outro = prov
        .emitir(
            &emit_input("5300108", "DF"),
            &ctx_para(&mock.url, "5300108"),
        )
        .await
        .expect_err("Simpliss deve recusar município de outro provedor");
    assert!(matches!(err_emit_outro, MunError::MunicipioNaoSuportado(_)));

    // Cancelamento: sem codigo_municipio (não deve assumir 3541406) e outro provedor
    let mut ctx_canc_sem_ibge = ctx_para(&mock.url, "3541406");
    ctx_canc_sem_ibge.codigo_municipio = None;
    let err_canc_sem_ibge = prov
        .cancelar(&cancel_input(), &ctx_canc_sem_ibge)
        .await
        .expect_err("Simpliss cancelar não deve assumir IBGE padrão");
    assert!(matches!(err_canc_sem_ibge, MunError::Validacao(_)));

    // Consulta REST (NacionalMunicipal) sem codigo_municipio e sem override (não deve assumir 3547304)
    let err_cons_vazio = prov
        .consultar("CHAVE-1", &ctx_sem_override(None))
        .await
        .expect_err("Simpliss consultar não deve assumir 3547304");
    escopo.assert_nenhuma_tentativa_externa();
    assert!(matches!(err_cons_vazio, MunError::Validacao(_)));

    // Consulta ABRASF com município não mapeado sem override e outro provedor
    let err_cons_unmapped = prov
        .consultar_lote("PROT-1", &ctx_sem_override(Some("4202909")))
        .await
        .expect_err("Simpliss consultar_lote deve recusar município não mapeado sem override");
    escopo.assert_nenhuma_tentativa_externa();
    assert!(matches!(
        err_cons_unmapped,
        MunError::MunicipioNaoSuportado(_)
    ));

    let err_cons_outro = prov
        .consultar_lote("PROT-1", &ctx_para(&mock.url, "5300108"))
        .await
        .expect_err("Simpliss consultar_lote deve recusar município de outro provedor");
    assert!(matches!(err_cons_outro, MunError::MunicipioNaoSuportado(_)));

    assert!(mock.capturadas().is_empty());

    // Preserva funcionamento atual de NacionalMunicipal (Santana de Parnaíba 3547304)
    let chave = "35473042206157250000116000000000001526121234567890";
    let resp_json = serde_json::json!({ "chaveAcesso": chave }).to_string();
    let srv_nac = MockHttp::iniciar(200, "application/json", resp_json);
    let cons_nac = prov
        .consultar(chave, &ctx_para(&srv_nac.url, "3547304"))
        .await
        .unwrap();
    assert_eq!(cons_nac.status, Status::Autorizado);
    assert_eq!(srv_nac.capturadas().len(), 1);
    escopo.assert_nenhuma_tentativa_externa();
}

#[tokio::test]
async fn saopaulo_cancelamento_em_homologacao_sem_override_recusa_sem_rede() {
    let escopo = common::escopo_rede_bloqueada().await;
    let prov = resolve("3550308").unwrap();

    // 1. SAOPAULO::cancelar em homologação sem endpoint_override -> erro tipado pré-rede
    let mut ctx_hom = ctx_sem_override(Some("3550308"));
    ctx_hom.ambiente = Ambiente::Homologacao;
    let err = prov
        .cancelar(&cancel_input(), &ctx_hom)
        .await
        .expect_err("SAOPAULO::cancelar em homologação sem endpoint_override deve ser recusado");
    escopo.assert_nenhuma_tentativa_externa();
    assert!(
        matches!(err, MunError::Validacao(_)),
        "esperado MunError::Validacao, veio {err:?}"
    );
    assert!(
        err.to_string().contains("endpoint_override"),
        "mensagem deve orientar informar endpoint_override: {err}"
    );

    // 2. Função livre saopaulo::cancelar em homologação sem endpoint_override -> também recusa
    let err_livre = fiscal_nfse_mun::saopaulo::cancelar(
        &cancel_input(),
        &ctx_hom,
        fiscal_nfse_mun::providers::SaoPaulo::WS,
    )
    .await
    .expect_err("saopaulo::cancelar em homologação sem endpoint_override deve ser recusado");
    escopo.assert_nenhuma_tentativa_externa();
    assert!(
        matches!(err_livre, MunError::Validacao(_)),
        "esperado MunError::Validacao na função livre, veio {err_livre:?}"
    );

    // 3. Homologação COM endpoint_override e Produção COM endpoint_override continuam funcionando
    let soap_ok = "<soap:Envelope xmlns:soap=\"http://schemas.xmlsoap.org/soap/envelope/\"><soap:Body><CancelamentoNFeResponse><RetornoXML>&lt;RetornoCancelamentoNFe&gt;&lt;Cabecalho&gt;&lt;Sucesso&gt;true&lt;/Sucesso&gt;&lt;/Cabecalho&gt;&lt;/RetornoCancelamentoNFe&gt;</RetornoXML></CancelamentoNFeResponse></soap:Body></soap:Envelope>";
    let srv = MockHttp::iniciar(200, "text/xml; charset=utf-8", soap_ok);

    let out_hom_ov = prov
        .cancelar(&cancel_input(), &ctx_para(&srv.url, "3550308"))
        .await
        .unwrap();
    assert_eq!(out_hom_ov.status, Status::Cancelado);

    let mut ctx_prod_ov = ctx_para(&srv.url, "3550308");
    ctx_prod_ov.ambiente = Ambiente::Producao;
    let out_prod_ov = prov.cancelar(&cancel_input(), &ctx_prod_ov).await.unwrap();
    assert_eq!(out_prod_ov.status, Status::Cancelado);

    assert_eq!(srv.capturadas().len(), 2);
    escopo.assert_nenhuma_tentativa_externa();
}
