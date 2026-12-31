//! Cliente REST do contribuinte para a Sefin Nacional e o ADN, com autenticação
//! mútua.
//!
//! **Experimental e nunca usado contra os servidores oficiais.** As rotas vêm
//! dos manuais públicos; quase todos os nomes de campos do JSON estão pendentes
//! de confirmação no Swagger, que exige certificado. Veja [`Contrato`].
//!
//! - O certificado do servidor é sempre conferido.
//! - Nenhum envio é repetido sozinho. Quando a resposta não é conclusiva, o erro
//!   é [`Erro::EnvioIncerto`]: consulte antes de reenviar.
//! - O XML vai e volta em GZip e Base64, dentro de JSON.
//! - O cliente não valida a assinatura do que recebe, nem o esquema.
//!
//! Cada [`Cliente`] fala com um [`Servico`]: a Sefin emite, registra eventos e
//! consulta; o ADN distribui documentos por NSU.
//!
//! ```no_run
//! use fiscal_crypto::certificate::{load_certificate, sign_dps_xml};
//! use fiscal_nfse::national_client::{Ambiente, Cliente, Configuracao, Erro, Servico};
//! use fiscal_nfse::nfse_102::{DpsBuildData, build_dps_xml};
//!
//! # async fn exemplo(dps: DpsBuildData) -> Result<(), Box<dyn std::error::Error>> {
//! let certificado = load_certificate(&std::fs::read("prestador.pfx")?, "senha")?;
//! let xml = sign_dps_xml(
//!     &build_dps_xml(&dps)?,
//!     &certificado.private_key,
//!     &certificado.certificate,
//! )?;
//! let config = Configuracao::nova(Ambiente::Homologacao, Servico::Sefin);
//! let sefin = Cliente::novo(&certificado, config)?;
//! match sefin.emitir_dps(&xml).await {
//!     Ok(nota) => println!("NFS-e {}: {}", nota.chave, nota.xml),
//!     // A DPS pode ter chegado: pergunte antes de reenviar.
//!     Err(Erro::EnvioIncerto { identificador, .. }) => {
//!         if let Some(dps) = sefin.consultar_dps(&identificador).await? {
//!             let nota = sefin.consultar_nfse(&dps.chave).await?;
//!             println!("a nota já existia: {nota:?}");
//!         }
//!     }
//!     Err(erro) => return Err(erro.into()),
//! }
//! # Ok(())
//! # }
//! ```

mod contrato;
mod erro;
mod pacote;

use std::error::Error as _;
use std::fmt;
use std::time::Duration;

use fiscal_core::FiscalDate;
use fiscal_core::types::CertificateData;
use reqwest::header::{ACCEPT, CONTENT_TYPE};
use reqwest::{Certificate, Client, Identity, RequestBuilder, Url, redirect, retry, tls};
use serde_json::Value;

pub use contrato::Contrato;
pub use erro::{Erro, Mensagem, Result};
pub use pacote::{compactar, descompactar};

use crate::evento_102::chave_valida;
use crate::nfse_102::valid_id_dps;
use contrato::{achar, montar, preencher, texto};

const SEFIN_PRODUCAO: &str = "https://sefin.nfse.gov.br/v2";
const SEFIN_RESTRITA: &str = "https://sefin.producaorestrita.nfse.gov.br/API/SefinNacional";
const ADN_PRODUCAO: &str = "https://adn.nfse.gov.br/contribuintes";
const ADN_RESTRITA: &str = "https://adn.producaorestrita.nfse.gov.br/contribuintes";
const JSON: &str = "application/json";
const PDF: &str = "application/pdf";

/// Ambiente do Sistema Nacional.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ambiente {
    /// Notas com valor fiscal (`tpAmb` 1).
    Producao,
    /// Produção restrita, para testes (`tpAmb` 2).
    Homologacao,
}

impl Ambiente {
    fn codigo(self) -> &'static str {
        match self {
            Self::Producao => "1",
            Self::Homologacao => "2",
        }
    }
}

/// API com que o cliente fala.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Servico {
    /// Sefin Nacional: emissão, eventos e consultas.
    Sefin,
    /// Ambiente de Dados Nacional: distribuição de documentos.
    Adn,
}

/// Endereço, limites e contrato usados pelo cliente.
#[derive(Debug, Clone)]
pub struct Configuracao {
    /// Ambiente. O `tpAmb` de cada XML precisa ser o mesmo.
    pub ambiente: Ambiente,
    /// API com que o cliente fala.
    pub servico: Servico,
    /// Endereço do servidor, sempre `https`. O prefixo da rota é preservado.
    pub url_base: String,
    /// Autoridades certificadoras aceitas além das do sistema, em PEM.
    pub ca_adicional_pem: Option<String>,
    /// Tempo máximo para conectar.
    pub tempo_conexao: Duration,
    /// Tempo máximo do pedido inteiro.
    pub tempo_total: Duration,
    /// Tamanho máximo, em bytes, da resposta e de cada XML descompactado.
    pub limite_resposta: usize,
    /// Rotas e nomes de campos.
    pub contrato: Contrato,
}

