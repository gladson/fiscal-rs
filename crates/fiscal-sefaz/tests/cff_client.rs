#![cfg(feature = "client")]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use fiscal_core::FiscalDate;
use fiscal_core::newtypes::Rate4;
use fiscal_ibscbs::classificacao::{Documento, Grupo, Regra};
use fiscal_sefaz::cff::{
    CffCacheEntry, CffCacheStore, CffClient, CffClientConfig, CffEndpoint, FileCache, MemoryCache,
    OrigemDadosCff,
};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const TEST_PASSWORD: &str = "minhasenha";

fn test_pfx() -> Vec<u8> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../..",
        "/tests/fixtures/certs/novo_cert_cnpj_06157250000116_senha_minhasenha.pfx"
    );
    std::fs::read(path).expect("certificado PFX de teste não encontrado")
}

const JSON_CLASS_TRIB: &str = r#"[
  {
    "Cst": "200",
    "NomeCst": "Alíquota reduzida",
    "IndExigeTrib": true,
    "IndReducaoAliq": true,
    "ClassificacoesTributarias": [
      {
        "CodClassTrib": "200034",
        "NomeClassTrib": "Alimentos (Anexo VII)",
        "NroAnexo": 7,
        "TipoAliq": 1,
        "PercRedIbs": 60.0,
        "PercRedCbs": 60.0,
        "IndNfe": true,
        "DthIniVig": "2026-01-01"
      }
    ]
  }
]"#;

const JSON_CRED_PRES: &str = r#"[
  {
    "Codigo": "13",
    "Descricao": "Indústria ALC",
    "DispositivoLegal": "Art. 467",
    "ApropriaDfe": true,
    "AplicavelCbs": true,
    "PAliqCredPresCbs": "7%",
    "DthIniVigCbs": "2027-01-01",
    "IndNfe": true
  }
]"#;

const JSON_ANEXOS: &str = r#"[
  {
    "NroAnexo": 7,
    "DescAnexo": "Alimentos",
    "NroItemAnexoLei": "1",
    "DescItemAnexo": "Alimento teste",
    "CodNcmNbs": "040690",
    "TipoCodigo": "NCM",
    "DescExcecao": "Exceto fundidos",
    "DthIniVig": "2026-01-01"
  }
]"#;

const JSON_IND_OPER: &str = r#"[
  {
    "Codigo": "010104",
    "Nome": "Retirada FOB",
    "DispositivoLegal": "Art. 11, I",
    "Local": "Local de retirada",
    "DthIniVig": "2026-01-01",
    "IndNfe": true
  }
]"#;

/// Sobe um servidor HTTP local determinístico que conta cada requisição recebida.
async fn subir_mock<F>(handler: F) -> (String, Arc<AtomicUsize>, tokio::task::JoinHandle<()>)
where
    F: Fn(&str) -> (u16, &'static str) + Send + Sync + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let contador = Arc::new(AtomicUsize::new(0));
    let contador_srv = Arc::clone(&contador);
    let handler = Arc::new(handler);

    let handle = tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let contador = Arc::clone(&contador_srv);
            let handler = Arc::clone(&handler);
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = socket.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    return;
                }
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("/");
                contador.fetch_add(1, Ordering::SeqCst);

                let (status, body) = handler(path);
                let reason = match status {
                    200 => "OK",
                    403 => "Forbidden",
                    503 => "Service Unavailable",
                    _ => "Error",
                };
                let resp = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            });
        }
    });

    (format!("http://{addr}"), contador, handle)
}

#[tokio::test]
async fn cache_diario_evita_novas_chamadas_http_e_force_refresh_renova() {
    let (url, chamadas, handle) = subir_mock(|path| match path {
        "/api/v1/consultas/classTrib" => (200, JSON_CLASS_TRIB),
        _ => (404, "{}"),
    })
    .await;

    let client = CffClient::com_configuracao(
        &test_pfx(),
        TEST_PASSWORD,
        CffClientConfig::default().base_url_override(url),
    )
    .unwrap();

    let primeira = client.consultar_class_trib().await.unwrap();
    assert_eq!(primeira.origem, OrigemDadosCff::Rede);
    assert_eq!(chamadas.load(Ordering::SeqCst), 1);

    // Segunda chamada dentro de 24h: cache hit = 0 novas chamadas HTTP.
    let segunda = client.consultar_class_trib().await.unwrap();
    assert_eq!(segunda.origem, OrigemDadosCff::Cache);
    assert_eq!(segunda.sha256, primeira.sha256);
    assert_eq!(chamadas.load(Ordering::SeqCst), 1);

    // force_refresh ignora TTL e consulta novamente.
    let renovada = client.force_refresh(CffEndpoint::ClassTrib).await.unwrap();
    assert_eq!(renovada.origem, OrigemDadosCff::Rede);
    assert_eq!(chamadas.load(Ordering::SeqCst), 2);

    handle.abort();
}

