//! Cliente mTLS para a API SVRS Conformidade Fácil (CFF) com cache diário obrigatório.
//!
//! Cobertura dos 4 endpoints oficiais de consulta:
//! 1. `GET /api/v1/consultas/classTrib`
//! 2. `GET /api/v1/consultas/credPresumido`
//! 3. `GET /api/v1/consultas/anexos`
//! 4. `GET /api/v1/consultas/indOper`
//!
//! Por padrão aplica TTL de **24 horas** (orientação oficial da SVRS de no máximo
//! 1 `GET` diário por CNPJ), sincronização *single-flight* por endpoint para evitar
//! *cache stampede* e fallback automático para o último snapshot em cache ou para
//! [`fiscal_ibscbs::CatalogoTributario::embarcado`] em caso de falha transitória (5xx/timeout).

mod cache;

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fiscal_core::FiscalError;
use fiscal_ibscbs::CatalogoTributario;
use reqwest::{Certificate, Client, Identity};
use tokio::sync::Mutex;

pub use cache::{CffCacheEntry, CffCacheStore, FileCache, MemoryCache};

/// URL base oficial da API SVRS Conformidade Fácil (CFF).
pub const URL_BASE_CFF: &str = "https://cff.svrs.rs.gov.br";

/// TTL padrão de 24 horas conforme orientação SVRS (máx. 1 GET/dia/empresa).
pub const TTL_PADRAO_SEGUNDOS: u64 = 24 * 60 * 60;

/// Timeout padrão de conexão HTTP/TLS com o portal CFF.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// Timeout padrão completo da requisição CFF.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(45);

/// Os 4 endpoints oficiais de consulta da API SVRS CFF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CffEndpoint {
    /// `GET /api/v1/consultas/classTrib`
    ClassTrib,
    /// `GET /api/v1/consultas/credPresumido`
    CredPresumido,
    /// `GET /api/v1/consultas/anexos`
    Anexos,
    /// `GET /api/v1/consultas/indOper`
    IndOper,
}

impl CffEndpoint {
    /// Caminho relativo do endpoint na API CFF.
    pub const fn path(self) -> &'static str {
        match self {
            Self::ClassTrib => "/api/v1/consultas/classTrib",
            Self::CredPresumido => "/api/v1/consultas/credPresumido",
            Self::Anexos => "/api/v1/consultas/anexos",
            Self::IndOper => "/api/v1/consultas/indOper",
        }
    }

    /// Identificador seguro para nome de arquivo de cache.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::ClassTrib => "classTrib",
            Self::CredPresumido => "credPresumido",
            Self::Anexos => "anexos",
            Self::IndOper => "indOper",
        }
    }

    const fn indice(self) -> usize {
        match self {
            Self::ClassTrib => 0,
            Self::CredPresumido => 1,
            Self::Anexos => 2,
            Self::IndOper => 3,
        }
    }
}

/// Origem dos dados retornados por uma consulta ao [`CffClient`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrigemDadosCff {
    /// Dados recém-obtidos da API CFF via rede.
    Rede,
    /// Dados servidos do cache dentro do TTL configurado.
    Cache,
    /// Dados servidos de um snapshot expirado em cache por falha transitória (5xx/timeout).
    CacheExpiradoFallback,
}

/// Resultado de uma consulta a um endpoint CFF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CffConsultaResultado {
    /// Endpoint consultado.
    pub endpoint: CffEndpoint,
    /// Corpo JSON bruto retornado pela API ou cache.
    pub payload: String,
    /// Hash SHA-256 do `payload`.
    pub sha256: String,
    /// Instante da obtenção em segundos Unix (UTC).
    pub fetched_at: u64,
    /// De onde os dados foram obtidos.
    pub origem: OrigemDadosCff,
}

/// Configuração do [`CffClient`].
#[derive(Debug, Clone)]
pub struct CffClientConfig {
    /// Sobrescrita da URL base (útil para testes com servidor mock local).
    pub base_url_override: Option<String>,
    /// Certificado CA adicional em PEM para validação TLS (ex.: testes mTLS locais).
    pub ca_adicional_pem: Option<String>,
    /// Tempo de validade do cache (padrão: 24 horas).
    pub ttl: Duration,
    /// Intervalo mínimo entre atualizações automáticas. Quando definido, o tempo
    /// efetivo de cache é `max(ttl, min_refresh_interval)`.
    pub min_refresh_interval: Option<Duration>,
    /// Diretório para habilitar [`FileCache`]. Quando `None`, usa [`MemoryCache`].
    pub cache_dir: Option<PathBuf>,
    /// Timeout total por requisição HTTP.
    pub timeout: Duration,
}

