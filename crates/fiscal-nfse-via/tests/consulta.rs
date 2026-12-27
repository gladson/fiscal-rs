mod comum;
#[path = "comum/servidor.rs"]
mod servidor;

use std::time::Duration;

use comum::*;
use fiscal_nfse_via::cliente::*;
use fiscal_nfse_via::{Notificacao, Result, TipoEvento, ViaError, build_nfse_via_xml};
use serde_json::{Value, json};
use servidor::*;

const VALIDADO: &str = "Documento validado com sucesso no Ambiente Nacional da NFS-e Via.";

fn responder(http: u16, corpo: &Value) -> Acao {
    Acao::Responder(http, corpo.to_string())
}

fn validado() -> Value {
    json!({"sucesso": true, "dados": {"descricao": VALIDADO}, "notificacoes": []})
}

fn falha(tipo: u8, codigo: &str, dados: Value) -> Value {
    json!({
        "sucesso": false,
        "dados": dados,
        "notificacoes": [{"tipoNotificacao": tipo, "codigo": codigo, "mensagem": "Texto."}]
    })
}

/// Consulta uma nota pela chave e confere que houve um único pedido.
async fn consultar(acao: Acao) -> Result<ResultadoConsulta> {
    let servidor = Servidor::novo(acao);
    let resultado = servidor.cliente().consultar_chave(&chave(&nota())).await;
    assert_eq!(servidor.pedidos().len(), 1);
    resultado
}

#[tokio::test]
async fn cada_consulta_usa_a_sua_rota() {
    let servidor = Servidor::novo(responder(200, &validado()));
    let cliente = servidor.cliente();
    let chave = chave(&nota());
    let protocolo = "0123456789012345678901234567890ABCDEF12";
    for resultado in [
        cliente.consultar_protocolo(protocolo).await,
        cliente.consultar_chave(&chave).await,
        cliente
            .consultar_evento(&chave, TipoEvento::Cancelamento)
            .await,
    ] {
        assert_eq!(
            resultado.unwrap(),
            ResultadoConsulta::Validado {
                resposta: validado()
            }
        );
    }

    let base = "/concessionarias/Consulta";
    let esperados = [
        format!("{base}/protocolo?protocolo={protocolo}"),
        format!("{base}/chaveacesso?chaveAcesso={chave}"),
        format!("{base}/chaveacesso?chaveAcesso=EVT{chave}101101001"),
    ];
    let pedidos = servidor.pedidos();
    assert_eq!(pedidos.len(), 3);
    for (pedido, alvo) in pedidos.iter().zip(esperados) {
        assert_eq!((pedido.metodo.as_str(), &pedido.alvo), ("GET", &alvo));
        assert!(pedido.corpo.is_empty());
    }
}

#[tokio::test]
async fn rejeicao_do_documento_e_um_resultado() {
    for corpo in [
        falha(0, "1105", Value::Null),
        falha(0, "1105", json!({"descricao": "Rejeitado"})),
        // Alerta com dados do documento não é "sem registro".
        falha(1, "1105", json!({"descricao": "Rejeitado"})),
    ] {
        assert_eq!(
            consultar(responder(200, &corpo)).await.unwrap(),
            ResultadoConsulta::Rejeitado {
                notificacoes: vec![Notificacao {
                    codigo: "1105".into(),
                    mensagem: "Texto.".into(),
                }],
                resposta: corpo,
            }
        );
    }
}

#[tokio::test]
async fn consulta_vazia_indica_que_nao_ha_registro() {
    for acao in [
        Acao::Responder(200, "null".into()),
        Acao::Responder(204, String::new()),
        responder(200, &json!({"sucesso": true, "dados": null})),
        responder(200, &json!({"sucesso": true, "dados": []})),
        responder(200, &falha(1, "SEM_REGISTRO", Value::Null)),
    ] {
        assert_eq!(
            consultar(acao).await.unwrap(),
            ResultadoConsulta::SemRegistro
        );
    }
}

/// `sucesso` pode se referir só à consulta. Sem o texto oficial, a nota não é
/// dada como validada, nem quando a rejeição vem dentro dos dados.
#[tokio::test]
async fn sucesso_sem_o_texto_oficial_nao_confirma_a_nota() {
    for dados in [
        json!({"descricao": "Em processamento"}),
        json!({"descricao": "1105 - A data de emissão é menor"}),
        json!({"descricao": format!("Não consta: {VALIDADO}")}),
        json!({"outroCampo": VALIDADO}),
        json!({"descricao": null}),
    ] {
        let corpo = json!({"sucesso": true, "dados": dados});
        assert_eq!(
            consultar(responder(200, &corpo)).await.unwrap(),
            ResultadoConsulta::SemConclusao { resposta: corpo }
        );
    }
}

