//! Cliente REST do Ambiente Nacional da NFS-e Via, com autenticação mútua.
//!
//! **Experimental e nunca usado contra o Ambiente Nacional.** As rotas e os
//! nomes de campos estão pendentes de confirmação no Swagger; veja [`Contrato`].
//!
//! - O certificado do servidor é sempre conferido.
//! - Nenhum envio é repetido sozinho. Quando a resposta não é conclusiva, o erro
//!   é [`ViaError::EnvioIncerto`]: consulte antes de reenviar.
//! - Ter protocolo não é ter nota autorizada. O guia vigente (Anexo II v1.02)
//!   diz que a validação acontece depois da recepção.
//!
//! ```no_run
//! use fiscal_crypto::certificate::{
//!     SignatureAlgorithm, load_certificate, sign_nfse_via_xml_with_algorithm,
//! };
//! use fiscal_nfse_via::cliente::{ClienteVia, Configuracao, ResultadoConsulta};
//! use fiscal_nfse_via::nota::Ambiente;
//! use fiscal_nfse_via::{ChaveAcesso, NfseVia, build_nfse_via_xml};
//!
//! # async fn exemplo(nota: NfseVia, chave: ChaveAcesso) -> Result<(), Box<dyn std::error::Error>> {
//! let certificado = load_certificate(&std::fs::read("concessionaria.pfx")?, "senha")?;
//! let xml = sign_nfse_via_xml_with_algorithm(
//!     &build_nfse_via_xml(&nota, &chave)?,
//!     &certificado.private_key,
//!     &certificado.certificate,
//!     SignatureAlgorithm::Sha1,
//! )?;
//! let cliente = ClienteVia::novo(&certificado, Configuracao::nova(Ambiente::Homologacao))?;
//! let recebimento = cliente.enviar_nota(&chave, &xml).await?;
//! match cliente.consultar_protocolo(&recebimento.protocolo).await? {
//!     ResultadoConsulta::Validado { .. } => println!("nota validada"),
//!     outro => println!("ainda não validada: {outro:?}"),
//! }
//! # Ok(())
//! # }
//! ```

mod contrato;

use std::error::Error as _;
use std::fmt;
use std::io::Write as _;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use fiscal_core::types::CertificateData;
use flate2::Compression;
use flate2::write::GzEncoder;
use reqwest::header::{ACCEPT, CONTENT_TYPE};
use reqwest::{Certificate, Client, Identity, StatusCode, Url, redirect, retry, tls};
use serde_json::Value;

pub use contrato::Contrato;

use crate::chave::{ChaveAcesso, TipoEvento};
use crate::error::{Notificacao, Result, ViaError};
use crate::nota::Ambiente;

const URL_PRODUCAO: &str = "https://certificado.api.via.nfse.gov.br";
const URL_PRODUCAO_RESTRITA: &str = "https://producaorestrita.certificado.api.via.nfse.gov.br";
const JSON: &str = "application/json";

/// Endereço, tempos e contrato usados pelo cliente.
#[derive(Debug, Clone)]
pub struct Configuracao {
    /// Ambiente. O `tpAmb` de cada XML precisa ser o mesmo (erro 1133).
    pub ambiente: Ambiente,
    /// Endereço do servidor, sempre `https`.
    pub url_base: String,
    /// Autoridades certificadoras aceitas além das do sistema, em PEM.
    pub ca_adicional_pem: Option<String>,
    /// Tempo máximo para conectar.
    pub tempo_conexao: Duration,
    /// Tempo máximo do pedido inteiro.
    pub tempo_total: Duration,
    /// Rotas e nomes de campos.
    pub contrato: Contrato,
}

impl Configuracao {
    /// Endereço oficial do ambiente e contrato provisório.
    pub fn nova(ambiente: Ambiente) -> Self {
        let url_base = match ambiente {
            Ambiente::Producao => URL_PRODUCAO,
            Ambiente::Homologacao => URL_PRODUCAO_RESTRITA,
        };
        Self {
            ambiente,
            url_base: url_base.into(),
            ca_adicional_pem: None,
            tempo_conexao: Duration::from_secs(15),
            tempo_total: Duration::from_secs(60),
            contrato: Contrato::provisorio(),
        }
    }
}

/// Confirmação de que o documento foi recebido. **Não** é autorização.
#[derive(Debug, Clone, PartialEq)]
pub struct Recebimento {
    /// Protocolo de recepção, usado na consulta.
    pub protocolo: String,
    /// Avisos que vieram junto.
    pub notificacoes: Vec<Notificacao>,
    /// Resposta completa, útil enquanto o contrato não for confirmado.
    pub resposta: Value,
}