impl Default for CffClientConfig {
    fn default() -> Self {
        Self {
            base_url_override: None,
            ca_adicional_pem: None,
            ttl: Duration::from_secs(TTL_PADRAO_SEGUNDOS),
            min_refresh_interval: None,
            cache_dir: None,
            timeout: REQUEST_TIMEOUT,
        }
    }
}

impl CffClientConfig {
    /// Define uma URL base alternativa (ex.: servidor mock local em testes).
    pub fn base_url_override(mut self, url: impl Into<String>) -> Self {
        self.base_url_override = Some(url.into());
        self
    }

    /// Define um certificado CA adicional em PEM.
    pub fn ca_adicional_pem(mut self, pem: impl Into<String>) -> Self {
        self.ca_adicional_pem = Some(pem.into());
        self
    }

    /// Define o TTL do cache.
    pub fn ttl(mut self, ttl: Duration) -> Self {
        self.ttl = ttl;
        self
    }

    /// Define o intervalo mínimo entre atualizações automáticas.
    pub fn min_refresh_interval(mut self, intervalo: Duration) -> Self {
        self.min_refresh_interval = Some(intervalo);
        self
    }

    /// Habilita persistência em disco via [`FileCache`] no diretório informado.
    pub fn cache_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.cache_dir = Some(dir.into());
        self
    }

    /// Define o timeout total da requisição HTTP.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    fn intervalo_efetivo_segundos(&self) -> u64 {
        let efetivo = match self.min_refresh_interval {
            Some(min) => self.ttl.max(min),
            None => self.ttl,
        };
        efetivo.as_secs()
    }
}

/// Cliente assíncrono mTLS para a API SVRS Conformidade Fácil (CFF).
pub struct CffClient {
    http: Client,
    base_url: String,
    intervalo_cache_segundos: u64,
    cache: Arc<dyn CffCacheStore>,
    /// Mutexes single-flight independentes por endpoint para evitar cache stampede.
    locks: [Arc<Mutex<()>>; 4],
}

impl fmt::Debug for CffClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CffClient")
            .field("base_url", &self.base_url)
            .field("intervalo_cache_segundos", &self.intervalo_cache_segundos)
            .finish()
    }
}

impl CffClient {
    /// Cria um cliente CFF com cache em memória, TTL de 24h e URL oficial SVRS.
    pub fn new(pfx_buffer: &[u8], passphrase: &str) -> Result<Self, FiscalError> {
        Self::com_configuracao(pfx_buffer, passphrase, CffClientConfig::default())
    }

    /// Cria um cliente CFF com a configuração informada (usando [`FileCache`] se
    /// `cache_dir` estiver definido ou [`MemoryCache`] caso contrário).
    pub fn com_configuracao(
        pfx_buffer: &[u8],
        passphrase: &str,
        config: CffClientConfig,
    ) -> Result<Self, FiscalError> {
        let cache: Arc<dyn CffCacheStore> = match &config.cache_dir {
            Some(dir) => Arc::new(FileCache::new(dir.clone())),
            None => Arc::new(MemoryCache::new()),
        };
        Self::com_cache(pfx_buffer, passphrase, config, cache)
    }

