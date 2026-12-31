//! Interface padrão de provedor municipal e contexto de execução.
//!
//! O modelo comum ([`crate::model`]) é único; cada provedor implementa
//! [`MunicipalProvider`]. As operações adicionais têm implementação padrão
//! retornando [`MunError::NaoImplementado`], permitindo evolução incremental
//! conforme as capacidades de cada prefeitura ([`ProviderCapabilities`]).

use serde::{Deserialize, Serialize};

#[cfg(feature = "client")]
use crate::capabilities::ProviderCapabilities;
#[cfg(feature = "client")]
use crate::error::{MunError, Result};
use crate::model::Ambiente;
#[cfg(feature = "client")]
use crate::model::{
    CancelInput, ConsultaFaixaInput, ConsultaLinkInput, ConsultaListaOutput, ConsultaLoteOutput,
    ConsultaPeriodoInput, ConsultaRpsInput, EmitInput, EmitOutput, LinkParams, LoteInput,
    LoteOutput, SituacaoLoteOutput, SubstituirInput,
};

/// Credenciais opcionais para provedores que exigem usuário/senha, frase
/// secreta, chave de acesso ou token além (ou no lugar) de mTLS.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CredenciaisProvedor {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usuario: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub senha: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frase_secreta: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chave_acesso: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
}

impl std::fmt::Debug for CredenciaisProvedor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CredenciaisProvedor")
            .field("usuario", &self.usuario.as_ref().map(|_| "***"))
            .field("senha", &self.senha.as_ref().map(|_| "***"))
            .field("frase_secreta", &self.frase_secreta.as_ref().map(|_| "***"))
            .field("chave_acesso", &self.chave_acesso.as_ref().map(|_| "***"))
            .field("token", &self.token.as_ref().map(|_| "***"))
            .finish()
    }
}

/// Contexto de execução: ambiente, certificado do prestador (PFX/DER + senha),
/// credenciais opcionais e sobrescrita de endpoint/CA.
#[derive(Clone)]
pub struct ProviderCtx {
    pub ambiente: Ambiente,
    pub pfx_der: Vec<u8>,
    pub senha: String,
    /// Versão de layout do provedor (ex.: SP: 1 = legado, 2 = reforma). Default 1.
    pub versao: u8,
    /// Inscrição Municipal (CCM) do prestador — necessária p/ cancelar/consultar.
    pub inscricao_municipal: Option<String>,
    /// CNPJ do prestador (remetente).
    pub cnpj: Option<String>,
    /// Código IBGE do município (7 dígitos) para roteamento multi-município.
    pub codigo_municipio: Option<String>,
    /// Código TOM/SIAFI do município junto à Receita Federal (opcional; usado por
    /// provedores como IPM para municípios não mapeados no catálogo).
    pub codigo_tom: Option<String>,
    /// Credenciais opcionais (usuário/senha/token/chave).
    pub credenciais: Option<CredenciaisProvedor>,
    /// Sobrescrita explícita da URL do webservice (útil em homologação local ou mudança de domínio).
    pub endpoint_override: Option<String>,
    /// Autoridades certificadoras adicionais em PEM (para ambientes corporativos/testes TLS locais).
    pub ca_adicional_pem: Option<String>,
}

impl ProviderCtx {
    /// Cria um contexto padrão com certificado PFX e senha.
    pub fn novo(ambiente: Ambiente, pfx_der: Vec<u8>, senha: impl Into<String>) -> Self {
        Self {
            ambiente,
            pfx_der,
            senha: senha.into(),
            versao: 1,
            inscricao_municipal: None,
            cnpj: None,
            codigo_municipio: None,
            codigo_tom: None,
            credenciais: None,
            endpoint_override: None,
            ca_adicional_pem: None,
        }
    }

    /// Resolve a URL efetiva respeitando `endpoint_override`.
    pub fn resolver_endpoint<'a>(&'a self, padrao: &'a str) -> &'a str {
        self.endpoint_override
            .as_deref()
            .filter(|u| !u.trim().is_empty())
            .unwrap_or(padrao)
    }
}

