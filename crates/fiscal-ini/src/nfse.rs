//! INI de NFS-e: DPS nacional 1.02, RPS municipal e cancelamento.
//!
//! As seções são as mesmas nos dois padrões. Cada chave aceita o nome tradicional do RPS ou a
//! tag do leiaute nacional (`Discriminacao` ou `xDescServ`), mas não as duas juntas.
//!
//! | Seção | Nacional | Municipal |
//! |---|---|---|
//! | `IdentificacaoRps`, `Prestador`, `Tomador`, `Intermediario`, `Servico`, `Valores` | sim | sim |
//! | `ConstrucaoCivil`, `IBSCBSDPS`, `gIBSCBS` | sim | sim |
//! | `NFSeSubstituicao`, `Destinatario`, `tribMun`, `tribFederal`, `totTrib`, `gTribRegular`, `gDif`, `gRefNFSe01`, `Imovel`, `gUnidImob01`, `ComercioExterior`, `Evento`, `InformacoesComplementares`, `gItemPed01`, `DocumentosDeducoes001`, `fornec001` | sim | não |
//! | `CancelarNFSe` | com `ChaveNFSe` de 50 dígitos | sem `ChaveNFSe` |

#[cfg(feature = "nfse-mun")]
mod municipal;
#[cfg(feature = "nfse")]
mod nacional;

use crate::IniError;
use crate::parser::{Documento, Secao};

#[cfg(feature = "nfse-mun")]
pub use municipal::parse_nfse_municipal_ini;
#[cfg(feature = "nfse")]
pub use nacional::{
    NfseNacionalIniResult, NfseNacionalXml, nfse_nacional_ini_to_xml, parse_nfse_nacional_ini,
};

/// Cancelamento lido de `[CancelarNFSe]`.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum CancelamentoNfse {
    /// Sem `ChaveNFSe`: cancelamento no provedor do município.
    #[cfg(feature = "nfse-mun")]
    Municipal {
        /// Entrada do provedor municipal.
        dados: fiscal_nfse_mun::CancelInput,
        /// Código IBGE do município (`CodMunicipio`), para escolher o provedor.
        c_mun: Option<String>,
    },
    /// Com `ChaveNFSe` de 50 dígitos: evento de cancelamento do padrão nacional.
    #[cfg(feature = "nfse")]
    Nacional(fiscal_nfse::evento_102::PedidoEvento),
}

/// Lê o INI de cancelamento de NFS-e.
///
/// `ChaveNFSe` decide o destino: com ela, o evento nacional; sem ela, o cancelamento municipal.
///
/// # Errors
///
/// Devolve [`IniError`] para erro de sintaxe, seção ou chave não reconhecida, valor inválido
/// ou ausente e destino cuja feature está desligada.
pub fn parse_nfse_cancelamento_ini(texto: &str) -> Result<CancelamentoNfse, IniError> {
    let doc = Documento::ler(texto)?;
    let s = doc.exige_secao("CancelarNFSe")?;
    let cancelamento = if s.chave("ChaveNFSe").is_some() {
        cancelamento_nacional(s)?
    } else {
        cancelamento_municipal(s)?
    };
    doc.conferir_uso()?;
    Ok(cancelamento)
}

#[cfg(feature = "nfse")]
fn cancelamento_nacional(s: &Secao) -> Result<CancelamentoNfse, IniError> {
    nacional::ler_cancelamento(s).map(CancelamentoNfse::Nacional)
}

#[cfg(not(feature = "nfse"))]
fn cancelamento_nacional(s: &Secao) -> Result<CancelamentoNfse, IniError> {
    let motivo = "o cancelamento nacional precisa da feature \"nfse\"";
    Err(s.erro_em("ChaveNFSe", motivo))
}

#[cfg(feature = "nfse-mun")]
fn cancelamento_municipal(s: &Secao) -> Result<CancelamentoNfse, IniError> {
    let (dados, c_mun) = municipal::ler_cancelamento(s)?;
    Ok(CancelamentoNfse::Municipal { dados, c_mun })
}

#[cfg(not(feature = "nfse-mun"))]
fn cancelamento_municipal(s: &Secao) -> Result<CancelamentoNfse, IniError> {
    let motivo = "sem ChaveNFSe o cancelamento é municipal e precisa da feature \"nfse-mun\"";
    Err(s.erro(motivo))
}

/// Nome da chave usada no arquivo entre as formas aceitas. Sem nenhuma, devolve a primeira,
/// que é a citada no erro de chave ausente.
fn forma<'n>(s: &Secao, nomes: &[&'n str]) -> Result<&'n str, IniError> {
    let mut usadas = nomes.iter().copied().filter(|n| s.chave(n).is_some());
    let usada = usadas.next();
    if let (Some(primeira), Some(segunda)) = (usada, usadas.next()) {
        return Err(s.erro_em(segunda, format!("mesmo campo de {primeira}")));
    }
    Ok(usada.unwrap_or(nomes[0]))
}

fn texto(s: &Secao, nomes: &[&str]) -> Result<Option<String>, IniError> {
    Ok(s.texto(forma(s, nomes)?))
}

fn exige_texto(s: &Secao, nomes: &[&str]) -> Result<String, IniError> {
    s.exige_texto(forma(s, nomes)?)
}

fn compacto(s: &Secao, nomes: &[&str]) -> Result<Option<String>, IniError> {
    Ok(s.compacto(forma(s, nomes)?))
}

/// CPF ou CNPJ em `CNPJCPF`, `CNPJ` ou `CPF`.
fn cpf_cnpj(s: &Secao) -> Result<Option<String>, IniError> {
    match forma(s, &["CNPJCPF", "CNPJ", "CPF"])? {
        "CNPJ" => s.cnpj("CNPJ"),
        "CPF" => s.cpf("CPF"),
        nome => s.cpf_cnpj(nome),
    }
}