    /// Cria um cliente CFF com uma implementação customizada de [`CffCacheStore`].
    pub fn com_cache(
        pfx_buffer: &[u8],
        passphrase: &str,
        config: CffClientConfig,
        cache: Arc<dyn CffCacheStore>,
    ) -> Result<Self, FiscalError> {
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();

        let cert_data = fiscal_crypto::certificate::load_certificate(pfx_buffer, passphrase)?;
        let identity = Identity::from_pem(
            format!("{}\n{}", cert_data.private_key, cert_data.certificate).as_bytes(),
        )
        .map_err(|e| FiscalError::Certificate(format!("Falha ao carregar identidade PFX: {e}")))?;

        let mut builder = Client::builder()
            .use_rustls_tls()
            .identity(identity)
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(config.timeout);

        if let Some(ref ca_pem) = config.ca_adicional_pem {
            let cert = Certificate::from_pem(ca_pem.as_bytes()).map_err(|e| {
                FiscalError::Certificate(format!("Certificado CA adicional inválido: {e}"))
            })?;
            builder = builder.add_root_certificate(cert);
        } else {
            // Cadeia ICP-Brasil frequentemente não está no bundle padrão do sistema.
            builder = builder.danger_accept_invalid_certs(true);
        }

        let http = builder
            .build()
            .map_err(|e| FiscalError::Network(format!("Falha ao criar cliente HTTP CFF: {e}")))?;

        let base_url = config
            .base_url_override
            .as_deref()
            .unwrap_or(URL_BASE_CFF)
            .trim_end_matches('/')
            .to_owned();

        Ok(Self {
            http,
            base_url,
            intervalo_cache_segundos: config.intervalo_efetivo_segundos(),
            cache,
            locks: [
                Arc::new(Mutex::new(())),
                Arc::new(Mutex::new(())),
                Arc::new(Mutex::new(())),
                Arc::new(Mutex::new(())),
            ],
        })
    }

    /// URL base efetiva utilizada pelo cliente.
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Consulta `/api/v1/consultas/classTrib`, usando cache válido quando disponível.
    pub async fn consultar_class_trib(&self) -> Result<CffConsultaResultado, FiscalError> {
        self.consultar(CffEndpoint::ClassTrib).await
    }

    /// Consulta `/api/v1/consultas/credPresumido`, usando cache válido quando disponível.
    pub async fn consultar_cred_presumido(&self) -> Result<CffConsultaResultado, FiscalError> {
        self.consultar(CffEndpoint::CredPresumido).await
    }

    /// Consulta `/api/v1/consultas/anexos`, usando cache válido quando disponível.
    pub async fn consultar_anexos(&self) -> Result<CffConsultaResultado, FiscalError> {
        self.consultar(CffEndpoint::Anexos).await
    }

    /// Consulta `/api/v1/consultas/indOper`, usando cache válido quando disponível.
    pub async fn consultar_ind_oper(&self) -> Result<CffConsultaResultado, FiscalError> {
        self.consultar(CffEndpoint::IndOper).await
    }

    /// Consulta um endpoint CFF respeitando o cache diário e single-flight.
    pub async fn consultar(
        &self,
        endpoint: CffEndpoint,
    ) -> Result<CffConsultaResultado, FiscalError> {
        self.consultar_interno(endpoint, false).await
    }

    /// Força atualização imediata de um endpoint na API CFF, ignorando o TTL do cache.
    ///
    /// Uso indicado apenas para CLI ou testes automatizados; em produção respeite o
    /// limite da SVRS de no máximo 1 GET por dia por empresa.
    pub async fn force_refresh(
        &self,
        endpoint: CffEndpoint,
    ) -> Result<CffConsultaResultado, FiscalError> {
        self.consultar_interno(endpoint, true).await
    }

    /// Busca ou reaproveita do cache os 4 endpoints oficiais e constrói o
    /// [`CatalogoTributario`] pronto para uso.
    ///
    /// Quando o servidor CFF retorna erro transitório (5xx, timeout ou falha de rede)
    /// e não há snapshot prévio em cache, faz fallback automático para
    /// [`CatalogoTributario::embarcado`].
    pub async fn carregar_catalogo(&self) -> Result<CatalogoTributario, FiscalError> {
        let class_trib = match self.consultar_class_trib().await {
            Ok(res) => res,
            Err(FiscalError::Network(_)) => return Ok(CatalogoTributario::embarcado()),
            Err(outro) => return Err(outro),
        };

        let cred_pres = match self.consultar_cred_presumido().await {
            Ok(res) => Some(res.payload),
            Err(FiscalError::Network(_)) => None,
            Err(outro) => return Err(outro),
        };
        let anexos = match self.consultar_anexos().await {
            Ok(res) => Some(res.payload),
            Err(FiscalError::Network(_)) => None,
            Err(outro) => return Err(outro),
        };
        let ind_oper = match self.consultar_ind_oper().await {
            Ok(res) => Some(res.payload),
            Err(FiscalError::Network(_)) => None,
            Err(outro) => return Err(outro),
        };

        CatalogoTributario::de_cff_json(
            &class_trib.payload,
            cred_pres.as_deref(),
            anexos.as_deref(),
            ind_oper.as_deref(),
        )
        .map_err(|e| {
            FiscalError::ConfigValidation(format!("Falha ao montar CatalogoTributario CFF: {e}"))
        })
    }