impl std::fmt::Debug for ProviderCtx {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProviderCtx")
            .field("ambiente", &self.ambiente)
            .field("pfx_der", &format!("<{} bytes>", self.pfx_der.len()))
            .field("versao", &self.versao)
            .field("codigo_municipio", &self.codigo_municipio)
            .field("codigo_tom", &self.codigo_tom)
            .field("credenciais", &self.credenciais)
            .field("endpoint_override", &self.endpoint_override)
            .finish()
    }
}

#[cfg(feature = "client")]
impl ProviderCtx {
    /// Constrói um `reqwest::Client` com identidade PKCS#12 (mTLS) a partir do PFX
    /// e CA adicional quando configurada.
    pub fn http_client(&self) -> Result<reqwest::Client> {
        // Garante que o provedor criptográfico ring esteja instalado no rustls de forma idempotente.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();

        let mut builder = reqwest::Client::builder()
            .tls_backend_rustls()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never());

        if !self.pfx_der.is_empty() {
            let cert = fiscal_crypto::certificate::load_certificate(&self.pfx_der, &self.senha)
                .map_err(|e| MunError::Transporte(format!("identidade PKCS#12: {e}")))?;
            let mut identity_pem = cert.certificate.into_bytes();
            identity_pem.extend_from_slice(b"\n");
            identity_pem.extend_from_slice(cert.private_key.as_bytes());
            let identity = reqwest::Identity::from_pem(&identity_pem)
                .map_err(|e| MunError::Transporte(format!("identidade PKCS#12: {e}")))?;
            builder = builder.identity(identity);
        }

        if let Some(pem) = &self.ca_adicional_pem {
            let cas = reqwest::Certificate::from_pem_bundle(pem.as_bytes())
                .map_err(|e| MunError::Transporte(format!("CA adicional inválida: {e}")))?;
            if cas.is_empty() {
                return Err(MunError::Transporte("nenhuma CA adicional no PEM".into()));
            }
            builder = builder.tls_certs_merge(cas);
        }

        builder
            .build()
            .map_err(|e| MunError::Transporte(format!("cliente HTTP: {e}")))
    }
}

/// Interface padrão que todo provedor municipal implementa.
#[cfg(feature = "client")]
#[async_trait::async_trait]
pub trait MunicipalProvider: Send + Sync {
    /// Nome do provedor (ex.: `"DSF"`, `"ISSNet"`, `"Giss"`, `"WebISS"`, `"SAOPAULO"`, `"Simpliss"`).
    fn nome(&self) -> &'static str;

