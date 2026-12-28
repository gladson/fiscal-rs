#![cfg(feature = "national-client")]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use fiscal_nfse::national_client::{Ambiente, Cliente, Configuracao, Servico};
use rcgen::{
    BasicConstraints, Certificate, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa,
    KeyPair, KeyUsagePurpose,
};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::server::WebPkiClientVerifier;
use rustls::{RootCertStore, ServerConfig, ServerConnection, StreamOwned};

struct Pki {
    ca_pem: String,
    server_pem: String,
    server_key: String,
    client_pem: String,
    client_key: String,
}

fn pki() -> Pki {
    let mut ca = CertificateParams::new(Vec::new()).unwrap();
    ca.distinguished_name
        .push(DnType::CommonName, "fiscalbr fake CA");
    ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    ca.key_usages = vec![
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::DigitalSignature,
    ];
    let ca_key = KeyPair::generate().unwrap();
    let ca_cert = ca.self_signed(&ca_key).unwrap();

    fn issue(
        issuer: &Certificate,
        issuer_key: &KeyPair,
        names: Vec<String>,
        usage: ExtendedKeyUsagePurpose,
    ) -> (String, String) {
        let mut params = CertificateParams::new(names).unwrap();
        params
            .distinguished_name
            .push(DnType::CommonName, "fiscalbr fake endpoint");
        params.extended_key_usages = vec![usage];
        params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        let key = KeyPair::generate().unwrap();
        let cert = params.signed_by(&key, issuer, issuer_key).unwrap();
        (cert.pem(), key.serialize_pem())
    }

    let (server_pem, server_key) = issue(
        &ca_cert,
        &ca_key,
        vec!["localhost".into()],
        ExtendedKeyUsagePurpose::ServerAuth,
    );
    let (client_pem, client_key) = issue(
        &ca_cert,
        &ca_key,
        vec![],
        ExtendedKeyUsagePurpose::ClientAuth,
    );
    Pki {
        ca_pem: ca_cert.pem(),
        server_pem,
        server_key,
        client_pem,
        client_key,
    }
}

fn fake_server(pki: &Pki) -> (String, thread::JoinHandle<()>) {
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut roots = RootCertStore::empty();
    roots
        .add(CertificateDer::from_pem_slice(pki.ca_pem.as_bytes()).unwrap())
        .unwrap();
    let verifier = WebPkiClientVerifier::builder_with_provider(roots.into(), provider.clone())
        .build()
        .unwrap();
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_client_cert_verifier(verifier)
        .with_single_cert(
            vec![CertificateDer::from_pem_slice(pki.server_pem.as_bytes()).unwrap()],
            PrivateKeyDer::from_pem_slice(pki.server_key.as_bytes()).unwrap(),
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
    let pki = pki();
    let (url, server) = fake_server(&pki);
    let mut config = Configuracao::nova(Ambiente::Homologacao, Servico::Sefin);
    config.url_base = url;
    config.ca_adicional_pem = Some(pki.ca_pem.clone());
    config.tempo_total = Duration::from_secs(5);
    let cliente = Cliente::novo(Some((&pki.client_key, &pki.client_pem)), config).unwrap();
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
