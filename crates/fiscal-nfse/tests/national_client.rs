#![cfg(feature = "national-client")]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use fiscal_nfse::national_client::{Ambiente, Cliente, Configuracao, Servico};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::server::WebPkiClientVerifier;
use rustls::{RootCertStore, ServerConfig, ServerConnection, StreamOwned};

#[path = "fixtures/pki.rs"]
mod fixture;

fn fake_server() -> (String, thread::JoinHandle<()>, Arc<Mutex<Vec<u8>>>) {
    fake_server_with_response(
        b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 17\r\nConnection: close\r\n\r\n{\"accepted\":true}".to_vec(),
    )
}

fn fake_server_with_response(
    response: Vec<u8>,
) -> (String, thread::JoinHandle<()>, Arc<Mutex<Vec<u8>>>) {
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut roots = RootCertStore::empty();
    roots
        .add(CertificateDer::from_pem_slice(fixture::CA_PEM.as_bytes()).unwrap())
        .unwrap();
    let verifier = WebPkiClientVerifier::builder_with_provider(roots.into(), provider.clone())
        .build()
        .unwrap();
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_client_cert_verifier(verifier)
        .with_single_cert(
            vec![CertificateDer::from_pem_slice(fixture::SERVER_CERT_PEM.as_bytes()).unwrap()],
            PrivateKeyDer::from_pem_slice(fixture::SERVER_KEY_PEM.as_bytes()).unwrap(),
        )
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let captured = Arc::new(Mutex::new(Vec::new()));
    let captured_server = captured.clone();
    let url = format!(
        "https://localhost:{}",
        listener.local_addr().unwrap().port()
    );
    let handle = thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut tls = StreamOwned::new(ServerConnection::new(Arc::new(config)).unwrap(), stream);
        let mut request = Vec::new();
        let mut buf = [0u8; 2048];
        while !request.windows(4).any(|w| w == b"\r\n\r\n") {
            let n = tls.read(&mut buf).unwrap();
            if n == 0 {
                break;
            }
            request.extend_from_slice(&buf[..n]);
        }
        *captured_server.lock().unwrap() = request;
        let _ = tls.write_all(&response);
        let _ = tls.flush();
    });
    (url, handle, captured)
}

#[tokio::test(flavor = "current_thread")]
async fn cliente_executa_post_com_mtls_e_nao_reenvia() {
    let (url, server, _) = fake_server();
    let mut config = Configuracao::nova(Ambiente::Homologacao, Servico::Sefin);
    config.url_base = url;
    config.ca_adicional_pem = Some(fixture::CA_PEM.into());
    config.tempo_total = Duration::from_secs(5);
    let cliente = Cliente::novo(
        Some((fixture::CLIENT_KEY_PEM, fixture::CLIENT_CERT_PEM)),
        config,
    )
    .unwrap();
    let resposta = cliente
        .emitir_dps(serde_json::json!({"synthetic": true}))
        .await
        .unwrap();
    assert_eq!(resposta.status, 200);
    server.join().unwrap();
}

#[tokio::test(flavor = "current_thread")]
async fn preserva_prefixo_e_request_target_sem_barra_final() {
    for suffix in ["/base-prefix", "/base-prefix/"] {
        let (url, server, request) = fake_server();
        let mut config = Configuracao::nova(Ambiente::Homologacao, Servico::Sefin);
        config.url_base = format!("{url}{suffix}");
        config.ca_adicional_pem = Some(fixture::CA_PEM.into());
        let cliente = Cliente::novo(
            Some((fixture::CLIENT_KEY_PEM, fixture::CLIENT_CERT_PEM)),
            config,
        )
        .unwrap();
        cliente
            .emitir_dps(serde_json::json!({"synthetic": true}))
            .await
            .unwrap();
        server.join().unwrap();
        let request = String::from_utf8(request.lock().unwrap().clone()).unwrap();
        assert!(request.starts_with("POST /base-prefix/nfse HTTP/1.1\r\n"));
    }
}

#[tokio::test(flavor = "current_thread")]
async fn aborta_resposta_acima_do_limite_sem_materializar_o_corpo() {
    let body = vec![b'x'; 8 * 1024 * 1024];
    for framing in [
        format!(
            "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{}",
            String::from_utf8(body.clone()).unwrap()
        ),
        format!(
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n{:x}\r\n{}\r\n0\r\n\r\n",
            body.len(),
            String::from_utf8(body.clone()).unwrap()
        ),
        format!(
            "HTTP/1.1 200 OK\r\nContent-Length: 8388608\r\nConnection: close\r\n\r\n{}",
            String::from_utf8(body.clone()).unwrap()
        ),
    ] {
        let (url, server, _) = fake_server_with_response(framing.into_bytes());
        let mut config = Configuracao::nova(Ambiente::Homologacao, Servico::Sefin);
        config.url_base = url;
        config.ca_adicional_pem = Some(fixture::CA_PEM.into());
        config.limite_resposta = 1;
        let cliente = Cliente::novo(
            Some((fixture::CLIENT_KEY_PEM, fixture::CLIENT_CERT_PEM)),
            config,
        )
        .unwrap();
        let erro = cliente
            .emitir_dps(serde_json::json!({"synthetic": true}))
            .await
            .unwrap_err();
        assert!(matches!(
            erro,
            fiscal_nfse::national_client::Erro::LimiteResposta(1)
        ));
        drop(server);
    }
}

#[test]
fn certificado_cliente_ausente_e_rejeitado_antes_da_rede() {
    let mut config = Configuracao::nova(Ambiente::Producao, Servico::Sefin);
    config.url_base = "https://localhost:443".into();
    let erro = Cliente::novo(None, config).unwrap_err();
    assert!(erro.to_string().contains("certificado cliente ausente"));
}
