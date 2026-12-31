mod comum;
#[path = "comum/servidor.rs"]
mod servidor;

use std::time::Duration;

use comum::*;
use fiscal_core::types::CertificateData;
use fiscal_nfse::national_client::*;
use serde_json::{Value, json};
use servidor::*;

const LIMITE: usize = 64 * 1024;

fn nfse(chave: &str) -> String {
    format!("<NFSe><infNFSe Id=\"NFS{chave}\"><xLocEmi>São Paulo</xLocEmi></infNFSe></NFSe>")
}

fn evento(chave: &str, tipo: &str) -> String {
    format!("<evento><infEvento Id=\"EVT{chave}{tipo}001\"/></evento>")
}

fn emitida() -> Value {
    json!({
        "tipoAmbiente": 2,
        "versaoAplicativo": "falso",
        "dataHoraProcessamento": "2026-12-20T10:00:01-03:00",
        "idDps": ID_DPS,
        "chaveAcesso": CHAVE,
        "nfseXmlGZipB64": compactar(&nfse(CHAVE)),
        "alertas": [{"codigo": "A1", "descricao": "Aviso"}],
    })
}

fn rejeitada() -> Value {
    json!({"idDPS": ID_DPS, "erros": [
        {"Codigo": "E0714", "Descricao": "Arquivo enviado com erro na assinatura.", "Complemento": "x"},
        {"codigo": "E1235", "descricao": "Falha no esquema XML do DF-e."},
    ]})
}

fn aberto(pedido: &Pedido, campo: &str) -> String {
    let corpo: Value = serde_json::from_str(&pedido.corpo).unwrap();
    assert_eq!(corpo.as_object().unwrap().len(), 1);
    descompactar(corpo[campo].as_str().unwrap(), LIMITE).unwrap()
}

async fn emitir(acao: Acao) -> Result<NfseEmitida> {
    let servidor = Servidor::novo(acao);
    let resultado = servidor.sefin().emitir_dps(&dps_assinada(&dps())).await;
    assert_eq!(servidor.pedidos().len(), 1, "o envio não pode se repetir");
    resultado
}

#[track_caller]
fn assert_incerto<T: std::fmt::Debug>(resultado: Result<T>, id: &str, trecho: &str) {
    match resultado.unwrap_err() {
        Erro::EnvioIncerto {
            identificador,
            motivo,
        } => {
            assert_eq!(identificador, id);
            assert!(motivo.contains(trecho), "{motivo}");
        }
        outro => panic!("esperado envio incerto, veio {outro:?}"),
    }
}

#[track_caller]
fn assert_entrada<T: std::fmt::Debug>(resultado: Result<T>, esperado: &str) {
    match resultado.unwrap_err() {
        Erro::Entrada { campo, .. } => assert_eq!(campo, esperado),
        outro => panic!("esperada recusa de {esperado}, veio {outro:?}"),
    }
}

// ── Emissão ─────────────────────────────────────────────────────────────────

#[tokio::test]
async fn dps_vai_compactada_e_volta_nfse() {
    let servidor = Servidor::json(201, emitida());
    let xml = dps_assinada(&dps());
    let nota = servidor.sefin().emitir_dps(&xml).await.unwrap();
    assert_eq!(nota.chave, CHAVE);
    assert_eq!(nota.xml, nfse(CHAVE));
    assert_eq!(nota.alertas[0].codigo, "A1");
    assert_eq!(nota.resposta["versaoAplicativo"], "falso");

    let pedidos = servidor.pedidos();
    assert_eq!(pedidos.len(), 1);
    assert_eq!(pedidos[0].metodo, "POST");
    assert_eq!(pedidos[0].alvo, "/nfse");
    assert_eq!(aberto(&pedidos[0], "dpsXmlGZipB64"), xml);
}

#[tokio::test]
async fn prefixo_do_endereco_e_preservado() {
    for sufixo in ["/v2", "/v2/", "/API/SefinNacional"] {
        let servidor = Servidor::json(201, emitida());
        let mut config = servidor.configuracao(Servico::Sefin);
        config.url_base += sufixo;
        let cliente = Cliente::novo(&cliente_aceito(), config).unwrap();
        cliente.emitir_dps(&dps_assinada(&dps())).await.unwrap();
        let esperado = format!("{}/nfse", sufixo.trim_end_matches('/'));
        assert_eq!(servidor.pedidos()[0].alvo, esperado);
    }
}