/// O que o Ambiente Nacional sabe do documento consultado.
#[derive(Debug, Clone, PartialEq)]
pub enum ResultadoConsulta {
    /// O documento foi validado. É o único resultado que confirma a nota ou o
    /// evento.
    Validado {
        /// Resposta completa.
        resposta: Value,
    },
    /// O documento foi rejeitado, na recepção ou na validação.
    Rejeitado {
        /// Motivos informados.
        notificacoes: Vec<Notificacao>,
        /// Resposta completa.
        resposta: Value,
    },
    /// Há registro do documento, mas a resposta não traz o texto que confirma
    /// a validação. Ele pode estar em processamento.
    SemConclusao {
        /// Resposta completa.
        resposta: Value,
    },
    /// Não há registro. Logo depois de um envio, o documento ainda pode
    /// aparecer: repita a consulta antes de reenviar.
    SemRegistro,
}

/// Nota substituta e evento 105102, enviados juntos. Os XMLs já vão assinados.
#[derive(Debug, Clone, Copy)]
pub struct EnvioSubstituicao<'a> {
    /// Chave da nota substituída.
    pub chave_substituida: &'a ChaveAcesso,
    /// Chave da nota substituta.
    pub chave_substituta: &'a ChaveAcesso,
    /// XML da nota substituta.
    pub nota: &'a str,
    /// XML do evento de cancelamento por substituição.
    pub evento: &'a str,
}

/// Cliente da concessionária.
pub struct ClienteVia {
    http: Client,
    url_base: Url,
    ambiente: Ambiente,
    contrato: Contrato,
}

impl fmt::Debug for ClienteVia {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClienteVia")
            .field("url_base", &self.url_base.as_str())
            .field("ambiente", &self.ambiente)
            .finish_non_exhaustive()
    }
}

impl ClienteVia {
    /// Prepara o cliente com o e-CNPJ da concessionária.
    pub fn novo(certificado: &CertificateData, config: Configuracao) -> Result<Self> {
        // O reqwest não escolhe o provedor de criptografia. A instalação vale
        // para o processo e não faz mal se outro cliente já instalou.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();

        let url_base = Url::parse(config.url_base.trim_end_matches('/'))
            .ok()
            .filter(|u| u.scheme() == "https" && u.query().is_none() && u.fragment().is_none())
            .ok_or_else(|| ViaError::entrada("url_base", "esperado um endereço https"))?;
        let falha = |e: reqwest::Error| ViaError::Certificado(causa(e));
        let identidade = Identity::from_pem(
            format!("{}\n{}", certificado.private_key, certificado.certificate).as_bytes(),
        )
        .map_err(falha)?;
        let mut http = Client::builder()
            .tls_backend_rustls()
            .tls_version_min(tls::Version::TLS_1_2)
            .https_only(true)
            .identity(identidade)
            // Seguir um redirecionamento mandaria o documento a outro endereço.
            .redirect(redirect::Policy::none())
            .retry(retry::never())
            .connect_timeout(config.tempo_conexao)
            .timeout(config.tempo_total);
        if let Some(pem) = &config.ca_adicional_pem {
            let cas = Certificate::from_pem_bundle(pem.as_bytes()).map_err(falha)?;
            if cas.is_empty() {
                return Err(ViaError::Certificado("nenhuma CA adicional no PEM".into()));
            }
            http = http.tls_certs_merge(cas);
        }
        Ok(Self {
            http: http.build().map_err(falha)?,
            url_base,
            ambiente: config.ambiente,
            contrato: config.contrato,
        })
    }

    /// Envia uma nota assinada.
    pub async fn enviar_nota(&self, chave: &ChaveAcesso, xml: &str) -> Result<Recebimento> {
        self.conferir(xml, &chave.id_nfse_via())?;
        let c = &self.contrato;
        let corpo = contrato::montar(&[
            (&c.pedido_cnpj, chave.cnpj()),
            (&c.pedido_chave, chave.as_str()),
            (&c.pedido_nota, &compactar(xml)),
        ])?;
        self.enviar(&c.rota_nota, corpo, chave.as_str()).await
    }