impl Configuracao {
    /// Endereço publicado no portal da NFS-e e contrato provisório.
    ///
    /// Na produção, a Sefin tem um endereço por leiaute. O padrão é o do 1.02;
    /// para o 1.01, troque `url_base` por `https://sefin.nfse.gov.br/SefinNacional`.
    pub fn nova(ambiente: Ambiente, servico: Servico) -> Self {
        let url_base = match (ambiente, servico) {
            (Ambiente::Producao, Servico::Sefin) => SEFIN_PRODUCAO,
            (Ambiente::Homologacao, Servico::Sefin) => SEFIN_RESTRITA,
            (Ambiente::Producao, Servico::Adn) => ADN_PRODUCAO,
            (Ambiente::Homologacao, Servico::Adn) => ADN_RESTRITA,
        };
        Self {
            ambiente,
            servico,
            url_base: url_base.into(),
            ca_adicional_pem: None,
            tempo_conexao: Duration::from_secs(15),
            tempo_total: Duration::from_secs(60),
            limite_resposta: 16 * 1024 * 1024,
            contrato: Contrato::provisorio(),
        }
    }
}

/// Corpo de uma resposta HTTP.
#[derive(Debug, Clone, PartialEq)]
pub enum CorpoResposta {
    /// JSON válido.
    Json(Value),
    /// Qualquer outro conteúdo.
    Bytes(Vec<u8>),
    /// Sem corpo.
    Vazio,
}

/// Resposta HTTP que o contrato não explica.
#[derive(Debug, Clone, PartialEq)]
pub struct Resposta {
    /// Status HTTP.
    pub status: u16,
    /// Cabeçalhos que são texto.
    pub headers: Vec<(String, String)>,
    /// Corpo.
    pub corpo: CorpoResposta,
}

impl Resposta {
    fn sucesso(&self) -> bool {
        (200..300).contains(&self.status)
    }

    fn json(&self) -> &Value {
        match &self.corpo {
            CorpoResposta::Json(v) => v,
            _ => &Value::Null,
        }
    }
}

/// NFS-e gerada a partir da DPS enviada.
#[derive(Debug, Clone, PartialEq)]
pub struct NfseEmitida {
    /// Chave de acesso, com 50 posições.
    pub chave: String,
    /// XML da NFS-e, como o Sistema Nacional devolveu.
    pub xml: String,
    /// Avisos que vieram junto.
    pub alertas: Vec<Mensagem>,
    /// Resposta completa, útil enquanto o contrato não for confirmado.
    pub resposta: Value,
}

/// NFS-e consultada pela chave.
#[derive(Debug, Clone, PartialEq)]
pub struct NfseConsultada {
    /// XML da NFS-e. Ele não diz se a nota foi cancelada: consulte os eventos.
    pub xml: String,
    /// Resposta completa.
    pub resposta: Value,
}

/// NFS-e gerada a partir de uma DPS.
#[derive(Debug, Clone, PartialEq)]
pub struct DpsConsultada {
    /// Chave de acesso da NFS-e.
    pub chave: String,
    /// Resposta completa.
    pub resposta: Value,
}

/// Evento registrado na NFS-e.
#[derive(Debug, Clone, PartialEq)]
pub struct EventoRegistrado {
    /// XML do evento gerado pelo Sistema Nacional.
    pub xml: String,
    /// Resposta completa.
    pub resposta: Value,
}

/// Tipo de consulta aos parâmetros municipais do Sistema Nacional.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum ConsultaParametroMunicipal {
    /// Dados do convênio do município (`/parametros_municipais/{cMun}/convenio`).
    Convenio,
    /// Alíquota vigente para o serviço na competência (`/parametros_municipais/{cMun}/{cTribNac}/aliquota`).
    Aliquota {
        /// Código de tributação nacional com 6 dígitos.
        c_trib_nac: String,
        /// Competência em `AAAA-MM` ou `AAAA-MM-DD`.
        competencia: String,
    },
    /// Histórico de alíquotas do serviço (`/parametros_municipais/{cMun}/{cTribNac}/historicoaliquota`).
    HistoricoAliquota {
        /// Código de tributação nacional com 6 dígitos.
        c_trib_nac: String,
    },
    /// Regimes especiais aplicáveis (`/parametros_municipais/{cMun}/{cTribNac}/regimesespeciais`).
    RegimesEspeciais {
        /// Código de tributação nacional com 6 dígitos.
        c_trib_nac: String,
        /// Competência em `AAAA-MM` ou `AAAA-MM-DD`.
        competencia: String,
    },
    /// Regras de retenções municipais (`/parametros_municipais/{cMun}/retencoes`).
    Retencoes {
        /// Competência em `AAAA-MM` ou `AAAA-MM-DD`.
        competencia: String,
    },
    /// Benefícios municipais (`/parametros_municipais/{cMun}/beneficios`).
    Beneficios {
        /// Número do benefício municipal (14 dígitos), quando filtrado.
        n_bm: Option<String>,
        /// Competência em `AAAA-MM` ou `AAAA-MM-DD`, quando filtrada.
        competencia: Option<String>,
    },
}

/// Resultado de uma consulta de parâmetros municipais.
#[derive(Debug, Clone, PartialEq)]
pub struct ParametroMunicipal {
    /// Código IBGE do município consultado (7 dígitos).
    pub c_mun: String,
    /// Resposta JSON completa devolvida pelo Sistema Nacional.
    pub resposta: Value,
}