    async fn consultar_interno(
        &self,
        endpoint: CffEndpoint,
        forcar_atualizacao: bool,
    ) -> Result<CffConsultaResultado, FiscalError> {
        let agora = agora_unix();
        if !forcar_atualizacao
            && let Some(entrada) = self.cache.get(endpoint)?
            && entrada.idade_segundos(agora) < self.intervalo_cache_segundos
        {
            return Ok(resultado_de_entrada(
                endpoint,
                entrada,
                OrigemDadosCff::Cache,
            ));
        }

        // Single-flight por endpoint: chamadas concorrentes aguardam a primeira terminar
        // e leem o cache recém-preenchido sem disparar múltiplos GETs na SVRS.
        let lock = Arc::clone(&self.locks[endpoint.indice()]);
        let _guarda = lock.lock().await;

        let agora_pos_lock = agora_unix();
        let snapshot_existente = self.cache.get(endpoint)?;
        if !forcar_atualizacao
            && let Some(ref entrada) = snapshot_existente
            && entrada.idade_segundos(agora_pos_lock) < self.intervalo_cache_segundos
        {
            return Ok(resultado_de_entrada(
                endpoint,
                entrada.clone(),
                OrigemDadosCff::Cache,
            ));
        }

        match self.buscar_http(endpoint).await {
            Ok(payload) => {
                // Valida se o corpo devolvido é JSON sintaticamente válido antes de gravar no cache.
                serde_json::from_str::<serde_json::Value>(&payload).map_err(|e| {
                    FiscalError::XmlParsing(format!(
                        "Resposta JSON inválida do endpoint CFF {}: {e}",
                        endpoint.path()
                    ))
                })?;
                let entrada = CffCacheEntry::nova(payload, agora_unix());
                self.cache.set(endpoint, &entrada)?;
                Ok(resultado_de_entrada(
                    endpoint,
                    entrada,
                    OrigemDadosCff::Rede,
                ))
            }
            Err(ErroBuscaHttp::Transitorio(msg)) => {
                if let Some(stale) = snapshot_existente {
                    return Ok(resultado_de_entrada(
                        endpoint,
                        stale,
                        OrigemDadosCff::CacheExpiradoFallback,
                    ));
                }
                Err(FiscalError::Network(msg))
            }
            Err(ErroBuscaHttp::Definitivo(erro)) => Err(erro),
        }
    }

    async fn buscar_http(&self, endpoint: CffEndpoint) -> Result<String, ErroBuscaHttp> {
        let url = format!("{}{}", self.base_url, endpoint.path());
        let resposta = self
            .http
            .get(&url)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| {
                ErroBuscaHttp::Transitorio(format!(
                    "Falha de rede/timeout ao consultar CFF {url}: {e}"
                ))
            })?;

        let status = resposta.status();
        let corpo = resposta.text().await.map_err(|e| {
            ErroBuscaHttp::Transitorio(format!("Falha ao ler corpo da resposta CFF {url}: {e}"))
        })?;

        if status.is_success() {
            return Ok(corpo);
        }

        if status.is_server_error() || status.as_u16() == 408 || status.as_u16() == 429 {
            return Err(ErroBuscaHttp::Transitorio(format!(
                "API CFF indisponível (HTTP {status}) em {url}: {corpo}"
            )));
        }

        Err(ErroBuscaHttp::Definitivo(FiscalError::Certificate(
            format!("API CFF recusou a consulta (HTTP {status}) em {url}: {corpo}"),
        )))
    }
}

enum ErroBuscaHttp {
    Transitorio(String),
    Definitivo(FiscalError),
}

fn resultado_de_entrada(
    endpoint: CffEndpoint,
    entrada: CffCacheEntry,
    origem: OrigemDadosCff,
) -> CffConsultaResultado {
    CffConsultaResultado {
        endpoint,
        payload: entrada.payload,
        sha256: entrada.sha256,
        fetched_at: entrada.fetched_at,
        origem,
    }
}

fn agora_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