    /// Envia um evento de cancelamento (101101) assinado.
    pub async fn cancelar(&self, chave: &ChaveAcesso, evento: &str) -> Result<Recebimento> {
        let id = chave.id_evento(TipoEvento::Cancelamento, 1)?;
        self.conferir(evento, &id)?;
        let c = &self.contrato;
        let corpo = contrato::montar(&[
            (&c.pedido_cnpj, chave.cnpj()),
            (&c.pedido_chave, chave.as_str()),
            (&c.pedido_evento, &compactar(evento)),
        ])?;
        self.enviar(&c.rota_cancelamento, corpo, &id).await
    }

    /// Envia a nota substituta e o evento 105102 no mesmo pedido.
    ///
    /// A chave do pedido é a da nota **substituída**, como no passo a passo
    /// v1.0. O Anexo II só diz "chave de acesso do documento"; confirme no
    /// Swagger.
    pub async fn substituir(&self, envio: EnvioSubstituicao<'_>) -> Result<Recebimento> {
        let (antiga, nova) = (envio.chave_substituida, envio.chave_substituta);
        self.conferir(envio.nota, &nova.id_nfse_via())?;
        self.conferir(
            envio.evento,
            &antiga.id_evento(TipoEvento::CancelamentoPorSubstituicao, 1)?,
        )?;
        for (xml, campo, chave) in [
            (envio.nota, "chSubstda", antiga),
            (envio.evento, "chSubstituta", nova),
        ] {
            if !xml.contains(&format!("<{campo}>{chave}</{campo}>")) {
                return Err(ViaError::entrada(
                    campo,
                    "a nota e o evento não se referem à mesma substituição",
                ));
            }
        }
        let c = &self.contrato;
        let corpo = contrato::montar(&[
            (&c.pedido_cnpj, antiga.cnpj()),
            (&c.pedido_chave, antiga.as_str()),
            (&c.pedido_nota, &compactar(envio.nota)),
            (&c.pedido_evento, &compactar(envio.evento)),
        ])?;
        self.enviar(&c.rota_substituicao, corpo, nova.as_str())
            .await
    }

    /// Consulta o resultado pelo protocolo de recepção.
    pub async fn consultar_protocolo(&self, protocolo: &str) -> Result<ResultadoConsulta> {
        let aceito = |c: u8| c.is_ascii_alphanumeric() || c == b'-';
        if !(1..=60).contains(&protocolo.len()) || !protocolo.bytes().all(aceito) {
            return Err(ViaError::entrada(
                "protocolo",
                "esperados até 60 letras, números ou hífens",
            ));
        }
        self.consultar(&self.contrato.rota_consulta_protocolo, protocolo)
            .await
    }

    /// Consulta o resultado de uma nota pela chave de acesso.
    pub async fn consultar_chave(&self, chave: &ChaveAcesso) -> Result<ResultadoConsulta> {
        self.consultar(&self.contrato.rota_consulta_chave, chave.as_str())
            .await
    }

    /// Consulta o resultado de um evento pelo identificador `EVT…`.
    ///
    /// O guia v1.02 fala em "chave de acesso – identificador", sem dizer o
    /// formato para eventos; confirme no Swagger.
    pub async fn consultar_evento(
        &self,
        chave: &ChaveAcesso,
        tipo: TipoEvento,
    ) -> Result<ResultadoConsulta> {
        let id = chave.id_evento(tipo, 1)?;
        self.consultar(&self.contrato.rota_consulta_chave, &id)
            .await
    }

    /// Pega enganos antes do envio. Não confere a assinatura nem o XSD.
    fn conferir(&self, xml: &str, id: &str) -> Result<()> {
        if !xml.contains(&format!(" id=\"{id}\"")) {
            return Err(ViaError::entrada("id", "o XML não é do documento indicado"));
        }
        if !xml.contains("<Signature ") {
            return Err(ViaError::entrada("Signature", "o XML não está assinado"));
        }
        if !xml.contains(&format!("<tpAmb>{}</tpAmb>", self.ambiente.codigo())) {
            return Err(ViaError::entrada(
                "tpAmb",
                "o ambiente do XML não é o do cliente (erro 1133)",
            ));
        }
        Ok(())
    }

    fn url(&self, rota: &str) -> Result<Url> {
        let base = self.url_base.as_str().trim_end_matches('/');
        // A rota não pode trocar o servidor: "@outro" viraria usuário e host.
        if !rota.starts_with('/') {
            return Err(ViaError::entrada("Contrato", "a rota deve começar com /"));
        }
        Url::parse(&format!("{base}{rota}"))
            .map_err(|_| ViaError::entrada("Contrato", "rota inválida"))
    }

