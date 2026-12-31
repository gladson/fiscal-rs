//! Apoio aos testes que validam o XML no XSD oficial.
#![allow(dead_code)]

/// Assinatura só com a forma que o XSD pede, sem chave nem certificado.
pub const ASSINATURA: &str = "<Signature xmlns=\"http://www.w3.org/2000/09/xmldsig#\"><SignedInfo>\
    <CanonicalizationMethod Algorithm=\"http://www.w3.org/TR/2001/REC-xml-c14n-20010315\"/>\
    <SignatureMethod Algorithm=\"http://www.w3.org/2000/09/xmldsig#rsa-sha1\"/>\
    <Reference URI=\"#x\"><Transforms>\
    <Transform Algorithm=\"http://www.w3.org/2000/09/xmldsig#enveloped-signature\"/>\
    <Transform Algorithm=\"http://www.w3.org/TR/2001/REC-xml-c14n-20010315\"/></Transforms>\
    <DigestMethod Algorithm=\"http://www.w3.org/2000/09/xmldsig#sha1\"/>\
    <DigestValue>AA==</DigestValue></Reference></SignedInfo>\
    <SignatureValue>AA==</SignatureValue><KeyInfo><X509Data>\
    <X509Certificate>AA==</X509Certificate></X509Data></KeyInfo></Signature>";

/// O XSD da SEFAZ valida a nota assinada dentro do lote.
#[cfg(feature = "nfe")]
pub fn validar_nfe(xml: &str) -> Result<(), Vec<String>> {
    let nota = xml
        .strip_prefix("<?xml version=\"1.0\" encoding=\"UTF-8\"?>")
        .unwrap_or(xml);
    // O QR Code da NFC-e depende do CSC e entra depois da montagem.
    let suplemento = if xml.contains("<mod>65</mod>") {
        "<infNFeSupl><qrCode>https://www.homologacao.nfce.fazenda.sp.gov.br/qrcode?p=\
         35260512345678000195650020000000771123456784|3|2</qrCode>\
         <urlChave>https://www.homologacao.nfce.fazenda.sp.gov.br/consulta</urlChave></infNFeSupl>"
    } else {
        ""
    };
    let nota = nota.replace("</NFe>", &format!("{suplemento}{ASSINATURA}</NFe>"));
    let lote = format!(
        "<enviNFe xmlns=\"http://www.portalfiscal.inf.br/nfe\" versao=\"4.00\">\
         <idLote>1</idLote><indSinc>1</indSinc>{nota}</enviNFe>"
    );
    fiscal_xsd::schemas::nfe_lote().validate(&lote)
}