/// De quem são os documentos pedidos ao ADN. Sem CNPJ nem CPF, são os do titular
/// do certificado.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FiltroDfe {
    /// CNPJ completo. Com outra raiz que não a do certificado, exige procuração.
    pub cnpj: Option<String>,
    /// CPF. Se não é o do certificado, exige procuração.
    pub cpf: Option<String>,
    /// `false` pede um documento só. Sem valor, fica o padrão do servidor.
    pub lote: Option<bool>,
}

/// Documentos devolvidos pelo ADN.
#[derive(Debug, Clone, PartialEq)]
pub struct LoteDfe {
    /// Documentos, na ordem recebida. Vazio quando não há nenhum.
    pub documentos: Vec<DocumentoDfe>,
    /// Erros e avisos que vieram junto. Com o lote vazio, dizem o motivo.
    pub mensagens: Vec<Mensagem>,
    /// Como a consulta foi autorizada: `InscricaoCertificado`, `CnpjBase` ou
    /// `Procuracao`.
    pub tipo_consulta: Option<String>,
    /// Resposta completa.
    pub resposta: Value,
}

impl LoteDfe {
    /// Maior NSU do lote, ponto de partida da próxima consulta.
    pub fn ultimo_nsu(&self) -> Option<u64> {
        self.documentos.iter().map(|d| d.nsu).max()
    }
}

/// Documento distribuído pelo ADN.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentoDfe {
    /// Número sequencial do documento para o contribuinte.
    pub nsu: u64,
    /// Chave de acesso da NFS-e.
    pub chave: Option<String>,
    /// Tipo do documento, como `NFSE` ou `EVENTO`.
    pub tipo: Option<String>,
    /// Tipo do evento, como `CANCELAMENTO`.
    pub tipo_evento: Option<String>,
    /// Data de geração do NSU, como veio.
    pub data_geracao: Option<String>,
    /// XML do documento.
    pub xml: String,
}

/// O que impediu a leitura da resposta.
enum Falha {
    /// Nada foi enviado.
    Conexao(String),
    /// O pedido saiu, mas a resposta não chegou inteira.
    Resposta(String),
    Limite,
}

/// Cliente de uma das APIs nacionais.
pub struct Cliente {
    http: Client,
    url_base: Url,
    ambiente: Ambiente,
    servico: Servico,
    limite: usize,
    contrato: Contrato,
}

impl fmt::Debug for Cliente {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cliente")
            .field("url_base", &self.url_base.as_str())
            .field("ambiente", &self.ambiente)
            .field("servico", &self.servico)
            .finish_non_exhaustive()
    }
}

impl Cliente {
    /// Prepara o cliente com o certificado de quem se conecta.
    pub fn novo(certificado: &CertificateData, config: Configuracao) -> Result<Self> {
        // O reqwest não escolhe o provedor de criptografia. A instalação vale
        // para o processo e não faz mal se outro cliente já instalou.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();

        let url_base = Url::parse(config.url_base.trim().trim_end_matches('/'))
            .ok()
            .filter(|u| u.scheme() == "https" && u.query().is_none() && u.fragment().is_none())
            .ok_or_else(|| Erro::entrada("url_base", "esperado um endereço https"))?;
        let falha = |e: reqwest::Error| Erro::Certificado(causa(e));
        let identidade = Identity::from_pem(
            format!("{}\n{}", certificado.private_key, certificado.certificate).as_bytes(),
        )
        .map_err(falha)?;
        let mut http = Client::builder()
            .tls_backend_rustls()
            .tls_version_min(tls::Version::TLS_1_2)
            .https_only(true)
            .http1_only()
            .identity(identidade)
            // Seguir um redirecionamento mandaria o documento a outro endereço.
            .redirect(redirect::Policy::none())
            .retry(retry::never())
            .connect_timeout(config.tempo_conexao)
            .timeout(config.tempo_total);
        if let Some(pem) = &config.ca_adicional_pem {
            let cas = Certificate::from_pem_bundle(pem.as_bytes()).map_err(falha)?;
            if cas.is_empty() {
                return Err(Erro::Certificado("nenhuma CA adicional no PEM".into()));
            }
            http = http.tls_certs_merge(cas);
        }
        Ok(Self {
            http: http.build().map_err(falha)?,
            url_base,
            ambiente: config.ambiente,
            servico: config.servico,
            limite: config.limite_resposta,
            contrato: config.contrato,
        })
    }

    // ── Sefin Nacional ──────────────────────────────────────────────────────