#[tokio::test]
async fn resposta_fora_do_contrato_e_erro() {
    for corpo in ["{", "", "<html>", "[]", "{}", r#"{"sucesso":"true"}"#] {
        let erro = consultar(Acao::Responder(200, corpo.into()))
            .await
            .unwrap_err();
        assert!(matches!(erro, ViaError::RespostaIlegivel(_)), "{erro:?}");
    }
}

#[tokio::test]
async fn erro_http_nao_vira_resultado() {
    for http in [404, 496, 500, 503] {
        let erro = consultar(Acao::Responder(http, "null".into()))
            .await
            .unwrap_err();
        assert_eq!(erro, ViaError::HttpInesperado(http));
    }
    let recusa = responder(403, &falha(0, "E206", Value::Null));
    let erro = consultar(recusa).await.unwrap_err();
    assert!(matches!(erro, ViaError::Rejeicao { http: 403, .. }));
}

#[tokio::test]
async fn sem_resposta_e_sem_conexao_sao_diferentes() {
    let servidor = Servidor::novo(Acao::Calar);
    let chave = chave(&nota());
    let mut config = servidor.configuracao();
    config.tempo_total = Duration::from_millis(700);
    let cliente = ClienteVia::novo(&servidor.ca.cliente(), config).unwrap();
    let erro = cliente.consultar_chave(&chave).await.unwrap_err();
    assert!(matches!(erro, ViaError::SemResposta(_)), "{erro:?}");
    assert!(!erro.to_string().contains(chave.as_str()), "{erro}");

    let mut config = servidor.configuracao();
    config.ca_adicional_pem = None;
    let cliente = ClienteVia::novo(&servidor.ca.cliente(), config).unwrap();
    let erro = cliente.consultar_chave(&chave).await.unwrap_err();
    assert!(matches!(erro, ViaError::SemConexao(_)), "{erro:?}");
    assert_eq!(servidor.pedidos().len(), 1);
}

#[tokio::test]
async fn protocolo_e_rota_invalidos_nao_saem_do_cliente() {
    let servidor = Servidor::novo(responder(200, &validado()));
    let cliente = servidor.cliente();
    for protocolo in ["", "1&chave=2", "../nfsev", "1 2", "ç", &"1".repeat(61)] {
        let erro = cliente.consultar_protocolo(protocolo).await.unwrap_err();
        assert!(matches!(
            erro,
            ViaError::EntradaInvalida {
                campo: "protocolo",
                ..
            }
        ));
    }
    let mut config = servidor.configuracao();
    config.contrato.rota_consulta_chave = "/Consulta/chaveacesso".into();
    let cliente = ClienteVia::novo(&servidor.ca.cliente(), config).unwrap();
    assert!(cliente.consultar_chave(&chave(&nota())).await.is_err());
    assert!(servidor.pedidos().is_empty());
}

#[tokio::test]
async fn rota_e_texto_de_sucesso_podem_ser_trocados() {
    let servidor = Servidor::novo(responder(
        200,
        &json!({"sucesso": true, "dados": {"codigo": 100}}),
    ));
    let mut config = servidor.configuracao();
    config.contrato.rota_consulta_chave = "/v2/notas/{valor}/resultado".into();
    config.contrato.resposta_situacao = "/dados/codigo".into();
    config.contrato.situacao_validada = "100".into();
    let cliente = ClienteVia::novo(&servidor.ca.cliente(), config).unwrap();
    let chave = chave(&nota());
    let resultado = cliente.consultar_chave(&chave).await.unwrap();
    assert!(matches!(resultado, ResultadoConsulta::Validado { .. }));
    assert_eq!(
        servidor.pedidos()[0].alvo,
        format!("/v2/notas/{chave}/resultado")
    );
}

/// O caminho recomendado depois de um tempo esgotado: consultar, sem reenviar.
#[tokio::test]
async fn depois_do_tempo_esgotado_a_consulta_resolve() {
    let servidor = Servidor::com_rotas(vec![
        ("/recepcao/", Acao::Calar),
        ("/concessionarias/", responder(200, &validado())),
    ]);
    let mut config = servidor.configuracao();
    config.tempo_total = Duration::from_secs(1);
    let cliente = ClienteVia::novo(&servidor.ca.cliente(), config).unwrap();
    let n = nota();
    let chave = chave(&n);
    let xml = com_assinatura_ficticia(&build_nfse_via_xml(&n, &chave).unwrap());

    let erro = cliente.enviar_nota(&chave, &xml).await.unwrap_err();
    let ViaError::EnvioIncerto { identificador, .. } = erro else {
        panic!("esperado envio incerto, veio {erro:?}");
    };
    let resultado = cliente
        .consultar_chave(&identificador.parse().unwrap())
        .await
        .unwrap();
    assert!(matches!(resultado, ResultadoConsulta::Validado { .. }));
    let metodos: Vec<_> = servidor.pedidos().into_iter().map(|p| p.metodo).collect();
    assert_eq!(metodos, ["POST", "GET"]);
}