#[tokio::test]
async fn single_flight_concorrente_dispara_apenas_uma_chamada_http() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let chamadas = Arc::new(AtomicUsize::new(0));
    let chamadas_srv = Arc::clone(&chamadas);

    let handle = tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let chamadas = Arc::clone(&chamadas_srv);
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let _ = socket.read(&mut buf).await;
                chamadas.fetch_add(1, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(60)).await;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{JSON_IND_OPER}",
                    JSON_IND_OPER.len()
                );
                let _ = socket.write_all(resp.as_bytes()).await;
            });
        }
    });

    let client = Arc::new(
        CffClient::com_configuracao(
            &test_pfx(),
            TEST_PASSWORD,
            CffClientConfig::default().base_url_override(format!("http://{addr}")),
        )
        .unwrap(),
    );

    let mut tasks = Vec::new();
    for _ in 0..8 {
        let c = Arc::clone(&client);
        tasks.push(tokio::spawn(async move { c.consultar_ind_oper().await }));
    }

    let mut origens_rede = 0;
    let mut origens_cache = 0;
    for t in tasks {
        let res = t.await.unwrap().unwrap();
        match res.origem {
            OrigemDadosCff::Rede => origens_rede += 1,
            OrigemDadosCff::Cache => origens_cache += 1,
            OrigemDadosCff::CacheExpiradoFallback => panic!("origem inesperada"),
        }
    }

    assert_eq!(chamadas.load(Ordering::SeqCst), 1);
    assert_eq!(origens_rede, 1);
    assert_eq!(origens_cache, 7);

    handle.abort();
}

#[tokio::test]
async fn file_cache_persiste_em_disco_com_sha256_e_reaproveita_entre_instancias() {
    let dir = TempDir::new().unwrap();
    let (url, chamadas, handle) = subir_mock(|path| match path {
        "/api/v1/consultas/classTrib" => (200, JSON_CLASS_TRIB),
        "/api/v1/consultas/credPresumido" => (200, JSON_CRED_PRES),
        "/api/v1/consultas/anexos" => (200, JSON_ANEXOS),
        "/api/v1/consultas/indOper" => (200, JSON_IND_OPER),
        _ => (404, "{}"),
    })
    .await;

    let cliente_1 = CffClient::com_configuracao(
        &test_pfx(),
        TEST_PASSWORD,
        CffClientConfig::default()
            .base_url_override(&url)
            .cache_dir(dir.path()),
    )
    .unwrap();

    let catalogo = cliente_1.carregar_catalogo().await.unwrap();
    assert_eq!(chamadas.load(Ordering::SeqCst), 4);
    assert!(dir.path().join("classTrib.json").exists());
    assert!(dir.path().join("classTrib.meta.json").exists());

    // Confere parsing completo para CatalogoTributario.
    let data = FiscalDate::new(2027, 3, 1).unwrap();
    let c = catalogo.classificar("200", "200034", data).unwrap();
    assert_eq!(c.reducao_ibs, Rate4(600_000));
    assert_eq!(c.nro_anexo, Some(7));
    assert_eq!(catalogo.regra(c, Grupo::Reducao), Regra::Exige);
    assert_eq!(catalogo.anexos_por_ncm("04069010", data).len(), 1);
    assert!(
        catalogo
            .indicador_operacao("010104")
            .unwrap()
            .aceita(Documento::Nfe)
    );

    // Segunda instância apontando para o mesmo diretório: 0 chamadas HTTP novas.
    let cliente_2 = CffClient::com_configuracao(
        &test_pfx(),
        TEST_PASSWORD,
        CffClientConfig::default()
            .base_url_override(&url)
            .cache_dir(dir.path()),
    )
    .unwrap();
    let res = cliente_2.consultar_class_trib().await.unwrap();
    assert_eq!(res.origem, OrigemDadosCff::Cache);
    assert_eq!(chamadas.load(Ordering::SeqCst), 4);

    // Arquivo corrompido (SHA-256 divergente) é ignorado pelo FileCache.
    let fc = FileCache::new(dir.path());
    std::fs::write(dir.path().join("classTrib.json"), "[]").unwrap();
    assert!(fc.get(CffEndpoint::ClassTrib).unwrap().is_none());

    handle.abort();
}

#[tokio::test]
async fn fallback_em_http_503_usa_cache_expirado_ou_catalogo_embarcado() {
    let (url, chamadas, handle) = subir_mock(|_| (503, r#"{"erro":"manutencao"}"#)).await;

    // Sem cache prévio: carregar_catalogo cai automaticamente para CatalogoTributario::embarcado().
    let sem_cache = CffClient::com_configuracao(
        &test_pfx(),
        TEST_PASSWORD,
        CffClientConfig::default().base_url_override(&url),
    )
    .unwrap();
    let catalogo = sem_cache.carregar_catalogo().await.unwrap();
    assert_eq!(catalogo.csts().len(), 18);
    assert_eq!(catalogo.classificacoes().len(), 182);
    assert_eq!(chamadas.load(Ordering::SeqCst), 1);

    // Com snapshot expirado em cache: consulta retorna CacheExpiradoFallback em vez de erro.
    let memoria = Arc::new(MemoryCache::new());
    let entrada_antiga = CffCacheEntry::nova(JSON_CLASS_TRIB.to_owned(), 1);
    memoria
        .set(CffEndpoint::ClassTrib, &entrada_antiga)
        .unwrap();

    let com_stale = CffClient::com_cache(
        &test_pfx(),
        TEST_PASSWORD,
        CffClientConfig::default()
            .base_url_override(&url)
            .ttl(Duration::from_secs(60)),
        memoria,
    )
    .unwrap();
    let res = com_stale.consultar_class_trib().await.unwrap();
    assert_eq!(res.origem, OrigemDadosCff::CacheExpiradoFallback);
    assert_eq!(res.payload, JSON_CLASS_TRIB);

    handle.abort();
}