#[tokio::test]
async fn rejeicao_traz_todos_os_codigos() {
    for status in [400, 403, 422] {
        match emitir(Acao::Responder(status, rejeitada().to_string()))
            .await
            .unwrap_err()
        {
            Erro::Rejeicao {
                http,
                mensagens,
                resposta,
            } => {
                assert_eq!(http, status);
                assert_eq!(mensagens[0].codigo, "E0714");
                assert_eq!(mensagens[0].complemento.as_deref(), Some("x"));
                assert_eq!(mensagens[1].codigo, "E1235");
                assert_eq!(resposta["idDPS"], ID_DPS);
            }
            outro => panic!("{outro:?}"),
        }
    }
    let erro = emitir(Acao::Responder(400, rejeitada().to_string())).await;
    let texto = erro.unwrap_err().to_string();
    assert!(texto.contains("E0714 Arquivo enviado com erro na assinatura. (x); E1235"));
}

#[tokio::test]
async fn erro_http_sem_motivo_e_informado() {
    for (status, corpo) in [(401, ""), (403, "<html>"), (404, "{}"), (429, "[]")] {
        match emitir(Acao::Responder(status, corpo.into()))
            .await
            .unwrap_err()
        {
            Erro::Http(r) => {
                assert_eq!(r.status, status);
                assert!(r.headers.iter().any(|(k, _)| k == "content-type"));
            }
            outro => panic!("{outro:?}"),
        }
    }
}

/// Um erro do servidor não diz se a nota foi gerada, mesmo com motivo.
#[tokio::test]
async fn erro_do_servidor_deixa_o_envio_incerto() {
    assert_incerto(
        emitir(Acao::Responder(503, String::new())).await,
        ID_DPS,
        "HTTP 503",
    );
    assert_incerto(
        emitir(Acao::Responder(500, rejeitada().to_string())).await,
        ID_DPS,
        "HTTP 500: E0714",
    );
}

/// Nenhuma destas respostas pode virar nota emitida, nem recusa.
#[tokio::test]
async fn resposta_sem_sentido_deixa_o_envio_incerto() {
    let sem = |campo: &str| {
        let mut corpo = emitida();
        corpo.as_object_mut().unwrap().remove(campo);
        corpo.to_string()
    };
    let com = |campo: &str, valor: &str| {
        let mut corpo = emitida();
        corpo[campo] = valor.into();
        corpo.to_string()
    };
    let outra = format!("{}1", &CHAVE[..49]);
    for (corpo, trecho) in [
        ("{".into(), "ilegível"),
        (String::new(), "ilegível"),
        ("null".into(), "sem a chave"),
        (rejeitada().to_string(), "E0714"),
        (sem("chaveAcesso"), "sem a chave"),
        (com("chaveAcesso", "123"), "sem a chave"),
        (com("idDps", "DPS1"), "outra DPS"),
        (sem("nfseXmlGZipB64"), "sem o XML"),
        (com("nfseXmlGZipB64", "***"), "Base64"),
        (com("nfseXmlGZipB64", "YWJj"), "GZip"),
        (com("nfseXmlGZipB64", &compactar(&nfse(&outra))), "outro"),
    ] {
        assert_incerto(emitir(Acao::Responder(201, corpo)).await, ID_DPS, trecho);
    }
}

#[tokio::test]
async fn tempo_esgotado_deixa_o_envio_incerto_e_nao_reenvia() {
    let servidor = Servidor::novo(Acao::Calar);
    let mut config = servidor.configuracao(Servico::Sefin);
    config.tempo_total = Duration::from_millis(700);
    let cliente = Cliente::novo(&cliente_aceito(), config).unwrap();
    let resultado = cliente.emitir_dps(&dps_assinada(&dps())).await;
    assert_incerto(resultado, ID_DPS, "timed out");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(servidor.pedidos().len(), 1);
}

#[tokio::test]
async fn conexao_derrubada_deixa_o_envio_incerto_e_nao_reenvia() {
    assert_incerto(emitir(Acao::Desligar).await, ID_DPS, "");
}

#[tokio::test]
async fn redirecionamento_nao_e_seguido() {
    let destino = Servidor::json(201, emitida());
    let resposta = format!(
        "HTTP/1.1 307 X\r\nLocation: {}/nfse\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        destino.url
    );
    let erro = emitir(Acao::Crua(resposta.into_bytes())).await.unwrap_err();
    assert!(matches!(erro, Erro::Http(r) if r.status == 307));
    assert!(destino.pedidos().is_empty());
}