    /// Envia uma DPS assinada e recebe a NFS-e.
    ///
    /// Uma DPS com o grupo `subst` substitui a nota indicada: o próprio sistema
    /// registra o cancelamento por substituição (105102).
    ///
    /// Com [`Erro::EnvioIncerto`], chame [`consultar_dps`](Self::consultar_dps)
    /// antes de reenviar.
    pub async fn emitir_dps(&self, xml: &str) -> Result<NfseEmitida> {
        self.exigir(Servico::Sefin)?;
        let id = self.conferir(xml, "infDPS")?;
        if !valid_id_dps(id) {
            return Err(Erro::entrada("infDPS@Id", "esperado DPS e 42 posições"));
        }
        let c = &self.contrato;
        let resposta = self
            .enviar(&c.rota_emissao, montar(&c.pedido_dps, compactar(xml))?, id)
            .await?;
        let incerto = |motivo: &str| self.incerto(id, motivo, &resposta);
        if texto(&resposta, &c.resposta_id_dps).is_some_and(|devolvido| devolvido != id) {
            return Err(incerto("a resposta é de outra DPS"));
        }
        let chave = texto(&resposta, &c.resposta_chave)
            .filter(|chave| chave_valida(chave))
            .ok_or_else(|| incerto("resposta sem a chave de acesso"))?;
        let xml = self
            .documento(&resposta, &c.resposta_nfse, &format!("NFS{chave}"))
            .map_err(|motivo| incerto(&motivo))?;
        Ok(NfseEmitida {
            chave,
            xml,
            alertas: c.alertas(&resposta),
            resposta,
        })
    }

    /// Consulta uma NFS-e pela chave. `None` quando ela não existe.
    pub async fn consultar_nfse(&self, chave: &str) -> Result<Option<NfseConsultada>> {
        self.exigir(Servico::Sefin)?;
        conferir_chave(chave)?;
        let rota = preencher(&self.contrato.rota_nfse, &[("chave", chave)])?;
        let Some(resposta) = self.consultar(&rota).await? else {
            return Ok(None);
        };
        let xml = self
            .documento(
                &resposta,
                &self.contrato.resposta_nfse,
                &format!("NFS{chave}"),
            )
            .map_err(Erro::RespostaIlegivel)?;
        Ok(Some(NfseConsultada { xml, resposta }))
    }

    /// Descobre a NFS-e gerada por uma DPS, pelo `Id` dela. `None` quando nenhuma
    /// foi gerada.
    ///
    /// Só responde a prestador, tomador ou intermediário da nota. Logo depois de
    /// um envio incerto, a nota ainda pode aparecer: repita a consulta antes de
    /// reenviar a DPS.
    pub async fn consultar_dps(&self, id: &str) -> Result<Option<DpsConsultada>> {
        self.exigir(Servico::Sefin)?;
        let Some(resposta) = self.consultar(&self.rota_dps(id)?).await? else {
            return Ok(None);
        };
        let c = &self.contrato;
        if texto(&resposta, &c.resposta_id_dps).is_some_and(|devolvido| devolvido != id) {
            return Err(Erro::RespostaIlegivel("a resposta é de outra DPS".into()));
        }
        let chave = texto(&resposta, &c.resposta_chave)
            .filter(|chave| chave_valida(chave))
            .ok_or_else(|| Erro::RespostaIlegivel("falta a chave de acesso".into()))?;
        Ok(Some(DpsConsultada { chave, resposta }))
    }

    /// Diz se uma DPS já gerou NFS-e, sem revelar a chave. Responde a qualquer
    /// certificado válido.
    ///
    /// A resposta não tem corpo: um endereço errado também devolve 404 e parece
    /// `false`. Na dúvida, use [`consultar_dps`](Self::consultar_dps).
    pub async fn dps_gerou_nfse(&self, id: &str) -> Result<bool> {
        self.exigir(Servico::Sefin)?;
        let resposta = self
            .ler(self.http.head(self.url(&self.rota_dps(id)?)?))
            .await
            .map_err(|f| self.falha_de_consulta(f))?;
        match resposta.status {
            200 => Ok(true),
            404 => Ok(false),
            _ => Err(self.recusa(resposta)),
        }
    }

    /// Envia um pedido de registro de evento assinado e recebe o evento.
    ///
    /// A chave da nota sai do `Id` do pedido. Com [`Erro::EnvioIncerto`], chame
    /// [`consultar_evento`](Self::consultar_evento) antes de reenviar.
    ///
    /// Para as manifestações, as fontes oficiais divergem: o manual descreve esta
    /// rota também para quem não emitiu a nota, mas o Anexo II diz que quem as
    /// recebe é o ADN, que não tem rota pública para isso.
    pub async fn registrar_evento(&self, xml: &str) -> Result<EventoRegistrado> {
        self.exigir(Servico::Sefin)?;
        let id = self.conferir(xml, "infPedReg")?;
        let (chave, tipo) = id
            .strip_prefix("PRE")
            .and_then(|resto| resto.split_at_checked(50))
            .filter(|(chave, tipo)| chave_valida(chave) && tipo_valido(tipo))
            .ok_or_else(|| {
                Erro::entrada("infPedReg@Id", "esperado PRE, a chave e o tipo do evento")
            })?;
        let c = &self.contrato;
        let rota = preencher(&c.rota_eventos, &[("chave", chave)])?;
        let resposta = self
            .enviar(&rota, montar(&c.pedido_evento, compactar(xml))?, id)
            .await?;
        let xml = self
            .documento(&resposta, &c.resposta_evento, &format!("EVT{chave}{tipo}"))
            .map_err(|motivo| self.incerto(id, &motivo, &resposta))?;
        Ok(EventoRegistrado { xml, resposta })
    }