    async fn consultar(&self, rota: &str, valor: &str) -> Result<ResultadoConsulta> {
        if !rota.contains("{valor}") {
            return Err(ViaError::entrada(
                "Contrato",
                "a rota de consulta deve conter {valor}",
            ));
        }
        let resposta = self
            .http
            .get(self.url(&rota.replace("{valor}", valor))?)
            .header(ACCEPT, JSON)
            .send()
            .await
            .map_err(|e| {
                if e.is_connect() {
                    ViaError::SemConexao(causa(e))
                } else {
                    ViaError::SemResposta(causa(e))
                }
            })?;
        let status = resposta.status();
        if status == StatusCode::NO_CONTENT {
            return Ok(ResultadoConsulta::SemRegistro);
        }
        let http = status.as_u16();
        let texto = resposta
            .text()
            .await
            .map_err(|e| ViaError::SemResposta(causa(e)))?;
        let corpo = serde_json::from_str::<Value>(&texto);
        let c = &self.contrato;
        if !status.is_success() {
            // Aqui a recusa é do pedido de consulta, não do documento.
            return Err(match corpo {
                Ok(v) if c.sucesso(&v) == Some(false) => ViaError::Rejeicao {
                    http,
                    notificacoes: c.notificacoes(&v),
                },
                _ => ViaError::HttpInesperado(http),
            });
        }
        let corpo = corpo.map_err(|_| ViaError::RespostaIlegivel("não é um JSON válido"))?;
        if corpo.is_null() {
            return Ok(ResultadoConsulta::SemRegistro);
        }
        let sucesso = c
            .sucesso(&corpo)
            .ok_or(ViaError::RespostaIlegivel("falta o indicador de sucesso"))?;
        let sem_dados = c.sem_dados(&corpo);
        Ok(if sem_dados && (sucesso || c.so_alertas(&corpo)) {
            ResultadoConsulta::SemRegistro
        } else if !sucesso {
            ResultadoConsulta::Rejeitado {
                notificacoes: c.notificacoes(&corpo),
                resposta: corpo,
            }
        } else if c.validado(&corpo) {
            ResultadoConsulta::Validado { resposta: corpo }
        } else {
            ResultadoConsulta::SemConclusao { resposta: corpo }
        })
    }

    async fn enviar(&self, rota: &str, corpo: String, identificador: &str) -> Result<Recebimento> {
        let incerto = |motivo: String| ViaError::EnvioIncerto {
            identificador: identificador.to_owned(),
            motivo,
        };
        let resposta = self
            .http
            .post(self.url(rota)?)
            .header(CONTENT_TYPE, JSON)
            .header(ACCEPT, JSON)
            .body(corpo)
            .send()
            .await
            .map_err(|e| {
                if e.is_connect() {
                    ViaError::SemConexao(causa(e))
                } else {
                    incerto(causa(e))
                }
            })?;
        let status = resposta.status();
        let http = status.as_u16();
        // Um erro do servidor não diz se o documento foi gravado.
        if status.is_server_error() {
            return Err(incerto(format!("HTTP {http}")));
        }
        let texto = resposta.text().await;
        let corpo = texto
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .unwrap_or(Value::Null);
        let c = &self.contrato;
        let notificacoes = c.notificacoes(&corpo);
        match c.sucesso(&corpo) {
            Some(false) => Err(ViaError::Rejeicao { http, notificacoes }),
            _ if !status.is_success() => Err(ViaError::HttpInesperado(http)),
            Some(true) => match contrato::texto(&corpo, &c.resposta_protocolo) {
                Some(protocolo) => Ok(Recebimento {
                    protocolo,
                    notificacoes,
                    resposta: corpo,
                }),
                None => Err(incerto(format!("HTTP {http} sem protocolo"))),
            },
            None => Err(incerto(format!("HTTP {http} com resposta ilegível"))),
        }
    }
}

/// XML em GZip e Base64, como o guia pede.
fn compactar(xml: &str) -> String {
    let mut gzip = GzEncoder::new(Vec::new(), Compression::default());
    gzip.write_all(xml.as_bytes())
        .and_then(|()| gzip.finish())
        .map(|bytes| BASE64.encode(bytes))
        .expect("gravar em memória não falha")
}

/// Mensagem do erro com as causas, sem o endereço do pedido.
fn causa(erro: reqwest::Error) -> String {
    let erro = erro.without_url();
    let mut texto = erro.to_string();
    let mut origem = erro.source();
    while let Some(e) = origem {
        texto.push_str(": ");
        texto.push_str(&e.to_string());
        origem = e.source();
    }
    texto
}
