//! Leitura de NF-e, NFC-e e MDF-e e conferência da assinatura do XML.

use fiscal_core::FiscalError;
use fiscal_crypto::SignatureAlgorithm;
use napi_derive::napi;
use serde_json::{Map, Value};

use crate::retorno::{Falha, Retorno, camel, para_json};

/// MDF-e lido de um XML.
#[napi(object)]
pub struct ParsedMdfe {
    /// Manifesto no formato que `buildMdfeXml` recebe.
    #[napi(ts_type = "Record<string, any>")]
    pub mdfe: Value,
    /// Chave de acesso de 44 posições, sem o prefixo `MDFe`.
    pub access_key: String,
    /// `DigestValue` da assinatura, em base64. A leitura não o confere.
    pub signature_digest: Option<String>,
    /// Conteúdo do QR Code (`qrCodMDFe`).
    pub qr_code: Option<String>,
    /// Protocolo de autorização, no `<mdfeProc>`.
    #[napi(ts_type = "ParsedProtocol")]
    pub protocol: Option<Value>,
    /// Versão do leiaute (`infMDFe/@versao`).
    pub version: String,
    /// Valor da carga, em centavos.
    #[napi(ts_type = "Cents")]
    pub v_carga: i64,
    /// Peso ou volume da carga, com o texto do XML.
    pub q_carga: String,
}

/// Resultado de `verifyXmlSignature`.
#[napi(object)]
pub struct SignatureVerification {
    /// Assinaturas na ordem do documento. Nunca vem vazia.
    pub signatures: Vec<VerifiedSignature>,
}

/// Assinatura com o resumo e o valor conferidos.
#[napi(object)]
pub struct VerifiedSignature {
    /// Nome do elemento assinado, como `infNFe`.
    pub signed_element: String,
    /// `Id` do elemento assinado. Falta se a assinatura cobre o documento inteiro.
    pub reference_id: Option<String>,
    /// Algoritmo da assinatura.
    #[napi(ts_type = "'sha1' | 'sha256'")]
    pub signature_algorithm: String,
    /// Algoritmo do resumo.
    #[napi(ts_type = "'sha1' | 'sha256'")]
    pub digest_algorithm: String,
    /// Resumo do elemento assinado (`DigestValue`), em base64.
    pub digest_value: String,
    /// Dados declarados no certificado, que não é validado.
    pub certificate: SignatureCertificate,
    /// Certificado do XML (`X509Certificate`), em DER e base64.
    pub certificate_base64: String,
}

/// Dados declarados no certificado da assinatura.
#[napi(object)]
pub struct SignatureCertificate {
    /// Nome do titular (CN).
    pub common_name: String,
    /// Início da validade, `AAAA-MM-DD`.
    pub valid_from: String,
    /// Fim da validade, `AAAA-MM-DD`.
    pub valid_until: String,
    /// Número de série, em hexadecimal.
    pub serial_number: String,
    /// Nome do emissor (CN).
    pub issuer: String,
}

/// Lê uma NF-e ou NFC-e, com ou sem o protocolo (`nfeProc`).
///
/// `invoice` tem o formato que `buildInvoice` recebe, mas emitir de novo dá outra chave de
/// acesso, porque o `cNF` é sorteado. A função não valida contra o XSD nem confere a assinatura.
///
/// O erro tem `code`: `'DOCUMENTO_ERRADO'`, `'CAMPO_AUSENTE'`, com o nome em `campo`, ou
/// `'XML_INVALIDO'`.
#[napi(ts_return_type = "ParsedNFe")]
pub fn parse_nfe_xml(xml: String) -> Retorno<Value> {
    let nota = fiscal_core::xml_parser::parse_nfe_xml(&xml).map_err(falha);
    Retorno(nota.and_then(para_json))
}

/// Lê um MDF-e, com ou sem o protocolo (`mdfeProc`).
///
/// A função não valida contra o XSD nem confere a assinatura. O erro é como o de `parseNfeXml`.
#[napi(ts_return_type = "ParsedMdfe")]
pub fn parse_mdfe_xml(xml: String) -> Retorno<ParsedMdfe> {
    let ler = || {
        let lido = fiscal_mdfe::parse_mdfe_xml(&xml).map_err(falha)?;
        Ok(ParsedMdfe {
            mdfe: chaves_em_camel(para_json(lido.mdfe)?),
            access_key: lido.access_key,
            signature_digest: lido.signature_digest,
            qr_code: lido.qr_code,
            protocol: lido.protocol.map(para_json).transpose()?,
            version: lido.version,
            v_carga: lido.v_carga.0,
            q_carga: lido.q_carga,
        })
    };
    Retorno(ler())
}

/// Confere todas as assinaturas de um documento fiscal: o elemento assinado, o resumo e o valor.
///
/// **Não valida o certificado**: a cadeia até a ICP-Brasil, a revogação, a validade e se o
/// titular é o emitente. Um XML refeito e assinado com um certificado qualquer passa.
///
/// O erro tem `code`: `'ASSINATURA_INVALIDA'`, também quando não há assinatura, ou
/// `'XML_INVALIDO'`.
#[napi(ts_return_type = "SignatureVerification")]
pub fn verify_xml_signature(xml: String) -> Retorno<SignatureVerification> {
    let conferida = fiscal_crypto::verify_xml_signature(&xml).map_err(|e| match e {
        FiscalError::Certificate(motivo) => Falha::nova("ASSINATURA_INVALIDA", motivo),
        outro => falha(outro),
    });
    Retorno(conferida.map(|c| SignatureVerification {
        signatures: c.signatures.into_iter().map(assinatura).collect(),
    }))
}

fn assinatura(s: fiscal_crypto::VerifiedSignature) -> VerifiedSignature {
    VerifiedSignature {
        signed_element: s.signed_element,
        reference_id: s.reference_id,
        signature_algorithm: algoritmo(s.signature_algorithm),
        digest_algorithm: algoritmo(s.digest_algorithm),
        digest_value: s.digest_value,
        certificate: SignatureCertificate {
            common_name: s.certificate.common_name,
            valid_from: s.certificate.valid_from.to_string(),
            valid_until: s.certificate.valid_until.to_string(),
            serial_number: s.certificate.serial_number,
            issuer: s.certificate.issuer,
        },
        certificate_base64: s.certificate_base64,
    }
}

fn algoritmo(a: SignatureAlgorithm) -> String {
    let nome = match a {
        SignatureAlgorithm::Sha1 => "sha1",
        SignatureAlgorithm::Sha256 => "sha256",
    };
    nome.into()
}

fn falha(e: FiscalError) -> Falha {
    let mensagem = e.to_string();
    match e {
        FiscalError::WrongDocument(_) => Falha::nova("DOCUMENTO_ERRADO", mensagem),
        FiscalError::MissingRequiredField { field } => {
            Falha::nova("CAMPO_AUSENTE", mensagem).com("campo", field)
        }
        _ => Falha::nova("XML_INVALIDO", mensagem),
    }
}

/// `buildMdfeXml` aceita as duas formas; a do JavaScript é `camelCase`.
fn chaves_em_camel(valor: Value) -> Value {
    match valor {
        Value::Object(campos) => {
            let campos = campos.into_iter();
            let campos = campos.map(|(nome, valor)| (camel(&nome), chaves_em_camel(valor)));
            Value::Object(campos.collect::<Map<_, _>>())
        }
        Value::Array(itens) => Value::Array(itens.into_iter().map(chaves_em_camel).collect()),
        outro => outro,
    }
}