#[tokio::test]
async fn documento_trocado_nao_sai_do_cliente() {
    let servidor = Servidor::json(201, emitida());
    let sefin = servidor.sefin();
    let assinada = dps_assinada(&dps());
    let mut producao = dps();
    producao.ide.tp_amb = "1".into();
    let sem_assinatura = fiscal_nfse::nfse_102::build_dps_xml(&dps()).unwrap();
    let pedido_evento = evento_assinado(&pedido(cancelamento()));

    assert_entrada(sefin.emitir_dps(&sem_assinatura).await, "Signature");
    assert_entrada(sefin.emitir_dps(&dps_assinada(&producao)).await, "tpAmb");
    assert_entrada(sefin.emitir_dps(&pedido_evento).await, "infDPS");
    assert_entrada(
        sefin.emitir_dps(&assinada.replace(ID_DPS, "DPS1")).await,
        "infDPS@Id",
    );
    assert_entrada(sefin.registrar_evento(&assinada).await, "infPedReg");
    let trocado = pedido_evento.replace(&format!("PRE{CHAVE}"), "PRE1");
    assert_entrada(sefin.registrar_evento(&trocado).await, "infPedReg@Id");
    for chave in ["", "../nfse", &CHAVE[1..], &format!("{}/", &CHAVE[1..])] {
        assert_entrada(sefin.consultar_nfse(chave).await, "chave");
    }
    assert_entrada(sefin.consultar_dps("DPS1").await, "id");
    assert_entrada(sefin.dps_gerou_nfse("").await, "id");
    assert_entrada(sefin.consultar_evento(CHAVE, "1011/1", 1).await, "tipo");
    assert!(servidor.pedidos().is_empty());
}

// ── Consultas ───────────────────────────────────────────────────────────────

fn nao_encontrada() -> Value {
    json!({"erro": {"codigo": "E2240", "descricao": "Nenhum documento localizado"}})
}

#[tokio::test]
async fn nfse_e_consultada_pela_chave() {
    let servidor = Servidor::json(200, emitida());
    let nota = servidor.sefin().consultar_nfse(CHAVE).await.unwrap();
    assert_eq!(nota.unwrap().xml, nfse(CHAVE));
    let pedido = &servidor.pedidos()[0];
    assert_eq!(pedido.metodo, "GET");
    assert_eq!(pedido.alvo, format!("/nfse/{CHAVE}"));
}

#[tokio::test]
async fn dps_leva_a_chave_da_nota() {
    let servidor = Servidor::json(200, json!({"idDps": ID_DPS, "chaveAcesso": CHAVE}));
    let dps = servidor.sefin().consultar_dps(ID_DPS).await.unwrap();
    assert_eq!(dps.unwrap().chave, CHAVE);
    assert_eq!(servidor.pedidos()[0].alvo, format!("/dps/{ID_DPS}"));

    let outra = json!({"idDps": "DPS1", "chaveAcesso": CHAVE});
    let sem_chave = json!({"idDps": ID_DPS});
    for corpo in [outra, sem_chave] {
        let erro = Servidor::json(200, corpo)
            .sefin()
            .consultar_dps(ID_DPS)
            .await;
        assert!(matches!(erro, Err(Erro::RespostaIlegivel(_))), "{erro:?}");
    }
}

#[tokio::test]
async fn existencia_da_dps_vem_no_status() {
    for (status, esperado) in [(200, true), (404, false)] {
        let servidor = Servidor::novo(Acao::Responder(status, String::new()));
        let existe = servidor.sefin().dps_gerou_nfse(ID_DPS).await.unwrap();
        assert_eq!(existe, esperado);
        assert_eq!(servidor.pedidos()[0].metodo, "HEAD");
    }
    for status in [204, 400, 500] {
        let servidor = Servidor::novo(Acao::Responder(status, String::new()));
        let erro = servidor.sefin().dps_gerou_nfse(ID_DPS).await.unwrap_err();
        assert!(matches!(erro, Erro::Http(r) if r.status == status));
    }
}

/// "Não existe" só vale com o motivo no corpo: um 404 solto pode ser um endereço
/// errado, e quem consulta depois de um envio incerto reenviaria a nota.
#[tokio::test]
async fn nao_encontrado_exige_motivo_no_corpo() {
    let servidor = Servidor::json(404, nao_encontrada());
    let sefin = servidor.sefin();
    assert_eq!(sefin.consultar_nfse(CHAVE).await, Ok(None));
    assert_eq!(sefin.consultar_dps(ID_DPS).await, Ok(None));
    assert_eq!(sefin.consultar_evento(CHAVE, "101101", 1).await, Ok(None));

    for corpo in ["", "<html>", "{}"] {
        let servidor = Servidor::novo(Acao::Responder(404, corpo.into()));
        let erro = servidor.sefin().consultar_dps(ID_DPS).await.unwrap_err();
        assert!(matches!(erro, Erro::Http(r) if r.status == 404));
    }
}