    /// Consulta um evento da NFS-e. `None` quando ele não existe.
    ///
    /// `tipo` é o código, como `101101`. `sequencia` é 1 nos eventos que só
    /// acontecem uma vez, como o cancelamento.
    pub async fn consultar_evento(
        &self,
        chave: &str,
        tipo: &str,
        sequencia: u16,
    ) -> Result<Option<EventoRegistrado>> {
        self.exigir(Servico::Sefin)?;
        conferir_chave(chave)?;
        if !tipo_valido(tipo) {
            return Err(Erro::entrada("tipo", "esperados 6 dígitos"));
        }
        let valores = [
            ("chave", chave),
            ("tipo", tipo),
            ("sequencia", &sequencia.to_string()),
        ];
        let rota = preencher(&self.contrato.rota_evento, &valores)?;
        let Some(resposta) = self.consultar(&rota).await? else {
            return Ok(None);
        };
        let xml = self
            .documento(
                &resposta,
                &self.contrato.resposta_evento,
                &format!("EVT{chave}{tipo}"),
            )
            .map_err(Erro::RespostaIlegivel)?;
        Ok(Some(EventoRegistrado { xml, resposta }))
    }

    /// Baixa o PDF oficial do DANFSE pela chave de acesso da NFS-e.
    ///
    /// Valida o cabeçalho `%PDF-` e respeita `limite_resposta`.
    pub async fn obter_danfse(&self, chave: &str) -> Result<Vec<u8>> {
        self.exigir(Servico::Sefin)?;
        conferir_chave(chave)?;
        let rota = preencher(&self.contrato.rota_danfse, &[("chave", chave)])?;
        let resposta = self
            .ler_com_accept(self.get(self.url(&rota)?), PDF)
            .await
            .map_err(|f| self.falha_de_consulta(f))?;
        if !resposta.sucesso() {
            return Err(self.recusa(resposta));
        }
        match resposta.corpo {
            CorpoResposta::Bytes(bytes) if bytes.starts_with(b"%PDF-") => Ok(bytes),
            _ => Err(Erro::RespostaIlegivel(
                "a resposta não é um PDF válido (%PDF-)".into(),
            )),
        }
    }

    /// Consulta os parâmetros municipais no Sistema Nacional (convênio, alíquota,
    /// histórico de alíquota, regimes especiais, retenções ou benefícios).
    pub async fn consultar_parametros(
        &self,
        c_mun: &str,
        consulta: ConsultaParametroMunicipal,
    ) -> Result<ParametroMunicipal> {
        self.exigir(Servico::Sefin)?;
        conferir_municipio(c_mun)?;
        let c = &self.contrato;
        let (rota, query): (String, Vec<(&str, String)>) = match consulta {
            ConsultaParametroMunicipal::Convenio => (
                preencher(&c.rota_param_convenio, &[("cMun", c_mun)])?,
                Vec::new(),
            ),
            ConsultaParametroMunicipal::Aliquota {
                c_trib_nac,
                competencia,
            } => {
                conferir_trib_nac(&c_trib_nac)?;
                conferir_competencia(&competencia)?;
                (
                    preencher(
                        &c.rota_param_aliquota,
                        &[("cMun", c_mun), ("cTribNac", &c_trib_nac)],
                    )?,
                    vec![("competencia", competencia)],
                )
            }
            ConsultaParametroMunicipal::HistoricoAliquota { c_trib_nac } => {
                conferir_trib_nac(&c_trib_nac)?;
                (
                    preencher(
                        &c.rota_param_historico_aliquota,
                        &[("cMun", c_mun), ("cTribNac", &c_trib_nac)],
                    )?,
                    Vec::new(),
                )
            }
            ConsultaParametroMunicipal::RegimesEspeciais {
                c_trib_nac,
                competencia,
            } => {
                conferir_trib_nac(&c_trib_nac)?;
                conferir_competencia(&competencia)?;
                (
                    preencher(
                        &c.rota_param_regimes_especiais,
                        &[("cMun", c_mun), ("cTribNac", &c_trib_nac)],
                    )?,
                    vec![("competencia", competencia)],
                )
            }
            ConsultaParametroMunicipal::Retencoes { competencia } => {
                conferir_competencia(&competencia)?;
                (
                    preencher(&c.rota_param_retencoes, &[("cMun", c_mun)])?,
                    vec![("competencia", competencia)],
                )
            }
            ConsultaParametroMunicipal::Beneficios { n_bm, competencia } => {
                let mut params = Vec::new();
                if let Some(bm) = n_bm {
                    if bm.len() != 14 || !bm.bytes().all(|b| b.is_ascii_digit()) {
                        return Err(Erro::entrada("n_bm", "esperados 14 dígitos"));
                    }
                    params.push(("nBM", bm));
                }
                if let Some(comp) = competencia {
                    conferir_competencia(&comp)?;
                    params.push(("competencia", comp));
                }
                (
                    preencher(&c.rota_param_beneficios, &[("cMun", c_mun)])?,
                    params,
                )
            }
        };
        let mut url = self.url(&rota)?;
        if !query.is_empty() {
            let mut pares = url.query_pairs_mut();
            for (k, v) in &query {
                pares.append_pair(k, v);
            }
        }
        let resposta = self
            .ler(self.get(url))
            .await
            .map_err(|f| self.falha_de_consulta(f))?;
        if !resposta.sucesso() {
            return Err(self.recusa(resposta));
        }
        match resposta.corpo {
            CorpoResposta::Json(corpo) => Ok(ParametroMunicipal {
                c_mun: c_mun.to_owned(),
                resposta: corpo,
            }),
            _ => Err(Erro::RespostaIlegivel("não é um JSON válido".into())),
        }
    }

