//! Sistema Nacional **falso**: servidor HTTPS local que exige certificado de
//! cliente, guarda os pedidos e devolve a resposta combinada.

use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use fiscal_core::types::CertificateData;
use fiscal_nfse::national_client::{Ambiente, Cliente, Configuracao, Servico};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::server::WebPkiClientVerifier;
use rustls::{RootCertStore, ServerConfig, ServerConnection, StreamOwned};

#[path = "../fixtures/pki.rs"]
pub mod pki;

/// O que o servidor faz depois de ler o pedido.
#[derive(Clone)]
pub enum Acao {
    Responder(u16, String),
    /// Resposta HTTP inteira, com os cabeçalhos.
    Crua(Vec<u8>),
    /// Lê o pedido e não responde.
    Calar,
    /// Lê o pedido e derruba a conexão.
    Desligar,
}

#[derive(Debug, Clone)]
pub struct Pedido {
    pub metodo: String,
    pub alvo: String,
    pub corpo: String,
}

pub struct Servidor {
    pub url: String,
    pedidos: Arc<Mutex<Vec<Pedido>>>,
}

/// Certificado de cliente aceito pelo servidor.
pub fn cliente_aceito() -> CertificateData {
    CertificateData::new(pki::CLIENT_KEY_PEM, pki::CLIENT_CERT_PEM, vec![], "")
}

impl Servidor {
    pub fn novo(acao: Acao) -> Self {
        #[allow(deprecated)]
        let provedor = Arc::new(rustls::crypto::ring::default_provider());
        let mut raizes = RootCertStore::empty();
        raizes
            .add(CertificateDer::from_pem_slice(pki::CA_PEM.as_bytes()).unwrap())
            .unwrap();
        let exige_cliente =
            WebPkiClientVerifier::builder_with_provider(raizes.into(), provedor.clone())
                .build()
                .unwrap();
        let config = ServerConfig::builder_with_provider(provedor)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_client_cert_verifier(exige_cliente)
            .with_single_cert(
                vec![CertificateDer::from_pem_slice(pki::SERVER_CERT_PEM.as_bytes()).unwrap()],
                PrivateKeyDer::from_pem_slice(pki::SERVER_KEY_PEM.as_bytes()).unwrap(),
            )
            .unwrap();
        let config = Arc::new(config);
        let escuta = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("https://localhost:{}", escuta.local_addr().unwrap().port());
        let pedidos = Arc::new(Mutex::new(Vec::new()));
        let guardados = pedidos.clone();
        // A thread termina com o processo de teste.
        std::thread::spawn(move || {
            for conexao in escuta.incoming().flatten() {
                let (config, acao, guardados) = (config.clone(), acao.clone(), guardados.clone());
                std::thread::spawn(move || atender(conexao, config, &acao, &guardados));
            }
        });
        Self { url, pedidos }
    }

    pub fn json(status: u16, corpo: serde_json::Value) -> Self {
        Self::novo(Acao::Responder(status, corpo.to_string()))
    }

    pub fn pedidos(&self) -> Vec<Pedido> {
        self.pedidos.lock().unwrap().clone()
    }

    /// Configuração que aponta para este servidor e confia na CA de teste.
    pub fn configuracao(&self, servico: Servico) -> Configuracao {
        let mut c = Configuracao::nova(Ambiente::Homologacao, servico);
        c.url_base = self.url.clone();
        c.ca_adicional_pem = Some(pki::CA_PEM.into());
        c.tempo_total = Duration::from_secs(10);
        c
    }

    pub fn sefin(&self) -> Cliente {
        Cliente::novo(&cliente_aceito(), self.configuracao(Servico::Sefin)).unwrap()
    }

    pub fn adn(&self) -> Cliente {
        Cliente::novo(&cliente_aceito(), self.configuracao(Servico::Adn)).unwrap()
    }
}

fn atender(
    conexao: TcpStream,
    config: Arc<ServerConfig>,
    acao: &Acao,
    pedidos: &Mutex<Vec<Pedido>>,
) {
    conexao
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    let mut tls = StreamOwned::new(ServerConnection::new(config).unwrap(), conexao);
    let Some(pedido) = ler(&mut tls) else { return };
    pedidos.lock().unwrap().push(pedido);
    let resposta = match acao {
        Acao::Responder(status, corpo) => format!(
            "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corpo}",
            corpo.len()
        )
        .into_bytes(),
        Acao::Crua(resposta) => resposta.clone(),
        Acao::Calar => {
            // Espera o cliente desistir.
            let _ = tls.read(&mut [0; 1]);
            return;
        }
        Acao::Desligar => return,
    };
    let _ = tls.write_all(&resposta);
    tls.conn.send_close_notify();
    let _ = tls.flush();
}

/// Lê um pedido HTTP/1.1. `None` quando o TLS falha ou a conexão termina antes.
fn ler(origem: &mut impl Read) -> Option<Pedido> {
    let mut dados = Vec::new();
    let mut bloco = [0; 4096];
    loop {
        if let Some(fim) = dados.windows(4).position(|j| j == b"\r\n\r\n") {
            let topo = String::from_utf8(dados[..fim].to_vec()).ok()?;
            let tamanho = topo
                .lines()
                .filter_map(|l| l.split_once(':'))
                .find(|(nome, _)| nome.eq_ignore_ascii_case("content-length"))
                .map_or(0, |(_, v)| v.trim().parse::<usize>().unwrap());
            if dados.len() >= fim + 4 + tamanho {
                let mut linha = topo.lines().next()?.split(' ');
                return Some(Pedido {
                    metodo: linha.next()?.into(),
                    alvo: linha.next()?.into(),
                    corpo: String::from_utf8(dados[fim + 4..].to_vec()).ok()?,
                });
            }
        }
        match origem.read(&mut bloco) {
            Ok(0) => return None,
            Ok(n) => dados.extend_from_slice(&bloco[..n]),
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
}