#[tokio::test]
async fn falhas_da_consulta_sao_distintas() {
    let consultar = async |acao| {
        let servidor = Servidor::novo(acao);
        servidor.sefin().consultar_nfse(CHAVE).await.unwrap_err()
    };
    let recusa = Acao::Responder(403, nao_encontrada().to_string());
    assert!(matches!(
        consultar(recusa).await,
        Erro::Rejeicao { http: 403, .. }
    ));
    let indisponivel = Acao::Responder(503, String::new());
    assert!(matches!(consultar(indisponivel).await, Erro::Http(r) if r.status == 503));
    for corpo in ["", "{", "{}"] {
        let erro = consultar(Acao::Responder(200, corpo.into())).await;
        assert!(matches!(erro, Erro::RespostaIlegivel(_)), "{erro:?}");
    }
    assert!(matches!(
        consultar(Acao::Desligar).await,
        Erro::SemResposta(_)
    ));
}

#[tokio::test]
async fn resposta_acima_do_limite_e_abandonada() {
    let corpo = "x".repeat(4 * 1024 * 1024);
    let tamanho = corpo.len();
    for resposta in [
        format!("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{corpo}"),
        format!(
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n{tamanho:x}\r\n{corpo}\r\n0\r\n\r\n"
        ),
        format!("HTTP/1.1 200 OK\r\nContent-Length: {tamanho}\r\nConnection: close\r\n\r\n{corpo}"),
    ] {
        let servidor = Servidor::novo(Acao::Crua(resposta.into_bytes()));
        let mut config = servidor.configuracao(Servico::Sefin);
        config.limite_resposta = 1000;
        let cliente = Cliente::novo(&cliente_aceito(), config).unwrap();
        assert_eq!(
            cliente.consultar_nfse(CHAVE).await,
            Err(Erro::LimiteResposta(1000))
        );
        let envio = cliente.emitir_dps(&dps_assinada(&dps())).await;
        assert_incerto(envio, ID_DPS, "limite");
    }
}

/// O limite vale também para o XML descompactado.
#[tokio::test]
async fn xml_que_cresce_demais_e_recusado() {
    let mut corpo = emitida();
    corpo["nfseXmlGZipB64"] = compactar(&"0".repeat(1024 * 1024)).into();
    let servidor = Servidor::json(200, corpo);
    let mut config = servidor.configuracao(Servico::Sefin);
    config.limite_resposta = LIMITE;
    let cliente = Cliente::novo(&cliente_aceito(), config).unwrap();
    match cliente.consultar_nfse(CHAVE).await.unwrap_err() {
        Erro::RespostaIlegivel(motivo) => assert!(motivo.contains("limite"), "{motivo}"),
        outro => panic!("{outro:?}"),
    }
}

// ── Eventos ─────────────────────────────────────────────────────────────────

#[tokio::test]
async fn cancelamento_vai_para_a_chave_do_pedido() {
    let resposta = json!({"eventoXmlGZipB64": compactar(&evento(CHAVE, "101101"))});
    let servidor = Servidor::json(201, resposta);
    let xml = evento_assinado(&pedido(cancelamento()));
    let sefin = servidor.sefin();
    let registrado = sefin.registrar_evento(&xml).await.unwrap();
    assert_eq!(registrado.xml, evento(CHAVE, "101101"));
    let consultado = sefin.consultar_evento(CHAVE, "101101", 1).await.unwrap();
    assert_eq!(consultado.unwrap().xml, registrado.xml);
    // O evento devolvido precisa ser o pedido.
    let outro = sefin.consultar_evento(CHAVE, "101103", 1).await;
    assert!(matches!(outro, Err(Erro::RespostaIlegivel(_))));

    let pedidos = servidor.pedidos();
    assert_eq!(pedidos[0].metodo, "POST");
    assert_eq!(pedidos[0].alvo, format!("/nfse/{CHAVE}/eventos"));
    assert_eq!(aberto(&pedidos[0], "pedidoRegistroEventoXmlGZipB64"), xml);
    assert_eq!(pedidos[1].alvo, format!("/nfse/{CHAVE}/eventos/101101/1"));
}