    // ── ADN ─────────────────────────────────────────────────────────────────

    /// Pede ao ADN os documentos em que o contribuinte é emitente, tomador ou
    /// intermediário.
    ///
    /// Segundo cópias não oficiais do Swagger, vêm os documentos **depois** do
    /// `nsu` informado; o manual diz que vem o documento do próprio `nsu`. Confira
    /// o NSU de cada documento. Com o lote vazio, espere uma hora: é o que o
    /// manual dos municípios pede.
    pub async fn distribuir_dfe(&self, nsu: u64, filtro: &FiltroDfe) -> Result<LoteDfe> {
        self.exigir(Servico::Adn)?;
        let c = &self.contrato;
        let mut url = self.url(&preencher(&c.rota_dfe, &[("nsu", &nsu.to_string())])?)?;
        if filtro.cnpj.is_some() && filtro.cpf.is_some() {
            return Err(Erro::entrada(
                "FiltroDfe",
                "informe o CNPJ ou o CPF, não os dois (erro E2244)",
            ));
        }
        if let Some(cnpj) = &filtro.cnpj {
            let aceito = |b: u8| b.is_ascii_digit() || b.is_ascii_uppercase();
            if cnpj.len() != 14 || !cnpj.bytes().all(aceito) {
                return Err(Erro::entrada("cnpj", "esperadas 14 posições"));
            }
            url.query_pairs_mut().append_pair(&c.parametro_cnpj, cnpj);
        }
        if let Some(cpf) = &filtro.cpf {
            if cpf.len() != 11 || !cpf.bytes().all(|b| b.is_ascii_digit()) {
                return Err(Erro::entrada("cpf", "esperados 11 dígitos"));
            }
            url.query_pairs_mut().append_pair(&c.parametro_cpf, cpf);
        }
        if let Some(lote) = filtro.lote {
            let lote = if lote { "true" } else { "false" };
            url.query_pairs_mut().append_pair(&c.parametro_lote, lote);
        }
        self.lote(url).await
    }

    /// Pede ao ADN todos os eventos de uma NFS-e.
    pub async fn eventos_da_nfse(&self, chave: &str) -> Result<LoteDfe> {
        self.exigir(Servico::Adn)?;
        conferir_chave(chave)?;
        let rota = preencher(&self.contrato.rota_eventos_adn, &[("chave", chave)])?;
        self.lote(self.url(&rota)?).await
    }

    /// Primeiro NSU gerado para o contribuinte no dia. `None` quando não há.
    ///
    /// O dia é o da geração do NSU, que pode ser depois da emissão da nota.
    pub async fn primeiro_nsu(&self, data: FiscalDate) -> Result<Option<u64>> {
        self.exigir(Servico::Adn)?;
        let c = &self.contrato;
        let rota = preencher(&c.rota_primeiro_nsu, &[("data", &data.to_string())])?;
        let Some(resposta) = self.adn(self.url(&rota)?).await? else {
            return Ok(None);
        };
        numero(&resposta, &c.adn_primeiro_nsu)
            .map(Some)
            .ok_or_else(|| Erro::RespostaIlegivel("falta o primeiro NSU".into()))
    }

    async fn lote(&self, url: Url) -> Result<LoteDfe> {
        let c = &self.contrato;
        let ler = |d: &Value| -> Result<DocumentoDfe> {
            let nsu = numero(d, &c.documento_nsu)
                .ok_or_else(|| Erro::RespostaIlegivel("documento sem NSU".into()))?;
            let xml = texto(d, &c.documento_xml)
                .ok_or("falta o XML")
                .and_then(|x| descompactar(&x, self.limite))
                .map_err(|motivo| Erro::RespostaIlegivel(format!("NSU {nsu}: {motivo}")))?;
            Ok(DocumentoDfe {
                nsu,
                chave: texto(d, &c.resposta_chave),
                tipo: texto(d, &c.documento_tipo),
                tipo_evento: texto(d, &c.documento_tipo_evento),
                data_geracao: texto(d, &c.documento_data),
                xml,
            })
        };
        let resposta = self.ler(self.get(url)).await;
        let resposta = resposta.map_err(|f| self.falha_de_consulta(f))?;
        let documentos = if self.sem_documentos(&resposta) {
            Vec::new()
        } else {
            self.localizados(&resposta)?;
            achar(resposta.json(), &c.adn_documentos)
                .and_then(Value::as_array)
                .ok_or_else(|| Erro::RespostaIlegivel("falta a lista de documentos".into()))?
                .iter()
                .map(ler)
                .collect::<Result<_>>()?
        };
        let corpo = resposta.json();
        let mut mensagens = c.erros(corpo);
        mensagens.extend(c.alertas(corpo));
        Ok(LoteDfe {
            documentos,
            mensagens,
            tipo_consulta: texto(corpo, &c.adn_tipo_consulta),
            resposta: corpo.clone(),
        })
    }

