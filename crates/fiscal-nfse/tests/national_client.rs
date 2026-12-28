#![cfg(feature = "national-client")]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use fiscal_nfse::national_client::{Ambiente, Cliente, Configuracao, Servico};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::server::WebPkiClientVerifier;
use rustls::{RootCertStore, ServerConfig, ServerConnection, StreamOwned};

#[path = "fixtures/pki.rs"]
mod fixture;

fn fake_server() -> (String, thread::JoinHandle<()>) {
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
        let response = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 17\r\nConnection: close\r\n\r\n{\"accepted\":true}";
        tls.write_all(response).unwrap();
        tls.flush().unwrap();
    });
    (url, handle)
}

#[tokio::test(flavor = "current_thread")]
async fn cliente_executa_post_com_mtls_e_nao_reenvia() {
    let (url, server) = fake_server();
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

#[test]
fn certificado_cliente_ausente_e_rejeitado_antes_da_rede() {
    let mut config = Configuracao::nova(Ambiente::Producao, Servico::Sefin);
    config.url_base = "https://localhost:443".into();
    let erro = Cliente::novo(None, config).unwrap_err();
    assert!(erro.to_string().contains("certificado cliente ausente"));
}
