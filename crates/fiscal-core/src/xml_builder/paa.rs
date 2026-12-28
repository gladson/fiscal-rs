//! Grupo `infPAA`, do Provedor de Assinatura e Autorização (NT 2026.001).

use super::campo;
use crate::FiscalError;
use crate::types::InfPaaData;
use crate::xml_utils::{TagContent, tag};

const FIM: &str = "</infNFe>";

/// Inclui o grupo `infPAA` no XML de uma nota ainda sem assinatura.
///
/// O provedor assina o `Id` da nota, que tem a chave de acesso. Por isso a ordem é:
/// gerar o XML com `procEmi` 4, assinar o `Id` (`NFe` seguido da chave) com RSA e
/// SHA-1, chamar esta função e só então assinar a nota com o certificado do provedor.
/// `rsa_sha1_base64`, do `fiscalbr-crypto`, produz o `signature_value`.
///
/// O grupo só existe no leiaute PL_010.
///
/// # Errors
///
/// [`FiscalError::InvalidTaxData`] se um campo não seguir o leiaute, se o XML não tiver
/// um `infNFe`, se já tiver o grupo ou se já estiver assinado.
pub fn add_inf_paa(xml: &str, data: &InfPaaData) -> Result<String, FiscalError> {
    let erro = |motivo: &str| FiscalError::InvalidTaxData(format!("infPAA: {motivo}"));
    if xml.contains("<infPAA>") {
        return Err(erro("a nota já tem o grupo"));
    }
    if xml.contains("<Signature") {
        return Err(erro("inclua o grupo antes de assinar a nota"));
    }
    let (antes, depois) = xml
        .split_once(FIM)
        .ok_or_else(|| erro("o XML não tem infNFe"))?;

    let chave = tag(
        "RSAKeyValue",
        &[],
        TagContent::Children(vec![
            campo::base64("Modulus", &data.modulus)?,
            campo::base64("Exponent", &data.exponent)?,
        ]),
    );
    let assinatura = tag(
        "PAASignature",
        &[],
        TagContent::Children(vec![
            campo::base64("SignatureValue", &data.signature_value)?,
            chave,
        ]),
    );
    let grupo = tag(
        "infPAA",
        &[],
        TagContent::Children(vec![campo::cnpj("CNPJPAA", &data.cnpj_paa)?, assinatura]),
    );
    Ok(format!("{antes}{grupo}{FIM}{depois}"))
}
