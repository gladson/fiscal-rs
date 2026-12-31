//! Isolamento de rede para testes de integração de `fiscal-nfse-mun`.
//!
//! Sobe um proxy HTTP local em `127.0.0.1:0` uma única vez por processo de teste
//! (via `OnceLock`) e configura `HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY` (e suas
//! variantes minúsculas) para esse proxy, mantendo `NO_PROXY=127.0.0.1,::1,localhost`
//! para que apenas mocks locais sejam alcançados.
//!
//! Qualquer tentativa de conexão externa (HTTP ou túnel HTTPS `CONNECT`) é
//! interceptada localmente, registrada em memória e respondida com `403 Forbidden`,
//! sem consulta DNS nem saída de pacotes para servidores externos.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

struct ProxyBloqueio {
    tentativas: Arc<Mutex<Vec<String>>>,
}

static PROXY: OnceLock<ProxyBloqueio> = OnceLock::new();
static TRAVA_ESCOPO: AtomicBool = AtomicBool::new(false);

/// Inicializa o proxy local de bloqueio de rede uma única vez por processo.
///
/// Deve ser chamada no início de cada teste do binário (antes de construir
/// qualquer `reqwest::Client`) para evitar corrida entre `setenv` e `getenv`
/// em testes paralelos.
pub fn inicializar_bloqueio_rede() {
    let _ = proxy_instancia();
}

fn proxy_instancia() -> &'static ProxyBloqueio {
    PROXY.get_or_init(|| {
        let listener =
            TcpListener::bind("127.0.0.1:0").expect("bind do proxy local de bloqueio falhou");
        let porta = listener
            .local_addr()
            .expect("local_addr do proxy local falhou")
            .port();
        let tentativas: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let guard = tentativas.clone();

        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut stream = stream;
                let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(2)));
                let mut buf = [0u8; 2048];
                let n = stream.read(&mut buf).unwrap_or(0);
                let linha = String::from_utf8_lossy(&buf[..n])
                    .lines()
                    .next()
                    .unwrap_or("<vazio>")
                    .trim()
                    .to_owned();
                if let Ok(mut lista) = guard.lock() {
                    lista.push(linha);
                }
                let corpo = "Bloqueado pelo isolamento de rede de testes\n";
                let resp = format!(
                    "HTTP/1.1 403 Forbidden\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{corpo}",
                    corpo.len()
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });

        let url = format!("http://127.0.0.1:{porta}");
        let no_proxy = "127.0.0.1,::1,localhost";
        // SAFETY: executado exatamente uma vez dentro de `OnceLock::get_or_init`
        // antes de qualquer teste deste binário inicializar clientes HTTP.
        unsafe {
            for var in [
                "HTTP_PROXY",
                "HTTPS_PROXY",
                "ALL_PROXY",
                "http_proxy",
                "https_proxy",
                "all_proxy",
            ] {
                std::env::set_var(var, &url);
            }
            std::env::set_var("NO_PROXY", no_proxy);
            std::env::set_var("no_proxy", no_proxy);
            std::env::remove_var("REQUEST_METHOD");
        }

        ProxyBloqueio { tentativas }
    })
}

/// Escopo exclusivo para inspecionar tentativas bloqueadas no proxy local sem
/// interferência entre testes executados em paralelo no mesmo binário.
pub struct EscopoRedeBloqueada {
    tentativas: Arc<Mutex<Vec<String>>>,
}

impl EscopoRedeBloqueada {
    /// Retorna a lista de requisições externas interceptadas dentro deste escopo.
    #[allow(dead_code)]
    pub fn tentativas(&self) -> Vec<String> {
        self.tentativas
            .lock()
            .map(|v| v.clone())
            .unwrap_or_default()
    }

    /// Garante que nenhuma tentativa de saída externa chegou ao proxy de bloqueio.
    #[allow(dead_code)]
    pub fn assert_nenhuma_tentativa_externa(&self) {
        let lista = self.tentativas();
        assert!(
            lista.is_empty(),
            "nenhuma tentativa de rede externa podia ocorrer, mas o proxy interceptou: {lista:?}"
        );
    }
}

impl Drop for EscopoRedeBloqueada {
    fn drop(&mut self) {
        TRAVA_ESCOPO.store(false, Ordering::Release);
    }
}

/// Adquire o escopo isolado do proxy local e limpa o registro de tentativas.
pub async fn escopo_rede_bloqueada() -> EscopoRedeBloqueada {
    let proxy = proxy_instancia();
    while TRAVA_ESCOPO
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        tokio::task::yield_now().await;
    }
    if let Ok(mut lista) = proxy.tentativas.lock() {
        lista.clear();
    }
    EscopoRedeBloqueada {
        tentativas: proxy.tentativas.clone(),
    }
}