#[tokio::test]
async fn evento_recusado_ou_incerto() {
    let xml = evento_assinado(&pedido(cancelamento()));
    let id = format!("PRE{CHAVE}101101");
    let recusa = json!({"erro": [{"codigo": "E0840", "descricao": "Já cancelada"}]});
    let servidor = Servidor::json(400, recusa);
    match servidor.sefin().registrar_evento(&xml).await.unwrap_err() {
        Erro::Rejeicao { mensagens, .. } => assert_eq!(mensagens[0].codigo, "E0840"),
        outro => panic!("{outro:?}"),
    }
    for (status, corpo) in [(500, ""), (201, "{}"), (201, "")] {
        let servidor = Servidor::novo(Acao::Responder(status, corpo.into()));
        assert_incerto(servidor.sefin().registrar_evento(&xml).await, &id, "");
        assert_eq!(servidor.pedidos().len(), 1);
    }
}

// ── ADN ─────────────────────────────────────────────────────────────────────

fn lote() -> Value {
    json!({
        "TipoConsulta": "CnpjBase",
        "StatusProcessamento": "DOCUMENTOS_LOCALIZADOS",
        "LoteDFe": [
            {"NSU": 7, "ChaveAcesso": CHAVE, "TipoDocumento": "NFSE",
             "ArquivoXml": compactar(&nfse(CHAVE)), "DataHoraGeracao": "2026-12-20T10:00:02-03:00"},
            {"NSU": "9", "ChaveAcesso": CHAVE, "TipoDocumento": "EVENTO", "TipoEvento": "CANCELAMENTO",
             "ArquivoXml": compactar(&evento(CHAVE, "101101"))},
        ],
        "Alertas": [], "Erros": [], "TipoAmbiente": "HOMOLOGACAO",
    })
}

fn sem_documentos() -> Value {
    json!({
        "StatusProcessamento": "NENHUM_DOCUMENTO_LOCALIZADO",
        "LoteDFe": null,
        "Erros": [{"Codigo": "E2220", "Descricao": "Nenhum documento localizado"}],
    })
}

#[tokio::test]
async fn documentos_do_adn_sao_abertos() {
    let servidor = Servidor::json(200, lote());
    let adn = servidor.adn();
    let recebido = adn.distribuir_dfe(6, &FiltroDfe::default()).await.unwrap();
    assert_eq!(recebido.ultimo_nsu(), Some(9));
    assert_eq!(recebido.tipo_consulta.as_deref(), Some("CnpjBase"));
    let [nota, cancelada] = recebido.documentos.as_slice() else {
        panic!("{recebido:?}");
    };
    assert_eq!((nota.nsu, nota.tipo.as_deref()), (7, Some("NFSE")));
    assert_eq!(nota.xml, nfse(CHAVE));
    assert_eq!(cancelada.tipo_evento.as_deref(), Some("CANCELAMENTO"));

    let filtro = FiltroDfe {
        cnpj: Some("12345678000190".into()),
        lote: Some(false),
        ..FiltroDfe::default()
    };
    adn.distribuir_dfe(0, &filtro).await.unwrap();
    let filtro = FiltroDfe {
        cpf: Some("12345678909".into()),
        ..FiltroDfe::default()
    };
    adn.distribuir_dfe(0, &filtro).await.unwrap();
    adn.eventos_da_nfse(CHAVE).await.unwrap();
    let alvos: Vec<_> = servidor.pedidos().into_iter().map(|p| p.alvo).collect();
    assert_eq!(
        alvos,
        [
            "/DFe/6".to_owned(),
            "/DFe/0?cnpjConsulta=12345678000190&lote=false".into(),
            "/DFe/0?cpfConsulta=12345678909".into(),
            format!("/NFSe/{CHAVE}/Eventos"),
        ]
    );
}

#[tokio::test]
async fn adn_sem_documentos_devolve_lote_vazio_com_o_motivo() {
    for status in [200, 404] {
        let servidor = Servidor::json(status, sem_documentos());
        let adn = servidor.adn();
        let vazio = adn.distribuir_dfe(9, &FiltroDfe::default()).await.unwrap();
        assert!(vazio.documentos.is_empty());
        assert_eq!(vazio.ultimo_nsu(), None);
        assert_eq!(vazio.mensagens[0].codigo, "E2220");
        let data = "2026-12-20".parse().unwrap();
        assert_eq!(adn.primeiro_nsu(data).await, Ok(None));
    }
}

#[tokio::test]
async fn primeiro_nsu_do_dia() {
    let corpo = json!({"StatusProcessamento": "DOCUMENTOS_LOCALIZADOS", "PrimeiroNSU": 42});
    let servidor = Servidor::json(200, corpo);
    let data = "2026-12-20".parse().unwrap();
    assert_eq!(servidor.adn().primeiro_nsu(data).await, Ok(Some(42)));
    assert_eq!(
        servidor.pedidos()[0].alvo,
        "/DFe/PrimeiroNSU/2026-12-20".to_owned()
    );
}

