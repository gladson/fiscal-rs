//! Conferência de assinaturas XML-DSig de documentos recebidos.

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use der::{Decode as _, Encode as _};
use pkcs8::DecodePublicKey as _;

use fiscal_core::FiscalError;
use fiscal_core::types::CertificateInfo;

use super::dom::{Document, ElementId};
use super::pfx::{SignatureAlgorithm, certificate_info};
use super::sign::{compute_raw_digest, pkcs1v15_scheme};

const DSIG: &str = "http://www.w3.org/2000/09/xmldsig#";
const C14N: &str = "http://www.w3.org/TR/2001/REC-xml-c14n-20010315";
const ENVELOPED: &str = "http://www.w3.org/2000/09/xmldsig#enveloped-signature";

/// Documentos que levam assinatura própria e o elemento que ela tem de cobrir.
const SIGNED_DOCUMENTS: &[(&str, &[&str])] = &[
    ("NFe", &["infNFe"]),
    ("inutNFe", &["infInut"]),
    ("evento", &["infEvento", "infEventoVia"]),
    ("CTe", &["infCte"]),
    ("CTeSimp", &["infCte"]),
    ("CTeOS", &["infCte"]),
    ("GTVe", &["infCte"]),
    ("eventoCTe", &["infEvento"]),
    ("MDFe", &["infMDFe"]),
    ("eventoMDFe", &["infEvento"]),
    ("BPe", &["infBPe"]),
    ("eventoBPe", &["infEvento"]),
    ("DPS", &["infDPS"]),
    ("NFSe", &["infNFSe"]),
    ("pedRegEvento", &["infPedReg"]),
    ("NFSeVia", &["infNFSeVia"]),
];

/// Resultado de [`verify_xml_signature`]: todas as assinaturas do documento, já conferidas.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct SignatureVerification {
    /// Assinaturas na ordem do documento. Nunca vem vazia.
    pub signatures: Vec<VerifiedSignature>,
}

/// Assinatura com o resumo e o valor conferidos.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct VerifiedSignature {
    /// Nome do elemento assinado, como `infNFe`.
    pub signed_element: String,
    /// Valor do atributo `Id` do elemento assinado. `None` se a assinatura cobre o documento
    /// inteiro (`URI=""`).
    pub reference_id: Option<String>,
    /// Algoritmo da assinatura (`SignatureMethod`).
    pub signature_algorithm: SignatureAlgorithm,
    /// Algoritmo do resumo (`DigestMethod`).
    pub digest_algorithm: SignatureAlgorithm,
    /// Resumo do elemento assinado (`DigestValue`), em base64.
    pub digest_value: String,
    /// Titular, emissor, série e validade **declarados** no certificado.
    pub certificate: CertificateInfo,
    /// Certificado do XML (`X509Certificate`), em DER e base64.
    pub certificate_base64: String,
}

