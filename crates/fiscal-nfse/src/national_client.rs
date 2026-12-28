//! Cliente opcional das APIs oficiais da Sefin Nacional e do ADN.
//!
//! O módulo só é compilado com a feature `national-client`. Os contratos de
//! corpo da API são representados por [`serde_json::Value`] deliberadamente:
//! os Swagger v2 não estavam acessíveis durante a implementação e o manual
//! oficial não publica nomes de propriedades suficientes para criar um tipo
//! seguro sem inventar campos. O chamador deve fornecer o JSON exatamente
//! conforme o Swagger vigente.

use std::{fmt, time::Duration};

use reqwest::{Certificate, Client, Identity, Method, StatusCode, Url, redirect, retry, tls};
use serde_json::Value;

const SEFIN_V2_PRODUCAO: &str = "https://sefin.nfse.gov.br/v2";
const SEFIN_V1_RESTRITA: &str = "https://sefin.producaorestrita.nfse.gov.br/API/SefinNacional";
const ADN_PRODUCAO: &str = "https://adn.nfse.gov.br/contribuintes";
const ADN_RESTRITA: &str = "https://adn.producaorestrita.nfse.gov.br/contribuintes";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ambiente {
    Producao,
    Homologacao,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Servico {
    Sefin,
    Adn,
}

#[derive(Debug, Clone)]
pub struct Configuracao {
    pub ambiente: Ambiente,
    pub servico: Servico,
    pub url_base: String,
    pub ca_adicional_pem: Option<String>,
    pub tempo_conexao: Duration,
    pub tempo_total: Duration,
    pub limite_resposta: usize,
}

impl Configuracao {
    pub fn nova(ambiente: Ambiente, servico: Servico) -> Self {
        let url = match (ambiente, servico) {
            (Ambiente::Producao, Servico::Sefin) => SEFIN_V2_PRODUCAO,
            (Ambiente::Homologacao, Servico::Sefin) => SEFIN_V1_RESTRITA,
            (Ambiente::Producao, Servico::Adn) => ADN_PRODUCAO,
            (Ambiente::Homologacao, Servico::Adn) => ADN_RESTRITA,
        };
        Self {
            ambiente,
            servico,
            url_base: url.into(),
            ca_adicional_pem: None,
            tempo_conexao: Duration::from_secs(15),
            tempo_total: Duration::from_secs(60),
            limite_resposta: 16 * 1024 * 1024,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CorpoResposta {
    Json(Value),
    Bytes(Vec<u8>),
    Vazio,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Resposta {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub corpo: CorpoResposta,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ErroFiscal {
    pub codigo: Option<String>,
    pub mensagem: Option<String>,
    pub detalhes: Value,
}

#[derive(Debug)]
pub enum Erro {
    Entrada(String),
    Certificado(String),
    Transporte(String),
    LimiteResposta(usize),
    RespostaMalformada(String),
    Http {
        status: u16,
        fiscal: Option<ErroFiscal>,
        resposta: Resposta,
    },
}

impl fmt::Display for Erro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Entrada(v) => write!(f, "entrada inválida: {v}"),
            Self::Certificado(v) => write!(f, "certificado/TLS: {v}"),
            Self::Transporte(v) => write!(f, "transporte: {v}"),
            Self::LimiteResposta(v) => write!(f, "resposta excede o limite de {v} bytes"),
            Self::RespostaMalformada(v) => write!(f, "resposta malformada: {v}"),
            Self::Http { status, .. } => write!(f, "API rejeitou a operação (HTTP {status})"),
        }
    }
}
impl std::error::Error for Erro {}

pub struct Cliente {
    http: Client,
    base: Url,
    config: Configuracao,
}

impl fmt::Debug for Cliente {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cliente")
            .field("base", &self.base)
            .field("ambiente", &self.config.ambiente)
            .field("servico", &self.config.servico)
            .finish_non_exhaustive()
    }
}

impl Cliente {
    pub fn novo(certificado_pem: Option<(&str, &str)>, config: Configuracao) -> Result<Self, Erro> {
        let mut url_base = config.url_base.trim().to_string();
        if !url_base.ends_with('/') {
            url_base.push('/');
        }
        let base = Url::parse(&url_base)
            .ok()
            .filter(|u| u.scheme() == "https")
            .filter(|u| u.query().is_none() && u.fragment().is_none())
            .ok_or_else(|| {
                Erro::Entrada("url_base deve ser HTTPS, sem query ou fragmento".into())
            })?;
        if certificado_pem.is_none() {
            return Err(Erro::Certificado("certificado cliente ausente".into()));
        }
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let mut builder = Client::builder()
            .tls_backend_rustls()
            .tls_version_min(tls::Version::TLS_1_2)
            .redirect(redirect::Policy::none())
            .retry(retry::never())
            .connect_timeout(config.tempo_conexao)
            .timeout(config.tempo_total);
        builder = builder.https_only(true);
        if let Some((key, cert)) = certificado_pem {
            let identity = Identity::from_pem(format!("{key}\n{cert}").as_bytes())
                .map_err(|e| Erro::Certificado(e.to_string()))?;
            builder = builder.identity(identity);
        }
        if let Some(pem) = &config.ca_adicional_pem {
            let cas = Certificate::from_pem_bundle(pem.as_bytes())
                .map_err(|e| Erro::Certificado(e.to_string()))?;
            if cas.is_empty() {
                return Err(Erro::Certificado("nenhuma CA adicional no PEM".into()));
            }
            builder = builder.tls_certs_merge(cas);
        }
        Ok(Self {
            http: builder
                .build()
                .map_err(|e| Erro::Certificado(e.to_string()))?,
            base,
            config,
        })
    }

    /// Emite uma DPS no endpoint oficial `POST /nfse`.
    pub async fn emitir_dps(&self, corpo: Value) -> Result<Resposta, Erro> {
        self.json(Method::POST, "nfse", Some(corpo)).await
    }
    /// Consulta uma NFS-e pela chave, `GET /nfse/{chaveAcesso}`.
    pub async fn consultar_nfse(&self, chave: &str) -> Result<Resposta, Erro> {
        self.json(Method::GET, &format!("nfse/{}", segmento(chave)?), None)
            .await
    }
    /// Consulta a existência de uma emissão, `HEAD /dps/{id}`.
    pub async fn existe_dps(&self, id: &str) -> Result<Resposta, Erro> {
        self.json(Method::HEAD, &format!("dps/{}", segmento(id)?), None)
            .await
    }
    /// Recupera a chave da NFS-e, `GET /dps/{id}`.
    pub async fn consultar_dps(&self, id: &str) -> Result<Resposta, Erro> {
        self.json(Method::GET, &format!("dps/{}", segmento(id)?), None)
            .await
    }
    /// Registra cancelamento, substituição ou manifestação conforme o JSON oficial.
    pub async fn registrar_evento(&self, chave: &str, corpo: Value) -> Result<Resposta, Erro> {
        self.json(
            Method::POST,
            &format!("nfse/{}/eventos", segmento(chave)?),
            Some(corpo),
        )
        .await
    }
    pub async fn consultar_eventos(
        &self,
        chave: &str,
        tipo: Option<&str>,
        sequencial: Option<&str>,
    ) -> Result<Resposta, Erro> {
        let mut path = format!("nfse/{}/eventos", segmento(chave)?);
        if let Some(v) = tipo {
            path.push('/');
            path.push_str(&segmento(v)?);
        }
        if let Some(v) = sequencial {
            path.push('/');
            path.push_str(&segmento(v)?);
        }
        self.json(Method::GET, &path, None).await
    }

    /// Consulta um DF-e do contribuinte no ADN (`GET /DFe/{NSU}`).
    pub async fn consultar_dfe_adn(&self, nsu: &str) -> Result<Resposta, Erro> {
        self.json(Method::GET, &format!("DFe/{}", segmento(nsu)?), None)
            .await
    }

    /// Consulta os eventos vinculados a uma NFS-e no ADN contribuinte
    /// (`GET /NFSe/{ChaveAcesso}/Eventos`).
    pub async fn consultar_eventos_adn(&self, chave: &str) -> Result<Resposta, Erro> {
        self.json(
            Method::GET,
            &format!("NFSe/{}/Eventos", segmento(chave)?),
            None,
        )
        .await
    }

    async fn json(
        &self,
        method: Method,
        path: &str,
        corpo: Option<Value>,
    ) -> Result<Resposta, Erro> {
        let url = self
            .base
            .join(path)
            .map_err(|e| Erro::Entrada(e.to_string()))?;
        let mut request = self
            .http
            .request(method, url)
            .header("accept", "application/json");
        if let Some(value) = corpo {
            let bytes = serde_json::to_vec(&value)
                .map_err(|e| Erro::Entrada(format!("JSON inválido: {e}")))?;
            request = request
                .header("content-type", "application/json")
                .body(bytes);
        }
        let response = request.send().await.map_err(|e| {
            if e.is_timeout() {
                Erro::Transporte("timeout".into())
            } else {
                Erro::Transporte(e.to_string())
            }
        })?;
        let status = response.status();
        let headers: Vec<(String, String)> = response
            .headers()
            .iter()
            .filter_map(|(k, v)| Some((k.as_str().to_string(), v.to_str().ok()?.to_string())))
            .collect();
        let mut response = response;
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| Erro::Transporte(e.to_string()))?
        {
            if chunk.len() > self.config.limite_resposta.saturating_sub(bytes.len()) {
                return Err(Erro::LimiteResposta(self.config.limite_resposta));
            }
            bytes.extend_from_slice(&chunk);
        }
        let body = if bytes.is_empty() {
            CorpoResposta::Vazio
        } else if headers
            .iter()
            .any(|(k, v)| k == "content-type" && v.to_ascii_lowercase().contains("json"))
        {
            CorpoResposta::Json(
                serde_json::from_slice(&bytes)
                    .map_err(|e| Erro::RespostaMalformada(e.to_string()))?,
            )
        } else {
            CorpoResposta::Bytes(bytes)
        };
        let resposta = Resposta {
            status: status.as_u16(),
            headers,
            corpo: body,
        };
        if !status.is_success() {
            return Err(Erro::Http {
                status: status.as_u16(),
                fiscal: fiscal_error(&resposta),
                resposta,
            });
        }
        Ok(resposta)
    }
}

fn segmento(value: &str) -> Result<String, Erro> {
    if value.is_empty() || value.contains('/') || value.contains('?') || value.contains('#') {
        return Err(Erro::Entrada("identificador de rota inválido".into()));
    }
    Ok(value.to_string())
}

fn fiscal_error(response: &Resposta) -> Option<ErroFiscal> {
    let CorpoResposta::Json(value) = &response.corpo else {
        return None;
    };
    Some(ErroFiscal {
        codigo: value
            .get("codigo")
            .and_then(Value::as_str)
            .map(str::to_string),
        mensagem: value
            .get("mensagem")
            .and_then(Value::as_str)
            .map(str::to_string),
        detalhes: value.clone(),
    })
}

pub fn status_ok(status: u16) -> bool {
    StatusCode::from_u16(status)
        .map(|s| s.is_success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejeita_segmento_com_escape_de_rota() {
        assert!(segmento("").is_err());
        assert!(segmento("a/b").is_err());
        assert!(segmento("a?b").is_err());
        assert_eq!(segmento("abc").unwrap(), "abc");
    }

    #[test]
    fn exige_https_e_preserva_prefixo_da_base() {
        let mut config = Configuracao::nova(Ambiente::Producao, Servico::Sefin);
        config.url_base = "http://127.0.0.1:8080/base-prefix".into();
        assert!(matches!(
            Cliente::novo(Some(("key", "cert")), config),
            Err(Erro::Entrada(_))
        ));

        let mut config = Configuracao::nova(Ambiente::Producao, Servico::Sefin);
        config.url_base = "https://example.test/base-prefix".into();
        let base = Url::parse(&format!("{}/", config.url_base)).unwrap();
        assert_eq!(base.join("nfse").unwrap().path(), "/base-prefix/nfse");
    }

    #[test]
    fn classifica_status_http() {
        assert!(status_ok(200));
        assert!(status_ok(204));
        assert!(!status_ok(400));
        assert!(!status_ok(599));
    }

    #[test]
    fn extrai_erro_fiscal_sem_perder_corpo() {
        let resposta = Resposta {
            status: 422,
            headers: vec![("content-type".into(), "application/json".into())],
            corpo: CorpoResposta::Json(
                serde_json::json!({"codigo":"E1", "mensagem":"rejeitada", "erros":[{"campo":"x"}]}),
            ),
        };
        let erro = fiscal_error(&resposta).unwrap();
        assert_eq!(erro.codigo.as_deref(), Some("E1"));
        assert_eq!(erro.mensagem.as_deref(), Some("rejeitada"));
        assert_eq!(erro.detalhes["erros"][0]["campo"], "x");
    }
}