/// Nenhuma destas respostas pode parecer um lote vazio.
#[tokio::test]
async fn resposta_ruim_do_adn_vira_erro() {
    let pedir = async |status, corpo: String| {
        let servidor = Servidor::novo(Acao::Responder(status, corpo));
        let filtro = FiltroDfe::default();
        servidor.adn().distribuir_dfe(1, &filtro).await.unwrap_err()
    };
    let rejeicao = json!({
        "StatusProcessamento": "REJEICAO",
        "Erros": [{"Codigo": "E2245", "Descricao": "Não há procuração"}],
    });
    for status in [200, 400] {
        match pedir(status, rejeicao.to_string()).await {
            Erro::Rejeicao { mensagens, .. } => assert_eq!(mensagens[0].codigo, "E2245"),
            outro => panic!("{outro:?}"),
        }
    }
    assert!(matches!(pedir(404, String::new()).await, Erro::Http(_)));
    assert!(matches!(
        pedir(500, sem_documentos().to_string()).await,
        Erro::Rejeicao { http: 500, .. }
    ));
    let mut sem_lista = lote();
    sem_lista["LoteDFe"] = Value::Null;
    let mut sem_nsu = lote();
    sem_nsu["LoteDFe"][0]["NSU"] = Value::Null;
    let mut xml_ruim = lote();
    xml_ruim["LoteDFe"][1]["ArquivoXml"] = "YWJj".into();
    for (corpo, trecho) in [
        (json!({}), "situação"),
        (sem_lista, "lista"),
        (sem_nsu, "sem NSU"),
        (xml_ruim, "NSU 9: o documento não está em GZip"),
    ] {
        match pedir(200, corpo.to_string()).await {
            Erro::RespostaIlegivel(motivo) => assert!(motivo.contains(trecho), "{motivo}"),
            outro => panic!("{outro:?}"),
        }
    }
}

#[tokio::test]
async fn filtro_errado_nao_sai_do_cliente() {
    let servidor = Servidor::json(200, lote());
    let adn = servidor.adn();
    let filtro = |cnpj: Option<&str>, cpf: Option<&str>| FiltroDfe {
        cnpj: cnpj.map(Into::into),
        cpf: cpf.map(Into::into),
        lote: None,
    };
    for (filtro, campo) in [
        (
            filtro(Some("12345678000190"), Some("12345678909")),
            "FiltroDfe",
        ),
        (filtro(Some("12.345.678/0001-90"), None), "cnpj"),
        (filtro(None, Some("1234567890&")), "cpf"),
    ] {
        assert_entrada(adn.distribuir_dfe(0, &filtro).await, campo);
    }
    assert!(servidor.pedidos().is_empty());
}

// ── Contrato, configuração e conexão ────────────────────────────────────────

#[tokio::test]
async fn rotas_e_campos_podem_ser_trocados() {
    let resposta = json!({"dados": {"chave": CHAVE, "nota": compactar(&nfse(CHAVE))}});
    let servidor = Servidor::json(200, resposta);
    let mut config = servidor.configuracao(Servico::Sefin);
    let c = &mut config.contrato;
    c.rota_emissao = "/v3/notas".into();
    c.pedido_dps = "/envio/dps".into();
    c.resposta_chave = "/dados/chave".into();
    c.resposta_nfse = "/dados/nota".into();
    c.rota_nfse = "/v3/notas".into();
    c.rota_dps = "@localhost/{id}".into();
    let cliente = Cliente::novo(&cliente_aceito(), config).unwrap();
    let nota = cliente.emitir_dps(&dps_assinada(&dps())).await.unwrap();
    assert_eq!(nota.chave, CHAVE);
    let pedido = &servidor.pedidos()[0];
    assert_eq!(pedido.alvo, "/v3/notas");
    let corpo: Value = serde_json::from_str(&pedido.corpo).unwrap();
    assert!(corpo["envio"]["dps"].is_string());
    // Rota sem o lugar da chave, e rota que trocaria o servidor.
    assert_entrada(cliente.consultar_nfse(CHAVE).await, "Contrato");
    assert_entrada(cliente.consultar_dps(ID_DPS).await, "Contrato");
    assert_eq!(servidor.pedidos().len(), 1);
}

