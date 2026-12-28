use napi_derive::napi;

/// Gera o XML da NF-e ou da NFC-e, sem assinatura, e a chave de acesso.
///
/// Lança um erro se falta um campo obrigatório ou se um valor está fora do formato.
#[napi(ts_return_type = "InvoiceXmlResult")]
pub fn build_invoice(
    #[napi(ts_arg_type = "InvoiceBuildData")] config: serde_json::Value,
) -> napi::Result<serde_json::Value> {
    let data: fiscal_core::types::InvoiceBuildData = serde_json::from_value(config)
        .map_err(|e| napi::Error::from_reason(format!("Invalid config: {e}")))?;

    let result = fiscal_core::xml_builder::build_from_data(&data)
        .map_err(|e| napi::Error::from_reason(e.to_string()))?;

    serde_json::to_value(&result).map_err(|e| napi::Error::from_reason(e.to_string()))
}

/// Gera e assina o XML da NF-e ou da NFC-e.
///
/// A chave privada e o certificado vão em PEM, como `loadCertificate` devolve.
#[napi(ts_return_type = "{ xml: string; signedXml: string; accessKey: string }")]
pub fn build_and_sign_invoice(
    #[napi(ts_arg_type = "InvoiceBuildData")] config: serde_json::Value,
    private_key: String,
    certificate: String,
) -> napi::Result<serde_json::Value> {
    let data: fiscal_core::types::InvoiceBuildData = serde_json::from_value(config)
        .map_err(|e| napi::Error::from_reason(format!("Invalid config: {e}")))?;

    let result = fiscal_core::xml_builder::build_from_data(&data)
        .map_err(|e| napi::Error::from_reason(e.to_string()))?;

    let signed_xml = fiscal_crypto::certificate::sign_xml(&result.xml, &private_key, &certificate)
        .map_err(|e| napi::Error::from_reason(e.to_string()))?;

    Ok(serde_json::json!({
        "xml": result.xml,
        "signedXml": signed_xml,
        "accessKey": result.access_key,
    }))
}

/// Inclui o Provedor de Assinatura e Autorização (`infPAA`, NT 2026.001) no XML.
///
/// Use entre `buildInvoice` e a assinatura da nota: o provedor assina o atributo `Id`, que
/// só existe depois do XML pronto. Lança um erro se a nota já tem o grupo ou já está
/// assinada.
#[napi]
pub fn add_inf_paa(
    xml: String,
    #[napi(ts_arg_type = "InfPaaData")] dados: serde_json::Value,
) -> napi::Result<String> {
    let dados: fiscal_core::types::InfPaaData = serde_json::from_value(dados)
        .map_err(|e| napi::Error::from_reason(format!("Invalid config: {e}")))?;
    fiscal_core::xml_builder::add_inf_paa(&xml, &dados)
        .map_err(|e| napi::Error::from_reason(e.to_string()))
}