    /// Resposta do ADN com dados. `None` quando ele diz que não há documento.
    async fn adn(&self, url: Url) -> Result<Option<Value>> {
        let resposta = self.ler(self.get(url)).await;
        let resposta = resposta.map_err(|f| self.falha_de_consulta(f))?;
        if self.sem_documentos(&resposta) {
            return Ok(None);
        }
        self.localizados(&resposta)?;
        Ok(Some(resposta.json().clone()))
    }

    /// Quem diz que não há documento é o corpo: um 404 sem ele pode ser um
    /// endereço errado.
    fn sem_documentos(&self, resposta: &Resposta) -> bool {
        let c = &self.contrato;
        (resposta.sucesso() || resposta.status == 404)
            && texto(resposta.json(), &c.adn_situacao).as_deref() == Some(&c.adn_sem_documentos)
    }

    fn localizados(&self, resposta: &Resposta) -> Result<()> {
        let c = &self.contrato;
        if !resposta.sucesso() || !c.erros(resposta.json()).is_empty() {
            return Err(self.recusa(resposta.clone()));
        }
        match texto(resposta.json(), &c.adn_situacao) {
            Some(situacao) if situacao == c.adn_localizados => Ok(()),
            _ => Err(Erro::RespostaIlegivel(
                "falta a situação do processamento".into(),
            )),
        }
    }

    // ── Apoio ───────────────────────────────────────────────────────────────

    fn exigir(&self, servico: Servico) -> Result<()> {
        if self.servico == servico {
            return Ok(());
        }
        Err(Erro::entrada(
            "servico",
            format!("esta operação é do serviço {servico:?}"),
        ))
    }

    /// Pega enganos antes do envio e devolve o `Id` do documento. Não confere a
    /// assinatura nem o XSD.
    fn conferir<'a>(&self, xml: &'a str, elemento: &'static str) -> Result<&'a str> {
        let id = xml
            .split_once(&format!("<{elemento} "))
            .and_then(|(_, resto)| resto.split_once('>'))
            .and_then(|(atributos, _)| atributos.split_once("Id=\""))
            .and_then(|(_, resto)| resto.split_once('"'))
            .map(|(id, _)| id)
            .ok_or_else(|| Erro::entrada(elemento, "o XML não tem este elemento com Id"))?;
        if !xml.contains("<Signature ") {
            return Err(Erro::entrada("Signature", "o XML não está assinado"));
        }
        if !xml.contains(&format!("<tpAmb>{}</tpAmb>", self.ambiente.codigo())) {
            return Err(Erro::entrada(
                "tpAmb",
                "o ambiente do XML não é o do cliente",
            ));
        }
        Ok(id)
    }

    fn rota_dps(&self, id: &str) -> Result<String> {
        if !valid_id_dps(id) {
            return Err(Erro::entrada("id", "esperado DPS e 42 posições"));
        }
        preencher(&self.contrato.rota_dps, &[("id", id)])
    }

    fn url(&self, rota: &str) -> Result<Url> {
        let base = self.url_base.as_str().trim_end_matches('/');
        // A rota não pode trocar o servidor: "@outro" viraria usuário e host.
        if !rota.starts_with('/') {
            return Err(Erro::entrada("Contrato", "a rota deve começar com /"));
        }
        Url::parse(&format!("{base}{rota}")).map_err(|_| Erro::entrada("Contrato", "rota inválida"))
    }

    fn get(&self, url: Url) -> RequestBuilder {
        self.http.get(url)
    }

    /// Consulta que responde 404 com um motivo quando não encontra.
    async fn consultar(&self, rota: &str) -> Result<Option<Value>> {
        let resposta = self.ler(self.get(self.url(rota)?)).await;
        let resposta = resposta.map_err(|f| self.falha_de_consulta(f))?;
        // Um 404 sem motivo pode ser um endereço errado, e não a falta da nota.
        if resposta.status == 404 && !self.contrato.erros(resposta.json()).is_empty() {
            return Ok(None);
        }
        if !resposta.sucesso() {
            return Err(self.recusa(resposta));
        }
        match resposta.corpo {
            CorpoResposta::Json(corpo) => Ok(Some(corpo)),
            _ => Err(Erro::RespostaIlegivel("não é um JSON válido".into())),
        }
    }

    /// Envia um documento, uma única vez.
    async fn enviar(&self, rota: &str, corpo: Value, id: &str) -> Result<Value> {
        let pedido = self
            .http
            .post(self.url(rota)?)
            .header(CONTENT_TYPE, JSON)
            .body(corpo.to_string());
        let resposta = self.ler(pedido).await.map_err(|falha| match falha {
            Falha::Conexao(motivo) => Erro::SemConexao(motivo),
            Falha::Resposta(motivo) => self.incerto(id, &motivo, &Value::Null),
            Falha::Limite => self.incerto(id, "a resposta excede o limite", &Value::Null),
        })?;
        let status = resposta.status;
        // Um erro do servidor não diz se o documento foi gravado.
        if status >= 500 {
            return Err(self.incerto(id, &format!("HTTP {status}"), resposta.json()));
        }
        if !resposta.sucesso() {
            return Err(self.recusa(resposta));
        }
        match resposta.corpo {
            CorpoResposta::Json(corpo) => Ok(corpo),
            _ => Err(self.incerto(
                id,
                &format!("HTTP {status} com resposta ilegível"),
                &Value::Null,
            )),
        }
    }