#[tokio::test]
async fn cada_operacao_e_de_um_servico() {
    let servidor = Servidor::json(200, lote());
    let (sefin, adn) = (servidor.sefin(), servidor.adn());
    assert_entrada(
        sefin.distribuir_dfe(0, &FiltroDfe::default()).await,
        "servico",
    );
    assert_entrada(sefin.eventos_da_nfse(CHAVE).await, "servico");
    assert_entrada(adn.emitir_dps("").await, "servico");
    assert_entrada(adn.registrar_evento("").await, "servico");
    assert_entrada(adn.consultar_nfse(CHAVE).await, "servico");
    assert!(servidor.pedidos().is_empty());
}

#[tokio::test]
async fn servidor_nao_confiavel_nao_recebe_nada() {
    let servidor = Servidor::json(200, emitida());
    // CA desconhecida, e nome que não está no certificado.
    let mut sem_ca = servidor.configuracao(Servico::Sefin);
    sem_ca.ca_adicional_pem = None;
    let mut outro_nome = servidor.configuracao(Servico::Sefin);
    outro_nome.url_base = servidor.url.replace("localhost", "127.0.0.1");
    // Porta em que ninguém escuta.
    let livre = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let porta = livre.local_addr().unwrap().port();
    drop(livre);
    let mut desligado = servidor.configuracao(Servico::Sefin);
    desligado.url_base = format!("https://localhost:{porta}");
    for config in [sem_ca, outro_nome, desligado] {
        let cliente = Cliente::novo(&cliente_aceito(), config).unwrap();
        let erro = cliente.emitir_dps(&dps_assinada(&dps())).await.unwrap_err();
        assert!(matches!(erro, Erro::SemConexao(_)), "{erro:?}");
    }
    assert!(servidor.pedidos().is_empty());
}

#[tokio::test]
async fn servidor_recusa_certificado_de_outra_ca() {
    let servidor = Servidor::json(200, emitida());
    let config = servidor.configuracao(Servico::Sefin);
    let cliente = Cliente::novo(&assinante(), config).unwrap();
    assert!(cliente.consultar_nfse(CHAVE).await.is_err());
    assert!(servidor.pedidos().is_empty());
}

#[test]
fn configuracao_insegura_e_recusada() {
    let config = Configuracao::nova(Ambiente::Homologacao, Servico::Sefin);
    for url in [
        "http://localhost",
        "localhost",
        "https://localhost?a=1",
        "https://localhost#a",
    ] {
        let mut config = config.clone();
        config.url_base = url.into();
        assert_entrada(Cliente::novo(&cliente_aceito(), config), "url_base");
    }
    let vazio = CertificateData::new("", "", vec![], "");
    let erro = Cliente::novo(&vazio, config.clone()).unwrap_err();
    assert!(matches!(erro, Erro::Certificado(_)), "{erro:?}");
    let mut ca_ruim = config;
    ca_ruim.ca_adicional_pem = Some("não é PEM".into());
    assert!(Cliente::novo(&cliente_aceito(), ca_ruim).is_err());
}

/// Só confere os endereços; nenhum pedido é feito.
#[test]
fn enderecos_oficiais_sao_https() {
    for (ambiente, servico, esperado) in [
        (
            Ambiente::Producao,
            Servico::Sefin,
            "https://sefin.nfse.gov.br/v2",
        ),
        (
            Ambiente::Homologacao,
            Servico::Sefin,
            "https://sefin.producaorestrita.nfse.gov.br/API/SefinNacional",
        ),
        (
            Ambiente::Producao,
            Servico::Adn,
            "https://adn.nfse.gov.br/contribuintes",
        ),
        (
            Ambiente::Homologacao,
            Servico::Adn,
            "https://adn.producaorestrita.nfse.gov.br/contribuintes",
        ),
    ] {
        let cliente = Cliente::novo(&cliente_aceito(), Configuracao::nova(ambiente, servico));
        let texto = format!("{:?}", cliente.unwrap());
        assert!(texto.contains(esperado) && !texto.contains("PRIVATE KEY"));
    }
}

// ── DANFSE e Parâmetros Municipais ──────────────────────────────────────────