/// Confere todas as assinaturas XML-DSig de um documento fiscal.
///
/// Para cada `<Signature>`, a função:
///
/// 1. exige uma única `Reference` e localiza o elemento que ela aponta. O `Id` tem de existir uma
///    só vez no documento, e o elemento tem de ser o que a assinatura acompanha: nos documentos
///    conhecidos, o grupo de dados (`infNFe`, `infMDFe`, `infEvento`...); nos demais, um elemento
///    irmão da `<Signature>` sem outro de mesmo nome, ou um que a contenha;
/// 2. refaz a forma canônica (C14N 1.0 inclusiva) e confere o `DigestValue`, com SHA-1 ou SHA-256;
/// 3. confere o `SignatureValue` do `SignedInfo` com a chave pública RSA do `<X509Certificate>`.
///
/// Uma `<NFe>`, um `<evento>` ou outro documento conhecido que apareça sem assinatura também é
/// erro, a menos que esteja dentro de um elemento assinado.
///
/// # O que ela não garante
///
/// A função **não valida o certificado**: não confere a cadeia até a ICP-Brasil, a revogação, a
/// validade nem se o titular é o emitente do documento. Um XML refeito e assinado com um
/// certificado autoassinado qualquer passa. Um `Ok` diz que o conteúdo não mudou desde que o dono
/// da chave do certificado o assinou. Quem precisa saber *quem* assinou tem de validar
/// [`VerifiedSignature::certificate_base64`] e comparar o titular com o emitente.
///
/// ```
/// # fn exemplo(xml: &str) -> Result<(), fiscal_core::FiscalError> {
/// let conferida = fiscal_crypto::verify_xml_signature(xml)?;
/// assert_eq!(conferida.signatures[0].signed_element, "infNFe");
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// - [`FiscalError::XmlParsing`] se o XML for malformado ou tiver DTD;
/// - [`FiscalError::Certificate`] se não houver assinatura, se alguma não conferir, se a
///   referência for ambígua ou apontar para outro elemento, ou se o algoritmo não for aceito.
pub fn verify_xml_signature(xml: &str) -> Result<SignatureVerification, FiscalError> {
    let doc = Document::parse(xml)?;
    let mut signatures = Vec::new();
    let mut signed = Vec::new();
    for id in doc.ids().filter(|&id| is_dsig(&doc, id, "Signature")) {
        let (element, verified) = verify_signature(&doc, id)?;
        signed.push(element);
        signatures.push(verified);
    }
    if signatures.is_empty() {
        return Err(invalid("o documento não tem assinatura"));
    }
    for id in doc.ids() {
        let Some(expected) = expected_elements(&doc, id) else {
            continue;
        };
        let covered = signed.iter().any(|&s| {
            let own = doc.parent(s) == Some(id) && expected.contains(&doc.local_name(s));
            own || doc.contains(s, id)
        });
        if !covered {
            let name = doc.local_name(id);
            return Err(invalid(&format!("o elemento <{name}> não está assinado")));
        }
    }
    Ok(SignatureVerification { signatures })
}

fn invalid(reason: &str) -> FiscalError {
    FiscalError::Certificate(format!("Assinatura inválida: {reason}"))
}

fn is_dsig(doc: &Document, id: ElementId, name: &str) -> bool {
    doc.local_name(id) == name && doc.namespace(id) == DSIG
}

fn expected_elements(doc: &Document, id: ElementId) -> Option<&'static [&'static str]> {
    let name = doc.local_name(id);
    let found = SIGNED_DOCUMENTS
        .iter()
        .find(|(document, _)| *document == name);
    found.map(|(_, expected)| *expected)
}

/// Filho único do namespace XML-DSig com o nome dado.
fn only_child(doc: &Document, parent: ElementId, name: &str) -> Result<ElementId, FiscalError> {
    let mut found = doc.children(parent).filter(|&c| is_dsig(doc, c, name));
    match (found.next(), found.next()) {
        (Some(child), None) => Ok(child),
        (None, _) => Err(invalid(&format!("falta <{name}>"))),
        (Some(_), Some(_)) => Err(invalid(&format!("há mais de um <{name}>"))),
    }
}

/// Texto base64 sem os espaços e as quebras de linha.
fn base64_text(doc: &Document, id: ElementId) -> Result<(String, Vec<u8>), FiscalError> {
    let text: String = doc.text(id).split_ascii_whitespace().collect();
    let bytes = BASE64
        .decode(&text)
        .map_err(|_| invalid(&format!("<{}> não é base64", doc.local_name(id))))?;
    Ok((text, bytes))
}

fn algorithm(
    doc: &Document,
    parent: ElementId,
    name: &str,
    accepted: &[(&str, SignatureAlgorithm)],
) -> Result<SignatureAlgorithm, FiscalError> {
    let uri = doc
        .attribute(only_child(doc, parent, name)?, "Algorithm")
        .unwrap_or_default();
    accepted
        .iter()
        .find(|(known, _)| *known == uri)
        .map(|(_, algorithm)| *algorithm)
        .ok_or_else(|| invalid(&format!("<{name}> \"{uri}\" não é aceito")))
}

