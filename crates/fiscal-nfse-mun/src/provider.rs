//! Interface padrão de provedor municipal.
//!
//! A ideia: o **modelo comum** ([`crate::model`]) é único; cada município pluga
//! a diferença implementando [`crate::provider`]. A orquestração de transporte
//! (SOAP/REST + mTLS) fica em cada provedor porque varia muito (ABRASF é SOAP,
//! SpeedGov/Santana é REST com layout nacional, SP é SOAP próprio).

#[cfg(feature = "client")]
use crate::error::Result;
use crate::model::Ambiente;
#[cfg(feature = "client")]
use crate::model::{CancelInput, EmitInput, EmitOutput};

/// Contexto de execução: ambiente + certificado do tenant (PFX/DER + senha)
/// para mTLS e assinatura.
#[derive(Clone)]
pub struct ProviderCtx {
    pub ambiente: Ambiente,
    pub pfx_der: Vec<u8>,
    pub senha: String,
    /// Versão de layout do provedor (SP: 1 = legado, 2 = reforma). Default 1.
    pub versao: u8,
    /// Inscrição Municipal (CCM) do prestador — necessária p/ cancelar/consultar SP.
    pub inscricao_municipal: Option<String>,
    /// CNPJ do prestador (remetente).
    pub cnpj: Option<String>,
}

impl std::fmt::Debug for ProviderCtx {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProviderCtx")
            .field("ambiente", &self.ambiente)
            .field("pfx_der", &format!("<{} bytes>", self.pfx_der.len()))
            .finish()
    }
}

#[cfg(feature = "client")]
impl ProviderCtx {
    /// Constrói um `reqwest::Client` com identidade PKCS#12 (mTLS) a partir do PFX.
    pub fn http_client(&self) -> Result<reqwest::Client> {
        use crate::error::MunError;
        // Garante que o provedor criptográfico ring esteja instalado no rustls de forma idempotente.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();

        // fiscal-crypto keeps PKCS#12 parsing in RustCrypto. Reqwest's Rustls
        // backend consumes the equivalent PEM identity (certificate + PKCS#8
        // key), so the PFX password is still validated before client creation.
        let cert = fiscal_crypto::certificate::load_certificate(&self.pfx_der, &self.senha)
            .map_err(|e| MunError::Transporte(format!("identidade PKCS#12: {e}")))?;
        let mut identity_pem = cert.certificate.into_bytes();
        identity_pem.extend_from_slice(cert.private_key.as_bytes());
        let identity = reqwest::Identity::from_pem(&identity_pem)
            .map_err(|e| MunError::Transporte(format!("identidade PKCS#12: {e}")))?;
        reqwest::Client::builder()
            .identity(identity)
            .build()
            .map_err(|e| MunError::Transporte(format!("cliente HTTP: {e}")))
    }
}

#[cfg(all(test, feature = "client"))]
mod tests {
    use super::*;

    #[test]
    fn http_client_rejects_invalid_pfx_without_network() {
        let ctx = ProviderCtx {
            ambiente: Ambiente::Homologacao,
            pfx_der: b"not a certificate".to_vec(),
            senha: "test-password".into(),
            versao: 1,
            inscricao_municipal: None,
            cnpj: None,
        };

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
        let ctx = ProviderCtx {
            ambiente: Ambiente::Homologacao,
            pfx_der,
            senha: "minhasenha".into(),
            versao: 1,
            inscricao_municipal: None,
            cnpj: None,
        };

        ctx.http_client()
            .expect("http_client deve inicializar TLS com ring e construir cliente mTLS");
    }
}

/// Interface padrão que **todo** provedor municipal implementa. A diferença
/// entre municípios é plugada aqui; o hub fala sempre com este trait.
#[cfg(feature = "client")]
#[async_trait::async_trait]
pub trait MunicipalProvider: Send + Sync {
    /// Nome do provedor (ex.: "DSF", "GINFES", "SAOPAULO", "SpeedGov").
    fn nome(&self) -> &'static str;

    /// Códigos IBGE (7 dígitos) atendidos por este provedor.
    fn municipios(&self) -> &'static [&'static str];

    /// Emite uma NFS-e a partir do RPS.
    async fn emitir(&self, input: &EmitInput, ctx: &ProviderCtx) -> Result<EmitOutput>;

    /// Consulta uma NFS-e (por número/protocolo) — default: não implementado.
    async fn consultar(&self, _numero_nfse: &str, _ctx: &ProviderCtx) -> Result<EmitOutput> {
        Err(crate::error::MunError::NaoImplementado("consultar"))
    }

    /// Cancela uma NFS-e — default: não implementado.
    async fn cancelar(&self, _input: &CancelInput, _ctx: &ProviderCtx) -> Result<EmitOutput> {
        Err(crate::error::MunError::NaoImplementado("cancelar"))
    }
}