#[tokio::test]
async fn obter_danfse_baixa_pdf_e_valida_cabecalho_e_limite() {
    let pdf_valido = b"%PDF-1.4\n%conteudo de teste\n%%EOF";
    let mut resposta_ok = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/pdf\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        pdf_valido.len()
    )
    .into_bytes();
    resposta_ok.extend_from_slice(pdf_valido);

    let servidor = Servidor::novo(Acao::Crua(resposta_ok));
    let baixado = servidor.sefin().obter_danfse(CHAVE).await.unwrap();
    assert_eq!(baixado, pdf_valido);
    let pedidos = servidor.pedidos();
    assert_eq!(pedidos[0].metodo, "GET");
    assert_eq!(pedidos[0].alvo, format!("/danfse/{CHAVE}"));

    // Resposta 200 sem cabeçalho %PDF- deve ser recusada.
    let nao_pdf = Servidor::novo(Acao::Responder(200, "<html>nao e pdf</html>".into()));
    assert!(matches!(
        nao_pdf.sefin().obter_danfse(CHAVE).await,
        Err(Erro::RespostaIlegivel(_))
    ));

    // Resposta acima do limite configurado é abortada.
    let mut grande = b"%PDF-1.4\n".to_vec();
    grande.extend(std::iter::repeat_n(b'0', 2048));
    let mut resp_grande = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/pdf\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        grande.len()
    )
    .into_bytes();
    resp_grande.extend_from_slice(&grande);
    let srv_grande = Servidor::novo(Acao::Crua(resp_grande));
    let mut cfg = srv_grande.configuracao(Servico::Sefin);
    cfg.limite_resposta = 512;
    let cli = Cliente::novo(&cliente_aceito(), cfg).unwrap();
    assert_eq!(
        cli.obter_danfse(CHAVE).await,
        Err(Erro::LimiteResposta(512))
    );

    // Chave inválida não sai do cliente.
    assert_entrada(servidor.sefin().obter_danfse("123").await, "chave");
}

#[tokio::test]
async fn consultar_parametros_municipais_cobre_todos_os_seis_subrecursos() {
    let corpo = json!({"mensagem": "Parâmetros recuperados", "parametros": {"aderente": true}});
    let servidor = Servidor::json(200, corpo.clone());
    let sefin = servidor.sefin();

    let consultas = [
        ConsultaParametroMunicipal::Convenio,
        ConsultaParametroMunicipal::Aliquota {
            c_trib_nac: "010101".into(),
            competencia: "2026-12".into(),
        },
        ConsultaParametroMunicipal::HistoricoAliquota {
            c_trib_nac: "010101".into(),
        },
        ConsultaParametroMunicipal::RegimesEspeciais {
            c_trib_nac: "010101".into(),
            competencia: "2026-12-01".into(),
        },
        ConsultaParametroMunicipal::Retencoes {
            competencia: "2026-12".into(),
        },
        ConsultaParametroMunicipal::Beneficios {
            n_bm: Some("12345678901234".into()),
            competencia: Some("2026-12".into()),
        },
    ];

    for consulta in consultas {
        let res = sefin
            .consultar_parametros("3550308", consulta)
            .await
            .unwrap();
        assert_eq!(res.c_mun, "3550308");
        assert_eq!(res.resposta, corpo);
    }

    let alvos: Vec<_> = servidor.pedidos().into_iter().map(|p| p.alvo).collect();
    assert_eq!(
        alvos,
        [
            "/parametros_municipais/3550308/convenio",
            "/parametros_municipais/3550308/010101/aliquota?competencia=2026-12",
            "/parametros_municipais/3550308/010101/historicoaliquota",
            "/parametros_municipais/3550308/010101/regimesespeciais?competencia=2026-12-01",
            "/parametros_municipais/3550308/retencoes?competencia=2026-12",
            "/parametros_municipais/3550308/beneficios?nBM=12345678901234&competencia=2026-12",
        ]
    );
}

#[tokio::test]
async fn consultar_parametros_valida_entradas_antes_de_enviar() {
    let servidor = Servidor::json(200, json!({}));
    let sefin = servidor.sefin();

    assert_entrada(
        sefin
            .consultar_parametros("35503", ConsultaParametroMunicipal::Convenio)
            .await,
        "c_mun",
    );
    assert_entrada(
        sefin
            .consultar_parametros(
                "3550308",
                ConsultaParametroMunicipal::HistoricoAliquota {
                    c_trib_nac: "0101".into(),
                },
            )
            .await,
        "c_trib_nac",
    );
    assert_entrada(
        sefin
            .consultar_parametros(
                "3550308",
                ConsultaParametroMunicipal::Retencoes {
                    competencia: "2026-13".into(),
                },
            )
            .await,
        "competencia",
    );
    assert_entrada(
        sefin
            .consultar_parametros(
                "3550308",
                ConsultaParametroMunicipal::Beneficios {
                    n_bm: Some("123".into()),
                    competencia: None,
                },
            )
            .await,
        "n_bm",
    );
    assert!(servidor.pedidos().is_empty());
}
