//! Dados do DAMDFE.

use fiscal_core::newtypes::Cents;
use fiscal_mdfe::types::MdfeBuildData;
use fiscal_mdfe::{ParsedMdfe, parse_mdfe_xml};

use super::nfe::DanfeProtocol;
use crate::PdfError;

/// O que é impresso no DAMDFE.
///
/// Vem do XML, com [`from_xml`](Self::from_xml) ou [`From<ParsedMdfe>`]. Para visualizar antes
/// de emitir, use o XML ainda sem assinatura.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct DamdfeDoc {
    /// O manifesto.
    pub mdfe: MdfeBuildData,
    /// Chave de acesso, com 44 posições.
    pub access_key: String,
    /// Conteúdo do QR Code.
    pub qr_code: Option<String>,
    /// Protocolo de autorização. Sem ele, o documento sai marcado.
    pub protocol: Option<DanfeProtocol>,
    /// Valor total da carga. É o que sai no papel, e não o `v_carga` de [`mdfe`](Self::mdfe).
    pub cargo_value: Cents,
    /// Peso total da carga, com ponto decimal, na unidade do manifesto. É o que sai no papel,
    /// e não o `q_carga` de [`mdfe`](Self::mdfe).
    pub cargo_weight: String,
    /// O manifesto foi cancelado.
    pub cancelled: bool,
    /// O manifesto foi encerrado.
    pub closed: bool,
}

impl DamdfeDoc {
    /// Lê um `<MDFe>` ou um `<mdfeProc>`.
    ///
    /// O cancelamento e o encerramento ficam em eventos à parte. Informe em
    /// [`cancelled`](Self::cancelled) e [`closed`](Self::closed).
    ///
    /// # Errors
    ///
    /// Devolve [`PdfError::InvalidXml`] se o XML não for de um MDF-e.
    pub fn from_xml(xml: &str) -> Result<Self, PdfError> {
        Ok(parse_mdfe_xml(xml)?.into())
    }
}

impl From<ParsedMdfe> for DamdfeDoc {
    fn from(parsed: ParsedMdfe) -> Self {
        let protocol = parsed.protocol.as_ref();
        Self {
            mdfe: parsed.mdfe,
            access_key: parsed.access_key,
            qr_code: parsed.qr_code,
            protocol: protocol
                .and_then(|p| Some(DanfeProtocol::new(p.n_prot.clone()?, p.dh_recbto))),
            cargo_value: parsed.v_carga,
            cargo_weight: parsed.q_carga,
            cancelled: false,
            closed: false,
        }
    }
}