    /// Envio sem conclusão, com os erros informados na resposta, se houver.
    fn incerto(&self, id: &str, motivo: &str, resposta: &Value) -> Erro {
        let erros = self.contrato.erros(resposta);
        let motivo = if erros.is_empty() {
            motivo.to_owned()
        } else {
            format!("{motivo}: {}", erro::juntar(&erros))
        };
        Erro::EnvioIncerto {
            identificador: id.to_owned(),
            motivo,
        }
    }

    fn recusa(&self, resposta: Resposta) -> Erro {
        let mensagens = self.contrato.erros(resposta.json());
        if mensagens.is_empty() {
            return Erro::Http(resposta);
        }
        Erro::Rejeicao {
            http: resposta.status,
            mensagens,
            resposta: resposta.json().clone(),
        }
    }

    fn falha_de_consulta(&self, falha: Falha) -> Erro {
        match falha {
            Falha::Conexao(motivo) => Erro::SemConexao(motivo),
            Falha::Resposta(motivo) => Erro::SemResposta(motivo),
            Falha::Limite => Erro::LimiteResposta(self.limite),
        }
    }

    /// Descompacta o XML no campo indicado e confere o começo do `Id` dele.
    fn documento(
        &self,
        corpo: &Value,
        campo: &str,
        id: &str,
    ) -> std::result::Result<String, String> {
        let compactado = texto(corpo, campo).ok_or("resposta sem o XML")?;
        let xml = descompactar(&compactado, self.limite)?;
        if !xml.contains(&format!(" Id=\"{id}")) {
            return Err("o XML da resposta é de outro documento".into());
        }
        Ok(xml)
    }

    /// Faz o pedido e lê a resposta, sem passar do limite de bytes.
    async fn ler(&self, pedido: RequestBuilder) -> std::result::Result<Resposta, Falha> {
        self.ler_com_accept(pedido, JSON).await
    }

    async fn ler_com_accept(
        &self,
        pedido: RequestBuilder,
        accept: &str,
    ) -> std::result::Result<Resposta, Falha> {
        let mut resposta = pedido.header(ACCEPT, accept).send().await.map_err(|e| {
            if e.is_connect() {
                Falha::Conexao(causa(e))
            } else {
                Falha::Resposta(causa(e))
            }
        })?;
        let status = resposta.status().as_u16();
        let headers = resposta
            .headers()
            .iter()
            .filter_map(|(k, v)| Some((k.to_string(), v.to_str().ok()?.to_owned())))
            .collect();
        let mut bytes = Vec::new();
        while let Some(parte) = resposta
            .chunk()
            .await
            .map_err(|e| Falha::Resposta(causa(e)))?
        {
            if parte.len() > self.limite - bytes.len() {
                return Err(Falha::Limite);
            }
            bytes.extend_from_slice(&parte);
        }
        let corpo = if bytes.is_empty() {
            CorpoResposta::Vazio
        } else if accept == PDF && bytes.starts_with(b"%PDF-") {
            CorpoResposta::Bytes(bytes)
        } else {
            match serde_json::from_slice(&bytes) {
                Ok(json) => CorpoResposta::Json(json),
                Err(_) => CorpoResposta::Bytes(bytes),
            }
        };
        Ok(Resposta {
            status,
            headers,
            corpo,
        })
    }
}

fn conferir_municipio(c_mun: &str) -> Result<()> {
    if c_mun.len() == 7 && c_mun.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(());
    }
    Err(Erro::entrada("c_mun", "esperados 7 dígitos IBGE"))
}

fn conferir_trib_nac(c_trib_nac: &str) -> Result<()> {
    if c_trib_nac.len() == 6 && c_trib_nac.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(());
    }
    Err(Erro::entrada("c_trib_nac", "esperados 6 dígitos"))
}

fn conferir_competencia(competencia: &str) -> Result<()> {
    let valida = match competencia.len() {
        7 => {
            let b = competencia.as_bytes();
            competencia.starts_with("20")
                && b[2].is_ascii_digit()
                && b[3].is_ascii_digit()
                && b[4] == b'-'
                && b[5].is_ascii_digit()
                && b[6].is_ascii_digit()
                && matches!(
                    &competencia[5..7],
                    "01" | "02"
                        | "03"
                        | "04"
                        | "05"
                        | "06"
                        | "07"
                        | "08"
                        | "09"
                        | "10"
                        | "11"
                        | "12"
                )
        }
        10 => competencia.starts_with("20") && competencia.parse::<FiscalDate>().is_ok(),
        _ => false,
    };
    if valida {
        return Ok(());
    }
    Err(Erro::entrada(
        "competencia",
        "esperada data AAAA-MM ou AAAA-MM-DD válida",
    ))
}

fn conferir_chave(chave: &str) -> Result<()> {
    if chave_valida(chave) {
        return Ok(());
    }
    Err(Erro::entrada("chave", "esperadas 50 posições"))
}

fn tipo_valido(tipo: &str) -> bool {
    tipo.len() == 6 && tipo.bytes().all(|b| b.is_ascii_digit())
}

fn numero(valor: &Value, caminho: &str) -> Option<u64> {
    texto(valor, caminho)?.parse().ok()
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
