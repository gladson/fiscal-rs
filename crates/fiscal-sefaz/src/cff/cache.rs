//! Armazenamento de cache para os endpoints da API SVRS Conformidade Fácil (CFF).
//!
//! A orientação oficial da SVRS limita consultas automáticas a no máximo 1 `GET`
//! diário por empresa/CNPJ. Este módulo oferece o trait [`CffCacheStore`] e duas
//! implementações prontas: [`MemoryCache`] e [`FileCache`].

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use fiscal_core::FiscalError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::CffEndpoint;

/// Entrada armazenada em cache para um endpoint CFF.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CffCacheEntry {
    /// Corpo JSON bruto devolvido pela API CFF.
    pub payload: String,
    /// Instante da obtenção em segundos desde a época Unix (UTC).
    pub fetched_at: u64,
    /// Hash SHA-256 em hexadecimal minúsculo do `payload`.
    pub sha256: String,
}

impl CffCacheEntry {
    /// Constrói uma nova entrada calculando o SHA-256 do payload.
    pub fn nova(payload: String, fetched_at: u64) -> Self {
        let sha256 = calcular_sha256(payload.as_bytes());
        Self {
            payload,
            fetched_at,
            sha256,
        }
    }

    /// Confere se o `sha256` armazenado corresponde ao `payload`.
    pub fn integro(&self) -> bool {
        calcular_sha256(self.payload.as_bytes()) == self.sha256
    }

    /// Idade da entrada em segundos relativamente a `agora_unix`.
    pub fn idade_segundos(&self, agora_unix: u64) -> u64 {
        agora_unix.saturating_sub(self.fetched_at)
    }
}

/// Calcula o SHA-256 em hexadecimal minúsculo de uma fatia de bytes.
pub(crate) fn calcular_sha256(bytes: &[u8]) -> String {
    let hash = Sha256::digest(bytes);
    let mut saida = String::with_capacity(64);
    for byte in hash {
        use std::fmt::Write as _;
        let _ = write!(&mut saida, "{byte:02x}");
    }
    saida
}

/// Interface de persistência de cache para o [`CffClient`](super::CffClient).
pub trait CffCacheStore: Send + Sync {
    /// Recupera a última entrada em cache para o endpoint, se existir e estiver íntegra.
    fn get(&self, endpoint: CffEndpoint) -> Result<Option<CffCacheEntry>, FiscalError>;

    /// Persiste a entrada em cache para o endpoint.
    fn set(&self, endpoint: CffEndpoint, entry: &CffCacheEntry) -> Result<(), FiscalError>;
}

/// Cache em memória protegido por `RwLock`.
#[derive(Debug, Default)]
pub struct MemoryCache {
    entradas: RwLock<HashMap<CffEndpoint, CffCacheEntry>>,
}

impl MemoryCache {
    /// Cria um cache em memória vazio.
    pub fn new() -> Self {
        Self::default()
    }
}

impl CffCacheStore for MemoryCache {
    fn get(&self, endpoint: CffEndpoint) -> Result<Option<CffCacheEntry>, FiscalError> {
        let guarda = self.entradas.read().map_err(|_| {
            FiscalError::ConfigValidation("Falha ao ler cache CFF em memória".into())
        })?;
        Ok(guarda
            .get(&endpoint)
            .cloned()
            .filter(CffCacheEntry::integro))
    }

    fn set(&self, endpoint: CffEndpoint, entry: &CffCacheEntry) -> Result<(), FiscalError> {
        let mut guarda = self.entradas.write().map_err(|_| {
            FiscalError::ConfigValidation("Falha ao gravar cache CFF em memória".into())
        })?;
        guarda.insert(endpoint, entry.clone());
        Ok(())
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct MetadadoArquivo {
    fetched_at: u64,
    sha256: String,
}

/// Cache em disco que grava `{endpoint}.json` e `{endpoint}.meta.json` com
/// `fetched_at` e SHA-256 em um diretório configurável.
#[derive(Debug, Clone)]
pub struct FileCache {
    diretorio: PathBuf,
}

impl FileCache {
    /// Cria um cache persistido em `diretorio`. O diretório é criado sob demanda na gravação.
    pub fn new(diretorio: impl Into<PathBuf>) -> Self {
        Self {
            diretorio: diretorio.into(),
        }
    }

    /// Caminho do diretório onde os arquivos de cache são gravados.
    pub fn diretorio(&self) -> &Path {
        &self.diretorio
    }

    fn caminho_json(&self, endpoint: CffEndpoint) -> PathBuf {
        self.diretorio.join(format!("{}.json", endpoint.slug()))
    }

    fn caminho_meta(&self, endpoint: CffEndpoint) -> PathBuf {
        self.diretorio
            .join(format!("{}.meta.json", endpoint.slug()))
    }
}

impl CffCacheStore for FileCache {
    fn get(&self, endpoint: CffEndpoint) -> Result<Option<CffCacheEntry>, FiscalError> {
        let caminho_json = self.caminho_json(endpoint);
        let caminho_meta = self.caminho_meta(endpoint);

        let Ok(payload) = fs::read_to_string(&caminho_json) else {
            return Ok(None);
        };
        let Ok(meta_str) = fs::read_to_string(&caminho_meta) else {
            return Ok(None);
        };
        let Ok(meta) = serde_json::from_str::<MetadadoArquivo>(&meta_str) else {
            return Ok(None);
        };

        let entrada = CffCacheEntry {
            payload,
            fetched_at: meta.fetched_at,
            sha256: meta.sha256,
        };
        if !entrada.integro() {
            return Ok(None);
        }
        Ok(Some(entrada))
    }

    fn set(&self, endpoint: CffEndpoint, entry: &CffCacheEntry) -> Result<(), FiscalError> {
        fs::create_dir_all(&self.diretorio).map_err(|e| {
            FiscalError::ConfigValidation(format!(
                "Falha ao criar diretório de cache CFF {:?}: {e}",
                self.diretorio
            ))
        })?;

        let meta = MetadadoArquivo {
            fetched_at: entry.fetched_at,
            sha256: entry.sha256.clone(),
        };
        let meta_json = serde_json::to_string_pretty(&meta).map_err(|e| {
            FiscalError::ConfigValidation(format!(
                "Falha ao serializar metadados do cache CFF: {e}"
            ))
        })?;

        gravar_atomico(&self.caminho_json(endpoint), entry.payload.as_bytes())?;
        gravar_atomico(&self.caminho_meta(endpoint), meta_json.as_bytes())?;
        Ok(())
    }
}

fn gravar_atomico(destino: &Path, conteudo: &[u8]) -> Result<(), FiscalError> {
    let nome = destino
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("cff");
    let temporario = destino.with_file_name(format!(".{nome}.tmp.{}", std::process::id()));
    fs::write(&temporario, conteudo).map_err(|e| {
        FiscalError::ConfigValidation(format!(
            "Falha ao gravar arquivo temporário de cache CFF {:?}: {e}",
            temporario
        ))
    })?;
    fs::rename(&temporario, destino).map_err(|e| {
        let _ = fs::remove_file(&temporario);
        FiscalError::ConfigValidation(format!(
            "Falha ao mover arquivo de cache CFF para {:?}: {e}",
            destino
        ))
    })
}