    /// Versão principal do padrão implementado (ex.: `"2.04"`, `"2.03"`, `"2.02"`, `"v1/v2"`).
    fn versao(&self) -> &'static str {
        "1.0"
    }

    /// Metadados de capacidades e métodos de autenticação suportados.
    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities::default()
    }

    /// Códigos IBGE (7 dígitos) atendidos nativamente por este provedor.
    fn municipios(&self) -> &'static [&'static str];

    /// Emite uma NFS-e unitária a partir do RPS.
    async fn emitir(&self, input: &EmitInput, ctx: &ProviderCtx) -> Result<EmitOutput>;

    /// Emite um lote de RPS (síncrono ou assíncrono conforme `LoteInput::modo_sincrono`).
    async fn emitir_lote(&self, _input: &LoteInput, _ctx: &ProviderCtx) -> Result<LoteOutput> {
        Err(MunError::NaoImplementado("emitir_lote"))
    }

    /// Consulta uma NFS-e por número/identificador.
    async fn consultar(&self, _numero_nfse: &str, _ctx: &ProviderCtx) -> Result<EmitOutput> {
        Err(MunError::NaoImplementado("consultar"))
    }

    /// Cancela uma NFS-e.
    async fn cancelar(&self, _input: &CancelInput, _ctx: &ProviderCtx) -> Result<EmitOutput> {
        Err(MunError::NaoImplementado("cancelar"))
    }

    /// Substitui uma NFS-e existente por um novo RPS.
    async fn substituir(&self, _input: &SubstituirInput, _ctx: &ProviderCtx) -> Result<EmitOutput> {
        Err(MunError::NaoImplementado("substituir"))
    }

    /// Consulta o resultado de um lote enviado pelo número de protocolo.
    async fn consultar_lote(
        &self,
        _protocolo: &str,
        _ctx: &ProviderCtx,
    ) -> Result<ConsultaLoteOutput> {
        Err(MunError::NaoImplementado("consultar_lote"))
    }

    /// Consulta a situação de processamento de um lote pelo número de protocolo.
    async fn consultar_situacao_lote(
        &self,
        _protocolo: &str,
        _ctx: &ProviderCtx,
    ) -> Result<SituacaoLoteOutput> {
        Err(MunError::NaoImplementado("consultar_situacao_lote"))
    }

    /// Consulta uma NFS-e pela identificação do RPS.
    async fn consultar_por_rps(
        &self,
        _input: &ConsultaRpsInput,
        _ctx: &ProviderCtx,
    ) -> Result<EmitOutput> {
        Err(MunError::NaoImplementado("consultar_por_rps"))
    }

    /// Consulta NFS-e por faixa numérica.
    async fn consultar_por_faixa(
        &self,
        _input: &ConsultaFaixaInput,
        _ctx: &ProviderCtx,
    ) -> Result<ConsultaListaOutput> {
        Err(MunError::NaoImplementado("consultar_por_faixa"))
    }

    /// Consulta NFS-e por período (serviços prestados ou tomados).
    async fn consultar_por_periodo(
        &self,
        _input: &ConsultaPeriodoInput,
        _ctx: &ProviderCtx,
    ) -> Result<ConsultaListaOutput> {
        Err(MunError::NaoImplementado("consultar_por_periodo"))
    }

    /// Gera de forma determinística a URL de visualização da NFS-e no portal municipal.
    fn gerar_link(&self, _params: &LinkParams) -> Option<String> {
        None
    }

    /// Consulta remotamente o link de visualização da NFS-e via webservice.
    async fn consultar_link(
        &self,
        _input: &ConsultaLinkInput,
        _ctx: &ProviderCtx,
    ) -> Result<String> {
        Err(MunError::NaoImplementado("consultar_link"))
    }
}

#[cfg(all(test, feature = "client"))]
mod tests {
    use super::*;

    #[test]
    fn http_client_rejects_invalid_pfx_without_network() {
        let ctx = ProviderCtx::novo(
            Ambiente::Homologacao,
            b"not a certificate".to_vec(),
            "test-password",
        );

        let err = ctx
            .http_client()
            .expect_err("invalid PFX must fail before transport");
        assert!(err.to_string().contains("identidade PKCS#12"));
    }

    #[test]
    fn http_client_inicializa_tls_com_pfx_valido() {
        let pfx_path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../..",
            "/tests/fixtures/certs/novo_cert_cnpj_06157250000116_senha_minhasenha.pfx"
        );
        let pfx_der = std::fs::read(pfx_path).expect("certificado PFX de teste não encontrado");
        let ctx = ProviderCtx::novo(Ambiente::Homologacao, pfx_der, "minhasenha");

        ctx.http_client()
            .expect("http_client deve inicializar TLS com ring e construir cliente mTLS");
    }

    #[test]
    fn credenciais_mascaram_segredos_no_debug() {
        let cred = CredenciaisProvedor {
            usuario: Some("usuario-reservado".into()),
            senha: Some("segredo-super-confidencial".into()),
            token: Some("tok-123".into()),
            ..Default::default()
        };
        let texto = format!("{cred:?}");
        assert!(!texto.contains("usuario-reservado"));
        assert!(!texto.contains("segredo-super-confidencial"));
        assert!(!texto.contains("tok-123"));
        assert!(texto.contains("***"));
    }
}
