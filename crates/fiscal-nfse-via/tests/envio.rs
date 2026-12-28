mod comum;
#[path = "comum/servidor.rs"]
mod servidor;

use std::io::Read;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use comum::*;
use fiscal_core::types::CertificateData;
use fiscal_crypto::certificate::*;
use fiscal_nfse_via::cliente::*;
use fiscal_nfse_via::evento::{DetalheEvento, EventoVia};
use fiscal_nfse_via::nota::*;
use fiscal_nfse_via::{
    ChaveAcesso, Notificacao, Result, ViaError, build_evento_via_xml, build_nfse_via_xml,
};
use fiscal_xsd::schemas::{nfse_via, nfse_via_evento};
use serde_json::{Value, json};
use servidor::*;

/// Resposta no formato do Anexo V, com um protocolo fictício.
fn recebido() -> Acao {
    Acao::Responder(
        200,
        json!({"sucesso": true, "dados": {"protocolo": "PROTOCOLO1"}, "notificacoes": []})
            .to_string(),
    )
}

/// Certificado de teste do repositório, usado só para assinar.
fn assinante() -> CertificateData {
    let pfx = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/certs/novo_cert_cnpj_06157250000116_senha_minhasenha.pfx"
    ))
    .unwrap();
    load_certificate(&pfx, "minhasenha").unwrap()
}

fn assinar_nota(nota: &NfseVia) -> String {
    let c = assinante();
    let xml = build_nfse_via_xml(nota, &chave(nota)).unwrap();
    sign_nfse_via_xml_with_algorithm(
        &xml,
        &c.private_key,
        &c.certificate,
        SignatureAlgorithm::Sha1,
    )
    .unwrap()
}

fn assinar_evento(chave: &ChaveAcesso, detalhe: DetalheEvento) -> String {
    let c = assinante();
    let evento = EventoVia {
        tp_amb: Ambiente::Homologacao,
        ver_aplic: "teste-1.0".into(),
        dh_evento: "2026-12-27T11:00:00-03:00".parse().unwrap(),
        ch_nfse_via: chave.clone(),
        detalhe,
    };
    sign_nfse_via_evento_xml_with_algorithm(
        &build_evento_via_xml(&evento).unwrap(),
        &c.private_key,
        &c.certificate,
        SignatureAlgorithm::Sha1,
    )
    .unwrap()
}

fn cancelamento(chave: &ChaveAcesso) -> String {
    assinar_evento(
        chave,
        DetalheEvento::Cancelamento {
            x_motivo: "Serviço não prestado".into(),
        },
    )
}

/// Nota original, nota substituta e evento 105102.
fn substituicao() -> (ChaveAcesso, ChaveAcesso, String, String) {
    let original = nota();
    let mut nova = original.clone();
    nova.c_stat = Situacao::Substituicao;
    nova.serv.n_nfse_via = 2;
    nova.subst = Some(Substituicao {
        ch_substda: chave(&original),
        c_motivo: MotivoSubstituicao::ErroVeiculo,
        x_motivo: None,
    });
    let (antiga, atual) = (chave(&original), chave(&nova));
    let evento = assinar_evento(
        &antiga,
        DetalheEvento::CancelamentoPorSubstituicao {
            x_motivo: None,
            ch_substituta: atual.clone(),
        },
    );
    (antiga, atual, assinar_nota(&nova), evento)
}