fn verify_signature(
    doc: &Document,
    signature: ElementId,
) -> Result<(ElementId, VerifiedSignature), FiscalError> {
    let info = only_child(doc, signature, "SignedInfo")?;
    let c14n = only_child(doc, info, "CanonicalizationMethod")?;
    if doc.attribute(c14n, "Algorithm") != Some(C14N) {
        return Err(invalid("a canonicalização não é a C14N 1.0"));
    }
    let signature_algorithm = algorithm(
        doc,
        info,
        "SignatureMethod",
        &[
            (
                "http://www.w3.org/2000/09/xmldsig#rsa-sha1",
                SignatureAlgorithm::Sha1,
            ),
            (
                "http://www.w3.org/2001/04/xmldsig-more#rsa-sha256",
                SignatureAlgorithm::Sha256,
            ),
        ],
    )?;
    let reference = only_child(doc, info, "Reference")?;
    let digest_algorithm = algorithm(
        doc,
        reference,
        "DigestMethod",
        &[
            (
                "http://www.w3.org/2000/09/xmldsig#sha1",
                SignatureAlgorithm::Sha1,
            ),
            (
                "http://www.w3.org/2001/04/xmlenc#sha256",
                SignatureAlgorithm::Sha256,
            ),
        ],
    )?;
    let (element, reference_id) = resolve_reference(doc, signature, reference)?;
    let enveloped = check_transforms(doc, reference)?;
    if doc.contains(element, signature) && !enveloped {
        return Err(invalid("falta a transformação enveloped-signature"));
    }

    let canonical = doc.canonicalize(element, Some(signature));
    let digest = compute_raw_digest(canonical.as_bytes(), digest_algorithm);
    let (digest_value, expected) = base64_text(doc, only_child(doc, reference, "DigestValue")?)?;
    if digest != expected {
        return Err(invalid(&format!(
            "o conteúdo de <{}> não confere com o DigestValue",
            doc.local_name(element)
        )));
    }

    let (certificate_base64, der) = certificate_der(doc, signature)?;
    let certificate = x509_cert::Certificate::from_der(&der)
        .map_err(|e| invalid(&format!("X509Certificate ilegível: {e}")))?;
    let public_key = certificate
        .tbs_certificate
        .subject_public_key_info
        .to_der()
        .map_err(|e| invalid(&format!("chave pública ilegível: {e}")))?;
    let public_key = rsa::RsaPublicKey::from_public_key_der(&public_key)
        .map_err(|e| invalid(&format!("a chave do certificado não é RSA: {e}")))?;
    let (_, value) = base64_text(doc, only_child(doc, signature, "SignatureValue")?)?;
    let signed_info = doc.canonicalize(info, None);
    let hash = compute_raw_digest(signed_info.as_bytes(), signature_algorithm);
    public_key
        .verify(pkcs1v15_scheme(signature_algorithm), &hash, &value)
        .map_err(|_| invalid("o SignatureValue não confere com a chave do certificado"))?;

    let verified = VerifiedSignature {
        signed_element: doc.local_name(element).to_owned(),
        reference_id,
        signature_algorithm,
        digest_algorithm,
        digest_value,
        certificate: certificate_info(&certificate)?,
        certificate_base64,
    };
    Ok((element, verified))
}

/// Certificado de `KeyInfo/X509Data`. Com vários, o primeiro é o de quem assinou.
fn certificate_der(doc: &Document, signature: ElementId) -> Result<(String, Vec<u8>), FiscalError> {
    let key_info = only_child(doc, signature, "KeyInfo")?;
    let data = only_child(doc, key_info, "X509Data")?;
    let certificate = doc
        .children(data)
        .find(|&c| is_dsig(doc, c, "X509Certificate"))
        .ok_or_else(|| invalid("falta <X509Certificate>"))?;
    base64_text(doc, certificate)
}

