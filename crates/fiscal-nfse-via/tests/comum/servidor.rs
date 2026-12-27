//! Ambiente Nacional **falso**: servidor HTTPS local que exige certificado de
//! cliente, guarda os pedidos e devolve a resposta combinada.
#![allow(dead_code)]

use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use fiscal_core::types::CertificateData;
use fiscal_nfse_via::cliente::{ClienteVia, Configuracao};
use fiscal_nfse_via::nota::Ambiente;
use rcgen::{
    BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair,
    KeyUsagePurpose, date_time_ymd,
};
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::server::WebPkiClientVerifier;
use rustls::{RootCertStore, ServerConfig, ServerConnection, StreamOwned};

/// Autoridade certificadora de teste.
pub struct Autoridade {
    pub pem: String,
    emissor: Issuer<'static, KeyPair>,
}

fn parametros(nomes: Vec<String>) -> CertificateParams {
    let mut p = CertificateParams::new(nomes).unwrap();
    let segundos = SystemTime::UNIX_EPOCH.elapsed().unwrap().as_secs();
    let ano = 1970 + i32::try_from(segundos / 31_556_952).unwrap();
    // O macOS recusa certificado de servidor com mais de 825 dias.
    p.not_before = date_time_ymd(ano - 1, 7, 1);
    p.not_after = date_time_ymd(ano + 1, 7, 1);
    p
}

impl Autoridade {
    pub fn nova(nome: &str) -> Self {
        let mut p = parametros(vec![]);
        p.distinguished_name.push(DnType::CommonName, nome);
        p.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        p.key_usages = vec![
            KeyUsagePurpose::KeyCertSign,
            KeyUsagePurpose::DigitalSignature,
        ];
        let chave = KeyPair::generate().unwrap();
        Self {
            pem: p.self_signed(&chave).unwrap().pem(),
            emissor: Issuer::new(p, chave),
        }
    }

    fn emitir(&self, nomes: Vec<String>, uso: ExtendedKeyUsagePurpose) -> (String, String) {
        let mut p = parametros(nomes);
        p.distinguished_name.push(DnType::CommonName, "teste");
        p.extended_key_usages = vec![uso];
        p.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        p.use_authority_key_identifier_extension = true;
        let chave = KeyPair::generate().unwrap();
        let certificado = p.signed_by(&chave, &self.emissor).unwrap();
        (certificado.pem(), chave.serialize_pem())
    }

    /// Certificado da concessionária fictícia.
    pub fn cliente(&self) -> CertificateData {
        let (certificado, chave) = self.emitir(vec![], ExtendedKeyUsagePurpose::ClientAuth);
        CertificateData::new(chave, certificado, vec![], "")
    }
}

/// O que o servidor faz depois de ler o pedido.
#[derive(Clone)]
pub enum Acao {
    Responder(u16, String),
    Redirecionar(String),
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
    pub ca: Autoridade,
    pedidos: Arc<Mutex<Vec<Pedido>>>,
}

impl Servidor {
    pub fn novo(acao: Acao) -> Self {
        Self::com_rotas(vec![("", acao)])
    }

    /// Responde com a ação da primeira rota que inicia o endereço pedido.
    pub fn com_rotas(rotas: Vec<(&'static str, Acao)>) -> Self {
        let ca = Autoridade::nova("CA de teste");
        #[allow(deprecated)]
        let provedor = Arc::new(rustls::crypto::ring::default_provider());
        let mut raizes = RootCertStore::empty();
        raizes
            .add(CertificateDer::from_pem_slice(ca.pem.as_bytes()).unwrap())
            .unwrap();
        let exige_cliente =
            WebPkiClientVerifier::builder_with_provider(raizes.into(), provedor.clone())
                .build()
                .unwrap();
        let (certificado, chave) = ca.emitir(
            vec!["localhost".into()],
            ExtendedKeyUsagePurpose::ServerAuth,
        );
        let config = ServerConfig::builder_with_provider(provedor)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_client_cert_verifier(exige_cliente)
            .with_single_cert(
                vec![CertificateDer::from_pem_slice(certificado.as_bytes()).unwrap()],
                PrivateKeyDer::from_pem_slice(chave.as_bytes()).unwrap(),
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
                let (config, rotas, guardados) = (config.clone(), rotas.clone(), guardados.clone());
                std::thread::spawn(move || atender(conexao, config, &rotas, &guardados));
            }
        });
        Self { url, ca, pedidos }
    }

    pub fn pedidos(&self) -> Vec<Pedido> {
        self.pedidos.lock().unwrap().clone()
    }

    /// Configuração que aponta para este servidor e confia na CA de teste.
    pub fn configuracao(&self) -> Configuracao {
        let mut c = Configuracao::nova(Ambiente::Homologacao);
        c.url_base = self.url.clone();
        c.ca_adicional_pem = Some(self.ca.pem.clone());
        c.tempo_total = Duration::from_secs(10);
        c
    }

    pub fn cliente(&self) -> ClienteVia {
        ClienteVia::novo(&self.ca.cliente(), self.configuracao()).unwrap()
    }
}

fn atender(
    conexao: TcpStream,
    config: Arc<ServerConfig>,
    rotas: &[(&str, Acao)],
    pedidos: &Mutex<Vec<Pedido>>,
) {
    conexao
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    let mut tls = StreamOwned::new(ServerConnection::new(config).unwrap(), conexao);
    let Some(pedido) = ler(&mut tls) else { return };
    let rota = rotas.iter().find(|(r, _)| pedido.alvo.starts_with(r));
    let (_, acao) = rota.expect("pedido em rota não combinada");
    pedidos.lock().unwrap().push(pedido);
    let (status, extra, corpo) = match acao {
        Acao::Responder(status, corpo) => (*status, String::new(), corpo.as_str()),
        Acao::Redirecionar(destino) => (307, format!("Location: {destino}\r\n"), ""),
        Acao::Calar => {
            // Espera o cliente desistir.
            let _ = tls.read(&mut [0; 1]);
            return;
        }
        Acao::Desligar => return,
    };
    let _ = write!(
        tls,
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n{corpo}",
        corpo.len()
    );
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