fn abrir(base64: &Value) -> String {
    let gzip = BASE64.decode(base64.as_str().unwrap()).unwrap();
    let mut xml = String::new();
    flate2::read::GzDecoder::new(&*gzip)
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

async fn enviar(cliente: &ClienteVia) -> Result<Recebimento> {
    let n = nota();
    cliente.enviar_nota(&chave(&n), &assinar_nota(&n)).await
}

/// Envia uma nota e confere que houve um único pedido.
async fn enviar_uma_vez(acao: Acao) -> Result<Recebimento> {
    let servidor = Servidor::novo(acao);
    let resultado = enviar(&servidor.cliente()).await;
    assert_eq!(servidor.pedidos().len(), 1, "o envio não pode se repetir");
    resultado
}

fn assert_incerto(resultado: Result<Recebimento>, trecho: &str) {
    match resultado.unwrap_err() {
        ViaError::EnvioIncerto {
            identificador,
            motivo,
        } => {
            assert_eq!(identificador, chave(&nota()).as_str());
            assert!(motivo.contains(trecho), "{motivo}");
        }
        outro => panic!("esperado envio incerto, veio {outro:?}"),
    }
}

#[test]
fn documentos_assinados_passam_no_xsd_oficial() {
    let (_, _, substituta, evento) = substituicao();
    for xml in [assinar_nota(&nota()), substituta] {
        assert_eq!(nfse_via().validate(&xml), Ok(()));
    }
    for xml in [cancelamento(&chave(&nota())), evento] {
        assert_eq!(nfse_via_evento().validate(&xml), Ok(()));
    }
}

#[tokio::test]
async fn nota_vai_compactada_com_cnpj_e_chave() {
    let servidor = Servidor::novo(recebido());
    let n = nota();
    let xml = assinar_nota(&n);
    let recebimento = servidor
        .cliente()
        .enviar_nota(&chave(&n), &xml)
        .await
        .unwrap();
    assert_eq!(recebimento.protocolo, "PROTOCOLO1");

    let pedidos = servidor.pedidos();
    assert_eq!(pedidos.len(), 1);
    assert_eq!(pedidos[0].metodo, "POST");
    assert_eq!(pedidos[0].alvo, "/recepcao/nfsev");
    let corpo: Value = serde_json::from_str(&pedidos[0].corpo).unwrap();
    assert_eq!(corpo.as_object().unwrap().len(), 3);
    assert_eq!(corpo["cnpj"], "11222333000181");
    assert_eq!(corpo["chaveAcesso"], chave(&n).as_str());
    assert_eq!(abrir(&corpo["notaFiscalViaXmlGZipBase64"]), xml);
}

#[tokio::test]
async fn cancelamento_leva_a_chave_da_nota() {
    let servidor = Servidor::novo(recebido());
    let chave = chave(&nota());
    let evento = cancelamento(&chave);
    servidor.cliente().cancelar(&chave, &evento).await.unwrap();

    let pedido = &servidor.pedidos()[0];
    assert_eq!(pedido.alvo, "/recepcao/cancelamento");
    let corpo: Value = serde_json::from_str(&pedido.corpo).unwrap();
    assert_eq!(corpo["chaveAcesso"], chave.as_str());
    assert_eq!(abrir(&corpo["eventoViaXmlGZipBase64"]), evento);
}

#[tokio::test]
async fn substituicao_leva_os_dois_documentos() {
    let servidor = Servidor::novo(recebido());
    let (antiga, atual, nota, evento) = substituicao();
    let envio = EnvioSubstituicao {
        chave_substituida: &antiga,
        chave_substituta: &atual,
        nota: &nota,
        evento: &evento,
    };
    servidor.cliente().substituir(envio).await.unwrap();

    let pedido = &servidor.pedidos()[0];
    assert_eq!(pedido.alvo, "/recepcao/substituicao");
    let corpo: Value = serde_json::from_str(&pedido.corpo).unwrap();
    assert_eq!(corpo["chaveAcesso"], antiga.as_str());
    assert_eq!(abrir(&corpo["notaFiscalViaXmlGZipBase64"]), nota);
    assert_eq!(abrir(&corpo["eventoViaXmlGZipBase64"]), evento);
}

#[tokio::test]
async fn rotas_e_campos_podem_ser_trocados() {
    let servidor = Servidor::novo(Acao::Responder(
        201,
        json!({"ok": true, "numero": 42}).to_string(),
    ));
    let mut config = servidor.configuracao();
    config.contrato.rota_nota = "/v2/notas".into();
    config.contrato.pedido_cnpj = "/cabecalho/cnpjConcessionaria".into();
    config.contrato.resposta_sucesso = "/ok".into();
    config.contrato.resposta_protocolo = "/numero".into();
    let cliente = ClienteVia::novo(&servidor.ca.cliente(), config).unwrap();
    assert_eq!(enviar(&cliente).await.unwrap().protocolo, "42");

    let pedido = &servidor.pedidos()[0];
    assert_eq!(pedido.alvo, "/v2/notas");
    let corpo: Value = serde_json::from_str(&pedido.corpo).unwrap();
    assert_eq!(corpo["cabecalho"]["cnpjConcessionaria"], "11222333000181");
}

#[tokio::test]
async fn rejeicao_traz_codigo_e_mensagem() {
    let corpo = json!({
        "sucesso": false,
        "dados": null,
        "notificacoes": [
            {"tipoNotificacao": 0, "codigo": "1105", "mensagem": "Data de emissão menor."}
        ]
    });
    for http in [200, 400, 422] {
        let erro = enviar_uma_vez(Acao::Responder(http, corpo.to_string()))
            .await
            .unwrap_err();
        assert_eq!(
            erro,
            ViaError::Rejeicao {
                http,
                notificacoes: vec![Notificacao {
                    codigo: "1105".into(),
                    mensagem: "Data de emissão menor.".into(),
                }],
            }
        );
        assert!(erro.to_string().contains("1105 Data de emissão menor."));
    }
}

#[tokio::test]
async fn erro_http_sem_corpo_conhecido_e_informado() {
    for http in [401, 403, 404, 496] {
        let erro = enviar_uma_vez(Acao::Responder(http, "<html>".into()))
            .await
            .unwrap_err();
        assert_eq!(erro, ViaError::HttpInesperado(http));
    }
}

#[tokio::test]
async fn erro_do_servidor_deixa_o_envio_incerto() {
    for http in [500, 503] {
        assert_incerto(
            enviar_uma_vez(Acao::Responder(http, String::new())).await,
            &format!("HTTP {http}"),
        );
    }
}

/// Nenhuma destas respostas pode virar confirmação de recebimento.
#[tokio::test]
async fn resposta_sem_sentido_deixa_o_envio_incerto() {
    for corpo in ["{", "", "null", "[]", r#"{"dados":{"protocolo":"1"}}"#] {
        assert_incerto(
            enviar_uma_vez(Acao::Responder(200, corpo.into())).await,
            "resposta ilegível",
        );
    }
    for corpo in [
        r#"{"sucesso":true,"dados":null}"#,
        r#"{"sucesso":true,"dados":{"protocolo":" "}}"#,
    ] {
        assert_incerto(
            enviar_uma_vez(Acao::Responder(200, corpo.into())).await,
            "sem protocolo",
        );
    }
}

#[tokio::test]
async fn tempo_esgotado_deixa_o_envio_incerto_e_nao_reenvia() {
    let servidor = Servidor::novo(Acao::Calar);
    let mut config = servidor.configuracao();
    config.tempo_total = Duration::from_millis(700);
    let cliente = ClienteVia::novo(&servidor.ca.cliente(), config).unwrap();
    assert_incerto(enviar(&cliente).await, "timed out");
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(servidor.pedidos().len(), 1);
}

#[tokio::test]
async fn conexao_derrubada_deixa_o_envio_incerto_e_nao_reenvia() {
    assert_incerto(enviar_uma_vez(Acao::Desligar).await, "");
}

#[tokio::test]
async fn servidor_de_ca_desconhecida_nao_recebe_nada() {
    let servidor = Servidor::novo(recebido());
    for ca in [None, Some(Autoridade::nova("outra CA").pem)] {
        let mut config = servidor.configuracao();
        config.ca_adicional_pem = ca;
        let cliente = ClienteVia::novo(&servidor.ca.cliente(), config).unwrap();
        let erro = enviar(&cliente).await.unwrap_err();
        assert!(matches!(erro, ViaError::SemConexao(_)), "{erro:?}");
    }
    assert!(servidor.pedidos().is_empty());
}

#[tokio::test]
async fn nome_do_servidor_e_conferido() {
    let servidor = Servidor::novo(recebido());
    let mut config = servidor.configuracao();
    config.url_base = servidor.url.replace("localhost", "127.0.0.1");
    let cliente = ClienteVia::novo(&servidor.ca.cliente(), config).unwrap();
    let erro = enviar(&cliente).await.unwrap_err();
    assert!(matches!(erro, ViaError::SemConexao(_)), "{erro:?}");
    assert!(servidor.pedidos().is_empty());
}

#[tokio::test]
async fn servidor_exige_certificado_de_cliente_aceito() {
    let servidor = Servidor::novo(recebido());
    // Certificado de outra CA.
    let estranho = Autoridade::nova("outra CA").cliente();
    let cliente = ClienteVia::novo(&estranho, servidor.configuracao()).unwrap();
    assert!(enviar(&cliente).await.is_err());

    // Nenhum certificado: o cliente do crate nem é criado.
    let vazio = CertificateData::new("", "", vec![], "");
    let erro = ClienteVia::novo(&vazio, servidor.configuracao()).unwrap_err();
    assert!(matches!(erro, ViaError::Certificado(_)), "{erro:?}");
    let sem_certificado = reqwest::Client::builder()
        .tls_certs_merge([reqwest::Certificate::from_pem(servidor.ca.pem.as_bytes()).unwrap()])
        .build()
        .unwrap();
    assert!(sem_certificado.get(&servidor.url).send().await.is_err());
    assert!(servidor.pedidos().is_empty());
}

#[tokio::test]
async fn redirecionamento_nao_e_seguido() {
    let destino = Servidor::novo(recebido());
    let erro = enviar_uma_vez(Acao::Redirecionar(destino.url.clone()))
        .await
        .unwrap_err();
    assert_eq!(erro, ViaError::HttpInesperado(307));
    assert!(destino.pedidos().is_empty());
}

#[tokio::test]
async fn sem_servidor_o_erro_diz_que_nada_foi_enviado() {
    let servidor = Servidor::novo(recebido());
    let livre = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let porta = livre.local_addr().unwrap().port();
    drop(livre);
    let mut config = servidor.configuracao();
    config.url_base = format!("https://localhost:{porta}");
    let cliente = ClienteVia::novo(&servidor.ca.cliente(), config).unwrap();
    let erro = enviar(&cliente).await.unwrap_err();
    assert!(matches!(erro, ViaError::SemConexao(_)), "{erro:?}");
}

#[tokio::test]
async fn documento_trocado_nao_sai_do_cliente() {
    let servidor = Servidor::novo(recebido());
    let cliente = servidor.cliente();
    let n = nota();
    let (chave_nota, assinada) = (chave(&n), assinar_nota(&n));
    let (antiga, atual, nova, evento) = substituicao();
    let mut producao = n.clone();
    producao.tp_amb = Ambiente::Producao;
    let sem_assinatura = build_nfse_via_xml(&n, &chave_nota).unwrap();
    let outro_evento = cancelamento(&chave_nota);
    // Evento correto para a nota antiga, mas que aponta outra substituta.
    let mut terceira = n.clone();
    terceira.serv.n_nfse_via = 3;
    let evento_de_outra = assinar_evento(
        &antiga,
        DetalheEvento::CancelamentoPorSubstituicao {
            x_motivo: None,
            ch_substituta: chave(&terceira),
        },
    );
    let envio = |evento| EnvioSubstituicao {
        chave_substituida: &antiga,
        chave_substituta: &atual,
        nota: &nova,
        evento,
    };

    for (resultado, esperado) in [
        (cliente.enviar_nota(&atual, &assinada).await, "id"),
        (
            cliente.enviar_nota(&chave_nota, &sem_assinatura).await,
            "Signature",
        ),
        (
            cliente
                .enviar_nota(&chave_nota, &assinar_nota(&producao))
                .await,
            "tpAmb",
        ),
        (cliente.cancelar(&chave_nota, &evento).await, "id"),
        (cliente.substituir(envio(&outro_evento)).await, "id"),
        (
            cliente.substituir(envio(&evento_de_outra)).await,
            "chSubstituta",
        ),
    ] {
        match resultado.unwrap_err() {
            ViaError::EntradaInvalida { campo, .. } => assert_eq!(campo, esperado),
            outro => panic!("esperada recusa de {esperado}, veio {outro:?}"),
        }
    }
    assert!(servidor.pedidos().is_empty());
}

#[tokio::test]
async fn configuracao_insegura_e_recusada() {
    let servidor = Servidor::novo(recebido());
    for url in ["http://localhost", "localhost", "https://localhost?a=1"] {
        let mut config = servidor.configuracao();
        config.url_base = url.into();
        assert!(ClienteVia::novo(&servidor.ca.cliente(), config).is_err());
    }
    let mut config = servidor.configuracao();
    config.ca_adicional_pem = Some("não é PEM".into());
    assert!(ClienteVia::novo(&servidor.ca.cliente(), config).is_err());

    let mut config = servidor.configuracao();
    config.contrato.rota_nota = "@localhost/nfsev".into();
    let cliente = ClienteVia::novo(&servidor.ca.cliente(), config).unwrap();
    assert!(enviar(&cliente).await.is_err());
    assert!(servidor.pedidos().is_empty());
}

/// Só confere os endereços; nenhum pedido é feito.
#[test]
fn enderecos_oficiais_sao_https() {
    let certificado = assinante();
    for (ambiente, inicio) in [
        (Ambiente::Producao, "https://certificado.api."),
        (Ambiente::Homologacao, "https://producaorestrita."),
    ] {
        let config = Configuracao::nova(ambiente);
        assert!(config.url_base.starts_with(inicio));
        let cliente = ClienteVia::novo(&certificado, config).unwrap();
        let texto = format!("{cliente:?}");
        assert!(texto.contains(inicio) && !texto.contains("PRIVATE KEY"));
    }
}