/// Confere as transformações e diz se `enveloped-signature` está entre elas.
fn check_transforms(doc: &Document, reference: ElementId) -> Result<bool, FiscalError> {
    let mut enveloped = false;
    let mut canonicalized = false;
    let groups = doc
        .children(reference)
        .filter(|&c| is_dsig(doc, c, "Transforms"));
    for transform in groups.flat_map(|g| doc.children(g)) {
        match doc.attribute(transform, "Algorithm") {
            // Depois da C14N o conteúdo é texto, e não cabe outra transformação.
            Some(ENVELOPED) if !canonicalized => enveloped = true,
            Some(C14N) if !canonicalized => canonicalized = true,
            other => {
                let name = other.unwrap_or_default();
                return Err(invalid(&format!("transformação \"{name}\" não é aceita")));
            }
        }
    }
    Ok(enveloped)
}

/// Localiza o elemento de `Reference/@URI` e exige que seja o que a assinatura acompanha.
fn resolve_reference(
    doc: &Document,
    signature: ElementId,
    reference: ElementId,
) -> Result<(ElementId, Option<String>), FiscalError> {
    let uri = doc
        .attribute(reference, "URI")
        .ok_or_else(|| invalid("Reference sem URI"))?;
    if uri.is_empty() {
        if doc.outer_instructions {
            return Err(invalid("há instrução de processamento fora da raiz"));
        }
        return Ok((0, None));
    }
    let id = uri
        .strip_prefix('#')
        .filter(|id| !id.is_empty())
        .ok_or_else(|| {
            invalid(&format!(
                "Reference aponta para fora do documento: \"{uri}\""
            ))
        })?;
    let mut found = doc.ids().filter(|&e| doc.has_id(e, id));
    let element = match (found.next(), found.next()) {
        (Some(element), None) => element,
        (None, _) => return Err(invalid(&format!("nenhum elemento tem o Id \"{id}\""))),
        (Some(_), Some(_)) => {
            return Err(invalid(&format!("o Id \"{id}\" aparece mais de uma vez")));
        }
    };
    if !accompanies(doc, signature, element) {
        return Err(invalid(&format!(
            "a Reference aponta para <{}>, que não é o elemento assinado",
            doc.local_name(element)
        )));
    }
    Ok((element, Some(id.to_owned())))
}

fn accompanies(doc: &Document, signature: ElementId, element: ElementId) -> bool {
    if doc.contains(element, signature) {
        return true;
    }
    let Some(parent) = doc.parent(signature) else {
        return false;
    };
    let name = doc.local_name(element);
    let own = [name];
    let candidates = expected_elements(doc, parent).unwrap_or(&own);
    let siblings = doc
        .children(parent)
        .filter(|&c| candidates.contains(&doc.local_name(c)));
    doc.parent(element) == Some(parent) && candidates.contains(&name) && siblings.count() == 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::certificate::*;

    fn certificado() -> fiscal_core::types::CertificateData {
        let caminho = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/fixtures/certs/novo_cert_cnpj_06157250000116_senha_minhasenha.pfx"
        );
        load_certificate(&std::fs::read(caminho).unwrap(), "minhasenha").unwrap()
    }

    const NFE: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><NFe \
        xmlns=\"http://www.portalfiscal.inf.br/nfe\"><infNFe versao=\"4.00\" Id=\"NFe1\"><emit>\
        <xNome>Pão &amp; Cia</xNome></emit><total><vNF>10.00</vNF></total></infNFe></NFe>";

    fn assinar(xml: &str, algoritmo: SignatureAlgorithm) -> String {
        let c = certificado();
        sign_xml_with_algorithm(xml, &c.private_key, &c.certificate, algoritmo).unwrap()
    }

    fn motivo(xml: &str) -> String {
        verify_xml_signature(xml).unwrap_err().to_string()
    }

    #[test]
    fn aceita_sha1_e_sha256_e_mostra_o_que_foi_assinado() {
        for algoritmo in [SignatureAlgorithm::Sha1, SignatureAlgorithm::Sha256] {
            let conferida = verify_xml_signature(&assinar(NFE, algoritmo)).unwrap();
            assert_eq!(conferida.signatures.len(), 1);
            let assinatura = &conferida.signatures[0];
            assert_eq!(assinatura.signed_element, "infNFe");
            assert_eq!(assinatura.reference_id.as_deref(), Some("NFe1"));
            assert_eq!(assinatura.signature_algorithm, algoritmo);
            assert_eq!(assinatura.digest_algorithm, algoritmo);
            assert!(!assinatura.certificate.common_name.is_empty());
            assert!(!assinatura.certificate_base64.contains(char::is_whitespace));
        }
    }

    type Assinar = fn(&str, &str, &str) -> Result<String, FiscalError>;

    #[test]
    fn aceita_todos_os_documentos_que_a_biblioteca_assina() {
        let c = certificado();
        let sp: Assinar =
            |xml, chave, cert| sign_sp_lote_xml(xml, "PedidoEnvioLoteRPS", chave, cert);
        let casos: &[(&str, &str, Assinar)] = &[
            ("evento", "infEvento", sign_event_xml),
            ("inutNFe", "infInut", sign_inutilizacao_xml),
            ("CTe", "infCte", sign_cte_xml),
            ("CTeOS", "infCte", sign_cteos_xml),
            ("GTVe", "infCte", sign_gtve_xml),
            ("eventoCTe", "infEvento", sign_cte_event_xml),
            ("MDFe", "infMDFe", sign_mdfe_xml),
            ("eventoMDFe", "infEvento", sign_mdfe_event_xml),
            ("BPe", "infBPe", sign_bpe_xml),
            ("DPS", "infDPS", sign_dps_xml),
            ("pedRegEvento", "infPedReg", sign_nfse_evento_xml),
            ("Rps", "InfDeclaracaoPrestacaoServico", sign_abrasf_xml),
            ("PedidoEnvioLoteRPS", "RPS", sp),
        ];
        for (documento, grupo, assinar) in casos {
            let xml = format!(
                "<{documento} xmlns=\"urn:teste\"><{grupo} Id=\"X1\"><a>valor</a></{grupo}>\
                 </{documento}>"
            );
            let assinado = assinar(&xml, &c.private_key, &c.certificate).unwrap();
            let conferida = verify_xml_signature(&assinado)
                .unwrap_or_else(|e| panic!("{documento}: {e}\n{assinado}"));
            let elemento = &conferida.signatures[0].signed_element;
            let esperado = if *grupo == "RPS" { documento } else { grupo };
            assert_eq!(elemento, esperado);
            let adulterado = assinado.replace("valor", "outro");
            assert!(motivo(&adulterado).contains("DigestValue"), "{documento}");
        }
    }

    #[test]
    fn nota_dentro_do_nfe_proc_e_lote_de_eventos() {
        let nota = assinar(NFE, SignatureAlgorithm::Sha1);
        let nota = nota.split_once("?>").unwrap().1;
        let proc = format!(
            "<nfeProc versao=\"4.00\" xmlns=\"http://www.portalfiscal.inf.br/nfe\">{nota}\
             <protNFe><infProt Id=\"P1\"/></protNFe></nfeProc>"
        );
        assert_eq!(verify_xml_signature(&proc).unwrap().signatures.len(), 1);

        let c = certificado();
        let evento = |id: &str| {
            let xml =
                format!("<evento xmlns=\"urn:e\"><infEvento Id=\"{id}\"><x/></infEvento></evento>");
            sign_event_xml(&xml, &c.private_key, &c.certificate).unwrap()
        };
        let lote = format!("<envEvento>{}{}</envEvento>", evento("A"), evento("B"));
        assert_eq!(verify_xml_signature(&lote).unwrap().signatures.len(), 2);
        // Um evento sem assinatura no meio do lote derruba a conferência inteira.
        let lote = lote.replace(
            "</envEvento>",
            "<evento xmlns=\"urn:e\"><infEvento Id=\"C\"><x/></infEvento></evento></envEvento>",
        );
        assert!(motivo(&lote).contains("<evento> não está assinado"));
    }

    #[test]
    fn recusa_conteudo_resumo_e_assinatura_adulterados() {
        for algoritmo in [SignatureAlgorithm::Sha1, SignatureAlgorithm::Sha256] {
            let xml = assinar(NFE, algoritmo);
            let conferida = verify_xml_signature(&xml).unwrap();
            let resumo = &conferida.signatures[0].digest_value;

            assert!(motivo(&xml.replace("10.00", "99.00")).contains("DigestValue"));
            assert!(
                motivo(&xml.replace("versao=\"4.00\"", "versao=\"3.10\"")).contains("DigestValue")
            );
            // Resumo refeito para o conteúdo novo: aí quem não confere é o SignatureValue.
            let trocado = xml.replace("10.00", "99.00");
            let doc = Document::parse(&trocado).unwrap();
            let inf = doc.children(0).next().unwrap();
            let canonico = doc.canonicalize(inf, None);
            let novo = BASE64.encode(compute_raw_digest(canonico.as_bytes(), algoritmo));
            assert!(motivo(&trocado.replace(resumo, &novo)).contains("SignatureValue"));
            // Certificado com outra chave pública: muda um byte no meio do módulo RSA.
            let certificado = &conferida.signatures[0].certificate_base64;
            let mut der = BASE64.decode(certificado).unwrap();
            let modulo = [0x02, 0x82, 0x01, 0x01, 0x00];
            let inicio = der.windows(5).position(|j| j == modulo).unwrap();
            der[inicio + 100] ^= 1;
            let outro = BASE64.encode(der);
            assert!(motivo(&xml.replace(certificado, &outro)).contains("SignatureValue"));
        }
    }

    #[test]
    fn recusa_referencia_ambigua_ou_para_outro_elemento() {
        let xml = assinar(NFE, SignatureAlgorithm::Sha1);
        // Id repetido, mesmo em outro nome de atributo ou elemento.
        for extra in ["<x Id=\"NFe1\"/>", "<x id=\"NFe1\"/>", "<x ID=\"NFe1\"/>"] {
            let repetido = xml.replace("</NFe>", &format!("{extra}</NFe>"));
            assert!(motivo(&repetido).contains("mais de uma vez"), "{extra}");
        }
        assert!(motivo(&xml.replace("Id=\"NFe1\"", "Id=\"NFe2\"")).contains("nenhum elemento"));
        assert!(motivo(&xml.replace("URI=\"#NFe1\"", "URI=\"http://x/y\"")).contains("fora do"));
        assert!(motivo(&xml.replace("URI=\"#NFe1\"", "")).contains("sem URI"));

        // O original assinado vai para um canto, e o lugar dele recebe conteúdo forjado.
        let inicio = xml.find("<infNFe").unwrap();
        let fim = xml.find("</infNFe>").unwrap() + "</infNFe>".len();
        let original = &xml[inicio..fim];
        let forjado = original.replace("10.00", "99.00").replace("NFe1", "NFe9");
        let lado_a_lado = xml.replace(original, &format!("{forjado}{original}"));
        assert!(motivo(&lado_a_lado).contains("não é o elemento assinado"));
        let escondido = xml.replace(original, &format!("{forjado}<obs>{original}</obs>"));
        assert!(motivo(&escondido).contains("não é o elemento assinado"));
        // A nota inteira, com a assinatura válida, dentro de uma nota forjada.
        let nota = xml.split_once("?>").unwrap().1;
        let embrulhada = format!(
            "<NFe xmlns=\"http://www.portalfiscal.inf.br/nfe\">{}</NFe>",
            forjado.replace("</infNFe>", &format!("{nota}</infNFe>"))
        );
        assert!(motivo(&embrulhada).contains("<NFe> não está assinado"));
        // Dois grupos aceitos no mesmo evento.
        let c = certificado();
        let evento = "<evento><infEvento Id=\"E1\"><x/></infEvento></evento>";
        let evento = sign_event_xml(evento, &c.private_key, &c.certificate).unwrap();
        let evento = evento.replace("<evento>", "<evento><infEventoVia id=\"E2\"/>");
        assert!(motivo(&evento).contains("não é o elemento assinado"));
    }

    #[test]
    fn recusa_algoritmos_e_estruturas_fora_do_padrao() {
        let xml = assinar(NFE, SignatureAlgorithm::Sha1);
        let casos = [
            ("xmldsig#rsa-sha1", "xmldsig#hmac-sha1", "SignatureMethod"),
            ("xmldsig#sha1", "xmldsig-more#md5", "DigestMethod"),
            ("<Transform ", "<Transform x=\"1\" ", "SignatureValue"),
            (
                "xmldsig#enveloped-signature",
                "xmldsig#base64",
                "transformação",
            ),
            ("REC-xml-c14n-20010315", "REC-xml-c14n-20010315#x", "C14N"),
            (
                "</SignedInfo>",
                "<Reference/></SignedInfo>",
                "mais de um <Reference>",
            ),
            ("X509Certificate>", "X509Outro>", "X509Certificate"),
            (
                "<Signature xmlns=",
                "<Signature xmlns:z=",
                "não tem assinatura",
            ),
        ];
        for (de, para, esperado) in casos {
            let trocado = xml.replace(de, para);
            assert_ne!(trocado, xml, "{de}");
            let motivo = motivo(&trocado);
            assert!(motivo.contains(esperado), "{de}: {motivo}");
        }
        assert!(motivo(NFE).contains("não tem assinatura"));
        let com_dtd = xml.replacen("<NFe", "<!DOCTYPE NFe><NFe", 1);
        assert!(motivo(&com_dtd).contains("DTD"));
    }

    /// Notas de outros emissores guardadas nos testes do repositório. Os dados delas foram
    /// trocados depois da assinatura, então o resumo não pode conferir. O valor calculado foi
    /// obtido também com a C14N da libxml2 (`xmllint --c14n`).
    #[test]
    fn canonicaliza_como_a_libxml2_e_recusa_notas_alteradas() {
        for (nome, resumo) in [
            ("nfe_layout4.xml", "kaorY8i28zCIx5xvQhOqt0AHZnE="),
            ("nfce.xml", "Z4/kfEW1K+8CrY3XwHnhFTcO1uo="),
            ("nfce_sem_qrcode.xml", "geGf4W8Qcz+jrRv9ijp6iwmieaY="),
            ("cte.xml", "z+Vvzof6O/o5siHxzDma6UuVcjI="),
        ] {
            let raiz = env!("CARGO_MANIFEST_DIR");
            let caminho = format!("{raiz}/../../tests/fixtures/xml/{nome}");
            let xml = std::fs::read_to_string(caminho).unwrap();
            let doc = Document::parse(&xml).unwrap();
            let grupo = doc
                .ids()
                .find(|&e| ["infNFe", "infCte"].contains(&doc.local_name(e)))
                .unwrap();
            let canonico = doc.canonicalize(grupo, None);
            let calculado = compute_raw_digest(canonico.as_bytes(), SignatureAlgorithm::Sha1);
            assert_eq!(BASE64.encode(calculado), resumo, "{nome}");
            assert!(motivo(&xml).contains("DigestValue"), "{nome}");
        }
    }

    /// A forma canônica não distingue `"` de `&quot;` nem comentário de nada no texto.
    #[test]
    fn grafias_equivalentes_do_mesmo_conteudo_conferem() {
        let nota = NFE.replace("Pão &amp; Cia", "Bar \"Um\" d'Oeste");
        let xml = assinar(&nota, SignatureAlgorithm::Sha1);
        verify_xml_signature(&xml).unwrap();
        let outra = xml
            .replace("\"Um\" d'Oeste", "&quot;Um&#34; <!-- x -->d&apos;Oeste")
            .replace("versao=\"4.00\" Id=\"NFe1\"", "Id='NFe1'  versao='4.00'");
        assert_ne!(outra, xml);
        verify_xml_signature(&outra).unwrap();
    }
}
